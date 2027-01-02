// SPDX-License-Identifier: Apache-2.0
//! The Format 2.0 front end (#517 stage 3, `docs/format/FORMAT-2.0.md` §14).
//!
//! A repository is on 2.0 when `openwarrant.toml` says `[project] format = 2`.
//! There, `war` parses this file's verbs and nothing of 1.x runs. Elsewhere
//! 1.x is untouched, except that the 2.0-only verbs (`take`, `log`, `drop`,
//! and `new` or `ls` with a 2.0-only flag) refuse in one line naming
//! `war upgrade`. `war new "<title>"` and `war ls` keep their 1.x meaning in a
//! 1.x repository.
//!
//! The logic is `openwarrant_doc::verbs`; this file parses and prints. The
//! MCP server (`mcp/v2.rs`) calls [`exec`] too, so both say the same bytes.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use camino::Utf8Path;
use clap::{Parser, Subcommand};
use openwarrant_doc::ask::{Via, Wait};
use openwarrant_doc::lease;
use openwarrant_doc::verbs::{self, NewArgs, Reply};
use openwarrant_doc::work::{self, Repo};

#[derive(Parser)]
#[command(
    name = "war",
    about = "OpenWarrant 2.0: one document per unit of work (work/*.md).",
    version = crate::build_identity::version_text(),
    disable_help_subcommand = true,
    after_help = "Every command takes --json (one oh.war/report/v1 envelope) and --root <ROOT>."
)]
struct Cli2 {
    /// One JSON envelope on stdout.
    #[arg(long, global = true, hide = true)]
    json: bool,
    /// The repository (default: the nearest openwarrant.toml).
    #[arg(long, global = true, value_name = "ROOT", hide = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Write a document (refusing duplicates) and take it.
    New {
        title: String,
        /// A path glob this work may change (repeat).
        #[arg(long, value_name = "GLOB")]
        owns: Vec<String>,
        /// A command that must pass to finish (repeat), beside
        /// openwarrant.toml's `[done] run`, which runs before every item's own.
        #[arg(long, value_name = "CMD")]
        done: Vec<String>,
        /// A rule a blind verifier must find true on the finished tree (repeat).
        #[arg(long, value_name = "CLAIM")]
        prove: Vec<String>,
        /// A blind verifier reviews the finished work.
        #[arg(long)]
        review: bool,
        /// A prerequisite document (repeat).
        #[arg(long, value_name = "ID")]
        after: Vec<String>,
        /// Write it without taking it.
        #[arg(long, conflicts_with = "worktree")]
        open: bool,
        /// Why this is not a duplicate of a similar document.
        #[arg(long, value_name = "WHY")]
        distinct: Option<String>,
        /// Take it in a new worktree (default: beside this checkout).
        #[arg(long, value_name = "PATH", num_args = 0..=1)]
        worktree: Option<Option<PathBuf>>,
        /// The release: done only when every acceptance requirement is
        /// observed PASS on its tree (`war accept`).
        #[arg(long, conflicts_with = "objective")]
        release: bool,
        /// An objective: `war next` shows it above the work, never as the
        /// item to work on.
        #[arg(long)]
        objective: bool,
        /// A handoff: the one file an implementer works from. Its objective
        /// and numbered items (`## 1. Title`), each with `check:` lines;
        /// written open, from a template `war check` refuses until filled.
        #[arg(long, conflicts_with_all = ["release", "objective", "done", "worktree"])]
        handoff: bool,
    },
    /// The current item of each open handoff, with the checks the release
    /// tag runs and the spec sections it links. Writes nothing.
    Brief {
        /// Every open handoff whole.
        #[arg(long)]
        all: bool,
    },
    /// The item to work on, whole: objectives, the spec index and open work,
    /// and last the item with the spec sections it links to (`work/next`
    /// prints the same with no install).
    Next {
        /// Every spec/*.md whole instead of the index.
        #[arg(long)]
        full: bool,
    },
    /// Take open work; prints the document and its context.
    Take {
        id: String,
        #[arg(long, value_name = "PATH", num_args = 0..=1)]
        worktree: Option<Option<PathBuf>>,
        /// Reprint what this session was already given.
        #[arg(long)]
        full: bool,
    },
    /// Evaluate [done], after openwarrant.toml's [done] run: close it, or
    /// say what fails or waits. With no id and nothing held: every handoff
    /// whose items all have a `- done` line under them, and every ticket
    /// whose last `## Progress` line says done, in order.
    Done {
        id: Option<String>,
        /// How long to wait for a verifier or `run` commands still going
        /// (90s, 20m; 0 does not wait); default: close to the harness's
        /// limit on one command.
        #[arg(long, value_name = "DURATION", value_parser = wait)]
        wait: Option<u64>,
    },
    /// Open work, its derived state, and the next ready item.
    Ls {
        /// Order by `after` and show each document's prerequisites.
        #[arg(long)]
        graph: bool,
        /// Show what each taken document has used.
        #[arg(long)]
        usage: bool,
        #[arg(long)]
        full: bool,
    },
    /// Finished work: all of it, matching words, or one id's events.
    Log {
        #[arg(value_name = "WORDS|ID")]
        query: Vec<String>,
        #[arg(long)]
        full: bool,
    },
    /// Close work as dropped, with the reason.
    Drop { id: String, why: String },
    /// Work a document in a fresh agent session, and wait for it.
    Run {
        id: String,
        /// How long to wait for the run (90s, 20m); default: close to the
        /// harness's limit on one command. 0: start it in its own worktree
        /// and return, for runs side by side.
        #[arg(long, value_name = "DURATION", value_parser = wait)]
        wait: Option<u64>,
    },
    /// The owner's acceptance list: what war observed on the integrated
    /// branch, and each requirement's checks. Adding a check is free;
    /// dropping one, or accepting one whose files changed, needs the blind
    /// verifier, or with it off is recorded and named.
    Accept {
        /// A requirement (AC-3); none: every requirement.
        id: Option<String>,
        /// Add a command check: it must exit 0 on the integrated branch.
        #[arg(long, value_name = "CMD", conflicts_with = "agent")]
        cmd: Option<String>,
        /// Add an instruction a blind verifier carries out at release.
        #[arg(long, value_name = "TEXT")]
        agent: Option<String>,
        /// A file the check depends on (repeat): a later change to it is a
        /// change to the check.
        #[arg(long, value_name = "PATH", requires = "cmd")]
        file: Vec<String>,
        /// Drop check N (the verifier's PASS; off, recorded and named).
        #[arg(long, value_name = "N", conflicts_with_all = ["cmd", "agent", "confirm"])]
        drop: Option<usize>,
        /// Keep check N with its changed files (as --drop).
        #[arg(long, value_name = "N", conflicts_with_all = ["cmd", "agent"])]
        confirm: Option<usize>,
        /// Why, for --drop and --confirm.
        #[arg(long, value_name = "WHY")]
        why: Option<String>,
        /// How long to wait for a review (90s, 20m; 0 does not wait).
        #[arg(long, value_name = "DURATION", value_parser = wait)]
        wait: Option<u64>,
    },
    /// Ask the orchestrator a question and wait for its answer.
    Ask {
        #[arg(required_unless_present = "resume")]
        question: Option<String>,
        /// An option, `Label` or `Label: description` (repeat).
        #[arg(long = "option", value_name = "OPTION")]
        options: Vec<String>,
        /// The option you recommend.
        #[arg(long, value_name = "LABEL")]
        recommended: Option<String>,
        /// `human`: only the owner may answer.
        #[arg(long = "for", value_name = "any|human", default_value = "any")]
        for_: String,
        /// A short tag shown before the question.
        #[arg(long, value_name = "TAG", default_value = "")]
        header: String,
        /// Several options may be chosen.
        #[arg(long)]
        multi: bool,
        /// The work item it is about (default: the one this session holds).
        #[arg(long, value_name = "ID")]
        work: Option<String>,
        /// How long to block (90s, 20m, 2h); default: close to the harness's
        /// limit on one command.
        #[arg(long, value_name = "DURATION", value_parser = duration)]
        wait: Option<u64>,
        /// A question already asked.
        #[arg(long, value_name = "QID", conflicts_with = "question")]
        resume: Option<String>,
    },
    /// Pending questions from every live worker, and who answers them.
    Questions {
        /// Block this long until there is one.
        #[arg(long, value_name = "DURATION", value_parser = duration)]
        wait: Option<u64>,
    },
    /// Answer a question: an option's number or label, or free text.
    Answer {
        id: String,
        #[arg(required = true, num_args = 1..)]
        choice: Vec<String>,
        /// The owner chose this (needed for a "for human" question when an
        /// agent answers in orchestrator mode).
        #[arg(long)]
        owner: bool,
    },
    /// A harness hook: `war hook ask|context <harness>` reads its payload on
    /// stdin. (`war hook seed`, run by git's post-checkout hook, is taken
    /// before this parser: `intercept`.)
    #[command(hide = true)]
    Hook { kind: String, harness: String },
    /// Validate every document and every path reference.
    Check {
        /// Skip the stale-reference check.
        #[arg(long)]
        no_refs: bool,
        /// Run every check of the open handoffs once on this tree, before
        /// any work, and keep each result: one that fails here and should stay
        /// green is a trap to name in the handoff.
        #[arg(long, conflicts_with = "no_refs")]
        baseline: bool,
    },
    /// Refresh the generated blocks in committed markdown (runs their commands).
    #[command(hide = true)]
    Docs {
        /// Write nothing: fail on a stale block or a changed example.
        #[arg(long)]
        check: bool,
        /// Write the board, graph and changelog into DIR instead.
        #[arg(long, value_name = "DIR", conflicts_with = "check")]
        views: Option<PathBuf>,
    },
    /// Set up this repository for 2.0.
    Init {
        #[arg(long, value_name = "N")]
        format: Option<u8>,
        #[arg(long, value_name = "NS")]
        namespace: Option<String>,
        /// Also put war in front of agents: a block in AGENTS.md, the finder
        /// `work/next`, and each harness's question capture and MCP server.
        /// Off by default: every agent turn would carry them.
        #[arg(long)]
        agents: bool,
        /// Also write `[verify]`, the blind verifier for agent claims, from
        /// the first of claude, codex, opencode or gemini on PATH. Off by
        /// default: the verifier is an agent that runs commands unprompted.
        #[arg(long)]
        verify: bool,
    },
    /// Human only: sign everything waiting on you, in one batch (§9.2).
    /// Hidden: no default command names it (#512).
    #[command(hide = true)]
    Sign {
        /// The signer (default: the one whose listed key your agent holds).
        #[arg(long = "as", value_name = "NAME")]
        signer: Option<String>,
        /// Print what is waiting and sign nothing.
        #[arg(long, visible_alias = "dry-run")]
        list: bool,
        /// Do not ask on the terminal; your agent still confirms (ssh-add -c).
        #[arg(long)]
        yes: bool,
    },
    /// Move a 1.x repository to 2.0 in one commit.
    Upgrade {
        /// Print every change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Carry 1.x sign-off across as `sign` (needs keys in [signers]).
        #[arg(long)]
        keep_signing: bool,
        /// Convert once: the open work of a `beads`, `openspec` or `speckit`
        /// source into `work/*.md` (#523).
        #[arg(long, value_name = "KIND")]
        from: Option<String>,
        /// With `--from`: the source, when no `[[import]]` of that kind names it.
        #[arg(long, value_name = "PATH", requires = "from")]
        path: Option<String>,
    },
    #[command(hide = true)]
    Mcp {
        /// Every tool, for a harness with no shell.
        #[arg(long)]
        all: bool,
    },
    /// `war admin mcp`: the spelling the plugin and 1.x configs run.
    #[command(hide = true)]
    Admin {
        #[command(subcommand)]
        cmd: AdminCmd,
    },
}

