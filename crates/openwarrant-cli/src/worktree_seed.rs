// SPDX-License-Identifier: Apache-2.0
//! A new worktree of a Cargo repository starts with a warm build dir (2.0).
//!
//! A build dir per checkout path (`{workspace-path-hash}`, or the default
//! `target/` inside each checkout) makes every new worktree compile cold.
//! Sharing one dir between checkouts is wrong ([`crate::build_dirs`]:
//! members cross-link), so a new worktree's own dir is *seeded* from the
//! main checkout's with the third-party units only.
//!
//! Two ways in, one seed: `war take/new --worktree` calls [`after_take`]
//! once git has added the worktree, and a git `post-checkout` hook
//! ([`HOOK`], written by `war init` and `war upgrade` through [`install`])
//! runs the hidden `war hook seed` after a plain `git worktree add`. Either
//! is bounded by [`limit`] and never fails what called it: a failure is one
//! line. `openwarrant.toml [worktree] seed = false` turns both off.

use std::io;
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

use camino::{Utf8Path, Utf8PathBuf};

use crate::build_dirs;

/// How long a seed may take before it is given up (nothing is left behind).
pub const LIMIT: Duration = Duration::from_secs(120);

/// [`LIMIT`], or `OPENWARRANT_SEED_LIMIT` seconds (a slow or busy disk).
#[must_use]
pub fn limit() -> Duration {
    std::env::var("OPENWARRANT_SEED_LIMIT")
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .map_or(LIMIT, Duration::from_secs)
}
/// The line that marks a `post-checkout` hook as this one.
const MARK: &str = "# openwarrant: war hook seed";
/// Where an existing `post-checkout` hook is kept; ours runs it first.
pub const CHAINED: &str = "post-checkout.openwarrant-chained";

/// The `post-checkout` hook. Git runs it after `git worktree add` with a
/// null old ref (and after a clone, where the checkout is the main one and
/// `war hook seed` does nothing). It always exits with the chained hook's
/// status, 0 without one: seeding never fails or blocks a checkout.
pub const HOOK: &str = r#"#!/bin/sh
# openwarrant: war hook seed
# Seeds a new worktree's cargo build dir from the main checkout's, so its
# first build is not cold. Written by `war init` and `war upgrade`;
# `[worktree] seed = false` in openwarrant.toml turns it off.
rc=0
chained="$(dirname "$0")/post-checkout.openwarrant-chained"
if [ -x "$chained" ]; then "$chained" "$@"; rc=$?; fi
case "$1" in *[!0]* | '') exit $rc ;; esac
[ -f Cargo.toml ] || exit $rc
war="${OPENWARRANT_WAR:-war}"
command -v "$war" >/dev/null 2>&1 || exit $rc
# A backstop a minute past war's own limit, which cleans up after itself.
secs="${OPENWARRANT_SEED_LIMIT:-120}"
case "$secs" in '' | *[!0-9]*) secs=120 ;; esac
limit=""
if command -v timeout >/dev/null 2>&1; then limit="timeout $((secs + 60))"; fi
env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE -u GIT_PREFIX \
    $limit "$war" hook seed </dev/null >/dev/null || :
exit $rc
"#;

/// `[worktree] seed` in `root`'s `openwarrant.toml`: on unless `false`.
#[must_use]
pub fn enabled(root: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(root.join(openwarrant_doc::work::CONFIG)) else {
        return true;
    };
    let table: toml::Table = toml::from_str(&text).unwrap_or_default();
    table
        .get("worktree")
        .and_then(|w| w.get("seed"))
        .and_then(toml::Value::as_bool)
        != Some(false)
}

fn git(dir: &Utf8Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}

/// The first checkout git lists: the main one.
fn main_checkout(dir: &Utf8Path) -> Option<Utf8PathBuf> {
    let list = git(dir, &["worktree", "list", "--porcelain"])?;
    let main = list.lines().find_map(|l| l.strip_prefix("worktree "))?;
    Utf8Path::new(main).canonicalize_utf8().ok()
}

/// A checkout's build dir and its members' names, from `cargo metadata`.
fn build_dir(dir: &Utf8Path) -> Result<(Utf8PathBuf, Vec<String>), String> {
    let json = build_dirs::metadata(dir, &[])?;
    let v: serde_json::Value =
        serde_json::from_slice(&json).map_err(|e| format!("cargo metadata: {e}"))?;
    let path = v["build_directory"]
        .as_str()
        .or_else(|| v["target_directory"].as_str())
        .ok_or("cargo metadata: no build directory")?;
    Ok((Utf8PathBuf::from(path), build_dirs::members_of(&json)?))
}

/// The device of `path`, or of its nearest ancestor that exists.
#[cfg(unix)]
fn device(path: &Utf8Path) -> Option<u64> {
    use std::os::unix::fs::MetadataExt as _;
    path.ancestors()
        .find_map(|p| std::fs::metadata(p).ok())
        .map(|m| m.dev())
}

#[cfg(not(unix))]
fn device(_: &Utf8Path) -> Option<u64> {
    Some(0)
}

