// SPDX-License-Identifier: Apache-2.0
//! `war upgrade [--dry-run] [--keep-signing]` (#512; FORMAT-2.0 §15,
//! Appendix B): one command from any 1.x repository to the Format 2.0
//! default, asking nobody for anything.
//!
//! What it does, one printed line per change:
//! - `openwarrant.toml` becomes `[project] name, namespace, format = 2`, plus
//!   `[signers]` when `docs/authority/allowed_signers` lists keys, and
//!   `[verify]` when a harness CLI is on PATH (`openwarrant_doc::verify`).
//!   Every other 1.x table and key is dropped and named.
//! - The agent block in `AGENTS.md` and `CLAUDE.md` becomes the 2.0 block
//!   ([`verbs::upsert_block`]). Text outside the markers is the owner's and is
//!   kept, except text that is provably a 1.x `AGENTS.md` template rendering
//!   (its normalized prefix digest is in `upgrade/manifest.txt`).
//! - Open tickets and unresolved Warrants become `work/<slug>.md`, each with a
//!   fresh id, its title, its body and a pointer to its old path; tests and
//!   gate commands become `run` or `[[done.prove]] cmd`, everything else an
//!   `agent` claim. No `sign` is carried over unless `--keep-signing` and
//!   `[signers]` has keys. The old files leave the tree in the upgrade commit.
//! - Finished records stay where they are, as history: `[check] history`
//!   names their folders, so `war check` reads no reference in them.
//! - Retired 1.x files go: a hook, skill or plugin file only when its bytes
//!   are a version 1.x shipped (`upgrade/manifest.txt`, from
//!   `tools/upgrade-manifest.py`); the `.gitattributes` lines `war init`
//!   wrote; the commit-trigger hook marked as 1.x's; the merge driver config.
//!
//! The change is one commit with the user's identity, the repository's hooks
//! run, never signed. A tree with changes of its own is refused, except the
//! changes an interrupted upgrade left (its plan is kept under the git
//! directory until the commit lands). A second run says `already on format 2`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use camino::Utf8PathBuf;
use openwarrant_core::format::{self, FieldValue};
use openwarrant_core::ticket::Blocker;
use openwarrant_doc::verbs::{self, Reply};
use openwarrant_doc::{Doc, check_new, mint_id, slug_from_title, valid_id};
use sha2::{Digest, Sha256};

use crate::work::{Encoding, Level, Work};

/// What `distinct` says on a carried-over document that reads like another.
pub const DISTINCT: &str = "carried over from 1.x";
/// Where the plan of an upgrade whose commit has not landed is kept, under
/// the git directory.
const PENDING: &str = "openwarrant-upgrade.json";
/// Dirty paths a refusal names before `+N more`.
const SHOWN: usize = 10;

/// The files 1.x shipped and the AGENTS.md templates it rendered.
const MANIFEST: &str = include_str!("upgrade/manifest.txt");
/// The tracked directories whose shipped files are retired.
const SHIPPED_DIRS: [&str; 3] = [".claude/skills", ".claude/hooks", ".opencode/plugins"];
/// A `.gitattributes` comment an earlier `war init` wrote (the lines it
/// writes now are [`crate::ticket::merge::GITATTRIBUTES`]).
const OLD_ATTR_LINES: [&str; 1] =
    ["# (`war merge-ticket`; `war merge-ticket --install` configures this clone)."];

const BEGIN: &str = "<!-- openwarrant:begin -->";
const END: &str = "<!-- openwarrant:end -->";
const PLACEHOLDER: &str = "{{openwarrant_block}}";

#[derive(Debug, Clone, Copy, Default)]
pub struct Opts {
    pub dry_run: bool,
    pub keep_signing: bool,
}

/// One file the upgrade writes (`Some`) or removes (`None`).
type Write = (String, Option<String>);

/// What one run will do.
#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Plan {
    head: String,
    lines: Vec<String>,
    writes: Vec<Write>,
    /// Outside the commit: hook files to remove (absolute) and git config
    /// sections to drop.
    hooks: Vec<String>,
    sections: Vec<String>,
}

impl Plan {
    fn changes(&self) -> usize {
        self.lines
            .iter()
            .filter(|l| !l.starts_with("keep ") && !l.starts_with("history "))
            .count()
    }
}

fn fail(code: u8, rule: &str, text: impl Into<String>) -> Reply {
    Reply::not(code, rule, None, format!("{rule}: {}\n", text.into()))
}

fn git(root: &Path) -> Command {
    let mut c = Command::new("git");
    c.arg("-C").arg(root);
    c.env_remove("SSH_AUTH_SOCK").env_remove("SSH_AGENT_PID");
    // No optional locks: a `git status` that refreshed the index's stat data
    // rewrote `.git/index` as a side effect, so `--dry-run` wrote (plant 405).
    // A write (`add`, `commit`) still takes the locks it needs.
    c.env("GIT_OPTIONAL_LOCKS", "0");
    c.stdin(Stdio::null());
    c
}

/// stdout of a git call that must succeed.
fn git_out(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = git(root)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// A TOML basic string.
fn q(s: &str) -> String {
    toml::Value::String(s.to_owned()).to_string()
}

fn arr(v: &[String]) -> String {
    format!(
        "[{}]",
        v.iter().map(|s| q(s)).collect::<Vec<_>>().join(", ")
    )
}

fn key(k: &str) -> String {
    if !k.is_empty()
        && k.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        k.to_owned()
    } else {
        q(k)
    }
}

/// `war upgrade` in the repository at `root`.
#[must_use]
pub fn run(root: &Path, opts: Opts) -> Reply {
    if git_out(root, &["rev-parse", "--git-dir"]).is_err() {
        return fail(1, "upgrade.no-git", "not a git repository");
    }
    let config = root.join(openwarrant_doc::work::CONFIG);
    let Ok(text) = std::fs::read_to_string(&config) else {
        return fail(
            1,
            "upgrade.no-config",
            "no openwarrant.toml here; `war init --format 2` sets up a new repository",
        );
    };
    let head = git_out(root, &["rev-parse", "HEAD"])
        .map(|h| h.trim().to_owned())
        .unwrap_or_default();
    let pending = pending_path(root);
    let dirty = match dirty_paths(root) {
        Ok(d) => d,
        Err(e) => return fail(2, "upgrade.git", e),
    };
    // An upgrade whose commit did not land: its own changes are allowed,
    // and only those.
    if let Some(p) = pending.as_deref().and_then(read_pending) {
        let unfinished = p.head == head;
        if unfinished && dirty.iter().all(|d| planned(root, &p, d)) {
            if opts.dry_run {
                return Reply::ok(
                    None,
                    format!(
                        "{}dry run: an upgrade's {} changes wait for their commit; nothing written\n",
                        p.lines.iter().map(|l| format!("{l}\n")).collect::<String>(),
                        p.changes()
                    ),
                );
            }
            return apply(root, &p, pending.as_deref());
        }
        if p.head != head && !opts.dry_run {
            let _ = std::fs::remove_file(pending.as_deref().unwrap_or(Path::new("")));
        }
        if unfinished {
            // Name what the upgrade did not write.
            let others: Vec<String> = dirty
                .iter()
                .filter(|d| !planned(root, &p, d))
                .cloned()
                .collect();
            return refuse_dirty(&others);
        }
    }
    if openwarrant_doc::work::is_format2_text(&text) {
        return refresh(root, &text, &dirty, opts);
    }
    if !dirty.is_empty() {
        return refuse_dirty(&dirty);
    }
    let plan = match plan(root, &text, &head, opts) {
        Ok(p) => p,
        Err(r) => return r,
    };
    if opts.dry_run {
        let mut out: String = plan.lines.iter().map(|l| format!("{l}\n")).collect();
        let _ = writeln!(out, "dry run: {} changes; nothing written", plan.changes());
        return Reply::ok(None, out);
    }
    apply(root, &plan, pending.as_deref())
}

