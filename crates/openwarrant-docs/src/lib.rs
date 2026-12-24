// SPDX-License-Identifier: Apache-2.0
//! The Format 2.0 docs module (`docs/format/FORMAT-2.0.md` §12.2, #519;
//! `docs/format/DOCS-MODULE.md`): generated blocks in committed markdown,
//! executable examples, symbol references and views.
//!
//! The core crate never depends on this one. [`docs`] runs commands written
//! in markdown, so only `war docs` calls it. [`stale`], which `war check`
//! calls in a repository that uses the module, reads source and runs none.

mod extract;
mod page;
mod rust;
mod symbols;
mod views;

pub use symbols::stale;
pub use views::views;

use openwarrant_doc::refs::SHOWN;
use openwarrant_doc::verbs::{Reply, refused};
use openwarrant_doc::verify::one_line;
use openwarrant_doc::work::Repo;
use openwarrant_doc::{NO_EXIT, Refusal, phase_timeout, sh};
use page::{Page, Source};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Read;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::Duration;

/// Set for the commands `war docs` runs; `war docs` refuses inside one.
const INSIDE: &str = "OPENWARRANT_DOCS";
/// Last lines of a failed command that a reply shows.
const TAIL: usize = 5;

/// Whether the repository uses the module: `openwarrant.toml` has `[docs]`.
pub fn used(repo: &Repo) -> bool {
    repo.config.contains_key("docs")
}

/// Why a block or example is not as it should be.
#[derive(Debug)]
pub(crate) struct Problem {
    /// It could not be evaluated (§4.1): a missing toolchain, a timeout.
    unknown: bool,
    what: String,
    /// The last lines of what ran.
    tail: Vec<String>,
}

impl Problem {
    fn fail(what: impl Into<String>) -> Problem {
        Problem {
            unknown: false,
            what: what.into(),
            tail: vec![],
        }
    }
    fn unknown(what: impl Into<String>) -> Problem {
        Problem {
            unknown: true,
            ..Problem::fail(what)
        }
    }
    fn tail(self, text: &str) -> Problem {
        let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
        let last = &lines[lines.len().saturating_sub(TAIL)..];
        Problem {
            tail: last.iter().map(|l| one_line(l, 160)).collect(),
            ..self
        }
    }
}

struct Found {
    file: String,
    line: usize,
    problem: Problem,
}

/// One run over a repository.
pub(crate) struct Session<'a> {
    repo: &'a Repo,
    /// Every tracked path.
    files: Vec<String>,
    /// `[docs] timeout`, when the user wrote one; None is no limit.
    timeout: Option<Duration>,
    rust: Option<rust::Rust>,
    /// Rustdoc JSON by package; None when there is no nightly to make it.
    docs: HashMap<String, Option<Rc<serde_json::Value>>>,
}

