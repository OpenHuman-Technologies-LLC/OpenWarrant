// SPDX-License-Identifier: Apache-2.0
//! `war run <id>`: one document worked by a fresh agent session.
//!
//! Each step of an agent's session re-reads everything the session has done,
//! so a session that plans, builds and merges a whole release pays for its own
//! history on every step (Argos 0.8 trial 4: about 100K tokens a step at the
//! start, 600K at the end). A document carries its own brief, `owns` and done
//! conditions, so it can be worked without that history. `war run` takes it
//! into its own worktree (`war take --worktree`'s, branch `work/<id>`) for a
//! run session ([`lease::RUN`]) and starts this
//! repository's agent harness there, the document as its prompt, detached like
//! the blind verifier ([`crate::job`]). The run calls `war done` itself. The
//! caller's next war command says once that it ended and where its report is.

use crate::git::Git;
use crate::lease::{self, Session};
use crate::verbs::{self, Reply};
use crate::verify::{self, Config};
use crate::work::Repo;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::Table;

/// What `war run` says when no harness can be named.
pub const NONE: &str = "no runner: set [run] argv in openwarrant.toml";
/// The run's own last words kept in its report.
const REPORT_CAP: usize = 4000;
/// `[run] timeout`'s name in a reply: the user's budget for one run.
pub const BUDGET: &str = "[run] timeout in openwarrant.toml";

/// `[run]` from `openwarrant.toml`. Without an `argv`, the harness `[verify]`
/// names, run as a performer with the same model.
pub fn config(table: &Table) -> Result<Config, String> {
    let mut run = table.get("run").cloned().unwrap_or(Table::new().into());
    if let Some(t) = run.as_table_mut()
        && !t.contains_key("argv")
    {
        let v = verify::config(table).and_then(Result::ok).ok_or(NONE)?;
        let name = Path::new(&v.argv[0]).file_name().unwrap_or_default();
        let mut argv = default_argv(&name.to_string_lossy()).ok_or(NONE)?;
        argv[0].clone_from(&v.argv[0]);
        let flag = v.argv.iter().position(|a| a == "-m" || a == "--model");
        if let Some(m) = flag.and_then(|i| v.argv.get(i..=i + 1)) {
            argv.extend_from_slice(m);
        }
        t.insert("argv".into(), argv.into());
    }
    let wrapped: Table = [("verify".to_owned(), run)].into_iter().collect();
    let mut c = verify::config(&wrapped)
        .ok_or(NONE)?
        .map_err(|e| e.replacen("[verify]", "[run]", 1))?;
    c.budget = BUDGET.into();
    Ok(c)
}

/// Whether `[run] fresh = true` binds `me` here: one document per agent
/// session, never one it wrote. Each step of a session re-reads all of it,
/// so a document worked in the session that planned it pays for the whole
/// plan on every step (Argos 0.8 trial 6: 1,009 steps in one session; a fresh
/// session per document would have used a fifth of the tokens). It binds only
/// where a run can start, and never a person's shell.
pub fn fresh(repo: &Repo, me: &Session) -> bool {
    let set = repo.config.get("run").and_then(|r| r.get("fresh"));
    set.and_then(toml::Value::as_bool) == Some(true)
        && repo.verify_start.is_some()
        && config(&repo.config).is_ok()
        && (me.harness != "shell" || std::env::var_os(lease::RUN).is_some())
}

/// Under [`fresh`], why `me` may not take `id`: a run takes only its own
/// document; an agent's session not one it wrote, nor a second one.
pub fn fresh_refusal(repo: &Repo, me: &Session, id: &str) -> Option<String> {
    if !fresh(repo, me) {
        return None;
    }
    let lever = format!("`war run {id}` works it in a fresh session");
    if me.harness == "shell" {
        let own = me.id.strip_prefix("run-").unwrap_or(&me.id);
        return (own != id)
            .then(|| format!("{id}: a run works only its own document, {own}; {lever}"));
    }
    let events = crate::record::events(&repo.git, id).unwrap_or_default();
    let by = events.iter().find(|r| r.event.kind == "created");
    if by.and_then(|r| r.event.field("by")) == Some(verbs::who(me).as_str()) {
        return Some(format!(
            "{id}: this session wrote it; {lever}, given only the document"
        ));
    }
    let worked = std::fs::read_to_string(worked_path(repo, me)?).unwrap_or_default();
    let other = worked.lines().find(|l| *l != id)?;
    Some(format!(
        "{id}: this session already worked {other}; {lever}"
    ))
}

