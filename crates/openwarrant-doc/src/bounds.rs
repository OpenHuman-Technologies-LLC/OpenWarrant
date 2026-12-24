// SPDX-License-Identifier: Apache-2.0
//! The bounds a user sets, and a change to them (owner decision, 2026-12-24).
//!
//! This tool picks no time limit: `[run]`, `[verify]` and `[limits]` in
//! `openwarrant.toml` are the user's own bounds on a run, a verifier and a
//! document's reach. An agent that edits one of them while it works has moved
//! the line it is measured by. `war done` does not refuse that, which needs no
//! signature unless the owner makes it a requirement; it records the change
//! as `ext.config.changed` on the closing event and says it in the reply, so
//! it is never silent. It changes no result.

use crate::git::Git;
use std::collections::BTreeSet;
use toml::{Table, Value};

/// The tables of `openwarrant.toml` that bound work.
pub const TABLES: [&str; 3] = ["run", "verify", "limits"];

/// The event field `war done` records a change under.
pub const FIELD: &str = "ext.config.changed";

/// At most this many characters of the summary are kept.
pub const CAP: usize = 200;

/// A change in a bound between the file at `base` and at `tree`, one line, or
/// None when no key of [`TABLES`] differs (or neither file reads).
pub fn changed(git: &Git, base: &str, tree: &str) -> Option<String> {
    let at = |rev: &str| -> Table {
        git.run(
            &["cat-file", "blob", &format!("{rev}:./openwarrant.toml")],
            None,
        )
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or_default()
    };
    summary(&at(base), &at(tree))
}

/// [`changed`] over two parsed files.
pub fn summary(before: &Table, after: &Table) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for name in TABLES {
        let pick = |t: &Table| t.get(name).and_then(Value::as_table).cloned();
        let (a, b) = (
            pick(before).unwrap_or_default(),
            pick(after).unwrap_or_default(),
        );
        let keys: BTreeSet<&String> = a.keys().chain(b.keys()).collect();
        for key in keys {
            let (x, y) = (a.get(key), b.get(key));
            if x == y {
                continue;
            }
            parts.push(format!("[{name}] {key} {}", how(x, y)));
        }
    }
    if parts.is_empty() {
        return None;
    }
    let mut text = String::new();
    for (i, p) in parts.iter().enumerate() {
        let more = parts.len() - i;
        let next = if text.is_empty() {
            p.clone()
        } else {
            format!("{text}; {p}")
        };
        if next.chars().count() > CAP && !text.is_empty() {
            text.push_str(&format!("; +{more} more"));
            return Some(text);
        }
        text = next;
    }
    Some(crate::verbs::cap(&text, CAP))
}

/// One key's change: `unset → 7200`, `5 → 10`, or for a list the items
/// added (`+"x"`) and removed (`−"y"`).
fn how(x: Option<&Value>, y: Option<&Value>) -> String {
    let none = Vec::new();
    let list = |v: Option<&Value>| match v {
        Some(Value::Array(a)) => Some(a.clone()),
        None => Some(none.clone()),
        Some(_) => None,
    };
    let lists = matches!(x, Some(Value::Array(_))) || matches!(y, Some(Value::Array(_)));
    if let (true, Some(a), Some(b)) = (lists, list(x), list(y)) {
        let (a, b) = (&a, &b);
        let gone = a.iter().filter(|v| !b.contains(v)).map(|v| format!("−{v}"));
        let new = b.iter().filter(|v| !a.contains(v)).map(|v| format!("+{v}"));
        let all: Vec<String> = gone.chain(new).collect();
        if !all.is_empty() {
            return all.join(" ");
        }
        return "reordered".to_owned();
    }
    let show = |v: Option<&Value>| v.map_or_else(|| "unset".to_owned(), ToString::to_string);
    format!("{} → {}", show(x), show(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> Table {
        s.parse().unwrap()
    }

    #[test]
    fn a_changed_bound_is_named_and_an_unchanged_one_is_not() {
        let base = t("[run]\nargv = [\"x\"]\n[limits]\ndeny = [\"a\", \"Cargo.lock\"]\n");
        let same = summary(&base, &base.clone());
        assert_eq!(same, None, "no change, no line");
        let after = t("[run]\nargv = [\"x\"]\ntimeout = 7200\n[limits]\ndeny = [\"a\"]\n");
        assert_eq!(
            summary(&base, &after).as_deref(),
            Some("[run] timeout unset → 7200; [limits] deny −\"Cargo.lock\"")
        );
        let other = t("[project]\nformat = 2\n");
        assert_eq!(
            summary(&other, &t("[project]\nformat = 3\n")),
            None,
            "only [run], [verify] and [limits] are bounds"
        );
        assert_eq!(
            summary(&t("[verify]\ntimeout = 5\n"), &t("[verify]\ntimeout = 9\n")).as_deref(),
            Some("[verify] timeout 5 → 9")
        );
    }

    #[test]
    fn the_summary_is_capped() {
        let wide: String = (0..40).map(|i| format!("k{i} = {i}\n")).collect();
        let s = summary(&t(""), &t(&format!("[run]\n{wide}"))).unwrap();
        assert!(s.chars().count() < CAP + 20, "{s}");
        assert!(s.contains("more"), "{s}");
    }
}
