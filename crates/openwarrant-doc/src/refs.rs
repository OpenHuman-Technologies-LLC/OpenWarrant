// SPDX-License-Identifier: Apache-2.0
//! `war check` in a 2.0 repository: every document validates (§3, §4), and
//! every reference resolves (§12.2 item 4, on by default).
//!
//! **What counts as a reference.** In every committed `.md` file and in each
//! document's body, outside fenced code blocks:
//! - a markdown link or image target `[text](target)` with no scheme and a
//!   path part, resolved from the file's directory (a leading `/` from the
//!   repository root); `#L12` and `#L12-L20` after it are lines;
//! - a code span holding one path-shaped token: `[A-Za-z0-9_./-]` with a `/`
//!   and a file extension, optionally `:12`, `:12-20` or `#heading` after it,
//!   whose first segment is not a domain (`example.com/…`). It resolves from
//!   the repository root, or failing that from the file's directory.
//!
//! In each document's header, every `context` entry that is not an id,
//! from the root. A token with a glob or placeholder character (`* < > { } $`)
//! is no reference, and neither is a target outside the repository.
//!
//! **What resolves.** The path exists; `:N` and `:N-M` are within the file's
//! line count; `#heading` names a heading of the markdown file it points at,
//! compared as GitHub forms anchors (lower case, punctuation dropped, spaces
//! as `-`, a repeated heading `-1`, `-2`, …). A heading on a file that is
//! not markdown is not checked.

use crate::verbs::Reply;
use crate::work::Repo;
use crate::{Doc, Refusal, valid_id};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};
use toml::Value;

/// Problems a report names before it points at the full list.
pub const SHOWN: usize = 10;

/// What a reference asks of its target beyond existing.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Want {
    Exists,
    Lines(usize, usize),
    Heading(String),
}

/// One reference that does not resolve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    pub file: String,
    pub line: usize,
    pub target: String,
    pub why: &'static str,
}

/// How a reference's path is resolved.
#[derive(Clone, Copy, PartialEq, Eq)]
enum From {
    /// A link: the file's directory, or the root for a leading `/`.
    Dir,
    /// A code span: the root, else the file's directory.
    RootThenDir,
    /// A header `context` entry: the root.
    Root,
}

/// Split `path[:N[-M]]` or `path#anchor` (`#L12[-L20]` is lines).
fn split(target: &str, lines_by_colon: bool) -> (String, Want) {
    if let Some((p, a)) = target.split_once('#') {
        let lines = a.strip_prefix('L').and_then(|r| {
            let (s, e) = r.split_once('-').unwrap_or((r, r));
            Some((s.parse().ok()?, e.trim_start_matches('L').parse().ok()?))
        });
        return match lines {
            Some((s, e)) => (p.to_owned(), Want::Lines(s, e)),
            None => (p.to_owned(), Want::Heading(a.to_owned())),
        };
    }
    if lines_by_colon && let Some((p, n)) = target.rsplit_once(':') {
        let (s, e) = n.split_once('-').unwrap_or((n, n));
        if let (Ok(s), Ok(e)) = (s.parse(), e.parse()) {
            return (p.to_owned(), Want::Lines(s, e));
        }
    }
    (target.to_owned(), Want::Exists)
}

const NOT_A_PATH: &[char] = &['*', '<', '>', '{', '}', '$', '|', '?', ' ', '\'', '"'];

/// A code span's text, if it is one path-shaped reference.
fn span_ref(code: &str) -> Option<&str> {
    let path = code
        .split_once('#')
        .map_or_else(|| code.split(':').next().unwrap_or(code), |(p, _)| p);
    let ok = |c: char| c.is_ascii_alphanumeric() || "_./-".contains(c);
    let last = path.rsplit('/').next()?;
    let ext = last.rsplit_once('.')?;
    let first = path.trim_start_matches("./").split('/').next()?;
    let domain = first.len() > 1 && first != ".." && first[1..].contains('.');
    (path.contains('/')
        && path.chars().all(ok)
        && !path.starts_with('-')
        && !ext.0.is_empty()
        && (1..=8).contains(&ext.1.len())
        && ext.1.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.1.chars().any(|c| c.is_ascii_alphabetic())
        && !domain
        && !code.contains(NOT_A_PATH))
    .then_some(code)
}

