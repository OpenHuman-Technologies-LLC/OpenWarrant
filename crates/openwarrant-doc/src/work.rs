// SPDX-License-Identifier: Apache-2.0
//! A 2.0 repository (§3.1, §11): its configuration, its open documents and
//! what the record says about them. The verbs ([`crate::verbs`]) stand on this.
//!
//! A repository is on 2.0 when `openwarrant.toml` says `[project] format = 2`.
//! Open documents are read from this checkout's work directory and from the
//! tip of every local `work/<id>` branch (§3.1, §7.2); a document whose record
//! holds a closing event is not open, wherever its file still lies.

use crate::git::Git;
use crate::record::{self, Event};
use crate::{Doc, Refusal, refuse, sign, str_list};
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use toml::{Table, Value};

pub const CONFIG: &str = "openwarrant.toml";

/// The nearest ancestor of `start` (itself included) holding `openwarrant.toml`.
pub fn find_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|d| d.join(CONFIG).is_file())
        .map(Path::to_path_buf)
}

/// Whether a configuration's text puts the repository on 2.0:
/// `[project] format = 2` (or `"2"`). Cheap on a 1.x file: one substring test.
pub fn is_format2_text(text: &str) -> bool {
    if !text.contains("format") {
        return false;
    }
    let Ok(t) = text.parse::<Table>() else {
        return false;
    };
    let format = t.get("project").and_then(|p| p.get("format"));
    matches!(format, Some(Value::Integer(2))) || format.and_then(Value::as_str) == Some("2")
}

/// Whether the repository at `root` is on 2.0.
pub fn is_format2(root: &Path) -> bool {
    std::fs::read_to_string(root.join(CONFIG)).is_ok_and(|t| is_format2_text(&t))
}

/// A 2.0 repository: one checkout of it.
pub struct Repo {
    pub root: PathBuf,
    pub git: Git,
    pub config: Table,
    /// How a harness session's usage is read ([`crate::usage`]); None reads
    /// none.
    pub usage: Option<crate::usage::Reader>,
    /// How big a harness session's context is now ([`crate::usage::Context`]).
    pub context: Option<crate::usage::Context>,
    /// Documents read from another tool's files, kept where they are (#523):
    /// open beside `work/*.md`, never written. The reader of those files
    /// lives in the CLI; this is the seam it hands them through.
    pub imported: Vec<Doc>,
    /// Run once `war take --worktree` has added a worktree, with its path:
    /// the CLI seeds its build dir there. Never fails the take.
    pub on_worktree: Option<fn(&std::path::Path)>,
    /// Starts a blind verifier detached (`war hook verify`, [`crate::job`]);
    /// None runs it inside the call.
    pub verify_start: Option<crate::job::Starter>,
    /// How long one call may wait for a detached verifier before it says the
    /// verifier is still running: the caller's limit ([`crate::ask::wait_secs`]).
    pub wait: std::time::Duration,
}

/// An open document and where it was read.
#[derive(Debug, Clone)]
pub struct Open {
    pub doc: Doc,
    /// `work/<slug>.md`, relative to a checkout's root.
    pub rel: String,
    /// True when the file is in this checkout's working tree.
    pub here: bool,
    /// The `work/<id>` branch it was read from, when not from this checkout.
    pub branch: Option<String>,
    /// Read from another tool's files ([`Repo::imported`]): no file of ours
    /// to rewrite, remove or validate.
    pub foreign: bool,
}

/// Work files that do not read, by path, with why.
pub type Faults = Vec<(String, Refusal)>;

/// What the record holds, read once: the live chains and the archived ids
/// with their chain heads (§8.1, §8.3).
pub struct Index {
    pub chains: HashSet<String>,
    /// Archived id to chain head, newest first in `order`.
    pub archived: BTreeMap<String, String>,
    pub order: Vec<String>,
}

impl Repo {
    pub fn open(root: &Path) -> Result<Repo, Refusal> {
        let text = std::fs::read_to_string(root.join(CONFIG))
            .or_else(|e| refuse("repo.config", format!("{CONFIG}: {e}")))?;
        let config: Table = text
            .parse()
            .or_else(|e| refuse("repo.config", format!("{CONFIG}: {e}")))?;
        Ok(Repo {
            root: root.to_path_buf(),
            git: Git::new(root),
            config,
            usage: None,
            context: None,
            imported: Vec::new(),
            on_worktree: None,
            verify_start: None,
            wait: std::time::Duration::from_secs(crate::ask::MAX_WAIT_SECS),
        })
    }

