// SPDX-License-Identifier: Apache-2.0
//! The Format 2.0 reader (`docs/format/FORMAT-2.0.md`, OW-ADR-0042).
//!
//! A document is a `+++` TOML header and a markdown body (§3). This crate
//! parses and validates one, evaluates its conditions (§4), mints ids (§5.1)
//! and refuses duplicates (§6). It keeps the record (§8, [`record`]), takes
//! work under session leases (§7.2, §10.1, [`lease`]), verifies signatures
//! (§9.3, [`sign`]) and derives state (§7.1, [`derive`]). Git is driven by
//! subprocess ([`Git`]). The verbs an agent uses (§14) are [`verbs`], over
//! a 2.0 repository ([`work`]); `war check`'s references are [`refs`].
//! Questions routed to one orchestrator (#515) are [`ask`], and each
//! harness's native capture and its installed files are [`capture`].
//! The blind verifier `war done` spawns for `agent` claims is [`verify`], and
//! what a document cost is [`usage`].
//!
//! Every refusal carries a stable code (`header.done-missing`, …): the
//! conformance cases in `conformance/format-2/` name them.

pub mod accept;
pub mod ask;
pub mod bounds;
pub mod brief;
pub mod capture;
mod dup;
mod eval;
mod git;
pub mod handoff;
pub mod history;
mod id;
pub mod job;
pub mod lease;
pub mod limits;
pub mod next;
pub mod plan;
pub mod record;
pub mod refs;
pub mod repro;
pub mod run;
pub mod sign;
pub mod usage;
pub mod verbs;
pub mod verify;
pub mod work;

pub use dup::{SIMILAR_ABOVE, check_new, globs_overlap, path_in, similarity};
pub use eval::{
    CondResult, Derived, Evaluator, Facts, Ground, Judged, KEEP, NO_EXIT, Outcome, Phase, Ran,
    State, Verify, derive, phase_timeout, sh, state_after_done, state_to_take,
};
pub use git::Git;
pub use id::{CROCKFORD, mint_id, valid_id};

use std::fmt;
use std::path::Path;
use toml::{Table, Value};

/// A refusal: a stable code, a human sentence, and the other document's id
/// when the refusal is about one (§6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub code: &'static str,
    pub detail: String,
    pub other: Option<String>,
}

impl Refusal {
    pub(crate) fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Refusal {
            code,
            detail: detail.into(),
            other: None,
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for Refusal {}

fn refuse<T>(code: &'static str, detail: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal::new(code, detail))
}

/// One document. `header` holds every key, known or not, so a rewrite keeps
/// what this reader does not understand (§3.3, §13).
#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub slug: String,
    pub header: Table,
    pub body: String,
}

impl Doc {
    /// Parse a document's text. The slug defaults to one made from the title
    /// (§5.2); [`Doc::read`] takes it from the file name instead.
    pub fn parse(text: &str) -> Result<Doc, Refusal> {
        let (header, body) = split_header(text)?;
        let header: Table = header
            .parse()
            .or_else(|e| refuse("header.toml", format!("{e}")))?;
        let mut doc = Doc {
            slug: String::new(),
            header,
            body: body.to_owned(),
        };
        doc.slug = slug_from_title(doc.title().unwrap_or(""));
        Ok(doc)
    }

    /// Read `work/<slug>.md`. The file stem is the slug (§3.1).
    pub fn read(path: &Path) -> Result<Doc, Refusal> {
        let text = std::fs::read_to_string(path)
            .or_else(|e| refuse("doc.read", format!("{}: {e}", path.display())))?;
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        if !valid_slug(stem) || path.extension().is_none_or(|e| e != "md") {
            return refuse(
                "doc.slug",
                format!(
                    "{}: the name must be <slug>.md, slug [a-z0-9-]",
                    path.display()
                ),
            );
        }
        let mut doc = Doc::parse(&text)?;
        doc.slug = stem.to_owned();
        Ok(doc)
    }