/// The question capture files (#515) planned in: installed when `on`, else
/// taken out. A file that does not parse, or is someone else's under the
/// same name, is kept and named.
fn capture(root: &Path, on: bool, p: &mut Plan) {
    let (changes, kept) = openwarrant_doc::capture::plan(root, on);
    for (rel, text) in changes {
        let verb = match (&text, root.join(&rel).exists()) {
            (None, _) => "remove",
            (Some(_), true) => "edit",
            (Some(_), false) => "add",
        };
        p.lines.push(format!("{verb} {rel}: question capture"));
        p.writes.push((rel, text));
    }
    for k in kept {
        p.lines.push(format!("keep {k}"));
    }
}

/// `war upgrade` in a 2.0 repository: bring the question capture files up
/// to date (or take them out when `[questions] capture = false`), in one
/// commit of those files only. Nothing to do: `already on format 2`.
fn refresh(root: &Path, text: &str, dirty: &[String], opts: Opts) -> Reply {
    let on = text
        .parse::<toml::Table>()
        .ok()
        .and_then(|t| t.get("questions")?.get("capture")?.as_bool())
        != Some(false);
    let mut p = Plan::default();
    capture(root, on, &mut p);
    if p.writes.is_empty() {
        let kept: String = p.lines.iter().map(|l| format!("{l}\n")).collect();
        return Reply::ok(None, format!("{kept}already on format 2\n"));
    }
    let lines: String = p.lines.iter().map(|l| format!("{l}\n")).collect();
    if opts.dry_run {
        return Reply::ok(
            None,
            format!("{lines}dry run: {} changes; nothing written\n", p.changes()),
        );
    }
    let mine: Vec<&String> = dirty
        .iter()
        .filter(|d| p.writes.iter().any(|(w, _)| w == *d))
        .collect();
    if !mine.is_empty() {
        let mine: Vec<String> = mine.into_iter().cloned().collect();
        return refuse_dirty(&mine);
    }
    if let Err(r) = openwarrant_doc::capture::apply(root, &p.writes) {
        return fail(1, "upgrade.io", r.detail);
    }
    let paths: Vec<&str> = p.writes.iter().map(|(w, _)| w.as_str()).collect();
    let git = openwarrant_doc::Git::new(root);
    match git.commit_paths(&paths, "war upgrade: question capture files") {
        Ok(true) => {
            let sha = git_out(root, &["rev-parse", "--short", "HEAD"])
                .map(|s| s.trim().to_owned())
                .unwrap_or_default();
            Reply::ok(
                None,
                format!(
                    "{lines}question capture updated: {} changes in commit {sha}; undo: git revert {sha}\n",
                    p.changes()
                ),
            )
        }
        _ => Reply::not(
            1,
            "upgrade.commit",
            None,
            format!("{lines}upgrade.commit: git commit refused; the changes are in the tree\n"),
        ),
    }
}

/// `upgrade.dirty`, naming up to [`SHOWN`] paths.
fn refuse_dirty(dirty: &[String]) -> Reply {
    let mut shown: Vec<&str> = dirty.iter().take(SHOWN).map(String::as_str).collect();
    let more = dirty.len().saturating_sub(SHOWN);
    let extra = if more > 0 {
        format!(" (+{more} more)")
    } else {
        String::new()
    };
    shown.sort_unstable();
    fail(
        1,
        "upgrade.dirty",
        format!(
            "the working tree has uncommitted changes: {}{extra}",
            shown.join(", ")
        ),
    )
}

fn pending_path(root: &Path) -> Option<PathBuf> {
    git_out(
        root,
        &["rev-parse", "--path-format=absolute", "--git-path", PENDING],
    )
    .ok()
    .map(|p| PathBuf::from(p.trim()))
}

fn read_pending(path: &Path) -> Option<Plan> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

/// Whether the dirty path `rel` is as the plan leaves it.
fn planned(root: &Path, p: &Plan, rel: &str) -> bool {
    p.writes
        .iter()
        .find(|(path, _)| path == rel)
        .is_some_and(|(_, want)| {
            let have = std::fs::read_to_string(root.join(rel)).ok();
            have == *want
        })
}

/// Paths `git status` reports, untracked files included.
fn dirty_paths(root: &Path) -> Result<Vec<String>, String> {
    let out = git_out(
        root,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
    )?;
    let mut paths = Vec::new();
    let mut it = out.split('\0');
    while let Some(entry) = it.next() {
        if entry.len() < 4 {
            continue;
        }
        let (code, path) = entry.split_at(3);
        paths.push(path.to_owned());
        if code.starts_with('R') || code.starts_with('C') {
            it.next(); // the rename's source
        }
    }
    Ok(paths)
}

// ── applying ───────────────────────────────────────────────────────────────

