// SPDX-License-Identifier: Apache-2.0
//! Views from the record (§12.2 item 1): `board.md`, `graph.md` and
//! `changelog.md`, written into one directory and never committed.

use openwarrant_doc::lease;
use openwarrant_doc::verbs::{self, Reply, refused};
use openwarrant_doc::work::Repo;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// Text that markdown shows as it is, in a table cell too.
fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '<' => out.push_str("&lt;"),
            '|' | '`' | '*' | '_' | '[' | ']' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

pub fn views(repo: &Repo, dir: &Path) -> Reply {
    let run = || -> Result<Reply, openwarrant_doc::Refusal> {
        let shown = dir.display().to_string();
        let not = |why: String| Reply::not(1, "docs.views", None, format!("docs.views: {why}"));
        if let Err(e) = std::fs::create_dir_all(dir) {
            return Ok(not(format!("{shown}: {e}")));
        }
        let full = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        let root = repo
            .root
            .canonicalize()
            .unwrap_or_else(|_| repo.root.clone());
        let rel = full
            .strip_prefix(&root)
            .ok()
            .map(|r| r.to_string_lossy().into_owned());
        if let Some(rel) = rel {
            let spec = if rel.is_empty() { "." } else { rel.as_str() };
            if !repo.tracked(&[spec])?.is_empty() {
                return Ok(not(format!(
                    "{shown} holds tracked files; views are never committed"
                )));
            }
        }
        let files = [
            ("board.md", board(repo)?),
            ("graph.md", graph(repo)?),
            ("changelog.md", changelog(repo)?),
        ];
        for (name, text) in files {
            let path = full.join(name);
            // Removed beforehand, so a link left there is never written through.
            let _ = std::fs::remove_file(&path);
            if let Err(e) = std::fs::write(&path, text) {
                return Ok(not(format!("{}: {e}", path.display())));
            }
        }
        Ok(Reply::ok(
            None,
            format!("ok: {shown}: board.md, graph.md, changelog.md"),
        ))
    };
    run().unwrap_or_else(refused)
}

/// An open document: id, state, title, `after`.
type Row = (String, String, String, Vec<String>);

/// Open documents in `war ls --graph`'s order, with the state it prints.
fn rows(repo: &Repo) -> Result<Vec<Row>, openwarrant_doc::Refusal> {
    let (open, _) = repo.open_docs(&repo.index()?)?;
    let said = verbs::ls(repo, true, &lease::detect());
    let rows = said.text.lines().filter_map(|line| {
        let (id, rest) = line.split_once(' ')?;
        let doc = &open.iter().find(|o| o.doc.id() == Some(id))?.doc;
        let state = rest.split([' ', ':']).next()?.to_owned();
        let after = doc.header.get("after").and_then(|a| a.as_array());
        let after = after.into_iter().flatten().filter_map(|v| v.as_str());
        let title = doc.title().unwrap_or("").to_owned();
        Some((
            id.to_owned(),
            state,
            title,
            after.map(str::to_owned).collect(),
        ))
    });
    Ok(rows.collect())
}

fn board(repo: &Repo) -> Result<String, openwarrant_doc::Refusal> {
    let mut text = "# Board\n\n| id | state | title | after |\n|---|---|---|---|\n".to_owned();
    for (id, state, title, after) in rows(repo)? {
        let _ = writeln!(
            text,
            "| {id} | {state} | {} | {} |",
            plain(&title),
            after.join(", ")
        );
    }
    Ok(text)
}

fn graph(repo: &Repo) -> Result<String, openwarrant_doc::Refusal> {
    let mut text = "# Dependency graph\n\n```mermaid\ngraph LR\n".to_owned();
    for (id, state, title, after) in rows(repo)? {
        let title: String = title
            .chars()
            .map(|c| {
                if "\"<>`#;".contains(c) || c.is_control() {
                    ' '
                } else {
                    c
                }
            })
            .collect();
        let _ = writeln!(text, "  {id}[\"{id} {title} ({state})\"]");
        for a in after {
            let _ = writeln!(text, "  {a} --> {id}");
        }
    }
    text.push_str("```\n");
    Ok(text)
}

fn changelog(repo: &Repo) -> Result<String, openwarrant_doc::Refusal> {
    let mut days: BTreeMap<String, String> = BTreeMap::new();
    for (id, e) in repo.finished(&repo.index()?, usize::MAX)? {
        if e.kind == "done" {
            let at = e.field("at").unwrap_or("undated");
            let day = days
                .entry(at.split('T').next().unwrap_or(at).to_owned())
                .or_default();
            let _ = writeln!(day, "- {id}: {}", plain(e.field("title").unwrap_or("")));
        }
    }
    let mut text = "# Finished work\n".to_owned();
    for (day, lines) in days.iter().rev() {
        let _ = write!(text, "\n## {day}\n\n{lines}");
    }
    Ok(text)
}
