// SPDX-License-Identifier: Apache-2.0
//! What `war check` leaves out of stale references (FORMAT-2.0 §12.2 item 4).
//!
//! Some committed markdown keeps the meaning it was written with: rewriting
//! its references would falsify it. `war check` reads none of these files:
//! - **history**, every path `openwarrant.toml [check] history` names (a glob,
//!   or a file or directory). `war upgrade` writes the 1.x items it kept;
//! - **generated views**: a path with a `generated/` directory in it, or one
//!   `.gitattributes` marks `linguist-generated`;
//! - **vendored trees**: a path under `vendor/`, `third_party/` or
//!   `third-party/` at any depth, or one marked `linguist-vendored`;
//! - **test data**, under `fixtures/` or `testdata/`, and **changelogs**
//!   (`CHANGELOG.md`), which name files as they were.
//!
//! A reference that names a path git ignores is a build output (`target/…`)
//! that exists only after a build, and is no reference either.

use crate::dup::path_in;
use crate::work::Repo;
use crate::{Refusal, str_list};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

const KEPT_DIRS: &[&str] = &[
    "generated",
    "vendor",
    "third_party",
    "third-party",
    "fixtures",
    "testdata",
];
const ATTRS: &[&str] = &["linguist-generated", "linguist-vendored"];

/// `openwarrant.toml [check] history`.
pub fn configured(repo: &Repo) -> Vec<String> {
    let check = repo.config.get("check").and_then(|v| v.as_table());
    str_list(check.and_then(|t| t.get("history")))
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// The files of `files` whose references `war check` reads, and how many it
/// left out.
pub fn live(repo: &Repo, files: Vec<String>) -> Result<(Vec<String>, usize), Refusal> {
    let history = configured(repo);
    let marked = marked(repo, &files)?;
    let total = files.len();
    let kept = |f: &String| {
        f.split('/').rev().skip(1).any(|d| KEPT_DIRS.contains(&d))
            || f.rsplit('/').next() == Some("CHANGELOG.md")
            || history.iter().any(|h| path_in(h, f))
            || marked.contains(f.as_str())
    };
    let live: Vec<String> = files.into_iter().filter(|f| !kept(f)).collect();
    let left = total - live.len();
    Ok((live, left))
}

/// The files `.gitattributes` marks generated or vendored.
fn marked(repo: &Repo, files: &[String]) -> Result<HashSet<String>, Refusal> {
    let stdin = files.join("\0");
    let args = [&["check-attr", "-z", "--stdin"], ATTRS].concat();
    let out = repo.git.run(&args, Some(stdin.as_bytes()))?;
    // `-z` output is path NUL attribute NUL value NUL, repeated.
    let fields: Vec<&str> = out.split('\0').collect();
    Ok(fields
        .chunks(3)
        .filter(|c| c.len() == 3 && matches!(c[2], "set" | "true"))
        .map(|c| c[0].to_owned())
        .collect())
}

/// Of `paths` (repository-relative), the ones git ignores.
pub fn ignored(repo: &Repo, paths: &[&str]) -> Result<HashSet<String>, Refusal> {
    if paths.is_empty() {
        return Ok(HashSet::new());
    }
    let stdin = paths.join("\0");
    let args = ["check-ignore", "-z", "--stdin", "--no-index"];
    // Exit 1 means none is ignored.
    let out = repo.git.output(&args, Some(stdin.as_bytes()))?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Every tracked file by each proper path suffix that still has a directory
/// in it (`tests/a.rs` for `crates/x/tests/a.rs`): a code span may name a
/// file from its crate or package, as a reader would. The first file in index
/// order wins.
pub fn tails(tracked: &[String]) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for f in tracked {
        let cuts: Vec<usize> = f.match_indices('/').map(|(i, _)| i).collect();
        for i in cuts.iter().take(cuts.len().saturating_sub(1)) {
            out.entry(f[i + 1..].to_owned())
                .or_insert_with(|| f.clone());
        }
    }
    out
}

/// `war init` in a repository with a past: every file whose references are
/// already stale is kept as `[check] history`, so the first `war check`
/// speaks of new work only. Returns how many files, and writes nothing when
/// there are none.
pub fn baseline(root: &Path) -> Result<usize, Refusal> {
    let repo = Repo::open(root)?;
    let (stale, _, _) = crate::refs::found(&repo, &[], &[], None)?;
    let files: BTreeSet<&str> = stale.iter().map(|s| s.file.as_str()).collect();
    if files.is_empty() {
        return Ok(0);
    }
    let path = root.join(crate::work::CONFIG);
    let io = |e: std::io::Error| Refusal::new("init.io", e.to_string());
    let mut d: toml_edit::DocumentMut = std::fs::read_to_string(&path)
        .map_err(io)?
        .parse()
        .map_err(|e: toml_edit::TomlError| Refusal::new("init.config", e.to_string()))?;
    let mut list = toml_edit::Array::new();
    for f in &files {
        list.push(*f);
        list.set_trailing_comma(true);
    }
    for v in list.iter_mut() {
        v.decor_mut().set_prefix("\n    ");
    }
    list.set_trailing("\n");
    let mut t = toml_edit::Table::new();
    t.decor_mut().set_prefix(
        "\n# Files whose references were already stale when OpenWarrant was set up\n\
         # (FORMAT-2.0 §12.2): `war check` keeps them as history.\n",
    );
    t["history"] = toml_edit::value(list);
    d["check"] = toml_edit::Item::Table(t);
    std::fs::write(&path, d.to_string()).map_err(io)?;
    Ok(files.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tails_name_a_file_by_each_suffix() {
        let t = tails(&["crates/x/tests/a.rs".into(), "b.rs".into()]);
        assert_eq!(
            t.get("tests/a.rs").map(String::as_str),
            Some("crates/x/tests/a.rs")
        );
        assert_eq!(
            t.get("x/tests/a.rs").map(String::as_str),
            Some("crates/x/tests/a.rs")
        );
        assert!(!t.contains_key("a.rs"));
        assert!(!t.contains_key("b.rs"));
        assert!(!t.contains_key("crates/x/tests/a.rs"));
    }
}
