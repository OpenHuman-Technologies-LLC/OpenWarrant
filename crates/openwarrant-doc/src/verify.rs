// SPDX-License-Identifier: Apache-2.0
//! The blind verifier (§4.3, §4.4): `war done` spawns it for a document's
//! `agent` claims and its `[done.review] by = "agent"`, and records what it
//! says. The worker never supplies the verdict.
//!
//! - **Configuration** is `openwarrant.toml [verify] argv = [...]`, with an
//!   optional `timeout` in seconds, which only the user sets: this tool picks
//!   none, and without one the verifier runs as long as it runs. Unset
//!   `argv`, every such
//!   condition is UNKNOWN with [`NONE`]. `war init --format 2` and
//!   `war upgrade` write [`detect`]'s default when a harness CLI is on PATH.
//! - **Isolation**: the verifier runs in a throwaway detached worktree of the
//!   tree under evaluation, under `<git common dir>/ow/verify/`, removed after
//!   on every path (a timeout included). Its environment has every harness
//!   session variable removed ([`scrubbed`]), and `SSH_AUTH_SOCK` and
//!   `SSH_AGENT_PID`, so it is a fresh session that can never sign. It carries
//!   [`MARK`], which makes the writing verbs refuse in it.
//! - **The packet** ([`packet`]), on stdin, is all it is given: the document,
//!   the diff from the take's base to the tree (capped, with a note), the
//!   deterministic results, and the claims with their indexes. Never the
//!   performer's transcript, notes or reasoning.
//! - **The verdict** is one JSON object, `{"claims":[{"index":0,"verdict":
//!   "PASS","reason":"…"}]}` ([`parse`]). Malformed output, a nonzero exit, a
//!   timeout or a missing claim is UNKNOWN for that claim: UNKNOWN never
//!   passes and is not FAIL (§4.1). One run covers all of a document's claims.

use crate::git::Git;
use crate::{CondResult, Outcome};
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};
use toml::{Table, Value};

/// The one line an `agent` claim or review gets when nothing is configured.
pub const NONE: &str = "no verifier: set [verify] argv in openwarrant.toml";
/// The one line an `agent` claim or review gets when the owner turned the
/// verifier off (alpha.21: the verifier is a setting whose cost is counted).
pub const OFF: &str = "verifier off ([verify] enabled = false in openwarrant.toml): no agent claim is judged; a cmd claim or a run command still decides";

/// `[verify] enabled = false`: the owner runs without the blind verifier.
/// `agent` claims and reviews are UNKNOWN, the plan review does not run, and
/// a weakened acceptance check is recorded and named instead of reviewed.
pub fn off(table: &Table) -> bool {
    table
        .get("verify")
        .and_then(|v| v.get("enabled"))
        .and_then(Value::as_bool)
        == Some(false)
}

/// [`config`], unless the verifier is [`off`]: then the reason.
pub fn active(table: &Table) -> Option<Result<Config, String>> {
    if off(table) {
        return Some(Err(OFF.into()));
    }
    config(table)
}
/// Bytes of diff the packet carries before it says it was capped.
pub const DIFF_CAP: usize = 48 * 1024;
/// Characters of a verdict's reason kept in the record and the reply.
pub const REASON_CAP: usize = 600;
/// Set in the verifier's environment: the writing verbs refuse under it.
pub const MARK: &str = "OPENWARRANT_VERIFIER";
/// `OPENWARRANT_VERIFY_DETECT=off`: [`detect`] finds no harness, so `war init
/// --verify` refuses (plants and tests, which must never reach a model).
pub const DETECT_OFF: &str = "OPENWARRANT_VERIFY_DETECT";
/// Stdout kept from the verifier: far more than a verdict needs.
const STDOUT_CAP: usize = 1024 * 1024;

/// `[verify]`, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub argv: Vec<String>,
    /// How long the verifier may run; None is no limit. This tool picks none:
    /// only a user's `[verify] timeout` (or a document's `timeout`) bounds it.
    pub timeout: Option<Duration>,
    /// The setting `timeout` comes from, named when it runs out: the user's
    /// budget, which only the user raises.
    pub budget: String,
}

/// `[verify] timeout`'s name in a reply.
pub const BUDGET: &str = "[verify] timeout in openwarrant.toml";

