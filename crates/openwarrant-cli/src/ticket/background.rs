// SPDX-License-Identifier: Apache-2.0
//! #492: a long `[tickets] done_test` runs in the background, and a later
//! `war done` reports it.
//!
//! A tool call that runs for minutes leaves the model idle for minutes, and a
//! provider's prompt cache may expire meanwhile; a harness's tool timeout may
//! kill the call outright. So the repository's test runs in a detached
//! process (`war __done-test-run`), in the shared `build` slot, and the
//! `war done` that started it waits for it at most `[tickets]
//! done_test_background` seconds (default 90, under a 120 s harness
//! timeout; `0` turns this off). A run
//! whose last recorded duration is past that returns at once.
//!
//! - Finished within the wait: the answer is the one a foreground run gives.
//! - Not finished: `running (<id>), war done <target> again for the result`,
//!   a refusal, so nothing is ticked and nothing reads as done.
//! - A later `war done` reports it: a pass ticks; a fail refuses with the
//!   end of its output; still running is the same one line, after waiting at
//!   most the threshold again.
//! - A run whose process is gone without a result is UNKNOWN
//!   (`ticket.check-lost`), never a pass, and the next `war done` runs it again.
//!
//! One run per command per checkout: the record is created exclusively
//! (written whole, then hard-linked into place), so two `war done` calls at
//! once start one run and both report it. A run's result counts for the tree
//! it started on: reported later over a different tree, it is discarded and
//! the test runs again. The `war done` that reports a pass keeps it
//! (OW-ADR-0038), so a cached pass stays instant.
//!
//! The record and the result live under the clone's git common directory,
//! beside the done-test pass cache, never in the work tree.

use std::time::{Duration, Instant};

use camino::{Utf8Path, Utf8PathBuf};
use serde::{Deserialize, Serialize};

use super::ladder::{self, CheckRound, Run};
use super::{Outcome, Store, Ticket};
use crate::repo::Repository;

/// `[tickets] done_test_background` when unset, in seconds.
pub const DEFAULT_THRESHOLD_SECS: u64 = 90;
/// The refusal while a run is still going.
pub const RUNNING: &str = "ticket.check-running";
/// A run whose process ended without a result: UNKNOWN.
pub const LOST: &str = "ticket.check-lost";
/// The hidden command the detached run is.
pub const COMMAND: &str = "__done-test-run";

const RUN_SCHEMA: &str = "oh.war/done-test-run/v1";
const RESULT_SCHEMA: &str = "oh.war/done-test-result/v1";
const LAST_SCHEMA: &str = "oh.war/done-test-last/v1";
const POLL: Duration = Duration::from_millis(100);
const TAIL_LINES: usize = 8;
const TAIL_BYTES: usize = 800;

/// A run, as the `war done` that started it recorded it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Record {
    schema: String,
    run: String,
    cmd: String,
    root: String,
    /// The work tree it started on (OW-ADR-0038's key).
    tree: String,
    /// The ticket whose output directory holds its output.
    ticket: String,
    timeout_secs: Option<u64>,
    /// The slot the run takes; `None` when an ancestor of the starter held it.
    slot: Option<String>,
    actor: String,
    /// The claim locks the starter held on the ticket, with each claim's
    /// id: the run renews these leases while it runs, and nothing else.
    #[serde(default)]
    leases: Vec<(String, String)>,
    #[serde(default)]
    lease_secs: u64,
    since: u64,
    /// The runner, once spawned; the starter until then.
    pid: u32,
    start: Option<u64>,
}

/// What the run found, written whole by the runner when it ends.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Finished {
    schema: String,
    run: String,
    commit: Option<String>,
    status: String,
    reason: Option<String>,
    verdict: String,
    duration_ms: u64,
    stdout_sha256: Option<String>,
    output: String,
    tail: String,
}

struct Files {
    record: Utf8PathBuf,
    result: Utf8PathBuf,
    last: Utf8PathBuf,
}