impl Session<'_> {
    fn rust(&mut self) -> &rust::Rust {
        let new = || rust::Rust::new(&self.repo.root, &self.files);
        self.rust.get_or_insert_with(new)
    }

    /// A command's stdout, run as a `run` condition is (§4.2, §4.8), without
    /// the caller's ssh agent.
    fn command(&self, cmd: &str) -> Result<String, Problem> {
        let (mut err, writer) = std::io::pipe().map_err(|e| Problem::unknown(e.to_string()))?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let (mut tail, mut buf) = (Vec::new(), [0u8; 4096]);
            while let Ok(n @ 1..) = err.read(&mut buf) {
                tail.extend_from_slice(&buf[..n]);
                tail.drain(..tail.len().saturating_sub(4096));
            }
            let _ = tx.send(String::from_utf8_lossy(&tail).into_owned());
        });
        let sealed = format!("unset SSH_AUTH_SOCK SSH_AGENT_PID; export {INSIDE}=1\n{cmd}");
        match sh(&sealed, &self.repo.root, self.timeout, Some(writer.into())) {
            Ok((true, out)) if out.len() >= openwarrant_doc::KEEP => {
                Err(Problem::fail("its output is over 64 KiB"))
            }
            Ok((true, out)) => Ok(out),
            Ok((false, out)) => {
                let err = rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
                Err(Problem::fail("nonzero exit").tail(&format!("{out}\n{err}")))
            }
            Err(e) => {
                let named = format!("{e}: its budget, [docs] timeout in openwarrant.toml");
                Err(Problem::unknown(if e.starts_with(NO_EXIT) {
                    named
                } else {
                    e
                }))
            }
        }
    }

    fn include(&self, target: &str) -> Result<String, Problem> {
        let (path, heading) = target
            .split_once('#')
            .ok_or_else(|| Problem::fail("want include=\"path.md#Heading\""))?;
        if !self.files.iter().any(|f| f == path) {
            return Err(Problem::fail(format!("no tracked file {path}")));
        }
        let text = std::fs::read_to_string(self.repo.root.join(path))
            .map_err(|e| Problem::fail(format!("{path}: {e}")))?;
        page::section(&text, heading)
            .ok_or_else(|| Problem::fail(format!("no heading {heading} in {path}")))
    }

    /// What fills a block.
    fn content(&mut self, source: &Source) -> Result<String, Problem> {
        let text = match source {
            Source::Run(cmd) => self.command(cmd)?,
            Source::Extract(spec) => extract::extract(self, spec)?,
            Source::Include(target) => self.include(target)?,
        };
        // A block in a block: an include of an include among them.
        if page::has_marker(&text) {
            return Err(Problem::fail("its text holds a marker line"));
        }
        let text = text.replace("\r\n", "\n");
        let text = text.trim_matches('\n').trim_end();
        Ok(if text.is_empty() {
            String::new()
        } else {
            format!("{text}\n")
        })
    }

    fn example(&self, e: &page::Example) -> Result<(), Problem> {
        let got = self.command(&e.cmd)?;
        if got.replace("\r\n", "\n").trim_end() == e.want.trim_end() {
            return Ok(());
        }
        Err(Problem::fail("output changed; it prints").tail(&got))
    }
}

/// `war docs`, or with `check` `war docs --check`: every marker block in
/// tracked markdown is refreshed, or is as it would be.
pub fn docs(repo: &Repo, check: bool) -> Reply {
    run(repo, check).unwrap_or_else(refused)
}

