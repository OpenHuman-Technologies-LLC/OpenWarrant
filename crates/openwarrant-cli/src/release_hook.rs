// SPDX-License-Identifier: Apache-2.0
//! The release gate in git (docs/design/lean-cut.md): a `reference-transaction`
//! hook that refuses a release tag while an open handoff's item is not done or
//! one of its checks fails ([`openwarrant_doc::handoff::gate`]).
//!
//! It adds no step to an agent's work. The agent's own `git tag` is the check,
//! and the refusal and each check's line come back as that command's output.
//! `war init` and `war upgrade` install it through [`install`]. A hook already
//! there is kept as [`CHAINED`], and ours runs it first. Git runs the hook on
//! every ref update, so it exits at once unless a tag is being made.
use std::io::{self, Read as _};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};

/// The line that marks a `reference-transaction` hook as this one.
const MARK: &str = "# openwarrant: war hook tag";
/// Where an existing hook is kept; ours runs it first.
pub const CHAINED: &str = "reference-transaction.openwarrant-chained";

pub const HOOK: &str = r#"#!/bin/sh
# openwarrant: war hook tag
# Refuses a release tag while an open handoff's item is not done or one of its
# checks fails; each check's line is printed as it finishes. Written by
# `war init`; `[release] tags = []` in openwarrant.toml turns it off, and
# `git -c core.hooksPath=/dev/null tag ...` skips it, deliberately.
input=$(cat)
chained="$(dirname "$0")/reference-transaction.openwarrant-chained"
if [ -x "$chained" ]; then
    printf '%s\n' "$input" | "$chained" "$@" || exit $?
fi
[ "$1" = prepared ] || exit 0
case "$input" in *" refs/tags/"*) ;; *) exit 0 ;; esac
war="${OPENWARRANT_WAR:-war}"
if ! command -v "$war" >/dev/null 2>&1; then
    echo "openwarrant: war is not installed, so the release checks did not run" >&2
    exit 0
fi
printf '%s\n' "$input" | env -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE \
    -u GIT_PREFIX -u GIT_COMMON_DIR -u GIT_OBJECT_DIRECTORY "$war" hook tag
"#;

/// `war hook tag`: git's stdin (`old new ref` lines) through the gate. Each
/// check's line and the verdict go to stderr, which git shows; the exit code
/// is the verdict.
pub fn hook(dir: &Path) -> ExitCode {
    let mut input = String::new();
    if let Err(e) = io::stdin().read_to_string(&mut input) {
        eprintln!("war hook tag: could not read git's input: {e}");
        return ExitCode::from(2);
    }
    let reply = openwarrant_doc::work::Repo::open(dir)
        .and_then(|repo| openwarrant_doc::handoff::gate(&repo, &input, &mut |l| eprintln!("{l}")));
    match reply {
        Ok(r) => {
            eprint!("{}", r.text);
            ExitCode::from(r.code)
        }
        Err(r) => {
            eprintln!("war hook tag: {}: {}", r.code, r.detail);
            ExitCode::from(2)
        }
    }
}

/// `root`'s hooks directory as git resolves it (`core.hooksPath` included).
fn hooks_dir(root: &Path) -> Option<std::path::PathBuf> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--path-format=absolute", "--git-path", "hooks"])
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim_end().into())
}

fn write_hook(path: &Path) -> io::Result<()> {
    std::fs::write(path, HOOK)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// `war init` and `war upgrade`: put [`HOOK`] in place. The line to print, or
/// None when nothing changed; with `dry`, the same line and nothing written
/// (`war upgrade --dry-run` says what the run would).
#[must_use]
pub fn install(root: &Path, dry: bool) -> Option<String> {
    let dir = hooks_dir(root)?;
    let path = dir.join("reference-transaction");
    let said = |e: io::Error| Some(format!("release hook not installed: {e}"));
    let (line, chain) = match std::fs::read_to_string(&path).ok().as_deref() {
        Some(t) if t == HOOK => return None,
        Some(t) if t.contains(MARK) => ("release hook updated".to_owned(), false),
        Some(_) if dir.join(CHAINED).exists() => {
            return Some(format!(
                "release hook not installed: {} is not ours and {CHAINED} exists; \
                 run `war hook tag` from it, with git's input, in the prepared phase",
                path.display()
            ));
        }
        Some(_) => (format!("release hook installed: a release tag runs the handoff's checks; the existing hook runs first, as {CHAINED}"), true),
        None => ("release hook installed: a release tag runs the handoff's checks and is refused while one fails".to_owned(), false),
    };
    if dry {
        return Some(line);
    }
    if chain && let Err(e) = std::fs::rename(&path, dir.join(CHAINED)) {
        return said(e);
    }
    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| write_hook(&path)) {
        return said(e);
    }
    Some(line)
}