fn apply(root: &Path, plan: &Plan, pending: Option<&Path>) -> Reply {
    let io = |e: std::io::Error, what: &str| fail(1, "upgrade.io", format!("{what}: {e}"));
    if let Some(p) = pending {
        let json = serde_json::to_string(plan).unwrap_or_default();
        if let Err(e) = std::fs::write(p, json) {
            return io(e, &p.display().to_string());
        }
    }
    for (rel, content) in &plan.writes {
        let path = root.join(rel);
        match content {
            Some(text) => {
                if let Some(dir) = path.parent()
                    && let Err(e) = std::fs::create_dir_all(dir)
                {
                    return io(e, rel);
                }
                if let Err(e) = std::fs::write(&path, text) {
                    return io(e, rel);
                }
            }
            None => {
                if path.exists()
                    && let Err(e) = std::fs::remove_file(&path)
                {
                    return io(e, rel);
                }
                // A directory the removal emptied goes with it; git kept
                // nothing there, so nothing else is lost.
                let mut dir = path.parent();
                while let Some(d) = dir {
                    if d == root || std::fs::remove_dir(d).is_err() {
                        break;
                    }
                    dir = d.parent();
                }
            }
        }
    }
    for hook in &plan.hooks {
        let _ = std::fs::remove_file(hook);
    }
    for section in &plan.sections {
        let _ = git(root)
            .args(["config", "--remove-section", section])
            .output();
    }
    let paths: Vec<&str> = plan.writes.iter().map(|(p, _)| p.as_str()).collect();
    let mut add = git(root);
    add.args(["add", "-A", "--"]).args(&paths);
    if let Err(e) = add.output() {
        return fail(1, "upgrade.git", format!("git add: {e}"));
    }
    let mut message = String::from("war upgrade: OpenWarrant 1.x to format 2\n\n");
    for l in &plan.lines {
        let _ = writeln!(message, "{l}");
    }
    let out = git(root)
        .args(["commit", "-q", "--no-gpg-sign", "-F", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .and_then(|mut child| {
            use std::io::Write as _;
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(message.as_bytes())?;
            }
            child.wait_with_output()
        });
    let lines: String = plan.lines.iter().map(|l| format!("{l}\n")).collect();
    match out {
        Ok(o) if o.status.success() => {
            if let Some(p) = pending {
                let _ = std::fs::remove_file(p);
            }
            let sha = git_out(root, &["rev-parse", "--short", "HEAD"])
                .map(|s| s.trim().to_owned())
                .unwrap_or_default();
            Reply::ok(
                None,
                format!(
                    "{lines}upgraded to format 2: {} changes in commit {sha}; undo: git revert {sha}\n",
                    plan.changes()
                ),
            )
        }
        Ok(o) => {
            let said = format!(
                "{}{}",
                String::from_utf8_lossy(&o.stdout),
                String::from_utf8_lossy(&o.stderr)
            );
            let tail: Vec<&str> = said.lines().rev().take(10).collect();
            let tail: Vec<&str> = tail.into_iter().rev().collect();
            Reply::not(
                1,
                "upgrade.commit",
                None,
                format!(
                    "{lines}upgrade.commit: git commit refused; the changes are in the tree, \
                     and war upgrade resumes from them:\n{}\n",
                    tail.join("\n")
                ),
            )
        }
        Err(e) => fail(1, "upgrade.commit", format!("git commit: {e}")),
    }
}

// ── planning ───────────────────────────────────────────────────────────────

fn plan(root: &Path, text: &str, head: &str, opts: Opts) -> Result<Plan, Reply> {
    let old: toml::Table = text
        .parse()
        .map_err(|e| fail(1, "upgrade.config", format!("openwarrant.toml: {e}")))?;
    let project = old.get("project").and_then(toml::Value::as_table);
    let dir_name = root
        .file_name()
        .map_or_else(|| "work".into(), |n| n.to_string_lossy().into_owned());
    let name = project
        .and_then(|p| p.get("name"))
        .and_then(toml::Value::as_str)
        .unwrap_or(&dir_name)
        .to_owned();
    let ns = project
        .and_then(|p| p.get("namespace"))
        .and_then(toml::Value::as_str)
        .filter(|ns| valid_id(&format!("{ns}-0000")))
        .map_or_else(|| verbs::namespace_from(&name), str::to_owned);
    let signers = allowed_signers(root);
    if opts.keep_signing && signers.is_empty() {
        return Err(fail(
            1,
            "upgrade.keep-signing",
            "--keep-signing needs keys in [signers], and docs/authority/allowed_signers lists none; \
             nothing was changed",
        ));
    }
    let mut p = Plan {
        head: head.to_owned(),
        ..Plan::default()
    };

    // 1. The configuration.
    let mut config = format!(
        "[project]\nname = {}\nnamespace = {}\nformat = 2\n",
        q(&name),
        q(&ns)
    );
    p.lines.push(format!(
        "config openwarrant.toml: [project] name {name}, namespace {ns}, format = 2"
    ));
    if !signers.is_empty() {
        config.push_str("\n[signers]\n");
        for (who, keys) in &signers {
            let _ = writeln!(config, "{} = {}", key(who), arr(keys));
        }
        let names: Vec<&str> = signers.keys().map(String::as_str).collect();
        p.lines.push(format!(
            "config openwarrant.toml: [signers] {} from docs/authority/allowed_signers",
            names.join(", ")
        ));
    }
    // The blind verifier `war done` spawns for agent claims, which every
    // obligation with no command becomes (§4.3). A 1.x `[verify]
    // verifier_argv` spoke the 1.x request protocol and is dropped below.
    if let Some((h, argv)) = openwarrant_doc::verify::detect() {
        config.push_str(&openwarrant_doc::verify::table_text(h, &argv));
        p.lines.push(format!(
            "config openwarrant.toml: [verify] {h}, the blind verifier for agent claims"
        ));
    }
    for (k, v) in &old {
        match (k.as_str(), v) {
            ("project", toml::Value::Table(t)) => {
                for pk in t
                    .keys()
                    .filter(|k| !matches!(k.as_str(), "name" | "namespace"))
                {
                    p.lines
                        .push(format!("drop openwarrant.toml [project] {pk}"));
                }
            }
            (_, toml::Value::Table(_)) => p.lines.push(format!("drop openwarrant.toml [{k}]")),
            (_, toml::Value::Array(a)) if a.iter().all(toml::Value::is_table) => {
                p.lines.push(format!("drop openwarrant.toml [[{k}]]"));
            }
            _ => p.lines.push(format!("drop openwarrant.toml {k}")),
        }
    }

    // 2. The agent blocks.
    blocks(root, &ns, &mut p)?;

    // 3. Open work.
    let done_test = old
        .get("tickets")
        .and_then(|t| t.get("done_test"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned);
    let sign_with: Option<String> =
        (opts.keep_signing).then(|| signers.keys().cloned().collect::<Vec<_>>().join("|"));
    let history = work(
        root,
        &ns,
        done_test.as_deref(),
        sign_with.as_deref(),
        &mut p,
    )?;
    // The records kept in place keep their 1.x meaning: `war check` reads no
    // reference in them (FORMAT-2.0 §12.2 item 4).
    if !history.is_empty() {
        config.push_str(
            "\n[check]\n# 1.x records `war upgrade` kept in place: history, never checked for stale references.\n",
        );
        let _ = writeln!(config, "history = {}", arr(&history));
        p.lines.push(format!(
            "config openwarrant.toml: [check] history {}",
            history.join(", ")
        ));
    }

    // 4. Retired files.
    retired(root, &mut p);

    // 5. Native question capture (#515), into this repository only.
    capture(root, true, &mut p);

    // The configuration is written last, so an interrupted run still reads 1.x.
    p.writes
        .push((openwarrant_doc::work::CONFIG.to_owned(), Some(config)));
    Ok(p)
}

/// `docs/authority/allowed_signers`: principal to `keytype base64` keys.
fn allowed_signers(root: &Path) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let Ok(text) = std::fs::read_to_string(root.join("docs/authority/allowed_signers")) else {
        return out;
    };
    for line in text.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let words: Vec<&str> = line.split_whitespace().collect();
        let Some(at) = words
            .iter()
            .position(|w| w.starts_with("ssh-") || w.starts_with("ecdsa-") || w.starts_with("sk-"))
        else {
            continue;
        };
        let (Some(kind), Some(blob)) = (words.get(at), words.get(at + 1)) else {
            continue;
        };
        if at == 0 {
            continue;
        }
        for who in words[0].split(',').filter(|w| !w.is_empty()) {
            out.entry(who.to_owned())
                .or_default()
                .push(format!("{kind} {blob}"));
        }
    }
    out
}

// ── agent blocks ───────────────────────────────────────────────────────────

/// `text` with each marker block as the placeholder, and the namespace in a
/// Warrant path as its placeholder: what `tools/upgrade-manifest.py` digests.
fn normalize(text: &str, ns: &str) -> String {
    let mut out = text.to_owned();
    while let Some(b) = out.find(BEGIN) {
        let Some(e) = out[b..].find(END).map(|i| b + i) else {
            break;
        };
        out.replace_range(b..e + END.len(), PLACEHOLDER);
    }
    out.replace(
        &format!("warrants/{ns}-WAR-NNNN/"),
        "warrants/{{namespace}}-WAR-NNNN/",
    )
}

/// The 1.x template a normalized AGENTS.md starts with: its length and the
/// commit it came from, longest first.
fn template_prefix(norm: &str) -> Option<(usize, &'static str)> {
    MANIFEST
        .lines()
        .filter_map(|l| {
            let mut w = l.strip_prefix("agents ")?.split(' ');
            Some((w.next()?.parse::<usize>().ok()?, w.next()?, w.next()?))
        })
        .filter(|(n, digest, _)| {
            norm.len() >= *n
                && norm.is_char_boundary(*n)
                && sha256_hex(&norm.as_bytes()[..*n]) == *digest
        })
        .max_by_key(|(n, _, _)| *n)
        .map(|(n, _, c)| (n, c))
}

/// Lines (1-based) outside the block that mention signing.
fn signing_lines(text: &str) -> Vec<usize> {
    let mut inside = false;
    let mut found = vec![];
    for (i, l) in text.lines().enumerate() {
        match l.trim() {
            BEGIN => inside = true,
            END => inside = false,
            _ if !inside && l.to_ascii_lowercase().contains("sign") => found.push(i + 1),
            _ => {}
        }
    }
    found
}

fn block_lines() -> usize {
    verbs::AGENT_BLOCK.lines().count()
}

