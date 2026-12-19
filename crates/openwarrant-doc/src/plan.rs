// SPDX-License-Identifier: Apache-2.0
//! Judged conditions a plan carries: `war new --prove` and `--review`
//! (FORMAT-2.0 §4.3, §4.4), which the blind verifier judges on the finished
//! tree rather than on the tests alone.

use crate::job;
use crate::lease::{self, Session};
use crate::record::{ARCHIVE, Event};
use crate::verbs::{self, NewArgs, Reply};
use crate::verify::{self, one_line};
use crate::work::{Repo, utc};
use crate::{Doc, Git, Outcome, Phase, Refusal, str_list};
use std::fmt::Write as _;
use std::time::Instant;
use toml::Value;
use toml_edit::{ArrayOfTables, Item, Table, value};

/// What `--review` asks the blind verifier (§4.4).
pub const REVIEW_FOCUS: &str = "Does the finished tree do what the title and every claim say, on every path a user can reach? Look for paths no test exercises.";

/// A `--prove` claim's instruction (§4.3): the whole finished tree, not the tests alone.
const PROVE: &str = ". Find every code path the claim covers and read it; run what you need. \
A test that passes is evidence, not proof: FAIL a path that breaks the claim.";

/// Write `--prove` claims as `[[done.prove]]` with an `agent` instruction,
/// and `--review` as `[done.review] by = "agent"`, into a new `[done]`.
pub fn judged(done: &mut Table, prove: &[String], review: bool) {
    if !prove.is_empty() {
        let mut claims = ArrayOfTables::new();
        for claim in prove {
            let mut t = Table::new();
            t["claim"] = value(claim.trim());
            t["agent"] = value(format!(
                "Establish on this tree that: {}{PROVE}",
                claim.trim()
            ));
            claims.push(t);
        }
        done["prove"] = Item::ArrayOfTables(claims);
    }
    if review {
        let mut t = Table::new();
        t["by"] = value("agent");
        t["focus"] = value(REVIEW_FOCUS);
        done["review"] = Item::Table(t);
    }
}

/// What `war done` does, said once per session and checkout, on its first
/// take: an agent learns it from the tool instead of probing it.
pub const DONE_NOTE: &str = "war done: runs [done] on the change since the take; refuses paths \
outside `owns` (formatting too); agent claims go to a blind verifier.\n";

/// [`DONE_NOTE`] the first time `me` takes work in this checkout, else "".
/// Added by the CLI after repeat suppression, so it never makes a repeat
/// look like a change.
pub fn done_note(repo: &Repo, me: &Session) -> &'static str {
    let Some(seen) = crate::verbs::seen_path(repo, me) else {
        return "";
    };
    let mark = seen.with_extension("done-note");
    if mark.exists() || std::fs::write(&mark, "").is_err() {
        return "";
    }
    DONE_NOTE
}

// ── the plan review ────────────────────────────────────────────────────────
//
// When `war done` closes the last open document, the tool runs one blind
// review of everything the plan changed, on the finished tree. The plan is
// the documents closed `done` since the last plan review (or since the
// first document). It is tool behaviour, not a condition: each document's
// `[done]` is still exactly its header's conditions (§4), and the review
// runs after the last one has closed.
//
// - On by default when `[verify]` is configured; `[plan] review = false`
//   turns it off. Without `[verify]` nothing runs and nothing is said.
// - Skipped for a plan of one document whose own `[done]` the blind
//   verifier already judged on this tree: there is no path between
//   documents to look at, and the verifier has read the whole diff.
// - PASS and FAIL are recorded on `refs/ow/archive`'s first-parent line as
//   an empty-tree `ow-event: review` commit (key `plan.review`, `ext.plan.*`
//   lines). §8.3 readers walk the archive's merges only, so it changes no
//   reading of the record; the next plan starts after it.
// - FAIL opens "Plan review: …" through `war new`, its body the findings and
//   its header `[done.review] by = "agent"`, and takes it for the session,
//   so the agent keeps working. `war done` then exits 1.
// - UNKNOWN (an unusable `[verify]`, a verifier that errs or times out) is
//   one line; nothing is recorded or opened, and the next plan review covers
//   these documents again. It is never PASS and never FAIL (§4.1).