fn files(common: &Utf8Path, cmd: &str, root: &Utf8Path) -> Files {
    let dir = common.join("openwarrant/done-test");
    let key = openwarrant_compiler::sha256_hex(format!("{cmd}\0{root}").as_bytes());
    let by_cmd = openwarrant_compiler::sha256_hex(cmd.as_bytes());
    Files {
        record: dir.join(format!("run-{}.json", &key[..32])),
        result: dir.join(format!("run-{}.result.json", &key[..32])),
        last: dir.join(format!("last-{}.json", &by_cmd[..32])),
    }
}

/// What `war done` does with `done_test` now.
pub enum Answer {
    /// Run it here, as before: off, or the background cannot be used.
    Foreground,
    /// Still running, or lost: the refusal to return.
    Refused(Box<Outcome>),
    /// Another `war done` reported the run and kept its pass meanwhile.
    Cached(CheckRound),
    /// It finished. `late`: another `war done` started it, so the answer
    /// carries the end of its output.
    Finished {
        round: CheckRound,
        late: bool,
        tail: String,
    },
}

/// The threshold `[tickets] done_test_background` sets: `None` is off.
#[must_use]
pub fn threshold(configured: Option<u64>) -> Option<Duration> {
    match configured.unwrap_or(DEFAULT_THRESHOLD_SECS) {
        0 => None,
        s => Some(Duration::from_secs(s)),
    }
}

/// How long the last run of `cmd` took in this clone, whatever it found.
#[must_use]
pub fn expected(root: &Utf8Path, cmd: &str) -> Option<Duration> {
    let common = crate::go::git::common_dir(root)?;
    let text = std::fs::read_to_string(files(&common, cmd, root).last).ok()?;
    let v: serde_json::Value = serde_json::from_str(&text).ok()?;
    (v.get("cmd")?.as_str()? == cmd).then_some(())?;
    Some(Duration::from_millis(v.get("duration_ms")?.as_u64()?))
}

/// What `war done --dry-run` says: `Some("running (<id>)")` while one runs
/// here, `Some("in the background: last run <d>, over <t>")` when one
/// would return at once, else `None` (it runs, and is waited for).
#[must_use]
pub fn would(root: &Utf8Path, cmd: &str, threshold: Duration) -> Option<String> {
    let common = crate::go::git::common_dir(root)?;
    let f = files(&common, cmd, root);
    if let Some(Ok(rec)) = read::<Record>(&f.record)
        && matches!(ended(&f, &rec), Ended::Running)
    {
        return Some(format!("running in the background ({})", short(&rec.run)));
    }
    let e = expected(root, cmd).filter(|e| *e > threshold)?;
    Some(format!(
        "in the background: last run {}, over {}",
        span(e),
        span(threshold)
    ))
}

/// `[tickets] done_test` for `what`, through the background: start a run,
/// or report the one that is going. `tree` is the work tree now.
pub fn run(
    store: &Store,
    root: &Utf8Path,
    t: &Ticket,
    what: &str,
    cmd: &str,
    tree: &str,
    threshold: Duration,
) -> Answer {
    if crate::vfs::is_hosted() {
        return Answer::Foreground;
    }
    let Some(common) = crate::go::git::common_dir(root) else {
        return Answer::Foreground;
    };
    let f = files(&common, cmd, root);
    let expected = expected(root, cmd);
    for attempt in 0..4 {
        let rec = match read::<Record>(&f.record) {
            None if attempt > 0
                && let Some(round) = ladder::cached_round(root, cmd, tree) =>
            {
                return Answer::Cached(round);
            }
            None => match start(store, root, t, cmd, tree, &f) {
                Ok(Some((rec, child))) => {
                    let budget = if expected.is_some_and(|e| e > threshold) {
                        Duration::ZERO
                    } else {
                        threshold
                    };
                    match wait(&f, &rec, budget, Some(child), false, what, expected) {
                        Some(answer) => return answer,
                        None => continue,
                    }
                }
                // Someone else created it first: report theirs.
                Ok(None) => continue,
                Err(()) => return Answer::Foreground,
            },
            Some(Err(why)) => {
                return Answer::Refused(Box::new(Outcome::unknown(
                    LOST,
                    f.record.to_string(),
                    format!(
                        "the background run's record cannot be read ({why}); nothing was \
                         ticked. Remove {} to run it again",
                        f.record
                    ),
                )));
            }
            Some(Ok(rec)) => rec,
        };
        if let Some(done) = finished(&f, &rec) {
            discard(&f, &rec);
            if rec.tree != tree {
                // Over another tree: it says nothing about this one.
                continue;
            }
            return finish(&rec, done, true);
        }
        match ended(&f, &rec) {
            Ended::Running => {}
            Ended::Gone => continue,
            Ended::Dead => {
                if finished(&f, &rec).is_some() {
                    continue;
                }
                discard(&f, &rec);
                if rec.tree != tree {
                    continue;
                }
                return Answer::Refused(lost(&rec, what));
            }
        }
        if rec.tree != tree {
            return Answer::Refused(Box::new(Outcome::refused(
                RUNNING,
                crate::init::CONFIG_FILE,
                format!(
                    "running ({}) over an earlier tree, war done {what} again for a run over this one",
                    short(&rec.run)
                ),
            )));
        }
        match wait(&f, &rec, threshold, None, true, what, expected) {
            Some(answer) => return answer,
            None => continue,
        }
    }
    Answer::Foreground
}

