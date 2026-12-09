// SPDX-License-Identifier: Apache-2.0
//! `extract="<lang>:<target>"`: a target's text from the code itself.
//!
//! | lang | a file or module | one item |
//! |---|---|---|
//! | `rust` | `src/a.rs`, `krate`, `krate::m` | `krate::m::Item`, `src/a.rs#Item` |
//! | `python` | `pkg/m.py`, `pkg.m` | `pkg.m.func`, `pkg/m.py#Class.method` |
//! | `ts` | `src/a.ts` | `src/a.ts#Name` |
//! | `go` | `./pkg` | `./pkg#Name` |
//!
//! Rust: with a nightly toolchain, rustdoc JSON settles whether `krate::…`
//! is public; without one, the source does. Either way the text is cut from
//! the source ([`crate::rust`]), so both give the same bytes.

use crate::rust::Look;
use crate::{Problem, Session};
use openwarrant_doc::sh;
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Stdio;

const PY: &str = include_str!("extract.py");
const TS: &str = include_str!("extract.js");

/// One shell word.
fn q(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn on_path(tool: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|d| d.join(tool))
        .find(|p| p.is_file())
}

fn need(tool: &str, lang: &str) -> Result<PathBuf, Problem> {
    on_path(tool).ok_or_else(|| Problem::unknown(format!("{lang}: no {tool} on PATH")))
}

/// Python modules by dotted name, from the tracked files: a file's name runs
/// up through every directory holding `__init__.py`.
pub fn python_modules(files: &[String]) -> HashMap<String, &str> {
    let mut out = HashMap::new();
    for f in files.iter().filter(|f| f.ends_with(".py")) {
        let mut segs: Vec<&str> = f.trim_end_matches(".py").split('/').collect();
        let mut from = segs.len() - 1;
        while from > 0 && files.contains(&format!("{}/__init__.py", segs[..from].join("/"))) {
            from -= 1;
        }
        if segs.last() == Some(&"__init__") {
            segs.pop();
        }
        if from < segs.len() {
            out.entry(segs[from..].join(".")).or_insert(f.as_str());
        }
    }
    out
}

/// A dotted name as its module's file and the name within it.
pub fn python_split<'a>(
    mods: &HashMap<String, &'a str>,
    dotted: &str,
) -> Option<(&'a str, String)> {
    let segs: Vec<&str> = dotted.split('.').collect();
    (1..=segs.len()).rev().find_map(|n| {
        let file = mods.get(&segs[..n].join("."))?;
        Some((*file, segs[n..].join(".")))
    })
}

/// For each (file, name): whether the file binds it; None when unsettled,
/// and for all when there is no python3.
pub fn python_has(root: &Path, pairs: &[(&str, String)]) -> Vec<Option<bool>> {
    let mut out = Vec::new();
    for chunk in pairs.chunks(200).filter(|_| on_path("python3").is_some()) {
        let args: Vec<String> = chunk.iter().flat_map(|(f, n)| [q(f), q(n)]).collect();
        let cmd = format!("python3 -I -c {} has {}", q(PY), args.join(" "));
        let said = sh(
            &cmd,
            root,
            std::time::Duration::from_secs(60),
            Some(Stdio::null()),
        );
        let said = said.map(|s| s.1).unwrap_or_default();
        let mut has: Vec<Option<bool>> = said
            .lines()
            .map(|l| match l {
                "y" => Some(true),
                "n" => Some(false),
                _ => None,
            })
            .collect();
        has.resize(chunk.len(), None);
        out.extend(has);
    }
    out.resize(pairs.len(), None);
    out
}

pub fn extract(s: &mut Session, spec: &str) -> Result<String, Problem> {
    let (lang, target) = spec
        .split_once(':')
        .filter(|(_, t)| !t.is_empty())
        .ok_or_else(|| Problem::fail("want extract=\"<lang>:<target>\""))?;
    let (path, item) = match target.split_once('#') {
        Some((p, i)) => (p, Some(i)),
        None => (target, None),
    };
    let args = |file: &str| match item {
        Some(i) => format!("{} {}", q(file), q(i)),
        None => q(file),
    };
    let missing = || Problem::fail(format!("no {target}"));
    let is_file = path.contains('/') || s.files.iter().any(|f| f == path);
    if lang != "go" && is_file && !s.files.iter().any(|f| f == path) {
        return Err(Problem::fail(format!("no tracked file {path}")));
    }
    match lang {
        "rust" if is_file => match s.rust().in_file(path, item) {
            Look::Hit(h) if h.public => Ok(show(&h)),
            Look::Hit(_) => Err(Problem::fail(format!("{target} is not public"))),
            Look::Missing => Err(missing()),
            Look::Unsure => Err(Problem::unknown(format!(
                "{target}: the source does not settle it"
            ))),
        },
        "rust" => rust(s, target),
        "python" => {
            need("python3", lang)?;
            let (file, name) = if is_file {
                (path.to_owned(), item.unwrap_or("").to_owned())
            } else {
                let mods = python_modules(&s.files);
                let (f, n) = python_split(&mods, path).ok_or_else(missing)?;
                (f.to_owned(), n)
            };
            let name = if name.is_empty() { name } else { q(&name) };
            s.command(&format!("python3 -I -c {} show {} {name}", q(PY), q(&file)))
        }
        "ts" => {
            need("node", lang)?;
            // `tsc` is `<typescript>/bin/tsc`; the API is `<typescript>/lib/typescript.js`.
            let tsc = need("tsc", lang)?.canonicalize().unwrap_or_default();
            let lib = tsc.ancestors().nth(2).map(|d| d.join("lib/typescript.js"));
            let lib = lib.filter(|l| l.is_file());
            let lib = lib.ok_or_else(|| Problem::unknown("ts: tsc on PATH has no compiler API"))?;
            let lib = q(&lib.to_string_lossy());
            s.command(&format!("node -e {} {lib} {}", q(TS), args(path)))
        }
        "go" => {
            need("go", lang)?;
            // Never fetches a toolchain or a module.
            let env = "GOTOOLCHAIN=local GOPROXY=off GOFLAGS=-mod=readonly";
            let sym = item.map(q).unwrap_or_default();
            let out = s.command(&format!("cd {} && {env} go doc . {sym}", q(path)))?;
            Ok(format!("```text\n{}\n```", out.trim()))
        }
        _ => Err(Problem::fail(format!(
            "no extractor for {lang}: rust, python, ts or go"
        ))),
    }
}