/// Under [`fresh`]: `me` has taken `id`.
pub fn note_worked(repo: &Repo, me: &Session, id: &str) {
    if fresh(repo, me)
        && let Some(p) = worked_path(repo, me)
    {
        let ids = std::fs::read_to_string(&p).unwrap_or_default();
        if !ids.lines().any(|l| l == id) {
            let _ = std::fs::write(p, format!("{ids}{id}\n"));
        }
    }
}

fn worked_path(repo: &Repo, me: &Session) -> Option<PathBuf> {
    let name = verbs::who(me).replace(['/', ':', '.'], "_");
    Some(repo.git.local_dir("worked").ok()?.join(name))
}

/// A harness run as a performer: headless, the prompt on stdin, edits and
/// commands allowed in its worktree, never stopping to ask. Codex is not
/// here: its `workspace-write` sandbox cannot write the repository's `.git`,
/// so `war done` could not commit; name it in `[run] argv` to choose.
pub fn default_argv(harness: &str) -> Option<Vec<String>> {
    let v: &[&str] = match harness {
        "claude" => &[
            "claude",
            "-p",
            "--permission-mode",
            "acceptEdits",
            "--allowedTools",
            "Bash,Read,Edit,Write,Grep,Glob",
        ],
        "opencode" => &["opencode", "run", "--standalone", "--auto"],
        _ => return None,
    };
    Some(v.iter().map(|s| (*s).to_owned()).collect())
}

/// The run session for `id`: one per document, so running it again renews it.
fn runner(id: &str) -> Session {
    Session {
        harness: "shell",
        id: format!("run-{id}"),
        pid: 0,
        start: 0,
        daemon: false,
    }
}

/// The prompt: the document as `war take` gives it, and how the run ends.
fn prompt(id: &str, taken: &str) -> String {
    format!(
        "You are working one OpenWarrant document, {id}, in this checkout. The document below \
         is the whole task.\nWhen its work is done, run `war done {id}`; if it refuses, fix what \
         it names and run it again.\nEnd with a short report: what you did, and anything left \
         open.\n\n{taken}"
    )
}

/// Where a run's report is kept: `<git common dir>/ow/reports/<id>-run.txt`.
pub fn report_path(git: &Git, id: &str) -> Option<PathBuf> {
    Some(git.local_dir("reports").ok()?.join(format!("{id}-run.txt")))
}

/// `war run <id>`: take it for its run session, start the run detached, and
/// wait for it as long as the caller does (`--wait`; the caller's limit by
/// default). Asking again joins a run still going. A caller that waits gets
/// the run in its own checkout when no other work is taken there: nothing to
/// merge afterwards. `--wait 0` is for runs side by side, each in its own
/// worktree (`war take --worktree`'s place, branch `work/<id>`).
pub fn run(repo: &Repo, target: &str) -> Reply {
    if std::env::var_os(lease::RUN).is_some() {
        let line = "run.nested: a run does not start another run";
        return Reply::not(1, "run.nested", None, line);
    }
    let cfg = match config(&repo.config) {
        Ok(c) => c,
        Err(e) => return Reply::not(1, "run.none", None, format!("run.none: {e}")),
    };
    let Some(start) = repo.verify_start else {
        let line = "run.detached: this caller cannot start a detached run";
        return Reply::not(1, "run.detached", None, line);
    };
    let id = repo.full_id(target);
    let parts = [id.as_str(), "run"];
    if crate::job::live(&repo.git, &parts).is_none()
        && let Err(r) = begin(repo, &id, &cfg, start)
    {
        return r;
    }
    let deadline = std::time::Instant::now() + repo.wait;
    match crate::job::join(&repo.git, &parts, deadline) {
        Some(got) => ended(repo, &id, Some(got)),
        None => {
            let me = runner(&id);
            let held = lease::lease(&repo.git, &id).ok().flatten();
            let place = held.map_or_else(|| repo.root.clone(), |(l, _)| l.worktree);
            let shown = match place.strip_prefix(&repo.root) {
                Ok(p) if p.as_os_str().is_empty() => "this checkout".to_owned(),
                Ok(p) => p.display().to_string(),
                Err(_) => place.display().to_string(),
            };
            let (secs, limit) = crate::job::live(&repo.git, &parts).unwrap_or_default();
            let text = match limit {
                Some(limit) => {
                    let rest = limit.saturating_sub(secs).max(1);
                    format!(
                        "{id} running in {shown} as {}, {secs}s of at most {limit}s ({})\n\
                         `war run {id} --wait {rest}` waits for the rest; give that command {rest}s or \
                         more. Your next war command says when it ends.\n",
                        me.id, cfg.budget
                    )
                }
                None => format!(
                    "{id} running in {shown} as {}, {secs}s, with no time limit set\n\
                     `war run {id} --wait <seconds>` waits that long; give that command as many \
                     seconds or more. Your next war command says when it ends.\n",
                    me.id
                ),
            };
            Reply::ok(Some(&id), text)
        }
    }
}

