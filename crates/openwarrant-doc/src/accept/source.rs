// SPDX-License-Identifier: Apache-2.0
//! Where the acceptance ledgers' requirements come from (alpha.22): the
//! ledgers `openwarrant.toml` configures, and the numbered list each reads.
//!
//! - `[accept]` is one ledger, as in alpha.21. `[[accept]]` is one ledger per
//!   entry (one per spec area, `spec/<area>.md`), each with its own `from`,
//!   `prefix` and `branch`: its own id, derived from its `from`, its own chain
//!   and its own requirements `<prefix>-<n>`. The first entry's id is the one
//!   `[accept]` gives the same `from`, so a table turned into an array keeps
//!   its record.
//! - Two entries reading the same list (`accept.from-twice`), or numbering
//!   with the same prefix (`accept.prefix-twice`, `AC` when none is named),
//!   are refused by name: a requirement id names one ledger.

use crate::Refusal;
use std::collections::{BTreeSet, HashSet};
use toml::{Table, Value};

/// One ledger's entry: `[accept]`, or one `[[accept]]` table.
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

impl Config {
    /// `from` as the record names it.
    pub fn source(&self) -> String {
        match &self.heading {
            Some(h) => format!("{}#{h}", self.path),
            None => self.path.clone(),
        }
    }

    /// How a reply names it: `acceptance` when it is the only ledger, else
    /// with its prefix and its source.
    pub(super) fn name(&self, several: bool) -> String {
        if several {
            format!("acceptance {} ({})", self.prefix, self.source())
        } else {
            "acceptance".into()
        }
    }
}

/// Every ledger configured, in its order: None when there is no `[accept]`;
/// a refusal naming the fault when an entry is unusable or two collide.
pub fn configs(t: &Table) -> Option<Result<Vec<Config>, Refusal>> {
    let entries = entries(t)?;
    if entries.is_empty() {
        return Some(Err(Refusal::new(
            "accept.config",
            "[[accept]] has no entry",
        )));
    }
    let mut out: Vec<Config> = vec![];
    for (i, c) in entries.into_iter().enumerate() {
        let c = match c {
            Ok(c) => c,
            Err(r) => return Some(Err(r)),
        };
        let pair = |j: usize| format!("[[accept]] {} and {}", j + 1, i + 1);
        let heading = |c: &Config| c.heading.as_deref().map(norm);
        if let Some(j) = out
            .iter()
            .position(|o| o.path == c.path && heading(o) == heading(&c))
        {
            let why = format!(
                "{} both read {}: one list is one ledger",
                pair(j),
                c.source()
            );
            return Some(Err(Refusal::new("accept.from-twice", why)));
        }
        if let Some(j) = out
            .iter()
            .position(|o| o.prefix.eq_ignore_ascii_case(&c.prefix))
        {
            let why = format!(
                "{} both number requirements {}-<n> (AC when no prefix is named): give each its own prefix = \"…\"",
                pair(j),
                c.prefix
            );
            return Some(Err(Refusal::new("accept.prefix-twice", why)));
        }
        out.push(c);
    }
    Some(Ok(out))
}

/// The first ledger configured: `[accept]`'s, or the first `[[accept]]`'s.
pub fn config(t: &Table) -> Option<Result<Config, Refusal>> {
    Some(configs(t)?.map(|mut c| c.remove(0)))
}

/// The ids of every entry usable on its own, even when two collide: their
/// chains are requirement documents, never work.
pub fn ids(t: &Table) -> Vec<String> {
    entries(t)
        .into_iter()
        .flatten()
        .flatten()
        .map(|c| c.id)
        .collect()
}

/// Each entry on its own, in order. An entry's id is minted apart from the
/// ids before it, so two lists never share a chain.
fn entries(t: &Table) -> Option<Vec<Result<Config, Refusal>>> {
    let ns = t
        .get("project")
        .and_then(|p| p.get("namespace"))
        .and_then(Value::as_str)
        .unwrap_or("WK");
    let (list, array) = match t.get("accept")? {
        Value::Array(a) => (a.iter().collect::<Vec<_>>(), true),
        v => (vec![v], false),
    };
    let mut taken = HashSet::new();
    let mut out = vec![];
    for (i, v) in list.into_iter().enumerate() {
        let at = if array {
            format!("[[accept]] {}", i + 1)
        } else {
            "[accept]".to_owned()
        };
        let c =
            entry(v, ns, &taken).map_err(|w| Refusal::new("accept.config", format!("{at} {w}")));
        if let Ok(c) = &c {
            taken.insert(c.id.clone());
        }
        out.push(c);
    }
    Some(out)
}

fn entry(v: &Value, ns: &str, taken: &HashSet<String>) -> Result<Config, &'static str> {
    let a = v.as_table().ok_or("is not a table")?;
    let from = a
        .get("from")
        .and_then(Value::as_str)
        .ok_or("needs from = \"<path>#<heading>\"")?;
    let (path, heading) = match from.split_once('#') {
        Some((p, h)) => (p.trim(), Some(h.trim()).filter(|h| !h.is_empty())),
        None => (from.trim(), None),
    };
    if path.is_empty() {
        return Err("from names no file");
    }
    let prefix = match a.get("prefix") {
        None => "AC".to_owned(),
        Some(Value::String(s)) if !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric()) => {
            s.clone()
        }
        Some(_) => return Err("prefix must be letters and digits"),
    };
    let branch = match a.get("branch") {
        None => None,
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Some(_) => return Err("branch must be a branch name"),
    };
    let from = match heading {
        Some(h) => format!("{path}#{h}"),
        None => path.to_owned(),
    };
    let id = crate::id::mint_id(ns, &format!("accept:{from}"), "accept", "accept", taken);
    Ok(Config {
        path: path.to_owned(),
        heading: heading.map(str::to_owned),
        prefix,
        branch,
        id,
    })
}

/// The ledger requirement `id` belongs to: the only one, or the one whose
/// prefix it carries. An unknown prefix is refused naming the known ones.
pub(super) fn route<'a>(cfgs: &'a [Config], id: &str) -> Result<&'a Config, Refusal> {
    if let [one] = cfgs {
        return Ok(one);
    }
    let pre = id.split_once('-').map_or(id, |(p, _)| p);
    cfgs.iter()
        .find(|c| c.prefix.eq_ignore_ascii_case(pre))
        .ok_or_else(|| {
            let known: Vec<String> = cfgs
                .iter()
                .map(|c| format!("{}-<n> ({})", c.prefix, c.source()))
                .collect();
            let why = format!(
                "no requirement {id}: no ledger numbers {pre}-<n>; the ledgers: {}",
                known.join(", ")
            );
            Refusal::new("accept.unknown", why)
        })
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
    let mut seen = BTreeSet::new();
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

pub(super) fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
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
}