enum Ended {
    Running,
    /// Its process is gone.
    Dead,
    /// Its record is gone or names another run: another `war done` took it.
    Gone,
}

/// Whether `rec`'s run has ended, judged on its record as it is now (the
/// starter writes the runner's pid over its own once it has spawned it).
fn ended(f: &Files, rec: &Record) -> Ended {
    let now = || match read::<Record>(&f.record) {
        Some(Ok(r)) if r.run == rec.run => Some(r),
        _ => None,
    };
    let Some(seen) = now() else {
        return Ended::Gone;
    };
    if crate::resources::process_alive(seen.pid, seen.start) != Some(false) {
        return Ended::Running;
    }
    match now() {
        Some(again) if again.pid == seen.pid => Ended::Dead,
        Some(_) => Ended::Running,
        None => Ended::Gone,
    }
}

/// Create the record and spawn the runner. `Ok(None)`: another `war done`
/// created it first. `Err`: the background cannot be used here.
fn start(
    store: &Store,
    root: &Utf8Path,
    t: &Ticket,
    cmd: &str,
    tree: &str,
    f: &Files,
) -> Result<Option<(Record, std::process::Child)>, ()> {
    let exe = std::env::current_exe().map_err(|_| ())?;
    let me = std::process::id();
    let held = crate::resources::held_by_caller(crate::resources::BUILD);
    let mut rec = Record {
        schema: RUN_SCHEMA.to_owned(),
        run: openwarrant_core::WarUuid::mint().to_string(),
        cmd: cmd.to_owned(),
        root: root.to_string(),
        tree: tree.to_owned(),
        ticket: t.id().to_owned(),
        timeout_secs: store.done_test_timeout,
        slot: (!held).then(|| crate::resources::BUILD.to_owned()),
        actor: store.actor.clone(),
        leases: store
            .held_locks(t.id())
            .into_iter()
            .map(|(p, c)| (p.to_string(), c))
            .collect(),
        lease_secs: store.lease_secs,
        since: super::now_secs(),
        pid: me,
        start: crate::resources::process_start(me),
    };
    let bytes = serde_json::to_vec(&rec).map_err(|_| ())?;
    match create_new(&f.record, &bytes) {
        Ok(true) => {}
        Ok(false) => return Ok(None),
        Err(_) => return Err(()),
    }
    // Its output is disposable state, never a change to the checkout.
    crate::go::git::exclude(root, ladder::OUTPUT_DIR);
    let mut command = std::process::Command::new(exe);
    command
        .arg(COMMAND)
        .arg(f.record.as_str())
        .current_dir(root)
        .env(
            crate::resources::HELD_ENV,
            crate::resources::held_with(crate::resources::BUILD),
        )
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // Its own process group: a Ctrl-C, or a harness ending the call,
        // is not for it.
        command.process_group(0);
    }
    let Ok(child) = command.spawn() else {
        let _ = std::fs::remove_file(&f.record);
        return Err(());
    };
    rec.pid = child.id();
    rec.start = crate::resources::process_start(rec.pid);
    if let Ok(bytes) = serde_json::to_vec(&rec) {
        let _ = write_whole(&f.record, &bytes);
    }
    Ok(Some((rec, child)))
}

