// SPDX-License-Identifier: Apache-2.0
//! The acceptance ledger (alpha.21): the owner's acceptance list as
//! requirements, each with checks that grow, observed by war on the
//! integrated branch. Design: the alpha.21 invariants study, §4.1.
//!
//! - **Requirements** come from `[accept] from = "<path>#<heading>"` in
//!   `openwarrant.toml`: each top-level numbered item under the heading is
//!   one, `<prefix>-<n>` (`AC-3`). The first listing is recorded and its
//!   text stays in force. A later edit of the source is named in every
//!   ledger reply and never applied: the statements are the owner's (I2,
//!   I3). Items added to the source join.
//! - **Checks** are record events on `refs/ow/accept`, never tree files.
//!   `war accept AC-3 --cmd "…"` adds one, `--agent "…"` adds an instruction
//!   a blind verifier carries out at release. Adding is free: a requirement
//!   passes only when every one of its checks does, so another check can
//!   only make it harder. Weakening needs someone else: dropping a check,
//!   or accepting one whose `--file` changed since it was recorded, needs the
//!   blind verifier's PASS that what remains tests the requirement at least
//!   as strictly. With `[verify] enabled = false` the weakening is recorded
//!   and named instead, and listed at release as made without review.
//! - **Observation.** War runs every live `cmd` check on the integrated
//!   branch's head, in its own checkout under `<common dir>/ow/accept/tree`,
//!   detached: after `war done`, and whenever `war ls` or `war accept` sees
//!   the head or the checks move. Each result is recorded with the digest of
//!   its whole output, kept under `<common dir>/ow/evidence/`. A PASS that
//!   ran no tests observed nothing and is UNKNOWN. UNKNOWN never passes.
//! - **Release.** `[done.ext.accept]` (written by `war new --release`) holds
//!   only when every requirement in force is observed PASS on the release
//!   tree: its `cmd` checks and, with the verifier on, its `agent` checks
//!   and the verifier's judgement of its text against the running product.

use crate::lease::{self, Session};
use crate::record::{self, Event};
use crate::verbs::{Reply, cap, refused, who};
use crate::verify;
use crate::work::{Repo, utc};
use crate::{Outcome, Refusal, git::Git};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use toml::{Table, Value};

/// Requirements a ledger reply lists before it says how many more.
const LIST_CAP: usize = 40;

// ── configuration ──────────────────────────────────────────────────────────

/// The ledger's own event lines are `ext.accept.<field>:` (FORMAT-2.0 §8.2,
/// §13); its events are of the format's own types (Appendix A).
const EXT: &str = "ext.accept.";
/// The label of its observation jobs.
pub const LABEL: &str = "accept";
/// The label of a weakening's review.
pub const REVIEW_LABEL: &str = "accept-review";
/// The detail of a release condition whose observation is still running.
pub const RUNNING: &str = "the acceptance checks are still running without you";

/// `[accept]` from `openwarrant.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The file the list is read from, from the root.
    pub path: String,
    /// The heading the list sits under; None: the whole file.
    pub heading: Option<String>,
    /// Requirement ids are `<prefix>-<n>`.
    pub prefix: String,
    /// The ledger's id: one requirement document (§12.1) read in place, its
    /// id derived from its source as an import's is (§13.1), its record the
    /// ordinary chain `refs/ow/<id>` (§8.1).
    pub id: String,
    /// The integrated branch; None: the one the main checkout has out.
    pub branch: Option<String>,
}

/// `[accept]`: None when absent, an error naming the fault when unusable.
pub fn config(t: &Table) -> Option<Result<Config, String>> {
    let a = t.get("accept")?;
    let bad = |w: &str| Some(Err(format!("[accept] {w}")));
    let Some(a) = a.as_table() else {
        return bad("is not a table");
    };
    let Some(from) = a.get("from").and_then(Value::as_str) else {
        return bad("needs from = \"<path>#<heading>\"");
    };
    let (path, heading) = match from.split_once('#') {
        Some((p, h)) => (p.trim(), Some(h.trim()).filter(|h| !h.is_empty())),
        None => (from.trim(), None),
    };
    if path.is_empty() {
        return bad("from names no file");
    }
    let prefix = match a.get("prefix") {
        None => "AC".to_owned(),
        Some(Value::String(s)) if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric()) => {
            s.clone()
        }
        Some(_) => return bad("prefix must be letters and digits"),
    };
    let branch = match a.get("branch") {
        None => None,
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Some(_) => return bad("branch must be a branch name"),
    };
    let ns = t
        .get("project")
        .and_then(|p| p.get("namespace"))
        .and_then(Value::as_str)
        .unwrap_or("WK");
    let from = match heading {
        Some(h) => format!("{path}#{h}"),
        None => path.to_owned(),
    };
    let id = crate::id::mint_id(
        ns,
        &format!("accept:{from}"),
        "accept",
        "accept",
        &std::collections::HashSet::new(),
    );
    Some(Ok(Config {
        path: path.to_owned(),
        heading: heading.map(str::to_owned),
        prefix,
        branch,
        id,
    }))
}

/// `from` as the record names it.
fn source(cfg: &Config) -> String {
    match &cfg.heading {
        Some(h) => format!("{}#{h}", cfg.path),
        None => cfg.path.clone(),
    }
}

// ── the list ───────────────────────────────────────────────────────────────

/// One requirement in force: its id and its one-line text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Req {
    pub id: String,
    pub text: String,
}

/// A Markdown heading: its level and text.
fn heading_of(line: &str) -> Option<(usize, &str)> {
    let hashes = line.len() - line.trim_start_matches('#').len();
    let rest = &line[hashes..];
    (hashes > 0 && hashes <= 6 && (rest.is_empty() || rest.starts_with(' ')))
        .then(|| (hashes, rest.trim()))
}

/// Lowercase words, a leading `4.` or `4)` numbering dropped.
fn norm(s: &str) -> String {
    let s = s.trim();
    let digits = s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let s = if digits > 0 {
        s[digits..].trim_start_matches(['.', ')']).trim_start()
    } else {
        s
    };
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// A top-level list item: its number and the rest of its first line.
fn item_of(line: &str) -> Option<(u32, &str)> {
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return None;
    }
    let rest = line[digits..].strip_prefix(['.', ')'])?;
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    Some((line[..digits].parse().ok()?, rest.trim()))
}

