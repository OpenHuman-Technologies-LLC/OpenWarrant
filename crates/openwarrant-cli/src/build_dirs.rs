// SPDX-License-Identifier: Apache-2.0
//! One build dir per checkout, deps shared (#474, OW-ADR-0037 amendment).
//!
//! Cargo names a workspace member's artifacts from its path relative to the
//! workspace root and judges them fresh by mtime, so two checkouts of one
//! workspace sharing a build dir link each other's crates. `{worktree}` in
//! `CARGO_BUILD_BUILD_DIR` (or `CARGO_TARGET_DIR`) gives each checkout its
//! own dir under one root. `war start --worktree` seeds a new one from the
//! main checkout's (`war admin seed`) with the third-party units only: their
//! outputs hard-linked (rustc replaces an output by rename, so a rebuild
//! breaks the link and never writes through it), their small metadata
//! copied with its mtime. Workspace members, named by `cargo metadata` when
//! the seed was built, are never carried over; they build in each checkout.

use std::collections::BTreeSet;
use std::io;

use camino::{Utf8Path, Utf8PathBuf};

/// The variables whose value is a cargo build or target dir.
pub const VARS: [&str; 2] = ["CARGO_BUILD_BUILD_DIR", "CARGO_TARGET_DIR"];
/// Expands to the checkout's own name: `<dir name>-<8 hex of its path>`.
pub const PLACEHOLDER: &str = "{worktree}";
/// Cargo's own per-workspace templates: also one dir per checkout.
const CARGO_PER_WORKSPACE: [&str; 2] = ["{workspace-path-hash}", "{workspace-root}"];
/// The unit directories of a cargo profile dir.
const UNIT_DIRS: [&str; 4] = ["deps", ".fingerprint", "build", "examples"];

/// `{worktree}` for `checkout`: its directory name and a hash of its path.
#[must_use]
pub fn id(checkout: &Utf8Path) -> String {
    let path = checkout
        .canonicalize_utf8()
        .unwrap_or_else(|_| checkout.to_owned());
    let name: String = path
        .file_name()
        .unwrap_or("root")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    let hash = openwarrant_compiler::sha256_hex(path.as_str().as_bytes());
    format!("{name}-{}", &hash[..8])
}

fn is_id(name: &str) -> bool {
    name.rsplit_once('-').is_some_and(|(n, h)| {
        !n.is_empty() && h.len() == 8 && h.bytes().all(|b| b.is_ascii_hexdigit())
    })
}

/// A build-dir value every checkout expands to the same dir.
#[must_use]
pub fn is_shared_value(raw: &str) -> bool {
    !raw.contains(PLACEHOLDER) && !CARGO_PER_WORKSPACE.iter().any(|t| raw.contains(t))
}

/// The workspace members' package and target names, `-` as `_`, from
/// `cargo metadata` in `dir` with `vars`.
pub fn members(dir: &Utf8Path, vars: &[(String, String)]) -> Result<Vec<String>, String> {
    let mut command = std::process::Command::new("cargo");
    command
        .args([
            "metadata",
            "--no-deps",
            "--format-version",
            "1",
            "--offline",
        ])
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    for (k, v) in vars {
        command.env(k, v);
    }
    let out = command
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata exited {}", out.status));
    }
    members_of(&out.stdout)
}

fn members_of(json: &[u8]) -> Result<Vec<String>, String> {
    let v: serde_json::Value =
        serde_json::from_slice(json).map_err(|e| format!("cargo metadata: {e}"))?;
    let packages = v["packages"]
        .as_array()
        .ok_or("cargo metadata: no packages")?;
    let mut names = BTreeSet::new();
    for p in packages {
        if let Some(n) = p["name"].as_str() {
            names.insert(n.replace('-', "_"));
        }
        for t in p["targets"].as_array().into_iter().flatten() {
            if let Some(n) = t["name"].as_str() {
                names.insert(n.replace('-', "_"));
            }
        }
    }
    if names.is_empty() {
        return Err("cargo metadata: no members".into());
    }
    Ok(names.into_iter().collect())
}