fn run(repo: &Repo, check: bool) -> Result<Reply, Refusal> {
    let inside = [INSIDE, openwarrant_doc::verify::MARK];
    if let Some(v) = inside.iter().find(|v| std::env::var_os(v).is_some()) {
        let line = format!("docs.nested: war docs refused where {v} is set");
        return Ok(Reply::not(1, "docs.nested", None, line));
    }
    let table = repo.config.get("docs").and_then(|d| d.as_table());
    // Absent: no limit (Some(None)). Written but not a duration: refused (None).
    let written = table.filter(|t| t.contains_key("timeout"));
    let Some(timeout) = written.map_or(Some(None), |t| phase_timeout(t).map(Some)) else {
        let line = "docs.timeout: [docs] timeout: want 90s, 20m or 2h, at most 7d";
        return Ok(Reply::not(1, "docs.timeout", None, line));
    };
    let mut s = Session {
        repo,
        files: repo.tracked(&[])?,
        timeout,
        rust: None,
        docs: HashMap::new(),
    };
    let (mut found, mut fresh, mut blocks, mut examples) = (vec![], vec![], 0, 0);
    for file in repo.tracked(&["*.md"])? {
        let path = repo.root.join(&file);
        let plain = path.symlink_metadata().is_ok_and(|m| m.is_file());
        // Most files hold no marker; one that is not UTF-8 is left alone.
        let text = std::fs::read_to_string(&path).ok();
        let Some(text) = text.filter(|t| plain && t.contains("ow:")) else {
            continue;
        };
        let mut add = |line, problem| {
            found.push(Found {
                file: file.clone(),
                line,
                problem,
            });
        };
        let page: Page = match page::parse(&text) {
            Ok(p) => p,
            Err((line, why)) => {
                add(line, Problem::fail(format!("refused: {why}")));
                continue;
            }
        };
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let (mut out, mut at) = (String::new(), 0);
        let mut changed = vec![];
        for b in &page.blocks {
            blocks += 1;
            let label = one_line(&b.marker, 80);
            match s.content(&b.source) {
                Ok(new) => {
                    let new = new.replace('\n', eol);
                    if new != text[b.body.clone()] {
                        out.push_str(&text[at..b.body.start]);
                        out.push_str(&new);
                        at = b.body.end;
                        changed.push(b.line);
                        if check {
                            add(b.line, Problem::fail(format!("{label}: stale")));
                        }
                    }
                }
                Err(p) => {
                    let what = format!("{label}: {}", p.what);
                    add(b.line, Problem { what, ..p });
                }
            }
        }
        if check {
            for e in &page.examples {
                examples += 1;
                if let Err(p) = s.example(e) {
                    let what = format!("example: {}", p.what);
                    add(e.line, Problem { what, ..p });
                }
            }
        } else if !changed.is_empty() {
            out.push_str(&text[at..]);
            // A command may take minutes: never write over an edit made since.
            if std::fs::read(&path).ok().as_deref() != Some(text.as_bytes()) {
                add(
                    changed[0],
                    Problem::fail("the file changed meanwhile; left as it is"),
                );
            } else if let Err(e) = std::fs::write(&path, &out) {
                add(changed[0], Problem::fail(e.to_string()));
            } else {
                fresh.extend(changed.iter().map(|l| format!("{file}:{l}")));
            }
        }
    }
    let mut count = format!("{blocks} blocks");
    if check {
        let _ = write!(count, ", {examples} examples");
    }
    count += match s.docs.values().all(Option::is_some) {
        _ if s.docs.is_empty() => "",
        true => " (rust: rustdoc JSON)",
        false => " (rust: source; no rustdoc JSON)",
    };
    let mut text = match fresh.len() {
        0 if found.is_empty() => format!("ok: {count}\n"),
        0 => String::new(),
        n => {
            let more = match n.saturating_sub(SHOWN) {
                0 => String::new(),
                m => format!(", … {m} more"),
            };
            fresh.truncate(SHOWN);
            format!("refreshed {n} of {count}: {}{more}\n", fresh.join(", "))
        }
    };
    if found.is_empty() {
        return Ok(Reply::ok(None, text));
    }
    let unknown = found.iter().all(|f| f.problem.unknown);
    let (code, rule) = [(1, "docs.stale"), (2, "docs.unknown")][usize::from(unknown)];
    text += &report(repo, rule, &found, &count)?;
    Ok(Reply::not(code, rule, None, text))
}

/// The problems by file, the first [`SHOWN`] in the reply and all in a report.
fn report(repo: &Repo, rule: &str, found: &[Found], count: &str) -> Result<String, Refusal> {
    let lines: Vec<String> = found
        .iter()
        .map(|f| {
            let unknown = if f.problem.unknown { "UNKNOWN: " } else { "" };
            let mut l = format!("  {}:{} {unknown}{}\n", f.file, f.line, f.problem.what);
            for t in &f.problem.tail {
                let _ = writeln!(l, "    {t}");
            }
            l
        })
        .collect();
    let shown = repo.report("docs.txt", &lines.concat())?;
    let mut files: Vec<&str> = found.iter().map(|f| f.file.as_str()).collect();
    files.dedup();
    let mut text = format!(
        "{rule}: {} problem(s) in {} file(s), of {count}; full list: {shown}\n",
        found.len(),
        files.len()
    );
    text.extend(lines.iter().take(SHOWN).map(String::as_str));
    if found.len() > SHOWN {
        let _ = writeln!(text, "  … {} more", found.len() - SHOWN);
    }
    Ok(text)
}
