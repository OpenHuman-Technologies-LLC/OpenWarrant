// SPDX-License-Identifier: Apache-2.0
//! The limits check at `war done` (§11.1): the change since the take under
//! `limits.deny` is refused with its paths; outside `owns`, it is recorded
//! on the close (Argos 0.8 trial 5: 14 refusals became 14 drops, and the
//! dropped work went unreviewed).
//!
//! The change since the take is this document's, less what another document
//! brought in: a path that, between the commit the work was taken at and
//! HEAD, only commits named for another known document changed
//! (`WAR-3A6H: …`, as `war new`, `war done` and agents' work commits are
//! named), and that neither this work's own commits nor its uncommitted
//! changes touched, is that document's. A merge of another lane into this
//! one is not this work's change (Argos 0.8 trial 4: the gate was dropped
//! and recreated twice over a fix merged in after its take).

use crate::verbs::{NAMES_SHOWN, Reply, TOOL_NAMES};
use crate::work::Repo;
use crate::{Doc, Refusal, path_in, str_list, valid_id};
use std::collections::HashSet;
use std::fmt::Write as _;

/// What the limits check found.
#[derive(Debug)]
pub enum Limits {
    Clean,
    /// Paths outside `owns`: the close records them (`ext.limits.outside`)
    /// and its reply names them.
    Outside {
        value: String,
        lines: String,
    },
    /// A path under `limits.deny`: refused.
    Denied(Reply),
}

/// Changes since `base` under `limits.deny`, refused, or outside `owns`, to
/// record: the paths grouped by directory, at most [`NAMES_SHOWN`] named, the
/// full list in a local report. The document's own file is always its to change.
/// `head` is the commit the work was taken at, when the record has it;
/// `known` says whether an id is a document of this repository. The live
/// guard hook in each harness is a later stage; this is the check at `done`.
pub fn check(
    repo: &Repo,
    doc: &Doc,
    rel: &str,
    (base, head, tree): (&str, Option<&str>, &str),
    known: &dyn Fn(&str) -> bool,
) -> Result<Limits, Refusal> {
    let diff = repo.git.run(
        &["diff", "--name-status", "-z", "--no-renames", base, tree],
        None,
    )?;
    // A document another `war new` added since the base is that work's, not
    // a change of this one.
    let other_doc = |status: &str, p: &str| {
        status == "A"
            && p.strip_prefix(repo.work_dir())
                .and_then(|r| r.strip_prefix('/'))
                .is_some_and(|r| !r.contains('/') && r.ends_with(".md"))
    };
    let id = doc.id().unwrap_or("");
    let theirs = head.map_or_else(HashSet::new, |h| others(repo, id, h, tree, known));
    let fields: Vec<&str> = diff.split('\0').collect();
    let changed: Vec<&str> = fields
        .chunks(2)
        .filter_map(|c| match c {
            [status, p] if !p.is_empty() && *p != rel && !other_doc(status, p) => Some(*p),
            _ => None,
        })
        .filter(|p| !theirs.contains(*p))
        .collect();
    let owns = doc.owns();
    let own_deny = doc.header.get("limits").and_then(|l| l.get("deny"));
    let mut deny = repo.deny();
    deny.extend(str_list(own_deny));
    deny.retain(|d| !TOOL_NAMES.contains(d));
    let denied: Vec<&str> = changed
        .iter()
        .copied()
        .filter(|p| deny.iter().any(|d| path_in(d, p)))
        .collect();
    // An empty `owns` sets no bound.
    let outside: Vec<&str> = changed
        .iter()
        .copied()
        .filter(|p| !owns.is_empty() && !owns.iter().any(|g| path_in(g, p)))
        .filter(|p| !denied.contains(p))
        .collect();
    if denied.is_empty() && outside.is_empty() {
        return Ok(Limits::Clean);
    }
    let mut report = String::new();
    for (label, list) in [("denied", &denied), ("outside owns", &outside)] {
        for p in list.iter() {
            let _ = writeln!(report, "{label}\t{p}");
        }
    }
    let shown = repo.report(&format!("{id}-paths.txt"), &report)?;
    if denied.is_empty() {
        let n = outside.len();
        return Ok(Limits::Outside {
            value: format!("{n}: {}", crate::verbs::cap(&outside.join(" "), 300)),
            lines: format!(
                "recorded: {n} path(s) outside owns; full list: {shown}\n{}",
                grouped(&outside, NAMES_SHOWN)
            ),
        });
    }
    let mut text = format!(
        "limits.denied: {id} changed {} path(s) under limits.deny; full list: {shown}\n",
        denied.len()
    );
    if !outside.is_empty() {
        let _ = writeln!(text, "  ({} more outside owns)", outside.len());
    }
    text.push_str(&grouped(&denied, NAMES_SHOWN));
    Ok(Limits::Denied(Reply::not(
        1,
        "limits.denied",
        Some(id),
        text,
    )))
}

