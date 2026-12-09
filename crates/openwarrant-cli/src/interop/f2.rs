// SPDX-License-Identifier: Apache-2.0
//! Beads, OpenSpec and Spec Kit work as Format 2.0 documents (#523).
//!
//! Two ways in, one mapping:
//! - **Read in place.** `[[import]]` in `openwarrant.toml` (`kind`, `path`)
//!   names a source that stays where it is. [`load`] hands the documents to
//!   `openwarrant_doc::work::Repo::imported`, so `war ls`, `take` and `done`
//!   treat them as open work and the duplicate and `owns` checks see them.
//!   Only OpenWarrant's own `refs/ow` record is written; the foreign files
//!   never are.
//! - **Convert once.** `war upgrade --from <kind>` ([`convert`]) writes the
//!   same documents as `work/*.md`.
//!
//! The reading and every refusal are the 1.x readers' ([`super::beads`],
//! [`super::openspec`], [`super::speckit`]); this file only maps what they
//! read.
//!
//! | source | document |
//! |---|---|
//! | Beads issue / OpenSpec change / Spec Kit feature | one document, `id` derived from the source id |
//! | its title, description | `title`, the body |
//! | each open task (a Beads issue is one) | a `[[done.prove]]` `agent` claim, or `cmd` where the task says ``run `cmd` `` |
//! | a Beads `blocks` | `after` the blocker's document |
//! | a Spec Kit `depends on` | said in the claim: a feature is one document |
//! | a ticked task, a closed issue | nothing: it is done |
//!
//! A change or feature with no open task, and an open Beads epic nothing
//! blocks, is not work and makes no document. A `blocks` on something that
//! makes no document is dropped: it is done, or a container.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use camino::{Utf8Path, Utf8PathBuf};
use openwarrant_doc::{Doc, mint_id, slug_from_title};
use toml::{Table, Value};

use super::write::Ref;
use super::{Fault, beads, openspec, speckit};

/// The kinds `[[import]]` and `war upgrade --from` take.
pub const KINDS: [&str; 3] = [beads::KIND, openspec::KIND, speckit::KIND];

/// One source to read: its kind and where it lies, as the root's path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub kind: String,
    pub path: String,
}

/// What is not a refusal-worthy type or label of a Beads issue in a 2.0
/// repository (it has no ticket profile): the built-in types, and a label
/// that is a lowercase word.
const BEADS_TYPES: [&str; 5] = ["bug", "feature", "task", "epic", "chore"];

/// `[[import]]` of the configuration, or the refusal for one that is not a
/// known kind with a path.
pub fn sources(config: &Table) -> Result<Vec<Source>, Vec<Fault>> {
    let mut out = Vec::new();
    let mut faults = Vec::new();
    let Some(list) = config.get("import") else {
        return Ok(out);
    };
    let Some(list) = list.as_array() else {
        return Err(vec![Fault::new(
            "import.config",
            "openwarrant.toml",
            0,
            "import must be an array of tables: [[import]] kind = \"beads\" path = \"...\"",
        )]);
    };
    for (n, e) in list.iter().enumerate() {
        let at = format!("openwarrant.toml [[import]] #{}", n + 1);
        let kind = e.get("kind").and_then(Value::as_str).unwrap_or("");
        let path = e.get("path").and_then(Value::as_str).unwrap_or("");
        if !KINDS.contains(&kind) {
            faults.push(Fault::new(
                "import.kind-unknown",
                &at,
                0,
                format!(
                    "kind {kind:?} is not one of {}; Beads, OpenSpec and Spec Kit are read",
                    KINDS.join(", ")
                ),
            ));
        } else if path.is_empty() {
            faults.push(Fault::new(
                "import.path-missing",
                &at,
                0,
                format!("a {kind} import needs a `path`"),
            ));
        } else {
            out.push(Source {
                kind: kind.to_owned(),
                path: path.to_owned(),
            });
        }
    }
    if faults.is_empty() {
        Ok(out)
    } else {
        Err(faults)
    }
}