    fn project(&self, key: &str) -> Option<&str> {
        self.config.get("project")?.get(key)?.as_str()
    }
    /// `[project] namespace`; `WK` when unset.
    pub fn ns(&self) -> &str {
        self.project("namespace").unwrap_or("WK")
    }
    /// `[project] work_dir`; `work` when unset (§3.1).
    pub fn work_dir(&self) -> &str {
        self.project("work_dir").unwrap_or("work")
    }
    pub fn signers(&self) -> sign::Signers {
        sign::signers(&self.config)
    }
    /// `[limits] deny` of the repository (§11.1).
    pub fn deny(&self) -> Vec<&str> {
        str_list(self.config.get("limits").and_then(|l| l.get("deny")))
    }

    /// Write a full report under `<common git dir>/ow/reports/`, for a
    /// refusal that names only the first few of its findings. Its path, as
    /// the refusal shows it: from the root when it lies inside.
    pub fn report(&self, name: &str, text: &str) -> Result<String, Refusal> {
        let file = self.git.local_dir("reports")?.join(name);
        std::fs::write(&file, text).or_else(|e| refuse("report.io", format!("{name}: {e}")))?;
        let shown = file.strip_prefix(&self.root).unwrap_or(&file);
        Ok(shown.display().to_string())
    }

    /// The tracked files matching `specs` (git pathspecs), in order.
    pub fn tracked(&self, specs: &[&str]) -> Result<Vec<String>, Refusal> {
        let args = [&["ls-files", "-z", "--"], specs].concat();
        let listed = self.git.run(&args, None)?;
        let files = listed.split('\0').filter(|f| !f.is_empty());
        Ok(files.map(str::to_owned).collect())
    }

    /// An id as written, or a bare code (`7K3Q`) in this namespace (§5.1).
    pub fn full_id(&self, s: &str) -> String {
        if s.contains('-') {
            s.to_ascii_uppercase()
        } else {
            format!("{}-{}", self.ns(), s.to_ascii_uppercase())
        }
    }

    pub fn index(&self) -> Result<Index, Refusal> {
        // The acceptance ledger's chain is a requirement document read in
        // place, not work (§12.1).
        let ledger = crate::accept::config(&self.config)
            .and_then(Result::ok)
            .map(|c| c.id);
        let refs = self
            .git
            .run(&["for-each-ref", "--format=%(refname)", "refs/ow/"], None)?;
        let chains = refs
            .lines()
            .filter_map(|r| r.strip_prefix("refs/ow/"))
            .filter(|r| *r != "archive" && Some(*r) != ledger.as_deref())
            .map(str::to_owned)
            .collect();
        let (mut archived, mut order) = (BTreeMap::new(), Vec::new());
        for (id, head) in record::archive(&self.git)? {
            // Newest first: a later fold of the same id is the one that counts.
            if let Entry::Vacant(e) = archived.entry(id) {
                order.push(e.key().clone());
                e.insert(head);
            }
        }
        Ok(Index {
            chains,
            archived,
            order,
        })
    }

    /// The last event of each archived chain, newest first, at most `limit`:
    /// how `war log` and the similarity check read finished work.
    pub fn finished(&self, idx: &Index, limit: usize) -> Result<Vec<(String, Event)>, Refusal> {
        let ids: Vec<&String> = idx.order.iter().take(limit).collect();
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let mut args = vec!["log", "--no-walk=unsorted", "-z", "--format=%B"];
        args.extend(ids.iter().map(|id| idx.archived[*id].as_str()));
        let out = self.git.run(&args, None)?;
        Ok(ids
            .into_iter()
            .zip(out.split('\0'))
            .map(|(id, msg)| (id.clone(), Event::parse(msg.trim_start_matches('\n'))))
            .collect())
    }

