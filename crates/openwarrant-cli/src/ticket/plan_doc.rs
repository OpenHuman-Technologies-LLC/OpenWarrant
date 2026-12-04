// SPDX-License-Identifier: Apache-2.0
//! The plan format (OW-ADR-0040): one document, `docs/plans/<name>.md`, that
//! lays out a multi-lane release and creates its lanes, tickets, items and
//! tests in one call.
//!
//! A plan is a Format 1.0 document, `profile: plan` (`war`'s profile, shipped
//! in the binary: [`PROFILE`]), and nothing in it is new syntax:
//!
//! ```markdown
//! ## L-api · lane — the endpoint
//! paths: src/api/**, docs/api.md
//! depends_on L-db
//!
//! - [ ] add the route (i-101)
//! - [ ] page the results (i-102, after i-101)
//!
//! ## CHK-3 · check — a page holds at most 50 rows
//! run: cargo test -p api paging
//! evaluates i-102
//! ```
//!
//! [`validate`] refuses what would let a check go unrun: a check without a
//! test, a check that evaluates no item, an item no check evaluates, lanes
//! that overlap while running at the same time, and anything dangling.
//! [`apply`] creates each lane ([`super::lanes::new_with`], `war.plan:
//! <path>#L-<name>`) and one ticket in it, holding the lane's items under the
//! plan's own ids and each check as a §12 record evaluating them, so `war
//! done <item>` runs the check's test. Applying again adds only what is
//! missing; nothing applied is rewritten. From then on the tickets hold the
//! state and the plan holds the shape; [`check`] names any drift.

use std::collections::{BTreeMap, BTreeSet};

use camino::Utf8PathBuf;
use openwarrant_core::format::{self, FieldValue};
use openwarrant_core::format_profile::Profiles;
use openwarrant_core::ticket::{Blocker, Item};
use serde::Serialize;

use super::{CreateArgs, Outcome, Store, Ticket, authoring, event, lanes};
use crate::diagnostic::{Diagnostic, Report};
use crate::repo::RepoError;

/// Where plans live, under the repository root.
pub const PLANS_DIR: &str = "docs/plans";
/// The extension key a lane and its ticket carry: `<plan path>#L-<name>`.
pub const PLAN_KEY: &str = "war.plan";
/// The JSON model `war plan lane show --json` prints.
pub const SCHEMA: &str = "oh.war/plan/v1";
/// The `plan` profile (OW-ADR-0040), as profile data (FORMAT-1.0 7.5).
pub const PROFILE: &str = include_str!("plan_profile.toml");
/// A lane record's id prefix: `L-<name>`.
const LANE_PREFIX: &str = "L-";

/// One item of a lane, as written.
#[derive(Debug, Clone, Serialize)]
pub struct PlanItem {
    pub id: Option<String>,
    pub text: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    /// The checks that evaluate it, in plan order.
    pub checks: Vec<String>,
    pub line: usize,
}

/// What a lane was applied as.
#[derive(Debug, Clone, Serialize)]
pub struct Applied {
    pub lane: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
}

/// One `## L-<name> · lane — <title>` record.
#[derive(Debug, Clone, Serialize)]
pub struct PlanLane {
    pub id: String,
    pub name: String,
    pub title: String,
    pub line: usize,
    pub paths: Vec<String>,
    /// The lanes it runs after (`depends_on`), by plan id.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub after: Vec<String>,
    #[serde(rename = "for", skip_serializing_if = "Option::is_none")]
    pub for_who: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub reuse: Vec<String>,
    pub items: Vec<PlanItem>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub applied: Option<Applied>,
}

/// One `## CHK-<id> · check — <title>` record.
#[derive(Debug, Clone, Serialize)]
pub struct PlanCheck {
    pub id: String,
    pub title: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timeout: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gating: Option<String>,
    pub evaluates: Vec<String>,
}

/// A refusal or a warning about the plan, at a line.
#[derive(Debug, Clone, Serialize)]
pub struct Problem {
    pub rule: String,
    /// `error` or `warning`.
    pub severity: &'static str,
    pub line: usize,
    pub message: String,
}

/// A plan as read.
#[derive(Debug, Clone, Serialize)]
pub struct Plan {
    pub schema: &'static str,
    /// Repository-relative.
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    pub lanes: Vec<PlanLane>,
    pub checks: Vec<PlanCheck>,
    pub problems: Vec<Problem>,
}

impl Plan {
    fn error(&mut self, rule: &str, line: usize, message: String) {
        self.problems.push(Problem {
            rule: rule.to_owned(),
            severity: "error",
            line,
            message,
        });
    }

    fn warn(&mut self, rule: &str, line: usize, message: String) {
        self.problems.push(Problem {
            rule: rule.to_owned(),
            severity: "warning",
            line,
            message,
        });
    }

    /// Whether any problem refuses the plan.
    #[must_use]
    pub fn refused(&self) -> bool {
        self.problems.iter().any(|p| p.severity == "error")
    }

    /// The key a lane applied from this plan carries.
    #[must_use]
    pub fn key(&self, lane: &PlanLane) -> String {
        format!("{}#{}", self.path, lane.id)
    }

    fn lane_of_item(&self, item: &str) -> Option<usize> {
        self.lanes
            .iter()
            .position(|l| l.items.iter().any(|i| i.id.as_deref() == Some(item)))
    }

    fn lane_index(&self, id: &str) -> Option<usize> {
        self.lanes.iter().position(|l| l.id == id)
    }
}

fn split(v: Option<&FieldValue>) -> Vec<String> {
    let raw: Vec<String> = match v {
        Some(FieldValue::One(s)) => vec![s.clone()],
        Some(FieldValue::Many(v)) => v.clone(),
        None => Vec::new(),
    };
    raw.iter()
        .flat_map(|s| s.split([',', '\n']))
        .flat_map(str::split_whitespace)
        .map(str::to_owned)
        .collect()
}