#[derive(Subcommand)]
pub enum AdminCmd {
    Mcp {
        #[arg(long)]
        all: bool,
    },
}

/// A verb as both front ends ask for it.
pub enum Verb {
    New(NewArgs),
    Take {
        id: String,
        worktree: Option<Option<PathBuf>>,
        full: bool,
    },
    Done {
        id: Option<String>,
        wait: Option<u64>,
    },
    Ls {
        graph: bool,
        usage: bool,
        full: bool,
    },
    Log {
        query: Vec<String>,
        full: bool,
    },
    Drop {
        id: String,
        why: String,
    },
    Run {
        id: String,
        wait: Option<u64>,
    },
    Accept {
        a: openwarrant_doc::accept::Args,
        wait: Option<u64>,
    },
    Next {
        full: bool,
    },
}

impl Verb {
    pub fn name(&self) -> &'static str {
        match self {
            Verb::New(_) => "new",
            Verb::Take { .. } => "take",
            Verb::Done { .. } => "done",
            Verb::Ls { .. } => "ls",
            Verb::Log { .. } => "log",
            Verb::Drop { .. } => "drop",
            Verb::Run { .. } => "run",
            Verb::Accept { .. } => "accept",
            Verb::Next { .. } => "next",
        }
    }
}

/// Run one verb in the repository at `root`. A repeat `take`, `ls` or
/// `log` whose bytes did not change says `unchanged (<digest>)` instead; asking
/// again right after that reprints.
pub fn exec(root: &Path, verb: &Verb) -> Reply {
    exec_via(root, verb, openwarrant_doc::ask::Via::Shell)
}