/// Whether a unit entry (`libfoo-<hash>.rlib`, `foo-<hash>`, `foo-bar-<hash>/`,
/// an uplifted `foo` or `libfoo.rlib`) belongs to one of `members`.
fn is_member(entry: &str, members: &BTreeSet<String>) -> bool {
    let base = entry.split('.').next().unwrap_or(entry);
    let base = match base.rsplit_once('-') {
        Some((n, h)) if h.len() >= 8 && h.bytes().all(|b| b.is_ascii_hexdigit()) => n,
        _ => base,
    };
    let stem = base.replace('-', "_");
    members.contains(&stem)
        || stem
            .strip_prefix("lib")
            .is_some_and(|s| members.contains(s))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Seeded {
    pub linked: usize,
    pub copied: usize,
}

/// Seed `dest` (absent) from `src`: the third-party units of every profile
/// dir, outputs in `deps/` and `examples/` hard-linked, everything else
/// copied with its mtime; members and `incremental/` left out. Built beside
/// `dest` and renamed into place; `dest` already there is left alone.
pub fn seed_into(src: &Utf8Path, dest: &Utf8Path, members: &[String]) -> io::Result<Seeded> {
    let members: BTreeSet<String> = members.iter().cloned().collect();
    let parent = dest.parent().unwrap_or(dest);
    std::fs::create_dir_all(parent)?;
    let temp = parent.join(format!(
        ".{}.seeding-{}",
        dest.file_name().unwrap_or("dir"),
        std::process::id()
    ));
    let mut done = Seeded::default();
    let made = std::fs::create_dir(&temp)
        .and_then(|()| walk(src, &temp, Kind::Plain, &members, &mut done));
    let made = made.and_then(|()| match std::fs::rename(&temp, dest) {
        Ok(()) => Ok(()),
        Err(_) if dest.exists() => Ok(()),
        Err(e) => Err(e),
    });
    if temp.exists() {
        let _ = std::fs::remove_dir_all(&temp);
    }
    made.map(|()| done)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Above any profile dir (the root, a target triple).
    Plain,
    /// Inside a unit or anything below one: copied as it is.
    Copy,
    /// `deps/` or `examples/`: outputs are hard-linked.
    Link,
}

fn is_profile(dir: &Utf8Path) -> bool {
    dir.join(".fingerprint").is_dir()
}

fn walk(
    src: &Utf8Path,
    dest: &Utf8Path,
    kind: Kind,
    members: &BTreeSet<String>,
    done: &mut Seeded,
) -> io::Result<()> {
    let profile = kind == Kind::Plain && is_profile(src);
    for entry in src.read_dir_utf8()? {
        let entry = entry?;
        let name = entry.file_name();
        let from = entry.path();
        let to = dest.join(name);
        let ty = entry.file_type()?;
        if profile && (name == "incremental" || is_member(name, members)) {
            continue;
        }
        if ty.is_dir() {
            std::fs::create_dir(&to)?;
            if profile && UNIT_DIRS.contains(&name) {
                let link = if matches!(name, "deps" | "examples") {
                    Kind::Link
                } else {
                    Kind::Copy
                };
                units(from, &to, link, members, done)?;
            } else if kind == Kind::Plain && !profile {
                walk(from, &to, Kind::Plain, members, done)?;
            } else {
                walk(from, &to, Kind::Copy, members, done)?;
            }
        } else {
            file(from, &to, kind == Kind::Link, done)?;
        }
    }
    Ok(())
}

/// A profile's unit dir: members left out, the rest carried over.
fn units(
    src: &Utf8Path,
    dest: &Utf8Path,
    kind: Kind,
    members: &BTreeSet<String>,
    done: &mut Seeded,
) -> io::Result<()> {
    for entry in src.read_dir_utf8()? {
        let entry = entry?;
        let name = entry.file_name();
        if is_member(name, members) {
            continue;
        }
        let to = dest.join(name);
        if entry.file_type()?.is_dir() {
            std::fs::create_dir(&to)?;
            walk(entry.path(), &to, Kind::Copy, members, done)?;
        } else {
            file(entry.path(), &to, kind == Kind::Link, done)?;
        }
    }
    Ok(())
}

fn file(from: &Utf8Path, to: &Utf8Path, link: bool, done: &mut Seeded) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.file_type().is_symlink() {
        #[cfg(unix)]
        std::os::unix::fs::symlink(std::fs::read_link(from)?, to)?;
        done.copied += 1;
        return Ok(());
    }
    if link && from.extension() != Some("d") && std::fs::hard_link(from, to).is_ok() {
        done.linked += 1;
        return Ok(());
    }
    std::fs::copy(from, to)?;
    std::fs::File::open(to)?.set_modified(meta.modified()?)?;
    done.copied += 1;
    Ok(())
}