/// `[verify]` from `openwarrant.toml`: None when the table is absent, an
/// error naming the fault when it is there but unusable.
pub fn config(table: &Table) -> Option<Result<Config, String>> {
    let v = table.get("verify")?;
    let bad = |why: &str| Some(Err(format!("[verify] {why}")));
    let Some(t) = v.as_table() else {
        return bad("is not a table");
    };
    let argv: Option<Vec<String>> = t.get("argv").and_then(Value::as_array).map(|a| {
        a.iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect()
    });
    let argv = match argv {
        Some(a) if !a.is_empty() && a.len() == t["argv"].as_array().map_or(0, Vec::len) => a,
        _ => return bad("argv must be a non-empty list of strings"),
    };
    let timeout = match t.get("timeout") {
        None => None,
        Some(Value::Integer(s)) if *s > 0 => Some(Duration::from_secs(*s as u64)),
        Some(_) => return bad("timeout must be a whole number of seconds"),
    };
    Some(Ok(Config {
        argv,
        timeout,
        budget: BUDGET.into(),
    }))
}

// ── defaults per harness ───────────────────────────────────────────────────

/// The harness CLIs a default is written for, in the order they are tried.
pub const HARNESSES: [&str; 4] = ["claude", "codex", "opencode", "gemini"];

/// The default verifier command for a harness CLI. Each runs headless, reads
/// the packet on stdin, may read the tree and run commands in its throwaway
/// worktree, and never stops for a prompt.
///
/// - `claude`: print mode; `--safe-mode` loads no CLAUDE.md, memory, hooks,
///   plugins or MCP servers; the built-in tools are only Read, Grep, Glob and
///   Bash, all four pre-approved, and `dontAsk` denies anything else rather
///   than asking. No edit or web tool; the session is not saved.
/// - `codex`: `exec` with the `workspace-write` sandbox (commands write only
///   inside the worktree, no network) and its non-interactive approval
///   policy; nothing is persisted.
/// - `opencode`: `run` on a private server, its session archived; opencode's
///   own permission defaults apply.
/// - `gemini`: headless (`-p`), with shell, read, search and list tools
///   allowed and nothing else.
pub fn default_argv(harness: &str) -> Option<Vec<String>> {
    let v: &[&str] = match harness {
        "claude" => &[
            "claude",
            "-p",
            "--safe-mode",
            "--strict-mcp-config",
            "--no-session-persistence",
            "--output-format",
            "json",
            "--tools",
            "Read,Grep,Glob,Bash",
            "--allowedTools",
            "Read,Grep,Glob,Bash",
            "--permission-mode",
            "dontAsk",
        ],
        "codex" => &[
            "codex",
            "exec",
            "--sandbox",
            "workspace-write",
            "--ephemeral",
            "--skip-git-repo-check",
            "--color",
            "never",
            "-",
        ],
        "opencode" => &["opencode", "run", "--standalone", "--archived"],
        "gemini" => &[
            "gemini",
            "--skip-trust",
            "--allowed-tools",
            "run_shell_command",
            "--allowed-tools",
            "read_file",
            "--allowed-tools",
            "read_many_files",
            "--allowed-tools",
            "glob",
            "--allowed-tools",
            "search_file_content",
            "--allowed-tools",
            "list_directory",
            "--output-format",
            "text",
            "-p",
            "Judge the packet above. Reply with only the JSON object it asks for.",
        ],
        _ => return None,
    };
    Some(v.iter().map(|s| (*s).to_owned()).collect())
}

/// The first harness CLI found as an executable file on `path` (a PATH
/// value), with its default argv. Nothing is run: finding one is a file test.
pub fn default_on(path: &OsStr) -> Option<(&'static str, Vec<String>)> {
    use std::os::unix::fs::PermissionsExt;
    let dirs: Vec<PathBuf> = std::env::split_paths(path).collect();
    HARNESSES.into_iter().find_map(|h| {
        let found = dirs.iter().any(|d| {
            std::fs::metadata(d.join(h))
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        });
        found.then(|| (h, default_argv(h).expect("a listed harness")))
    })
}

/// [`default_on`] this process's PATH, unless `OPENWARRANT_VERIFY_DETECT=off`.
pub fn detect() -> Option<(&'static str, Vec<String>)> {
    if std::env::var(DETECT_OFF).is_ok_and(|v| v == "off" || v == "0") {
        return None;
    }
    default_on(&std::env::var_os("PATH")?)
}

