// SPDX-License-Identifier: Apache-2.0
//! What `war start` points at, in place of what it used to paste (#476): the
//! rules in force that govern the ticket, as `path:line — summary`, the
//! acceptance check of each open item, and the paths its lane owns. About a
//! hundred bytes a pointer, where a pasted record is five thousand; the
//! agent reads exactly the lines it needs with its own reader.
//!
//! The rules are the ones the context compiler already selects for the
//! ticket (`war context <id>`: what it implements, what constrains that, the
//! obligations that evaluate it; an ADR's `## Current rule`, OW-ADR-0039).
//! Nothing here decides what governs a ticket; it only names the lines.

use std::collections::BTreeMap;

use crate::context::task::TaskPacket;

/// Record kinds a brief never repeats: the ticket's own shell, and the
/// host's instruction files, which the reader already holds.
const OWN: [&str; 8] = [
    "ticket",
    "warrant",
    "section",
    "item",
    "check",
    "kpi",
    "instruction",
    "x.journal-notes",
];

/// The most pointers of each kind; the rest are a count.
const SHOWN: usize = 4;

/// One rule: `path:line — id: what it says`.
fn rule_line(r: &crate::context::task::Citation, body: &str) -> String {
    // An ADR with a `## Current rule` points at that section: it, not the
    // history above it, is what is in force.
    let (line, title) = match body.lines().position(|l| l.trim() == "## Current rule") {
        Some(at) if r.kind == "adr" => {
            let first = body
                .lines()
                .skip(at + 1)
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with("built_from"))
                .unwrap_or_default();
            (r.line + at, format!("current rule: {}", cut(first)))
        }
        _ => (r.line, title_of(body, &r.id)),
    };
    format!("{}:{line} — {}", r.source, title)
}

/// `## REQ-1 · requirement — a reset link works once` is `REQ-1: a reset link
/// works once`; a record with no such heading is its first line.
fn title_of(body: &str, id: &str) -> String {
    let first = body
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && *l != "---")
        .unwrap_or_default()
        .trim_start_matches('#')
        .trim();
    match first.split_once(" — ") {
        Some((_, what)) => format!("{id}: {}", cut(what)),
        None => format!(
            "{id}: {}",
            cut(first.strip_prefix(id).unwrap_or(first).trim())
        ),
    }
}

fn cut(s: &str) -> String {
    let s = s.trim();
    match s.char_indices().nth(80) {
        Some((at, _)) => format!("{}…", &s[..at]),
        None => s.to_owned(),
    }
}

/// The block: at most about ten lines, none of them a body. Empty when there
/// is nothing to point at.
#[must_use]
pub fn block(
    target: &str,
    packet: &TaskPacket,
    text: &BTreeMap<String, String>,
    checks: &[String],
    lane_paths: &[String],
) -> String {
    let rules: Vec<String> = packet
        .projection
        .records
        .iter()
        .filter(|r| !OWN.contains(&r.kind.as_str()))
        .filter_map(|r| Some(rule_line(r, text.get(&r.id)?)))
        .collect();
    let mut out = Vec::new();
    list(&mut out, &rules, &format!("`war context {target}`"));
    list(&mut out, checks, &format!("`war done {target} --dry-run`"));
    if !lane_paths.is_empty() {
        out.push(format!("paths: {}", lane_paths.join(", ")));
    }
    if out.is_empty() {
        return String::new();
    }
    format!("## Pointers\n{}", out.join("\n"))
}

/// `rows`, the first [`SHOWN`], then how many more and where they are.
fn list(out: &mut Vec<String>, rows: &[String], more: &str) {
    if rows.len() > SHOWN {
        out.extend(rows[..SHOWN - 1].iter().cloned());
        out.push(format!("… {} more: {more}", rows.len() - (SHOWN - 1)));
    } else {
        out.extend(rows.iter().cloned());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heading_is_the_id_and_what_it_says() {
        assert_eq!(
            title_of(
                "## REQ-reset-1 · requirement — a reset link works once\nstatement: x",
                "REQ-reset-1"
            ),
            "REQ-reset-1: a reset link works once"
        );
    }

    #[test]
    fn more_than_four_rows_are_three_and_a_count() {
        let rows: Vec<String> = (1..=6).map(|n| format!("r{n}")).collect();
        let mut out = Vec::new();
        list(&mut out, &rows, "x");
        assert_eq!(out, ["r1", "r2", "r3", "… 3 more: x"]);
    }
}