/// A reply refusing with every fault named; nothing was written.
#[must_use]
pub fn refused(faults: &[Fault]) -> openwarrant_doc::verbs::Reply {
    let mut text = String::new();
    for f in faults {
        let _ = writeln!(text, "{}: {}: {}", f.rule, f.place(), f.message);
    }
    text.push_str("Nothing was written.\n");
    let rule = faults.first().map_or("import.refused", |f| f.rule);
    openwarrant_doc::verbs::Reply::not(2, rule, None, text)
}

/// Every `[[import]]` source of the configuration, read: the open work in
/// them as documents. Refused with every fault when any source does not read.
pub fn load(root: &Path, ns: &str, config: &Table) -> Result<Vec<Doc>, Vec<Fault>> {
    let mut docs = Vec::new();
    let mut faults = Vec::new();
    for s in sources(config)? {
        match read(root, ns, &s.kind, &s.path) {
            Ok((d, _)) => docs.extend(d),
            Err(f) => faults.extend(f),
        }
    }
    if faults.is_empty() {
        Ok(docs)
    } else {
        Err(faults)
    }
}

/// One item of work read from a source, before it is a document.
struct Item {
    /// `beads:<id>`, `openspec:<change>` or `speckit:<feature>`.
    source: String,
    title: String,
    body: String,
    kind: Option<String>,
    /// The claims: one per open task.
    claims: Vec<String>,
    /// Sources this waits on.
    after: Vec<String>,
    /// Where it was read, shown.
    origin: String,
}

/// `cmd` of a task that says ``run `cmd` ``.
fn command(text: &str) -> Option<String> {
    let at = text.to_ascii_lowercase().find("run `")? + 5;
    let end = text[at..].find('`')?;
    let cmd = text[at..at + end].trim();
    (!cmd.is_empty()).then(|| cmd.to_owned())
}

/// One kind's source at `path` (the root's, or absolute), as documents and
/// the warnings the readers said. Refused by the readers' rules.
pub fn read(
    root: &Path,
    ns: &str,
    kind: &str,
    path: &str,
) -> Result<(Vec<Doc>, Vec<String>), Vec<Fault>> {
    let utf8 = Utf8PathBuf::from_path_buf(root.to_path_buf()).map_err(|_| {
        vec![Fault::new(
            "import.path",
            path,
            0,
            "the repository path is not UTF-8",
        )]
    })?;
    let at: Utf8PathBuf = if Utf8Path::new(path).is_absolute() {
        path.into()
    } else {
        utf8.join(path)
    };
    let (items, warnings) = match kind {
        beads::KIND => from_beads(&utf8, &at)?,
        openspec::KIND => from_tree(&utf8, &at, kind)?,
        speckit::KIND => from_tree(&utf8, &at, kind)?,
        other => {
            return Err(vec![Fault::new(
                "import.kind-unknown",
                other,
                0,
                format!(
                    "kind {other:?} is not one of {}; Beads, OpenSpec and Spec Kit are read",
                    KINDS.join(", ")
                ),
            )]);
        }
    };
    Ok((documents(ns, items), warnings))
}