/// The numbered items under `heading` (a deeper heading does not end the
/// section; one of its level or higher does), each with the indented lines
/// that continue it, as one line of text.
pub fn parse_list(md: &str, heading: Option<&str>, prefix: &str) -> Result<Vec<Req>, String> {
    let lines: Vec<&str> = md.lines().collect();
    let (start, level) = match heading {
        None => (0, 0),
        Some(h) => {
            let want = norm(h);
            lines
                .iter()
                .enumerate()
                .find_map(|(i, l)| {
                    let (lvl, text) = heading_of(l)?;
                    (norm(text) == want).then_some((i + 1, lvl))
                })
                .ok_or_else(|| format!("no heading {h:?}"))?
        }
    };
    let mut items: Vec<(u32, Vec<String>)> = vec![];
    let mut open = false;
    let mut fence = false;
    for line in &lines[start..] {
        if line.trim_start().starts_with("```") {
            // A fence at the margin is not inside the item; an indented one is.
            if !fence && !line.starts_with([' ', '\t']) {
                open = false;
            }
            fence = !fence;
            continue;
        }
        if fence {
            if open && let Some(it) = items.last_mut() {
                it.1.push(line.trim().to_owned());
            }
            continue;
        }
        if let Some((lvl, _)) = heading_of(line) {
            if level > 0 && lvl <= level {
                break;
            }
            open = false;
            continue;
        }
        if let Some((n, first)) = item_of(line) {
            items.push((n, vec![first.to_owned()]));
            open = true;
        } else if line.trim().is_empty() {
        } else if line.starts_with([' ', '\t']) {
            if open && let Some(it) = items.last_mut() {
                it.1.push(line.trim().to_owned());
            }
        } else {
            open = false;
        }
    }
    if items.is_empty() {
        let under = heading.map_or_else(String::new, |h| format!(" under {h:?}"));
        return Err(format!("no numbered items{under}"));
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut out = vec![];
    for (n, parts) in items {
        if !seen.insert(n) {
            return Err(format!("item {n} is numbered twice"));
        }
        let text = parts
            .iter()
            .filter(|p| !p.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        out.push(Req {
            id: format!("{prefix}-{n}"),
            text: one_line(&text),
        });
    }
    Ok(out)
}

fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn digest(s: &str) -> String {
    let h = Sha256::digest(s.as_bytes());
    h.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

// ── the ledger, replayed from the record ───────────────────────────────────

/// One check: its requirement, its ordinal there (1-based, in record order),
/// what it runs or asks, and the files whose bytes it was recorded with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub key: String,
    pub n: usize,
    pub agent: bool,
    pub text: String,
    /// Path, and its blob when recorded (None: absent then, pinned when first seen).
    pub files: Vec<(String, Option<String>)>,
    pub live: bool,
    /// How it was weakened without review, when it was.
    pub unreviewed: Option<String>,
}

/// One result in an observation: a check (`n`) or the verifier's judgement
/// of the requirement's text (`n = 0`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Obs {
    pub key: String,
    pub n: usize,
    pub outcome: Outcome,
    pub detail: String,
}

/// One recorded observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Observation {
    pub commit: Option<String>,
    pub tree: String,
    pub release: bool,
    /// The ledger's check events when it ran: a check added since is not in it.
    pub checks: usize,
    pub results: Vec<Obs>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger {
    /// Its id: [`Config::id`].
    pub id: String,
    pub reqs: Vec<Req>,
    pub checks: Vec<Check>,
    /// The `check` and `weaken` events so far.
    pub changes: usize,
    pub last: Option<Observation>,
    pub releases: Vec<Observation>,
}

/// Every value of `key` in `e`, in order.
fn values<'a>(e: &'a Event, key: &str) -> impl Iterator<Item = &'a str> {
    let pre = format!("{key}: ");
    e.lines
        .iter()
        .filter_map(move |l| l.strip_prefix(pre.as_str()))
}

/// `ext.accept.<field>`.
fn x(field: &str) -> String {
    format!("{EXT}{field}")
}

/// A ledger event: `what` (listed, check, weaken, observed) as the
/// format's type for it, named in `ext.accept.event:`. A listing or a check
/// changes the ledger document (`edited`, its first listing `created`); a
/// weakening is judged (`review`); an observation is a condition's result
/// (`result`).
fn event(id: &str, what: &str, first: bool) -> Event {
    let kind = match what {
        "listed" if first => "created",
        "listed" | "check" => "edited",
        "weaken" => "review",
        _ => "result",
    };
    let e = Event::new(kind, id).with(&x("event"), what);
    match what {
        "weaken" => e.with("key", "accept.weaken"),
        "observed" => e.with("key", "ext.accept"),
        _ => e,
    }
}

fn split3(v: &str) -> Option<(&str, &str, &str)> {
    let mut it = v.splitn(3, " | ");
    Some((it.next()?, it.next()?, it.next()?))
}

fn outcome(s: &str) -> Outcome {
    match s {
        "PASS" => Outcome::Pass,
        "FAIL" => Outcome::Fail,
        _ => Outcome::Unknown,
    }
}

impl Ledger {
    /// The ledger the record holds under `id`.
    pub fn read(git: &Git, id: &str) -> Result<Ledger, Refusal> {
        let mut l = Ledger {
            id: id.to_owned(),
            ..Ledger::default()
        };
        if git.resolve(&format!("refs/ow/{id}"))?.is_none() {
            return Ok(l);
        }
        let events = record::events(git, id)?;
        // A document's record, not the ledger's: a 4-character code met
        // another's. Never written into.
        if events
            .first()
            .is_some_and(|r| r.event.field(&x("from")).is_none())
        {
            return Err(Refusal::new(
                "accept.collision",
                format!("{id} is another document's record; [accept] cannot use it"),
            ));
        }
        for r in events {
            l.apply(&r.event);
        }
        Ok(l)
    }

    fn apply(&mut self, e: &Event) {
        let f = |k: &str| e.field(&x(k));
        let vals = |k: &str| values(e, &x(k)).collect::<Vec<_>>();
        match f("event").unwrap_or("") {
            "listed" => {
                for v in vals("req").into_iter() {
                    if let Some((id, _, text)) = split3(v)
                        && !self.reqs.iter().any(|r| r.id == id)
                    {
                        self.reqs.push(Req {
                            id: id.to_owned(),
                            text: text.to_owned(),
                        });
                    }
                }
            }
            "check" => {
                let (Some(key), Some(check)) = (f("key"), f("check")) else {
                    return;
                };
                let Some((kind, text)) = check.split_once(" | ") else {
                    return;
                };
                let n = self.checks.iter().filter(|c| c.key == key).count() + 1;
                let files = vals("file")
                    .into_iter()
                    .filter_map(|v| {
                        let (p, b) = v.split_once(" | ")?;
                        Some((p.to_owned(), (b != "absent").then(|| b.to_owned())))
                    })
                    .collect();
                self.checks.push(Check {
                    key: key.to_owned(),
                    n,
                    agent: kind == "agent",
                    text: text.to_owned(),
                    files,
                    live: true,
                    unreviewed: None,
                });
                self.changes += 1;
            }
            "weaken" => {
                self.changes += 1;
                let review = f("review").unwrap_or("");
                let unreviewed = review.starts_with("none");
                if !(unreviewed || review.starts_with("PASS")) {
                    return;
                }
                let (Some(key), Some(n)) =
                    (f("key"), f("check").and_then(|n| n.parse::<usize>().ok()))
                else {
                    return;
                };
                let how = f("how").unwrap_or("drop").to_owned();
                let files: Vec<(String, String)> = vals("file")
                    .into_iter()
                    .filter_map(|v| {
                        let (p, b) = v.split_once(" | ")?;
                        Some((p.to_owned(), b.to_owned()))
                    })
                    .collect();
                if let Some(c) = self.check_mut(key, n) {
                    if how == "drop" {
                        c.live = false;
                    } else {
                        for (p, b) in files {
                            if let Some(f) = c.files.iter_mut().find(|f| f.0 == p) {
                                f.1 = (b != "absent").then_some(b);
                            }
                        }
                    }
                    if unreviewed {
                        let what = if how == "drop" { "dropped" } else { "changed" };
                        c.unreviewed = Some(format!("{what} without review"));
                    }
                }
            }
            "observed" => {
                for v in vals("pin").into_iter() {
                    let mut it = v.splitn(4, " | ");
                    let (Some(key), Some(n), Some(p), Some(b)) =
                        (it.next(), it.next(), it.next(), it.next())
                    else {
                        continue;
                    };
                    if let Some(c) = n.parse().ok().and_then(|n| self.check_mut(key, n))
                        && let Some(f) = c.files.iter_mut().find(|f| f.0 == p && f.1.is_none())
                    {
                        f.1 = Some(b.to_owned());
                    }
                }
                let results = vals("obs")
                    .into_iter()
                    .filter_map(|v| {
                        let mut it = v.splitn(4, " | ");
                        let key = it.next()?.to_owned();
                        let n = match it.next()? {
                            "text" => 0,
                            n => n.parse().ok()?,
                        };
                        Some(Obs {
                            key,
                            n,
                            outcome: outcome(it.next()?),
                            detail: it.next().unwrap_or("").to_owned(),
                        })
                    })
                    .collect();
                let o = Observation {
                    commit: f("commit").map(str::to_owned),
                    tree: e.field("tree").unwrap_or("").to_owned(),
                    release: f("mode") == Some("release"),
                    checks: f("checks").and_then(|c| c.parse().ok()).unwrap_or(0),
                    results,
                };
                if o.release {
                    self.releases.push(o.clone());
                }
                self.last = Some(o);
            }
            _ => {}
        }
    }

