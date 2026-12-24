// SPDX-License-Identifier: Apache-2.0
//! Reproducers: a blind verifier's FAIL may leave a script that exits
//! non-zero while the failure holds (Argos 0.8 trial 6: one claim failed five
//! times in a row, each a new verifier session, two of them re-reporting a
//! defect already known). The worker is given the script to run itself, and
//! `war done` runs the last FAILs' scripts before it asks a verifier again:
//! one still failing is that claim's FAIL again, the verifier not asked. One
//! that passes, or a FAIL that left none, goes to the verifier as before; a
//! script never passes a claim.
//!
//! Tool behaviour, not Format: the script is kept in the verifier's `result`
//! event as `ext.reproduce` lines (§8.2 keeps lines a reader does not know),
//! and beside it under `<git common dir>/ow/repro/` for the worker to run.

use crate::eval::Ground;
use crate::git::Git;
use crate::record::{Event, Recorded};
use crate::verify::Claim;
use crate::{CondResult, Outcome};
use std::path::{Path, PathBuf};

/// The event lines a script is kept in, one per line of it.
pub const FIELD: &str = "ext.reproduce";
/// The longest script kept, in bytes: a reproducer is a check, not a program.
pub const CAP: usize = 8 * 1024;
/// A pending claim's detail while the reproducers run detached.
pub const RUNNING: &str = "its reproducer is still running without you";

/// `e` with `script` as its [`FIELD`] lines.
pub fn keep(mut e: Event, script: &str) -> Event {
    for line in script.lines() {
        e = e.with(FIELD, line);
    }
    e
}

/// The script `key`'s last verifier result left, with that result's reason,
/// when it was a FAIL that left one.
pub fn last(events: &[Recorded], key: &str, kind: &str) -> Option<(String, String)> {
    let e = events.iter().rev().map(|r| &r.event).find(|e| {
        e.kind == "result" && e.field("by") == Some("verifier") && e.field("key") == Some(key)
    })?;
    let fail = e.field(kind).is_some_and(|v| v.ends_with("| FAIL"));
    let pre = format!("{FIELD}:");
    let lines: Vec<&str> = e
        .lines
        .iter()
        .filter_map(|l| l.strip_prefix(&pre))
        .map(|l| l.strip_prefix(' ').unwrap_or(l))
        .collect();
    let why = e.field("why").unwrap_or("").to_owned();
    (fail && !lines.is_empty()).then(|| (lines.join("\n") + "\n", why))
}

/// Where the worker finds `key`'s script for `id`, written there.
pub fn path(git: &Git, id: &str, key: &str, script: &str) -> Option<PathBuf> {
    let name: String = format!("{id}-{key}.sh")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || ".-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let p = git.local_dir("repro").ok()?.join(name);
    std::fs::write(&p, script).ok()?;
    Some(p)
}

/// `p` as the worker should type it: from the root when it is under it.
pub fn shown(root: &Path, p: &Path) -> String {
    format!("sh {}", p.strip_prefix(root).unwrap_or(p).display())
}

/// Before the verifier: run the scripts the last FAILs of `pending` left, in
/// `root`, detached like `run` commands, under the verifier's budget. True
/// when the verifier is not to be asked: a script still fails (its claim
/// FAILs again, the others wait for it) or they are still running.
pub fn first(
    g: &Ground,
    root: &Path,
    pending: &[Claim],
    limit: Option<std::time::Duration>,
    out: &mut [CondResult],
) -> bool {
    let left: Vec<(&Claim, String, String)> = pending
        .iter()
        .filter_map(|c| last(g.events, &c.key, c.kind).map(|(s, w)| (c, s, w)))
        .collect();
    if left.is_empty() {
        return false;
    }
    let cmds: Vec<&str> = left.iter().map(|(_, s, _)| s.as_str()).collect();
    let is_pending = |r: &CondResult| pending.iter().any(|c| c.key == r.key);
    let Some(exits) = crate::job::commands(Some(g), root, &cmds, limit) else {
        for r in out.iter_mut().filter(|r| is_pending(r)) {
            r.detail = RUNNING.into();
        }
        return true;
    };
    let id = g.verify.map_or("", |v| v.id.as_str());
    let mut still = vec![];
    for ((c, script, why), exit) in left.iter().zip(&exits) {
        if let Ok((false, said, _)) = exit {
            let run = path(g.git, id, &c.key, script).map_or_else(String::new, |p| shown(root, &p));
            let said = said.lines().rev().find(|l| !l.trim().is_empty());
            let said = said.map_or_else(String::new, |l| {
                format!(": {}", crate::verify::one_line(l.trim(), 160))
            });
            let detail =
                format!("still reproduces ({run} exits non-zero{said}); it failed as: {why}");
            still.push((c.key.clone(), detail));
        }
    }
    let Some((first_key, _)) = still.first().cloned() else {
        return false;
    };
    for r in out.iter_mut().filter(|r| is_pending(r)) {
        match still.iter().find(|(k, _)| *k == r.key) {
            Some((_, d)) => (r.outcome, r.detail) = (Outcome::Fail, d.clone()),
            None => {
                r.detail = format!(
                    "not judged: {first_key} still reproduces; the verifier runs once it no longer does"
                );
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(key: &str, outcome: &str, script: Option<&str>) -> Recorded {
        let mut e = Event::new("result", "W-1")
            .with("by", "verifier")
            .with("key", key)
            .with("prove", &format!("it holds | {outcome}"))
            .with("why", "it does not");
        if let Some(s) = script {
            e = keep(e, s);
        }
        Recorded {
            oid: String::new(),
            event: e,
        }
    }

    #[test]
    fn only_the_last_verdict_of_a_claim_counts_and_only_a_fail() {
        let script = "set -e\n\n! grep -q x src/a.rs\n";
        let fail = result("done.prove[0]", "FAIL", Some(script));
        assert_eq!(
            last(std::slice::from_ref(&fail), "done.prove[0]", "prove"),
            Some((script.to_owned(), "it does not".to_owned()))
        );
        assert_eq!(
            last(std::slice::from_ref(&fail), "done.prove[1]", "prove"),
            None
        );
        let pass = result("done.prove[0]", "PASS", None);
        assert_eq!(last(&[fail.clone(), pass], "done.prove[0]", "prove"), None);
        let bare = result("done.prove[0]", "FAIL", None);
        assert_eq!(last(&[fail, bare], "done.prove[0]", "prove"), None);
    }
}