/// Take `id` for its run session and start the run, detached: in this
/// checkout when the caller waits and no work is taken here, else in a
/// worktree of its own.
fn begin(repo: &Repo, id: &str, cfg: &Config, start: crate::job::Starter) -> Result<(), Reply> {
    let me = runner(id);
    let here = !repo.wait.is_zero()
        && lease::held_in(&repo.git, &repo.root).is_ok_and(|held| held.is_empty());
    // A worktree is not under the git dir: a harness that looks upward for
    // its project from there finds the main checkout and writes into it
    // (seen with opencode, 2026-12-19).
    let taken = verbs::take(repo, id, &me, (!here).then_some(None));
    if taken.code != 0 {
        return Err(taken);
    }
    // The lease outlasts the shell's half hour exactly as long as the run's
    // job is alive ([`lease::lease`]): no time is picked for it here.
    let held = lease::lease(&repo.git, id).map(|l| l.map(|(l, _)| l.worktree));
    let lost = || Reply::not(1, "run.lost", Some(id), format!("run.lost: {id}"));
    let wt = match held {
        Ok(Some(wt)) => wt,
        Ok(None) => return Err(lost()),
        Err(r) => return Err(verbs::refused(r)),
    };
    let text = prompt(id, &taken.text);
    let job = serde_json::json!({
        "kind": "run", "argv": cfg.argv, "timeout": cfg.timeout.map(|t| t.as_secs()), "id": id,
        "sid": me.id, "root": wt.to_string_lossy(), "budget": cfg.budget,
    });
    let files = [("packet", text.as_str())];
    crate::job::detach(&repo.git, &[id, "run"], id, &job, &files, start).map_err(|e| {
        let _ = lease::release(&repo.git, id);
        Reply::not(1, "run.start", Some(id), format!("run.start: {id}: {e}"))
    })
}

/// What a run came to: how it ended (`got`, when this call read its result),
/// the document's state, where its report is, and the report's last
/// paragraph, so the caller need not open it. Exit 0 only when the run
/// closed its document as done.
pub fn ended(repo: &Repo, id: &str, got: Option<Result<String, String>>) -> Reply {
    let how = match got {
        Some(Ok(text)) => serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v["ended"].as_str().map(|e| format!(" ({e})")))
            .unwrap_or_default(),
        Some(Err(e)) => format!(" ({e})"),
        None => String::new(),
    };
    let events = crate::record::events(&repo.git, id).unwrap_or_default();
    let state = crate::record::closing(&events).map_or("open", |e| e.kind.as_str());
    let mut text = format!("{id}: its run ended{how}; {id} is {state}");
    if let Some(p) = report_path(&repo.git, id).filter(|p| p.exists()) {
        let _ = write!(
            text,
            "; report: {}",
            p.strip_prefix(&repo.root).unwrap_or(&p).display()
        );
        let said = std::fs::read_to_string(&p).unwrap_or_default();
        let last = said.trim().rsplit("\n\n").next().unwrap_or("").trim();
        if !last.is_empty() && !last.starts_with(&format!("{id} run (")) {
            text.push('\n');
            text.push_str(last);
        }
    }
    if let Ok(Some(_)) = repo.git.resolve(&format!("refs/heads/work/{id}")) {
        let _ = write!(text, "\nits branch is work/{id}");
    }
    if state == "done" {
        Reply::ok(Some(id), text)
    } else {
        Reply::not(1, "run.open", Some(id), text)
    }
}