/// The checkouts git lists that exist and are not prunable. `None`: git
/// could not list them.
#[must_use]
pub fn live_checkouts(root: &Utf8Path) -> Option<Vec<Utf8PathBuf>> {
    let r = crate::go::git::git(root, &["worktree", "list", "--porcelain"]);
    if !r.ok {
        return None;
    }
    let mut out = Vec::new();
    for block in r.stdout.split("\n\n") {
        let mut path = None;
        let mut dead = false;
        for l in block.lines() {
            if let Some(p) = l.strip_prefix("worktree ") {
                path = Some(Utf8PathBuf::from(p));
            }
            dead |= l == "bare" || l.starts_with("prunable");
        }
        if let Some(p) = path.filter(|p| !dead && p.is_dir()) {
            out.push(p);
        }
    }
    Some(out)
}

/// The ids of every checkout git lists, prunable ones included (a dir of a
/// listed checkout is never an orphan). `None`: git could not list them.
fn listed_ids(root: &Utf8Path) -> Option<BTreeSet<String>> {
    let r = crate::go::git::git(root, &["worktree", "list", "--porcelain"]);
    r.ok.then(|| {
        r.stdout
            .lines()
            .filter_map(|l| l.strip_prefix("worktree "))
            .map(|p| id(Utf8Path::new(p)))
            .collect()
    })
}

/// The per-checkout dirs under `root_dir` (the expansion of a value ending
/// in `/{worktree}`, without it) that no listed checkout owns. `None`: the
/// checkouts could not be listed, so none is judged an orphan.
#[must_use]
pub fn orphans(repo_root: &Utf8Path, root_dir: &Utf8Path) -> Option<Vec<Utf8PathBuf>> {
    let ids = listed_ids(repo_root)?;
    let Ok(entries) = root_dir.read_dir_utf8() else {
        return Some(Vec::new());
    };
    let mut out: Vec<Utf8PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| is_id(e.file_name()) && !ids.contains(e.file_name()))
        .map(|e| e.path().to_owned())
        .collect();
    out.sort();
    Some(out)
}

