// SPDX-License-Identifier: Apache-2.0
//! ADR amendments as records, in the ADR's own file (OW-ADR-0039).
//!
//! A long-lived ADR grows by `## Amendment N (...)` sections. Each may open
//! with record lines, Format 1.0 style, before its first blank line:
//!
//! ```markdown
//! ## Amendment 15 (accepted 2026-11-12) — v3 may follow Box3D
//! status: accepted
//! date: 2026-11-12
//! supersedes am-2
//! partly_supersedes am-7, base#decision
//! ```
//!
//! `status` is `proposed | accepted | rejected | withdrawn`. A target is
//! `am-N`, `base` (the base text, its lead and Status aside) or
//! `base#<slug>` (one base section). A `## Current rule` section states the
//! decision as it stands, with `built_from am-1, am-3, …`.
//!
//! Where a section has no record lines, its status, date and supersedes are
//! drafted from its heading ("accepted 2026-11-07", "supersedes amendment
//! 2"), the same drafting `war admin migrate adr-amendments` writes down.
//!
//! Pure: a parse over text.

use std::collections::BTreeSet;

use crate::units::{self, LEAD};

/// An amendment's status.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AmStatus {
    Proposed,
    Accepted,
    Rejected,
    Withdrawn,
}

impl AmStatus {
    pub const ALL: [Self; 4] = [
        Self::Proposed,
        Self::Accepted,
        Self::Rejected,
        Self::Withdrawn,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Proposed => "proposed",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Withdrawn => "withdrawn",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }
}

/// What a supersedes relation names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// The base text, its lead and Status aside.
    Base,
    /// One base section, by slug.
    BaseSection(String),
    Am(u32),
}

impl Target {
    fn parse(s: &str) -> Option<Self> {
        let s = s.trim().trim_matches('`');
        if s == "base" {
            return Some(Self::Base);
        }
        if let Some(slug) = s.strip_prefix("base#") {
            return (!slug.is_empty()).then(|| Self::BaseSection(slug.to_owned()));
        }
        s.strip_prefix("am-")?.parse().ok().map(Self::Am)
    }

    #[must_use]
    pub fn show(&self) -> String {
        match self {
            Self::Base => "base".to_owned(),
            Self::BaseSection(s) => format!("base#{s}"),
            Self::Am(n) => format!("am-{n}"),
        }
    }
}

/// One `## Amendment N` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Amendment {
    pub n: u32,
    pub title: String,
    pub line: usize,
    /// `[start, end)` of the section in the file.
    pub span: [usize; 2],
    /// The status word its heading carries, if any.
    pub heading_status: Option<AmStatus>,
    /// Whether it has record lines; else the fields below are drafted from
    /// its heading.
    pub recorded: bool,
    /// The record's status (a recorded section without one is `None`).
    pub status: Option<AmStatus>,
    pub date: Option<String>,
    pub supersedes: Vec<Target>,
    pub partly_supersedes: Vec<Target>,
    /// Targets its record lines name that do not parse.
    pub bad_targets: Vec<String>,
}

impl Amendment {
    /// Its status as read: the record's, else its heading's, else proposed.
    #[must_use]
    pub fn effective(&self) -> AmStatus {
        self.status
            .or(self.heading_status)
            .unwrap_or(AmStatus::Proposed)
    }
}

/// The `## Current rule` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentRule {
    pub line: usize,
    pub span: [usize; 2],
    pub built_from: Vec<u32>,
}

/// An ADR read as base sections, amendments and its current rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdrDoc {
    /// Every lead and `##` unit, in file order.
    pub units: Vec<units::Unit>,
    pub amendments: Vec<Amendment>,
    pub current_rule: Option<CurrentRule>,
}

/// What an amendment heading says of its number.
enum Numbered {
    /// `Amendment N…`.
    Is(u32),
    /// `Amendment`, `Amendment (2026-12-02)`, `Amendment 2026-12-02: …`,
    /// `Amendment: …`: an amendment with no number of its own.
    Unnumbered,
    /// Not an amendment heading.
    No,
}