    fn check_mut(&mut self, key: &str, n: usize) -> Option<&mut Check> {
        self.checks.iter_mut().find(|c| c.key == key && c.n == n)
    }

    pub fn check(&self, key: &str, n: usize) -> Option<&Check> {
        self.checks.iter().find(|c| c.key == key && c.n == n)
    }

    pub fn live(&self, key: &str) -> impl Iterator<Item = &Check> {
        self.checks.iter().filter(move |c| c.key == key && c.live)
    }

    pub fn req(&self, id: &str) -> Option<&Req> {
        self.reqs.iter().find(|r| r.id.eq_ignore_ascii_case(id))
    }
}

/// Where a requirement stands in one observation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Pass,
    Fail(String),
    Unknown(String),
    /// A live check not in this observation: added since.
    Pending,
    /// No check that this mode runs.
    NoCheck,
    /// Only `agent` checks: a blind verifier carries them out at release.
    AtRelease,
}

impl Status {
    fn word(&self) -> &'static str {
        match self {
            Status::Pass => "PASS",
            Status::Fail(_) => "FAIL",
            Status::Unknown(_) => "UNKNOWN",
            Status::Pending => "not observed yet",
            Status::NoCheck => "no check",
            Status::AtRelease => "checked at release",
        }
    }
}

/// `key`'s status in `obs`. A ledger observation runs `cmd` checks; a
/// release one runs `agent` checks too and judges the text, unless the
/// verifier is off, when `agent` checks are inert.
pub fn status(l: &Ledger, obs: Option<&Observation>, key: &str, off: bool) -> Status {
    let release = obs.is_some_and(|o| o.release);
    let judged = release && !off;
    let checks: Vec<&Check> = l.live(key).filter(|c| !c.agent || judged).collect();
    if checks.is_empty() {
        let agents = l.live(key).any(|c| c.agent);
        return if agents && !off && !release {
            Status::AtRelease
        } else {
            Status::NoCheck
        };
    }
    let Some(obs) = obs else {
        return Status::Pending;
    };
    let mut wanted: Vec<usize> = checks.iter().map(|c| c.n).collect();
    if judged {
        wanted.push(0);
    }
    let (mut fail, mut unknown, mut pending) = (None, None, false);
    for n in wanted {
        match obs.results.iter().find(|r| r.key == key && r.n == n) {
            None => pending = true,
            Some(r) => {
                let what = if n == 0 {
                    format!("judgement: {}", r.detail)
                } else {
                    format!("check {n}: {}", r.detail)
                };
                match r.outcome {
                    Outcome::Fail => {
                        fail.get_or_insert(what);
                    }
                    Outcome::Unknown => {
                        unknown.get_or_insert(what);
                    }
                    Outcome::Pass => {}
                }
            }
        }
    }
    if let Some(f) = fail {
        Status::Fail(f)
    } else if let Some(u) = unknown {
        Status::Unknown(u)
    } else if pending {
        Status::Pending
    } else {
        Status::Pass
    }
}

/// `6 of 18 PASS; 3 FAIL, 1 UNKNOWN, 8 no check`.
fn tally(l: &Ledger, obs: Option<&Observation>, off: bool) -> (usize, String) {
    let mut counts = [0usize; 6];
    for r in &l.reqs {
        let i = match status(l, obs, &r.id, off) {
            Status::Pass => 0,
            Status::Fail(_) => 1,
            Status::Unknown(_) => 2,
            Status::Pending => 3,
            Status::NoCheck => 4,
            Status::AtRelease => 5,
        };
        counts[i] += 1;
    }
    let mut s = format!("{} of {} PASS", counts[0], l.reqs.len());
    let rest: Vec<String> = [
        (counts[1], "FAIL"),
        (counts[2], "UNKNOWN"),
        (counts[3], "not observed yet"),
        (counts[4], "no check"),
        (counts[5], "checked at release"),
    ]
    .iter()
    .filter(|(n, _)| *n > 0)
    .map(|(n, w)| format!("{n} {w}"))
    .collect();
    if !rest.is_empty() {
        let _ = write!(s, "; {}", rest.join(", "));
    }
    (counts[0], s)
}

// ── the integrated branch and the source ───────────────────────────────────

/// The integrated branch's name and head commit.
fn integrated(git: &Git, cfg: &Config) -> Result<(String, String), Refusal> {
    let branch = match &cfg.branch {
        Some(b) => b.clone(),
        None => {
            let wl = git.run(&["worktree", "list", "--porcelain"], None)?;
            let first = wl.split("\n\n").next().unwrap_or("");
            first
                .lines()
                .find_map(|l| l.strip_prefix("branch refs/heads/"))
                .map(str::to_owned)
                .ok_or_else(|| {
                    Refusal::new(
                        "accept.branch",
                        "the main checkout has no branch out: set [accept] branch",
                    )
                })?
        }
    };
    let head = git
        .resolve(&format!("refs/heads/{branch}^{{commit}}"))?
        .ok_or_else(|| Refusal::new("accept.branch", format!("no branch {branch}")))?;
    Ok((branch, head))
}

/// The list as `rev` has it.
fn read_source(git: &Git, cfg: &Config, rev: &str) -> Result<Vec<Req>, Refusal> {
    let text = git
        .run(&["show", &format!("{rev}:{}", cfg.path)], None)
        .map_err(|_| {
            Refusal::new(
                "accept.source",
                format!("[accept] from: no {} at {}", cfg.path, short(rev)),
            )
        })?;
    parse_list(&text, cfg.heading.as_deref(), &cfg.prefix).map_err(|e| {
        Refusal::new(
            "accept.source",
            format!("[accept] from {}: {e}", source(cfg)),
        )
    })
}

/// Record items the ledger has not listed yet; the ids whose source text
/// differs from the recorded one, or that the source no longer has.
fn list(git: &Git, cfg: &Config, rev: &str, l: &mut Ledger) -> Result<Vec<String>, Refusal> {
    let now = read_source(git, cfg, rev)?;
    let new: Vec<&Req> = now.iter().filter(|r| l.req(&r.id).is_none()).collect();
    if !new.is_empty() {
        let first = git.resolve(&format!("refs/ow/{}", l.id))?.is_none();
        let mut e = event(&l.id, "listed", first)
            .with(&x("from"), &source(cfg))
            .with(&x("commit"), rev);
        for r in &new {
            e = e.with(
                &x("req"),
                &format!("{} | {} | {}", r.id, digest(&r.text), r.text),
            );
        }
        e = e.with("by", "war").with("at", &utc(lease::now()));
        record::append(git, &l.id, &e)?;
        l.apply(&e);
    }
    let drift = l
        .reqs
        .iter()
        .filter(|r| {
            now.iter()
                .find(|n| n.id == r.id)
                .is_none_or(|n| n.text != r.text)
        })
        .map(|r| r.id.clone())
        .collect();
    Ok(drift)
}

fn short(oid: &str) -> &str {
    &oid[..oid.len().min(7)]
}

// ── observing ──────────────────────────────────────────────────────────────

/// What an observation runs over: a commit, or a tree with no commit (a
/// release's work tree).
#[derive(Debug, Clone)]
struct Target {
    commit: Option<String>,
    tree: String,
}