/// One `KEY=VALUE` of `.openwarrant/env`, unquoted as a shell would.
#[must_use]
pub fn env_value(text: &str, key: &str) -> Option<String> {
    let v = text
        .lines()
        .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('=')))?;
    let Some(inner) = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) else {
        return Some(v.to_owned());
    };
    Some(inner.replace("'\\''", "'"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_member_unit_is_told_from_a_dependency() {
        let m = set(&["openwarrant_core", "war", "cli_smoke"]);
        for yes in [
            "libopenwarrant_core-0123456789abcdef.rlib",
            "openwarrant_core-0123456789abcdef.d",
            "openwarrant-core-0123456789abcdef",
            "war-0123456789abcdef",
            "cli_smoke-0123456789abcdef",
            "war",
            "libopenwarrant_core.rlib",
        ] {
            assert!(is_member(yes, &m), "{yes}");
        }
        for no in [
            "libserde-0123456789abcdef.rlib",
            "serde_json-0123456789abcdef",
            "liblibc-0123456789abcdef.rmeta",
            "warp-0123456789abcdef",
        ] {
            assert!(!is_member(no, &m), "{no}");
        }
    }

    #[test]
    fn members_come_from_package_and_target_names() {
        let json = br#"{"packages":[{"name":"openwarrant-cli","targets":[{"name":"war"},{"name":"openwarrant_cli"}]}]}"#;
        assert_eq!(
            members_of(json).unwrap(),
            ["openwarrant_cli", "war"].map(str::to_owned)
        );
        assert!(members_of(br#"{"packages":[]}"#).is_err());
        assert!(members_of(b"not json").is_err());
    }

    #[test]
    fn a_value_without_a_per_checkout_part_is_shared() {
        assert!(is_shared_value("{common}/openwarrant/build"));
        assert!(!is_shared_value("{common}/openwarrant/build/{worktree}"));
        assert!(!is_shared_value("/b/{workspace-path-hash}"));
    }

    #[test]
    fn an_id_is_a_name_and_eight_hex() {
        let i = id(Utf8Path::new("/nowhere/my lane"));
        assert!(i.starts_with("my_lane-") && is_id(&i), "{i}");
        assert_ne!(i, id(Utf8Path::new("/elsewhere/my lane")));
        assert!(!is_id("debug") && !is_id("x-1234567") && !is_id("-12345678"));
    }

    #[test]
    fn the_env_file_reads_back_quoted_values() {
        let text = "A=/x/y\nB='a b'\nC='it'\\''s'\n";
        assert_eq!(env_value(text, "A").as_deref(), Some("/x/y"));
        assert_eq!(env_value(text, "B").as_deref(), Some("a b"));
        assert_eq!(env_value(text, "C").as_deref(), Some("it's"));
        assert_eq!(env_value(text, "D"), None);
    }

    #[test]
    fn a_seed_carries_dependencies_and_leaves_members_out() {
        let t = tempfile::tempdir().unwrap();
        let root = Utf8Path::from_path(t.path()).unwrap();
        let src = root.join("seed");
        let p = src.join("debug");
        for d in [
            "deps",
            ".fingerprint/serde-0123456789abcdef",
            ".fingerprint/core-0123456789abcdef",
            "build/serde-0123456789abcdef/out",
            "incremental/core-x",
        ] {
            std::fs::create_dir_all(p.join(d)).unwrap();
        }
        for f in [
            "deps/libserde-0123456789abcdef.rlib",
            "deps/serde-0123456789abcdef.d",
            "deps/libcore-0123456789abcdef.rlib",
            ".fingerprint/serde-0123456789abcdef/lib-serde",
            ".fingerprint/core-0123456789abcdef/lib-core",
            "build/serde-0123456789abcdef/out/core.rs",
            "incremental/core-x/s",
        ] {
            std::fs::write(p.join(f), f).unwrap();
        }
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
        std::fs::File::open(p.join(".fingerprint/serde-0123456789abcdef/lib-serde"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        let dest = root.join("build/wt-12345678");
        let done = seed_into(&src, &dest, &["core".to_owned(), "cli".to_owned()]).unwrap();
        let d = dest.join("debug");
        assert!(d.join("deps/libserde-0123456789abcdef.rlib").is_file());
        assert!(
            d.join("build/serde-0123456789abcdef/out/core.rs").is_file(),
            "inside a unit nothing is filtered"
        );
        assert!(!d.join("deps/libcore-0123456789abcdef.rlib").exists());
        assert!(!d.join(".fingerprint/core-0123456789abcdef").exists());
        assert!(!d.join("incremental").exists());
        assert_eq!(
            done,
            Seeded {
                linked: 1,
                copied: 3
            }
        );
        let kept = std::fs::metadata(d.join(".fingerprint/serde-0123456789abcdef/lib-serde"))
            .unwrap()
            .modified()
            .unwrap();
        assert_eq!(kept, old, "a copy keeps its mtime");
        // A dest already there is left as it is.
        std::fs::write(d.join("mine"), "x").unwrap();
        seed_into(&src, &dest, &[]).unwrap();
        assert!(d.join("mine").is_file() && !d.join("deps/libcore-0123456789abcdef.rlib").exists());
        assert_eq!(
            std::fs::read_dir(root.join("build")).unwrap().count(),
            1,
            "no temp left"
        );
    }
}
