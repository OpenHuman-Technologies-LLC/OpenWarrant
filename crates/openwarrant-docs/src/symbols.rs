// SPDX-License-Identifier: Apache-2.0
//! Symbol references in docs (§12.2 item 4): a code span that is exactly
//! `krate::path::item` for a library crate of this repository, or exactly
//! `pkg.path.name` for a Python package of it, must name something there.
//! Anything else is prose. Only what the source shows to be gone is reported.

use crate::extract::{python_has, python_modules, python_split};
use crate::page;
use crate::rust::{Look, Rust};
use openwarrant_doc::refs::Stale;
use openwarrant_doc::work::Repo;

fn idents(s: &str, sep: &str) -> bool {
    s.contains(sep)
        && s.split(sep).all(|p| {
            p.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

/// The stale symbol references in `md`, and how many were settled.
pub fn stale(repo: &Repo, md: &[String]) -> (Vec<Stale>, usize) {
    let mut rust_refs = Vec::new();
    let mut python_refs = Vec::new();
    for file in md {
        let text = std::fs::read_to_string(repo.root.join(file)).unwrap_or_default();
        for (line, span) in page::spans(&text) {
            let name = span.trim_end_matches("()").trim_end_matches('!');
            let at = (file.clone(), line, span.to_owned(), name.to_owned());
            if idents(name, "::") {
                rust_refs.push(at);
            } else if idents(name, ".") {
                python_refs.push(at);
            }
        }
    }
    let Ok(files) = repo.tracked(&[]) else {
        return (vec![], 0);
    };
    let (mut out, mut count) = (Vec::new(), 0);
    let mut settle = |(file, line, target, _): &(String, usize, String, String), there: bool| {
        count += 1;
        if !there {
            out.push(Stale {
                file: file.clone(),
                line: *line,
                target: target.clone(),
                why: "no such symbol",
            });
        }
    };
    if !rust_refs.is_empty() {
        let rust = Rust::new(&repo.root, &files);
        for at in &rust_refs {
            match rust.find(&at.3) {
                Look::Hit(_) => settle(at, true),
                Look::Missing => settle(at, false),
                Look::Unsure => {}
            }
        }
    }
    // A package (`__init__.py`), never a lone module: `tool.py` is a file name.
    let mods = python_modules(&files);
    let package = |n: &str| mods.get(n).is_some_and(|f| f.ends_with("/__init__.py"));
    python_refs
        .retain(|at| package(at.3.split('.').next().unwrap_or("")) && !at.3.ends_with(".py"));
    let split = |at: &(String, usize, String, String)| python_split(&mods, &at.3);
    let pairs: Vec<_> = python_refs.iter().filter_map(split).collect();
    for (at, (pair, has)) in python_refs
        .iter()
        .zip(pairs.iter().zip(python_has(&repo.root, &pairs)))
    {
        // A directory or file of that name in the package is not a symbol.
        let dir = pair.0.trim_end_matches("__init__.py");
        let head = pair.1.split('.').next().unwrap_or("");
        let path = files.iter().any(|f| {
            f.strip_prefix(dir)
                .is_some_and(|r| r.split(['/', '.']).next() == Some(head))
        });
        match has {
            _ if pair.1.is_empty() => settle(at, true),
            Some(false) if path => {}
            Some(there) => settle(at, there),
            None => {}
        }
    }
    (out, count)
}