/// What the plan review asks the blind verifier: one claim.
pub const PLAN_FOCUS: &str = "Does the finished tree, as a running program, do what these \
documents together say? Follow the paths between them: wiring into the program's entry point, \
state they share, and every path each rule covers, not only the ones their tests reach.";
/// The most documents one plan review reads: the newest closed.
pub const PLAN_CAP: usize = 50;
/// The rule `war done` names when the plan review FAILs.
pub const FAIL_RULE: &str = "plan.review-fail";
/// A plan review on the archive: the subject of its commit.
const SUBJECT: &str = "ow-event: review";

/// One document of the plan, read from the record.
struct Member {
    id: String,
    title: String,
    text: String,
    doc: Option<Doc>,
    /// The first `started` event's `at:` and `base:`.
    started: Option<(String, String)>,
}

/// `[verify]` when the plan review is on: None when `[plan] review = false`
/// or nothing is configured.
fn enabled(repo: &Repo) -> Option<Result<verify::Config, String>> {
    let review = repo.config.get("plan").and_then(|p| p.get("review"));
    if review.and_then(Value::as_bool) == Some(false) {
        return None;
    }
    verify::config(&repo.config)
}

/// The ids folded into the archive since the last plan review, oldest
/// first, with their chain heads; at most [`PLAN_CAP`], the newest.
fn since_review(git: &Git) -> Result<Vec<(String, String)>, Refusal> {
    if git.resolve(ARCHIVE)?.is_none() {
        return Ok(vec![]);
    }
    let max = format!("--max-count={}", 4 * PLAN_CAP);
    let args = ["log", "--first-parent", &max, "--format=%P%x09%s", ARCHIVE];
    let mut ids: Vec<(String, String)> = vec![];
    for line in git.run(&args, None)?.lines() {
        let Some((parents, subject)) = line.split_once('\t') else {
            continue;
        };
        // `%s` joins the message's first paragraph: an event is one.
        if subject.split(' ').take(2).eq(SUBJECT.split(' ')) {
            break;
        }
        let id = subject.strip_prefix("ow-archive: ");
        if let (Some(id), Some(head)) = (id, parents.split(' ').nth(1))
            && !ids.iter().any(|(i, _)| i == id)
        {
            ids.push((id.to_owned(), head.to_owned()));
        }
    }
    ids.truncate(PLAN_CAP);
    ids.reverse();
    Ok(ids)
}

/// A closed document, read from its chain head: None unless it closed `done`.
fn member(git: &Git, work_dir: &str, id: &str, head: &str) -> Result<Option<Member>, Refusal> {
    let log = git.run(
        &[
            "log",
            "--first-parent",
            "--reverse",
            "-z",
            "--format=%B",
            head,
        ],
        None,
    )?;
    let events: Vec<Event> = log
        .split('\0')
        .map(|m| Event::parse(m.trim_start_matches('\n')))
        .filter(|e| !e.kind.is_empty())
        .collect();
    let closes = |e: &&Event| matches!(e.kind.as_str(), "done" | "dropped" | "superseded");
    let Some(done) = events
        .iter()
        .rev()
        .find(closes)
        .filter(|e| e.kind == "done")
    else {
        return Ok(None);
    };
    let field = |kind: &str, key: &str| {
        let e = events
            .iter()
            .find(|e| e.kind == kind && e.field(key).is_some());
        e.and_then(|e| e.field(key)).map(str::to_owned)
    };
    let started = field("started", "base")
        .zip(field("started", "at"))
        .map(|(b, a)| (a, b));
    let file = done.field("tree").zip(field("created", "slug"));
    let text = file
        .and_then(|(t, s)| {
            git.run(
                &["cat-file", "blob", &format!("{t}:{work_dir}/{s}.md")],
                None,
            )
            .ok()
        })
        .unwrap_or_default();
    Ok(Some(Member {
        id: id.to_owned(),
        title: done.field("title").unwrap_or("").to_owned(),
        doc: Doc::parse(&text).ok(),
        text,
        started,
    }))
}

