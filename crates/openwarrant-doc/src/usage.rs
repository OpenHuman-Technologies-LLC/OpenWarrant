// SPDX-License-Identifier: Apache-2.0
//! The meter (§12.4): what a document has cost so far, as one line, and its
//! `budget`. Numbers come from a harness's own record or a verifier's reply,
//! never an estimate; with neither there is no line. Nothing here says what
//! to do about them: only `budget.hard = true` refuses, at `done`.

use crate::ask::duration_text;
use crate::lease::{self, Session};
use crate::record::Recorded;
use crate::verbs::Reply;
use crate::work::{Repo, unix};
use crate::{Doc, Refusal, number, refuse};
use std::fmt::Write as _;
use toml::Value;

/// What was spent: tokens (input, output and cache together), and dollars
/// where the source says.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spent {
    pub tokens: u64,
    pub cost_usd: Option<f64>,
}

/// Reads what a harness session spent since a time: harness, session id,
/// `YYYY-MM-DDTHH:MM:SSZ`. None: no record can be read.
pub type Reader = fn(&str, &str, &str) -> Option<Spent>;

/// How many tokens a harness session's context holds now (harness, session
/// id), from its last call; None when its record cannot say.
pub type Context = fn(&str, &str) -> Option<u64>;

/// The closing `war done`'s meter for the session (Argos 0.8 trial 5: one
/// session carried 7h20m and 800k tokens of context, and `war run` was never
/// used): a fact beside the lever, None when the context cannot be read.
pub fn context_line(repo: &Repo, me: &Session, next: &str) -> Option<String> {
    let n = (repo.context?)(me.harness, &me.id)?;
    Some(format!(
        "this session's context: {} tokens; `war run {next}` works it in a fresh session\n",
        count(n as f64)
    ))
}

/// A document's totals so far.
#[derive(Debug, Clone, PartialEq)]
pub struct Totals {
    /// None: nothing reported tokens.
    pub spent: Option<Spent>,
    /// Since it was first taken.
    pub minutes: u64,
    /// What `spent` leaves out, as the line says it; empty when nothing.
    pub missing: &'static str,
    /// The blind verifier's part of `spent`, apart (alpha.21: the verifier
    /// is a setting, and what it costs is counted, not assumed).
    pub verifier: Option<Spent>,
}

fn add(a: Option<Spent>, b: Spent) -> Option<Spent> {
    Some(match a {
        None => b,
        Some(a) => Spent {
            tokens: a.tokens + b.tokens,
            // A sum missing one part's cost is not the cost.
            cost_usd: a.cost_usd.zip(b.cost_usd).map(|(x, y)| x + y),
        },
    })
}

/// `tokens=N cost_usd=X` (§8.2).
fn parse(s: &str) -> Option<Spent> {
    let get = |k: &str| {
        s.split(' ')
            .find_map(|w| w.strip_prefix(k)?.strip_prefix('='))
    };
    Some(Spent {
        tokens: get("tokens")?.parse().ok()?,
        cost_usd: get("cost_usd").and_then(|c| c.parse().ok()),
    })
}

/// What the sessions that took `id` spent from their take on. None when one
/// cannot be read, or also holds other work: its usage is then not this
/// document's alone.
fn worker(repo: &Repo, id: &str, events: &[Recorded]) -> Option<Spent> {
    let read = repo.usage?;
    let mut seen: Vec<&str> = vec![];
    let mut sum = None;
    for e in events.iter().map(|r| &r.event) {
        let Some(by) = e.field("by").filter(|_| e.kind == "started") else {
            continue;
        };
        if seen.contains(&by) {
            continue;
        }
        seen.push(by);
        let (harness, session) = by.split_once(':')?;
        let s = Session {
            harness: lease::HARNESSES.into_iter().find(|h| *h == harness)?,
            id: session.to_owned(),
            pid: 0,
            start: 0,
            daemon: false,
        };
        if lease::held_by(&repo.git, &s).ok()?.iter().any(|x| x != id) {
            return None;
        }
        sum = add(sum, read(harness, session, e.field("at")?)?);
    }
    sum
}

/// The totals of `id` from its record; None before it is taken.
pub fn totals(repo: &Repo, id: &str, events: &[Recorded]) -> Option<Totals> {
    let first = events.iter().find(|r| r.event.kind == "started")?;
    let since = unix(first.event.field("at")?)?;
    let worker = worker(repo, id, events);
    let (mut verifier, mut verified) = (None, false);
    for e in events.iter().map(|r| &r.event) {
        if e.kind == "result" && e.field("by") == Some("verifier") {
            verified = true;
            if let Some(s) = e.field("usage").and_then(parse) {
                verifier = add(verifier, s);
            }
        }
    }
    let (spent, missing) = match (worker, verifier) {
        (Some(w), Some(v)) => (add(Some(w), v), ""),
        (Some(w), None) if verified => (Some(w), " (without the verifier)"),
        (Some(w), None) => (Some(w), ""),
        (None, v) => (v, " (verifier only)"),
    };
    Some(Totals {
        spent,
        minutes: lease::now().saturating_sub(since) / 60,
        missing,
        verifier,
    })
}

