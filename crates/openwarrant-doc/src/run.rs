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
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::Table;

/// How long a run may work before its process group is killed.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(3600);
/// What `war run` says when no harness can be named.
pub const NONE: &str = "no runner: set [run] argv in openwarrant.toml";
/// The run's own last words kept in its report.
const REPORT_CAP: usize = 4000;

/// `[run]` from `openwarrant.toml`. With none, the harness `[verify]` names,
/// run as a performer with the same model.
pub fn config(table: &Table) -> Result<Config, String> {
    if let Some(t) = table.get("run") {
        let wrapped: Table = [("verify".to_owned(), t.clone())].into_iter().collect();
        let mut c = verify::config(&wrapped)
            .ok_or(NONE)?
            .map_err(|e| e.replacen("[verify]", "[run]", 1))?;
        if t.get("timeout").is_none() {
            c.timeout = DEFAULT_TIMEOUT;
        }
        return Ok(c);
    }
    let v = verify::config(table).and_then(Result::ok).ok_or(NONE)?;
    let name = Path::new(&v.argv[0]).file_name().unwrap_or_default();
    let mut argv = default_argv(&name.to_string_lossy()).ok_or(NONE)?;
    argv[0].clone_from(&v.argv[0]);
    let flag = v.argv.iter().position(|a| a == "-m" || a == "--model");
    if let Some(m) = flag.and_then(|i| v.argv.get(i..=i + 1)) {
        argv.extend_from_slice(m);
    }
    Ok(Config {
        argv,
        timeout: DEFAULT_TIMEOUT,
    })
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
        "You are working one OpenWarrant document, {id}, in this worktree. The document below \
         is the whole task.\nWhen its work is done, run `war done {id}`; if it refuses, fix what \
         it names and run it again.\nEnd with a short report: what you did, and anything left \
         open.\n\n{taken}"
    )
}

/// Where a run's report is kept: `<git common dir>/ow/reports/<id>-run.txt`.
pub fn report_path(git: &Git, id: &str) -> Option<PathBuf> {
    Some(git.local_dir("reports").ok()?.join(format!("{id}-run.txt")))
}

/// `war run <id>`: take it for its run session and start the run, detached.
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
    let me = runner(&id);
    // `war take --worktree`'s place. Not under the git dir: a harness that
    // looks upward for its project from there finds the main checkout and
    // writes into it (seen with opencode, 2026-12-19).
    let taken = verbs::take(repo, &id, &me, Some(None));
    if taken.code != 0 {
        return taken;
    }
    let until = lease::now() + cfg.timeout.as_secs() + 600;
    let held = lease::extend(&repo.git, &id, &me, until)
        .and_then(|()| lease::lease(&repo.git, &id))
        .map(|l| l.map(|(l, _)| l.worktree));
    let wt = match held {
        Ok(Some(wt)) => wt,
        Ok(None) => return Reply::not(1, "run.lost", Some(&id), format!("run.lost: {id}")),
        Err(r) => return verbs::refused(r),
    };
    let text = prompt(&id, &taken.text);
    let job = serde_json::json!({
        "kind": "run", "argv": cfg.argv, "timeout": cfg.timeout.as_secs(), "id": id,
        "sid": me.id, "root": wt.to_string_lossy(),
    });
    let files = [("packet", text.as_str())];
    if let Err(e) = crate::job::detach(&repo.git, &[&id, "run"], &id, &job, &files, start) {
        let _ = lease::release(&repo.git, &id);
        return Reply::not(1, "run.start", Some(&id), format!("run.start: {id}: {e}"));
    }
    let shown = wt.strip_prefix(&repo.root).unwrap_or(&wt);
    Reply::ok(
        Some(&id),
        format!(
            "{id} running in {} as {}, up to {}m; your next war command says when it ends\n",
            shown.display(),
            me.id,
            cfg.timeout.as_secs() / 60
        ),
    )
}

/// The run itself (`war hook verify` on a `run` job): the harness in `root`
/// with `prompt` on stdin as session `sid`; its report kept; the document's
/// lease released if the run left it open, so the caller can take it.
pub fn work(git: &Git, job: &serde_json::Value, prompt: &str) -> Result<String, String> {
    let str_of = |k: &str| job[k].as_str().ok_or(format!("run job has no {k}"));
    let (id, sid, root) = (str_of("id")?, str_of("sid")?, Path::new(str_of("root")?));
    let argv: Vec<String> = job["argv"]
        .as_array()
        .ok_or("run job has no argv")?
        .iter()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let timeout = Duration::from_secs(job["timeout"].as_u64().unwrap_or(3600));
    let cfg = Config { argv, timeout };
    let (ended, said) = match verify::spawn(&cfg, root, prompt, &[(lease::RUN, sid)]) {
        Ok((_, code, out, err)) => (format!("exit {code}"), format!("{out}\n{err}")),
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
    let me = runner(id);
    if lease::lease(git, id)
        .ok()
        .flatten()
        .is_some_and(|(l, _)| l.session == me)
    {
        let _ = lease::release(git, id);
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
        assert_eq!(c.timeout, DEFAULT_TIMEOUT);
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
        assert_eq!(c.timeout, Duration::from_secs(9));
        assert_eq!(
            config(&table("[run]\nargv = [\"x\"]\n")).unwrap().timeout,
            DEFAULT_TIMEOUT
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