fn show(h: &crate::rust::Hit) -> String {
    match h.is_module() {
        true => format!("{}\n\n{}", h.doc, h.text),
        false => format!("```rust\n{}\n```\n\n{}", h.text, h.doc),
    }
}

fn rust(s: &mut Session, target: &str) -> Result<String, Problem> {
    let path: Vec<&str> = target.split("::").collect();
    let Some((package, _)) = s.rust().crates.get(path[0]).cloned() else {
        return Err(Problem::fail(format!("no library crate {}", path[0])));
    };
    let look = s.rust().find(target);
    let gone = Problem::fail(format!("no public {target}"));
    match (rustdoc(s, &package), look) {
        (Some(d), look) => match (item(&d, &d["root"], &path[1..], 20), look) {
            (None, _) => Err(gone),
            (Some(_), Look::Hit(h)) => Ok(show(&h)),
            // Written by a macro: rustdoc knows it, the source does not show it.
            (Some(i), _) => {
                let kind = i["inner"].as_object().and_then(|o| o.keys().next());
                let kind = kind.map_or("item", String::as_str);
                let doc = i["docs"].as_str().unwrap_or("");
                Ok(format!("```rust\n{kind} {target}\n```\n\n{doc}"))
            }
        },
        (None, Look::Hit(h)) if h.public => Ok(show(&h)),
        (None, Look::Unsure) => Err(Problem::unknown(format!(
            "rust: {target} is not in the source as written; rustdoc JSON would settle it (no nightly)"
        ))),
        (None, _) => Err(gone),
    }
}

/// The package's rustdoc JSON, when a nightly toolchain builds it. Needs a
/// Cargo.lock, so that nothing writes one.
fn rustdoc(s: &mut Session, package: &str) -> Option<std::rc::Rc<Value>> {
    if !s.docs.contains_key(package) {
        let cmd = format!(
            "export RUSTUP_AUTO_INSTALL=0; rustup toolchain list 2>/dev/null | grep -q '^nightly' || exit 1; \
             cargo +nightly rustdoc -p {} --lib --locked --color never -Z unstable-options --output-format json 2>&1",
            q(package)
        );
        let read = || {
            let (ok, said) = sh(&cmd, &s.repo.root, s.timeout, Some(Stdio::null())).ok()?;
            let file = said
                .lines()
                .find_map(|l| l.trim().strip_prefix("Generated "))?;
            let text = std::fs::read_to_string(file).ok().filter(|_| ok)?;
            serde_json::from_str(&text).ok().map(std::rc::Rc::new)
        };
        let doc = read();
        s.docs.insert(package.to_owned(), doc);
    }
    s.docs[package].clone()
}

/// The item at `path` under the item `id`, re-exports followed.
fn item<'a>(doc: &'a Value, id: &Value, path: &[&str], depth: u8) -> Option<&'a Value> {
    let get = |id: &Value| doc["index"].get(id.to_string());
    let at = get(id).filter(|_| depth > 0)?;
    let Some((name, rest)) = path.split_first() else {
        return Some(at);
    };
    let inner = at["inner"].as_object()?.values().next()?;
    let ids = |v: &'a Value| v.as_array().into_iter().flatten();
    let impls = ids(&inner["impls"]).filter_map(get);
    ids(&inner["items"])
        .chain(ids(&inner["variants"]))
        .chain(ids(&inner["kind"]["plain"]["fields"]))
        .chain(impls.flat_map(|i| ids(&i["inner"]["impl"]["items"])))
        .find_map(|id| {
            let child = get(id)?;
            match child["inner"].get("use") {
                Some(u) if u["is_glob"] == true => item(doc, &u["id"], path, depth - 1),
                Some(u) if u["name"] == *name => item(doc, &u["id"], rest, depth - 1),
                None if child["name"] == *name => item(doc, id, rest, depth - 1),
                _ => None,
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_names_split_at_their_module() {
        let files = [
            "src/pkg/__init__.py",
            "src/pkg/sub/__init__.py",
            "src/pkg/sub/m.py",
            "tool.py",
        ];
        let files = files.map(str::to_owned);
        let mods = python_modules(&files);
        assert_eq!(
            python_split(&mods, "pkg.sub.m.C.f"),
            Some(("src/pkg/sub/m.py", "C.f".into()))
        );
        assert_eq!(
            python_split(&mods, "pkg.x"),
            Some(("src/pkg/__init__.py", "x".into()))
        );
        assert_eq!(python_split(&mods, "tool.f"), Some(("tool.py", "f".into())));
        assert_eq!(python_split(&mods, "other.f"), None);
    }
}