/// Wait at most `budget` for `rec`'s result. `None`: another `war done`
/// took it meanwhile; look again.
fn wait(
    f: &Files,
    rec: &Record,
    budget: Duration,
    mut child: Option<std::process::Child>,
    late: bool,
    what: &str,
    expected: Option<Duration>,
) -> Option<Answer> {
    let until = Instant::now() + budget;
    loop {
        if let Some(done) = finished(f, rec) {
            discard(f, rec);
            if let Some(mut c) = child {
                let _ = c.wait();
            }
            return Some(finish(rec, done, late));
        }
        let state = match child.as_mut().map(std::process::Child::try_wait) {
            Some(Ok(Some(_)) | Err(_)) => Ended::Dead,
            Some(Ok(None)) => Ended::Running,
            None => ended(f, rec),
        };
        match state {
            Ended::Running => {}
            Ended::Gone => return finished(f, rec).map(|done| finish(rec, done, late)),
            Ended::Dead => {
                if let Some(done) = finished(f, rec) {
                    discard(f, rec);
                    return Some(finish(rec, done, late));
                }
                discard(f, rec);
                return Some(Answer::Refused(lost(rec, what)));
            }
        }
        if Instant::now() >= until {
            if let Some(mut c) = child {
                // A long-lived caller (`war mcp`) reaps it; a command that
                // exits leaves it to run on.
                std::thread::spawn(move || {
                    let _ = c.wait();
                });
            }
            return Some(Answer::Refused(running(rec, what, expected)));
        }
        std::thread::sleep(POLL);
    }
}

fn finish(rec: &Record, done: Finished, late: bool) -> Answer {
    let verdict = match done.verdict.as_str() {
        "pass" => "pass",
        "fail" => "fail",
        _ => "unknown",
    };
    Answer::Finished {
        round: CheckRound {
            run: rec.run.clone(),
            runs: vec![Run {
                kind: "test",
                name: ladder::DEFAULT_NAME.to_owned(),
                cmd: rec.cmd.clone(),
                item: None,
                verdict,
                gating: true,
                status: done.status,
                reason: done.reason,
                value: None,
                target: None,
                direction: None,
                mode: None,
                duration_ms: u128::from(done.duration_ms),
                stdout_sha256: done.stdout_sha256,
                output: done.output,
            }],
            commit: done.commit,
        },
        late,
        tail: done.tail,
    }
}

fn running(rec: &Record, what: &str, expected: Option<Duration>) -> Box<Outcome> {
    let so_far = Duration::from_secs(super::now_secs().saturating_sub(rec.since));
    let when = match expected {
        Some(e) if e > so_far => format!(", ~{} left", span(e - so_far)),
        _ => format!(", {} so far", span(so_far)),
    };
    Box::new(Outcome::refused(
        RUNNING,
        crate::init::CONFIG_FILE,
        format!(
            "running ({}{when}), war done {what} again for the result",
            short(&rec.run)
        ),
    ))
}

fn lost(rec: &Record, what: &str) -> Box<Outcome> {
    Box::new(Outcome::unknown(
        LOST,
        crate::init::CONFIG_FILE,
        format!(
            "the background run {} of `{}` ended without a result (pid {}): not a pass and not \
             a fail; nothing was ticked. war done {what} again runs it again",
            short(&rec.run),
            rec.cmd,
            rec.pid
        ),
    ))
}

/// `r-` and the first twelve hex digits of a run id.
fn short(run: &str) -> String {
    let hex: String = run
        .chars()
        .filter(char::is_ascii_hexdigit)
        .take(12)
        .collect();
    format!("r-{hex}")
}

/// `45s`, `3m`, `1h05m`.
fn span(d: Duration) -> String {
    let s = d.as_secs();
    if s < 120 {
        format!("{s}s")
    } else if s < 3600 {
        format!("{}m", s.div_ceil(60))
    } else {
        format!("{}h{:02}m", s / 3600, (s % 3600) / 60)
    }
}