/// The paths only other documents changed between `head` and HEAD: every
/// non-merge commit touching them came in through a merge (not on this
/// work's first-parent line) and is named `<ID>: …` for a known document
/// that is not `id`, and this work's uncommitted changes (HEAD to `tree`)
/// leave them alone. Empty when git cannot say.
fn others(
    repo: &Repo,
    id: &str,
    head: &str,
    tree: &str,
    known: &dyn Fn(&str) -> bool,
) -> HashSet<String> {
    let range = format!("{head}..HEAD");
    let args = [
        "-c",
        "core.quotePath=false",
        "log",
        "--no-merges",
        "--no-renames",
        "--name-only",
        "--format=%x01%H %s",
        &range,
    ];
    // This work's own commits are its first-parent line; another lane's come
    // in through a merge. A subject is the performer's to write, so a commit
    // on this line counts as this work's whatever document it names.
    let line = ["rev-list", "--first-parent", &range];
    let (Ok(log), Ok(own)) = (repo.git.run(&args, None), repo.git.run(&line, None)) else {
        return HashSet::new();
    };
    let own: HashSet<&str> = own.lines().collect();
    let (mut theirs, mut mine) = (HashSet::new(), HashSet::new());
    let mut other = false;
    for line in log.lines().filter(|l| !l.is_empty()) {
        if let Some(c) = line.strip_prefix('\x01') {
            let (hash, subject) = c.split_once(' ').unwrap_or((c, ""));
            other = !own.contains(hash)
                && subject
                    .split_once(':')
                    .is_some_and(|(by, _)| by != id && valid_id(by) && known(by));
        } else if other {
            theirs.insert(line.to_owned());
        } else {
            mine.insert(line.to_owned());
        }
    }
    let diff = ["diff", "--name-only", "-z", "--no-renames", "HEAD", tree];
    mine.extend(
        repo.git
            .run(&diff, None)
            .unwrap_or_default()
            .split('\0')
            .map(str::to_owned),
    );
    theirs.retain(|p| !mine.contains(p));
    theirs
}

/// Paths grouped by directory, `cap` names at most, then how many more.
pub fn grouped(paths: &[&str], cap: usize) -> String {
    let mut by: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for p in paths {
        let (dir, name) = p.rsplit_once('/').unwrap_or((".", p));
        by.entry(dir).or_default().push(name);
    }
    let (mut out, mut shown) = (String::new(), 0);
    for (dir, names) in by {
        if shown >= cap {
            break;
        }
        let take: Vec<&str> = names.iter().copied().take(cap - shown).collect();
        shown += take.len();
        let rest = names.len() - take.len();
        let _ = write!(out, "  {dir}/: {}", take.join(", "));
        if rest > 0 {
            let _ = write!(out, " (+{rest})");
        }
        out.push('\n');
    }
    if paths.len() > shown {
        let _ = writeln!(out, "  … {} more", paths.len() - shown);
    }
    out
}