/// [`exec`], made through `via`: how long `war done` may wait for a blind
/// verifier before saying it is still running is that caller's limit.
pub fn exec_via(root: &Path, verb: &Verb, via: openwarrant_doc::ask::Via) -> Reply {
    let mut repo = match Repo::open(root) {
        Ok(r) => r,
        Err(r) => return verbs::refused(r),
    };
    match crate::interop::f2::load(root, repo.ns(), &repo.config) {
        Ok(docs) => repo.imported = docs,
        Err(faults) => return crate::interop::f2::refused(&faults),
    }
    let record = Utf8Path::from_path(root).is_some_and(crate::session_usage::enabled);
    repo.usage = record.then_some(crate::session_usage::spent_since);
    repo.on_worktree = Some(crate::worktree_seed::after_take);
    repo.verify_start = Some(crate::verify_job::start);
    let me = lease::detect();
    // The caller sets how long it waits (`--wait`); unset, its harness's limit.
    let asked = match verb {
        Verb::Done { wait, .. } | Verb::Run { wait, .. } | Verb::Accept { wait, .. } => *wait,
        _ => None,
    };
    repo.wait =
        std::time::Duration::from_secs(openwarrant_doc::ask::wait_secs(&repo, &me, asked, via));
    // A blind verifier reads and judges; it never changes the work it judges
    // (FORMAT-2.0 §4.4). `war done` sets this in the verifier's environment.
    if std::env::var_os(openwarrant_doc::verify::MARK).is_some()
        && matches!(
            verb,
            Verb::New(_)
                | Verb::Take { .. }
                | Verb::Done { .. }
                | Verb::Drop { .. }
                | Verb::Run { .. }
                | Verb::Accept { .. }
        )
    {
        let line = format!(
            "verify.read-only: war {} refused inside a blind verifier",
            verb.name()
        );
        return Reply::not(1, "verify.read-only", None, line);
    }
    let (reply, key, full) = match verb {
        Verb::New(a) => (verbs::new(&repo, a, &me), None, false),
        Verb::Take { id, worktree, full } => (
            verbs::take(&repo, id, &me, worktree.clone()),
            Some(format!("take {}", repo.full_id(id))),
            *full,
        ),
        Verb::Done { id, .. } => (verbs::done(&repo, id.as_deref(), &me), None, false),
        Verb::Ls { graph, usage, full } => (
            verbs::ls_with(&repo, *graph, *usage, &me),
            Some(format!("ls {graph} {usage}")),
            *full,
        ),
        Verb::Log { query, full } => (
            verbs::log(&repo, query),
            Some(format!("log {}", query.join(" "))),
            *full,
        ),
        Verb::Drop { id, why } => (verbs::drop(&repo, id, why, &me), None, false),
        Verb::Run { id, .. } => (openwarrant_doc::run::run(&repo, id), None, false),
        Verb::Accept { a, .. } => (openwarrant_doc::accept::accept(&repo, a, &me), None, false),
        Verb::Next { full } => (openwarrant_doc::next::next(&repo, &me, *full), None, false),
    };
    let mut reply = match key {
        Some(key) if reply.code == 0 => Reply {
            text: verbs::repeat(&repo, &me, &key, &reply.text, full),
            ..reply
        },
        _ => reply,
    };
    // A verifier that finished after its call stopped waiting: said once.
    for (label, kind) in openwarrant_doc::job::ready(&repo.git) {
        if !reply.text.ends_with('\n') && !reply.text.is_empty() {
            reply.text.push('\n');
        }
        // The ledger says its own state on every `ls` and `done`.
        if kind == "accept" {
            continue;
        }
        let line = if label == openwarrant_doc::plan::LABEL {
            "plan review: the verifier has answered; `war done` records it\n".to_owned()
        } else if kind == "commands" {
            format!("{label}: its `run` commands have finished; `war done {label}` records them\n")
        } else if kind == "run" {
            openwarrant_doc::run::ended(&repo, &label, None).text
        } else if label.starts_with(openwarrant_doc::accept::REVIEW_LABEL) {
            "a check review has answered; the same `war accept` command reads it\n".to_owned()
        } else {
            format!("{label}: the verifier has answered; `war done {label}` records it\n")
        };
        reply.text.push_str(&line);
    }
    reply
}