    /// The document's text: header then body. Unknown keys survive.
    pub fn render(&self) -> String {
        let mut header = toml::to_string(&self.header).expect("a parsed table serializes");
        if !header.ends_with('\n') {
            header.push('\n');
        }
        format!("+++\n{header}+++\n{}", self.body)
    }

    fn str_key(&self, key: &str) -> Option<&str> {
        self.header.get(key).and_then(Value::as_str)
    }
    pub fn id(&self) -> Option<&str> {
        self.str_key("id")
    }
    pub fn title(&self) -> Option<&str> {
        self.str_key("title")
    }
    pub fn distinct(&self) -> Option<&str> {
        self.str_key("distinct").filter(|s| !s.trim().is_empty())
    }
    /// The id when present, otherwise the slug: how refusals name a document.
    pub fn name(&self) -> &str {
        self.id().unwrap_or(&self.slug)
    }
    pub fn owns(&self) -> Vec<&str> {
        str_list(self.header.get("owns"))
    }
    /// The `[start]` or `[done]` table.
    pub fn phase(&self, phase: Phase) -> Option<&Table> {
        self.header.get(phase.key()).and_then(Value::as_table)
    }
    /// This document with `runs`, openwarrant.toml's `[done] run` (alpha.23:
    /// the repository's checks, named once), before its own `[done] run`,
    /// less its own already among them; and each merged command's key,
    /// `repo.run[i]` or its own `done.run[i]`. None without `[done]`.
    pub fn with_runs(&self, runs: &[Value]) -> Option<(Doc, Vec<String>)> {
        let mut d = self.clone();
        let done = d.header.get_mut("done")?.as_table_mut()?;
        let own = match done.get("run") {
            Some(Value::Array(a)) => a.clone(),
            v => v.cloned().into_iter().collect(),
        };
        let mut keys: Vec<String> = (0..runs.len()).map(|i| format!("repo.run[{i}]")).collect();
        let mut all = runs.to_vec();
        for (i, v) in own
            .into_iter()
            .enumerate()
            .filter(|(_, v)| !runs.contains(v))
        {
            keys.push(format!("done.run[{i}]"));
            all.push(v);
        }
        done.insert("run".into(), Value::Array(all));
        Some((d, keys))
    }

    /// Check the header against §3.3 and §4. `stored` documents (already in
    /// `work/`) must carry an id; a document offered to `war new` need not.
    pub fn validate(&self, stored: bool) -> Result<(), Refusal> {
        let h = &self.header;
        if h.get("format")
            .is_some_and(|f| f.as_str() != Some("openwarrant/2"))
        {
            return refuse("header.format", "format must be \"openwarrant/2\"");
        }
        match h.get("id") {
            None if stored => return refuse("header.id-missing", "a stored document needs an id"),
            Some(v) if !v.as_str().is_some_and(valid_id) => {
                return refuse("header.id-syntax", format!("id {v} is not <NS>-<code>"));
            }
            _ => {}
        }
        match self.title().map(str::trim) {
            None | Some("") => return refuse("header.title-missing", "title is required"),
            Some(t) if t.contains('\n') => {
                return refuse("header.title-multiline", "title is one line");
            }
            _ => {}
        }
        for key in ["owns", "after", "context"] {
            strings(h, key, "header.type")?;
        }
        let mut ids = strings(h, "after", "header.type")?;
        for key in ["supersedes", "reopens", "amends"] {
            match h.get(key) {
                Some(Value::String(s)) => ids.push(s),
                Some(v) => return refuse("header.type", format!("{key} = {v} is not an id")),
                None => {}
            }
        }
        if let Some(bad) = ids.into_iter().find(|i| !valid_id(i)) {
            return refuse("header.id-syntax", format!("{bad:?} is not <NS>-<code>"));
        }
        for key in ["kind", "distinct"] {
            if h.get(key).is_some_and(|v| !v.is_str()) {
                return refuse("header.type", format!("{key} must be a string"));
            }
        }
        for key in ["limits", "start", "done", "ext"] {
            if h.get(key).is_some_and(|v| !v.is_table()) {
                return refuse("header.type", format!("{key} must be a table"));
            }
        }
        usage::Budget::of(self)?;
        // A handoff's items carry its checks (`handoff::lint`), so its own [done] is optional.
        let handoff = crate::handoff::is_handoff(self);
        match self.phase(Phase::Done) {
            None if handoff => {}
            None => return refuse("header.done-missing", "[done] is required (§3.3)"),
            Some(t) if !handoff && t.keys().all(|k| k == "pin" || k == "timeout") => {
                return refuse("header.done-empty", "[done] needs at least one condition");
            }
            _ => {}
        }
        for phase in [Phase::Start, Phase::Done] {
            if let Some(t) = self.phase(phase) {
                validate_conditions(t, phase)?;
            }
        }
        Ok(())
    }
}

/// A document's text split at its `+++` lines: the TOML header, and the
/// body after the closing line (§3).
pub(crate) fn split_header(text: &str) -> Result<(&str, &str), Refusal> {
    let Some(rest) = text
        .strip_prefix("+++\n")
        .or_else(|| text.strip_prefix("+++\r\n"))
    else {
        return refuse("doc.no-header", "the first line must read exactly +++");
    };
    let mut off = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches(['\n', '\r']) == "+++" {
            return Ok((&rest[..off], &rest[off + line.len()..]));
        }
        off += line.len();
    }
    refuse("doc.no-header", "no closing +++ line")
}