/// The result of `rec`, once its runner wrote one.
fn finished(f: &Files, rec: &Record) -> Option<Finished> {
    match read::<Finished>(&f.result) {
        Some(Ok(done)) if done.run == rec.run && done.schema == RESULT_SCHEMA => Some(done),
        _ => None,
    }
}

/// Remove `rec`'s record and result, each only while it is still `rec`'s.
fn discard(f: &Files, rec: &Record) {
    if matches!(read::<Record>(&f.record), Some(Ok(r)) if r.run == rec.run) {
        let _ = std::fs::remove_file(&f.record);
    }
    if matches!(read::<Finished>(&f.result), Some(Ok(r)) if r.run == rec.run) {
        let _ = std::fs::remove_file(&f.result);
    }
}

fn read<T: for<'de> Deserialize<'de>>(path: &Utf8Path) -> Option<Result<T, String>> {
    match std::fs::read(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => Some(Err(e.to_string())),
        Ok(bytes) => Some(serde_json::from_slice(&bytes).map_err(|e| e.to_string())),
    }
}

fn temp(path: &Utf8Path) -> Utf8PathBuf {
    let dir = path.parent().unwrap_or(Utf8Path::new("."));
    dir.join(format!(
        ".{}.{}.{}.tmp",
        path.file_name().unwrap_or("run"),
        std::process::id(),
        openwarrant_core::WarUuid::mint()
    ))
}

/// Write `bytes` to `path` only if nothing is there: written whole, then
/// hard-linked into place. `Ok(false)`: something was.
fn create_new(path: &Utf8Path, bytes: &[u8]) -> std::io::Result<bool> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = temp(path);
    std::fs::write(&tmp, bytes)?;
    let linked = std::fs::hard_link(&tmp, path);
    let _ = std::fs::remove_file(&tmp);
    match linked {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
        Err(e) => Err(e),
    }
}