/// The `[verify]` table as `openwarrant.toml` text, a comment first.
pub fn table_text(harness: &str, argv: &[String]) -> String {
    let items: Vec<String> = argv
        .iter()
        .map(|a| toml::Value::String(a.clone()).to_string())
        .collect();
    format!(
        "\n[verify]\n# The blind verifier `war done` runs for agent claims and agent reviews\n\
         # (FORMAT-2.0 §4.3, §4.4). Detected: {harness}. It reads the tree and may run\n\
         # commands in a throwaway worktree; it never sees the worker's session.\n\
         argv = [{}]\n",
        items.join(", ")
    )
}

// ── the environment ────────────────────────────────────────────────────────

/// Variables that tie a process to a harness session: the ones the lease
/// detector reads (`lease.rs`), and those a harness sets for its children.
/// Any variable ending `_SESSION_ID`, `_THREAD_ID` or `_CONVERSATION_ID` is
/// removed as well.
pub const SESSION_VARS: &[&str] = &[
    "CLAUDE_CODE_SESSION_ID",
    "OPENCODE_SESSION_ID",
    "CODEX_THREAD_ID",
    "CODEX_SESSION_ID",
    "GEMINI_SESSION_ID",
    "ANTIGRAVITY_CONVERSATION_ID",
    "OPENWARRANT_SESSION_ID",
    "CLAUDECODE",
    "CLAUDE_PID",
    "CLAUDE_CODE_ENTRYPOINT",
    "CLAUDE_CODE_EXECPATH",
    "CLAUDE_EFFORT",
    "CLAUDE_CODE_BRIDGE_SESSION_ID",
    "CLAUDE_CODE_CHILD_SESSION",
    "CLAUDE_CODE_CHILD_NOTES_DIR",
    "CLAUDE_CODE_SESSION_ATTENDED",
    "CLAUDE_CODE_MESSAGING_SOCKET",
    "CLAUDE_CODE_MESSAGING_TOKEN",
    "OPENCODE",
    "OPENCODE_SERVER",
    "AI_AGENT",
    "SSH_AUTH_SOCK",
    "SSH_AGENT_PID",
];

/// Whether the verifier's environment drops `name`.
pub fn scrubbed(name: &str) -> bool {
    SESSION_VARS.contains(&name)
        || ["_SESSION_ID", "_THREAD_ID", "_CONVERSATION_ID"]
            .iter()
            .any(|s| name.ends_with(s))
}

// ── the packet ─────────────────────────────────────────────────────────────

/// One thing the verifier judges: an `agent` claim or the review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Claim {
    /// The condition's key: `done.prove[1]`, `done.review`.
    pub key: String,
    /// `prove` or `review`.
    pub kind: &'static str,
    /// The claim, or the review's focus.
    pub text: String,
    /// The `agent` instruction; empty for a review.
    pub instruction: String,
}

impl Claim {
    /// What a PASS is cached by, beside the tree (§8.4): the claim text, or
    /// the review's focus.
    pub fn cache_key(&self) -> String {
        format!("verify {} {}", self.kind, self.text)
    }
}

/// What a claim cannot require (Argos 0.8 trial 5: four gate documents
/// FAILed for not naming the merge commit their own close would make).
pub const AFTER: &str = "The tree is as the work closes: what only exists after the close (the \
commit recording it, a merge of it, a tag) is not required.";

/// The review focus when `[done.review]` gives none.
pub const DEFAULT_FOCUS: &str =
    "Does the change do what the title and claims say? Look for untested paths.";

/// The diff from `base` to `tree`, capped at [`DIFF_CAP`] bytes with a note.
pub fn diff(git: &Git, base: &str, tree: &str) -> String {
    let out = git.output(
        &[
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
            base,
            tree,
        ],
        None,
    );
    let text = match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        Ok(o) => {
            return format!(
                "[no diff: git diff failed: {}]\n",
                String::from_utf8_lossy(&o.stderr).trim()
            );
        }
        Err(r) => return format!("[no diff: {}]\n", r.detail),
    };
    if text.is_empty() {
        return "[no change since the take]\n".into();
    }
    if text.len() <= DIFF_CAP {
        return text;
    }
    let mut cut = DIFF_CAP;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let cut = text[..cut].rfind('\n').map_or(cut, |i| i + 1);
    format!(
        "{}[diff capped: {cut} of {} bytes shown; the whole tree is in your working directory]\n",
        &text[..cut],
        text.len()
    )
}