fn blocks(root: &Path, ns: &str, p: &mut Plan) -> Result<(), Reply> {
    let read = |f: &str| std::fs::read_to_string(root.join(f)).ok();
    let agents = read("AGENTS.md");
    let claude = read("CLAUDE.md");
    let has_block = |t: &Option<String>| t.as_deref().is_some_and(|t| t.contains(BEGIN));
    let broken = |f: &str, r: openwarrant_doc::Refusal| {
        fail(1, "upgrade.block", format!("{f}: {}", r.detail))
    };
    if let Some(old) = &agents {
        let norm = normalize(old, ns);
        let (new, line) = match template_prefix(&norm) {
            Some((n, commit)) => {
                let rest = norm[n..]
                    .replace(PLACEHOLDER, &format!("{BEGIN}\n{END}"))
                    .replace("{{namespace}}", ns);
                let rest = rest.trim_start_matches('\n');
                let new = if rest.trim().is_empty() || rest.trim() == format!("{BEGIN}\n{END}") {
                    verbs::AGENT_BLOCK.to_owned()
                } else {
                    verbs::upsert_block(rest).map_err(|r| broken("AGENTS.md", r))?
                };
                (
                    new,
                    format!(
                        "block AGENTS.md: the 1.x template text (war {commit}) removed; the 2.0 block ({} lines)",
                        block_lines()
                    ),
                )
            }
            None => {
                let new = verbs::upsert_block(old).map_err(|r| broken("AGENTS.md", r))?;
                let how = if old.contains(BEGIN) {
                    "replaces the 1.x block"
                } else {
                    "added"
                };
                (
                    new,
                    format!(
                        "block AGENTS.md: the 2.0 block {how} ({} lines)",
                        block_lines()
                    ),
                )
            }
        };
        if new != *old {
            p.lines.push(line);
            let mentions = signing_lines(&new);
            p.writes.push(("AGENTS.md".into(), Some(new)));
            if !mentions.is_empty() {
                p.lines.push(format!(
                    "keep AGENTS.md: your own lines {} mention signing",
                    mentions
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    }
    if let Some(old) = &claude
        && has_block(&claude)
    {
        let new = verbs::upsert_block(old).map_err(|r| broken("CLAUDE.md", r))?;
        if new != *old {
            p.lines.push(format!(
                "block CLAUDE.md: the 2.0 block replaces the 1.x block ({} lines)",
                block_lines()
            ));
            p.writes.push(("CLAUDE.md".into(), Some(new)));
        }
    }
    if agents.is_none() && !has_block(&claude) {
        p.lines.push(format!(
            "block AGENTS.md: written with the 2.0 block ({} lines)",
            block_lines()
        ));
        p.writes
            .push(("AGENTS.md".into(), Some(verbs::AGENT_BLOCK.to_owned())));
    }
    Ok(())
}

// ── open work ──────────────────────────────────────────────────────────────

/// A `[[done.prove]]` entry: the claim, and its command or agent instruction.
#[derive(Debug, Clone)]
struct Prove {
    claim: String,
    cmd: Option<String>,
    agent: String,
}

/// An open 1.x item on its way to a document.
#[derive(Debug, Default)]
struct Conv {
    old: String,
    place: String,
    title: String,
    body: String,
    owns: Vec<String>,
    after_old: Vec<String>,
    run: Vec<String>,
    prove: Vec<Prove>,
    /// 1.x asked for a person's signature at the end.
    signs: bool,
    lane: bool,
    part_of: Option<String>,
    /// Files leaving the tree with it.
    files: Vec<String>,
}

fn strip_frontmatter(text: &str) -> &str {
    text.strip_prefix("---\n")
        .and_then(|rest| rest.find("\n---\n").map(|i| &rest[i + 5..]))
        .unwrap_or(text)
}

/// `text` without a first `# ` heading line.
fn strip_heading(text: &str) -> String {
    let t = text.trim_start_matches('\n');
    match t.split_once('\n') {
        Some((first, rest)) if first.starts_with("# ") => rest.trim_start_matches('\n').to_owned(),
        None if t.starts_with("# ") => String::new(),
        _ => t.to_owned(),
    }
}

/// Tracked files at or under `rel`.
fn tracked(root: &Path, rel: &str) -> Vec<String> {
    git_out(root, &["ls-files", "-z", "--", rel])
        .map(|s| {
            s.split('\0')
                .filter(|f| !f.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

/// What leaves the tree with an item at `place`: the document, its sibling
/// `<id>/` directory, and the whole directory when it is named for the item.
fn item_files(root: &Path, id: &str, place: &str) -> Vec<String> {
    let path = Path::new(place);
    let parent = path.parent().map(|p| p.to_string_lossy().into_owned());
    let mut files: BTreeSet<String> = tracked(root, place).into_iter().collect();
    if let Some(parent) = &parent {
        if Path::new(parent).file_name().is_some_and(|n| n == id) {
            files.extend(tracked(root, parent));
        } else if !parent.is_empty() {
            files.extend(tracked(root, &format!("{parent}/{id}")));
        }
    }
    files.into_iter().collect()
}

fn field_many(v: Option<&FieldValue>) -> Vec<String> {
    match v {
        Some(FieldValue::One(s)) => vec![s.clone()],
        Some(FieldValue::Many(m)) => m.clone(),
        None => vec![],
    }
}

fn blocker_ticket(b: &Blocker) -> Option<&str> {
    match b {
        Blocker::Ticket { ticket } | Blocker::ItemOf { ticket, .. } => Some(ticket),
        Blocker::Item { .. } => None,
    }
}

/// A Format 1.0 document's own facts: owns, lane, dependencies, tests,
/// sign-off items and obligations.
fn read_document(c: &mut Conv, text: &str, root: &Path, gates: &str) -> BTreeSet<String> {
    let doc = format::parse(text.as_bytes());
    c.owns.extend(field_many(doc.fields.get("paths")));
    c.lane = doc
        .ext
        .get("war.lane")
        .and_then(FieldValue::as_str)
        .is_some_and(|v| v == "true");
    for r in &doc.relations {
        match r.kind.as_str() {
            "depends_on" => c.after_old.push(r.target.id.clone()),
            "part_of" => c.part_of = Some(r.target.id.clone()),
            _ => {}
        }
    }
    c.after_old.extend(field_many(doc.ext.get("x.depends_on")));
    let mut signed = BTreeSet::new();
    for u in &doc.units {
        let field = |k: &str| u.fields.get(k).and_then(FieldValue::as_str);
        match u.record_type.as_str() {
            "check" => {
                if let Some(cmd) = field("run") {
                    c.run.push(cmd.to_owned());
                }
            }
            "milestone" if field("min") == Some("signed") => {
                signed.extend(u.items.iter().filter_map(|i| i.id.clone()));
                c.signs = true;
            }
            "obligation" => c.prove.push(obligation(
                &u.title,
                field("scope"),
                field("evidence"),
                field("gate"),
                root,
                gates,
            )),
            _ => {}
        }
        for i in &u.items {
            if i.level == Some(openwarrant_core::ticks::Level::Signed) {
                signed.extend(i.id.clone());
                c.signs = true;
            }
        }
    }
    let body = doc.body.trim_end();
    let body = body
        .strip_suffix("## Checklist")
        .unwrap_or(body)
        .trim()
        .to_owned();
    c.body = body;
    signed
}

/// A gate's command from `<gates>/<id>@<version>.yaml`'s `argv`.
fn gate_cmd(root: &Path, gates: &str, gate: &str) -> Option<String> {
    let id = gate.trim().trim_matches('`').strip_prefix("gate://")?;
    let text = std::fs::read_to_string(root.join(gates).join(format!("{id}.yaml"))).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix("argv:"))?;
    let argv: Vec<String> = serde_json::from_str(line.trim()).ok()?;
    (!argv.is_empty()).then(|| {
        argv.iter()
            .map(|a| {
                if !a.is_empty()
                    && a.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_./=:@%+,".contains(&b))
                {
                    a.clone()
                } else {
                    format!("'{}'", a.replace('\'', "'\\''"))
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    })
}

fn obligation(
    statement: &str,
    scope: Option<&str>,
    evidence: Option<&str>,
    gate: Option<&str>,
    root: &Path,
    gates: &str,
) -> Prove {
    let statement = statement.trim();
    let claim = match scope.map(str::trim).filter(|s| !s.is_empty()) {
        Some(scope) => format!("{statement}; scope: {scope}"),
        None => statement.to_owned(),
    };
    let cmd = gate.and_then(|g| gate_cmd(root, gates, g));
    let agent = match evidence.map(str::trim).filter(|s| !s.is_empty()) {
        Some(e) => format!("Confirm from the change: {e}"),
        None => format!("Confirm from the change: {statement}"),
    };
    Prove { claim, cmd, agent }
}

/// The obligations of a 1.x assurance atom (`### OBL-NNN — statement`, then
/// `- **scope:**`, `- **evidence:**`, `- **gate:**` bullets).
fn obligations(text: &str, root: &Path, gates: &str) -> Vec<Prove> {
    let mut out = vec![];
    let mut cur: Option<(String, BTreeMap<String, String>)> = None;
    let flush = |cur: &mut Option<(String, BTreeMap<String, String>)>, out: &mut Vec<Prove>| {
        if let Some((st, f)) = cur.take() {
            let get = |k: &str| f.get(k).map(String::as_str);
            out.push(obligation(
                &st,
                get("scope"),
                get("evidence"),
                get("gate"),
                root,
                gates,
            ));
        }
    };
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("### ") {
            flush(&mut cur, &mut out);
            let statement = h
                .split_once(" — ")
                .or_else(|| h.split_once(" - "))
                .map_or(h, |(_, s)| s);
            cur = Some((statement.trim().to_owned(), BTreeMap::new()));
        } else if let Some((_, fields)) = cur.as_mut()
            && let Some(rest) = line.trim().strip_prefix("- **")
            && let Some((k, v)) = rest.split_once(":**")
        {
            fields.insert(k.trim().to_owned(), v.trim().to_owned());
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn work(
    root: &Path,
    ns: &str,
    done_test: Option<&str>,
    sign_with: Option<&str>,
    p: &mut Plan,
) -> Result<Vec<String>, Reply> {
    let Ok(utf8) = Utf8PathBuf::from_path_buf(root.to_path_buf()) else {
        return Err(fail(2, "upgrade.path", "the repository path is not UTF-8"));
    };
    let repo = crate::repo::Repository::open(utf8).map_err(|e| {
        fail(
            2,
            "upgrade.unread",
            format!("the 1.x configuration does not read: {e}; nothing was changed"),
        )
    })?;
    let all = Work::read(&repo);
    if !all.complete() {
        let why = [
            all.unread(crate::work::Source::Tickets),
            all.unread(crate::work::Source::Others),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("; ");
        return Err(fail(
            2,
            "upgrade.unread",
            format!("1.x work could not all be read ({why}); nothing was changed"),
        ));
    }
    let gates = repo.config.paths.gates.clone();
    let mut history: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let mut convs: Vec<Conv> = vec![];
    let mut done_ids: HashSet<String> = HashSet::new();
    for item in all.items() {
        let top = {
            let mut parts = item.place.split('/');
            match (parts.next(), parts.next()) {
                (Some(a), Some(b)) => format!("{a}/{b}"),
                (Some(a), None) => a.to_owned(),
                _ => item.place.clone(),
            }
        };
        if item.encoding == Encoding::ReadInPlace {
            p.lines.push(format!(
                "keep {}: {} is another tool's folder, read in place; left as it is",
                item.place, item.id
            ));
            continue;
        }
        if item.is_done() {
            done_ids.insert(item.id.clone());
            let e = history.entry(top).or_default();
            if item.state == "resolved" {
                e.0 += 1;
            } else {
                e.1 += 1;
            }
            continue;
        }
        let mut c = Conv {
            old: item.id.clone(),
            place: item.place.clone(),
            title: item.title.clone(),
            signs: item.level == Level::Order,
            ..Conv::default()
        };
        let ticket = all.tickets().iter().find(|t| t.manifest.id == item.id);
        if let Some(t) = ticket {
            c.title = t.manifest.title.clone();
            let mut signed = BTreeSet::new();
            if t.format {
                let text = std::fs::read_to_string(&t.intent_path).unwrap_or_default();
                signed = read_document(&mut c, &text, root, &gates);
            } else {
                c.body = strip_heading(&t.intent).trim().to_owned();
            }
            c.after_old.extend(
                t.depends_on
                    .iter()
                    .filter_map(blocker_ticket)
                    .map(str::to_owned),
            );
            let mut done_lines = vec![];
            for i in &t.checklist.items {
                if i.id.as_ref().is_some_and(|id| signed.contains(id)) {
                    continue;
                }
                c.after_old
                    .extend(i.after.iter().filter_map(blocker_ticket).map(str::to_owned));
                if i.done {
                    done_lines.push(format!("- [x] {}", i.text));
                } else {
                    c.prove.push(Prove {
                        claim: i.text.clone(),
                        cmd: None,
                        agent: format!("Confirm from the change that this is done: {}", i.text),
                    });
                }
            }
            if !done_lines.is_empty() {
                let _ = write!(c.body, "\n\nDone in 1.x:\n{}", done_lines.join("\n"));
                c.body = c.body.trim_start().to_owned();
            }
            if let Some(cmd) = done_test
                && !c.run.iter().any(|r| r == cmd)
            {
                c.run.push(cmd.to_owned());
            }
            c.files = if t.format {
                item_files(root, &item.id, &item.place)
            } else {
                let rel = t
                    .dir
                    .strip_prefix(&repo.root)
                    .map_or_else(|_| item.place.clone(), ToString::to_string);
                tracked(root, &rel)
            };
        } else if item.encoding == Encoding::Directory {
            let dir = root.join(&item.place);
            let manifest: toml::Table = std::fs::read_to_string(dir.join("manifest.toml"))
                .ok()
                .and_then(|t| t.parse().ok())
                .unwrap_or_default();
            let atom = |role: &str| -> Option<String> {
                let atoms = manifest.get("atoms")?.as_array()?;
                let path = atoms
                    .iter()
                    .find(|a| a.get("role").and_then(toml::Value::as_str) == Some(role))?
                    .get("path")?
                    .as_str()?;
                std::fs::read_to_string(dir.join(path)).ok()
            };
            if let Some(intent) = atom("intent") {
                c.body = strip_heading(strip_frontmatter(&intent)).trim().to_owned();
            }
            if let Some(assurance) = atom("assurance") {
                c.prove
                    .extend(obligations(strip_frontmatter(&assurance), root, &gates));
            }
            if let Some(scope) = std::fs::read_to_string(dir.join("scope.toml"))
                .ok()
                .and_then(|t| t.parse::<toml::Table>().ok())
            {
                for s in scope
                    .get("scope")
                    .and_then(toml::Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    if let Some(g) = s.get("path_glob").and_then(toml::Value::as_str) {
                        c.owns.push(g.to_owned());
                    }
                }
            }
            c.files = tracked(root, &item.place);
        } else {
            let text = std::fs::read_to_string(root.join(&item.place)).unwrap_or_default();
            read_document(&mut c, &text, root, &gates);
            c.files = item_files(root, &item.id, &item.place);
        }
        convs.push(c);
    }
    for (dir, (resolved, done)) in &history {
        let mut what = vec![];
        if *resolved > 0 {
            what.push(format!(
                "{resolved} resolved Warrant{}",
                if *resolved == 1 { "" } else { "s" }
            ));
        }
        if *done > 0 {
            what.push(format!(
                "{done} finished item{}",
                if *done == 1 { "" } else { "s" }
            ));
        }
        let one = resolved + done == 1;
        p.lines.push(format!(
            "history {dir}: {} kept in place as 1.x history; nothing in {} blocks or asks",
            what.join(" and "),
            if one { "it" } else { "them" }
        ));
    }
    write_docs(root, ns, convs, &done_ids, sign_with, p)?;
    Ok(history.into_keys().collect())
}

fn header(id: &str, c: &Conv, after: &[String], distinct: bool, sign: Option<&str>) -> String {
    let mut h = format!("id = {}\ntitle = {}\n", q(id), q(c.title.trim()));
    if !c.owns.is_empty() {
        let _ = writeln!(h, "owns = {}", arr(&c.owns));
    }
    if !after.is_empty() {
        let _ = writeln!(h, "after = {}", arr(after));
    }
    if distinct {
        let _ = writeln!(h, "distinct = {}", q(DISTINCT));
    }
    h.push_str("[done]\n");
    if !c.run.is_empty() {
        let _ = writeln!(h, "run = {}", arr(&c.run));
    }
    if let Some(s) = sign {
        let _ = writeln!(h, "sign = {}", arr(&[s.to_owned()]));
    }
    for pr in &c.prove {
        let _ = writeln!(h, "[[done.prove]]\nclaim = {}", q(&pr.claim));
        match &pr.cmd {
            Some(cmd) => {
                let _ = writeln!(h, "cmd = {}", q(cmd));
            }
            None => {
                let _ = writeln!(h, "agent = {}", q(&pr.agent));
            }
        }
    }
    h
}

fn write_docs(
    root: &Path,
    ns: &str,
    mut convs: Vec<Conv>,
    done_ids: &HashSet<String>,
    sign_with: Option<&str>,
    p: &mut Plan,
) -> Result<(), Reply> {
    // A lane's paths go to its first open item; the lane itself folds away.
    let mut lane_owner: BTreeMap<String, usize> = BTreeMap::new();
    let lanes: BTreeMap<String, Vec<String>> = convs
        .iter()
        .filter(|c| c.lane)
        .map(|c| (c.old.clone(), c.owns.clone()))
        .collect();
    let in_lane = |c: &Conv| {
        c.part_of
            .as_ref()
            .filter(|l| lanes.contains_key(*l))
            .cloned()
    };
    // Order each lane's items so one never comes before what it waits on.
    let order: Vec<usize> = {
        let mut idx: Vec<usize> = (0..convs.len()).collect();
        idx.sort_by_key(|&i| convs[i].after_old.len());
        idx
    };
    for &i in &order {
        if let Some(lane) = in_lane(&convs[i])
            && !lane_owner.contains_key(&lane)
        {
            let paths = lanes[&lane].clone();
            convs[i].owns.extend(paths);
            lane_owner.insert(lane, i);
        }
    }
    let folded: BTreeSet<String> = lanes
        .keys()
        .filter(|l| lane_owner.contains_key(*l))
        .cloned()
        .collect();

    let mut taken: HashSet<String> = HashSet::new();
    let mut ids: BTreeMap<String, String> = BTreeMap::new();
    for c in convs.iter().filter(|c| !folded.contains(&c.old)) {
        let id = mint_id(ns, &c.title, "war upgrade", &c.old, &taken);
        taken.insert(id.clone());
        ids.insert(c.old.clone(), id);
    }
    let work_dir = "work";
    let mut slugs: HashSet<String> = HashSet::new();
    let mut written_own: Vec<Doc> = vec![];
    for c in &convs {
        if folded.contains(&c.old) {
            let owner = &convs[lane_owner[&c.old]];
            p.lines.push(format!(
                "fold {} (lane {}): its paths go to {}",
                c.place, c.title, ids[&owner.old]
            ));
            for f in &c.files {
                p.writes.push((f.clone(), None));
            }
            continue;
        }
        let id = ids[&c.old].clone();
        let mut after: Vec<String> = vec![];
        let mut notes: Vec<String> = vec![];
        for dep in &c.after_old {
            if let Some(new) = ids.get(dep) {
                if !after.contains(new) && *new != id {
                    after.push(new.clone());
                }
            } else if let Some(owner) = lane_owner.get(dep) {
                let new = &ids[&convs[*owner].old];
                if !after.contains(new) && *new != id {
                    after.push(new.clone());
                }
            } else if !done_ids.contains(dep) {
                notes.push(format!(
                    "1.x said it waits on {dep}, which is not open work here."
                ));
            }
        }
        let mut c2 = Conv {
            owns: c.owns.clone(),
            run: c.run.clone(),
            prove: c.prove.clone(),
            title: c.title.clone(),
            ..Conv::default()
        };
        if c2.run.is_empty() && c2.prove.is_empty() {
            c2.prove.push(Prove {
                claim: c.title.trim().to_owned(),
                cmd: None,
                agent: format!(
                    "Confirm from the change that it does what the title says: {}",
                    c.title.trim()
                ),
            });
        }
        let sign = sign_with.filter(|_| c.signs);
        let mut slug = slug_from_title(&c.title);
        let base = slug.clone();
        let mut n = 2;
        while slugs.contains(&slug) || root.join(work_dir).join(format!("{slug}.md")).exists() {
            slug = format!("{base}-{n}");
            n += 1;
        }
        slugs.insert(slug.clone());
        let mut distinct = false;
        let mut detail = String::new();
        let doc = loop {
            let mut body = String::new();
            if !c.body.is_empty() {
                let _ = write!(body, "{}\n\n", c.body);
            }
            for note in &notes {
                let _ = write!(body, "{note}\n\n");
            }
            let head = header(&id, &c2, &after, distinct, sign);
            let parse = |text: &str| {
                Doc::parse(text).map_err(|r| {
                    fail(
                        1,
                        "upgrade.document",
                        format!("{}: {}: {}", c.place, r.code, r.detail),
                    )
                })
            };
            // Similarity is judged on the item's own words, not the pointer
            // every carried-over document shares.
            let own = parse(&format!("+++\n{head}+++\n{body}"))?;
            let _ = writeln!(
                body,
                "Carried over from 1.x {} ({}); the upgrade commit removed it from the tree, \
                 and git log shows it.",
                c.old, c.place
            );
            let text = format!("+++\n{head}+++\n{body}");
            let doc = parse(&text)?;
            match check_new(&own, &written_own, &[]) {
                Ok(()) => break (doc, own, text),
                Err(r) if r.code == "new.similar" && !distinct => {
                    distinct = true;
                    let other = r.other.clone().unwrap_or_default();
                    detail = format!("; reads like {other}, so distinct = \"{DISTINCT}\"");
                }
                Err(r) if r.code == "new.owns-overlap" => {
                    let other = written_own
                        .iter()
                        .find(|d| Some(d.name()) == r.other.as_deref());
                    let theirs: Vec<String> = other
                        .map(|d| d.owns().into_iter().map(str::to_owned).collect())
                        .unwrap_or_default();
                    let (kept, dropped): (Vec<String>, Vec<String>) =
                        c2.owns.iter().cloned().partition(|g| {
                            !theirs.iter().any(|t| openwarrant_doc::globs_overlap(g, t))
                        });
                    c2.owns = kept;
                    notes.push(format!(
                        "1.x gave it these paths too, which {} owns: {}.",
                        r.other.clone().unwrap_or_default(),
                        dropped.join(", ")
                    ));
                    let _ = write!(
                        detail,
                        "; owns {} stays with {}",
                        dropped.join(", "),
                        r.other.clone().unwrap_or_default()
                    );
                }
                Err(r) => {
                    return Err(fail(
                        1,
                        "upgrade.document",
                        format!("{}: {}: {}", c.place, r.code, r.detail),
                    ));
                }
            }
        };
        let (doc, own, text) = doc;
        if let Err(r) = doc.validate(true) {
            return Err(fail(
                1,
                "upgrade.document",
                format!("{}: {}: {}", c.place, r.code, r.detail),
            ));
        }
        let rel = format!("{work_dir}/{slug}.md");
        let signs = if c.signs && sign.is_none() {
            "; 1.x wanted a person at the end, not carried over"
        } else if sign.is_some() {
            "; sign kept (--keep-signing)"
        } else {
            ""
        };
        p.lines.push(format!(
            "new {rel} ({id}) from {} {}{detail}{signs}",
            c.old, c.place
        ));
        written_own.push(own);
        p.writes.push((rel, Some(text)));
        for f in &c.files {
            p.writes.push((f.clone(), None));
        }
    }
    Ok(())
}

// ── retired files ──────────────────────────────────────────────────────────

fn retired(root: &Path, p: &mut Plan) {
    let shipped: HashSet<(&str, &str)> = MANIFEST
        .lines()
        .filter_map(|l| {
            let mut w = l.strip_prefix("file ")?.splitn(2, ' ');
            Some((w.next()?, w.next()?))
        })
        .collect();
    let paths: HashSet<&str> = shipped.iter().map(|(_, p)| *p).collect();
    for dir in SHIPPED_DIRS {
        for f in tracked(root, dir) {
            let Ok(bytes) = std::fs::read(root.join(&f)) else {
                continue;
            };
            if shipped.contains(&(sha256_hex(&bytes).as_str(), f.as_str())) {
                p.lines.push(format!("remove {f}: a file 1.x shipped"));
                p.writes.push((f, None));
            } else if paths.contains(f.as_str()) {
                p.lines.push(format!(
                    "keep {f}: it differs from every version 1.x shipped, so it is yours"
                ));
            }
        }
    }
    // .gitattributes: the merge lines `war init` wrote.
    if let Ok(text) = std::fs::read_to_string(root.join(".gitattributes"))
        && !tracked(root, ".gitattributes").is_empty()
    {
        let ours: HashSet<&str> = crate::ticket::merge::GITATTRIBUTES
            .lines()
            .chain(OLD_ATTR_LINES)
            .map(str::trim)
            .collect();
        let kept: Vec<&str> = text.lines().filter(|l| !ours.contains(l.trim())).collect();
        let removed = text.lines().count() - kept.len();
        if removed > 0 {
            if kept.iter().all(|l| l.trim().is_empty()) {
                p.lines.push(format!(
                    "remove .gitattributes: only the {removed} 1.x merge lines were in it"
                ));
                p.writes.push((".gitattributes".into(), None));
            } else {
                p.lines.push(format!(
                    "edit .gitattributes: the {removed} 1.x merge lines removed"
                ));
                let mut t = kept.join("\n");
                t.push('\n');
                p.writes.push((".gitattributes".into(), Some(t)));
            }
        }
    }
    // Outside the commit: the 1.x commit trigger and merge driver.
    if let Ok(hook) = git_out(
        root,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "hooks/post-commit",
        ],
    ) {
        let hook = hook.trim().to_owned();
        if std::fs::read_to_string(&hook)
            .is_ok_and(|t| t.contains(crate::ticket::checks::HOOK_MARK))
        {
            p.lines
                .push("remove the post-commit hook: the 1.x commit trigger".into());
            p.hooks.push(hook);
        }
    }
    let section = format!("merge.{}", crate::ticket::merge::DRIVER);
    if git_out(
        root,
        &[
            "config",
            "--local",
            "--get-regexp",
            &format!("^{section}\\."),
        ],
    )
    .is_ok_and(|s| !s.trim().is_empty())
    {
        p.lines
            .push(format!("unset git config {section}: the 1.x merge driver"));
        p.sections.push(section);
    }
    if std::fs::read_to_string(root.join(".github/workflows/openwarrant.yml"))
        .is_ok_and(|t| t.contains("war check --changed"))
    {
        p.lines.push(
            "keep .github/workflows/openwarrant.yml: it runs 1.x `war check --changed`; \
             make it `war check`"
                .into(),
        );
    }
}

// ── convert once (#523) ────────────────────────────────────────────────────

/// `war upgrade --from <kind> [--path P] [--dry-run]` in a 2.0 repository:
/// the open Beads, OpenSpec or Spec Kit work as `work/*.md` documents, in one
/// commit. The source is the kind's `[[import]]` entry unless `--path` names
/// one. Ids are derived from the source's, so a document already written or
/// already closed is left alone. Refused, writing nothing, by the readers'
/// rules.
#[must_use]
pub fn from(root: &Path, kind: &str, path: Option<&str>, dry_run: bool) -> Reply {
    use crate::interop::f2;
    let Ok(repo) = openwarrant_doc::work::Repo::open(root) else {
        return fail(1, "upgrade.no-config", "no readable openwarrant.toml here");
    };
    if !openwarrant_doc::work::is_format2(root) {
        return fail(
            1,
            "import.not-format-2",
            "this repository is on 1.x; `war upgrade` moves it to 2.0 first, and `war admin import` reads these formats into 1.x",
        );
    }
    if !f2::KINDS.contains(&kind) {
        return f2::refused(&[crate::interop::Fault::new(
            "import.kind-unknown",
            kind,
            0,
            format!("kind {kind:?} is not one of {}", f2::KINDS.join(", ")),
        )]);
    }
    let chosen = match path {
        Some(p) => p.to_owned(),
        None => match f2::sources(&repo.config) {
            Ok(s) => match s.into_iter().find(|s| s.kind == kind) {
                Some(s) => s.path,
                None => {
                    return fail(
                        1,
                        "import.no-source",
                        format!("no [[import]] of kind {kind} in openwarrant.toml; give --path"),
                    );
                }
            },
            Err(f) => return f2::refused(&f),
        },
    };
    let docs = match f2::read(root, repo.ns(), kind, &chosen) {
        Ok((d, _)) => d,
        Err(f) => return f2::refused(&f),
    };
    let idx = match repo.index() {
        Ok(i) => i,
        Err(r) => return verbs::refused(r),
    };
    let mut p = Plan::default();
    let dir = repo.work_dir().to_owned();
    for mut doc in docs {
        let id = doc.id().unwrap_or_default().to_owned();
        let title = doc.title().unwrap_or_default().to_owned();
        if idx.archived.contains_key(&id) && !idx.chains.contains(&id) {
            p.lines
                .push(format!("keep {id}: already closed in the record"));
            continue;
        }
        let mut rel = format!("{dir}/{}.md", doc.slug);
        match Doc::read(&root.join(&rel)) {
            Ok(old) if old.id() == Some(id.as_str()) => {
                p.lines.push(format!("keep {rel}: {id} is already here"));
                continue;
            }
            _ if root.join(&rel).exists() => {
                doc.slug = format!("{}-{}", doc.slug, id.to_ascii_lowercase());
                rel = format!("{dir}/{}.md", doc.slug);
            }
            _ => {}
        }
        p.lines.push(format!("write {rel}: {id} {title}"));
        p.writes.push((rel, Some(doc.render())));
    }
    let lines: String = p.lines.iter().map(|l| format!("{l}\n")).collect();
    if dry_run {
        return Reply::ok(
            None,
            format!("{lines}dry run: {} changes; nothing written\n", p.changes()),
        );
    }
    if p.writes.is_empty() {
        return Reply::ok(None, format!("{lines}nothing to convert\n"));
    }
    let dirty = match dirty_paths(root) {
        Ok(d) => d,
        Err(e) => return fail(2, "upgrade.git", e),
    };
    let mine: Vec<String> = dirty
        .into_iter()
        .filter(|d| p.writes.iter().any(|(w, _)| w == d))
        .collect();
    if !mine.is_empty() {
        return refuse_dirty(&mine);
    }
    if let Err(r) = openwarrant_doc::capture::apply(root, &p.writes) {
        return fail(1, "upgrade.io", r.detail);
    }
    let paths: Vec<&str> = p.writes.iter().map(|(w, _)| w.as_str()).collect();
    match openwarrant_doc::Git::new(root).commit_paths(&paths, &format!("war upgrade: from {kind}"))
    {
        Ok(true) => {
            let sha = git_out(root, &["rev-parse", "--short", "HEAD"])
                .map(|s| s.trim().to_owned())
                .unwrap_or_default();
            Reply::ok(
                None,
                format!(
                    "{lines}converted {} documents in commit {sha}; undo: git revert {sha}\n",
                    p.writes.len()
                ),
            )
        }
        _ => Reply::not(
            1,
            "upgrade.commit",
            None,
            format!("{lines}upgrade.commit: git commit refused; the changes are in the tree\n"),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every file under `dir`, relative to `root`, with its bytes.
    fn files_under(root: &Path, dir: &str) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut todo = vec![root.join(dir)];
        while let Some(d) = todo.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    todo.push(p);
                } else if let (Ok(rel), Ok(bytes)) = (p.strip_prefix(root), std::fs::read(&p)) {
                    out.push((rel.to_string_lossy().replace('\\', "/"), bytes));
                }
            }
        }
        out
    }

    /// This repository is the Claude Code plugin's source, and its plugin is
    /// Format 2.0's: no file it ships under the directories `war upgrade`
    /// retires is a file 1.x shipped, so upgrading this repository keeps the
    /// plugin. The refusal beside it: a 1.x-era fixture of the same kind is
    /// in the manifest, so the same lookup does find what 1.x shipped.
    #[test]
    fn no_file_this_repository_ships_is_a_file_1x_shipped() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let line = |rel: &str, bytes: &[u8]| format!("file {} {rel}", sha256_hex(bytes));
        let shipped: Vec<_> = SHIPPED_DIRS
            .iter()
            .flat_map(|d| files_under(&root, d))
            .collect();
        assert!(
            shipped
                .iter()
                .any(|(r, _)| r == ".claude/skills/war/SKILL.md"),
            "the walk found the plugin: {:?}",
            shipped.iter().map(|(r, _)| r).collect::<Vec<_>>()
        );
        for (rel, bytes) in &shipped {
            assert!(
                !MANIFEST.lines().any(|l| l == line(rel, bytes)),
                "{rel} is in upgrade/manifest.txt, so war upgrade would remove it"
            );
        }
        let fixture =
            root.join("conformance/fixtures/upgrade/alpha7/dot-claude/skills/war/SKILL.md");
        let old = std::fs::read(fixture).unwrap();
        assert!(
            MANIFEST
                .lines()
                .any(|l| l == line(".claude/skills/war/SKILL.md", &old)),
            "the 1.x war skill is in the manifest"
        );
    }

    #[test]
    fn every_template_in_the_manifest_is_recognized_and_owner_text_is_not() {
        let current = include_str!("../templates/AGENTS.md.tmpl");
        let rendered = crate::init::render_agents_md("ZQX");
        let norm = normalize(&rendered, "ZQX");
        assert_eq!(norm, normalize(current, "ZQX"));
        let (n, _) = template_prefix(&norm).expect("the current template is 1.x's");
        assert_eq!(n, norm.len());
        // Owner text after the template is the remainder.
        let more = format!("{rendered}\n## Ours\nKeep this.\n");
        let norm = normalize(&more, "ZQX");
        let (n, _) = template_prefix(&norm).unwrap();
        assert_eq!(&norm[n..], "\n## Ours\nKeep this.\n");
        // An edit inside the template text is not 1.x's.
        let edited = rendered.replacen("Ordinary", "Our ordinary", 1);
        assert!(template_prefix(&normalize(&edited, "ZQX")).is_none());
        assert!(template_prefix("# Mine\n").is_none());
    }

    #[test]
    fn obligations_map_to_claims_with_a_command_or_an_agent() {
        let text = "# Assurance\n\n### OBL-001 — it builds\n- **scope:** the crate.\n- **evidence:** exit status.\n- **gate:** `gate://nope@1.0.0`\n\n### OBL-002 — refuses a repeat\n- **scope:** one charge.\n";
        let got = obligations(text, Path::new("/nonexistent"), "docs/gates");
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].claim, "it builds; scope: the crate.");
        assert_eq!(got[0].cmd, None, "an unknown gate is no command");
        assert_eq!(got[0].agent, "Confirm from the change: exit status.");
        assert_eq!(got[1].claim, "refuses a repeat; scope: one charge.");
        assert_eq!(got[1].agent, "Confirm from the change: refuses a repeat");
    }

    #[test]
    fn allowed_signers_reads_keys_and_skips_comments() {
        let dir = std::env::temp_dir().join(format!("ow-upgrade-signers-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("docs/authority")).unwrap();
        std::fs::write(
            dir.join("docs/authority/allowed_signers"),
            "# a comment\ncasey,ops namespaces=\"git\" ssh-ed25519 AAAAkey casey@x\nbroken line\n",
        )
        .unwrap();
        let s = allowed_signers(&dir);
        assert_eq!(s["casey"], vec!["ssh-ed25519 AAAAkey".to_owned()]);
        assert_eq!(s["ops"], vec!["ssh-ed25519 AAAAkey".to_owned()]);
        assert_eq!(s.len(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// The status a dry run reads leaves `.git/index` byte for byte; the same
    /// status with optional locks on rewrites it (plant 405).
    #[test]
    fn the_status_a_dry_run_reads_leaves_the_index_alone() {
        let dir = std::env::temp_dir().join(format!("ow-upgrade-locks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sh = |args: &[&str]| {
            let out = Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@localhost"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .env_remove("SSH_AUTH_SOCK")
                .env_remove("SSH_AGENT_PID")
                .env_remove("GIT_OPTIONAL_LOCKS")
                .stdin(Stdio::null())
                .output()
                .unwrap();
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        sh(&["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "a\n").unwrap();
        sh(&["add", "-A"]);
        sh(&["commit", "-qm", "seed"]);
        // The same bytes with another mtime: a status that may refresh the
        // index's stat data rewrites it.
        let when =
            std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000_000);
        std::fs::File::options()
            .write(true)
            .open(dir.join("a.txt"))
            .unwrap()
            .set_modified(when)
            .unwrap();
        let index = dir.join(".git/index");
        let before = std::fs::read(&index).unwrap();
        assert_eq!(dirty_paths(&dir).unwrap(), Vec::<String>::new());
        assert_eq!(
            std::fs::read(&index).unwrap(),
            before,
            "the read rewrote .git/index"
        );
        sh(&["status", "--porcelain"]);
        assert_ne!(
            std::fs::read(&index).unwrap(),
            before,
            "the refusal: optional locks on, it is rewritten"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_header_reads_back_and_validates() {
        let c = Conv {
            title: "Export \"CSV\"".into(),
            owns: vec!["src/**".into()],
            run: vec!["make test".into()],
            prove: vec![Prove {
                claim: "a claim".into(),
                cmd: None,
                agent: "check it".into(),
            }],
            ..Conv::default()
        };
        let text = format!(
            "+++\n{}+++\nBody.\n",
            header("LD-7K3Q", &c, &["LD-AAAA".into()], true, None)
        );
        let doc = Doc::parse(&text).unwrap();
        doc.validate(true).unwrap();
        assert_eq!(doc.title(), Some("Export \"CSV\""));
        assert_eq!(doc.distinct(), Some(DISTINCT));
        assert!(!text.contains("sign"));
    }

    #[test]
    fn signing_lines_skip_the_block() {
        let t = "A person signs.\n<!-- openwarrant:begin -->\nnever sign\n<!-- openwarrant:end -->\nok\n";
        assert_eq!(signing_lines(t), vec![1]);
    }
}
