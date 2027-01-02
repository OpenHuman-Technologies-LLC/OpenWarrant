// SPDX-License-Identifier: Apache-2.0
//! `war check --baseline`: every check of this checkout's open handoffs, run
//! once on the tree as it is, before any work. A check the work is meant to
//! make pass should FAIL here, or it shows nothing new. One that is meant to
//! stay green and FAILs here is a trap for the implementer: the writer names
//! it in the handoff (Argos 0.8 trial 10 round 1: the base's live-window test
//! failed under the desktop's display, and the implementer spent 12 steps
//! proving the failure was not its own).
//!
//! Each result is kept under `.git/ow/baseline`, keyed by the command. It is
//! never reused as a PASS (FORMAT-2.0 §8.4); the release gate only says, beside
//! a FAIL, how the same command ended before the work.

use std::fmt::Write as _;
use std::time::Instant;

use sha2::{Digest, Sha256};

use crate::Refusal;
use crate::record::hex;
use crate::verbs::Reply;
use crate::work::{Open, Repo};

fn key(cmd: &str) -> String {
    hex(&Sha256::digest(cmd))
}

/// Run every check once on this tree, keep each result, and say what each
/// result means for the handoff. Exit 0 whatever the checks do: a baseline
/// is expected to fail the checks of work not yet done.
pub fn run(repo: &Repo) -> Result<Reply, Refusal> {
    let idx = repo.index()?;
    let (open, _) = repo.open_docs(&idx)?;
    let docs: Vec<&Open> = open
        .iter()
        .filter(|o| o.here && !o.foreign && super::is_handoff(&o.doc))
        .collect();
    let cmds = super::commands(repo, &docs);
    if cmds.is_empty() {
        let why = "baseline.none: no open handoff with a check here (`war new --handoff TITLE`)";
        return Ok(Reply::not(1, "baseline.none", None, why));
    }
    let tree = repo.git.tree_of("HEAD")?;
    let dir = repo.git.local_dir("baseline")?;
    let (mut text, mut failed) = (String::new(), 0);
    for c in &cmds {
        let t = Instant::now();
        let (word, last) = match crate::eval::sh(c, &repo.root, None, None) {
            Ok((true, _)) => ("PASS", String::new()),
            Ok((false, out)) => {
                let last = out.lines().rev().find(|l| !l.trim().is_empty());
                (
                    "FAIL",
                    last.map(|l| format!(": {}", l.trim())).unwrap_or_default(),
                )
            }
            Err(e) => ("UNKNOWN", format!(": {e}")),
        };
        failed += usize::from(word != "PASS");
        let _ = std::fs::write(dir.join(key(c)), format!("{word}\n{tree}\n{c}\n"));
        let _ = writeln!(text, "{word}  {c}  {}s{last}", t.elapsed().as_secs());
    }
    let _ = write!(
        text,
        "baseline on tree {}: {failed} of {} checks do not PASS before any work. \
         A check the work is meant to make pass should FAIL here, or it shows nothing new; \
         one meant to stay green that FAILs here is a trap, so name it in the handoff.",
        tree.get(..7).unwrap_or(&tree),
        cmds.len()
    );
    Ok(Reply::ok(None, text))
}

/// What the gate adds to a FAIL: how the same command ended before the work,
/// when `war check --baseline` ran it.
pub(super) fn note(repo: &Repo, cmd: &str) -> String {
    let Ok(dir) = repo.git.local_dir("baseline") else {
        return String::new();
    };
    let Ok(kept) = std::fs::read_to_string(dir.join(key(cmd))) else {
        return String::new();
    };
    let mut l = kept.lines();
    let (word, tree) = (l.next().unwrap_or(""), l.next().unwrap_or(""));
    let tree = tree.get(..7).unwrap_or(tree);
    match word {
        "PASS" => format!("  (it PASSed before the work, on tree {tree})"),
        "FAIL" | "UNKNOWN" => format!("  (it also failed before any work, on tree {tree})"),
        _ => String::new(),
    }
}