/// `N` of a heading `Amendment N…`. A date is not a number: a heading whose
/// digits open a date (`2026-12-02`) is unnumbered.
fn amendment_number(title: &str) -> Numbered {
    let Some(rest) = title.strip_prefix("Amendment") else {
        return Numbered::No;
    };
    if !(rest.is_empty() || rest.starts_with([' ', ':', '(', '\u{2014}'])) {
        return Numbered::No;
    }
    let digits: String = rest
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    let after = rest.trim_start()[digits.len()..].chars();
    let date = digits.len() == 4 && {
        let mut a = after;
        a.next() == Some('-') && a.next().is_some_and(|c| c.is_ascii_digit())
    };
    match digits.parse() {
        Ok(n) if !date && rest.starts_with(' ') => Numbered::Is(n),
        _ => Numbered::Unnumbered,
    }
}

/// The words of `s`, lowercase.
fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric() && c != '-')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// The part of an amendment heading that says its state: the first
/// parenthesis after `Amendment N`, else the whole heading.
fn heading_state(title: &str) -> &str {
    if let Some(open) = title.find('(')
        && let Some(len) = title[open..].find(')')
    {
        return &title[open + 1..open + len];
    }
    title
}

fn heading_status(title: &str) -> Option<AmStatus> {
    words(heading_state(title))
        .iter()
        .find_map(|w| AmStatus::parse(w))
}

fn first_date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    (0..b.len().saturating_sub(9)).find_map(|i| {
        let w = &b[i..i + 10];
        let shape = w.iter().enumerate().all(|(j, c)| {
            if j == 4 || j == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        });
        let bounded = i == 0 || !b[i - 1].is_ascii_alphanumeric();
        (shape && bounded).then(|| s[i..i + 10].to_owned())
    })
}

/// `amendment N` / `amendments N and M` after `phrase` in `s`, lowercase.
fn numbers_after(s: &str, phrase: &str) -> Vec<u32> {
    let lower = s.to_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find(phrase) {
        let rest = &lower[from + at + phrase.len()..];
        let rest = rest.trim_start();
        if let Some(r) = rest
            .strip_prefix("amendments")
            .or_else(|| rest.strip_prefix("amendment"))
        {
            for w in r.split([',', ' ', ';']) {
                let w = w.trim().trim_end_matches(['.', ')', ':']);
                if w.is_empty() || w == "and" {
                    continue;
                }
                match w.parse() {
                    Ok(n) => out.push(n),
                    Err(_) => break,
                }
            }
        }
        from += at + phrase.len();
    }
    out
}