/// The packet: everything the verifier is given, and the reply it must make.
pub fn packet(
    id: &str,
    rel: &str,
    doc: &str,
    diff: &str,
    results: &[CondResult],
    claims: &[Claim],
) -> String {
    let mut p = String::new();
    let _ = write!(
        p,
        "# OpenWarrant blind verification of {id}\n\n\
         You are a blind verifier. You did not do this work, and you are given only this\n\
         packet. Your working directory is a throwaway checkout of the tree under\n\
         evaluation: read it and run commands there as each claim needs. Do not change the\n\
         work or its record (no `war new`, `take`, `done` or `drop`; no git commit, push or\n\
         update-ref). Judge each claim below over the scope it states, and nothing else:\n\
         - PASS: you observed it hold. A problem outside the claims is not a FAIL: add it\n\
         to the reason as \"note: ...\".\n\
         - FAIL: you observed it not hold. Say what you saw and where.\n\
         - UNKNOWN: you could not establish it either way. Say why.\n\
         {AFTER}\n\n\
         ## Claims to judge\n\n"
    );
    for (i, c) in claims.iter().enumerate() {
        if c.kind == "review" {
            let _ = writeln!(
                p,
                "[{i}] {} (review of the whole change)\nfocus: {}\n",
                c.key, c.text
            );
        } else {
            let _ = writeln!(
                p,
                "[{i}] {} (claim)\nclaim: {}\ninstruction: {}\n",
                c.key, c.text, c.instruction
            );
        }
    }
    p.push_str("## Results of the deterministic conditions\n\n");
    if results.is_empty() {
        p.push_str("(none)\n");
    }
    for r in results {
        let _ = writeln!(
            p,
            "- {} {}: {} ({})",
            r.key,
            one_line(&r.subject, 160),
            r.outcome,
            one_line(&r.detail, 160)
        );
    }
    // As every view shows it: the skeleton's empty sections left out.
    let doc = crate::next::shown(doc);
    let _ = write!(p, "\n## The document ({rel})\n\n{doc}");
    if !doc.ends_with('\n') {
        p.push('\n');
    }
    let _ = write!(
        p,
        "\n## The diff from the take's base to this tree\n\n{diff}"
    );
    if !diff.ends_with('\n') {
        p.push('\n');
    }
    let _ = write!(
        p,
        "\n## Your reply\n\n\
         Reply with exactly one JSON object and nothing else, one entry per claim index:\n\
         {{\"claims\":[{{\"index\":0,\"verdict\":\"PASS\",\"reason\":\"one sentence\"}}]}}\n\
         verdict is \"PASS\", \"FAIL\" or \"UNKNOWN\". A FAIL may add \"reproduce\": a shell script,\n\
         run from the repository root, that exits non-zero while the failure holds and 0 once\n\
         it is fixed, writing only under $TMPDIR. The worker is given it, and it is run before\n\
         a verifier is asked again.\n"
    );
    p
}

/// The assertions and tests the change from `base` to `tree` deletes and
/// does not put back in the same file, as a packet section ("" when none):
/// a fact for the verifier, read from the whole diff, not the capped one.
pub fn removed(git: &Git, base: &str, tree: &str) -> String {
    let args = [
        "diff",
        "-U0",
        "--no-color",
        "--no-ext-diff",
        "--no-renames",
        base,
        tree,
    ];
    let Ok(out) = git.output(&args, None) else {
        return String::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let (mut file, mut gone, mut added) = ("", vec![], vec![]);
    for line in text.lines() {
        if let Some(f) = line.strip_prefix("+++ ") {
            file = f.strip_prefix("b/").unwrap_or(f);
        } else if let Some(l) = line.strip_prefix('-').filter(|_| !line.starts_with("---")) {
            let t = l.trim();
            if t.to_lowercase().contains("assert") || t.starts_with("#[test]") {
                gone.push((file, t));
            }
        } else if let Some(l) = line.strip_prefix('+').filter(|_| !line.starts_with("+++")) {
            added.push((file, l.trim()));
        }
    }
    gone.retain(|g| !added.contains(g));
    if gone.is_empty() {
        return String::new();
    }
    let mut p = String::from("\n## Assertions and tests this change deletes\n\n");
    for (f, t) in gone.iter().take(20) {
        let _ = writeln!(p, "- {f}: `{}`", one_line(t, 160));
    }
    if gone.len() > 20 {
        let _ = writeln!(p, "- and {} more", gone.len() - 20);
    }
    p
}

/// `s` on one line, control characters as spaces, at most `n` characters.
pub fn one_line(s: &str, n: usize) -> String {
    let s: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match s.char_indices().nth(n) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s,
    }
}