/// Whether the blind verifier judged anything of `doc`'s `[done]`.
fn blind(doc: &Doc) -> bool {
    let Some(d) = doc.phase(Phase::Done) else {
        return false;
    };
    let by = d
        .get("review")
        .and_then(|r| r.get("by"))
        .and_then(Value::as_str);
    let prove = d.get("prove").and_then(Value::as_array);
    by == Some("agent") || prove.is_some_and(|a| a.iter().any(|c| c.get("agent").is_some()))
}

/// Everything the verifier is given for the plan review.
fn packet(members: &[Member], diff: &str) -> String {
    let mut p = format!(
        "# OpenWarrant blind review of a finished plan\n\n\
         You are a blind verifier. You did none of this work, and you are given only this\n\
         packet. The documents below were each closed on their own conditions; together they\n\
         are one plan, and nobody has judged the whole. Your working directory is a throwaway\n\
         checkout of the finished tree: read it, build it and run it as the claim needs. Do\n\
         not change the work or its record (no `war new`, `take`, `done` or `drop`; no git\n\
         commit, push or update-ref).\n\
         - PASS: you observed the whole hold.\n\
         - FAIL: you observed it not hold. Name every finding, most serious first, separated\n\
         by \"; \", each saying what breaks and where.\n\
         - UNKNOWN: you could not establish it either way. Say why.\n\n\
         ## Claims to judge\n\n[0] plan.review (review of the whole plan)\nfocus: {PLAN_FOCUS}\n\n\
         ## Results of the documents' conditions\n\n\
         Each of the {} documents below closed with every [done] condition PASS.\n\n\
         ## The documents, in the order they closed\n\n",
        members.len()
    );
    for m in members {
        let _ = write!(p, "### {}: {}\n\n{}\n\n", m.id, m.title, m.text.trim_end());
    }
    let _ = write!(
        p,
        "## The diff from the plan's base to this tree\n\n{}\n\n## Your reply\n\n\
         Reply with exactly one JSON object and nothing else:\n\
         {{\"claims\":[{{\"index\":0,\"verdict\":\"PASS\",\"reason\":\"one line\"}}]}}\n\
         verdict is \"PASS\", \"FAIL\" or \"UNKNOWN\".\n",
        diff.trim_end()
    );
    p
}

/// After `war done` closed `id` (`reply`): when no open document is left,
/// the plan review, its outcome added to the reply.
pub fn after_done(repo: &Repo, id: &str, reply: Reply, me: &Session, by: Instant) -> Reply {
    match review(repo, Some(id), me, by) {
        Ok(None) => reply,
        Ok(Some(said)) => said.into_reply(reply),
        Err(r) => {
            Said::Line(format!("plan review: UNKNOWN, nothing opened: {r}")).into_reply(reply)
        }
    }
}

/// What the plan review says.
enum Said {
    /// PASS or UNKNOWN: one line, and the reply as it was.
    Line(String),
    /// FAIL: a first line, the findings, and the follow-up when one opened.
    Fail(String, Vec<String>, Option<String>),
}

impl Said {
    fn into_reply(self, reply: Reply) -> Reply {
        match self {
            // A success stays within the verbs' 200 bytes.
            Said::Line(l) => Reply {
                text: format!(
                    "{}{}\n",
                    reply.text,
                    verbs::cap(&l, 199usize.saturating_sub(reply.text.len()).max(60))
                ),
                ..reply
            },
            Said::Fail(first, findings, next) => {
                let mut text = format!("{first}\n");
                for f in &findings {
                    let _ = writeln!(text, "  - {f}");
                }
                text.push_str(&reply.text);
                let id = next.or(reply.id);
                Reply::not(1, FAIL_RULE, id.as_deref(), text)
            }
        }
    }
}