/// Every reference in a markdown text, with its line number and how it resolves.
fn scan(text: &str) -> Vec<(usize, String, From)> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    for (n, line) in text.lines().enumerate() {
        let t = line.trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
            continue;
        }
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = Some(&t[..3]);
            continue;
        }
        let mut rest = line;
        while let Some(i) = rest.find("](") {
            let after = &rest[i + 2..];
            let end = after.find(')').unwrap_or(after.len());
            let mut target = after[..end].trim();
            target = target
                .split_once(char::is_whitespace)
                .map_or(target, |(t, _)| t);
            target = target.trim_start_matches('<').trim_end_matches('>');
            let target = target.replace("%20", " ");
            let scheme = target.contains("://") || target.starts_with("mailto:");
            let pathy = !target.is_empty() && !target.starts_with('#');
            let clean = !target.contains(['*', '<', '>', '{', '}', '$']);
            if !scheme && pathy && clean {
                out.push((n + 1, target, From::Dir));
            }
            rest = &after[end.min(after.len())..];
        }
        for (i, seg) in line.split('`').enumerate() {
            if i % 2 == 1
                && let Some(r) = span_ref(seg)
            {
                out.push((n + 1, r.to_owned(), From::RootThenDir));
            }
        }
    }
    out
}

/// A lexical join inside `root`, or None when it leaves the repository.
fn inside(root: &Path, base: &Path, rel: &str) -> Option<PathBuf> {
    let start = if let Some(r) = rel.strip_prefix('/') {
        root.join(r)
    } else {
        base.join(rel)
    };
    let mut out = PathBuf::new();
    for c in start.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out.starts_with(root).then_some(out)
}

/// GitHub's anchor for a heading.
pub fn anchor(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c),
            _ => None,
        })
        .collect()
}

/// The anchors of a markdown file's headings, outside fences.
fn anchors(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut fence = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
            continue;
        }
        let hashes = t.bytes().take_while(|b| *b == b'#').count();
        if fence || !(1..=6).contains(&hashes) || !t[hashes..].starts_with(' ') {
            continue;
        }
        let a = anchor(t[hashes..].trim().trim_end_matches('#'));
        let n = out
            .iter()
            .filter(|x| **x == a || x.starts_with(&format!("{a}-")))
            .count();
        out.push(if n == 0 { a } else { format!("{a}-{n}") });
    }
    out
}

struct Resolver<'a> {
    root: &'a Path,
    texts: HashMap<PathBuf, Option<String>>,
}

impl Resolver<'_> {
    fn text(&mut self, p: &Path) -> Option<&str> {
        self.texts
            .entry(p.to_path_buf())
            .or_insert_with(|| std::fs::read_to_string(p).ok())
            .as_deref()
    }

    /// Why `target`, written in `file`, does not resolve; None when it does
    /// or is no reference.
    fn why(&mut self, file: &Path, target: &str, from: From) -> Option<&'static str> {
        let (path, want) = split(target, from != From::Dir);
        if path.is_empty() {
            return None;
        }
        let dir = file.parent().unwrap_or(self.root);
        let candidates: Vec<PathBuf> = match from {
            From::Dir => inside(self.root, dir, &path).into_iter().collect(),
            From::Root => inside(self.root, self.root, &path).into_iter().collect(),
            From::RootThenDir => [self.root, dir]
                .iter()
                .filter_map(|b| inside(self.root, b, &path))
                .collect(),
        };
        if candidates.is_empty() {
            return None;
        }
        let Some(p) = candidates.into_iter().find(|p| p.exists()) else {
            return Some("no such file");
        };
        match want {
            Want::Exists => None,
            Want::Lines(s, e) => {
                let n = self.text(&p).map_or(0, |t| t.lines().count());
                (s == 0 || e < s || e > n).then_some("no such line")
            }
            Want::Heading(h) => {
                let md = p.extension().is_some_and(|x| x == "md");
                let text = self.text(&p).filter(|_| md)?;
                (!anchors(text).contains(&anchor(&h))).then_some("no such heading")
            }
        }
    }
}

/// Every stale reference in `files` (repository-relative), and how many
/// references were read. A document's `context` entries are read too.
pub fn stale(root: &Path, files: &[String]) -> (Vec<Stale>, usize) {
    let mut r = Resolver {
        root,
        texts: HashMap::new(),
    };
    let (mut out, mut count) = (Vec::new(), 0);
    for rel in files {
        let file = root.join(rel);
        let Some(text) = r.text(&file).map(str::to_owned) else {
            continue;
        };
        let mut refs = scan(&text);
        if let Ok(doc) = Doc::parse(&text) {
            let ctx = doc.header.get("context").and_then(Value::as_array);
            for c in ctx.into_iter().flatten().filter_map(Value::as_str) {
                if !valid_id(c) {
                    refs.push((1, c.to_owned(), From::Root));
                }
            }
        }
        for (line, target, from) in refs {
            count += 1;
            if let Some(why) = r.why(&file, &target, from) {
                out.push(Stale {
                    file: rel.clone(),
                    line,
                    target,
                    why,
                });
            }
        }
    }
    out.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
    (out, count)
}

