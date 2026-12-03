// SPDX-License-Identifier: Apache-2.0
//! `war context <ADR>` for an ADR with amendments: what is in force, not the
//! amendment history (OW-ADR-0039).
//!
//! The default answer gives, in order: the lead, `## Current rule`, the
//! accepted amendments in force (newest first), the proposed ones (marked),
//! then the base text in force. Superseded, rejected and withdrawn
//! amendments, and base text an accepted amendment replaced, are listed as
//! `[S]` stubs only. `--history` gives every unit in date order;
//! `<ADR>#am-N` gives one amendment and what it supersedes.
//!
//! An ADR with no `## Amendment N` and no `## Current rule` is not answered
//! here: the record packet answers it as before.

use openwarrant_core::adr_amendments::{self as am, AdrDoc, Standing, Target};
use openwarrant_core::units::LEAD;

use super::units::{Candidate, UnitPacket, render};
use super::{Graph, Options, RULE_OVER_BUDGET, RULE_TARGET_UNKNOWN, Refusal, normalize_path};
use crate::corpus::Corpus;

/// The ADR `target` names, as `(alias, source path, fragment)`.
fn locate<'a>(graph: &'a Graph, target: &'a str) -> Option<(&'a str, &'a str, Option<&'a str>)> {
    let plain = target.trim();
    let plain = plain.strip_prefix("md:").unwrap_or(plain);
    let (base, frag) = match plain.split_once('#') {
        Some((b, f)) => (b, Some(f)),
        None => (plain, None),
    };
    let unit = graph
        .units
        .get(base)
        .filter(|u| u.kind == "adr")
        .or_else(|| {
            let path = normalize_path(base);
            graph
                .units
                .values()
                .find(|u| u.kind == "adr" && u.source == path)
        })?;
    Some((unit.id.as_str(), unit.source.as_str(), frag))
}

/// The answer for an ADR with amendments, or `None` for any other target
/// (and for a preset that edits or reads state).
pub fn answer(
    corpus: &Corpus,
    graph: &Graph,
    target: &str,
    opts: &Options,
) -> Option<Result<UnitPacket, Refusal>> {
    if opts.preset.editable || opts.preset.reads_state {
        return None;
    }
    let (alias, source, frag) = locate(graph, target)?;
    let text = crate::vfs::read_to_string(corpus.repo().root.join(source)).ok()?;
    let doc = am::parse(&text);
    if doc.amendments.is_empty() && doc.current_rule.is_none() {
        return None;
    }
    let view = View {
        alias,
        source,
        text: &text,
        doc: &doc,
    };
    let mut notes = Vec::new();
    let (kind, candidates, budget) = match frag {
        Some(f) => match view.one(f) {
            Ok(c) => ("unit", c, opts.budget),
            Err(r) => return Some(Err(r)),
        },
        None if opts.history => (
            "history",
            view.history(),
            opts.budget.filter(|_| opts.explicit_budget),
        ),
        None => {
            let c = view.current();
            let dead: Vec<String> = doc
                .amendments
                .iter()
                .filter_map(|a| {
                    let s = doc.standing_of_amendment(a.n)?;
                    s.is_dead().then(|| {
                        format!(
                            "am-{}{}",
                            a.n,
                            s.marker().replace(" [", " (").replace(']', ")")
                        )
                    })
                })
                .collect();
            if c.iter().any(|c| c.stub) {
                let shown = if dead.len() > 10 {
                    format!("{}, … {} more", dead[..10].join(", "), dead.len() - 10)
                } else {
                    dead.join(", ")
                };
                let what = if shown.is_empty() {
                    "superseded base text".to_owned()
                } else {
                    shown
                };
                notes.push(format!(
                    "not in force, by title only: {what}; `war context {alias} --history` gives everything"
                ));
            }
            ("adr", c, opts.budget)
        }
    };
    let packet = render(corpus, target.trim(), kind, candidates, budget, notes);
    if opts.strict && packet.units.iter().any(|u| u.text.is_none()) {
        return Some(Err(Refusal {
            rule: RULE_OVER_BUDGET,
            message: format!("{}: --strict, and {}", packet.target, packet.cut.join("; ")),
            needed: Some(packet.units.iter().map(|u| u.bytes).sum()),
        }));
    }
    Some(Ok(packet))
}

struct View<'a> {
    alias: &'a str,
    source: &'a str,
    text: &'a str,
    doc: &'a AdrDoc,
}