fn from_beads(root: &Utf8PathBuf, at: &Utf8Path) -> Result<(Vec<Item>, Vec<String>), Vec<Fault>> {
    let import = beads::read_with(
        root,
        at,
        &|k| {
            (!BEADS_TYPES.contains(&k)).then(|| {
                format!(
                    "type {k:?} is not one a document maps; Beads' own are {}",
                    BEADS_TYPES.join(", ")
                )
            })
        },
        &|_| None,
    )?;
    let known: BTreeSet<&str> = import.incoming.iter().map(|i| i.source.as_str()).collect();
    let mut faults = Vec::new();
    let mut items = Vec::new();
    for inc in &import.incoming {
        let open: Vec<_> = inc.items.iter().filter(|i| !i.done).collect();
        let mut after = Vec::new();
        for r in inc.items.iter().flat_map(|i| &i.after) {
            let Ref::Warrant(s) = r else { continue };
            if known.contains(s.as_str()) {
                after.push(s.clone());
            } else {
                faults.push(Fault::new(
                    "import.target-unknown",
                    &import.origin,
                    0,
                    format!(
                        "{} blocks on {s}, which is not in the input; a dangling `blocks` is \
                         refused",
                        inc.source
                    ),
                ));
            }
        }
        if open.is_empty() {
            continue;
        }
        items.push(Item {
            source: inc.source.clone(),
            title: inc.title.clone(),
            body: inc.body.clone(),
            kind: inc.kind.clone(),
            claims: open.iter().map(|i| i.text.clone()).collect(),
            after,
            origin: import.origin.clone(),
        });
    }
    if !faults.is_empty() {
        return Err(faults);
    }
    let warnings = import.warnings.iter().map(|d| d.message.clone()).collect();
    Ok((items, warnings))
}

fn from_tree(
    root: &Utf8PathBuf,
    at: &Utf8Path,
    kind: &str,
) -> Result<(Vec<Item>, Vec<String>), Vec<Fault>> {
    let (found, tree) = if kind == openspec::KIND {
        let found = openspec::locate(at);
        (found.clone(), found.map(|f| openspec::read(root, &f)))
    } else {
        let found = speckit::locate(at);
        (found.clone(), found.map(|f| speckit::read(root, &f)))
    };
    let Some(tree) = tree else {
        let (rule, what) = if kind == openspec::KIND {
            (
                "openspec.missing",
                "neither changes/ nor specs/, nor an openspec/ folder holding them",
            )
        } else {
            ("speckit.missing", "no specs/ folder, nor a feature folder")
        };
        return Err(vec![Fault::new(
            rule,
            &super::shown(root, at),
            0,
            format!("{what}, is here; this is not a {kind} folder"),
        )]);
    };
    if !tree.faults.is_empty() {
        return Err(tree.faults);
    }
    let origin = found.map_or_else(String::new, |f| super::shown(root, &f));
    let mut items = Vec::new();
    for w in &tree.warrants {
        let open: Vec<_> = w.tasks.iter().filter(|t| !t.done).collect();
        if open.is_empty() {
            continue;
        }
        let mut body = w.description.clone();
        if !w.changes.is_empty() {
            if !body.is_empty() {
                body.push_str("\n\n");
            }
            body.push_str("Requirements it changes:\n");
            for c in &w.changes {
                let _ = write!(body, "\n- {c}");
            }
        }
        let claims = open
            .iter()
            .map(|t| {
                if t.after.is_empty() {
                    t.text.clone()
                } else {
                    format!("{} (after {})", t.text, t.after.join(", "))
                }
            })
            .collect();
        items.push(Item {
            source: w.id.clone(),
            title: w.title.clone(),
            body,
            kind: None,
            claims,
            after: Vec::new(),
            origin: origin.clone(),
        });
    }
    Ok((items, Vec::new()))
}