/// Seed `worktree`'s build dir from the main checkout's. `Ok(None)`: there
/// was nothing to do (no `Cargo.toml`, turned off, the main checkout
/// itself, no build there yet, one dir for both, or already there).
/// `Ok(Some)` says what was seeded; `Err` is why nothing was, one line.
pub fn seed(worktree: &Path, limit: Duration) -> Result<Option<String>, String> {
    let Some(wt) = Utf8Path::from_path(worktree).and_then(|p| p.canonicalize_utf8().ok()) else {
        return Ok(None);
    };
    if !wt.join("Cargo.toml").is_file() || !enabled(wt.as_std_path()) {
        return Ok(None);
    }
    let Some(main) = main_checkout(&wt) else {
        return Ok(None);
    };
    if main == wt || !main.join("Cargo.toml").is_file() {
        return Ok(None);
    }
    let (src, mut members) = build_dir(&main)?;
    if !src.is_dir() {
        return Ok(None);
    }
    let (dest, also) = build_dir(&wt)?;
    if dest == src || dest.exists() {
        return Ok(None);
    }
    if device(&src) != device(&dest) {
        return Err(format!(
            "{dest} is on another filesystem than {src}; not seeded, the first build is cold"
        ));
    }
    // A member only the new checkout has is never carried over either.
    members.extend(also);
    match build_dirs::seed_within(&src, &dest, &members, limit) {
        Ok(n) => Ok(Some(format!(
            "build dir seeded from {main}: {} files",
            n.linked + n.copied
        ))),
        Err(e) => Err(format!(
            "build dir not seeded ({e}); the first build is cold"
        )),
    }
}

/// `war take/new --worktree`, once git has added `worktree`: seed it, and
/// say how it went in one line on stderr (nothing when there was nothing to
/// do). Never fails the take.
pub fn after_take(worktree: &Path) {
    match seed(worktree, limit()) {
        Ok(Some(line)) | Err(line) => eprintln!("{line}"),
        Ok(None) => {}
    }
}

/// `war hook seed`, run by [`HOOK`] in the new worktree: silent unless the
/// seed failed, and always exit 0.
#[must_use]
pub fn hook(dir: &Path) -> ExitCode {
    if let Err(line) = seed(dir, limit()) {
        eprintln!("war: {line}");
    }
    ExitCode::SUCCESS
}

/// Where `root`'s hooks go: the common git dir's `hooks/`, or
/// `core.hooksPath` when it is inside that dir. `Err` is the line to print
/// when it is set elsewhere.
fn hooks_dir(root: &Utf8Path) -> Result<Option<Utf8PathBuf>, String> {
    let Some(common) = git(
        root,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .and_then(|c| Utf8PathBuf::from(c).canonicalize_utf8().ok()) else {
        return Ok(None);
    };
    let Some(set) = git(root, &["config", "core.hooksPath"]).filter(|s| !s.is_empty()) else {
        return Ok(Some(common.join("hooks")));
    };
    let path = root.join(&set);
    let path = path.canonicalize_utf8().unwrap_or(path);
    if path.starts_with(&common) {
        return Ok(Some(path));
    }
    Err(format!(
        "core.hooksPath is {set}: to seed each new worktree's cargo build dir, run `war hook seed` \
         from its post-checkout hook when the old ref ($1) is all zeros"
    ))
}

fn write_hook(path: &Utf8Path) -> io::Result<()> {
    std::fs::write(path, HOOK)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// `war init` and `war upgrade`: in a Cargo repository with seeding on,
/// put [`HOOK`] in place as `post-checkout`. A different hook already there
/// is kept as [`CHAINED`], which ours runs first. The line to print, or
/// None when nothing changed.
#[must_use]
pub fn install(root: &Path) -> Option<String> {
    let root = Utf8Path::from_path(root)?;
    if !root.join("Cargo.toml").is_file() || !enabled(root.as_std_path()) {
        return None;
    }
    let dir = match hooks_dir(root) {
        Ok(d) => d?,
        Err(line) => return Some(line),
    };
    let path = dir.join("post-checkout");
    let said = |e: io::Error| Some(format!("post-checkout hook not installed: {e}"));
    let existing = std::fs::read_to_string(&path).ok();
    let line = match existing.as_deref() {
        Some(t) if t == HOOK => return None,
        Some(t) if t.contains(MARK) => {
            "post-checkout hook updated (seeds a new worktree's cargo build dir)".to_owned()
        }
        Some(_) if dir.join(CHAINED).exists() => {
            return Some(format!(
                "post-checkout hook not installed: {path} is not ours and {CHAINED} exists; \
                 run `war hook seed` from it to seed new worktrees"
            ));
        }
        Some(_) => {
            if let Err(e) = std::fs::rename(&path, dir.join(CHAINED)) {
                return said(e);
            }
            format!(
                "post-checkout hook installed: seeds a new worktree's cargo build dir; \
                 the existing hook runs first, as {CHAINED}"
            )
        }
        None => "post-checkout hook installed: seeds a new worktree's cargo build dir \
                 ([worktree] seed = false turns it off)"
            .to_owned(),
    };
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| write_hook(&path)) {
        return said(e);
    }
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeding_is_on_unless_turned_off() {
        let t = tempfile::tempdir().unwrap();
        assert!(enabled(t.path()));
        let cfg = t.path().join("openwarrant.toml");
        std::fs::write(&cfg, "[project]\nname = \"x\"\n[worktree]\nseed = true\n").unwrap();
        assert!(enabled(t.path()));
        std::fs::write(&cfg, "[project]\nname = \"x\"\n[worktree]\nseed = false\n").unwrap();
        assert!(!enabled(t.path()));
    }

    #[test]
    fn the_hook_is_marked_and_chains() {
        assert!(HOOK.contains(MARK));
        assert!(HOOK.contains(CHAINED));
        assert!(HOOK.trim_end().ends_with("exit $rc"));
    }
}