/// The record lines at the head of a section's body, as `(key, value)`.
/// `None` when its first paragraph does not open with one.
fn record_lines(body: &str) -> Option<Vec<(String, String)>> {
    const FIELDS: [&str; 3] = ["status:", "date:", "accepted_by:"];
    const RELATIONS: [&str; 3] = ["supersedes ", "partly_supersedes ", "built_from "];
    let mut out = Vec::new();
    for line in body.lines().skip_while(|l| l.trim().is_empty()) {
        if line.trim().is_empty() {
            break;
        }
        if let Some(f) = FIELDS.iter().find(|f| line.starts_with(**f)) {
            out.push((
                f.trim_end_matches(':').to_owned(),
                line[f.len()..].trim().to_owned(),
            ));
        } else if let Some(r) = RELATIONS.iter().find(|r| line.starts_with(**r)) {
            out.push((r.trim().to_owned(), line[r.len()..].trim().to_owned()));
        } else {
            break;
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The body of a section: past its heading line.
fn body_of(text: &str, span: [usize; 2]) -> &str {
    let s = &text[span[0]..span[1]];
    s.split_once('\n').map_or("", |(_, b)| b)
}

fn targets(value: &str, bad: &mut Vec<String>) -> Vec<Target> {
    value
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .filter_map(|t| {
            let p = Target::parse(t);
            if p.is_none() {
                bad.push(t.to_owned());
            }
            p
        })
        .collect()
}

/// Read `text` (an ADR atom) as base sections, amendments and current rule.
#[must_use]
pub fn parse(text: &str) -> AdrDoc {
    let units: Vec<units::Unit> = units::scan(text)
        .into_iter()
        .filter(|u| u.level <= 2)
        .collect();
    let mut amendments = Vec::new();
    let mut current_rule = None;
    let mut next = 1;
    for u in &units {
        let span = [u.start, u.end];
        if u.level == 2 && u.title.trim().eq_ignore_ascii_case("current rule") {
            let built_from = record_lines(body_of(text, span))
                .unwrap_or_default()
                .into_iter()
                .filter(|(k, _)| k == "built_from")
                .flat_map(|(_, v)| {
                    v.split(',')
                        .filter_map(|t| match Target::parse(t) {
                            Some(Target::Am(n)) => Some(n),
                            _ => None,
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            current_rule = Some(CurrentRule {
                line: u.line,
                span,
                built_from,
            });
            continue;
        }
        if u.level != 2 {
            continue;
        }
        // An unnumbered amendment takes the next number after the one before
        // it, so it can be named (`am-3`) and superseded like any other.
        let n = match amendment_number(&u.title) {
            Numbered::Is(n) => n,
            Numbered::Unnumbered => next,
            Numbered::No => continue,
        };
        next = n + 1;
        let heading_status = heading_status(&u.title);
        let mut am = Amendment {
            n,
            title: u.title.clone(),
            line: u.line,
            span,
            heading_status,
            recorded: false,
            status: None,
            date: None,
            supersedes: Vec::new(),
            partly_supersedes: Vec::new(),
            bad_targets: Vec::new(),
        };
        if let Some(lines) = record_lines(body_of(text, span)) {
            am.recorded = true;
            for (k, v) in lines {
                match k.as_str() {
                    "status" => am.status = AmStatus::parse(v.trim()),
                    "date" => am.date = Some(v),
                    "supersedes" => {
                        let t = targets(&v, &mut am.bad_targets);
                        am.supersedes.extend(t);
                    }
                    "partly_supersedes" => {
                        let t = targets(&v, &mut am.bad_targets);
                        am.partly_supersedes.extend(t);
                    }
                    _ => {}
                }
            }
        } else {
            let d = draft_of(&u.title);
            am.date = d.date;
            am.supersedes = d.supersedes;
            am.partly_supersedes = d.partly_supersedes;
        }
        amendments.push(am);
    }
    // "Superseded by amendment N" in a heading drafts `supersedes` on N.
    for i in 0..amendments.len() {
        if amendments[i].recorded {
            continue;
        }
        let by = numbers_after(&amendments[i].title, "superseded by");
        let n = amendments[i].n;
        for m in by {
            if let Some(other) = amendments.iter_mut().find(|a| a.n == m && !a.recorded)
                && !other.supersedes.contains(&Target::Am(n))
            {
                other.supersedes.push(Target::Am(n));
            }
        }
    }
    AdrDoc {
        units,
        amendments,
        current_rule,
    }
}

/// What a heading alone says.
struct Drafted {
    date: Option<String>,
    supersedes: Vec<Target>,
    partly_supersedes: Vec<Target>,
}

fn draft_of(title: &str) -> Drafted {
    let partly: Vec<u32> = numbers_after(title, "partly supersedes")
        .into_iter()
        .chain(numbers_after(title, "partially supersedes"))
        .collect();
    let mut whole = numbers_after(title, "supersedes");
    whole.retain(|n| !partly.contains(n));
    Drafted {
        date: first_date(heading_state(title)).or_else(|| first_date(title)),
        supersedes: whole.into_iter().map(Target::Am).collect(),
        partly_supersedes: partly.into_iter().map(Target::Am).collect(),
    }
}

/// How one unit of an ADR stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// In force; `partly` names amendments that replace part of it.
    InForce {
        partly: Vec<u32>,
    },
    /// Proposed, not yet decided.
    Proposed,
    /// Replaced whole by an accepted amendment.
    SupersededBy(u32),
    Rejected,
    Withdrawn,
}

impl Standing {
    /// Whether it is given only as a stub by default.
    #[must_use]
    pub const fn is_dead(&self) -> bool {
        matches!(
            self,
            Self::SupersededBy(_) | Self::Rejected | Self::Withdrawn
        )
    }

    /// The marker the context view puts after its title; empty when in
    /// force and whole.
    #[must_use]
    pub fn marker(&self) -> String {
        match self {
            Self::InForce { partly } if partly.is_empty() => String::new(),
            Self::InForce { partly } => format!(
                " [partly superseded by {}]",
                partly
                    .iter()
                    .map(|n| format!("am-{n}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Self::Proposed => " [proposed]".to_owned(),
            Self::SupersededBy(n) => format!(" [superseded by am-{n}]"),
            Self::Rejected => " [rejected]".to_owned(),
            Self::Withdrawn => " [withdrawn]".to_owned(),
        }
    }
}

impl AdrDoc {
    #[must_use]
    pub fn amendment(&self, n: u32) -> Option<&Amendment> {
        self.amendments.iter().find(|a| a.n == n)
    }

    /// Accepted amendments, in force or not.
    fn accepted(&self) -> impl Iterator<Item = &Amendment> {
        self.amendments
            .iter()
            .filter(|a| a.effective() == AmStatus::Accepted)
    }

    /// Whether `target` names the unit `slug` of the base text.
    fn names_base(target: &Target, slug: &str) -> bool {
        match target {
            Target::Base => slug != LEAD && slug != "status",
            Target::BaseSection(s) => s == slug,
            Target::Am(_) => false,
        }
    }

    /// Whether `u` is a base unit: neither an amendment nor the current rule.
    #[must_use]
    pub fn is_base(&self, u: &units::Unit) -> bool {
        !self.amendments.iter().any(|a| a.span[0] == u.start)
            && self
                .current_rule
                .as_ref()
                .is_none_or(|c| c.span[0] != u.start)
    }

    /// How the amendment `n` stands: its own status, then whether an
    /// accepted amendment supersedes it.
    #[must_use]
    pub fn standing_of_amendment(&self, n: u32) -> Option<Standing> {
        let a = self.amendment(n)?;
        Some(match a.effective() {
            AmStatus::Rejected => Standing::Rejected,
            AmStatus::Withdrawn => Standing::Withdrawn,
            s => {
                let whole = |by: &&Amendment| by.supersedes.contains(&Target::Am(n));
                let part = |by: &&Amendment| by.partly_supersedes.contains(&Target::Am(n));
                if let Some(by) = self.accepted().find(whole) {
                    Standing::SupersededBy(by.n)
                } else if s == AmStatus::Proposed {
                    Standing::Proposed
                } else {
                    Standing::InForce {
                        partly: self.accepted().filter(part).map(|a| a.n).collect(),
                    }
                }
            }
        })
    }

    /// How the base unit `slug` stands.
    #[must_use]
    pub fn standing_of_base(&self, slug: &str) -> Standing {
        if let Some(by) = self
            .accepted()
            .find(|a| a.supersedes.iter().any(|t| Self::names_base(t, slug)))
        {
            return Standing::SupersededBy(by.n);
        }
        Standing::InForce {
            partly: self
                .accepted()
                .filter(|a| {
                    a.partly_supersedes
                        .iter()
                        .any(|t| Self::names_base(t, slug))
                })
                .map(|a| a.n)
                .collect(),
        }
    }

    /// The bytes of what is not dead: the current rule, the amendments in
    /// force or proposed, and the base text not superseded.
    #[must_use]
    pub fn in_force_bytes(&self) -> usize {
        let mut total = self
            .current_rule
            .as_ref()
            .map_or(0, |c| c.span[1] - c.span[0]);
        for a in &self.amendments {
            if self
                .standing_of_amendment(a.n)
                .is_some_and(|s| !s.is_dead())
            {
                total += a.span[1] - a.span[0];
            }
        }
        for u in self.units.iter().filter(|u| self.is_base(u)) {
            if !self.standing_of_base(&u.id).is_dead() {
                total += u.end - u.start;
            }
        }
        total
    }
}

/// The check rules.
pub const RULE_STALE: &str = "adr.current-rule-stale";
pub const RULE_INCONSISTENT: &str = "adr.amendment-status-inconsistent";
pub const RULE_OVERSIZE: &str = "adr.oversize";

/// One finding: `(rule, message)`. [`RULE_OVERSIZE`] is a warning; the
/// others are errors.
pub type Finding = (&'static str, String);

/// The amendment checks over one ADR's text. Silent on an ADR without
/// amendments or a current rule.
#[must_use]
pub fn check(text: &str, budget: usize) -> Vec<Finding> {
    let doc = parse(text);
    if doc.amendments.is_empty() && doc.current_rule.is_none() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let known: BTreeSet<u32> = doc.amendments.iter().map(|a| a.n).collect();
    for a in &doc.amendments {
        if !a.recorded {
            continue;
        }
        let n = a.n;
        match (a.heading_status, a.status) {
            (Some(h), Some(r)) if h != r => out.push((
                RULE_INCONSISTENT,
                format!(
                    "am-{n}: its heading says {}, its record says {}; make them agree",
                    h.as_str(),
                    r.as_str()
                ),
            )),
            (_, None) => out.push((
                RULE_INCONSISTENT,
                format!(
                    "am-{n}: record lines without `status: proposed|accepted|rejected|withdrawn`"
                ),
            )),
            _ => {}
        }
        for t in a.supersedes.iter().chain(&a.partly_supersedes) {
            if let Target::Am(m) = t
                && !known.contains(m)
            {
                out.push((
                    RULE_INCONSISTENT,
                    format!("am-{n} supersedes am-{m}, which is no amendment here"),
                ));
            }
        }
        for t in &a.bad_targets {
            out.push((
                RULE_INCONSISTENT,
                format!("am-{n}: `{t}` is no target (am-N, base or base#<slug>)"),
            ));
        }
    }
    if let Some(rule) = &doc.current_rule {
        let missing: Vec<String> = doc
            .amendments
            .iter()
            .filter(|a| {
                matches!(
                    doc.standing_of_amendment(a.n),
                    Some(Standing::InForce { .. })
                ) && !rule.built_from.contains(&a.n)
            })
            .map(|a| format!("am-{}", a.n))
            .collect();
        if !missing.is_empty() {
            out.push((
                RULE_STALE,
                format!(
                    "accepted {} not in the current rule's built_from; update `## Current rule`",
                    missing.join(", ")
                ),
            ));
        }
    }
    let bytes = doc.in_force_bytes();
    if bytes > budget {
        out.push((
            RULE_OVERSIZE,
            format!(
                "{bytes} bytes in force, over the {budget}-byte context budget; consolidate into `## Current rule`"
            ),
        ));
    }
    out
}

/// `text` with drafted record lines under each amendment heading that has
/// none, and a stub `## Current rule` when there is none: what `war admin
/// migrate adr-amendments` writes for review. `None` when nothing changes.
#[must_use]
pub fn annotate(text: &str) -> Option<String> {
    let doc = parse(text);
    if doc.amendments.is_empty() {
        return None;
    }
    // Insertions, by offset: after each unrecorded heading line.
    let mut inserts: Vec<(usize, String)> = Vec::new();
    for a in doc.amendments.iter().filter(|a| !a.recorded) {
        let heading_end = text[a.span[0]..a.span[1]]
            .find('\n')
            .map_or(a.span[1], |i| a.span[0] + i + 1);
        let mut lines = format!(
            "status: {}\n",
            a.heading_status.unwrap_or(AmStatus::Proposed).as_str()
        );
        if let Some(d) = &a.date {
            lines.push_str(&format!("date: {d}\n"));
        }
        let list = |ts: &[Target]| ts.iter().map(Target::show).collect::<Vec<_>>().join(", ");
        if !a.supersedes.is_empty() {
            lines.push_str(&format!("supersedes {}\n", list(&a.supersedes)));
        }
        if !a.partly_supersedes.is_empty() {
            lines.push_str(&format!(
                "partly_supersedes {}\n",
                list(&a.partly_supersedes)
            ));
        }
        // A blank line after the heading would end the record before it
        // began; the record sits directly under the heading.
        inserts.push((heading_end, lines));
    }
    if doc.current_rule.is_none() {
        let in_force: Vec<String> = doc
            .amendments
            .iter()
            .filter(|a| {
                matches!(
                    doc.standing_of_amendment(a.n),
                    Some(Standing::InForce { .. })
                )
            })
            .map(|a| format!("am-{}", a.n))
            .collect();
        let at = doc.amendments.first().map_or(text.len(), |a| a.span[0]);
        let mut stub = String::from("## Current rule\n");
        if !in_force.is_empty() {
            stub.push_str(&format!("built_from {}\n", in_force.join(", ")));
        }
        stub.push_str(
            "\nTODO: state the decision as it stands today, from the base text and the amendments above.\n\n",
        );
        inserts.push((at, stub));
    }
    if inserts.is_empty() {
        return None;
    }
    inserts.sort_by_key(|(at, _)| *at);
    let mut out = String::with_capacity(text.len() + 64 * inserts.len());
    let mut from = 0;
    for (at, s) in inserts {
        out.push_str(&text[from..at]);
        out.push_str(&s);
        from = at;
    }
    out.push_str(&text[from..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADR: &str = "---\nlocal_alias: X-ADR-0001\n---\n\n# ADR 1 — t\n\n## Status\n\nAccepted.\n\n## Decision (proposed)\n\nOld rule.\n\n## Amendment 1 (accepted 2026-10-01): one\n\nFirst.\n\n## Amendment 2 (accepted 2026-10-02; superseded by amendment 3): two\n\nSecond.\n\n## Amendment 3 (accepted 2026-10-03) — three; supersedes amendment 2, partly supersedes amendment 1\n\nThird.\n\n## Amendment 4 (proposed 2026-10-04) — four\n\nFourth.\n";

    #[test]
    fn a_date_is_not_an_amendment_number() {
        let t = "# A\n\n## Amendment 2026-12-02: one\n\nx\n\n## Amendment (2026-12-03)\n\ny\n\n## Amendment 7 (accepted)\n\nz\n\n## Amendment: next\n\nw\n";
        let ns: Vec<u32> = parse(t).amendments.iter().map(|a| a.n).collect();
        assert_eq!(ns, [1, 2, 7, 8]);
    }

    #[test]
    fn headings_draft_status_date_and_supersedes() {
        let d = parse(ADR);
        assert_eq!(d.amendments.len(), 4);
        let a3 = d.amendment(3).unwrap();
        assert_eq!(a3.supersedes, vec![Target::Am(2)]);
        assert_eq!(a3.partly_supersedes, vec![Target::Am(1)]);
        assert_eq!(a3.date.as_deref(), Some("2026-10-03"));
        assert_eq!(d.standing_of_amendment(2), Some(Standing::SupersededBy(3)));
        assert_eq!(
            d.standing_of_amendment(1),
            Some(Standing::InForce { partly: vec![3] })
        );
        assert_eq!(d.standing_of_amendment(4), Some(Standing::Proposed));
        // An unannotated ADR has no record to contradict its headings.
        assert!(check(ADR, 16_000).is_empty());
    }

    #[test]
    fn annotate_then_parse_is_the_same_reading_and_checks_clean() {
        let out = annotate(ADR).unwrap();
        assert!(out.contains("## Amendment 3 (accepted 2026-10-03) — three; supersedes amendment 2, partly supersedes amendment 1\nstatus: accepted\ndate: 2026-10-03\nsupersedes am-2\npartly_supersedes am-1\n\nThird."));
        assert!(out.contains("## Current rule\nbuilt_from am-1, am-3\n"));
        let d = parse(&out);
        assert!(d.amendments.iter().all(|a| a.recorded));
        assert_eq!(d.standing_of_amendment(2), Some(Standing::SupersededBy(3)));
        assert_eq!(check(&out, 16_000), Vec::<Finding>::new());
        // Annotating twice changes nothing more.
        assert_eq!(annotate(&out), None);
    }

    #[test]
    fn each_check_fires_on_its_plant() {
        let clean = annotate(ADR).unwrap();
        // Heading says proposed, record says accepted.
        let bad = clean.replacen(
            "## Amendment 4 (proposed 2026-10-04) — four\nstatus: proposed",
            "## Amendment 4 (proposed 2026-10-04) — four\nstatus: accepted",
            1,
        );
        let f = check(&bad, 16_000);
        assert!(
            f.iter()
                .any(|(r, m)| *r == RULE_INCONSISTENT && m.contains("am-4")),
            "{f:?}"
        );
        // am-4 is now accepted and in force but not in built_from.
        assert!(
            f.iter()
                .any(|(r, m)| *r == RULE_STALE && m.contains("am-4")),
            "{f:?}"
        );
        // Oversize: a budget smaller than the text in force.
        let f = check(&clean, 50);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].0, RULE_OVERSIZE);
        // An unknown target.
        let bad = clean.replacen("supersedes am-2", "supersedes am-9", 1);
        assert!(
            check(&bad, 16_000)
                .iter()
                .any(|(r, m)| *r == RULE_INCONSISTENT && m.contains("am-9"))
        );
    }

    #[test]
    fn base_supersession_spares_lead_and_status() {
        let t = "# A\n\n## Status\n\nx\n\n## Decision\n\nold\n\n## Amendment 1 (accepted)\nstatus: accepted\nsupersedes base\n\nnew\n";
        let d = parse(t);
        assert_eq!(d.standing_of_base("decision"), Standing::SupersededBy(1));
        assert_eq!(
            d.standing_of_base("status"),
            Standing::InForce { partly: vec![] }
        );
        assert_eq!(
            d.standing_of_base(LEAD),
            Standing::InForce { partly: vec![] }
        );
    }
}