/// The ledger's own checkout, at `t`: build output and other ignored files
/// stay between observations, so a build there is incremental.
fn checkout(git: &Git, t: &Target) -> Result<PathBuf, String> {
    let d = git.local_dir("accept").map_err(|r| r.detail)?.join("tree");
    let wt = Git::new(&d);
    if !d.join(".git").exists() {
        let _ = std::fs::remove_dir_all(&d);
        let _ = git.ok(&["worktree", "prune"]);
        let at = t.commit.as_deref().unwrap_or("HEAD");
        git.run(
            &[
                "worktree",
                "add",
                "--detach",
                "--force",
                "-q",
                &d.to_string_lossy(),
                at,
            ],
            None,
        )
        .map_err(|r| r.detail)?;
    }
    match &t.commit {
        Some(c) => wt.run(&["checkout", "--detach", "--force", "-q", c], None),
        None => wt.run(&["read-tree", "--reset", "-u", &t.tree], None),
    }
    .map_err(|r| r.detail)?;
    wt.run(&["clean", "-fdq"], None).map_err(|r| r.detail)?;
    Ok(d)
}

/// A test runner's output that ran no test: every `running N tests` line
/// says 0, or the runner says it found none.
pub fn ran_nothing(out: &str) -> bool {
    let mut zero = false;
    for l in out.lines().map(str::trim) {
        if let Some(n) = l
            .strip_prefix("running ")
            .and_then(|r| r.strip_suffix(" tests").or_else(|| r.strip_suffix(" test")))
        {
            if n.trim() != "0" {
                return false;
            }
            zero = true;
        }
        if l.starts_with("Starting 0 tests") || l.contains("no tests to run") || l == "no tests ran"
        {
            zero = true;
        }
    }
    zero
}

