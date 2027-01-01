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
//! is no reference, and neither is a target outside the repository, a MIME
//! type (`application/vnd.x.v1`), or a path git ignores (a build output).
//! History, generated views and vendored trees are not read
//! ([`crate::history`]).
//!
//! **What resolves.** The path exists; `:N` and `:N-M` are within the file's
//! line count; a code span also resolves as a suffix of a tracked file
//! (`tests/a.rs` from its crate's notes), and one whose top directory is not
//! in the repository names a path elsewhere; `#heading` names a heading of the markdown file it points at,
//! compared as GitHub forms anchors (lower case, punctuation dropped, spaces
//! as `-`, a repeated heading `-1`, `-2`, …). A heading on a file that is
//! not markdown is not checked.

use crate::handoff::is_handoff;
use crate::verbs::Reply;
use crate::work::Repo;
use crate::{Doc, Refusal, path_in, str_list, valid_id};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Component, Path, PathBuf};

/// Problems a report names before it points at the full list.
pub const SHOWN: usize = 10;

/// Why a link misses when its path is there from the repository root.
const ROOTED: &str = "no such file beside this document; it is there from the root, \
                      so put it in a code span or write it relative to this document";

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
    // `tests/a.rs::a_test` names an item in the file.
    let target = target.split_once("::").map_or(target, |(p, _)| p);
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