/// 950, 4.2k, 182k, 2.1M.
fn count(n: f64) -> String {
    let (v, unit) = match n {
        n if n < 1e3 => (n, ""),
        n if n < 999_500.0 => (n / 1e3, "k"),
        n => (n / 1e6, "M"),
    };
    let s = if v < 10.0 && !unit.is_empty() || unit == "M" {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    format!("{}{unit}", s.strip_suffix(".0").unwrap_or(&s))
}

fn mins(n: f64) -> String {
    match n as u64 {
        0 => "<1m".into(),
        m => duration_text(m * 60),
    }
}

/// One bound checked: its name, the bound, what was used, whether that is
/// all of it, and how both are shown.
type Bound = (
    &'static str,
    Option<f64>,
    Option<f64>,
    bool,
    fn(f64) -> String,
);

/// A header's `budget` (§12.4).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Budget {
    pub tokens: Option<f64>,
    pub cost_usd: Option<f64>,
    pub minutes: Option<f64>,
    pub hard: bool,
}

impl Budget {
    /// None when the header has none; refused when it is not one.
    pub fn of(doc: &Doc) -> Result<Option<Budget>, Refusal> {
        let Some(v) = doc.header.get("budget") else {
            return Ok(None);
        };
        let Some(t) = v.as_table() else {
            return refuse("header.budget", "budget must be a table");
        };
        let n = |k: &str| match t.get(k) {
            None => Ok(None),
            Some(v) => match number(v) {
                Some(n) if n > 0.0 => Ok(Some(n)),
                _ => refuse("header.budget", format!("budget.{k} = {v}: want a number")),
            },
        };
        let hard = match t.get("hard") {
            None => false,
            Some(Value::Boolean(b)) => *b,
            Some(v) => return refuse("header.budget", format!("budget.hard = {v}")),
        };
        Ok(Some(Budget {
            tokens: n("tokens")?,
            cost_usd: n("cost_usd")?,
            minutes: n("minutes")?,
            hard,
        }))
    }

    fn text(&self) -> String {
        let parts = [
            self.tokens.map(|n| format!("{} tokens", count(n))),
            self.cost_usd.map(|n| format!("${n:.2}")),
            self.minutes.map(mins),
        ];
        let parts: Vec<String> = parts.into_iter().flatten().collect();
        parts.join(", ")
    }

    /// At `done`, a hard budget's refusal: over it (exit 1), or a bound on
    /// what cannot be read here (UNKNOWN, exit 2). A soft one never refuses.
    pub fn refusal(&self, id: &str, t: Option<&Totals>) -> Option<Reply> {
        if !self.hard {
            return None;
        }
        let spent = t.and_then(|t| t.spent);
        let whole = t.is_some_and(|t| t.missing.is_empty());
        let mut unread = None;
        let checks: [Bound; 3] = [
            (
                "tokens",
                self.tokens,
                spent.map(|s| s.tokens as f64),
                whole,
                |n| format!("{} tokens", count(n)),
            ),
            (
                "cost",
                self.cost_usd,
                spent.and_then(|s| s.cost_usd),
                whole,
                |n| format!("${n:.2}"),
            ),
            (
                "minutes",
                self.minutes,
                t.map(|t| t.minutes as f64),
                true,
                mins,
            ),
        ];
        for (what, bound, used, whole, show) in checks {
            match (bound, used) {
                (Some(b), Some(u)) if u > b => {
                    let line = format!("budget.over: {id} used {} of a hard {}", show(u), show(b));
                    return Some(Reply::not(1, "budget.over", Some(id), line));
                }
                (Some(_), Some(_)) if whole => {}
                (Some(_), _) => unread = unread.or(Some(what)),
                (None, _) => {}
            }
        }
        unread.map(|what| {
            let line =
                format!("budget.unknown: {id} has a hard budget and its {what} cannot be read");
            Reply::not(2, "budget.unknown", Some(id), line)
        })
    }
}

/// `usage: 182k tokens, $0.41, 14m (budget 2M tokens)`; None when nothing
/// reported usage.
pub fn line(t: &Totals, budget: Option<&Budget>) -> Option<String> {
    let s = t.spent?;
    let mut l = format!("usage{}: {} tokens", t.missing, count(s.tokens as f64));
    if let Some(v) = t.verifier.filter(|v| v.tokens > 0 && t.missing.is_empty()) {
        let _ = write!(l, " (verifier {})", count(v.tokens as f64));
    }
    if let Some(c) = s.cost_usd {
        let _ = write!(l, ", ${c:.2}");
    }
    let _ = write!(l, ", {}", mins(t.minutes as f64));
    if let Some(b) = budget.map(Budget::text).filter(|b| !b.is_empty()) {
        let _ = write!(l, " (budget {b})");
    }
    Some(l)
}