/// The strings of an array, ignoring anything else: for reading a value
/// that [`Doc::validate`] or the configuration's reader already checked.
pub(crate) fn str_list(v: Option<&Value>) -> Vec<&str> {
    let items = v.and_then(Value::as_array).into_iter().flatten();
    items.filter_map(Value::as_str).collect()
}

/// The strings of an optional array-of-strings key.
fn strings<'a>(t: &'a Table, key: &str, code: &'static str) -> Result<Vec<&'a str>, Refusal> {
    match t.get(key) {
        None => Ok(vec![]),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .ok_or_else(|| Refusal::new(code, format!("{key}: {v} is not a string")))
            })
            .collect(),
        Some(v) => refuse(code, format!("{key} = {v} is not an array of strings")),
    }
}

fn validate_conditions(t: &Table, phase: Phase) -> Result<(), Refusal> {
    let p = phase.key();
    for key in ["run", "ci", "sign", "pin"] {
        strings(t, key, "condition.type")
            .map_err(|r| Refusal::new(r.code, format!("{p}.{}", r.detail)))?;
    }
    if phase == Phase::Start && t.contains_key("pin") {
        return refuse("pin.in-start", "pin belongs in [done] only (§4.6)");
    }
    if let Some(v) = t.get("timeout")
        && eval::phase_timeout(t).is_none()
    {
        return refuse(
            "condition.timeout",
            format!("{p}.timeout = {v}: want 90s, 20m or 2h, at most 7d (§4.8)"),
        );
    }
    for (i, e) in entries(t, "prove", "prove.type")?.into_iter().enumerate() {
        let at = format!("{p}.prove[{i}]");
        if !e
            .get("claim")
            .and_then(Value::as_str)
            .is_some_and(|c| !c.trim().is_empty())
        {
            return refuse("prove.claim-missing", format!("{at}: claim is required"));
        }
        match (e.get("cmd"), e.get("agent")) {
            (Some(_), Some(_)) => {
                return refuse(
                    "prove.cmd-and-agent",
                    format!("{at}: exactly one of cmd or agent"),
                );
            }
            (None, None) => {
                return refuse(
                    "prove.cmd-or-agent-missing",
                    format!("{at}: one of cmd or agent"),
                );
            }
            (Some(v), None) | (None, Some(v)) if !v.is_str() => {
                return refuse("prove.type", format!("{at}: cmd or agent must be a string"));
            }
            _ => {}
        }
        if e.get("refuses").is_some_and(|v| !v.is_bool()) {
            return refuse("prove.type", format!("{at}: refuses must be true or false"));
        }
    }
    if let Some(r) = t.get("review") {
        let by = r
            .as_table()
            .and_then(|r| r.get("by"))
            .and_then(Value::as_str);
        if !matches!(by, Some("agent" | "human")) {
            return refuse(
                "review.by",
                format!("{p}.review: by must be \"agent\" or \"human\""),
            );
        }
    }
    for (i, e) in entries(t, "bench", "bench.invalid")?
        .into_iter()
        .enumerate()
    {
        let ok = e.get("cmd").is_some_and(Value::is_str)
            && e.get("metric").is_some_and(Value::is_str)
            && e.get("target").and_then(number).is_some()
            && e.get("direction")
                .and_then(Value::as_str)
                .is_some_and(|d| eval::compare(d, 0.0, 0.0).is_some());
        if !ok {
            return refuse(
                "bench.invalid",
                format!("{p}.bench[{i}]: needs cmd, metric, numeric target, direction"),
            );
        }
    }
    Ok(())
}