    /// Every open document: this checkout's work directory first, then each
    /// `work/<id>` branch tip, the first reading of an id winning. Files that
    /// do not read are returned beside them, for `war check`.
    pub fn open_docs(&self, idx: &Index) -> Result<(Vec<Open>, Faults), Refusal> {
        let (mut docs, mut faults) = (Vec::new(), Vec::new());
        let mut seen = HashSet::new();
        let dir = self.root.join(self.work_dir());
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "md"))
            .collect();
        files.sort();
        for p in files {
            let rel = format!(
                "{}/{}",
                self.work_dir(),
                p.file_name().unwrap_or_default().to_string_lossy()
            );
            match Doc::read(&p) {
                Ok(doc) => {
                    if let Some(id) = doc.id() {
                        seen.insert(id.to_owned());
                    }
                    docs.push(Open {
                        doc,
                        rel,
                        here: true,
                        branch: None,
                        foreign: false,
                    });
                }
                Err(r) => faults.push((rel, r)),
            }
        }
        for doc in &self.imported {
            let Some(id) = doc.id() else { continue };
            if seen.insert(id.to_owned()) {
                docs.push(Open {
                    rel: format!(
                        "import:{}",
                        doc.header
                            .get("ext")
                            .and_then(|e| e.get("import")?.get("source")?.as_str())
                            .unwrap_or(&doc.slug)
                    ),
                    doc: doc.clone(),
                    here: true,
                    branch: None,
                    foreign: true,
                });
            }
        }
        let branches = self.git.run(
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                "refs/heads/work/",
            ],
            None,
        )?;
        let wd = format!("{}/", self.work_dir());
        for branch in branches.lines() {
            let ls = self.git.run(&["ls-tree", "-z", branch, "--", &wd], None)?;
            let entries: Vec<(&str, &str)> = ls
                .split('\0')
                .filter_map(|e| {
                    let (meta, path) = e.split_once('\t')?;
                    let oid = meta.split(' ').nth(2)?;
                    path.ends_with(".md").then_some((oid, path))
                })
                .collect();
            if entries.is_empty() {
                continue;
            }
            let texts = self.git.blobs(entries.iter().map(|e| e.0))?;
            for ((_, path), text) in entries.iter().zip(texts) {
                let Ok(mut doc) = Doc::parse(&text) else {
                    continue;
                };
                let Some(id) = doc.id().map(str::to_owned) else {
                    continue;
                };
                if !seen.insert(id) {
                    continue;
                }
                let stem = Path::new(path).file_stem().unwrap_or_default();
                doc.slug = stem.to_string_lossy().into_owned();
                docs.push(Open {
                    doc,
                    rel: (*path).to_owned(),
                    here: false,
                    branch: Some(branch.to_owned()),
                    foreign: false,
                });
            }
        }
        // Closed work is not open, wherever its file still lies.
        let mut open = Vec::new();
        for o in docs {
            let Some(id) = o.doc.id() else {
                open.push(o);
                continue;
            };
            if idx.archived.contains_key(id) && !idx.chains.contains(id) {
                continue;
            }
            if idx.chains.contains(id) && record::closing(&record::events(&self.git, id)?).is_some()
            {
                continue;
            }
            open.push(o);
        }
        Ok((open, faults))
    }

    /// Every id in the tree or the record: what a new id must not equal (§5.1).
    pub fn taken_ids(&self, idx: &Index, open: &[Open]) -> HashSet<String> {
        let mut ids: HashSet<String> = idx.chains.iter().cloned().collect();
        ids.extend(idx.archived.keys().cloned());
        ids.extend(open.iter().filter_map(|o| o.doc.id().map(str::to_owned)));
        ids
    }
}

/// `YYYY-MM-DDTHH:MM:SSZ` for Unix seconds (§8.2 `at:`).
pub fn utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

/// The Unix seconds of a [`utc`] time.
pub fn unix(at: &str) -> Option<u64> {
    let t: toml::value::Datetime = at.parse().ok()?;
    let (d, t) = (t.date?, t.time?);
    let (m, day) = (i64::from(d.month), i64::from(d.day));
    let y = i64::from(d.year) - i64::from(m <= 2);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + day - 1;
    let days = y * 365 + y / 4 - y / 100 + y / 400 + doy - 719_468;
    let secs =
        i64::from(t.hour) * 3600 + i64::from(t.minute) * 60 + i64::from(t.second.unwrap_or(0));
    u64::try_from(days * 86_400 + secs).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format2_is_read_from_project_format() {
        assert!(is_format2_text("[project]\nformat = 2\n"));
        assert!(is_format2_text("[project]\nname = \"x\"\nformat = \"2\"\n"));
        assert!(!is_format2_text("[project]\nformat = 1\n"));
        assert!(!is_format2_text("[project]\nname = \"x\"\n"));
        assert!(
            !is_format2_text("format = 2\n"),
            "only [project] format counts"
        );
    }

    #[test]
    fn utc_dates() {
        for s in [0, 951_782_399, 951_782_400, 1_796_601_970, 4_102_444_800] {
            assert_eq!(unix(&utc(s)), Some(s), "{}", utc(s));
        }
        assert_eq!(unix("yesterday"), None);
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_796_494_924), "2026-12-05T18:22:04Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
    }
}