/// `war check`: documents, then references unless `refs` is false.
pub fn check(repo: &Repo, refs: bool) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let idx = repo.index()?;
        let (open, faults) = repo.open_docs(&idx)?;
        let mut problems: Vec<String> = faults
            .iter()
            .map(|(rel, r)| format!("{rel}: {}: {}", r.code, r.detail))
            .collect();
        let mut ids: HashMap<&str, &str> = HashMap::new();
        let mut docs = 0;
        for o in open.iter().filter(|o| o.here) {
            docs += 1;
            if let Err(r) = o.doc.validate(true) {
                problems.push(format!("{}: {}: {}", o.rel, r.code, r.detail));
            }
            if let Some(id) = o.doc.id()
                && let Some(first) = ids.insert(id, &o.rel)
            {
                problems.push(format!(
                    "{}: check.duplicate-id: {id} is also {first}",
                    o.rel
                ));
            }
        }
        let (stale_refs, count) = if refs {
            let listed = repo.git.run(&["ls-files", "-z", "--", "*.md"], None)?;
            let mut files: Vec<String> = listed
                .split('\0')
                .filter(|f| !f.is_empty())
                .map(str::to_owned)
                .collect();
            for o in open.iter().filter(|o| o.here) {
                if !files.contains(&o.rel) {
                    files.push(o.rel.clone());
                }
            }
            stale(&repo.root, &files)
        } else {
            (vec![], 0)
        };
        if problems.is_empty() && stale_refs.is_empty() {
            let what = if refs {
                format!(", {count} references")
            } else {
                String::new()
            };
            return Ok(Reply::ok(None, format!("ok: {docs} documents{what}")));
        }
        let mut report = String::new();
        for p in &problems {
            let _ = writeln!(report, "{p}");
        }
        for s in &stale_refs {
            let _ = writeln!(report, "{}:{}\t{}\t{}", s.file, s.line, s.target, s.why);
        }
        let file = repo.git.local_dir("reports")?.join("check.txt");
        std::fs::write(&file, &report).map_err(|e| Refusal::new("check.io", e.to_string()))?;
        let shown = file
            .strip_prefix(&repo.root)
            .map_or_else(|_| file.display().to_string(), |p| p.display().to_string());
        let mut text = String::new();
        let mut rule = "check.document";
        if !problems.is_empty() {
            let _ = writeln!(
                text,
                "check.document: {} document problem(s); full list: {shown}",
                problems.len()
            );
            for p in problems.iter().take(SHOWN) {
                let _ = writeln!(text, "  {p}");
            }
        }
        if !stale_refs.is_empty() {
            if problems.is_empty() {
                rule = "check.stale-refs";
            }
            let files = {
                let mut f: Vec<&str> = stale_refs.iter().map(|s| s.file.as_str()).collect();
                f.dedup();
                f.len()
            };
            let _ = writeln!(
                text,
                "check.stale-refs: {} stale reference(s) in {files} file(s); full list: {shown}",
                stale_refs.len()
            );
            for s in stale_refs.iter().take(SHOWN) {
                let _ = writeln!(text, "  {}:{} {} ({})", s.file, s.line, s.target, s.why);
            }
            if stale_refs.len() > SHOWN {
                let _ = writeln!(text, "  … {} more", stale_refs.len() - SHOWN);
            }
        }
        Ok(Reply {
            text,
            code: 1,
            rule: Some(rule.into()),
            id: None,
        })
    };
    run().unwrap_or_else(crate::verbs::refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn references_are_read_from_links_and_path_spans_only() {
        let text = "See [the guide](docs/guide.md#Tokens) and `src/a.rs:12`.\n\
                    Not `war new \"x\"`, not `src/**`, not `example.com/a.md`, not [web](https://x.y/a.md).\n\
                    ```\n[in a fence](gone.md)\n```\n\
                    `work/<slug>.md` `.github/ci.yml` [anchor](#here)\n";
        let got: Vec<String> = scan(text).into_iter().map(|r| r.1).collect();
        assert_eq!(
            got,
            ["docs/guide.md#Tokens", "src/a.rs:12", ".github/ci.yml"]
        );
    }

    #[test]
    fn anchors_follow_github() {
        assert_eq!(anchor("Refresh tokens, again!"), "refresh-tokens-again");
        assert_eq!(anchor("§4.2 `run`: commands"), "42-run-commands");
        let a = anchors("# A\n## A\n```\n# not\n```\n### B #\n");
        assert_eq!(a, ["a", "a-1", "b"]);
    }

    #[test]
    fn targets_split_into_lines_and_headings() {
        assert_eq!(split("a.rs:12", true), ("a.rs".into(), Want::Lines(12, 12)));
        assert_eq!(split("a.rs:3-9", true), ("a.rs".into(), Want::Lines(3, 9)));
        assert_eq!(
            split("a.md#L4-L6", false),
            ("a.md".into(), Want::Lines(4, 6))
        );
        assert_eq!(
            split("a.md#Top", false),
            ("a.md".into(), Want::Heading("Top".into()))
        );
        assert_eq!(split("a:b.md", false), ("a:b.md".into(), Want::Exists));
    }
}