/// The run itself (`war hook verify` on a `run` job): the harness in `root`
/// with `prompt` on stdin as session `sid`; its report kept; what it still
/// holds released, so the caller can take it.
pub fn work(git: &Git, job: &serde_json::Value, prompt: &str) -> Result<String, String> {
    let str_of = |k: &str| job[k].as_str().ok_or(format!("run job has no {k}"));
    let (id, sid, root) = (str_of("id")?, str_of("sid")?, Path::new(str_of("root")?));
    let argv: Vec<String> = job["argv"]
        .as_array()
        .ok_or("run job has no argv")?
        .iter()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let timeout = job["timeout"].as_u64().map(Duration::from_secs);
    let budget = job["budget"].as_str().unwrap_or(BUDGET).to_owned();
    let cfg = Config {
        argv,
        timeout,
        budget,
    };
    // Its last words are stdout's; stderr only when it said nothing else.
    let (ended, said) = match verify::spawn(&cfg, root, prompt, &[(lease::RUN, sid)]) {
        Ok((_, code, out, err)) if out.trim().is_empty() => (format!("exit {code}"), err),
        Ok((_, code, out, _)) => (format!("exit {code}"), out),
        Err(why) if why.ends_with(&cfg.budget) => {
            let secs = timeout.map_or(0, |t| t.as_secs());
            let stopped = format!("stopped at {secs}s: its budget, {}", cfg.budget);
            (stopped, String::new())
        }
        Err(why) => (why.replace("verifier", "run"), String::new()),
    };
    let tail = said.trim();
    let mut cut = tail.len().saturating_sub(REPORT_CAP);
    while !tail.is_char_boundary(cut) {
        cut += 1;
    }
    let tail = &tail[cut..];
    if let Some(path) = report_path(git, id) {
        let _ = std::fs::write(path, format!("{id} run ({ended})\n\n{tail}\n"));
    }
    // What the run still holds goes back: its document if it left it open, and
    // a plan review's follow-up its `war done` took.
    for held in lease::held_by(git, &runner(id)).unwrap_or_default() {
        let _ = lease::release(git, &held);
    }
    Ok(serde_json::json!({ "ended": ended }).to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(s: &str) -> Table {
        s.parse().unwrap()
    }

    #[test]
    fn derived_from_verify_keeps_binary_and_model() {
        let c = config(&table(
            "[verify]\nargv = [\"/opt/bin/opencode\", \"run\", \"--archived\", \"-m\", \"x/y#high\"]\ntimeout = 50\n",
        ))
        .unwrap();
        assert_eq!(
            c.argv,
            [
                "/opt/bin/opencode",
                "run",
                "--standalone",
                "--auto",
                "-m",
                "x/y#high"
            ]
        );
        assert_eq!(
            c.timeout, None,
            "[verify] timeout = 50 bounds the verifier, not a run, and no default stands in"
        );
        let c = config(&table("[verify]\nargv = [\"claude\", \"-p\"]\n")).unwrap();
        assert_eq!(c.argv[..3], ["claude", "-p", "--permission-mode"]);
        assert!(!c.argv.iter().any(|a| a == "--model"));
    }

    #[test]
    fn run_table_wins_and_refusals_name_it() {
        let c = config(&table(
            "[verify]\nargv = [\"claude\"]\n[run]\nargv = [\"./go.sh\"]\ntimeout = 9\n",
        ))
        .unwrap();
        assert_eq!(c.argv, ["./go.sh"]);
        assert_eq!(c.timeout, Some(Duration::from_secs(9)));
        assert_eq!(c.budget, BUDGET, "a set timeout names its setting");
        assert_eq!(
            config(&table("[run]\nargv = [\"x\"]\n")).unwrap().timeout,
            None,
            "an unset [run] timeout is no limit"
        );
        assert_eq!(config(&table("")).unwrap_err(), NONE);
        assert_eq!(
            config(&table("[verify]\nargv = [\"codex\", \"exec\"]\n")).unwrap_err(),
            NONE
        );
        assert!(
            config(&table("[run]\nargv = []\n"))
                .unwrap_err()
                .contains("[run]")
        );
    }
}
