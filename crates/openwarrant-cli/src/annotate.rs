// SPDX-License-Identifier: Apache-2.0
//! `war admin annotate <path>...`: at most one line per governed path, nothing
//! for an ungoverned one. A post-tool hook appends it to the agent's own
//! Read/Grep result, so it costs no turn and tens of bytes (#478).
//!
//! It runs on every Read and Grep, so it never loads the corpus on a hit: the
//! answer is a small index under `<git common dir>/openwarrant/annotate/`,
//! rebuilt when a watched record changes. The watch list (the warrant and ADR
//! directories and their entries, the ticket store's, the claims directory,
//! `openwarrant.toml`) rides inside the index as path, mtime and size, and a
//! hit is one read plus those stats.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use camino::{Utf8Path, Utf8PathBuf};
use serde::{Deserialize, Serialize};

use crate::repo::{RepoError, Repository};
use crate::ticket::{self, claim::git_layout, lanes};

const SCHEMA: &str = "oh.war/annotate-index/v1";

#[derive(Serialize, Deserialize, Default)]
struct Index {
    schema: String,
    root: String,
    /// (path, mtime ns, size); size and mtime 0 for a path that is absent.
    watch: Vec<(String, u64, u64)>,
    /// Resolved, non-historical pins: path to alias.
    pins: BTreeMap<String, String>,
    /// ADR source path to its line.
    adrs: BTreeMap<String, String>,
    claims: Vec<Held>,
}

#[derive(Serialize, Deserialize)]
struct Held {
    who: String,
    workspace: String,
    paths: Vec<String>,
    lease_until: Option<u64>,
    lane: Option<LaneOf>,
}

#[derive(Serialize, Deserialize)]
struct LaneOf {
    name: String,
    paths: Vec<String>,
}

fn stat(p: &Path) -> (u64, u64) {
    fs::metadata(p).map_or((0, 0), |m| {
        let t = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| u64::try_from(d.as_nanos()).unwrap_or(0));
        (t, m.len())
    })
}

/// `dir` itself and each entry in it.
fn watch_dir(out: &mut Vec<(String, u64, u64)>, dir: &Path, entries: bool) {
    let push = |out: &mut Vec<_>, p: &Path| {
        let (t, s) = stat(p);
        out.push((p.to_string_lossy().into_owned(), t, s));
    };
    push(out, dir);
    if entries && let Ok(rd) = fs::read_dir(dir) {
        let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        v.sort();
        for p in v {
            push(out, &p);
        }
    }
}