/// `Label` or `Label: description`.
pub fn option(s: &str) -> openwarrant_doc::ask::Opt {
    let (label, description) = s.split_once(": ").unwrap_or((s, ""));
    openwarrant_doc::ask::Opt {
        label: label.trim().to_owned(),
        description: description.trim().to_owned(),
    }
}

/// `90s`, `20m`, `2h`, `1d` or bare seconds, as seconds.
pub fn duration(s: &str) -> Result<u64, String> {
    openwarrant_doc::ask::parse_duration(s).ok_or_else(|| "want 90s, 20m or 2h".to_owned())
}

/// [`duration`], or `0`: do not wait.
pub fn wait(s: &str) -> Result<u64, String> {
    match s.trim() {
        "0" | "0s" => Ok(0),
        _ => duration(s).map_err(|_| "want 0, 90s, 20m or 2h".to_owned()),
    }
}

/// `war ask` / `war_ask` (#515): ask and wait, or wait again for `resume`.
pub fn ask_exec(
    root: &Path,
    a: Option<&openwarrant_doc::ask::Ask>,
    resume: Option<&str>,
    how: &Wait,
) -> Reply {
    match Repo::open(root) {
        Ok(repo) => openwarrant_doc::ask::ask(&repo, &lease::detect(), a, resume, how),
        Err(r) => verbs::refused(r),
    }
}

/// `war questions` / `war_questions`.
pub fn questions_exec(root: &Path, wait: Option<u64>, via: Via) -> Reply {
    match Repo::open(root) {
        Ok(repo) => {
            let me = lease::detect();
            let wait = wait.map(|s| {
                let s = openwarrant_doc::ask::wait_secs(&repo, &me, Some(s), via);
                std::time::Duration::from_secs(s)
            });
            openwarrant_doc::ask::questions(&repo, &me, wait)
        }
        Err(r) => verbs::refused(r),
    }
}

/// `war answer` / `war_answer`.
pub fn answer_exec(root: &Path, id: &str, choice: &str, owner: bool) -> Reply {
    match Repo::open(root) {
        Ok(repo) => openwarrant_doc::ask::answer(&repo, &lease::detect(), id, choice, owner),
        Err(r) => verbs::refused(r),
    }
}