/// IANA top-level media types: `application/json` is a type, not a path.
const MIME: &[&str] = &[
    "application",
    "audio",
    "font",
    "image",
    "message",
    "model",
    "multipart",
    "text",
    "video",
];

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
    let domain = first != ".." && first.chars().skip(1).any(|c| c == '.');
    let mime = MIME.contains(&first) && path.matches('/').count() == 1;
    (path.contains('/')
        && path.chars().all(ok)
        && !path.starts_with('-')
        && !ext.0.is_empty()
        && (1..=8).contains(&ext.1.len())
        && ext.1.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.1.chars().any(|c| c.is_ascii_alphabetic())
        && !domain
        && !mime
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
        // A link written inside a code span is text, not a link.
        let bare: String = line
            .split('`')
            .enumerate()
            .map(|(i, seg)| {
                if i % 2 == 1 {
                    " ".repeat(seg.len() + 2)
                } else {
                    seg.to_owned()
                }
            })
            .collect();
        let mut rest = bare.as_str();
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
    tails: HashMap<String, String>,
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
        // A code span's `/abs/path` is the filesystem, and `.git/` is git's
        // own directory: neither is the repository's tree.
        let git_dir = path.trim_start_matches("./").starts_with(".git/");
        if path.is_empty() || git_dir || (from == From::RootThenDir && path.starts_with('/')) {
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
        let tail = (from == From::RootThenDir)
            .then(|| self.tails.get(path.trim_start_matches("./")))
            .flatten()
            .map(|f| self.root.join(f));
        // A code span whose top directory is not here names a path in some
        // other tree (an example, the reader's repository, a runtime file).
        let elsewhere = from == From::RootThenDir && {
            let top = path
                .trim_start_matches("./")
                .split('/')
                .next()
                .unwrap_or("");
            ![self.root, dir].iter().any(|b| b.join(top).is_dir())
        };
        let Some(p) = candidates.into_iter().find(|p| p.exists()).or(tail) else {
            // A link is read from its document's directory, as a markdown
            // viewer reads it. Say so when the path is there from the root:
            // a writer who only sees "no such file" probes the checker
            // instead (Argos 0.8 trial 9 round 3: a third of a writer's run).
            let rooted = from == From::Dir
                && inside(self.root, self.root, &path).is_some_and(|p| p.exists());
            return (!elsewhere).then_some(if rooted { ROOTED } else { "no such file" });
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
/// references were read. A document's `context` entries are read too;
/// `tracked` is every tracked file, for a code span's suffix.
pub fn stale(root: &Path, files: &[String], tracked: &[String]) -> (Vec<Stale>, usize) {
    let mut r = Resolver {
        root,
        texts: HashMap::new(),
        tails: crate::history::tails(tracked),
    };
    let (mut out, mut count) = (Vec::new(), 0);
    for rel in files {
        let file = root.join(rel);
        let Some(text) = r.text(&file).map(str::to_owned) else {
            continue;
        };
        let mut refs = scan(&text);
        if let Ok(doc) = Doc::parse(&text) {
            for c in str_list(doc.header.get("context")) {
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

/// `out` without the missing files git ignores (build outputs, which exist
/// only after a build) and those `owned` names: what a document not yet
/// closed owns is its to write (Argos 0.8 trial 4: a plan named the gate's
/// report before the gate wrote it).
fn built(repo: &Repo, mut out: Vec<Stale>, owned: &[&str]) -> Result<Vec<Stale>, Refusal> {
    let paths = |s: &Stale| {
        let p = split(&s.target, true).0;
        let dir = Path::new(&s.file).parent().unwrap_or(Path::new(""));
        let near = dir.join(&p).to_string_lossy().into_owned();
        [p.trim_start_matches('/').to_owned(), near]
    };
    let gone: Vec<String> = out
        .iter()
        .filter(|s| s.why == "no such file")
        .flat_map(paths)
        .collect();
    let ignored =
        crate::history::ignored(repo, &gone.iter().map(String::as_str).collect::<Vec<_>>())?;
    let kept = |p: &String| !ignored.contains(p) && !owned.iter().any(|g| path_in(g, p));
    out.retain(|s| s.why != "no such file" || paths(s).iter().all(kept));
    Ok(out)
}

/// A module's own references: the stale ones in these files, and how many it
/// read (the docs module's symbols, §12.2 item 4).
pub type More = fn(&Repo, &[String]) -> (Vec<Stale>, usize);

/// The stale references in the tracked markdown and in `docs` (documents
/// read from elsewhere), how many references were read, and how many files
/// were left out as history, generated or vendored. A missing path an
/// `owned` glob matches is not stale.
pub fn found(
    repo: &Repo,
    docs: &[&str],
    owned: &[&str],
    more: Option<More>,
) -> Result<(Vec<Stale>, usize, usize), Refusal> {
    let tracked = repo.tracked(&[])?;
    let mut files: Vec<String> = tracked
        .iter()
        .filter(|f| f.ends_with(".md"))
        .cloned()
        .collect();
    for d in docs {
        if !files.iter().any(|f| f == d) {
            files.push((*d).to_owned());
        }
    }
    let (files, left) = crate::history::live(repo, files)?;
    let (mut out, mut count) = stale(&repo.root, &files, &tracked);
    if let Some(more) = more {
        let (found, read) = more(repo, &files);
        out.extend(found);
        out.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        count += read;
    }
    Ok((built(repo, out, owned)?, count, left))
}

/// `war check`: documents, then references unless `refs` is false.
pub fn check(repo: &Repo, refs: bool, more: Option<More>) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let idx = repo.index()?;
        let (open, faults) = repo.open_docs(&idx)?;
        let mut problems: Vec<String> = faults
            .iter()
            .map(|(rel, r)| format!("{rel}: {}: {}", r.code, r.detail))
            .collect();
        let mut ids: HashMap<&str, &str> = HashMap::new();
        let mut docs = 0;
        for o in open.iter().filter(|o| o.here && !o.foreign) {
            docs += 1;
            if let Err(r) = o.doc.validate(true) {
                problems.push(format!("{}: {}: {}", o.rel, r.code, r.detail));
            }
            if is_handoff(&o.doc) {
                let text = std::fs::read_to_string(repo.root.join(&o.rel)).unwrap_or_default();
                for r in crate::handoff::lint(&o.rel, &text, &o.doc) {
                    problems.push(format!("{}: {}", r.code, r.detail));
                }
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
        let (mut stale_refs, count, left) = if refs {
            let here: Vec<&str> = open
                .iter()
                .filter(|o| o.here && !o.foreign)
                .map(|o| o.rel.as_str())
                .collect();
            let owned: Vec<&str> = open.iter().flat_map(|o| o.doc.owns()).collect();
            found(repo, &here, &owned, more)?
        } else {
            (vec![], 0, 0)
        };
        // An open handoff names the files its work will create (Argos 0.8 trial 10).
        let hands = |f: &str| open.iter().any(|o| o.rel == f && is_handoff(&o.doc));
        stale_refs.retain(|s| s.why != "no such file" || !hands(&s.file));
        if problems.is_empty() && stale_refs.is_empty() {
            let what = match (refs, left) {
                (false, _) => String::new(),
                (true, 0) => format!(", {count} references"),
                (true, n) => format!(
                    ", {count} references ({n} file(s) not read: history, generated, vendored or test data)"
                ),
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
        let shown = repo.report("check.txt", &report)?;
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
            let mut files: Vec<&str> = stale_refs.iter().map(|s| s.file.as_str()).collect();
            files.dedup();
            let _ = writeln!(
                text,
                "check.stale-refs: {} stale reference(s) in {} file(s); full list: {shown}",
                stale_refs.len(),
                files.len()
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
                    `§4.2` `work/<slug>.md` `.github/ci.yml` [anchor](#here) `[t](spanned.md)`\n\
                    A type, `application/vnd.x.v1`, is no path; `text/a/b.md` is.\n";
        let got: Vec<String> = scan(text).into_iter().map(|r| r.1).collect();
        assert_eq!(
            got,
            [
                "docs/guide.md#Tokens",
                "src/a.rs:12",
                ".github/ci.yml",
                "text/a/b.md"
            ]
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
    fn a_link_from_the_root_says_so_and_a_missing_file_stays_missing() {
        let root = std::env::temp_dir().join(format!("ow-refs-rooted-{}", std::process::id()));
        std::fs::create_dir_all(root.join("docs/notes")).unwrap();
        std::fs::create_dir_all(root.join("work")).unwrap();
        std::fs::write(
            root.join("docs/notes/scope.md"),
            "# Scope\n\n## 4. Checks\n",
        )
        .unwrap();
        let body = "[a](docs/notes/scope.md#4-checks)\n\
                    [b](../docs/notes/scope.md#4-checks)\n\
                    `docs/notes/scope.md#4-checks`\n\
                    [c](docs/notes/gone.md)\n";
        std::fs::write(root.join("work/h.md"), body).unwrap();
        let (got, read) = stale(&root, &["work/h.md".to_owned()], &[]);
        let why: Vec<(usize, &str)> = got.iter().map(|s| (s.line, s.why)).collect();
        assert_eq!(read, 4);
        assert_eq!(why, [(1, ROOTED), (4, "no such file")]);
        std::fs::remove_dir_all(&root).unwrap();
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
        assert_eq!(
            split("t/a.rs::a_test", true),
            ("t/a.rs".into(), Want::Exists)
        );
    }
}