/// `war done` with nothing held: a plan review whose verifier outlived the
/// call that started it, waited for until `by` and recorded. None when no
/// plan review is running or answered. Waits as long as the call may.
pub fn collect(repo: &Repo, me: &Session) -> Option<Reply> {
    if !job::exists(&repo.git, LABEL) {
        return None;
    }
    let by = Instant::now() + repo.wait;
    let r = Reply::ok(None, String::new());
    Some(match review(repo, None, me, by) {
        Ok(None) => return None,
        Ok(Some(said)) => said.into_reply(r),
        Err(e) => Said::Line(format!("plan review: UNKNOWN, nothing opened: {e}")).into_reply(r),
    })
}

/// The job label of the plan review ([`job::ready`]).
pub const LABEL: &str = "plan";

/// `id` is the document whose close ends the plan; None takes the plan's
/// last document ([`collect`]).
fn review(
    repo: &Repo,
    id: Option<&str>,
    me: &Session,
    by: Instant,
) -> Result<Option<Said>, Refusal> {
    let Some(cfg) = enabled(repo) else {
        return Ok(None);
    };
    if !repo.open_docs(&repo.index()?)?.0.is_empty() {
        return Ok(None);
    }
    let mut members = vec![];
    for (mid, head) in since_review(&repo.git)? {
        members.extend(member(&repo.git, repo.work_dir(), &mid, &head)?);
    }
    if members.is_empty() {
        return Ok(None);
    }
    if let [one] = members.as_slice()
        && one.doc.as_ref().is_some_and(blind)
    {
        return Ok(None);
    }
    let n = members.len();
    let docs = if n == 1 {
        "1 document".to_owned()
    } else {
        format!("{n} documents")
    };
    let names: Vec<&str> = members.iter().map(|m| m.id.as_str()).collect();
    let id = id.unwrap_or(names[n - 1]).to_owned();
    let id = id.as_str();
    let names = names.join(" ");
    let unknown = |why: &str| {
        Ok(Some(Said::Line(format!(
            "plan review: UNKNOWN over {docs}, nothing opened: {why}"
        ))))
    };
    let cfg = match cfg {
        Ok(c) => c,
        Err(why) => return unknown(&why),
    };
    // Earliest take by `at:`; `at:` is in whole seconds, so a tie goes to the
    // document that comes first in the plan, never to the larger tree hash.
    let first = members
        .iter()
        .enumerate()
        .filter_map(|(i, m)| m.started.as_ref().map(|(at, base)| (at, i, base)))
        .min()
        .map(|(at, _, base)| (at.clone(), base.clone()));
    let Some((_, base)) = first else {
        return unknown("no document of the plan records where it was taken");
    };
    let tree = repo.git.work_tree()?;
    let diff = verify::diff(&repo.git, &base, &tree) + &verify::removed(&repo.git, &base, &tree);
    let packet = packet(&members, &diff);
    let start = repo.verify_start;
    let Some(run) = job::judge(&repo.git, &cfg, &tree, &packet, 1, LABEL, start, by) else {
        return Ok(Some(Said::Line(format!(
            "plan review: running over {docs}; `war done` waits for its verdict"
        ))));
    };
    let v = &run.verdicts[0];
    let mut e = Event::new("review", id)
        .with("tree", &tree)
        .with("by", "verifier")
        .with("at", &utc(lease::now()))
        .with("verifier", &run.program)
        .with("key", "plan.review")
        .with("review", &format!("plan | {}", v.outcome))
        .with("why", &v.reason)
        .with("ext.plan.base", &base)
        .with("ext.plan.docs", &names);
    if let Some(u) = &run.usage {
        e = e.with("usage", u);
    }
    let said = match v.outcome {
        Outcome::Unknown => return unknown(&v.reason),
        Outcome::Pass => Said::Line(format!("plan review: PASS over {docs}: {}", v.reason)),
        Outcome::Fail => {
            let findings: Vec<String> = v
                .reason
                .split("; ")
                .map(str::trim)
                .filter(|f| !f.is_empty())
                .map(str::to_owned)
                .collect();
            let opened = follow_up(repo, &members, &findings, &tree, me);
            let then = match &opened {
                Ok((next, true)) => format!("{next} taken with the findings"),
                Ok((next, false)) => format!("{next} open with the findings; war take {next}"),
                Err(why) => format!("no follow-up opened: {why}"),
            };
            let next = opened.ok().map(|(next, _)| next);
            if let Some(next) = &next {
                e = e.with("ext.plan.followup", next);
            }
            let first =
                format!("{FAIL_RULE}: {id} done, but the plan review of {docs} FAILED; {then}");
            Said::Fail(first, findings, next)
        }
    };
    mark(&repo.git, &e)?;
    Ok(Some(said))
}