/// The documents of `items`: ids derived from the source ids, so reading
/// again gives the same ids and the record stays attached.
fn documents(ns: &str, items: Vec<Item>) -> Vec<Doc> {
    let mut ids: BTreeMap<String, String> = BTreeMap::new();
    let mut taken = HashSet::new();
    let mut sorted: Vec<&Item> = items.iter().collect();
    sorted.sort_by(|a, b| a.source.cmp(&b.source));
    for i in sorted {
        let id = mint_id(ns, &i.source, "import", "import", &taken);
        taken.insert(id.clone());
        ids.insert(i.source.clone(), id);
    }
    items
        .iter()
        .map(|i| {
            let id = &ids[&i.source];
            let title = i.title.lines().next().unwrap_or("").trim().to_owned();
            let mut prove = Vec::new();
            for c in &i.claims {
                let mut p = Table::new();
                p.insert("claim".into(), Value::String(c.clone()));
                match command(c) {
                    Some(cmd) => p.insert("cmd".into(), Value::String(cmd)),
                    None => p.insert(
                        "agent".into(),
                        Value::String(format!("Confirm this is done: {c}")),
                    ),
                };
                prove.push(Value::Table(p));
            }
            let mut done = Table::new();
            done.insert("prove".into(), Value::Array(prove));
            let mut import = Table::new();
            import.insert("source".into(), Value::String(i.source.clone()));
            let mut ext = Table::new();
            ext.insert("import".into(), Value::Table(import));
            let mut h = Table::new();
            h.insert("id".into(), Value::String(id.clone()));
            h.insert("title".into(), Value::String(title.clone()));
            if let Some(k) = &i.kind {
                h.insert("kind".into(), Value::String(k.clone()));
            }
            let after: Vec<Value> = i
                .after
                .iter()
                .filter_map(|s| ids.get(s))
                .map(|d| Value::String(d.clone()))
                .collect();
            if !after.is_empty() {
                h.insert("after".into(), Value::Array(after));
            }
            h.insert("done".into(), Value::Table(done));
            h.insert("ext".into(), Value::Table(ext));
            let mut body = i.body.trim().to_owned();
            if !body.is_empty() {
                body.push_str("\n\n");
            }
            let _ = writeln!(body, "From {} ({}).", i.source, i.origin);
            Doc {
                slug: slug_from_title(&title),
                header: h,
                body: format!("\n{body}"),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_that_says_run_is_a_command() {
        assert_eq!(command("Smoke check: run `true`").as_deref(), Some("true"));
        assert_eq!(
            command("Run `cargo test -p x` clean").as_deref(),
            Some("cargo test -p x")
        );
        assert_eq!(command("Add the `run` flag"), None);
        assert_eq!(command("run `` nothing"), None);
    }

    #[test]
    fn imports_are_refused_by_kind_and_path() {
        let ok: Table = "[[import]]\nkind = \"beads\"\npath = \"a.jsonl\"\n"
            .parse()
            .unwrap();
        assert_eq!(sources(&ok).unwrap().len(), 1);
        for (text, rule) in [
            (
                "[[import]]\nkind = \"jira\"\npath = \"x\"\n",
                "import.kind-unknown",
            ),
            ("[[import]]\nkind = \"beads\"\n", "import.path-missing"),
            ("import = 3\n", "import.config"),
        ] {
            let t: Table = text.parse().unwrap();
            assert_eq!(sources(&t).unwrap_err()[0].rule, rule, "{text}");
        }
    }

    #[test]
    fn ids_come_from_the_source_and_after_follows_them() {
        let item = |source: &str, after: &[&str]| Item {
            source: source.to_owned(),
            title: format!("Work {source}"),
            body: String::new(),
            kind: None,
            claims: vec!["do it".to_owned()],
            after: after.iter().map(|s| (*s).to_owned()).collect(),
            origin: "x".to_owned(),
        };
        let a = documents(
            "WK",
            vec![item("beads:a", &[]), item("beads:b", &["beads:a"])],
        );
        let b = documents(
            "WK",
            vec![item("beads:b", &["beads:a"]), item("beads:a", &[])],
        );
        let id = |d: &[Doc], t: &str| {
            d.iter()
                .find(|d| d.title() == Some(t))
                .and_then(|d| d.id())
                .map(str::to_owned)
        };
        assert_eq!(id(&a, "Work beads:a"), id(&b, "Work beads:a"));
        let second = a
            .iter()
            .find(|d| d.title() == Some("Work beads:b"))
            .unwrap();
        assert_eq!(
            second.header["after"].as_array().unwrap()[0].as_str(),
            id(&a, "Work beads:a").as_deref()
        );
        assert!(a.iter().all(|d| d.validate(true).is_ok()));
    }
}
