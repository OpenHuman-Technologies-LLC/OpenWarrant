// SPDX-License-Identifier: Apache-2.0
//! Git by subprocess. Every call drops `SSH_AUTH_SOCK` and `SSH_AGENT_PID`,
//! and every commit this crate writes passes `--no-gpg-sign`: nothing here can
//! reach a signing agent or a key (§9.2).

use crate::Refusal;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// One repository (any worktree of it).
#[derive(Debug, Clone)]
pub struct Git {
    dir: PathBuf,
    env: Vec<(String, String)>,
}

fn fail(what: &str, detail: impl std::fmt::Display) -> Refusal {
    Refusal::new("git", format!("{what}: {detail}"))
}

impl Git {
    pub fn new(dir: impl Into<PathBuf>) -> Git {
        Git {
            dir: dir.into(),
            env: vec![],
        }
    }

    /// An extra environment variable for every call (tests isolate config).
    pub fn env(mut self, key: &str, value: impl AsRef<Path>) -> Git {
        let value = value.as_ref().to_string_lossy().into_owned();
        self.env.push((key.into(), value));
        self
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub(crate) fn cmd(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.arg("-C").arg(&self.dir).args(args);
        c.env_remove("SSH_AUTH_SOCK").env_remove("SSH_AGENT_PID");
        // Event commits carry no personal identity; `by:` names the actor.
        for k in ["GIT_AUTHOR_NAME", "GIT_COMMITTER_NAME"] {
            c.env(k, "openwarrant");
        }
        for k in ["GIT_AUTHOR_EMAIL", "GIT_COMMITTER_EMAIL"] {
            c.env(k, "openwarrant@localhost");
        }
        c.envs(self.env.iter().map(|(k, v)| (k, v)));
        c.stdin(Stdio::null());
        c
    }

    pub(crate) fn output(&self, args: &[&str], stdin: Option<&[u8]>) -> Result<Output, Refusal> {
        let mut c = self.cmd(args);
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        if stdin.is_some() {
            c.stdin(Stdio::piped());
        }
        let mut child = c.spawn().map_err(|e| fail("cannot run git", e))?;
        if let Some(bytes) = stdin {
            let mut pipe = child.stdin.take().expect("piped");
            pipe.write_all(bytes).map_err(|e| fail("git stdin", e))?;
        }
        child.wait_with_output().map_err(|e| fail("git", e))
    }

    /// Trimmed stdout of a call that must succeed.
    pub(crate) fn run(&self, args: &[&str], stdin: Option<&[u8]>) -> Result<String, Refusal> {
        let out = self.output(args, stdin)?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(fail(&format!("git {}", args.join(" ")), err.trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
    }

    /// Exit status 0 or 1 as a bool; anything else is an error.
    pub(crate) fn test(&self, args: &[&str]) -> Result<bool, Refusal> {
        let out = self.output(args, None)?;
        match out.status.code() {
            Some(0) => Ok(true),
            Some(1) => Ok(false),
            _ => Err(fail(
                &format!("git {}", args.join(" ")),
                String::from_utf8_lossy(&out.stderr).trim(),
            )),
        }
    }

    /// The object a ref names, or None when it does not exist.
    pub fn resolve(&self, rev: &str) -> Result<Option<String>, Refusal> {
        let out = self.output(&["rev-parse", "-q", "--verify", rev], None)?;
        Ok(out
            .status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned()))
    }

    /// Compare-and-swap a ref: `old = None` means it must not exist yet.
    /// False when the swap lost (the ref moved, or already exists).
    pub fn swap(&self, r: &str, new: &str, old: Option<&str>) -> Result<bool, Refusal> {
        let out = self.output(&["update-ref", r, new, old.unwrap_or("")], None)?;
        Ok(out.status.success())
    }

    /// Delete a ref only if it still names `old`.
    pub(crate) fn delete(&self, r: &str, old: &str) -> Result<bool, Refusal> {
        Ok(self
            .output(&["update-ref", "-d", r, old], None)?
            .status
            .success())
    }

    /// The common git dir, shared by every worktree (§10.1).
    pub fn common_dir(&self) -> Result<PathBuf, Refusal> {
        let p = self.run(
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            None,
        )?;
        Ok(PathBuf::from(p))
    }

    /// `<common dir>/ow/<sub>`, created.
    pub fn local_dir(&self, sub: &str) -> Result<PathBuf, Refusal> {
        let d = self.common_dir()?.join("ow").join(sub);
        std::fs::create_dir_all(&d).map_err(|e| fail(&d.display().to_string(), e))?;
        Ok(d)
    }

    /// The empty tree, written to the object store.
    pub(crate) fn empty_tree(&self) -> Result<String, Refusal> {
        self.run(&["mktree"], Some(b""))
    }

    /// A commit with the empty tree. Never signed.
    pub(crate) fn commit(&self, parents: &[&str], message: &str) -> Result<String, Refusal> {
        let tree = self.empty_tree()?;
        let mut args = vec!["commit-tree", "--no-gpg-sign", tree.as_str()];
        for p in parents {
            args.extend(["-p", p]);
        }
        self.run(&args, Some(message.as_bytes()))
    }

    /// The tree of a commit.
    pub fn tree_of(&self, rev: &str) -> Result<String, Refusal> {
        self.run(&["rev-parse", &format!("{rev}^{{tree}}")], None)
    }

    /// The blob hash of a file's current bytes (§9.2, a `start` signature).
    pub fn blob_of(&self, path: &Path) -> Result<String, Refusal> {
        let p = path.to_string_lossy();
        self.run(&["hash-object", "--", &p], None)
    }

    /// The tree of the working directory as it is now, uncommitted changes
    /// and new files included (ignored files are not), through a scratch
    /// copy of the index so the real one is untouched.
    pub fn work_tree(&self) -> Result<String, Refusal> {
        let index = self.run(
            &["rev-parse", "--path-format=absolute", "--git-path", "index"],
            None,
        )?;
        let scratch = self.local_dir("tmp")?.join(format!(
            "index-{}-{}",
            std::process::id(),
            crate::record::nanos()
        ));
        if Path::new(&index).exists() {
            std::fs::copy(&index, &scratch).map_err(|e| fail("copy index", e))?;
        }
        let with = self.clone().env("GIT_INDEX_FILE", &scratch);
        let tree = with
            .run(&["add", "-A"], None)
            .and_then(|_| with.run(&["write-tree"], None));
        let _ = std::fs::remove_file(&scratch);
        tree
    }
}