fn one(v: Option<&FieldValue>) -> Option<String> {
    v.and_then(FieldValue::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// The plan `bytes` at `path`, read: its lanes, items and checks, and the
/// reader's own refusals. [`validate`] adds the plan's rules.
#[must_use]
pub fn parse(path: &str, bytes: &[u8]) -> Plan {
    let profiles = Profiles::load([("plan.toml", PROFILE.as_bytes())]);
    let doc = format::parse_with(bytes, &profiles, path);
    let mut plan = Plan {
        schema: SCHEMA,
        path: path.to_owned(),
        title: doc.title.clone(),
        summary: one(doc.fields.get("summary")),
        lanes: Vec::new(),
        checks: Vec::new(),
        problems: Vec::new(),
    };
    for f in &doc.findings {
        if !matches!(f.outcome, format::Outcome::Refusal) {
            continue;
        }
        // The core requires a check's `run` (§12) and drops the record that
        // lacks it; said under the plan's own rule, with the fix.
        let untested = (f.rule == "format.field-missing" && f.message.contains("`run:`"))
            .then(|| f.message.split_whitespace().nth(1))
            .flatten();
        match untested {
            // Kept as a check with no `run`, so [`validate`] refuses it by the
            // plan's rule and its items are not also called unchecked.
            Some(id) => plan.checks.push(dropped_check(bytes, id, f.line)),
            None => plan.error(f.rule, f.line, f.message.clone()),
        }
    }
    if doc.profile != "plan" {
        plan.error(
            "plan.profile",
            1,
            format!(
                "a plan names `profile: plan` in its frontmatter; this one names `{}`",
                doc.profile
            ),
        );
    }
    for u in &doc.units {
        match u.record_type.as_str() {
            "lane" => {
                let name =
                    u.id.strip_prefix(LANE_PREFIX)
                        .unwrap_or_default()
                        .to_owned();
                if name.is_empty() {
                    plan.error(
                        "plan.lane-id",
                        u.line,
                        format!("lane {} : a lane's id is `L-<name>`", u.id),
                    );
                }
                let items = u
                    .items
                    .iter()
                    .map(|i| PlanItem {
                        id: i.id.clone(),
                        text: i.text.clone(),
                        after: i.after.clone(),
                        checks: Vec::new(),
                        line: i.line,
                    })
                    .collect();
                plan.lanes.push(PlanLane {
                    id: u.id.clone(),
                    name,
                    title: u.title.clone(),
                    line: u.line,
                    paths: split(u.fields.get("paths")),
                    after: u
                        .relations
                        .iter()
                        .filter(|r| r.kind == "depends_on")
                        .map(|r| r.target.id.clone())
                        .collect(),
                    for_who: one(u.ext.get(lanes::FOR_KEY)),
                    reuse: split(u.ext.get(lanes::REUSE_KEY)),
                    items,
                    applied: None,
                });
            }
            "check" => plan.checks.push(PlanCheck {
                id: u.id.clone(),
                title: u.title.clone(),
                line: u.line,
                run: one(u.fields.get("run")),
                on: one(u.fields.get("on")),
                timeout: one(u.fields.get("timeout")),
                gating: one(u.fields.get("gating")),
                evaluates: u
                    .relations
                    .iter()
                    .filter(|r| r.kind == "evaluates")
                    .map(|r| r.target.id.clone())
                    .collect(),
            }),
            _ => {
                for i in &u.items {
                    plan.error(
                        "plan.item-outside-lane",
                        i.line,
                        format!(
                            "`{}` is an item outside any lane; items go in a `## L-<name> · lane` record",
                            i.text
                        ),
                    );
                }
            }
        }
    }
    plan.checks.sort_by_key(|c| c.line);
    plan
}

/// The check record at `line` (1-based) that the reader refused for having
/// no `run`: its title and the `evaluates` lines of its attribute block.
fn dropped_check(bytes: &[u8], id: &str, line: usize) -> PlanCheck {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().skip(line.saturating_sub(1));
    let title = lines
        .next()
        .and_then(|h| h.split_once(" — ").or_else(|| h.split_once(" -- ")))
        .map(|(_, t)| t.trim().to_owned())
        .unwrap_or_default();
    let evaluates = lines
        .take_while(|l| !l.trim().is_empty())
        .filter_map(|l| l.strip_prefix("evaluates "))
        .flat_map(|t| t.split(','))
        .map(|t| t.trim().to_owned())
        .filter(|t| !t.is_empty())
        .collect();
    PlanCheck {
        id: id.to_owned(),
        title,
        line,
        run: None,
        on: None,
        timeout: None,
        gating: None,
        evaluates,
    }
}

/// Normalizes a lane's globs as a claim holds them; `Err` says why not.
pub type Normalize<'a> = dyn Fn(&[String]) -> Result<Vec<String>, String> + 'a;

/// The plan's rules (OW-ADR-0040, decision 3). `known` says whether an
/// `after` that names nothing in the plan names an existing ticket or item.
/// `paths` normalizes a lane's globs as a claim holds them (`Err`: why not).
pub fn validate(plan: &mut Plan, known: &dyn Fn(&str) -> bool, paths: &Normalize<'_>) {
    let lane_ids: BTreeSet<String> = plan.lanes.iter().map(|l| l.id.clone()).collect();
    let item_ids: BTreeSet<String> = plan
        .lanes
        .iter()
        .flat_map(|l| l.items.iter().filter_map(|i| i.id.clone()))
        .collect();
    let mut problems: Vec<(&'static str, usize, String)> = Vec::new();
    let mut normal: Vec<Vec<String>> = Vec::new();
    for l in &plan.lanes {
        if l.paths.is_empty() {
            problems.push((
                "plan.lane-paths-missing",
                l.line,
                format!("lane {} owns no paths: `paths: <glob>, <glob>`", l.id),
            ));
            normal.push(Vec::new());
        } else {
            match paths(&l.paths) {
                Ok(p) => normal.push(p),
                Err(why) => {
                    problems.push((
                        "lane.paths-invalid",
                        l.line,
                        format!("lane {}: {why}", l.id),
                    ));
                    normal.push(Vec::new());
                }
            }
        }
        for a in &l.after {
            if !lane_ids.contains(a) {
                problems.push((
                    "plan.dangling",
                    l.line,
                    format!("lane {}: `depends_on {a}` names no lane of this plan", l.id),
                ));
            }
        }
        for i in &l.items {
            let Some(id) = &i.id else {
                problems.push((
                    "plan.item-id-missing",
                    i.line,
                    format!(
                        "`{}` has no id, so no check can name it: end the line with `(i-<hex>)`, e.g. `(i-101)`",
                        i.text
                    ),
                ));
                continue;
            };
            for a in &i.after {
                if !(item_ids.contains(a) || lane_ids.contains(a) || known(a)) {
                    problems.push((
                        "plan.dangling",
                        i.line,
                        format!(
                            "{id}: `after {a}` names no item or lane of this plan, and no ticket"
                        ),
                    ));
                }
            }
        }
    }
    let mut checks_of: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for c in &plan.checks {
        if c.run.is_none() {
            problems.push((
                "plan.check-untested",
                c.line,
                format!(
                    "{} has no test: give it `run: <the command that shows it>`; a check with no test is never run",
                    c.id
                ),
            ));
        }
        let mut linked = 0;
        for e in &c.evaluates {
            if item_ids.contains(e) {
                linked += 1;
                checks_of.entry(e.clone()).or_default().push(c.id.clone());
            } else if lane_ids.contains(e) {
                problems.push((
                    "plan.check-target",
                    c.line,
                    format!(
                        "{} evaluates lane {e}: a check evaluates items (`evaluates i-…`); the ticket's close runs `[tickets] done_test`",
                        c.id
                    ),
                ));
            } else {
                problems.push((
                    "plan.dangling",
                    c.line,
                    format!("{}: `evaluates {e}` names no item of this plan", c.id),
                ));
            }
        }
        if linked == 0 && c.evaluates.is_empty() {
            problems.push((
                "plan.check-unlinked",
                c.line,
                format!(
                    "{} evaluates no item, so nothing runs it: add `evaluates i-…`",
                    c.id
                ),
            ));
        }
    }
    for l in &mut plan.lanes {
        for i in &mut l.items {
            if let Some(id) = &i.id {
                i.checks = checks_of.get(id).cloned().unwrap_or_default();
            }
        }
    }
    for l in &plan.lanes {
        for i in &l.items {
            if let Some(id) = &i.id
                && i.checks.is_empty()
            {
                problems.push((
                    "plan.item-unchecked",
                    i.line,
                    format!(
                        "{id} ({}) is evaluated by no check, so `war done` would run nothing for it: add it to a check's `evaluates`, or give it a `## CHK-<n> · check` with `run:`",
                        i.text
                    ),
                ));
            }
        }
    }
    // Lanes waiting on each other, through `depends_on` or an item's `after`.
    if let Some(cycle) = cycle(plan) {
        problems.push((
            "plan.cycle",
            plan.lanes
                .iter()
                .find(|l| l.id == cycle[0])
                .map_or(1, |l| l.line),
            format!("lanes wait on each other: {}", cycle.join(" -> ")),
        ));
    }
    // Two lanes running at the same time never overlap (OW-ADR-0036).
    for a in 0..plan.lanes.len() {
        for b in a + 1..plan.lanes.len() {
            if in_sequence(plan, a, b) || normal[a].is_empty() || normal[b].is_empty() {
                continue;
            }
            if let Some(why) = lanes::overlap(&normal[a], &normal[b]) {
                problems.push((
                    "plan.lane-overlap",
                    plan.lanes[b].line,
                    format!(
                        "lanes {} and {} run at the same time and overlap: {why}. Make the paths disjoint, or `depends_on {}`",
                        plan.lanes[a].id, plan.lanes[b].id, plan.lanes[a].id
                    ),
                ));
            }
        }
    }
    problems.sort_by_key(|p| p.1);
    for (rule, line, message) in problems {
        plan.error(rule, line, message);
    }
}

/// The lanes `i` runs after through `depends_on` alone.
fn depends(plan: &Plan, i: usize) -> Vec<usize> {
    plan.lanes[i]
        .after
        .iter()
        .filter_map(|a| plan.lane_index(a))
        .collect()
}

/// The lanes `i` must follow: `depends_on`, and each lane an item of it waits on.
fn follows(plan: &Plan, i: usize) -> Vec<usize> {
    let mut out = depends(plan, i);
    for item in &plan.lanes[i].items {
        for a in &item.after {
            let other = plan.lane_index(a).or_else(|| plan.lane_of_item(a));
            if let Some(o) = other
                && o != i
            {
                out.push(o);
            }
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn reaches(plan: &Plan, from: usize, to: usize) -> bool {
    let mut seen = BTreeSet::new();
    let mut stack = vec![from];
    while let Some(n) = stack.pop() {
        for d in depends(plan, n) {
            if d == to {
                return true;
            }
            if seen.insert(d) {
                stack.push(d);
            }
        }
    }
    false
}

fn in_sequence(plan: &Plan, a: usize, b: usize) -> bool {
    reaches(plan, a, b) || reaches(plan, b, a)
}

/// A cycle among the lanes, by id, first repeated last; `None` without one.
fn cycle(plan: &Plan) -> Option<Vec<String>> {
    fn visit(
        plan: &Plan,
        n: usize,
        state: &mut Vec<u8>,
        path: &mut Vec<usize>,
    ) -> Option<Vec<usize>> {
        state[n] = 1;
        path.push(n);
        for d in follows(plan, n) {
            if state[d] == 1 {
                let at = path.iter().position(|p| *p == d).unwrap_or(0);
                let mut c = path[at..].to_vec();
                c.push(d);
                return Some(c);
            }
            if state[d] == 0
                && let Some(c) = visit(plan, d, state, path)
            {
                return Some(c);
            }
        }
        path.pop();
        state[n] = 2;
        None
    }
    let mut state = vec![0u8; plan.lanes.len()];
    for n in 0..plan.lanes.len() {
        if state[n] == 0
            && let Some(c) = visit(plan, n, &mut state, &mut Vec::new())
        {
            return Some(c.iter().map(|i| plan.lanes[*i].id.clone()).collect());
        }
    }
    None
}

/// The lanes in the order they are applied: each after what it follows, ties
/// in plan order.
fn order(plan: &Plan) -> Vec<usize> {
    let mut placed: Vec<usize> = Vec::new();
    while placed.len() < plan.lanes.len() {
        let next = (0..plan.lanes.len())
            .find(|n| !placed.contains(n) && follows(plan, *n).iter().all(|d| placed.contains(d)))
            .or_else(|| (0..plan.lanes.len()).find(|n| !placed.contains(n)));
        let Some(n) = next else { break };
        placed.push(n);
    }
    placed
}

// ---- reading against the records --------------------------------------------

/// The plan file a query names: a path, or a name under [`PLANS_DIR`].
fn path_of(store: &Store, query: &str) -> Utf8PathBuf {
    let q = query.trim();
    let given = Utf8PathBuf::from(q);
    if given.is_absolute() {
        return given;
    }
    if q.ends_with(".md") || q.contains('/') {
        return store.root.join(q);
    }
    store.root.join(PLANS_DIR).join(format!("{q}.md"))
}

/// The plan at `query`, read and validated against `tickets`, with what each
/// lane was applied as. `Err`: the refusal (no such file).
fn read(store: &Store, query: &str, tickets: &[Ticket]) -> Result<Plan, Box<Outcome>> {
    let path = path_of(store, query);
    let rel = store.rel(&path);
    let Ok(bytes) = crate::vfs::read(&path) else {
        return Err(Box::new(Outcome::refused(
            "plan.missing",
            rel.clone(),
            format!(
                "no plan at {rel}; a plan is `{PLANS_DIR}/<name>.md` (`war view prime` shows the shape)"
            ),
        )));
    };
    Ok(read_bytes(store, &rel, &bytes, tickets))
}

fn read_bytes(store: &Store, rel: &str, bytes: &[u8], tickets: &[Ticket]) -> Plan {
    let mut plan = parse(rel, bytes);
    let known = |r: &str| super::resolve(tickets, r).is_ok();
    let paths = |p: &[String]| lanes::normalized(store, p);
    validate(&mut plan, &known, &paths);
    let keys: Vec<String> = plan.lanes.iter().map(|l| plan.key(l)).collect();
    for (l, key) in plan.lanes.iter_mut().zip(keys) {
        l.applied = applied(tickets, &key);
    }
    plan
}

/// What the plan lane `key` was applied as: its lane, and the ticket in it.
fn applied(tickets: &[Ticket], key: &str) -> Option<Applied> {
    let marked: Vec<&Ticket> = tickets
        .iter()
        .filter(|t| lanes::ext_of(t, PLAN_KEY).as_deref() == Some(key))
        .collect();
    let lane = marked.iter().find(|t| lanes::is_lane(t))?;
    let ticket = marked
        .iter()
        .find(|t| !lanes::is_lane(t) && t.manifest.part_of.as_deref() == Some(lane.id()))
        .map(|t| t.id().to_owned());
    Some(Applied {
        lane: lane.id().to_owned(),
        ticket,
    })
}

/// The plan files under [`PLANS_DIR`], in name order.
fn plan_files(store: &Store) -> Vec<Utf8PathBuf> {
    let dir = store.root.join(PLANS_DIR);
    let mut out: Vec<Utf8PathBuf> = crate::vfs::read_dir_utf8(&dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.extension() == Some("md"))
        .collect();
    out.sort();
    out
}

/// The planned items and checks of lane `l` its ticket `t` lacks, and the
/// checks whose `run` differs from the ticket's: `(items, checks, changed)`.
fn missing<'a>(
    plan: &'a Plan,
    l: &'a PlanLane,
    t: &Ticket,
) -> (Vec<&'a PlanItem>, Vec<&'a PlanCheck>, Vec<String>) {
    let have: BTreeSet<String> = t
        .checklist
        .items
        .iter()
        .filter_map(|i| i.id.clone())
        .collect();
    let records = super::checks::of_ticket(t);
    let items = l
        .items
        .iter()
        .filter(|i| i.id.as_ref().is_some_and(|id| !have.contains(id)))
        .collect();
    let mut checks = Vec::new();
    let mut changed = Vec::new();
    for c in checks_for(plan, l) {
        match records.iter().find(|r| r.id == c.id) {
            None => checks.push(c),
            Some(r) if r.run != c.run => changed.push(c.id.clone()),
            Some(_) => {}
        }
    }
    (items, checks, changed)
}

/// The checks that evaluate an item of lane `l`.
fn checks_for<'a>(plan: &'a Plan, l: &PlanLane) -> Vec<&'a PlanCheck> {
    let ids: BTreeSet<&str> = l.items.iter().filter_map(|i| i.id.as_deref()).collect();
    plan.checks
        .iter()
        .filter(|c| c.evaluates.iter().any(|e| ids.contains(e.as_str())))
        .collect()
}

// ---- war check -----------------------------------------------------------------

/// `war check`: every plan under [`PLANS_DIR`] reads and keeps the plan's rules,
/// and each applied lane's ticket holds what the plan does (`plan.drift`).
pub fn check(store: &Store, tickets: &[Ticket], report: &mut Report) {
    let files = plan_files(store);
    if files.is_empty() {
        return;
    }
    let mut faults = 0;
    let mut lanes_seen = 0;
    for path in &files {
        let rel = store.rel(path);
        let Ok(bytes) = crate::vfs::read(path) else {
            continue;
        };
        let mut plan = read_bytes(store, &rel, &bytes, tickets);
        lanes_seen += plan.lanes.len();
        for l in &plan.lanes.clone() {
            let Some(t) = l
                .applied
                .as_ref()
                .and_then(|a| a.ticket.as_deref())
                .and_then(|id| tickets.iter().find(|t| t.id() == id))
            else {
                continue;
            };
            let (items, checks, changed) = missing(&plan, l, t);
            let planned: BTreeSet<&str> = l.items.iter().filter_map(|i| i.id.as_deref()).collect();
            let extra: Vec<String> = t
                .checklist
                .items
                .iter()
                .filter_map(|i| i.id.clone())
                .filter(|id| !planned.contains(id.as_str()))
                .collect();
            let mut said = Vec::new();
            if !items.is_empty() || !checks.is_empty() {
                let names: Vec<String> = items
                    .iter()
                    .filter_map(|i| i.id.clone())
                    .chain(checks.iter().map(|c| c.id.clone()))
                    .collect();
                said.push(format!(
                    "{} not in {} yet (`war plan lane apply {rel}` adds them)",
                    names.join(", "),
                    t.id()
                ));
            }
            if !extra.is_empty() {
                said.push(format!(
                    "{} holds {} the plan lacks",
                    t.id(),
                    extra.join(", ")
                ));
            }
            if !changed.is_empty() {
                said.push(format!(
                    "{}: `run` differs from {}'s; change both",
                    changed.join(", "),
                    t.id()
                ));
            }
            if !said.is_empty() {
                plan.warn(
                    "plan.drift",
                    l.line,
                    format!("lane {}: {}", l.id, said.join("; ")),
                );
            }
        }
        for p in &plan.problems {
            let file = format!("{rel}:{}", p.line);
            if p.severity == "error" {
                faults += 1;
                report.push(Diagnostic::error(p.rule.clone(), file, p.message.clone()));
            } else {
                report.push(Diagnostic::warn(p.rule.clone(), file, p.message.clone()));
            }
        }
    }
    if faults == 0 {
        report.push(Diagnostic::pass(
            "plan.well-formed",
            format!(
                "{} plan(s), {lanes_seen} lane(s): every check has a test, every item a check, no lanes overlap",
                files.len()
            ),
        ));
    }
}

// ---- war plan lane show --------------------------------------------------------

/// `war plan lane show <plan> [--lane <name>]`: the plan as read, with what each
/// lane was applied as; `--json` is [`SCHEMA`].
pub fn show(store: &Store, query: &str, lane: Option<&str>) -> Result<Outcome, RepoError> {
    let (tickets, _) = store.load_all()?;
    let mut plan = match read(store, query, &tickets) {
        Ok(p) => p,
        Err(refusal) => return Ok(*refusal),
    };
    if let Some(q) = lane {
        let q = q.trim();
        let keep = |l: &PlanLane| {
            l.id == q || l.name.eq_ignore_ascii_case(q) || l.id.eq_ignore_ascii_case(q)
        };
        if !plan.lanes.iter().any(keep) {
            return Ok(Outcome::refused(
                "lane.unknown",
                plan.path.clone(),
                format!(
                    "no lane `{q}` in {}; lanes: {}",
                    plan.path,
                    plan.lanes
                        .iter()
                        .map(|l| l.name.as_str())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ));
        }
        plan.lanes.retain(keep);
        let ids: BTreeSet<String> = plan
            .lanes
            .iter()
            .flat_map(|l| l.items.iter().filter_map(|i| i.id.clone()))
            .collect();
        plan.checks
            .retain(|c| c.evaluates.iter().any(|e| ids.contains(e)));
    }
    let mut lines = vec![format!(
        "plan {}{}",
        plan.path,
        plan.title
            .as_deref()
            .map(|t| format!(" — {t}"))
            .unwrap_or_default()
    )];
    for l in &plan.lanes {
        let mut head = format!("lane {} ({}) paths {}", l.name, l.id, l.paths.join(", "));
        if !l.after.is_empty() {
            head.push_str(&format!(" · after {}", l.after.join(", ")));
        }
        if let Some(f) = &l.for_who {
            head.push_str(&format!(" · for {f}"));
        }
        head.push_str(&match &l.applied {
            Some(Applied {
                lane,
                ticket: Some(t),
            }) => format!(" · applied {lane}/{t}"),
            Some(Applied { lane, ticket: None }) => format!(" · applied {lane}, no ticket"),
            None => " · not applied".to_owned(),
        });
        lines.push(head);
        for i in &l.items {
            let mut row = format!("  {} {}", i.id.as_deref().unwrap_or("(no id)"), i.text);
            if !i.after.is_empty() {
                row.push_str(&format!("  after {}", i.after.join(", ")));
            }
            row.push_str(&format!("  [{}]", i.checks.join(", ")));
            lines.push(row);
        }
    }
    for c in &plan.checks {
        lines.push(format!(
            "check {} {}: {} -> {}",
            c.id,
            c.title,
            c.run.as_deref().unwrap_or("(no test)"),
            c.evaluates.join(", ")
        ));
    }
    let mut report = Report::default();
    for p in &plan.problems {
        let file = format!("{}:{}", plan.path, p.line);
        lines.push(format!("{} ({}): {file} {}", p.severity, p.rule, p.message));
        if p.severity != "error" {
            report.push(Diagnostic::warn(p.rule.clone(), file, p.message.clone()));
        }
    }
    let result = serde_json::to_value(&plan).unwrap_or(serde_json::Value::Null);
    Ok(Outcome {
        report,
        human: lines.join("\n"),
        result,
    })
}

// ---- war plan lane apply ---------------------------------------------------------

/// What applying one lane did, or would do.
#[derive(Debug, Clone, Serialize)]
struct LaneApplied {
    id: String,
    name: String,
    /// `None` in a dry run, for a lane not yet made.
    lane: Option<String>,
    ticket: Option<String>,
    created: bool,
    items_added: Vec<String>,
    checks_added: Vec<String>,
}

/// `war plan lane apply <plan> [--dry-run]` (OW-ADR-0040, decision 4): every lane,
/// its ticket, the ticket's items under the plan's ids, and each check as a
/// §12 record evaluating them, in one call. Refused, with nothing written,
/// when the plan breaks a rule; applied lanes get only what they lack.
pub fn apply(store: &Store, query: &str, dry_run: bool) -> Result<Outcome, RepoError> {
    let (tickets, _) = store.load_all()?;
    let plan = match read(store, query, &tickets) {
        Ok(p) => p,
        Err(refusal) => return Ok(*refusal),
    };
    let mut report = Report::default();
    for p in &plan.problems {
        let file = format!("{}:{}", plan.path, p.line);
        if p.severity == "error" {
            report.push(Diagnostic::error(p.rule.clone(), file, p.message.clone()));
        }
    }
    // A lane the plan would make must not clash with one it did not make:
    // the same name, or paths that overlap one running now (OW-ADR-0036).
    let existing = lanes::all(&tickets);
    let ours: BTreeSet<String> = plan
        .lanes
        .iter()
        .filter_map(|l| l.applied.as_ref().map(|a| a.lane.clone()))
        .collect();
    for l in plan.lanes.iter().filter(|l| l.applied.is_none()) {
        let file = format!("{}:{}", plan.path, l.line);
        let theirs = existing.iter().filter(|e| !ours.contains(e.id()));
        for e in theirs {
            if e.name().eq_ignore_ascii_case(&l.name) {
                report.push(Diagnostic::error(
                    "lane.exists",
                    file.clone(),
                    format!(
                        "lane `{}` is {} already, made outside this plan; rename the plan's lane",
                        l.name,
                        e.id()
                    ),
                ));
            } else if !lanes::done(&super::children_of(&tickets, e.id()))
                && let Ok(mine) = lanes::normalized(store, &l.paths)
                && let Some(why) = lanes::overlap(&mine, &lanes::lane_paths(store, e))
            {
                report.push(Diagnostic::error(
                    lanes::OVERLAP,
                    file.clone(),
                    format!(
                        "lane {} would overlap lane `{}` ({}), which runs now: {why}",
                        l.id,
                        e.name(),
                        e.id()
                    ),
                ));
            }
        }
    }
    if report.count(crate::diagnostic::Severity::Error) > 0 {
        let n = report.count(crate::diagnostic::Severity::Error);
        return Ok(Outcome {
            report,
            human: format!(
                "plan {} was not applied: {n} problem(s); nothing was written",
                plan.path
            ),
            result: serde_json::Value::Null,
        });
    }

    let mut done: Vec<LaneApplied> = Vec::new();
    // Plan lane id -> (lane id, ticket id), as each is made.
    let mut made: BTreeMap<String, (String, String)> = BTreeMap::new();
    for l in &plan.lanes {
        if let Some(Applied {
            lane,
            ticket: Some(t),
        }) = &l.applied
        {
            made.insert(l.id.clone(), (lane.clone(), t.clone()));
        }
    }
    for n in order(&plan) {
        let l = &plan.lanes[n];
        let key = plan.key(l);
        let mut row = LaneApplied {
            id: l.id.clone(),
            name: l.name.clone(),
            lane: l.applied.as_ref().map(|a| a.lane.clone()),
            ticket: l.applied.as_ref().and_then(|a| a.ticket.clone()),
            created: l.applied.is_none(),
            items_added: Vec::new(),
            checks_added: Vec::new(),
        };
        if dry_run {
            match row
                .ticket
                .as_deref()
                .and_then(|id| tickets.iter().find(|t| t.id() == id))
            {
                Some(t) => {
                    let (items, checks, _) = missing(&plan, l, t);
                    row.items_added = items.iter().filter_map(|i| i.id.clone()).collect();
                    row.checks_added = checks.iter().map(|c| c.id.clone()).collect();
                }
                None => {
                    row.items_added = l.items.iter().filter_map(|i| i.id.clone()).collect();
                    row.checks_added = checks_for(&plan, l).iter().map(|c| c.id.clone()).collect();
                }
            }
            done.push(row);
            continue;
        }
        let lane_id = match &row.lane {
            Some(id) => id.clone(),
            None => {
                let after: Vec<String> = l
                    .after
                    .iter()
                    .filter_map(|a| made.get(a).map(|(lane, _)| lane.clone()))
                    .collect();
                let out = lanes::new_with(
                    store,
                    &l.name,
                    &l.paths,
                    l.for_who.as_deref(),
                    &after,
                    &l.reuse,
                    Some(&key),
                )?;
                if out.is_refused() {
                    return Ok(partial(out, &done));
                }
                out.result["id"].as_str().unwrap_or_default().to_owned()
            }
        };
        let ticket_id = match &row.ticket {
            Some(id) => id.clone(),
            None => {
                let args = CreateArgs {
                    title: l.title.clone(),
                    part_of: Some(lane_id.clone()),
                    scope: authoring::Scope {
                        plan: Some(key.clone()),
                        ..authoring::Scope::default()
                    },
                    force: true,
                    ..CreateArgs::default()
                };
                let out = super::create(store, &args)?;
                if out.is_refused() {
                    return Ok(partial(out, &done));
                }
                out.result["id"].as_str().unwrap_or_default().to_owned()
            }
        };
        made.insert(l.id.clone(), (lane_id.clone(), ticket_id.clone()));
        let (now, _) = store.load_all()?;
        let Some(t) = now.iter().find(|t| t.id() == ticket_id) else {
            return Err(RepoError::Message(format!(
                "plan.apply: {ticket_id} was made and cannot be read back"
            )));
        };
        let (items, checks) = {
            let (i, c, _) = missing(&plan, l, t);
            (i, c)
        };
        if !items.is_empty() || !checks.is_empty() {
            write_parts(store, &plan, l, t, &items, &checks, &made, &key)?;
        }
        row.lane = Some(lane_id);
        row.ticket = Some(ticket_id);
        row.items_added = items.iter().filter_map(|i| i.id.clone()).collect();
        row.checks_added = checks.iter().map(|c| c.id.clone()).collect();
        done.push(row);
    }
    // Byte-stable: plan order, never the order lanes were made in.
    done.sort_by_key(|r| plan.lane_index(&r.id));
    Ok(answer(&plan, &done, dry_run))
}

/// The refusal that stopped an apply, saying which lanes were already made.
fn partial(mut out: Outcome, done: &[LaneApplied]) -> Outcome {
    if !done.is_empty() {
        let made: Vec<String> = done
            .iter()
            .map(|r| format!("{} {}", r.name, r.lane.as_deref().unwrap_or("-")))
            .collect();
        out.human = format!(
            "{}\nalready applied: {}; `war plan lane apply` again adds the rest",
            out.human,
            made.join(", ")
        );
    }
    out
}

fn answer(plan: &Plan, done: &[LaneApplied], dry_run: bool) -> Outcome {
    let items: usize = plan.lanes.iter().map(|l| l.items.len()).sum();
    let mut lines = vec![format!(
        "plan {}: {} lane(s), {items} item(s), {} check(s){}",
        plan.path,
        plan.lanes.len(),
        plan.checks.len(),
        if dry_run {
            " (dry run: nothing written)"
        } else {
            ""
        }
    )];
    for r in done {
        let what = if r.items_added.is_empty() && r.checks_added.is_empty() {
            "applied, nothing new".to_owned()
        } else {
            format!(
                "+{} item(s) +{} check(s)",
                r.items_added.len(),
                r.checks_added.len()
            )
        };
        lines.push(format!(
            "lane {} {}  ticket {}  {what}",
            r.name,
            r.lane.as_deref().unwrap_or("(new)"),
            r.ticket.as_deref().unwrap_or("(new)"),
        ));
    }
    if !dry_run && let Some(first) = order(plan).first() {
        lines.push(format!(
            "next: war start --lane {}",
            plan.lanes[*first].name
        ));
    }
    Outcome::ok(
        lines.join("\n"),
        serde_json::json!({
            "schema": "oh.war/plan-apply/v1",
            "plan": plan.path,
            "dry_run": dry_run,
            "lanes": done,
        }),
    )
}

/// Write `items` and `checks` of plan lane `l` into its ticket `t`: each item
/// under its plan id where the next item goes, each check as a §12 record at
/// the end evaluating the lane's items it names. Journalled as `war plan add`
/// journals an item and a part.
#[allow(clippy::too_many_arguments)]
fn write_parts(
    store: &Store,
    plan: &Plan,
    l: &PlanLane,
    t: &Ticket,
    items: &[&PlanItem],
    checks: &[&PlanCheck],
    made: &BTreeMap<String, (String, String)>,
    key: &str,
) -> Result<(), RepoError> {
    let own: BTreeSet<&str> = l.items.iter().filter_map(|i| i.id.as_deref()).collect();
    let blocker = |a: &str| -> Blocker {
        if own.contains(a) {
            return Blocker::Item { item: a.to_owned() };
        }
        if let Some(o) = plan.lane_of_item(a)
            && let Some((_, ticket)) = made.get(&plan.lanes[o].id)
        {
            return Blocker::ItemOf {
                ticket: ticket.clone(),
                item: a.to_owned(),
            };
        }
        if let Some((lane, _)) = made.get(a) {
            return Blocker::Ticket {
                ticket: lane.clone(),
            };
        }
        Blocker::parse(a).unwrap_or(Blocker::Ticket {
            ticket: a.to_owned(),
        })
    };
    let rows: Vec<(String, String, Vec<Blocker>)> = items
        .iter()
        .filter_map(|i| {
            let id = i.id.clone()?;
            let after: Vec<Blocker> = i.after.iter().map(|a| blocker(a)).collect();
            Some((id, i.text.clone(), after))
        })
        .collect();
    let records: Vec<(String, &PlanCheck, Vec<String>)> = checks
        .iter()
        .map(|c| {
            let evaluates: Vec<String> = c
                .evaluates
                .iter()
                .filter(|e| own.contains(e.as_str()))
                .cloned()
                .collect();
            let mut r = format!("## {} · check — {}\n", c.id, c.title);
            r.push_str(&format!("run: {}\n", c.run.as_deref().unwrap_or_default()));
            for (k, v) in [
                ("on", &c.on),
                ("timeout", &c.timeout),
                ("gating", &c.gating),
            ] {
                if let Some(v) = v {
                    r.push_str(&format!("{k}: {v}\n"));
                }
            }
            r.push_str(&format!("evaluates {}\n", evaluates.join(", ")));
            (r, *c, evaluates)
        })
        .collect();
    let written = super::rewrite(&t.checklist_path, |text| {
        let mut next = text.to_owned();
        for (id, text, after) in &rows {
            next = super::format::append_item(&next, &Item::new(id, text, after.clone()).render());
        }
        if !records.is_empty() {
            next = next.trim_end().to_owned();
            next.push('\n');
            for (r, _, _) in &records {
                next.push('\n');
                next.push_str(r);
            }
        }
        Ok((next, ()))
    })?;
    if let Err(refusal) = written {
        return Err(RepoError::Message(refusal.human));
    }
    for (id, text, after) in &rows {
        let mut payload = serde_json::json!({"item": id, "text": text, "plan": key});
        if !after.is_empty() {
            payload["after"] =
                serde_json::json!(after.iter().map(ToString::to_string).collect::<Vec<_>>());
        }
        store.journal(t, event::ITEM_ADDED, &payload)?;
    }
    for (_, c, evaluates) in &records {
        store.journal(
            t,
            super::ladder::event::PART_ADDED,
            &serde_json::json!({
                "kind": "test",
                "name": c.id.strip_prefix("CHK-").unwrap_or(&c.id),
                "cmd": c.run,
                "evaluates": evaluates,
                "plan": key,
            }),
        )?;
    }
    Ok(())
}

// ---- war start -------------------------------------------------------------------

/// The pointer `war start --lane` gives a lane applied from a plan:
/// `plan: docs/plans/<name>.md:<line> (L-<name>)` (decision 7).
#[must_use]
pub fn pointer(t: &Ticket) -> Option<String> {
    let key = lanes::ext_of(t, PLAN_KEY)?;
    let (path, unit) = key.rsplit_once('#')?;
    let head = format!("## {unit} ");
    let line = crate::vfs::read(t.repository_root.join(path))
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|text| text.lines().position(|l| l.starts_with(&head)));
    Some(match line {
        Some(n) => format!("plan: {path}:{} ({unit})", n + 1),
        None => format!("plan: {path} ({unit})"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "---\nformat: openwarrant/1.0\nprofile: plan\n---\n# v1\n\nScope: docs/scope.md\n\n\
## L-api · lane — the api\npaths: src/api/**\nwar.for: claude\n\n- [ ] do a (i-101)\n- [ ] do b (i-102, after i-101)\n\n\
## L-db · lane — the db\npaths: src/db/**\ndepends_on L-api\n\n- [ ] do c (i-201, after i-102)\n\n\
## CHK-1 · check — a and b work\nrun: true\nevaluates i-101, i-102\n\n\
## CHK-2 · check — c works\nrun: cargo test -p db\nevaluates i-201\n";

    fn checked(text: &str) -> Plan {
        let mut plan = parse("docs/plans/v1.md", text.as_bytes());
        validate(&mut plan, &|_| false, &|p| Ok(p.to_vec()));
        plan
    }

    fn rules(plan: &Plan) -> Vec<String> {
        plan.problems.iter().map(|p| p.rule.clone()).collect()
    }

    #[test]
    fn the_profile_loads() {
        let profiles = Profiles::load([("plan.toml", PROFILE.as_bytes())]);
        assert!(profiles.invalid.is_empty(), "{:?}", profiles.invalid);
    }

    #[test]
    fn a_good_plan_reads_whole() {
        let plan = checked(GOOD);
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
        assert_eq!(plan.lanes.len(), 2);
        assert_eq!(plan.lanes[0].name, "api");
        assert_eq!(plan.lanes[0].for_who.as_deref(), Some("claude"));
        assert_eq!(plan.lanes[1].after, ["L-api"]);
        assert_eq!(plan.lanes[0].items[1].after, ["i-101"]);
        assert_eq!(plan.lanes[0].items[1].checks, ["CHK-1"]);
        assert_eq!(order(&plan), [0, 1]);
    }

    #[test]
    fn each_rule_refuses_its_plant() {
        let cases = [
            (
                GOOD.replace("run: cargo test -p db\n", ""),
                "plan.check-untested",
            ),
            (GOOD.replace("evaluates i-201\n", ""), "plan.check-unlinked"),
            (
                GOOD.replace("evaluates i-201\n", "evaluates i-999\n"),
                "plan.dangling",
            ),
            (
                GOOD.replace("evaluates i-201\n", "evaluates i-201, L-db\n"),
                "plan.check-target",
            ),
            (
                GOOD.replace(
                    "- [ ] do c (i-201, after i-102)\n",
                    "- [ ] do c (i-201, after i-102)\n- [ ] do d (i-202)\n",
                ),
                "plan.item-unchecked",
            ),
            (GOOD.replace("(i-101)", ""), "plan.item-id-missing"),
            (
                GOOD.replace("depends_on L-api\n", "")
                    .replace("src/db/**", "src/**"),
                "plan.lane-overlap",
            ),
            (
                GOOD.replace("depends_on L-api\n", "depends_on L-nope\n"),
                "plan.dangling",
            ),
            (
                GOOD.replace("paths: src/db/**\n", ""),
                "plan.lane-paths-missing",
            ),
            (
                GOOD.replace("war.for: claude\n", "war.for: claude\ndepends_on L-db\n"),
                "plan.cycle",
            ),
        ];
        for (text, rule) in cases {
            let plan = checked(&text);
            assert!(
                rules(&plan).iter().any(|r| r == rule),
                "{rule}: {:?}",
                plan.problems
            );
        }
    }

    #[test]
    fn lanes_in_sequence_may_share_paths() {
        let plan = checked(&GOOD.replace("src/db/**", "src/**"));
        assert!(plan.problems.is_empty(), "{:?}", plan.problems);
    }
}