/// The tables of an optional array-of-tables key.
fn entries<'a>(t: &'a Table, key: &str, code: &'static str) -> Result<Vec<&'a Table>, Refusal> {
    match t.get(key) {
        None => Ok(vec![]),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_table()
                    .ok_or_else(|| Refusal::new(code, format!("{key} entries must be tables")))
            })
            .collect(),
        Some(_) => refuse(code, format!("{key} must be [[{key}]] tables")),
    }
}

pub(crate) fn number(v: &Value) -> Option<f64> {
    v.as_float().or_else(|| v.as_integer().map(|i| i as f64))
}

/// `[a-z0-9-]+` (§3.1).
pub fn valid_slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A slug from a title: lowercase words joined by `-`, at most 48 bytes (§5.2).
pub fn slug_from_title(title: &str) -> String {
    let mut slug = String::new();
    for word in title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if !slug.is_empty() && slug.len() + 1 + word.len() > 48 {
            break;
        }
        if !slug.is_empty() {
            slug.push('-');
        }
        slug.extend(word.chars().take(48).map(|c| c.to_ascii_lowercase()));
    }
    if slug.is_empty() { "work".into() } else { slug }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(text: &str) -> Doc {
        Doc::parse(text).unwrap()
    }
    fn code(text: &str) -> &'static str {
        Doc::parse(text)
            .and_then(|d| d.validate(true))
            .unwrap_err()
            .code
    }

    const MIN: &str = "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done]\nrun = [\"true\"]\n+++\nWhy.\n";

    #[test]
    fn minimal_parses_and_validates() {
        let d = doc(MIN);
        d.validate(true).unwrap();
        assert_eq!(
            (d.id(), d.title(), d.body.as_str(), d.slug.as_str()),
            (Some("OW-7K3Q"), Some("T"), "Why.\n", "t")
        );
    }

    #[test]
    fn unknown_keys_survive_a_rewrite() {
        let text = "+++\ntitle = \"T\"\nshiny = { a = 1 }\n[ext.example]\nx = \"y\"\n[done]\nrun = [\"true\"]\nquorum = 3\n+++\nbody\n";
        let mut d = doc(text);
        d.header
            .insert("id".into(), Value::String("OW-7K3Q".into()));
        let again = doc(&d.render());
        assert_eq!(again.header["shiny"]["a"].as_integer(), Some(1));
        assert_eq!(again.header["ext"]["example"]["x"].as_str(), Some("y"));
        assert_eq!(again.header["done"]["quorum"].as_integer(), Some(3));
        assert_eq!(
            (again.id(), again.body.as_str()),
            (Some("OW-7K3Q"), "body\n")
        );
        assert_eq!(
            again,
            Doc {
                slug: again.slug.clone(),
                ..d
            }
        );
    }

    #[test]
    fn each_header_refusal_is_seen() {
        let cases: &[(&str, &str)] = &[
            ("no header", "doc.no-header"),
            ("+++\ntitle = \"T\"\n", "doc.no-header"),
            ("+++\ntitle = \n+++\n", "header.toml"),
            (
                "+++\nformat = \"openwarrant/3\"\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done]\nrun = [\"true\"]\n+++\n",
                "header.format",
            ),
            (
                "+++\ntitle = \"T\"\n[done]\nrun = [\"true\"]\n+++\n",
                "header.id-missing",
            ),
            (
                "+++\nid = \"ow-7k3q\"\ntitle = \"T\"\n[done]\nrun = [\"true\"]\n+++\n",
                "header.id-syntax",
            ),
            (
                "+++\nid = \"OW-7K3U\"\ntitle = \"T\"\n[done]\nrun = [\"true\"]\n+++\n",
                "header.id-syntax",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\nafter = [\"nope\"]\n[done]\nrun = [\"true\"]\n+++\n",
                "header.id-syntax",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \" \"\n[done]\nrun = [\"true\"]\n+++\n",
                "header.title-missing",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"a\\nb\"\n[done]\nrun = [\"true\"]\n+++\n",
                "header.title-multiline",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\nowns = \"src/**\"\n[done]\nrun = [\"true\"]\n+++\n",
                "header.type",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n+++\n",
                "header.done-missing",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done]\n+++\n",
                "header.done-empty",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done]\npin = [\"a\"]\n+++\n",
                "header.done-empty",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done]\nrun = \"true\"\n+++\n",
                "condition.type",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done]\ntimeout = \"20m\"\n+++\n",
                "header.done-empty",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done]\nrun = [\"true\"]\ntimeout = \"soon\"\n+++\n",
                "condition.timeout",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[start]\npin = [\"a\"]\n[done]\nrun = [\"true\"]\n+++\n",
                "pin.in-start",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[[done.prove]]\ncmd = \"true\"\n+++\n",
                "prove.claim-missing",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[[done.prove]]\nclaim = \"c\"\ncmd = \"true\"\nagent = \"a\"\n+++\n",
                "prove.cmd-and-agent",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[[done.prove]]\nclaim = \"c\"\n+++\n",
                "prove.cmd-or-agent-missing",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[[done.prove]]\nclaim = \"c\"\ncmd = 1\n+++\n",
                "prove.type",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[done.review]\nby = \"me\"\n+++\n",
                "review.by",
            ),
            (
                "+++\nid = \"OW-7K3Q\"\ntitle = \"T\"\n[[done.bench]]\ncmd = \"x\"\nmetric = \"m\"\ntarget = 1\ndirection = \"~\"\n+++\n",
                "bench.invalid",
            ),
        ];
        for (text, want) in cases {
            assert_eq!(code(text), *want, "{text}");
        }
    }

    #[test]
    fn a_new_document_needs_no_id_and_unknown_keys_are_not_refused() {
        let d = doc("+++\ntitle = \"T\"\nnovel = true\n[done]\nfuture = 1\n+++\n");
        d.validate(false).unwrap();
        assert_eq!(d.validate(true).unwrap_err().code, "header.id-missing");
    }

    #[test]
    fn read_takes_the_slug_from_the_file_and_refuses_a_bad_one() {
        let dir = std::env::temp_dir().join(format!("ow-doc-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("auth-tokens.md"), MIN).unwrap();
        std::fs::write(dir.join("Bad_Name.md"), MIN).unwrap();
        assert_eq!(
            Doc::read(&dir.join("auth-tokens.md")).unwrap().slug,
            "auth-tokens"
        );
        assert_eq!(
            Doc::read(&dir.join("Bad_Name.md")).unwrap_err().code,
            "doc.slug"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn slugs_from_titles() {
        assert_eq!(
            slug_from_title("Refresh expired tokens!"),
            "refresh-expired-tokens"
        );
        assert_eq!(slug_from_title("**"), "work");
        assert!(slug_from_title(&"word ".repeat(40)).len() <= 48);
    }
}