/// The verifier's part, for the closing event's `ext.usage.verifier:` line
/// (§13): `tokens=N`, and `cost_usd=X` where it said.
pub fn verifier_value(t: &Totals) -> Option<String> {
    let v = t.verifier?;
    let mut s = format!("tokens={}", v.tokens);
    if let Some(c) = v.cost_usd {
        let _ = write!(s, " cost_usd={c:.4}");
    }
    Some(s)
}

/// The closing event's `usage:` value (§8.2).
pub fn event_value(t: &Totals) -> Option<String> {
    let s = t.spent?;
    let mut v = format!("tokens={}", s.tokens);
    if let Some(c) = s.cost_usd {
        let _ = write!(v, " cost_usd={c:.4}");
    }
    let _ = write!(v, " minutes={}{}", t.minutes, t.missing);
    Some(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(tokens: Option<u64>, cost: Option<f64>, missing: &'static str) -> Totals {
        Totals {
            spent: tokens.map(|tokens| Spent {
                tokens,
                cost_usd: cost,
            }),
            minutes: 14,
            missing,
            verifier: None,
        }
    }

    #[test]
    fn the_verifier_is_counted_apart_and_only_when_the_whole_is_known() {
        let mut whole = t(Some(182_000), None, "");
        whole.verifier = Some(Spent {
            tokens: 40_000,
            cost_usd: None,
        });
        assert_eq!(
            line(&whole, None).unwrap(),
            "usage: 182k tokens (verifier 40k), 14m"
        );
        assert_eq!(verifier_value(&whole).unwrap(), "tokens=40000");
        // The refusal: a part of an unknown whole is not shown as a part.
        let mut part = t(Some(40_000), None, " (verifier only)");
        part.verifier = whole.verifier;
        assert_eq!(
            line(&part, None).unwrap(),
            "usage (verifier only): 40k tokens, 14m"
        );
        assert_eq!(verifier_value(&t(Some(5), None, "")), None);
    }
    fn budget(h: &str) -> Budget {
        let d = Doc::parse(&format!("+++\nbudget = {h}\n+++\n")).unwrap();
        Budget::of(&d).unwrap().unwrap()
    }

    #[test]
    fn the_line_shows_what_is_known_and_nothing_when_nothing_is() {
        let all = t(Some(182_400), Some(0.412), "");
        assert_eq!(line(&all, None).unwrap(), "usage: 182k tokens, $0.41, 14m");
        let b = budget("{ tokens = 2e6, minutes = 60 }");
        assert_eq!(
            line(&all, Some(&b)).unwrap(),
            "usage: 182k tokens, $0.41, 14m (budget 2M tokens, 1h)"
        );
        let part = t(Some(950), None, " (verifier only)");
        assert_eq!(
            line(&part, None).unwrap(),
            "usage (verifier only): 950 tokens, 14m"
        );
        assert_eq!(line(&t(None, None, ""), Some(&b)), None);
        assert_eq!(event_value(&t(None, None, "")), None);
    }

    #[test]
    fn a_sum_missing_one_cost_has_no_cost() {
        let s = |tokens, cost_usd| Spent { tokens, cost_usd };
        assert_eq!(add(Some(s(1, Some(0.5))), s(2, None)), Some(s(3, None)));
        assert_eq!(parse("tokens=15 cost_usd=0.5"), Some(s(15, Some(0.5))));
        assert_eq!(parse("minutes=3"), None);
    }

    #[test]
    fn only_a_hard_budget_refuses_and_unread_is_unknown() {
        let over = t(Some(3_000_000), None, "");
        let soft = budget("{ tokens = 2e6 }");
        assert_eq!(soft.refusal("X-1", Some(&over)), None);
        let hard = budget("{ tokens = 2e6, hard = true }");
        let r = hard.refusal("X-1", Some(&over)).unwrap();
        assert_eq!((r.code, r.rule.as_deref()), (1, Some("budget.over")));
        assert_eq!(
            r.text,
            "budget.over: X-1 used 3M tokens of a hard 2M tokens\n"
        );
        assert_eq!(hard.refusal("X-1", Some(&t(Some(5), None, ""))), None);
        for unread in [t(None, None, ""), t(Some(5), None, " (verifier only)")] {
            let r = hard.refusal("X-1", Some(&unread)).unwrap();
            assert_eq!((r.code, r.rule.as_deref()), (2, Some("budget.unknown")));
        }
        // Time is always known.
        let m = |n| budget(&format!("{{ minutes = {n}, hard = true }}"));
        assert_eq!(m(20).refusal("X-1", Some(&t(None, None, ""))), None);
        assert_eq!(
            m(10).refusal("X-1", Some(&t(None, None, ""))).unwrap().code,
            1
        );
    }

    #[test]
    fn a_budget_that_is_not_one_is_refused() {
        for bad in [
            "5",
            "{ tokens = \"many\" }",
            "{ minutes = 0 }",
            "{ hard = 1 }",
        ] {
            let d = Doc::parse(&format!("+++\nbudget = {bad}\n+++\n")).unwrap();
            assert_eq!(Budget::of(&d).unwrap_err().code, "header.budget", "{bad}");
        }
    }
}