/// `war hook ask <harness>`: a harness's question payload on stdin, the
/// harness's reply on stdout. Never fails the harness: anything wrong
/// prints nothing (the harness asks as usual) and exits 0.
fn hook(root: &Path, kind: &str, harness: &str) -> ExitCode {
    if kind == "context" {
        return context_hook(root, harness);
    }
    let Some(budget) = openwarrant_doc::capture::wait_for(harness).filter(|_| kind == "ask") else {
        eprintln!(
            "war hook: want ask or context, then one of claude, opencode, codex, gemini, antigravity"
        );
        return ExitCode::from(2);
    };
    let payload = hook_payload();
    let Ok(repo) = Repo::open(root) else {
        if harness == "opencode" {
            println!("{{\"passthrough\":true}}");
        }
        return ExitCode::SUCCESS;
    };
    let out = openwarrant_doc::capture::capture(&repo, harness, &payload, lease::detect(), budget)
        .unwrap_or(openwarrant_doc::capture::Outcome::Pass);
    print!(
        "{}",
        openwarrant_doc::capture::render(harness, &payload, &out)
    );
    ExitCode::SUCCESS
}

/// A hook's JSON payload on stdin, at most 1 MiB; anything else is null.
fn hook_payload() -> serde_json::Value {
    use std::io::Read as _;
    let mut raw = String::new();
    let _ = std::io::stdin().take(1 << 20).read_to_string(&mut raw);
    serde_json::from_str(&raw).unwrap_or_default()
}

/// `war hook context <harness>`: a session-start payload on stdin
/// (`session_id`, `cwd`, `source`); prints the work that session holds in
/// the repository at `cwd`, within [`brief::BUDGET`] bytes, or nothing
/// (`brief::held`). After a compaction (`source: compact`) it first forgets
/// what the session was already given, so a later `take` or `ls` prints in
/// full. Never fails the harness: anything wrong prints nothing, exit 0.
fn context_hook(root: &Path, harness: &str) -> ExitCode {
    let Some(harness) = lease::HARNESSES.iter().copied().find(|h| *h == harness) else {
        eprintln!(
            "war hook context: want one of {}",
            lease::HARNESSES.join(", ")
        );
        return ExitCode::from(2);
    };
    let payload = hook_payload();
    let text = |k: &str| payload[k].as_str().filter(|s| !s.is_empty());
    let root = match text("cwd") {
        Some(cwd) => match work::find_root(Path::new(cwd)) {
            Some(r) => r,
            None => return ExitCode::SUCCESS,
        },
        None => root.to_path_buf(),
    };
    if !work::is_format2(&root) {
        return ExitCode::SUCCESS;
    }
    let Ok(mut repo) = Repo::open(&root) else {
        return ExitCode::SUCCESS;
    };
    if let Ok(docs) = crate::interop::f2::load(&root, repo.ns(), &repo.config) {
        repo.imported = docs;
    }
    let me = match text("session_id") {
        Some(id) => lease::Session {
            harness,
            id: id.to_owned(),
            pid: 0,
            start: 0,
            daemon: false,
        },
        None => lease::detect(),
    };
    if text("source") == Some("compact") {
        verbs::forget(&repo, &me);
    }
    print!(
        "{}",
        openwarrant_doc::brief::held(&repo, &me, openwarrant_doc::brief::BUDGET)
    );
    ExitCode::SUCCESS
}

/// The `oh.war/report/v1` envelope for a reply (`docs`: output.rs). The
/// text is in `result.text`, byte for byte.
pub fn envelope(command: &str, r: &Reply) -> serde_json::Value {
    let first = r.text.lines().next().unwrap_or("");
    let severity = match r.code {
        0 => None,
        2 => Some("unknown"),
        _ => Some("error"),
    };
    let diagnostics: Vec<serde_json::Value> = severity
        .map(|s| {
            serde_json::json!({
                "severity": s, "rule": r.rule.as_deref().unwrap_or(""),
                "file": null, "message": first, "remedy": null,
            })
        })
        .into_iter()
        .collect();
    let count = |s: &str| usize::from(severity == Some(s));
    serde_json::json!({
        "schema": crate::output::SCHEMA,
        "command": command,
        "diagnostics": diagnostics,
        "notes": [],
        "counts": {
            "pass": usize::from(r.code == 0), "warn": 0,
            "unknown": count("unknown"), "error": count("error"),
            "worst": severity.unwrap_or("pass"),
        },
        "verdict": if r.code == 0 { "well_formed" } else { "not_ready" },
        "verdict_line": first,
        "exit_code": r.code,
        "result": { "text": r.text, "id": r.id },
    })
}

fn print(command: &str, r: &Reply, json: bool) -> ExitCode {
    if json {
        println!("{}", envelope(command, r));
    } else {
        print!("{}", r.text);
    }
    ExitCode::from(r.code)
}

/// The words after the global flags, and `--root`'s value.
fn scan(args: &[OsString]) -> (Option<PathBuf>, Vec<String>) {
    let (mut root, mut words) = (None, Vec::new());
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let s = a.to_string_lossy();
        if s == "--root" {
            root = it.next().map(PathBuf::from);
        } else if let Some(r) = s.strip_prefix("--root=") {
            root = Some(PathBuf::from(r));
        } else {
            words.push(s.into_owned());
        }
    }
    (root, words)
}

