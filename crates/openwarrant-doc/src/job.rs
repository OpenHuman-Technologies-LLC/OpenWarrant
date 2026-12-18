// SPDX-License-Identifier: Apache-2.0
//! A verifier run that outlives the call that started it (Argos 0.8 trial 2).
//!
//! The blind verifier takes minutes; a harness ends a shell command after
//! about two. So `war done` waits for the verdict only as long as its caller
//! can, and the run carries on without it: in a detached `war hook verify`,
//! under `<git common dir>/ow/verify-jobs/<key>/`. The key is what is judged
//! (argv, tree, document, claim count), so asking again joins the same run, and
//! a changed tree starts a new one. The verdict is read once and the job's
//! directory removed; a job whose process died without a verdict is UNKNOWN
//! for every claim, never FAIL.
//!
//! The CLI hands the starter in ([`Starter`], `Repo::verify_start`); with
//! none the run happens inside the call, as before (library tests).

use crate::Outcome;
use crate::git::Git;
use crate::verify::{self, Config, Run, Verdict};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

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
    let mut h = Sha256::new();
    for part in [cfg.argv.join("\0").as_str(), tree, label, &n.to_string()] {
        h.update(part.as_bytes());
        h.update([0]);
    }
    h.update(cfg.timeout.as_secs().to_string());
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
    let Ok(root) = git.local_dir(DIR) else {
        return inline();
    };
    let dir = root.join(key(cfg, tree, label, n));
    // A job that died without a verdict is UNKNOWN once; asking again starts anew.
    if dir.join("started").exists() && !dir.join("result").exists() && !running(&dir) {
        let _ = std::fs::remove_dir_all(&dir);
        return Some(unknown(cfg, n, "verifier job ended without a verdict"));
    }
    if !dir.join("result").exists() && !running(&dir) {
        let job = serde_json::json!({
            "argv": cfg.argv, "timeout": cfg.timeout.as_secs(), "tree": tree, "n": n,
        });
        let _ = std::fs::remove_dir_all(&dir);
        let made = std::fs::create_dir_all(&dir)
            .and_then(|()| write(&dir, "packet", packet))
            .and_then(|()| write(&dir, "label", label))
            .and_then(|()| write(&dir, "job.json", &job.to_string()))
            .and_then(|()| write(&dir, "started", &now().to_string()))
            .and_then(|()| start(&dir));
        if made.is_err() {
            let _ = std::fs::remove_dir_all(&dir);
            return inline();
        }
    }
    loop {
        if let Some(text) = read(&dir, "result") {
            let _ = std::fs::remove_dir_all(&dir);
            return Some(
                decode(&text, n)
                    .unwrap_or_else(|| unknown(cfg, n, "verifier job wrote an unreadable verdict")),
            );
        }
        if !running(&dir) {
            let _ = std::fs::remove_dir_all(&dir);
            return Some(unknown(cfg, n, "verifier job ended without a verdict"));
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

/// `war done`'s reply while `id`'s verifier is still running: exit 2,
/// nothing recorded.
pub fn verifying(git: &Git, id: &str) -> crate::verbs::Reply {
    let secs = running_for(git, id).unwrap_or(0);
    crate::verbs::Reply::not(
        2,
        "done.verifying",
        Some(id),
        format!(
            "done.verifying: {id}: the blind verifier has run {secs}s and carries on without you.\n\
             `war done {id}` waits for its verdict; your next war command says when it is in.\n"
        ),
    )
}

/// How long the job for `label` has run, in seconds, when one is running.
pub fn running_for(git: &Git, label: &str) -> Option<u64> {
    jobs(git)
        .into_iter()
        .filter(|d| read(d, "label").as_deref() == Some(label) && running(d))
        .filter_map(|d| read(&d, "started")?.trim().parse::<u64>().ok())
        .map(|s| now().saturating_sub(s))
        .max()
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
/// reported once; stale jobs are removed.
pub fn ready(git: &Git) -> Vec<String> {
    let mut out = vec![];
    for d in jobs(git) {
        let started = read(&d, "started").and_then(|s| s.trim().parse::<u64>().ok());
        if started.is_none_or(|s| now().saturating_sub(s) > STALE) {
            let _ = std::fs::remove_dir_all(&d);
            continue;
        }
        if d.join("result").exists() && !d.join("told").exists() {
            let _ = write(&d, "told", "");
            out.extend(read(&d, "label"));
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
    let argv: Vec<String> = job["argv"]
        .as_array()
        .ok_or("no argv")?
        .iter()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let cfg = Config {
        argv,
        timeout: Duration::from_secs(job["timeout"].as_u64().unwrap_or(600)),
    };
    let n = job["n"].as_u64().unwrap_or(0) as usize;
    let tree = job["tree"].as_str().ok_or("no tree")?;
    let packet = read(dir, "packet").ok_or("no packet")?;
    let run = verify::judge(git, &cfg, tree, &packet, n);
    write(dir, "result", &encode(&run)).map_err(|e| e.to_string())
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
            timeout: Duration::from_secs(1),
        };
        assert_eq!(key(&cfg, "t", "p", 1), key(&cfg, "t", "p", 1));
        assert_ne!(key(&cfg, "t", "p", 1), key(&cfg, "t2", "p", 1));
        assert_ne!(key(&cfg, "t", "p", 1), key(&cfg, "t", "p2", 1));
        assert_ne!(key(&cfg, "t", "p", 1), key(&cfg, "t", "p", 2));
    }
}
