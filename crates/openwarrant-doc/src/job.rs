// SPDX-License-Identifier: Apache-2.0
//! Work that outlives the call that started it (Argos 0.8 trials 2 and 3).
//!
//! The blind verifier takes minutes, and so can a document's `run` commands;
//! a harness ends a shell command after about two. So `war done` waits only
//! as long as its caller can, and the work carries on without it: in a
//! detached `war hook verify`, under `<git common dir>/ow/verify-jobs/<key>/`.
//! The key is what is done (the verifier's argv or the commands, the tree, the
//! document), so asking again joins the same job, and a changed tree starts a
//! new one. The result is read once and the job's directory removed; a job
//! whose process died without a result is UNKNOWN, never FAIL. Commands whose
//! tree changed while they ran are UNKNOWN too: their exit says nothing about
//! the tree now.
//!
//! A new job for a document stops the one still judging its previous tree
//! (Argos 0.8 trial 6: a job kept running on a tree the worker had already
//! changed, its verdict unable to close anything). Its process tree is
//! killed and its directory removed; the reply says so.
//!
//! The CLI hands the starter in ([`Starter`], `Repo::verify_start`); with
//! none the run happens inside the call, as before (library tests).

use crate::Outcome;
use crate::git::Git;
use crate::verify::{self, Config, Run, Verdict};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The labels of running jobs this process stopped: a newer tree superseded them.
static STOPPED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Starts `war hook verify <dir>` detached from the caller.
pub type Starter = fn(&Path) -> std::io::Result<()>;

/// Under `<git common dir>/ow/`.
const DIR: &str = "verify-jobs";
const POLL: Duration = Duration::from_millis(200);
/// A job with no pid yet counts as starting for this long.
const STARTING: u64 = 30;
/// A finished or dead job left this long is removed by [`ready`].
const STALE: u64 = 86_400;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// What is judged: the verifier, the tree (the document's own text is in
/// it), whose claims, how many. Not the packet: its command results carry
/// timings that differ from one call to the next.
fn key(cfg: &Config, tree: &str, label: &str, n: usize) -> String {
    let (argv, secs) = (cfg.argv.join("\0"), secs_key(cfg.timeout));
    hash(&[&argv, tree, label, &n.to_string(), &secs])
}

/// A timeout as it keys a job: its seconds, or `none` for no limit.
fn secs_key(limit: Option<Duration>) -> String {
    limit.map_or_else(|| "none".to_owned(), |t| t.as_secs().to_string())
}

