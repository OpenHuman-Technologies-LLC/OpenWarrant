// SPDX-License-Identifier: Apache-2.0
//! Git by subprocess. Every call drops `SSH_AUTH_SOCK` and `SSH_AGENT_PID`,
//! and every commit this crate writes passes `--no-gpg-sign`, except
//! [`Git::commit_signed`], `war sign`'s batch: it alone reaches the signer's
//! agent, by its public key. Nothing here reads a private key (§9.2).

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
        // Written from a thread: git may fill stdout before it has read all
        // of stdin (`check-attr --stdin` over a large tree).
        let writer = stdin.map(|bytes| {
            let mut pipe = child.stdin.take().expect("piped");
            let bytes = bytes.to_vec();
            std::thread::spawn(move || pipe.write_all(&bytes))
        });
        let out = child.wait_with_output().map_err(|e| fail("git", e))?;
        if let Some(w) = writer {
            w.join()
                .map_err(|_| fail("git stdin", "the writer panicked"))?
                .map_err(|e| fail("git stdin", e))?;
        }
        Ok(out)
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

    /// Whether a call exits 0.
    pub(crate) fn ok(&self, args: &[&str]) -> Result<bool, Refusal> {
        Ok(self.output(args, None)?.status.success())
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
        self.ok(&["update-ref", r, new, old.unwrap_or("")])
    }

    /// `<common dir>/ow/<sub>`, created: local state every worktree shares
    /// and nothing pushes (§10.1).
    pub fn local_dir(&self, sub: &str) -> Result<PathBuf, Refusal> {
        let common = self.run(
            &["rev-parse", "--path-format=absolute", "--git-common-dir"],
            None,
        )?;
        let d = PathBuf::from(common).join("ow").join(sub);
        std::fs::create_dir_all(&d).map_err(|e| fail(&d.display().to_string(), e))?;
        Ok(d)
    }

    /// A fresh path for a scratch file under `<common dir>/ow/tmp`.
    pub(crate) fn scratch(&self, name: &str) -> Result<PathBuf, Refusal> {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let file = format!("{name}-{}-{nanos}", std::process::id());
        Ok(self.local_dir("tmp")?.join(file))
    }

    /// A commit with the empty tree. Never signed.
    pub(crate) fn commit(&self, parents: &[&str], message: &str) -> Result<String, Refusal> {
        let tree = self.run(&["mktree"], Some(b""))?;
        let mut args = vec!["commit-tree", "--no-gpg-sign", tree.as_str()];
        for p in parents {
            args.extend(["-p", p]);
        }
        self.run(&args, Some(message.as_bytes()))
    }

    /// An empty-tree commit with no parent, signed through git's SSH signing
    /// with `key`, a signer's PUBLIC key (`ssh-ed25519 AAAA…`), given to git
    /// as a literal (`key::…`) so ssh-keygen asks the running agent for the
    /// signature (§9.2). The only call here that keeps `SSH_AUTH_SOCK`: it
    /// is how the signer's own agent is reached. No private key is read.
    pub(crate) fn commit_signed(&self, key: &str, message: &str) -> Result<String, Refusal> {
        let tree = self.run(&["mktree"], Some(b""))?;
        let signing = format!("user.signingkey=key::{key}");
        let mut c = self.cmd(&[
            "-c",
            "gpg.format=ssh",
            "-c",
            "gpg.ssh.program=ssh-keygen",
            "-c",
            &signing,
            "commit-tree",
            "-S",
            &tree,
        ]);
        if let Some(sock) = std::env::var_os("SSH_AUTH_SOCK") {
            c.env("SSH_AUTH_SOCK", sock);
        }
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = c.spawn().map_err(|e| fail("cannot run git", e))?;
        let mut pipe = child.stdin.take().expect("piped");
        pipe.write_all(message.as_bytes())
            .map_err(|e| fail("git stdin", e))?;
        drop(pipe);
        let out = child.wait_with_output().map_err(|e| fail("git", e))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(Refusal::new(
                "sign.failed",
                format!("the agent did not sign: {}", err.trim()),
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    }

    /// A commit's parents, whether it carries a signature, and its message.
    /// None when it cannot be read here.
    pub(crate) fn commit_parts(&self, oid: &str) -> Option<(Vec<String>, bool, String)> {
        let raw = self.run(&["cat-file", "commit", oid], None).ok()?;
        let (head, msg) = raw.split_once("\n\n").unwrap_or((&raw, ""));
        let parents = head
            .lines()
            .filter_map(|l| l.strip_prefix("parent "))
            .map(str::to_owned)
            .collect();
        Some((parents, head.contains("\ngpgsig "), msg.to_owned()))
    }

    /// The text of each blob, in order, through one `cat-file --batch`.
    pub(crate) fn blobs<'a>(
        &self,
        oids: impl Iterator<Item = &'a str>,
    ) -> Result<Vec<String>, Refusal> {
        let input: String = oids.map(|o| format!("{o}\n")).collect();
        let out = self.output(&["cat-file", "--batch"], Some(input.as_bytes()))?;
        let (mut texts, mut rest) = (Vec::new(), &out.stdout[..]);
        while let Some(nl) = rest.iter().position(|b| *b == b'\n') {
            let head = String::from_utf8_lossy(&rest[..nl]).into_owned();
            rest = &rest[nl + 1..];
            let size = head.rsplit(' ').next().and_then(|s| s.parse().ok());
            match size {
                Some(size) if !head.ends_with(" missing") && size <= rest.len() => {
                    texts.push(String::from_utf8_lossy(&rest[..size]).into_owned());
                    rest = rest.get(size + 1..).unwrap_or_default();
                }
                _ => texts.push(String::new()),
            }
        }
        Ok(texts)
    }

    /// Commit exactly `paths` as they are on disk (added, changed or
    /// removed), leaving anything else staged as it was: `git commit --only`.
    /// The commit is the user's (their identity when one is configured or in
    /// the environment) and never signed. The repository's own hooks run: a
    /// tool must not route around a guard the repository put there. False
    /// when there was nothing to commit or git refused (a merge in progress,
    /// a hook said no): the work goes on without the commit.
    pub fn commit_paths(&self, paths: &[&str], message: &str) -> Result<bool, Refusal> {
        let mut add = vec!["add", "-A", "--"];
        add.extend(paths);
        if !self.ok(&add)? {
            return Ok(false);
        }
        let named = self.ok(&["config", "user.email"])?;
        let mut args = vec![
            "commit",
            "-q",
            "--no-gpg-sign",
            "--only",
            "-m",
            message,
            "--",
        ];
        args.extend(paths);
        let mut c = self.cmd(&args);
        for k in [
            "GIT_AUTHOR_NAME",
            "GIT_COMMITTER_NAME",
            "GIT_AUTHOR_EMAIL",
            "GIT_COMMITTER_EMAIL",
        ] {
            match std::env::var_os(k) {
                Some(v) => {
                    c.env(k, v);
                }
                None if named => {
                    c.env_remove(k);
                }
                None => {}
            }
        }
        let out = c
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .map_err(|e| fail("git commit", e))?;
        Ok(out.status.success())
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
        let scratch = self.scratch("index")?;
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