/// Keep `out` under `<common dir>/ow/evidence/<sha256>`; its digest.
fn keep(git: &Git, out: &str) -> String {
    let hex: String = Sha256::digest(out.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if let Ok(d) = git.local_dir("evidence") {
        let p = d.join(&hex);
        if !p.exists() {
            let _ = std::fs::write(p, out);
        }
    }
    hex
}

/// Where the evidence with digest `hex` is kept.
pub fn evidence_path(git: &Git, hex: &str) -> Option<PathBuf> {
    let p = git.local_dir("evidence").ok()?.join(hex);
    p.exists().then_some(p)
}

/// The blob `path` has in `tree`, or None when it has none.
fn blob(git: &Git, tree: &str, path: &str) -> Option<String> {
    git.resolve(&format!("{tree}:{path}")).ok().flatten()
}

/// The verifier an observation or a review uses: None and the reason when
/// there is none to use.
fn verifier(table: &Table) -> Result<verify::Config, String> {
    if verify::off(table) {
        return Err(verify::OFF.into());
    }
    verify::config(table).unwrap_or(Err(verify::NONE.into()))
}

/// Run every live check `l` has for this mode over `t`, and record it.
/// `vcfg` judges a release (None: the verifier is off or unusable, the
/// reason given).
fn observe(
    git: &Git,
    id: &str,
    t: &Target,
    release: bool,
    vcfg: Result<&verify::Config, &str>,
    off: bool,
) -> Result<String, String> {
    let l = Ledger::read(git, id).map_err(|r| r.detail)?;
    let dir = checkout(git, t)?;
    let mut e = event(id, "observed", false);
    if let Some(c) = &t.commit {
        e = e.with(&x("commit"), c);
    }
    e = e
        .with("tree", &t.tree)
        .with(&x("mode"), if release { "release" } else { "ledger" })
        .with(&x("checks"), &l.changes.to_string());
    let mut results: Vec<(String, String, Outcome, String)> = vec![];
    for c in l.checks.iter().filter(|c| c.live && !c.agent) {
        let mut changed = vec![];
        for (p, pinned) in &c.files {
            let now = blob(git, &t.tree, p);
            match (pinned, &now) {
                (None, Some(b)) => {
                    e = e.with(&x("pin"), &format!("{} | {} | {p} | {b}", c.key, c.n));
                }
                (Some(a), now) if now.as_deref() != Some(a.as_str()) => changed.push(p.clone()),
                _ => {}
            }
        }
        if !changed.is_empty() {
            let why = format!(
                "changed since recorded: {}; war accept {} --confirm {}",
                changed.join(", "),
                c.key,
                c.n
            );
            results.push((c.key.clone(), c.n.to_string(), Outcome::Unknown, why));
            continue;
        }
        let started = Instant::now();
        let (o, detail) = match crate::eval::sh(&c.text, &dir, None, None) {
            Err(why) => (Outcome::Unknown, cap(&why, 160)),
            Ok((ok, out)) => {
                let took = started.elapsed().as_secs_f64();
                let hex = keep(git, &out);
                let last = out
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("");
                let o = match (ok, ran_nothing(&out)) {
                    (true, true) => Outcome::Unknown,
                    (true, false) => Outcome::Pass,
                    (false, _) => Outcome::Fail,
                };
                let note = if o == Outcome::Unknown {
                    "ran no tests; "
                } else {
                    ""
                };
                (
                    o,
                    format!(
                        "{note}{took:.1}s | sha256:{hex} | {}",
                        cap(last.trim(), 120)
                    ),
                )
            }
        };
        results.push((c.key.clone(), c.n.to_string(), o, detail));
    }
    let extra = if release {
        judge(git, t, &l, vcfg, off, &mut results)
    } else {
        vec![]
    };
    for (key, n, o, d) in &results {
        e = e.with(&x("obs"), &format!("{key} | {n} | {o} | {d}"));
    }
    for (k, v) in &extra {
        e = e.with(k, v);
    }
    e = e.with("by", "war").with("at", &utc(lease::now()));
    record::append(git, id, &e).map_err(|r| r.detail)
}

/// A release's blind judgement: each requirement's text against the
/// running product, and each live `agent` check. Off, nothing is asked.
fn judge(
    git: &Git,
    t: &Target,
    l: &Ledger,
    vcfg: Result<&verify::Config, &str>,
    off: bool,
    results: &mut Vec<(String, String, Outcome, String)>,
) -> Vec<(&'static str, String)> {
    if off {
        return vec![];
    }
    // What is asked: (key, n, claim, instruction).
    let mut asks: Vec<(String, usize, String, String)> = vec![];
    for r in &l.reqs {
        asks.push((r.id.clone(), 0, r.text.clone(), String::new()));
        for c in l.live(&r.id).filter(|c| c.agent) {
            asks.push((r.id.clone(), c.n, r.text.clone(), c.text.clone()));
        }
    }
    if asks.is_empty() {
        return vec![];
    }
    let cfg = match vcfg {
        Ok(c) => c,
        Err(why) => {
            for (key, n, _, _) in &asks {
                let n = if *n == 0 {
                    "text".into()
                } else {
                    n.to_string()
                };
                results.push((key.clone(), n, Outcome::Unknown, why.to_owned()));
            }
            return vec![];
        }
    };
    let mut p = String::from(
        "# OpenWarrant release judgement\n\n\
         You are a blind verifier. You did not do this work. Your working directory is a\n\
         throwaway checkout of the release tree: build it, run it and read it as each claim\n\
         needs. Do not change the work or its record (no `war new`, `take`, `done`, `drop` or\n\
         `accept`; no git commit, push or update-ref). Each claim is one of the owner's\n\
         acceptance requirements. Judge it against the running product, not against the\n\
         tests: a test that passes is evidence, not proof.\n\
         - PASS: you observed the requirement hold, its refusal included.\n\
         - FAIL: you observed it not hold. Say what you saw and where.\n\
         - UNKNOWN: you could not establish it either way. Say why.\n\n\
         ## Claims to judge\n\n",
    );
    for (i, (key, n, text, instr)) in asks.iter().enumerate() {
        if *n == 0 {
            let _ = writeln!(p, "[{i}] {key} (requirement)\nrequirement: {text}");
            for c in l.live(key).filter(|c| !c.agent) {
                let got = results
                    .iter()
                    .find(|r| &r.0 == key && r.1 == c.n.to_string())
                    .map_or("not run".to_owned(), |r| r.2.to_string());
                let _ = writeln!(p, "its check {}: `{}`: {got}", c.n, c.text);
            }
            p.push('\n');
        } else {
            let _ = writeln!(
                p,
                "[{i}] {key} check {n} (instruction)\nrequirement: {text}\ninstruction: {instr}\n"
            );
        }
    }
    p.push_str(
        "## Your reply\n\n\
         Reply with exactly one JSON object and nothing else, one entry per claim index:\n\
         {\"claims\":[{\"index\":0,\"verdict\":\"PASS\",\"reason\":\"one sentence\"}]}\n\
         verdict is \"PASS\", \"FAIL\" or \"UNKNOWN\".\n",
    );
    let run = verify::judge(git, cfg, &t.tree, &p, asks.len());
    for ((key, n, _, _), v) in asks.iter().zip(&run.verdicts) {
        let n = if *n == 0 {
            "text".into()
        } else {
            n.to_string()
        };
        results.push((
            key.clone(),
            n,
            v.outcome,
            cap(&v.reason, verify::REASON_CAP),
        ));
    }
    let mut extra = vec![("verifier", run.program.clone())];
    if let Some(u) = run.usage {
        extra.push(("usage", u));
    }
    extra
}

/// `war hook verify` for an `accept` job: observe and record; the event.
pub fn run_job(git: &Git, job: &serde_json::Value) -> Result<String, String> {
    let t = Target {
        commit: job["commit"].as_str().map(str::to_owned),
        tree: job["tree"].as_str().ok_or("no tree")?.to_owned(),
    };
    let release = job["mode"] == "release";
    let off = job["off"].as_bool() == Some(true);
    let cfg = job["verify"].as_object().and_then(|v| {
        Some(verify::Config {
            argv: v["argv"]
                .as_array()?
                .iter()
                .filter_map(|a| a.as_str().map(str::to_owned))
                .collect(),
            timeout: v["timeout"].as_u64().map(Duration::from_secs),
            budget: verify::BUDGET.into(),
        })
    });
    let why = job["why"].as_str().unwrap_or(verify::NONE).to_owned();
    let id = job["ledger"].as_str().ok_or("no ledger id")?;
    observe(git, id, &t, release, cfg.as_ref().ok_or(why.as_str()), off)
}

fn job_value(t: &Target, release: bool, table: &Table, ledger: &str) -> serde_json::Value {
    let mut j = serde_json::json!({
        "kind": "accept", "ledger": ledger, "tree": t.tree,
        "mode": if release { "release" } else { "ledger" }, "off": verify::off(table),
    });
    if let Some(c) = &t.commit {
        j["commit"] = c.as_str().into();
    }
    match verifier(table) {
        Ok(c) => {
            j["verify"] =
                serde_json::json!({"argv": c.argv, "timeout": c.timeout.map(|t| t.as_secs())});
        }
        Err(why) => j["why"] = why.into(),
    }
    j
}

// ── what the verbs say ─────────────────────────────────────────────────────

/// The ledger's line for `war ls` and `war done`, starting an observation
/// of the integrated head when it or the checks moved since the last one.
/// None when no `[accept]` is configured.
pub fn line(repo: &Repo) -> Option<String> {
    if std::env::var_os(verify::MARK).is_some() {
        return None;
    }
    let cfg = match config(&repo.config)? {
        Ok(c) => c,
        Err(e) => return Some(format!("acceptance: {e}\n")),
    };
    Some(match summary(repo, &cfg) {
        Ok(s) => s,
        Err(r) => format!("acceptance: {}\n", r.detail),
    })
}

fn summary(repo: &Repo, cfg: &Config) -> Result<String, Refusal> {
    let git = &repo.git;
    let (branch, head) = integrated(git, cfg)?;
    let mut l = Ledger::read(git, &cfg.id)?;
    let drift = list(git, cfg, &head, &mut l)?;
    let off = verify::off(&repo.config);
    let current = |l: &Ledger| {
        l.last
            .as_ref()
            .is_some_and(|o| o.commit.as_deref() == Some(head.as_str()) && o.checks == l.changes)
    };
    let runnable = l.checks.iter().any(|c| c.live && !c.agent);
    let observing = runnable && !current(&l);
    if observing {
        let t = Target {
            commit: Some(head.clone()),
            tree: git.tree_of(&head)?,
        };
        start(repo, &t, false, &l);
        if repo.verify_start.is_none() {
            l = Ledger::read(git, &cfg.id)?;
        }
    }
    let obs = l.last.as_ref();
    let (_, counts) = tally(&l, obs, off);
    let mut s = match obs {
        Some(o) => {
            let at = o.commit.as_deref().map_or("a release tree", short);
            format!("acceptance: {counts} on {branch}@{at} (war accept)")
        }
        None => format!(
            "acceptance: {} requirements, none observed yet (war accept)",
            l.reqs.len()
        ),
    };
    if runnable && !current(&l) {
        let _ = write!(s, "; observing {branch}@{}", short(&head));
    }
    s.push('\n');
    if !drift.is_empty() {
        let _ = writeln!(
            s,
            "acceptance: {} changed in {} since listed; the recorded text stays in force: {}",
            if drift.len() == 1 {
                "1 requirement"
            } else {
                "requirements"
            },
            cfg.path,
            drift.join(", ")
        );
    }
    Ok(s)
}

/// Start the observation of `t`, superseding one of another target; inline
/// when the repository has no starter (library tests).
fn start(repo: &Repo, t: &Target, release: bool, l: &Ledger) {
    let job = job_value(t, release, &repo.config, &l.id);
    let parts = [
        LABEL,
        t.tree.as_str(),
        if release { "release" } else { "ledger" },
        &l.changes.to_string(),
    ];
    match repo.verify_start {
        Some(s) => {
            let _ = crate::job::supersede(&repo.git, &parts, LABEL, &job, s);
        }
        None => {
            let _ = run_job(&repo.git, &job);
        }
    }
}

/// The arguments of `war accept`.
#[derive(Debug, Clone, Default)]
pub struct Args {
    pub id: Option<String>,
    pub cmd: Option<String>,
    pub agent: Option<String>,
    pub files: Vec<String>,
    pub drop: Option<usize>,
    pub confirm: Option<usize>,
    pub why: Option<String>,
}

/// `war accept`: the ledger, one requirement, or a change to its checks.
pub fn accept(repo: &Repo, a: &Args, me: &Session) -> Reply {
    accept_inner(repo, a, me).unwrap_or_else(refused)
}

fn accept_inner(repo: &Repo, a: &Args, me: &Session) -> Result<Reply, Refusal> {
    let cfg = match config(&repo.config) {
        None => {
            return Ok(Reply::not(
                2,
                "accept.none",
                None,
                "accept.none: no acceptance list: set [accept] from = \"<path>#<heading>\" in openwarrant.toml",
            ));
        }
        Some(Err(e)) => return Err(Refusal::new("accept.config", e)),
        Some(Ok(c)) => c,
    };
    let git = &repo.git;
    let (branch, head) = integrated(git, &cfg)?;
    let mut l = Ledger::read(git, &cfg.id)?;
    list(git, &cfg, &head, &mut l)?;
    let Some(id) = &a.id else {
        if a.cmd.is_some() || a.agent.is_some() || a.drop.is_some() || a.confirm.is_some() {
            return Err(Refusal::new(
                "accept.id",
                "name the requirement: war accept AC-3 …",
            ));
        }
        return Ok(Reply::ok(None, whole(repo, &cfg, &branch)?));
    };
    let Some(req) = l.req(id).cloned() else {
        let ids: Vec<&str> = l.reqs.iter().map(|r| r.id.as_str()).collect();
        return Err(Refusal::new(
            "accept.unknown",
            format!(
                "no requirement {id}; the {} in force: {}",
                ids.len(),
                ids.join(" ")
            ),
        ));
    };
    let tree = git.tree_of(&head)?;
    if let Some(text) = a.cmd.as_deref().or(a.agent.as_deref()) {
        return add(repo, me, &l, &req, a.agent.is_some(), text, &a.files, &tree);
    }
    if let Some(n) = a.drop.or(a.confirm) {
        let why = a.why.as_deref().unwrap_or("").trim();
        if why.is_empty() {
            return Err(Refusal::new("accept.why", "say why: --why \"…\""));
        }
        return weaken(repo, me, &l, &req, n, a.drop.is_some(), why, &tree);
    }
    Ok(Reply::ok(
        None,
        one(git, &l, &req, verify::off(&repo.config)),
    ))
}

/// A result's detail for a one-line listing: which check and what it last
/// printed, without the timing and digest the record keeps.
fn brief(d: &str) -> String {
    let (head, rest) = d.split_once(": ").unwrap_or(("", d));
    let parts: Vec<&str> = rest.split(" | ").collect();
    let said = match parts.as_slice() {
        [first, digest, last] if digest.starts_with("sha256:") => {
            let note = first
                .split_once("; ")
                .map_or_else(String::new, |(n, _)| format!("{n}; "));
            let last = if last.trim().is_empty() {
                "printed nothing"
            } else {
                last
            };
            format!("{note}{last}")
        }
        _ => rest.to_owned(),
    };
    cap(&format!("{head}: {said}"), 110)
}

/// Every requirement, one line each.
fn whole(repo: &Repo, cfg: &Config, branch: &str) -> Result<String, Refusal> {
    let off = verify::off(&repo.config);
    let mut s = summary(repo, cfg)?;
    let l = &Ledger::read(&repo.git, &cfg.id)?;
    let obs = l.last.as_ref();
    for r in l.reqs.iter().take(LIST_CAP) {
        let n = l.live(&r.id).count();
        let st = status(l, obs, &r.id, off);
        let why = match &st {
            Status::Fail(d) | Status::Unknown(d) => format!(": {}", brief(d)),
            _ => String::new(),
        };
        let checks = match n {
            0 => String::new(),
            1 => " (1 check)".into(),
            n => format!(" ({n} checks)"),
        };
        let _ = writeln!(s, "{} {}{checks}{why}", r.id, st.word());
    }
    if l.reqs.len() > LIST_CAP {
        let _ = writeln!(
            s,
            "({LIST_CAP} of {} shown; war accept <id> for one)",
            l.reqs.len()
        );
    }
    let weak: Vec<String> = l
        .checks
        .iter()
        .filter_map(|c| {
            Some(format!(
                "{} check {} {}",
                c.key,
                c.n,
                c.unreviewed.as_ref()?
            ))
        })
        .collect();
    if !weak.is_empty() {
        let _ = writeln!(s, "weakened without review: {}", weak.join("; "));
    }
    let _ = writeln!(
        s,
        "add a check: war accept <id> --cmd \"<command>\" [--file <path>]; observed on {branch} by war"
    );
    Ok(s)
}

/// One requirement: its text, its checks, and their last results.
fn one(git: &Git, l: &Ledger, r: &Req, off: bool) -> String {
    let obs = l.last.as_ref();
    let mut s = format!(
        "{} {}\n{}\n",
        r.id,
        status(l, obs, &r.id, off).word(),
        r.text
    );
    let all: Vec<&Check> = l.checks.iter().filter(|c| c.key == r.id).collect();
    if all.is_empty() {
        let _ = writeln!(s, "no check: war accept {} --cmd \"<command>\"", r.id);
    }
    for c in all {
        let kind = if c.agent { "agent" } else { "cmd" };
        let state = if c.live { "" } else { " (dropped)" };
        let _ = write!(s, "check {} {kind}{state}: {}", c.n, c.text);
        if !c.files.is_empty() {
            let f: Vec<&str> = c.files.iter().map(|f| f.0.as_str()).collect();
            let _ = write!(s, " [files: {}]", f.join(", "));
        }
        if let Some(u) = &c.unreviewed {
            let _ = write!(s, " ({u})");
        }
        s.push('\n');
        if let Some(o) = obs.and_then(|o| o.results.iter().find(|x| x.key == r.id && x.n == c.n)) {
            let _ = writeln!(s, "  {}: {}", o.outcome, cap(&o.detail, 200));
            if let Some(hex) = o
                .detail
                .split("sha256:")
                .nth(1)
                .map(|h| &h[..h.len().min(64)])
                && let Some(p) = evidence_path(git, hex)
            {
                let _ = writeln!(s, "  output: {}", p.display());
            }
        }
    }
    s
}

#[allow(clippy::too_many_arguments)]
fn add(
    repo: &Repo,
    me: &Session,
    l: &Ledger,
    r: &Req,
    agent: bool,
    text: &str,
    files: &[String],
    tree: &str,
) -> Result<Reply, Refusal> {
    let text = one_line(text);
    if text.is_empty() {
        return Err(Refusal::new(
            "accept.empty",
            "a check needs a command or an instruction",
        ));
    }
    if let Some(c) = l.live(&r.id).find(|c| c.agent == agent && c.text == text) {
        return Ok(Reply::ok(
            None,
            format!("{} already has it as check {}\n", r.id, c.n),
        ));
    }
    let n = l.checks.iter().filter(|c| c.key == r.id).count() + 1;
    let kind = if agent { "agent" } else { "cmd" };
    let mut e = event(&l.id, "check", false)
        .with(&x("key"), &r.id)
        .with(&x("check"), &format!("{kind} | {text}"));
    for f in files {
        let b = blob(&repo.git, tree, f).unwrap_or_else(|| "absent".into());
        e = e.with(&x("file"), &format!("{f} | {b}"));
    }
    e = e.with("by", &who(me)).with("at", &utc(lease::now()));
    record::append(&repo.git, &l.id, &e)?;
    let when = if agent {
        "a blind verifier carries it out at release".to_owned()
    } else {
        "war observes it on the integrated branch".to_owned()
    };
    let mut text = format!("{} check {n} added ({kind}): {when}\n", r.id);
    if let Some(line) = line(repo) {
        text.push_str(&line);
    }
    Ok(Reply::ok(None, text))
}

/// Drop check `n`, or accept its changed files: the blind verifier's PASS
/// that what remains tests the requirement at least as strictly, or, with
/// the verifier off, a record that names it.
#[allow(clippy::too_many_arguments)]
fn weaken(
    repo: &Repo,
    me: &Session,
    l: &Ledger,
    r: &Req,
    n: usize,
    drop: bool,
    why: &str,
    tree: &str,
) -> Result<Reply, Refusal> {
    let git = &repo.git;
    let Some(c) = l.check(&r.id, n).filter(|c| c.live) else {
        return Err(Refusal::new(
            "accept.no-check",
            format!("{} has no live check {n}", r.id),
        ));
    };
    let how = if drop { "drop" } else { "confirm" };
    let now: Vec<(String, Option<String>, Option<String>)> = c
        .files
        .iter()
        .map(|(p, was)| (p.clone(), was.clone(), blob(git, tree, p)))
        .collect();
    if !drop && now.iter().all(|(_, was, is)| was == is) {
        return Ok(Reply::ok(
            None,
            format!("{} check {n}: its files are as recorded\n", r.id),
        ));
    }
    let mut e = event(&l.id, "weaken", false)
        .with(&x("key"), &r.id)
        .with(&x("check"), &n.to_string())
        .with(&x("how"), how)
        .with(&x("why"), why);
    if !drop {
        for (p, _, is) in &now {
            e = e.with(
                &x("file"),
                &format!("{p} | {}", is.as_deref().unwrap_or("absent")),
            );
        }
    }
    let done = |e: Event| -> Result<(), Refusal> {
        record::append(
            git,
            &l.id,
            &e.with("by", &who(me)).with("at", &utc(lease::now())),
        )
        .map(|_| ())
    };
    let what = if drop { "dropped" } else { "changed" };
    if verify::off(&repo.config) {
        done(e.with(&x("review"), "none | verifier off"))?;
        return Ok(Reply::ok(
            None,
            format!(
                "{} check {n} {what} without review: [verify] enabled = false; it is named at release\n",
                r.id
            ),
        ));
    }
    let cfg = match verifier(&repo.config) {
        Ok(c) => c,
        Err(why) => {
            return Ok(Reply::not(
                2,
                "accept.needs-review",
                None,
                format!(
                    "accept.needs-review: {} check {n} cannot be {what}: weakening a check needs the blind verifier, and {why}\n",
                    r.id
                ),
            ));
        }
    };
    let mut p = format!(
        "# OpenWarrant check review\n\n\
         You are a blind verifier. Your working directory is a throwaway checkout of the\n\
         integrated branch. Do not change anything. One acceptance requirement is checked by\n\
         the commands below; the worker asks to {}. Judge one claim: after the change, the\n\
         requirement's checks test it at least as strictly as before (its refusal included).\n\
         A FAIL says what the change stops testing.\n\n\
         requirement {}: {}\n\nits checks now:\n",
        if drop {
            format!("drop check {n}")
        } else {
            format!("keep check {n} with its files as they are now")
        },
        r.id,
        r.text
    );
    for x in l.live(&r.id) {
        let kind = if x.agent { "agent" } else { "cmd" };
        let mark = if x.n == n {
            " <- the one asked about"
        } else {
            ""
        };
        let _ = writeln!(p, "- check {} ({kind}): {}{mark}", x.n, x.text);
    }
    let _ = writeln!(p, "\nthe worker's reason: {why}");
    let _ = writeln!(
        p,
        "\n## Claim to judge\n\n[0] after the change, these checks test requirement {} at least as strictly as before",
        r.id
    );
    if !drop {
        for (path, was, is) in &now {
            let _ = writeln!(p, "\n## {path}, recorded → now\n");
            let diff = match (was, is) {
                (Some(a), Some(b)) => git
                    .run(&["diff", "--no-color", a, b], None)
                    .unwrap_or_default(),
                (Some(_), None) => "(the file was removed)".into(),
                _ => "(the file is new)".into(),
            };
            p.push_str(&cap(&diff, verify::DIFF_CAP));
            p.push('\n');
        }
    }
    p.push_str(
        "\n## Your reply\n\nExactly one JSON object: \
         {\"claims\":[{\"index\":0,\"verdict\":\"PASS\",\"reason\":\"one sentence\"}]}\n",
    );
    let deadline = Instant::now() + repo.wait;
    let Some(run) = crate::job::judge(
        git,
        &cfg,
        tree,
        &p,
        1,
        REVIEW_LABEL,
        repo.verify_start,
        deadline,
    ) else {
        return Ok(Reply::not(
            2,
            "accept.reviewing",
            None,
            format!(
                "accept.reviewing: the blind verifier is reviewing {} check {n}; the same command again reads its verdict\n",
                r.id
            ),
        ));
    };
    let v = run.verdicts.first().cloned().unwrap_or(verify::Verdict {
        outcome: Outcome::Unknown,
        reason: "no verdict".into(),
    });
    let reason = cap(&v.reason, verify::REASON_CAP);
    let mut ev = e.with(&x("review"), &format!("{} | {reason}", v.outcome));
    if let Some(u) = &run.usage {
        ev = ev.with("usage", u);
    }
    done(ev)?;
    Ok(match v.outcome {
        Outcome::Pass => Reply::ok(
            None,
            format!("{} check {n} {what}: verifier PASS: {reason}\n", r.id),
        ),
        Outcome::Fail => Reply::not(
            1,
            "accept.weakens",
            None,
            format!("accept.weakens: {} check {n} stays: {reason}\n", r.id),
        ),
        Outcome::Unknown => Reply::not(
            2,
            "accept.review-unknown",
            None,
            format!(
                "accept.review-unknown: {} check {n} stays: {reason}\n",
                r.id
            ),
        ),
    })
}

// ── the release condition ──────────────────────────────────────────────────

/// `[done.ext.accept]`: every requirement in force observed PASS on the
/// release tree. The outcome and its detail.
pub fn condition(g: &crate::eval::Ground) -> (Outcome, String) {
    let Some(tree) = g.tree else {
        return (Outcome::Unknown, "no tree to observe".into());
    };
    let table = match g
        .git
        .run(&["show", &format!("{tree}:openwarrant.toml")], None)
        .ok()
        .and_then(|t| t.parse::<Table>().ok())
    {
        Some(t) => t,
        None => {
            return (
                Outcome::Unknown,
                "the release tree has no readable openwarrant.toml".into(),
            );
        }
    };
    let cfg = match config(&table) {
        None => {
            return (
                Outcome::Unknown,
                "no [accept] in the release tree's openwarrant.toml".into(),
            );
        }
        Some(Err(e)) => return (Outcome::Unknown, e),
        Some(Ok(c)) => c,
    };
    let off = verify::off(&table);
    let read = || Ledger::read(g.git, &cfg.id).map_err(|r| r.detail);
    let mut l = match read() {
        Ok(l) => l,
        Err(e) => return (Outcome::Unknown, e),
    };
    // The release's own list: what the tree being released says.
    let reqs = match list_at_tree(g.git, &cfg, tree, &mut l) {
        Ok(()) => l.reqs.len(),
        Err(e) => return (Outcome::Unknown, e),
    };
    let found = |l: &Ledger| {
        l.releases
            .iter()
            .rev()
            .find(|o| o.tree == tree && o.checks == l.changes)
            .cloned()
    };
    let obs = match found(&l) {
        Some(o) => o,
        None if !g.rerun => {
            return (
                Outcome::Unknown,
                "acceptance not yet observed on this tree".into(),
            );
        }
        None => {
            let t = Target {
                commit: None,
                tree: tree.to_owned(),
            };
            let job = job_value(&t, true, &table, &cfg.id);
            let got = match g.verify.and_then(|v| Some((v.start?, v.deadline))) {
                Some((start, deadline)) => {
                    let parts = [LABEL, tree, "release", &l.changes.to_string()];
                    match crate::job::observe(g.git, &parts, LABEL, &job, start, deadline) {
                        None => return (Outcome::Unknown, RUNNING.into()),
                        Some(r) => r,
                    }
                }
                None => run_job(g.git, &job),
            };
            if let Err(e) = got {
                return (Outcome::Unknown, format!("acceptance observation: {e}"));
            }
            match read().ok().and_then(|l2| {
                let o = found(&l2);
                l = l2;
                o
            }) {
                Some(o) => o,
                None => {
                    return (
                        Outcome::Unknown,
                        "acceptance observation left no record".into(),
                    );
                }
            }
        }
    };
    let mut bad: Vec<String> = vec![];
    let (mut fail, mut pass) = (false, 0);
    for r in &l.reqs {
        match status(&l, Some(&obs), &r.id, off) {
            Status::Pass => pass += 1,
            Status::Fail(d) => {
                fail = true;
                bad.push(format!("{} FAIL ({})", r.id, brief(&d)));
            }
            Status::Unknown(d) => bad.push(format!("{} UNKNOWN ({})", r.id, brief(&d))),
            st => bad.push(format!("{} {}", r.id, st.word())),
        }
    }
    let mut detail = format!("{pass} of {reqs} PASS on this tree");
    if !bad.is_empty() {
        let shown: Vec<&String> = bad.iter().take(6).collect();
        let more = bad.len().saturating_sub(shown.len());
        let _ = write!(
            detail,
            ": {}{}",
            shown
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join("; "),
            if more > 0 {
                format!("; {more} more: war accept")
            } else {
                String::new()
            }
        );
    }
    let weak: Vec<String> = l
        .checks
        .iter()
        .filter_map(|c| {
            Some(format!(
                "{} check {} {}",
                c.key,
                c.n,
                c.unreviewed.as_ref()?
            ))
        })
        .collect();
    if !weak.is_empty() {
        let _ = write!(detail, "; weakened without review: {}", weak.join(", "));
    }
    let o = if bad.is_empty() && reqs > 0 {
        Outcome::Pass
    } else if fail {
        Outcome::Fail
    } else {
        Outcome::Unknown
    };
    (o, detail)
}

/// [`list`] over a tree's own copy of the source.
fn list_at_tree(git: &Git, cfg: &Config, tree: &str, l: &mut Ledger) -> Result<(), String> {
    list(git, cfg, tree, l).map(|_| ()).map_err(|r| r.detail)
}

/// The ledger's own checkout.
pub fn checkout_dir(git: &Git) -> Option<PathBuf> {
    git.local_dir("accept").ok().map(|d| d.join("tree"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCOPE: &str = "# v0.8\n\n## 3. Out\n\n1. not this\n\n## 4. Acceptance checks\n\n\
Intro paragraph.\n\n### Selection\n\n1. **Copy works.**\n   - Verify: `cargo test copy`.\n   \
- Refusal: no selection is a no-op.\n\n2. **Double click.**\n   - Verify it.\n\n### Tabs\n\n\
3. **Tabs open.**\n\n```\nnot an item\n```\n\n## 5. Next\n\n4. not this either\n";

    #[test]
    fn the_list_under_its_heading_is_read_and_nothing_else() {
        let reqs = parse_list(SCOPE, Some("Acceptance checks"), "AC").unwrap();
        let ids: Vec<&str> = reqs.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, ["AC-1", "AC-2", "AC-3"]);
        assert_eq!(
            reqs[0].text,
            "**Copy works.** - Verify: `cargo test copy`. - Refusal: no selection is a no-op."
        );
        assert_eq!(reqs[2].text, "**Tabs open.**");
        let numbered = parse_list(SCOPE, Some("4. Acceptance checks"), "AC").unwrap();
        assert_eq!(
            numbered.len(),
            3,
            "the heading's own number may be given or not"
        );
    }

    #[test]
    fn a_missing_heading_or_a_twice_numbered_item_is_refused() {
        assert!(
            parse_list(SCOPE, Some("Acceptance"), "AC")
                .unwrap_err()
                .contains("no heading")
        );
        let twice = "## A\n\n1. one\n1. again\n";
        assert!(
            parse_list(twice, Some("A"), "AC")
                .unwrap_err()
                .contains("twice")
        );
        assert!(
            parse_list("## A\n\nprose\n", Some("A"), "AC")
                .unwrap_err()
                .contains("no numbered")
        );
    }

    #[test]
    fn a_run_of_no_tests_observed_nothing() {
        let none =
            "running 0 tests\n\ntest result: ok. 0 passed\n\n   Doc-tests x\n\nrunning 0 tests\n";
        assert!(ran_nothing(none));
        let some = "running 0 tests\nrunning 2 tests\ntest a ... ok\n";
        assert!(!ran_nothing(some), "one binary ran tests");
        assert!(!ran_nothing("all good\n"), "not a test runner's output");
        assert!(ran_nothing("ok  \tpkg\t0.1s [no tests to run]\n"));
    }

    /// A ledger event of logical kind `what`, its own fields written bare.
    fn ev(what: &str, lines: &[&str]) -> Event {
        let mut e = event("OW-TEST", what, false);
        for l in lines {
            let (k, v) = l.split_once(": ").unwrap();
            let k = if k == "tree" { k.to_owned() } else { x(k) };
            e = e.with(&k, v);
        }
        e
    }

    #[test]
    fn weakening_takes_effect_only_with_a_pass_or_with_the_verifier_off() {
        let mut l = Ledger::default();
        l.apply(&ev("listed", &["req: AC-1 | x | copy works"]));
        l.apply(&ev("check", &["key: AC-1", "check: cmd | cargo test copy"]));
        l.apply(&ev(
            "check",
            &["key: AC-1", "check: cmd | cargo test copy_none"],
        ));
        assert_eq!(l.live("AC-1").count(), 2);
        // The refusal: a FAIL or UNKNOWN review leaves the check in force.
        l.apply(&ev(
            "weaken",
            &[
                "key: AC-1",
                "check: 2",
                "how: drop",
                "review: FAIL | it stops testing the refusal",
            ],
        ));
        l.apply(&ev(
            "weaken",
            &[
                "key: AC-1",
                "check: 2",
                "how: drop",
                "review: UNKNOWN | no verdict",
            ],
        ));
        assert_eq!(l.live("AC-1").count(), 2);
        l.apply(&ev(
            "weaken",
            &[
                "key: AC-1",
                "check: 2",
                "how: drop",
                "review: PASS | check 1 covers it",
            ],
        ));
        assert_eq!(l.live("AC-1").count(), 1);
        assert_eq!(l.check("AC-1", 2).unwrap().unreviewed, None);
        l.apply(&ev(
            "weaken",
            &[
                "key: AC-1",
                "check: 1",
                "how: drop",
                "review: none | verifier off",
            ],
        ));
        assert_eq!(l.live("AC-1").count(), 0);
        assert_eq!(
            l.check("AC-1", 1).unwrap().unreviewed.as_deref(),
            Some("dropped without review")
        );
        assert_eq!(l.changes, 6);
    }

    #[test]
    fn a_requirement_passes_only_when_every_check_it_has_does() {
        let mut l = Ledger::default();
        l.apply(&ev(
            "listed",
            &[
                "req: AC-1 | x | one",
                "req: AC-2 | y | two",
                "req: AC-3 | z | three",
            ],
        ));
        l.apply(&ev("check", &["key: AC-1", "check: cmd | a"]));
        l.apply(&ev("check", &["key: AC-1", "check: cmd | b"]));
        l.apply(&ev("check", &["key: AC-2", "check: agent | look"]));
        l.apply(&ev(
            "observed",
            &[
                "tree: t",
                "mode: ledger",
                "checks: 3",
                "obs: AC-1 | 1 | PASS | ok",
            ],
        ));
        let obs = l.last.clone();
        assert_eq!(
            status(&l, obs.as_ref(), "AC-1", false),
            Status::Pending,
            "check 2 not observed"
        );
        assert_eq!(
            status(&l, obs.as_ref(), "AC-2", false),
            Status::AtRelease,
            "an agent check waits for release"
        );
        assert_eq!(
            status(&l, obs.as_ref(), "AC-2", true),
            Status::NoCheck,
            "verifier off: an agent check is inert"
        );
        assert_eq!(status(&l, obs.as_ref(), "AC-3", false), Status::NoCheck);
        l.apply(&ev(
            "observed",
            &[
                "tree: t",
                "mode: ledger",
                "checks: 3",
                "obs: AC-1 | 1 | PASS | ok",
                "obs: AC-1 | 2 | FAIL | no",
            ],
        ));
        let obs = l.last.clone();
        assert!(matches!(
            status(&l, obs.as_ref(), "AC-1", false),
            Status::Fail(_)
        ));
        assert_eq!(
            tally(&l, obs.as_ref(), false).1,
            "0 of 3 PASS; 1 FAIL, 1 no check, 1 checked at release"
        );
        // At release the text is judged too; with the verifier off it is not.
        l.apply(&ev(
            "observed",
            &[
                "tree: t",
                "mode: release",
                "checks: 3",
                "obs: AC-1 | 1 | PASS | ok",
                "obs: AC-1 | 2 | PASS | ok",
            ],
        ));
        let obs = l.last.clone();
        assert_eq!(
            status(&l, obs.as_ref(), "AC-1", false),
            Status::Pending,
            "its judgement is missing"
        );
        assert_eq!(status(&l, obs.as_ref(), "AC-1", true), Status::Pass);
    }
}