fn hash(parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for part in parts {
        h.update(part.as_bytes());
        h.update([0]);
    }
    h.finalize()
        .iter()
        .take(12)
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn read(dir: &Path, name: &str) -> Option<String> {
    std::fs::read_to_string(dir.join(name)).ok()
}

fn write(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    let tmp = dir.join(format!(".{name}.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, dir.join(name))
}

/// The job's process is running, or was started too recently to have one.
fn running(dir: &Path) -> bool {
    match read(dir, "pid").and_then(|p| p.trim().parse::<u32>().ok()) {
        Some(pid) => Path::new(&format!("/proc/{pid}")).exists(),
        None => read(dir, "started")
            .and_then(|s| s.trim().parse::<u64>().ok())
            .is_some_and(|s| now().saturating_sub(s) < STARTING),
    }
}

fn encode(run: &Run) -> String {
    serde_json::json!({
        "program": run.program,
        "usage": run.usage,
        "verdicts": run.verdicts.iter().map(|v| serde_json::json!({
            "outcome": v.outcome.to_string(), "reason": v.reason,
        })).collect::<Vec<_>>(),
        "reproduce": run.reproduce,
    })
    .to_string()
}

fn decode(text: &str, n: usize) -> Option<Run> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let verdicts: Vec<Verdict> = v["verdicts"]
        .as_array()?
        .iter()
        .map(|x| Verdict {
            outcome: match x["outcome"].as_str() {
                Some("PASS") => Outcome::Pass,
                Some("FAIL") => Outcome::Fail,
                _ => Outcome::Unknown,
            },
            reason: x["reason"].as_str().unwrap_or("").to_owned(),
        })
        .collect();
    (verdicts.len() == n).then(|| Run {
        verdicts,
        program: v["program"].as_str().unwrap_or("verifier").to_owned(),
        usage: v["usage"].as_str().map(str::to_owned),
        reproduce: v["reproduce"].as_array().map_or(vec![], |a| {
            a.iter().map(|s| s.as_str().map(str::to_owned)).collect()
        }),
    })
}

fn unknown(cfg: &Config, n: usize, why: &str) -> Run {
    Run {
        verdicts: vec![
            Verdict {
                outcome: Outcome::Unknown,
                reason: why.to_owned(),
            };
            n
        ],
        program: Path::new(&cfg.argv[0])
            .file_name()
            .map_or_else(|| cfg.argv[0].clone(), |f| f.to_string_lossy().into_owned()),
        usage: None,
        reproduce: vec![],
    }
}

/// What judging `packet` over `tree` came to by `deadline`: the run, or
/// None while the verifier is still running (it carries on). `label` names
/// the job to [`ready`]: a document id, or `plan`.
#[allow(clippy::too_many_arguments)]
pub fn judge(
    git: &Git,
    cfg: &Config,
    tree: &str,
    packet: &str,
    n: usize,
    label: &str,
    start: Option<Starter>,
    deadline: Instant,
) -> Option<Run> {
    let inline = || Some(verify::judge(git, cfg, tree, packet, n));
    let Some(start) = start else {
        return inline();
    };
    let job = serde_json::json!({
        "kind": "verify", "argv": cfg.argv, "timeout": cfg.timeout.map(|t| t.as_secs()), "tree": tree, "n": n,
        "budget": cfg.budget,
    });
    let files = [("packet", packet)];
    let got = attend(
        git,
        &key(cfg, tree, label, n),
        label,
        &job,
        &files,
        start,
        deadline,
    );
    match got? {
        Err(Some(why)) => Some(unknown(cfg, n, &format!("verifier {why}"))),
        Err(None) => inline(),
        Ok(text) => Some(
            decode(&text, n)
                .unwrap_or_else(|| unknown(cfg, n, "verifier job wrote an unreadable verdict")),
        ),
    }
}

/// One `run` command's exit in a detached job: passed, and its output.
pub type Exit = Result<(bool, String, Duration), String>;

/// What running `cmds` in `root` came to, one exit per command; None while
/// they are still running (they carry on). Detached, over the ground's tree
/// until `war done`'s deadline, when its verifier context has a starter;
/// else in the call.
pub fn commands(
    ground: Option<&crate::eval::Ground>,
    root: &Path,
    cmds: &[&str],
    limit: Option<Duration>,
) -> Option<Vec<Exit>> {
    let at = ground.and_then(|g| Some((g.git, g.tree?, g.verify?)));
    let Some((git, tree, v, start)) = at.and_then(|(g, t, v)| Some((g, t, v, v.start?))) else {
        let timed = |c: &&str| {
            let t = Instant::now();
            crate::eval::sh(c, root, limit, None).map(|(ok, out)| (ok, out, t.elapsed()))
        };
        return Some(cmds.iter().map(timed).collect());
    };
    let (label, deadline) = (v.id.as_str(), v.deadline);
    let secs = secs_key(limit);
    let job = serde_json::json!({
        "kind": "commands", "cmds": cmds, "timeout": limit.map(|t| t.as_secs()), "tree": tree,
        "root": root.to_string_lossy(),
    });
    let k = hash(&[&cmds.join("\0"), tree, label, &secs, "commands"]);
    let all = |why: String| Some(cmds.iter().map(|_| Err(why.clone())).collect());
    match attend(git, &k, label, &job, &[], start, deadline)? {
        Err(why) => all(why.map_or_else(
            || "could not start its job".into(),
            |w| format!("command {w}"),
        )),
        Ok(text) => {
            let v: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
            if v["changed"].as_bool() == Some(true) {
                return all("the tree changed while it ran; war done runs it again".into());
            }
            let ran = v["ran"].as_array().filter(|a| a.len() == cmds.len());
            let Some(ran) = ran else {
                return all("command job wrote an unreadable result".into());
            };
            Some(
                ran.iter()
                    .map(|x| match x["ok"].as_bool() {
                        Some(ok) => Ok((
                            ok,
                            x["out"].as_str().unwrap_or("").to_owned(),
                            Duration::from_millis(x["ms"].as_u64().unwrap_or(0)),
                        )),
                        None => Err(x["err"].as_str().unwrap_or("no exit status").to_owned()),
                    })
                    .collect(),
            )
        }
    }
}

/// Starts the job `k` unless it is running or answered, then waits for its
/// result until `deadline`. None: still running. Err(None): no job could be
/// made (run it in the call); Err(Some(why)): it ended without a result, and
/// `why` names what its process last wrote ([`died`]).
#[allow(clippy::too_many_arguments)]
fn attend(
    git: &Git,
    k: &str,
    label: &str,
    job: &serde_json::Value,
    files: &[(&str, &str)],
    start: Starter,
    deadline: Instant,
) -> Option<Result<String, Option<String>>> {
    let Ok(root) = git.local_dir(DIR) else {
        return Some(Err(None));
    };
    let dir = root.join(k);
    // A job that died without a result is UNKNOWN once; asking again starts anew.
    if dir.join("started").exists() && !dir.join("result").exists() && !running(&dir) {
        let why = died(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        return Some(Err(Some(why)));
    }
    if !dir.join("result").exists() && !running(&dir) {
        stop_others(git, label, job, &dir);
        if make(&dir, label, job, files, start).is_err() {
            let _ = std::fs::remove_dir_all(&dir);
            return Some(Err(None));
        }
    }
    loop {
        if let Some(text) = read(&dir, "result") {
            let _ = std::fs::remove_dir_all(&dir);
            return Some(Ok(text));
        }
        if !running(&dir) {
            let why = died(&dir);
            let _ = std::fs::remove_dir_all(&dir);
            return Some(Err(Some(why)));
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(POLL);
    }
}

/// Why the job in `dir` ended without a result: the last line its process
/// wrote to its log (`war hook verify: ...`), so the error is reported where
/// it is asked about, not left in a file under `.git` (Argos 0.8 trial 8: a
/// failed checkout read as "not observed yet" while its job kept failing).
fn died(dir: &Path) -> String {
    let log = read(dir, "log").unwrap_or_default();
    match log.lines().map(str::trim).rev().find(|l| !l.is_empty()) {
        Some(last) => format!("job ended without a verdict: {last}"),
        None => "job ended without a verdict".to_owned(),
    }
}

fn job_of(dir: &Path) -> serde_json::Value {
    let job = read(dir, "job.json").unwrap_or_default();
    serde_json::from_str(&job).unwrap_or_default()
}

/// Stop what `job` supersedes for `label`: a job over another tree, or one of
/// the same kind (its key differs, so its argv or timeout did). A `run` is
/// never superseded. A running job's process tree is killed (the verifier
/// runs in a process group of its own) and its throwaway checkouts removed;
/// a finished one's unread result goes too, since no `war done` can record it.
fn stop_others(git: &Git, label: &str, job: &serde_json::Value, keep: &Path) {
    for d in jobs(git) {
        let other = job_of(&d);
        let superseded = other["kind"] != "run"
            && (other["tree"] != job["tree"] || other["kind"] == job["kind"]);
        if d == keep || read(&d, "label").as_deref() != Some(label) || !superseded {
            continue;
        }
        let live = !d.join("result").exists() && running(&d);
        if live && let Some(pid) = read(&d, "pid").and_then(|p| p.trim().parse::<u32>().ok()) {
            let mut args = vec!["-KILL".to_owned(), "--".to_owned()];
            args.extend(
                family(pid)
                    .iter()
                    .flat_map(|p| [format!("-{p}"), p.to_string()]),
            );
            let _ = std::process::Command::new("kill")
                .args(&args)
                .stderr(std::process::Stdio::null())
                .status();
            if let Ok(v) = git.local_dir("verify")
                && let Ok(dirs) = std::fs::read_dir(v)
            {
                let pre = format!("{pid}-");
                for w in dirs.flatten().map(|w| w.path()) {
                    if w.file_name()
                        .is_some_and(|n| n.to_string_lossy().starts_with(&pre))
                    {
                        let _ = git.ok(&[
                            "worktree",
                            "remove",
                            "--force",
                            "--force",
                            &w.to_string_lossy(),
                        ]);
                        let _ = std::fs::remove_dir_all(w);
                    }
                }
                let _ = git.ok(&["worktree", "prune"]);
            }
        }
        let _ = std::fs::remove_dir_all(&d);
        if live && let Ok(mut s) = STOPPED.lock() {
            s.push(label.to_owned());
        }
    }
}

/// `pid` and every process descended from it, read from `/proc`.
fn family(pid: u32) -> Vec<u32> {
    let parent = |p: u32| {
        let stat = std::fs::read_to_string(format!("/proc/{p}/stat")).ok()?;
        let after = stat.get(stat.rfind(')')? + 1..)?;
        after.split_whitespace().nth(1)?.parse::<u32>().ok()
    };
    let procs: Vec<(u32, u32)> = std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter_map(|p| Some((p, parent(p)?)))
        .collect();
    let mut out = vec![pid];
    let mut i = 0;
    while let Some(&p) = out.get(i) {
        out.extend(procs.iter().filter(|(_, pp)| *pp == p).map(|(c, _)| *c));
        i += 1;
    }
    out
}

/// Whether this process stopped a running job for `label`.
pub fn stopped(label: &str) -> bool {
    STOPPED.lock().is_ok_and(|s| s.iter().any(|l| l == label))
}

/// A fresh job in `dir`, started: its files, label, `job.json` and start time.
fn make(
    dir: &Path,
    label: &str,
    job: &serde_json::Value,
    files: &[(&str, &str)],
    start: Starter,
) -> std::io::Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir)?;
    files.iter().try_for_each(|(n, t)| write(dir, n, t))?;
    write(dir, "label", label)?;
    write(dir, "job.json", &job.to_string())?;
    write(dir, "started", &now().to_string())?;
    start(dir)
}

/// Start the detached job keyed by `parts` unless it is running, stopping
/// what it supersedes for `label` (an acceptance observation of an older
/// head); not waited on. Ok(Some(why)): the same job had ended without a
/// result, and `why` is what it last wrote; it is started again.
pub fn supersede(
    git: &Git,
    parts: &[&str],
    label: &str,
    job: &serde_json::Value,
    start: Starter,
) -> Result<Option<String>, String> {
    let dir = git.local_dir(DIR).map_err(|r| r.detail)?.join(hash(parts));
    if dir.join("result").exists() || running(&dir) {
        return Ok(None);
    }
    let failed = dir.join("started").exists().then(|| died(&dir));
    stop_others(git, label, job, &dir);
    make(&dir, label, job, &[], start).map_err(|e| e.to_string())?;
    Ok(failed)
}

/// Start or join the job keyed by `parts` and wait for its result until
/// `deadline`; None while it runs.
pub fn observe(
    git: &Git,
    parts: &[&str],
    label: &str,
    job: &serde_json::Value,
    start: Starter,
    deadline: Instant,
) -> Option<Result<String, String>> {
    Some(
        attend(git, &hash(parts), label, job, &[], start, deadline)?
            .map_err(|e| e.unwrap_or_else(|| "could not start its job".to_owned())),
    )
}

/// Starts the detached job keyed by `parts` (`war run`'s), unless one is still
/// running; it is not waited on.
pub fn detach(
    git: &Git,
    parts: &[&str],
    label: &str,
    job: &serde_json::Value,
    files: &[(&str, &str)],
    start: Starter,
) -> Result<(), String> {
    let dir = git.local_dir(DIR).map_err(|r| r.detail)?.join(hash(parts));
    if running(&dir) && !dir.join("result").exists() {
        return Err("it is still running".into());
    }
    make(&dir, label, job, files, start).map_err(|e| e.to_string())
}

/// The detached job keyed by `parts`: how long it has run and the most it
/// may (None: no limit is set), while it runs; None when it is not running.
pub fn live(git: &Git, parts: &[&str]) -> Option<(u64, Option<u64>)> {
    let dir = git.local_dir(DIR).ok()?.join(hash(parts));
    let started = read(&dir, "started")?.trim().parse::<u64>().ok()?;
    (!dir.join("result").exists() && running(&dir))
        .then(|| (now().saturating_sub(started), limit_of(&dir)))
}

/// Wait until `deadline` for the detached job keyed by `parts`: its result,
/// read once (its directory removed), or Err when it ended without one or
/// there is none; None while it runs.
pub fn join(git: &Git, parts: &[&str], deadline: Instant) -> Option<Result<String, String>> {
    let Ok(root) = git.local_dir(DIR) else {
        return Some(Err("no job directory".into()));
    };
    let dir = root.join(hash(parts));
    loop {
        if let Some(text) = read(&dir, "result") {
            let _ = std::fs::remove_dir_all(&dir);
            return Some(Ok(text));
        }
        if !running(&dir) {
            let _ = std::fs::remove_dir_all(&dir);
            return Some(Err("it ended without a result".into()));
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(POLL);
    }
}

/// A job for `label` is running, or has a verdict nobody has read.
pub fn exists(git: &Git, label: &str) -> bool {
    jobs(git).iter().any(|d| {
        read(d, "label").as_deref() == Some(label) && (d.join("result").exists() || running(d))
    })
}

/// `war done`'s reply while `id`'s `run` commands or verifier are still
/// running: exit 2, nothing recorded. None when nothing is.
pub fn verifying(
    git: &Git,
    id: &str,
    results: &[crate::CondResult],
) -> Option<crate::verbs::Reply> {
    let running = |d: &str| results.iter().any(|r| r.detail == d);
    let what = if running(crate::eval::RUNNING_CMDS) {
        "its `run` commands have run"
    } else if running(crate::repro::RUNNING) {
        "the last FAIL's reproducer has run"
    } else if running(crate::eval::RUNNING) {
        "the blind verifier has run"
    } else if running(crate::accept::RUNNING) {
        "the acceptance checks have run"
    } else {
        return None;
    };
    let label = if running(crate::accept::RUNNING) {
        crate::accept::LABEL
    } else {
        id
    };
    let (secs, limit) = running_for(git, label).unwrap_or_default();
    // The caller sets how long it waits (freehand's model-set timeouts): the
    // time left is the fact it sets it by (Argos 0.8 trial 6: `war done`
    // asked 127 times, each step re-reading the whole session). With no
    // limit set there is none to say.
    let mut text = match limit {
        Some(limit) => {
            let rest = limit.saturating_sub(secs).max(1);
            format!(
                "done.verifying: {id}: {what} {secs}s of at most {limit}s and carries on without you.\n\
                 `war done {id} --wait {rest}` waits for the rest; give that command {rest}s or more.\n"
            )
        }
        None => format!(
            "done.verifying: {id}: {what} {secs}s, with no time limit set, and carries on without you.\n\
             `war done {id} --wait <seconds>` waits that long; give that command as many seconds or more.\n"
        ),
    };
    if stopped(id) {
        text.push_str("the job judging this document's previous tree was stopped\n");
    }
    let rule = "done.verifying";
    Some(crate::verbs::Reply::not(2, rule, Some(id), text))
}

/// How long the job for `label` has run, in seconds, and the most it may
/// run (None: no limit is set), when one is running.
pub fn running_for(git: &Git, label: &str) -> Option<(u64, Option<u64>)> {
    jobs(git)
        .into_iter()
        .filter(|d| read(d, "label").as_deref() == Some(label) && running(d))
        .filter_map(|d| {
            let s = read(&d, "started")?.trim().parse::<u64>().ok()?;
            Some((now().saturating_sub(s), limit_of(&d)))
        })
        .max_by_key(|(s, _)| *s)
}

/// The most a job may run: its timeout, once per command for `commands`;
/// None when the user set none.
fn limit_of(dir: &Path) -> Option<u64> {
    let v = job_of(dir);
    let each = v["timeout"].as_u64()?;
    Some(each * v["cmds"].as_array().map_or(1, |c| c.len().max(1) as u64))
}

fn jobs(git: &Git) -> Vec<PathBuf> {
    let Ok(root) = git.local_dir(DIR) else {
        return vec![];
    };
    std::fs::read_dir(root)
        .map(|it| {
            it.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default()
}

/// The labels of jobs that finished since they were last reported, each
/// reported once, with the job's kind (`verify`, `commands` or `run`); stale
/// jobs are removed.
pub fn ready(git: &Git) -> Vec<(String, String)> {
    let mut out = vec![];
    for d in jobs(git) {
        let started = read(&d, "started").and_then(|s| s.trim().parse::<u64>().ok());
        if started.is_none_or(|s| now().saturating_sub(s) > STALE) {
            let _ = std::fs::remove_dir_all(&d);
            continue;
        }
        if d.join("result").exists() && !d.join("told").exists() {
            let _ = write(&d, "told", "");
            let job = read(&d, "job.json").unwrap_or_default();
            let kind = serde_json::from_str::<serde_json::Value>(&job).unwrap_or_default();
            let kind = kind["kind"].as_str().unwrap_or("verify").to_owned();
            out.extend(read(&d, "label").map(|l| (l, kind)));
        }
    }
    out.sort();
    out.dedup();
    out
}

/// `war hook verify <dir>`: run the job in `dir` and write its verdict.
pub fn run(git: &Git, dir: &Path) -> Result<(), String> {
    write(dir, "pid", &std::process::id().to_string()).map_err(|e| e.to_string())?;
    let job: serde_json::Value = serde_json::from_str(&read(dir, "job.json").ok_or("no job.json")?)
        .map_err(|e| e.to_string())?;
    if job["kind"] == "commands" {
        return run_commands(dir, &job);
    }
    if job["kind"] == "run" {
        let ended = crate::run::work(git, &job, &read(dir, "packet").unwrap_or_default())?;
        return write(dir, "result", &ended).map_err(|e| e.to_string());
    }
    if job["kind"] == "accept" {
        let oid = crate::accept::run_job(git, &job)?;
        return write(dir, "result", &oid).map_err(|e| e.to_string());
    }
    let argv: Vec<String> = job["argv"]
        .as_array()
        .ok_or("no argv")?
        .iter()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let cfg = Config {
        argv,
        timeout: job["timeout"].as_u64().map(Duration::from_secs),
        budget: job["budget"].as_str().unwrap_or(verify::BUDGET).to_owned(),
    };
    let n = job["n"].as_u64().unwrap_or(0) as usize;
    let tree = job["tree"].as_str().ok_or("no tree")?;
    let packet = read(dir, "packet").ok_or("no packet")?;
    let run = verify::judge(git, &cfg, tree, &packet, n);
    write(dir, "result", &encode(&run)).map_err(|e| e.to_string())
}

/// A `commands` job: each command in the job's root, in order, under its
/// timeout; then whether the tree is still the one they ran over.
fn run_commands(dir: &Path, job: &serde_json::Value) -> Result<(), String> {
    let root = Path::new(job["root"].as_str().ok_or("no root")?);
    let limit = job["timeout"].as_u64().map(Duration::from_secs);
    let mut ran = vec![];
    for cmd in job["cmds"].as_array().ok_or("no cmds")? {
        let started = Instant::now();
        let exit = crate::eval::sh(cmd.as_str().unwrap_or("false"), root, limit, None);
        let ms = started.elapsed().as_millis() as u64;
        ran.push(match exit {
            Ok((ok, out)) => serde_json::json!({"ok": ok, "out": out, "ms": ms}),
            Err(e) => serde_json::json!({"err": e, "ms": ms}),
        });
    }
    let now = Git::new(root).work_tree().ok();
    let changed = now.as_deref() != job["tree"].as_str();
    let result = serde_json::json!({"changed": changed, "ran": ran});
    write(dir, "result", &result.to_string()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_survives_its_encoding() {
        let run = Run {
            verdicts: vec![
                Verdict {
                    outcome: Outcome::Fail,
                    reason: "Alt+Left does nothing in the URL field".into(),
                },
                Verdict {
                    outcome: Outcome::Pass,
                    reason: "ok".into(),
                },
            ],
            program: "opencode".into(),
            usage: Some("tokens=10".into()),
            reproduce: vec![Some("! grep -q back src/url.rs".into()), None],
        };
        assert_eq!(decode(&encode(&run), 2), Some(run.clone()));
        assert_eq!(
            decode(&encode(&run), 3),
            None,
            "a short verdict list is no verdict"
        );
    }

    #[test]
    fn the_key_follows_what_is_judged() {
        let cfg = Config {
            argv: vec!["v".into()],
            timeout: Some(Duration::from_secs(1)),
            budget: verify::BUDGET.into(),
        };
        assert_eq!(key(&cfg, "t", "p", 1), key(&cfg, "t", "p", 1));
        let open = Config {
            timeout: None,
            ..cfg.clone()
        };
        assert_ne!(
            key(&cfg, "t", "p", 1),
            key(&open, "t", "p", 1),
            "a job under a limit is not the one with none"
        );
        assert_ne!(key(&cfg, "t", "p", 1), key(&cfg, "t2", "p", 1));
        assert_ne!(key(&cfg, "t", "p", 1), key(&cfg, "t", "p2", 1));
        assert_ne!(key(&cfg, "t", "p", 1), key(&cfg, "t", "p", 2));
    }
}