impl View<'_> {
    fn candidate(
        &self,
        id: String,
        title: String,
        line: usize,
        span: [usize; 2],
        stub: bool,
    ) -> Candidate {
        Candidate {
            id,
            title,
            source: self.source.to_owned(),
            line,
            span,
            text: self.text[span[0]..span[1]].to_owned(),
            stub,
        }
    }

    fn amendment(&self, a: &am::Amendment, stub: bool) -> Candidate {
        let marker = self
            .doc
            .standing_of_amendment(a.n)
            .map(|s| s.marker())
            .unwrap_or_default();
        self.candidate(
            format!("{}#am-{}", self.alias, a.n),
            format!("{}{marker}", a.title),
            a.line,
            a.span,
            stub,
        )
    }

    fn base(&self, u: &openwarrant_core::units::Unit, stub: bool) -> Candidate {
        let marker = self.doc.standing_of_base(&u.id).marker();
        self.candidate(
            format!("{}#{}", self.alias, u.id),
            format!("{}{marker}", u.title),
            u.line,
            [u.start, u.end],
            stub,
        )
    }

    fn rule(&self) -> Option<Candidate> {
        let r = self.doc.current_rule.as_ref()?;
        Some(self.candidate(
            format!("{}#current-rule", self.alias),
            "Current rule".to_owned(),
            r.line,
            r.span,
            false,
        ))
    }

    /// Amendments of standing `keep`, newest first.
    fn newest_first(&self, keep: impl Fn(&Standing) -> bool) -> Vec<Candidate> {
        let mut v: Vec<&am::Amendment> = self
            .doc
            .amendments
            .iter()
            .filter(|a| {
                self.doc
                    .standing_of_amendment(a.n)
                    .is_some_and(|s| keep(&s))
            })
            .collect();
        v.sort_by(|a, b| (&b.date, b.n).cmp(&(&a.date, a.n)));
        v.into_iter().map(|a| self.amendment(a, false)).collect()
    }

    /// The default: what is in force, then stubs for what is not.
    fn current(&self) -> Vec<Candidate> {
        let base: Vec<_> = self
            .doc
            .units
            .iter()
            .filter(|u| self.doc.is_base(u))
            .collect();
        let mut out = Vec::new();
        let lead = base.iter().find(|u| u.id == LEAD);
        if let Some(u) = lead {
            out.push(self.base(u, false));
        }
        out.extend(self.rule());
        out.extend(self.newest_first(|s| matches!(s, Standing::InForce { .. })));
        out.extend(self.newest_first(|s| *s == Standing::Proposed));
        for u in base.iter().filter(|u| u.id != LEAD) {
            if !self.doc.standing_of_base(&u.id).is_dead() {
                out.push(self.base(u, false));
            }
        }
        // The dead, in file order, as stubs.
        let mut dead: Vec<(usize, Candidate)> = Vec::new();
        for u in &base {
            if self.doc.standing_of_base(&u.id).is_dead() {
                dead.push((u.start, self.base(u, true)));
            }
        }
        for a in &self.doc.amendments {
            if self
                .doc
                .standing_of_amendment(a.n)
                .is_some_and(|s| s.is_dead())
            {
                dead.push((a.span[0], self.amendment(a, true)));
            }
        }
        dead.sort_by_key(|(at, _)| *at);
        out.extend(dead.into_iter().map(|(_, c)| c));
        out
    }

    /// `--history`: the base text and current rule in file order, then
    /// every amendment by date (number where dates tie or are missing).
    fn history(&self) -> Vec<Candidate> {
        let mut out: Vec<Candidate> = Vec::new();
        for u in self.doc.units.iter().filter(|u| self.doc.is_base(u)) {
            out.push(self.base(u, false));
        }
        out.extend(self.rule());
        let mut v: Vec<&am::Amendment> = self.doc.amendments.iter().collect();
        v.sort_by(|a, b| (&a.date, a.n).cmp(&(&b.date, b.n)));
        out.extend(v.into_iter().map(|a| self.amendment(a, false)));
        out
    }

    /// `#am-N`: the amendment, then what it supersedes, whole or in part.
    /// `#<slug>`: that unit alone.
    fn one(&self, frag: &str) -> Result<Vec<Candidate>, Refusal> {
        if let Some(n) = frag.strip_prefix("am-").and_then(|n| n.parse::<u32>().ok()) {
            let Some(a) = self.doc.amendment(n) else {
                let ns = self.doc.amendments.iter().map(|a| a.n);
                let (lo, hi) = (ns.clone().min().unwrap_or(0), ns.max().unwrap_or(0));
                return Err(Refusal {
                    rule: RULE_TARGET_UNKNOWN,
                    message: format!("{} has no am-{n}; it has am-{lo} to am-{hi}", self.alias),
                    needed: None,
                });
            };
            let mut out = vec![self.amendment(a, false)];
            for t in a.supersedes.iter().chain(&a.partly_supersedes) {
                match t {
                    Target::Am(m) => {
                        if let Some(b) = self.doc.amendment(*m) {
                            out.push(self.amendment(b, false));
                        }
                    }
                    Target::Base | Target::BaseSection(_) => {
                        for u in self.doc.units.iter().filter(|u| self.doc.is_base(u)) {
                            let named = match t {
                                Target::BaseSection(s) => *s == u.id,
                                _ => u.id != LEAD && u.id != "status",
                            };
                            if named {
                                out.push(self.base(u, false));
                            }
                        }
                    }
                }
            }
            return Ok(out);
        }
        if frag == "current-rule"
            && let Some(r) = self.rule()
        {
            return Ok(vec![r]);
        }
        if let Some(u) = self.doc.units.iter().find(|u| u.id == frag) {
            return Ok(vec![self.base(u, false)]);
        }
        Err(Refusal {
            rule: RULE_TARGET_UNKNOWN,
            message: format!(
                "{} has no unit `{frag}`; ask for am-N, current-rule or a section slug",
                self.alias
            ),
            needed: None,
        })
    }
}