// ── the verdict ────────────────────────────────────────────────────────────

/// One claim's verdict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    pub outcome: Outcome,
    /// Why: the verifier's reason, or why there is no verdict. One line,
    /// at most [`REASON_CAP`] characters.
    pub reason: String,
}

/// One verifier run: a verdict per claim, in order, and what ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    pub verdicts: Vec<Verdict>,
    /// The argv's program, as the record names the verifier.
    pub program: String,
    /// `tokens=… cost_usd=…` when the verifier's output says (§8.2 `usage:`).
    pub usage: Option<String>,
    /// Per claim, the script a FAIL left that exits non-zero while it holds
    /// ([`crate::repro`]); empty when there are none.
    pub reproduce: Vec<Option<String>>,
}

fn unknown_all(n: usize, why: &str) -> Vec<Verdict> {
    let reason = one_line(why, REASON_CAP);
    vec![
        Verdict {
            outcome: Outcome::Unknown,
            reason,
        };
        n
    ]
}

/// The verdicts in the verifier's stdout for `n` claims. The verdict object
/// may be the whole output, the `result` text of a harness's JSON envelope,
/// or the outermost `{…}` inside other text (a code fence). Err when no
/// such object is there: every claim is then UNKNOWN. A claim with no
/// entry, two disagreeing entries, or a verdict that is not `PASS`, `FAIL`
/// or `UNKNOWN` is UNKNOWN.
pub fn parse(stdout: &str, n: usize) -> Result<Vec<Verdict>, String> {
    let claims = find_claims(stdout, 3).ok_or_else(|| {
        format!(
            "verifier output is not a verdict object: {}",
            one_line(stdout.trim(), 80)
        )
    })?;
    let mut got: Vec<Option<Verdict>> = vec![None; n];
    let mut clash = vec![false; n];
    for c in &claims {
        let Some(i) = c.get("index").and_then(serde_json::Value::as_u64) else {
            continue;
        };
        let Some(slot) = got.get_mut(i as usize) else {
            continue;
        };
        let reason = c
            .get("reason")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("")
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("")
            .trim()
            .to_owned();
        let v = match c.get("verdict").and_then(serde_json::Value::as_str) {
            Some("PASS") => Verdict {
                outcome: Outcome::Pass,
                reason: one_line(&reason, REASON_CAP),
            },
            Some("FAIL") => Verdict {
                outcome: Outcome::Fail,
                reason: one_line(&reason, REASON_CAP),
            },
            Some("UNKNOWN") => Verdict {
                outcome: Outcome::Unknown,
                reason: one_line(
                    &format!("the verifier could not establish it: {reason}"),
                    REASON_CAP,
                ),
            },
            other => Verdict {
                outcome: Outcome::Unknown,
                reason: one_line(
                    &format!("verdict {other:?} is not PASS, FAIL or UNKNOWN"),
                    REASON_CAP,
                ),
            },
        };
        match slot {
            Some(old) if old.outcome != v.outcome => clash[i as usize] = true,
            Some(_) => {}
            None => *slot = Some(v),
        }
    }
    Ok(got
        .into_iter()
        .enumerate()
        .map(|(i, v)| match (v, clash[i]) {
            (Some(_), true) => Verdict {
                outcome: Outcome::Unknown,
                reason: format!("the verifier gave claim {i} disagreeing verdicts"),
            },
            (Some(v), false) => v,
            (None, _) => Verdict {
                outcome: Outcome::Unknown,
                reason: format!("the verifier gave no verdict for claim {i}"),
            },
        })
        .collect())
}

/// The `reproduce` script of each FAIL in `verdicts`, read from the same
/// verdict object (one entry per claim index; the first one counts).
fn reproducers(stdout: &str, verdicts: &[Verdict]) -> Vec<Option<String>> {
    let claims = find_claims(stdout, 3).unwrap_or_default();
    let of = |i: usize| {
        let c = claims
            .iter()
            .find(|c| c["index"].as_u64() == Some(i as u64))?;
        let s = c.get("reproduce")?.as_str()?.trim();
        (!s.is_empty() && s.len() <= crate::repro::CAP).then(|| s.to_owned())
    };
    (0..verdicts.len())
        .map(|i| of(i).filter(|_| verdicts[i].outcome == Outcome::Fail))
        .collect()
}