/// "Plan review: …" through `war new`: every `run` command of the plan, a
/// fresh blind review, the findings as its body; then taken for `me`.
/// Its id, and whether the take held.
fn follow_up(
    repo: &Repo,
    members: &[Member],
    findings: &[String],
    tree: &str,
    me: &Session,
) -> Result<(String, bool), String> {
    let mut done: Vec<String> = vec![];
    for d in members
        .iter()
        .filter_map(|m| m.doc.as_ref()?.phase(Phase::Done))
    {
        for c in str_list(d.get("run")) {
            if !done.iter().any(|x| x == c) {
                done.push(c.to_owned());
            }
        }
    }
    let short = one_line(findings.first().map_or("the whole", String::as_str), 60);
    let a = NewArgs {
        title: format!("Plan review: {}", short.trim_end_matches('…')),
        done,
        review: true,
        open: true,
        distinct: Some(format!("the findings of the plan review of tree {tree}")),
        ..NewArgs::default()
    };
    let r = verbs::new(repo, &a, me);
    let next =
        r.id.clone()
            .filter(|_| r.code == 0)
            .ok_or_else(|| r.text.trim().to_owned())?;
    let ids: Vec<&str> = members.iter().map(|m| m.id.as_str()).collect();
    let mut body = format!(
        "\nThe blind review of the finished plan ({}) found that the tree does not do what\n\
         its documents say together:\n\n",
        ids.join(", ")
    );
    for f in findings {
        let _ = writeln!(body, "- {f}");
    }
    body.push_str(
        "\nFix these on the finished tree. This closes only when its commands pass and a\n\
         fresh blind review finds the whole holds.\n",
    );
    let idx = repo.index().map_err(|r| r.to_string())?;
    let (open, _) = repo.open_docs(&idx).map_err(|r| r.to_string())?;
    if let Some(o) = open.iter().find(|o| o.doc.id() == Some(&next) && o.here) {
        let path = repo.root.join(&o.rel);
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        let wrote = std::fs::write(&path, format!("{text}{body}")).is_ok()
            && repo
                .git
                .commit_paths(&[&o.rel], &format!("{next}: plan review findings"))
                .is_ok();
        if !wrote {
            return Err(format!(
                "{next} opened, but its findings could not be written"
            ));
        }
    }
    let took = verbs::take(repo, &next, me, None).code == 0;
    Ok((next, took))
}

/// Append a plan review to the archive's first-parent line (compare-and-swap).
fn mark(git: &Git, e: &Event) -> Result<(), Refusal> {
    let msg = e.render();
    for _ in 0..256 {
        let old = git.resolve(ARCHIVE)?;
        let parents: Vec<&str> = old.iter().map(String::as_str).collect();
        let new = git.commit(&parents, &msg)?;
        if git.swap(ARCHIVE, &new, old.as_deref())? {
            return Ok(());
        }
    }
    Err(Refusal::new(
        "record.contended",
        format!("{ARCHIVE}: 256 swaps lost"),
    ))
}