const ONLY_2: &[&str] = &["take", "log", "drop", "accept", "brief"];
/// The options of `war init` on 2.0; any other means 1.x.
const INIT_2_OPTIONS: &[&str] = &[
    "--format",
    "--namespace",
    "--agents",
    "--verify",
    "--json",
    "--help",
    "-h",
];
const NEW_FLAGS_2: &[&str] = &[
    "--owns",
    "--done",
    "--prove",
    "--review",
    "--after",
    "--open",
    "--distinct",
    "--worktree",
    "--handoff",
];

/// Run `war` as 2.0 when the repository is on 2.0, or for `war init` where
/// no `openwarrant.toml` is yet (unless `--format 1` or a 1.x-only option
/// asks for 1.x); refuse a 2.0-only verb in a 1.x repository. None: 1.x.
pub fn intercept() -> Option<ExitCode> {
    let args: Vec<OsString> = std::env::args_os().collect();
    let (root_arg, words) = scan(args.get(1..).unwrap_or_default());
    let first = words
        .iter()
        .find(|w| !w.starts_with('-'))
        .map(String::as_str);
    // `war host` and `war --version` serve no repository, so they never look
    // for one: not even the working directory is asked for (plant 79).
    if first == Some("host")
        || (first.is_none() && words.iter().any(|w| w == "--version" || w == "-V"))
    {
        return None;
    }
    let here = std::env::current_dir().ok()?;
    let start = root_arg.clone().unwrap_or(here);
    // `war hook seed`: git's post-checkout hook in a new worktree, whatever
    // format the checked-out branch is on. Silent, and never fails git.
    if first == Some("hook")
        && words
            .iter()
            .filter(|w| !w.starts_with('-'))
            .nth(1)
            .map(String::as_str)
            == Some("seed")
    {
        return Some(crate::worktree_seed::hook(&start));
    }
    // `war hook tag`: git's reference-transaction hook, the release gate.
    if first == Some("hook")
        && words
            .iter()
            .filter(|w| !w.starts_with('-'))
            .nth(1)
            .map(String::as_str)
            == Some("tag")
    {
        return Some(crate::release_hook::hook(&start));
    }
    // `war hook verify <dir>`: a blind verifier `war done` left running.
    let mut bare = words.iter().filter(|w| !w.starts_with('-'));
    if first == Some("hook") && bare.nth(1).map(String::as_str) == Some("verify") {
        let Some(dir) = bare.next() else {
            eprintln!("war hook verify: want the job's directory");
            return Some(ExitCode::from(2));
        };
        return Some(crate::verify_job::hook(&start, Path::new(dir)));
    }
    let root = work::find_root(&start);
    let v2 = root.as_deref().is_some_and(work::is_format2);
    let has = |f: &str| {
        words
            .iter()
            .any(|w| w == f || w.starts_with(&format!("{f}=")))
    };
    let format_is = |n: &str| {
        words.windows(2).any(|w| w[0] == "--format" && w[1] == n)
            || words.iter().any(|w| *w == format!("--format={n}"))
    };
    // Plain `war init` where there is no `openwarrant.toml` yet sets up 2.0;
    // `--format 1`, or any 1.x-only option, sets up 1.x.
    let only_2_options = words
        .iter()
        .filter(|w| w.starts_with('-'))
        .all(|w| INIT_2_OPTIONS.contains(&w.split('=').next().unwrap_or(w)));
    let fresh = !start.join(work::CONFIG).exists();
    let init2 =
        first == Some("init") && (format_is("2") || (fresh && !format_is("1") && only_2_options));
    if v2 {
        return Some(main2(args, root.unwrap_or(start)));
    }
    // `war upgrade`, or `war admin upgrade`, in a 1.x repository (#512).
    let second = words
        .iter()
        .filter(|w| !w.starts_with('-'))
        .nth(1)
        .map(String::as_str);
    if first == Some("upgrade") || (first == Some("admin") && second == Some("upgrade")) {
        let root = root.unwrap_or(start);
        let mut argv = args.clone();
        if first == Some("admin") {
            let at = argv.iter().position(|a| a == "admin").unwrap_or(1);
            argv.remove(at);
        }
        return Some(upgrade1(argv, &root));
    }
    if init2 {
        // A new 2.0 repository is where it is asked for, never an ancestor's.
        return Some(main2(args, start));
    }
    // No repository at all: plain `war init` makes a 2.0 one, so a 2.0 verb,
    // and help, are 2.0's (Argos 0.8 trial 5: `war run --help` in /var/tmp
    // printed 1.x's `run`, and the agent never used `war run`).
    let help = has("--help") || has("-h");
    if root.is_none()
        && (first.is_some_and(|v| v == "run" || ONLY_2.contains(&v))
            || (help && matches!(first, None | Some("new" | "ls" | "done"))))
    {
        return Some(main2(args, start));
    }
    let verb2 = match first {
        Some(v) if ONLY_2.contains(&v) => Some(v),
        Some("new") if NEW_FLAGS_2.iter().any(|f| has(f)) => Some("new"),
        Some("ls") if has("--graph") => Some("ls"),
        _ => None,
    }?;
    let r = Reply::not(
        2,
        "format.v1",
        None,
        format!(
            "format.v1: `war {verb2}` here is a Format 2.0 verb and this repository is on 1.x; \
             war upgrade migrates it"
        ),
    );
    Some(print(verb2, &r, has("--json")))
}