/// Replace `path` with `bytes`, whole: a reader sees the old bytes or the new.
fn write_whole(path: &Utf8Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = temp(path);
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// The last lines of a run's stdout and stderr, at most [`TAIL_BYTES`].
fn tail_of(root: &Utf8Path, output: &str) -> String {
    let stdout = root.join(output);
    let stderr = Utf8PathBuf::from(
        stdout
            .as_str()
            .strip_suffix(".stdout.txt")
            .map_or_else(String::new, |s| format!("{s}.stderr.txt")),
    );
    let mut text = String::new();
    for p in [&stdout, &stderr] {
        if let Ok(b) = std::fs::read(p) {
            text.push_str(&String::from_utf8_lossy(&b));
            if !text.ends_with('\n') && !text.is_empty() {
                text.push('\n');
            }
        }
    }
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut tail = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    if tail.len() > TAIL_BYTES {
        let mut cut = tail.len() - TAIL_BYTES;
        while !tail.is_char_boundary(cut) {
            cut += 1;
        }
        tail = format!("…{}", &tail[cut..]);
    }
    tail
}

/// `war __done-test-run <record>`: the detached run. Takes the slot, runs
/// the test as `war done` would, records how long it took, and writes the
/// result whole. Prints nothing.
pub fn runner(record: &Utf8Path) -> u8 {
    let Some(Ok(rec)) = read::<Record>(record) else {
        return crate::EXIT_NOT_READY;
    };
    let root = Utf8PathBuf::from(&rec.root);
    let Some(common) = crate::go::git::common_dir(&root) else {
        return crate::EXIT_NOT_READY;
    };
    let f = files(&common, &rec.cmd, &root);
    let mut done = Finished {
        schema: RESULT_SCHEMA.to_owned(),
        run: rec.run.clone(),
        commit: None,
        status: "not_run".to_owned(),
        reason: None,
        verdict: "unknown".to_owned(),
        duration_ms: 0,
        stdout_sha256: None,
        output: String::new(),
        tail: String::new(),
    };
    let place = match rec.slot.as_deref() {
        Some(slot) => crate::resources::hold(&root, slot, &rec.actor).map(Some),
        None => Ok(None),
    };
    match (place, Repository::discover(Some(root.clone()))) {
        (Err(why), _) => {
            done.reason = Some("slot-unknown".to_owned());
            done.tail = why;
        }
        (_, Err(e)) => {
            done.reason = Some("repository".to_owned());
            done.tail = e.to_string();
        }
        (Ok(_place), Ok(repo)) => {
            let _leases = Leases::keep(&rec);
            done.commit = ladder::head_commit(&repo.root);
            let (run, _, output, ms, digest) = ladder::run_one(
                &repo,
                &rec.ticket,
                ladder::DEFAULT_NAME,
                &rec.cmd,
                rec.timeout_secs,
            );
            let (status, reason) = ladder::status_of(&run);
            done.verdict = match run.verdict {
                openwarrant_core::Verdict::Pass if run.satisfies_required_pass() => "pass",
                openwarrant_core::Verdict::Fail => "fail",
                _ => "unknown",
            }
            .to_owned();
            done.status = status;
            done.reason = reason;
            done.duration_ms = u64::try_from(ms).unwrap_or(u64::MAX);
            done.stdout_sha256 = digest;
            done.tail = tail_of(&repo.root, &output);
            done.output = output;
            let last = serde_json::json!({
                "schema": LAST_SCHEMA,
                "cmd": rec.cmd,
                "duration_ms": done.duration_ms,
            });
            let _ = write_whole(&f.last, last.to_string().as_bytes());
        }
    }
    match serde_json::to_vec(&done) {
        Ok(bytes) if write_whole(&f.result, &bytes).is_ok() => crate::EXIT_OK,
        _ => crate::EXIT_NOT_READY,
    }
}

/// While it lives, a thread renews the leases of the claims the run's
/// starter held, as `war admin heartbeat` does: a touch of each lock, only
/// while it still holds the same claim (its id and actor). Dropped when the
/// run ends, and the renewing stops.
struct Leases {
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Leases {
    fn keep(rec: &Record) -> Self {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        if rec.leases.is_empty() || rec.lease_secs == 0 {
            return Self { stop, thread: None };
        }
        let (locks, actor, lease) = (rec.leases.clone(), rec.actor.clone(), rec.lease_secs);
        // A third of the lease, at least a second and at most a minute.
        let every = Duration::from_secs((lease / 3).clamp(1, 60));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut next = Instant::now() + every;
            while !flag.load(std::sync::atomic::Ordering::SeqCst) {
                if Instant::now() >= next {
                    next = Instant::now() + every;
                    for (path, id) in &locks {
                        let path = Utf8Path::new(path);
                        if let Ok(Some(Some(c))) = super::claim::read(path, lease)
                            && c.claim == *id
                            && c.actor == actor
                        {
                            let _ = super::claim::renew(path, &actor, lease);
                        }
                    }
                }
                std::thread::sleep(POLL);
            }
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }
}

impl Drop for Leases {
    fn drop(&mut self) {
        self.stop.store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threshold_reads_zero_as_off() {
        assert_eq!(threshold(None), Some(Duration::from_secs(90)));
        assert_eq!(threshold(Some(0)), None);
        assert_eq!(threshold(Some(5)), Some(Duration::from_secs(5)));
    }

    #[test]
    fn spans_and_ids_are_short() {
        assert_eq!(span(Duration::from_secs(45)), "45s");
        assert_eq!(span(Duration::from_secs(181)), "4m");
        assert_eq!(span(Duration::from_secs(3_900)), "1h05m");
        assert_eq!(
            short("0b9a6f1e-2c3d-4e5f-8a9b-0c1d2e3f4a5b"),
            "r-0b9a6f1e2c3d"
        );
    }

    #[test]
    fn a_record_is_created_once() {
        let dir = tempfile::tempdir().unwrap();
        let p = Utf8PathBuf::from_path_buf(dir.path().join("run.json")).unwrap();
        assert!(create_new(&p, b"{}").unwrap());
        assert!(
            !create_new(&p, b"{\"x\":1}").unwrap(),
            "a second start is refused"
        );
        assert_eq!(std::fs::read(&p).unwrap(), b"{}");
    }
}