/// The `claims` array of the verdict object in `text`, looking through a
/// harness envelope's `result` text at most `depth` times.
fn find_claims(text: &str, depth: u8) -> Option<Vec<serde_json::Value>> {
    let text = text.trim();
    let parsed = serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .or_else(|| {
            let (a, b) = (text.find('{')?, text.rfind('}')?);
            (a < b)
                .then(|| serde_json::from_str(&text[a..=b]).ok())
                .flatten()
        })?;
    if let Some(c) = parsed.get("claims").and_then(serde_json::Value::as_array) {
        return Some(c.clone());
    }
    let inner = parsed.get("result").and_then(serde_json::Value::as_str)?;
    (depth > 0).then(|| find_claims(inner, depth - 1)).flatten()
}

/// `tokens=N cost_usd=X` from a harness's JSON envelope, when it says.
fn usage_of(stdout: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(stdout.trim()).ok()?;
    let mut parts = vec![];
    if let Some(u) = v.get("usage") {
        let n: u64 = [
            "input_tokens",
            "output_tokens",
            "cache_creation_input_tokens",
            "cache_read_input_tokens",
        ]
        .iter()
        .filter_map(|k| u.get(k).and_then(serde_json::Value::as_u64))
        .sum();
        if n > 0 {
            parts.push(format!("tokens={n}"));
        }
    }
    if let Some(c) = v.get("total_cost_usd").and_then(serde_json::Value::as_f64) {
        parts.push(format!("cost_usd={c:.4}"));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

// ── the run ────────────────────────────────────────────────────────────────

/// A detached worktree of one tree under `<common dir>/ow/verify/`, removed
/// when dropped, whatever happened meanwhile.
struct Throwaway<'a> {
    git: &'a Git,
    path: PathBuf,
}

impl<'a> Throwaway<'a> {
    fn new(git: &'a Git, tree: &str) -> Result<Throwaway<'a>, String> {
        let commit = git
            .run(
                &["commit-tree", "--no-gpg-sign", tree],
                Some(b"ow-verify: the tree under evaluation\n"),
            )
            .map_err(|r| r.detail)?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let path = git
            .local_dir("verify")
            .map_err(|r| r.detail)?
            .join(format!("{}-{nanos}", std::process::id()));
        let p = path.to_string_lossy().into_owned();
        git.run(&["worktree", "add", "-q", "--detach", &p, &commit], None)
            .map_err(|r| r.detail)?;
        Ok(Throwaway { git, path })
    }
}

impl Drop for Throwaway<'_> {
    fn drop(&mut self) {
        let p = self.path.to_string_lossy().into_owned();
        let removed = self
            .git
            .ok(&["worktree", "remove", "--force", "--force", &p])
            .unwrap_or(false);
        if !removed || self.path.exists() {
            let _ = std::fs::remove_dir_all(&self.path);
            let _ = self.git.ok(&["worktree", "prune"]);
        }
    }
}

/// Run the verifier once over `tree` with `packet` on stdin, for `n` claims.
/// Every failure to get a verdict is UNKNOWN for each claim, never FAIL.
pub fn judge(git: &Git, cfg: &Config, tree: &str, packet: &str, n: usize) -> Run {
    let program = Path::new(&cfg.argv[0])
        .file_name()
        .map_or_else(|| cfg.argv[0].clone(), |f| f.to_string_lossy().into_owned());
    let run = |verdicts, usage| Run {
        verdicts,
        program: program.clone(),
        usage,
        reproduce: vec![],
    };
    let wt = match Throwaway::new(git, tree) {
        Ok(w) => w,
        Err(e) => {
            return run(
                unknown_all(n, &format!("verifier: no throwaway worktree: {e}")),
                None,
            );
        }
    };
    let out = spawn(cfg, &wt.path, packet, &[(MARK, "1")]);
    drop(wt);
    match out {
        Err(why) => run(unknown_all(n, &why), None),
        Ok((false, code, _, err)) => {
            let last = err
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("");
            let why = format!("verifier {program} exited {code}: {}", one_line(last, 100));
            run(unknown_all(n, &why), None)
        }
        Ok((true, _, out, _)) => {
            let usage = usage_of(&out);
            match parse(&out, n) {
                Ok(v) => Run {
                    reproduce: reproducers(&out, &v),
                    ..run(v, usage)
                },
                Err(why) => run(unknown_all(n, &why), usage),
            }
        }
    }
}

/// Spawn `argv` in `dir` with `input` on stdin and the scrubbed environment
/// plus `env`. Ok((success, exit code, stdout, stderr tail)), or Err when it
/// could not start or gave no exit status in time (its group is killed).
pub(crate) fn spawn(
    cfg: &Config,
    dir: &Path,
    input: &str,
    env: &[(&str, &str)],
) -> Result<(bool, String, String, String), String> {
    let mut c = Command::new(&cfg.argv[0]);
    c.args(&cfg.argv[1..])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0);
    for (k, _) in std::env::vars_os() {
        if scrubbed(&k.to_string_lossy()) {
            c.env_remove(&k);
        }
    }
    c.envs(env.iter().copied());
    let mut child = c
        .spawn()
        .map_err(|e| format!("verifier {} could not start: {e}", cfg.argv[0]))?;
    let mut stdin = child.stdin.take().expect("piped");
    let bytes = input.as_bytes().to_vec();
    std::thread::spawn(move || {
        let _ = stdin.write_all(&bytes);
    });
    let collect = |mut r: Box<dyn Read + Send>, keep: usize| {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut all, mut buf) = (Vec::new(), [0u8; 8192]);
            while let Ok(n @ 1..) = r.read(&mut buf) {
                all.extend_from_slice(&buf[..n]);
                if all.len() > 2 * keep {
                    all.drain(..all.len() - keep);
                }
            }
            let _ = tx.send(String::from_utf8_lossy(&all).into_owned());
        });
        rx
    };
    let out = collect(Box::new(child.stdout.take().expect("piped")), STDOUT_CAP);
    let err = collect(Box::new(child.stderr.take().expect("piped")), 8192);
    let deadline = cfg.timeout.map(|t| Instant::now() + t);
    let mut nap = Duration::from_millis(5);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break s,
            Ok(None) => {}
            Err(e) => return Err(format!("verifier: could not wait: {e}")),
        }
        if let (Some(at), Some(t)) = (deadline, cfg.timeout)
            && Instant::now() >= at
        {
            let _ = Command::new("kill")
                .args(["-KILL", "--", &format!("-{}", child.id())])
                .status();
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "verifier gave no verdict within {}s: its budget, {}",
                t.as_secs(),
                cfg.budget
            ));
        }
        std::thread::sleep(nap);
        nap = (nap * 2).min(Duration::from_millis(50));
    };
    let grace = Duration::from_secs(2);
    let code = status
        .code()
        .map_or_else(|| "with no exit code".to_owned(), |c| c.to_string());
    Ok((
        status.success(),
        code,
        out.recv_timeout(grace).unwrap_or_default(),
        err.recv_timeout(grace).unwrap_or_default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_takes_whole_wrapped_and_fenced_verdicts() {
        let v = r#"{"claims":[{"index":0,"verdict":"PASS","reason":"ok"},{"index":1,"verdict":"FAIL","reason":"line 3\nmore"}]}"#;
        let p = parse(v, 2).unwrap();
        assert_eq!(p[0].outcome, Outcome::Pass);
        assert_eq!(
            (p[1].outcome, p[1].reason.as_str()),
            (Outcome::Fail, "line 3")
        );
        let wrapped = serde_json::json!({"type":"result","result": format!("```json\n{v}\n```"), "total_cost_usd": 0.0123, "usage": {"input_tokens": 10, "output_tokens": 5}}).to_string();
        assert_eq!(parse(&wrapped, 2).unwrap(), p);
        assert_eq!(
            usage_of(&wrapped).as_deref(),
            Some("tokens=15 cost_usd=0.0123")
        );
        assert_eq!(parse(&format!("Here you go:\n{v}\nbye"), 2).unwrap(), p);
    }

    #[test]
    fn parse_refuses_what_is_not_a_verdict() {
        assert!(parse("I think it passes.", 1).is_err());
        assert!(parse("{\"verdict\":\"PASS\"}", 1).is_err());
        let missing = parse(
            r#"{"claims":[{"index":0,"verdict":"PASS","reason":"r"}]}"#,
            2,
        )
        .unwrap();
        assert_eq!(missing[1].outcome, Outcome::Unknown);
        assert!(missing[1].reason.contains("no verdict for claim 1"));
        let odd = parse(r#"{"claims":[{"index":0,"verdict":"pass"}]}"#, 1).unwrap();
        assert_eq!(odd[0].outcome, Outcome::Unknown, "verdicts are exact");
        let clash = parse(
            r#"{"claims":[{"index":0,"verdict":"PASS"},{"index":0,"verdict":"FAIL"}]}"#,
            1,
        )
        .unwrap();
        assert_eq!(clash[0].outcome, Outcome::Unknown, "two answers are none");
        let unk = parse(
            r#"{"claims":[{"index":0,"verdict":"UNKNOWN","reason":"no fixture"}]}"#,
            1,
        )
        .unwrap();
        assert_eq!(unk[0].outcome, Outcome::Unknown);
    }

    #[test]
    fn config_reads_and_refuses() {
        let t = |s: &str| s.parse::<Table>().unwrap();
        assert_eq!(config(&t("[project]\n")), None);
        let c = config(&t("[verify]\nargv = [\"v\", \"-x\"]\ntimeout = 7\n"))
            .unwrap()
            .unwrap();
        assert_eq!((c.argv.len(), c.timeout), (2, Some(Duration::from_secs(7))));
        let d = config(&t("[verify]\nargv = [\"v\"]\n")).unwrap().unwrap();
        assert_eq!(d.timeout, None, "no timeout is picked for the user");
        assert!(config(&t("[verify]\nargv = []\n")).unwrap().is_err());
        assert!(
            config(&t("[verify]\nargv = [\"v\", 3]\n"))
                .unwrap()
                .is_err()
        );
        assert!(
            config(&t("[verify]\nargv = [\"v\"]\ntimeout = \"5m\"\n"))
                .unwrap()
                .is_err()
        );
        assert!(config(&t("verify = 1\n")).unwrap().is_err());
    }

    #[test]
    fn defaults_follow_the_harness_order_and_never_skip_permissions() {
        let dir = std::env::temp_dir().join(format!("ow-verify-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mk = |name: &str, exec: bool| {
            use std::os::unix::fs::PermissionsExt;
            let p = dir.join(name);
            std::fs::write(&p, "#!/bin/sh\nexit 99\n").unwrap();
            let mode = if exec { 0o755 } else { 0o644 };
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        assert_eq!(default_on(dir.as_os_str()), None);
        mk("gemini", true);
        mk("claude", false);
        assert_eq!(
            default_on(dir.as_os_str()).unwrap().0,
            "gemini",
            "not executable: skipped"
        );
        mk("codex", true);
        assert_eq!(default_on(dir.as_os_str()).unwrap().0, "codex");
        mk("claude", true);
        assert_eq!(default_on(dir.as_os_str()).unwrap().0, "claude");
        let _ = std::fs::remove_dir_all(&dir);
        for h in HARNESSES {
            let a = default_argv(h).unwrap().join(" ");
            for bad in [
                "skip-permissions",
                "bypass",
                "yolo",
                "--auto",
                "dangerously",
            ] {
                assert!(!a.contains(bad), "{h}: {a}");
            }
        }
        let t = table_text("claude", &default_argv("claude").unwrap());
        let parsed: Table = t.parse().unwrap();
        assert_eq!(config(&parsed).unwrap().unwrap().argv[0], "claude");
    }

    #[test]
    fn session_variables_and_the_agent_socket_are_scrubbed() {
        for v in [
            "CLAUDE_CODE_SESSION_ID",
            "CODEX_THREAD_ID",
            "OPENCODE_SESSION_ID",
            "GEMINI_SESSION_ID",
            "ANTIGRAVITY_CONVERSATION_ID",
            "OPENWARRANT_SESSION_ID",
            "SSH_AUTH_SOCK",
            "SSH_AGENT_PID",
            "SOMEHARNESS_SESSION_ID",
        ] {
            assert!(scrubbed(v), "{v}");
        }
        for v in [
            "PATH",
            "HOME",
            "ANTHROPIC_API_KEY",
            "CODEX_HOME",
            "CLAUDE_CODE_OAUTH_TOKEN",
        ] {
            assert!(!scrubbed(v), "{v} is needed to run at all");
        }
    }
}