/// `war upgrade [--dry-run] [--keep-signing]` parsed in a 1.x repository.
#[derive(Parser)]
#[command(name = "war", disable_help_subcommand = true)]
struct Upgrade1 {
    #[arg(long, global = true, hide = true)]
    json: bool,
    #[arg(long, global = true, value_name = "ROOT", hide = true)]
    root: Option<PathBuf>,
    #[command(subcommand)]
    cmd: Upgrade1Cmd,
}

#[derive(Subcommand)]
enum Upgrade1Cmd {
    /// Move this 1.x repository to 2.0 in one commit.
    Upgrade {
        /// Print every change and write nothing.
        #[arg(long)]
        dry_run: bool,
        /// Carry 1.x sign-off across as `sign` (needs keys in [signers]).
        #[arg(long)]
        keep_signing: bool,
    },
}

fn upgrade1(args: Vec<OsString>, root: &Path) -> ExitCode {
    let cli = match Upgrade1::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => e.exit(),
    };
    let root = cli.root.clone().unwrap_or_else(|| root.to_path_buf());
    let Upgrade1Cmd::Upgrade {
        dry_run,
        keep_signing,
    } = cli.cmd;
    let r = crate::upgrade::run(
        &root,
        crate::upgrade::Opts {
            dry_run,
            keep_signing,
        },
    );
    install_seed_hook(&root, &r, dry_run);
    print("upgrade", &r, cli.json)
}

/// After `war init` or `war upgrade` succeeded: the post-checkout hook that
/// seeds a new worktree's cargo build dir, and one line on stderr when it
/// changed or could not be put in place.
fn install_seed_hook(root: &Path, r: &Reply, dry: bool) {
    if r.code != 0 {
        return;
    }
    // A dry run says what the run would, and writes nothing (plant 405).
    let seed = if dry {
        None
    } else {
        crate::worktree_seed::install(root)
    };
    let lines = [seed, crate::release_hook::install(root, dry)];
    for line in lines.into_iter().flatten() {
        eprintln!("{line}");
    }
}

/// `war sign`: human only, so it is here and nowhere in [`exec`], which the
/// MCP server serves (§14: it serves no signing tool). The confirmation is
/// asked on the terminal, on stderr, so `--json` stays one envelope.
fn sign(root: &Path, signer: Option<String>, list: bool, yes: bool) -> Reply {
    use std::io::{BufRead as _, IsTerminal as _, Write as _};
    if std::env::var_os(openwarrant_doc::verify::MARK).is_some() {
        let line = "verify.read-only: war sign refused inside a blind verifier";
        return Reply::not(1, "verify.read-only", None, line);
    }
    let repo = match Repo::open(root) {
        Ok(r) => r,
        Err(r) => return verbs::refused(r),
    };
    let a = verbs::SignArgs {
        signer,
        list,
        yes,
        terminal: std::io::stdin().is_terminal(),
    };
    let mut confirm = |screen: &str| {
        eprint!("{screen}sign these with your key? [y/N] ");
        let _ = std::io::stderr().flush();
        let mut answer = String::new();
        let _ = std::io::stdin().lock().read_line(&mut answer);
        matches!(answer.trim(), "y" | "Y" | "yes")
    };
    verbs::sign(&repo, &a, &lease::detect(), &mut confirm)
}