fn fresh(ix: &Index) -> bool {
    ix.schema == SCHEMA
        && ix.watch.iter().all(|(p, t, s)| {
            let (nt, ns) = stat(Path::new(p));
            nt == *t && ns == *s
        })
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn adr_line(alias: &str, body: &str) -> Option<String> {
    use openwarrant_core::adr_amendments::{self as am, Standing};
    let doc = am::parse(body);
    if doc.amendments.is_empty() {
        return None;
    }
    let mut live: Vec<&am::Amendment> = Vec::new();
    let mut dead: Vec<String> = Vec::new();
    let mut proposed: Vec<String> = Vec::new();
    for a in &doc.amendments {
        match doc.standing_of_amendment(a.n) {
            Some(Standing::InForce { .. }) => live.push(a),
            Some(Standing::Proposed) => proposed.push(format!("am-{}", a.n)),
            Some(Standing::SupersededBy(by)) => dead.push(format!("am-{} by am-{by}", a.n)),
            _ => {}
        }
    }
    live.sort_by(|a, b| (&b.date, b.n).cmp(&(&a.date, a.n)));
    let mut names: Vec<String> = Vec::new();
    if doc.current_rule.is_some() {
        names.push("Current rule".to_owned());
    }
    let more = live.len().saturating_sub(8);
    names.extend(live.iter().take(8).map(|a| format!("am-{}", a.n)));
    if names.is_empty() {
        names.push("base text".to_owned());
    }
    let mut line = format!("in force: {}", names.join(" + "));
    if more > 0 {
        line.push_str(&format!(" +{more} more"));
    }
    if !dead.is_empty() {
        let extra = dead.len().saturating_sub(3);
        dead.truncate(3);
        line.push_str(&format!("; superseded: {}", dead.join(", ")));
        if extra > 0 {
            line.push_str(&format!(" +{extra}"));
        }
    }
    if !proposed.is_empty() {
        line.push_str(&format!("; proposed: {}", proposed.join(", ")));
    }
    line.push_str(&format!("; war context {alias}"));
    Some(line)
}

fn build(repo: &Repository, root: &Utf8Path) -> Result<Index, RepoError> {
    let mut ix = Index {
        schema: SCHEMA.to_owned(),
        root: root.to_string(),
        ..Index::default()
    };
    for p in crate::pins::list(repo, true)?.pins {
        if !p.historical {
            ix.pins.entry(p.path).or_insert(p.warrant);
        }
    }
    for a in repo.load_adrs()?.records {
        if let Some(l) = adr_line(&a.local_alias, &a.body) {
            ix.adrs.insert(a.source.clone(), l);
        }
    }
    let mut lane_claims = false;
    if let Ok(store) = ticket::Store::open(repo, None) {
        let at = now();
        let claims = store.claims().unwrap_or_default();
        let live: Vec<_> = claims
            .values()
            .flatten()
            .filter(|c| c.coordination.is_some() && c.reserves(at))
            .collect();
        if !live.is_empty() {
            let tickets = store.load_all().map(|(t, _)| t).unwrap_or_default();
            let all = lanes::all(&tickets);
            for c in live {
                let Some(co) = c.coordination.as_deref() else {
                    continue;
                };
                let lane = tickets
                    .iter()
                    .find(|t| t.id() == c.ticket)
                    .and_then(|t| lanes::lane_of(&all, t))
                    .map(|l| {
                        let mut paths = lanes::lane_paths(&store, l);
                        paths.extend([
                            ".openwarrant/**".to_owned(),
                            format!("{}/**", crate::subject::WORK_ROOT),
                            format!("{}/**", store.rel(&store.dir)),
                        ]);
                        LaneOf {
                            name: l.name().to_owned(),
                            paths,
                        }
                    });
                lane_claims |= lane.is_some();
                ix.claims.push(Held {
                    who: if co.display_name.is_empty() {
                        c.actor.clone()
                    } else {
                        co.display_name.clone()
                    },
                    workspace: co.workspace.clone(),
                    paths: co.paths.clone(),
                    lease_until: c.lease_until_unix,
                    lane,
                });
            }
        }
        watch_dir(&mut ix.watch, store.claims_dir.as_std_path(), false);
        watch_dir(&mut ix.watch, store.dir.as_std_path(), lane_claims);
    }
    let w = &mut ix.watch;
    // A different build may word the lines differently.
    if let Ok(exe) = std::env::current_exe() {
        let (t, sz) = stat(&exe);
        w.push((exe.to_string_lossy().into_owned(), t, sz));
    }
    w.push({
        let p = root.join("openwarrant.toml");
        let (t, s) = stat(p.as_std_path());
        (p.to_string(), t, s)
    });
    watch_dir(w, repo.warrants_dir().as_std_path(), true);
    watch_dir(w, repo.adr_atoms_dir().as_std_path(), true);
    Ok(ix)
}

fn find_root(from: &Utf8Path) -> Option<Utf8PathBuf> {
    from.ancestors()
        .find(|d| d.join("openwarrant.toml").is_file())
        .map(Utf8Path::to_owned)
}

/// The path relative to `root`, lexically, or `None` outside it.
fn relative(root: &Utf8Path, cwd: &Utf8Path, given: &str) -> Option<String> {
    let abs = if Utf8Path::new(given).is_absolute() {
        Utf8PathBuf::from(given)
    } else {
        cwd.join(given)
    };
    let mut parts: Vec<&str> = Vec::new();
    for c in abs.components() {
        match c.as_str() {
            "." | "/" => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let norm = format!("/{}", parts.join("/"));
    let r = Utf8Path::new(&norm).strip_prefix(root).ok()?;
    (!r.as_str().is_empty()).then(|| r.to_string())
}

fn lines(ix: &Index, toplevel: &str, rel: &str) -> Option<String> {
    if let Some(l) = ix.adrs.get(rel) {
        return Some(l.clone());
    }
    if let Some(a) = ix.pins.get(rel) {
        return Some(format!("pinned by {a}; edits need a signed correction"));
    }
    let at = now();
    for c in ix.claims.iter().filter(|c| c.workspace == toplevel) {
        if let Some(l) = &c.lane
            && c.lease_until.is_none_or(|e| at < e)
            && !l.paths.iter().any(|g| lanes::matches(g, rel))
        {
            let dir = Utf8Path::new(rel).parent().map_or("", Utf8Path::as_str);
            let glob = if dir.is_empty() {
                rel.to_owned()
            } else {
                format!("{dir}/**")
            };
            return Some(format!(
                "lane {0} doesn't own this; war plan lane widen {0} {glob}",
                l.name
            ));
        }
    }
    for c in ix.claims.iter().filter(|c| c.workspace != toplevel) {
        if c.paths.iter().any(|g| g != "**" && lanes::matches(g, rel))
            && Path::new(&c.workspace).is_dir()
        {
            let dir = Utf8Path::new(&c.workspace).file_name().unwrap_or("?");
            return Some(format!("claimed by {} ({dir})", c.who));
        }
    }
    None
}

/// What `war admin annotate` prints: one `(path, line)` per governed path.
///
/// # Errors
/// A cold build that cannot read the corpus; the caller stays silent.
pub fn run(paths: &[String]) -> Result<Vec<(String, String)>, RepoError> {
    let cwd =
        Utf8PathBuf::from_path_buf(std::env::current_dir().unwrap_or_default()).unwrap_or_default();
    let Some(root) = find_root(&cwd) else {
        return Ok(Vec::new());
    };
    let layout = git_layout(&root);
    let (toplevel, cache) = match &layout {
        Some(l) => {
            let h = root
                .as_str()
                .bytes()
                .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                    (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
                });
            (
                l.toplevel.to_string(),
                Some(
                    l.common_dir
                        .join(format!("openwarrant/annotate/{h:016x}.json")),
                ),
            )
        }
        None => (root.to_string(), None),
    };
    let cached = cache
        .as_ref()
        .and_then(|c| fs::read(c).ok())
        .and_then(|b| serde_json::from_slice::<Index>(&b).ok())
        .filter(|ix| ix.root == root.as_str() && fresh(ix));
    let ix = match cached {
        Some(ix) => ix,
        None => {
            let repo = Repository::open(root.clone())?;
            let ix = build(&repo, &root)?;
            if let Some(c) = &cache
                && let Some(dir) = c.parent()
                && fs::create_dir_all(dir).is_ok()
                && let Ok(b) = serde_json::to_vec(&ix)
            {
                let tmp = c.with_extension(format!("{}.tmp", std::process::id()));
                if fs::write(&tmp, b).is_ok() && fs::rename(&tmp, c).is_err() {
                    let _ = fs::remove_file(&tmp);
                }
            }
            ix
        }
    };
    Ok(paths
        .iter()
        .filter_map(|p| {
            let rel = relative(&root, &cwd, p)?;
            lines(&ix, &toplevel, &rel).map(|l| (p.clone(), l))
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_adr_without_amendments_is_silent() {
        assert_eq!(adr_line("OW-ADR-1", "# ADR\n\n## Decision\n\nx\n"), None);
    }

    #[test]
    fn a_proposed_amendment_is_not_in_force() {
        let body = "# ADR\n\n## Decision\n\nx\n\n## Amendment 1: y\n\nz\n";
        let line = adr_line("OW-ADR-1", body).unwrap();
        assert!(
            line.starts_with("in force: base text; proposed: am-1"),
            "{line}"
        );
    }

    #[test]
    fn paths_resolve_lexically_inside_the_root_only() {
        let root = Utf8Path::new("/r");
        let cwd = Utf8Path::new("/r/sub");
        assert_eq!(relative(root, cwd, "a.rs").as_deref(), Some("sub/a.rs"));
        assert_eq!(relative(root, cwd, "../b/c.rs").as_deref(), Some("b/c.rs"));
        assert_eq!(relative(root, cwd, "/r/d.rs").as_deref(), Some("d.rs"));
        assert_eq!(relative(root, cwd, "/elsewhere/d.rs"), None);
        assert_eq!(relative(root, cwd, "../../x"), None);
    }

    #[test]
    fn a_lane_owner_outside_its_paths_is_told_and_inside_is_not() {
        let ix = Index {
            claims: vec![Held {
                who: "me".into(),
                workspace: "/w".into(),
                paths: vec![],
                lease_until: None,
                lane: Some(LaneOf {
                    name: "api".into(),
                    paths: vec!["src/api/**".into()],
                }),
            }],
            ..Index::default()
        };
        assert_eq!(lines(&ix, "/w", "src/api/a.rs"), None);
        assert_eq!(
            lines(&ix, "/w", "src/db/d.rs").as_deref(),
            Some("lane api doesn't own this; war plan lane widen api src/db/**")
        );
        // Another workspace's lane claim says nothing about this one.
        assert_eq!(lines(&ix, "/other", "src/db/d.rs"), None);
    }
}