fn main2(args: Vec<OsString>, root: PathBuf) -> ExitCode {
    // What `work/next` offers to install: this release, pinned by checksum.
    openwarrant_doc::next::set_release(env!("CARGO_PKG_VERSION"), env!("OW_INSTALL_SHA256"));
    let cli = match Cli2::try_parse_from(args) {
        Ok(c) => c,
        Err(e) => e.exit(),
    };
    let root = cli.root.clone().unwrap_or(root);
    let sets_up = match &cli.cmd {
        Cmd::Init { .. } => true,
        Cmd::Upgrade { from, dry_run, .. } => from.is_none() && !dry_run,
        _ => false,
    };
    let (name, reply) = match cli.cmd {
        Cmd::New {
            title,
            owns,
            done,
            prove,
            review,
            after,
            open,
            distinct,
            worktree,
            release,
            objective,
            handoff,
        } => {
            let a = NewArgs {
                title,
                owns,
                done,
                prove,
                review,
                after,
                open,
                distinct,
                worktree,
                release,
                objective,
                handoff,
            };
            ("new", exec(&root, &Verb::New(a)))
        }
        Cmd::Brief { all } => (
            "brief",
            Repo::open(&root)
                .and_then(|repo| openwarrant_doc::handoff::brief(&repo, all))
                .unwrap_or_else(verbs::refused),
        ),
        Cmd::Take { id, worktree, full } => {
            ("take", exec(&root, &Verb::Take { id, worktree, full }))
        }
        Cmd::Done { id, wait } => ("done", exec(&root, &Verb::Done { id, wait })),
        Cmd::Accept {
            id,
            cmd,
            agent,
            file,
            drop,
            confirm,
            why,
            wait,
        } => {
            let a = openwarrant_doc::accept::Args {
                id,
                cmd,
                agent,
                files: file,
                drop,
                confirm,
                why,
            };
            ("accept", exec(&root, &Verb::Accept { a, wait }))
        }
        Cmd::Ls { graph, usage, full } => ("ls", exec(&root, &Verb::Ls { graph, usage, full })),
        Cmd::Next { full } => ("next", exec(&root, &Verb::Next { full })),
        Cmd::Log { query, full } => ("log", exec(&root, &Verb::Log { query, full })),
        Cmd::Drop { id, why } => ("drop", exec(&root, &Verb::Drop { id, why })),
        Cmd::Run { id, wait } => ("run", exec(&root, &Verb::Run { id, wait })),
        Cmd::Check { baseline: true, .. } => (
            "check",
            Repo::open(&root)
                .and_then(|repo| openwarrant_doc::handoff::baseline(&repo))
                .unwrap_or_else(verbs::refused),
        ),
        Cmd::Check { no_refs, .. } => match Repo::open(&root) {
            Ok(mut repo) => match crate::interop::f2::load(&root, repo.ns(), &repo.config) {
                Ok(docs) => {
                    repo.imported = docs;
                    let more =
                        openwarrant_docs::used(&repo).then_some(openwarrant_docs::stale as _);
                    ("check", openwarrant_doc::refs::check(&repo, !no_refs, more))
                }
                Err(faults) => ("check", crate::interop::f2::refused(&faults)),
            },
            Err(r) => ("check", verbs::refused(r)),
        },
        Cmd::Docs { check, views } => match Repo::open(&root) {
            Ok(repo) => (
                "docs",
                match views {
                    Some(dir) => openwarrant_docs::views(&repo, &dir),
                    None => openwarrant_docs::docs(&repo, check),
                },
            ),
            Err(r) => ("docs", verbs::refused(r)),
        },
        Cmd::Init {
            format,
            namespace,
            agents,
            verify,
        } => match format {
            Some(f) if f != 2 => {
                let r = Reply::not(
                    1,
                    "init.format",
                    None,
                    format!("init.format: this war writes format 2; --format {f} is not it"),
                );
                ("init", r)
            }
            _ if verify && openwarrant_doc::verify::detect().is_none() => {
                let r = Reply::not(
                    1,
                    "init.no-harness",
                    None,
                    "init.no-harness: --verify found no claude, codex, opencode or gemini on PATH; \
                     nothing written. Set [verify] argv in openwarrant.toml by hand"
                        .to_owned(),
                );
                ("init", r)
            }
            _ => {
                let verifier = if verify {
                    openwarrant_doc::verify::detect()
                } else {
                    None
                };
                let mut r = verbs::init_with(&root, namespace.as_deref(), verifier);
                if agents && r.code == 0 {
                    match verbs::init_agents(&root) {
                        Ok(w) if w.is_empty() => {}
                        Ok(w) => r
                            .text
                            .push_str(&format!("for agents: wrote {}\n", w.join(", "))),
                        Err(e) => r = verbs::refused(e),
                    }
                }
                ("init", r)
            }
        },
        Cmd::Ask {
            question,
            options,
            recommended,
            for_,
            header,
            multi,
            work,
            wait,
            resume,
        } => {
            let a = question.map(|text| openwarrant_doc::ask::Ask {
                header,
                text,
                options: options.iter().map(|o| option(o)).collect(),
                recommended,
                multi,
                human: for_ == "human",
                work,
            });
            if for_ != "any" && for_ != "human" {
                let r = Reply::not(1, "ask.for", None, "ask.for: --for is any or human\n");
                return print("ask", &r, cli.json);
            }
            let how = Wait {
                asked: wait,
                via: Via::Shell,
                stop: &|| false,
            };
            ("ask", ask_exec(&root, a.as_ref(), resume.as_deref(), &how))
        }
        Cmd::Questions { wait } => ("questions", questions_exec(&root, wait, Via::Shell)),
        Cmd::Answer { id, choice, owner } => {
            ("answer", answer_exec(&root, &id, &choice.join(" "), owner))
        }
        Cmd::Hook { kind, harness } => return hook(&root, &kind, &harness),
        Cmd::Sign { signer, list, yes } => ("sign", sign(&root, signer, list, yes)),
        Cmd::Upgrade {
            from: Some(kind),
            path,
            dry_run,
            ..
        } => (
            "upgrade",
            crate::upgrade::from(&root, &kind, path.as_deref(), dry_run),
        ),
        Cmd::Upgrade {
            dry_run,
            keep_signing,
            ..
        } => (
            "upgrade",
            crate::upgrade::run(
                &root,
                crate::upgrade::Opts {
                    dry_run,
                    keep_signing,
                },
            ),
        ),
        Cmd::Mcp { all }
        | Cmd::Admin {
            cmd: AdminCmd::Mcp { all },
        } => {
            return match crate::mcp::v2::run(root, all) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("{e}");
                    ExitCode::from(1)
                }
            };
        }
    };
    if sets_up {
        install_seed_hook(&root, &reply, false);
    }
    print(name, &reply, cli.json)
}
