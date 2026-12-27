// SPDX-License-Identifier: Apache-2.0
//! The blind verifier is opt-in (alpha.24). It is an agent that runs commands
//! unprompted (`claude --permission-mode dontAsk` with Bash, and the like), so
//! plain `war init` never writes `[verify]`, even with a harness on PATH.
//! `war init --verify` writes it, into a new or an existing configuration,
//! and refuses, writing nothing, when no harness is on PATH.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Repo {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
    /// The only directory on PATH: `git`, and whatever a test adds.
    bin: PathBuf,
}

impl Repo {
    fn new() -> Repo {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap();
        let (dir, bin) = (root.join("r"), root.join("bin"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&bin).unwrap();
        let git = String::from_utf8(
            Command::new("sh")
                .args(["-c", "command -v git"])
                .output()
                .unwrap()
                .stdout,
        )
        .unwrap();
        std::os::unix::fs::symlink(git.trim(), bin.join("git")).unwrap();
        let r = Repo {
            _tmp: tmp,
            dir,
            bin,
        };
        let o = r
            .cmd(Command::new(r.bin.join("git")))
            .args(["init", "-q", "-b", "main"])
            .output()
            .unwrap();
        assert!(o.status.success(), "{}", text(&o));
        r
    }
    /// A harness CLI named `name` on PATH that does nothing.
    fn harness(&self, name: &str) {
        let p = self.bin.join(name);
        std::fs::write(&p, "#!/bin/sh\nexit 0\n").unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    fn cmd(&self, mut c: Command) -> Command {
        c.current_dir(&self.dir)
            .env("PATH", &self.bin)
            .env("OPENWARRANT_NO_PROJECTS", "1")
            .env("OPENWARRANT_NO_UPDATE_CHECK", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("OPENWARRANT_VERIFY_DETECT")
            .env_remove("SSH_AUTH_SOCK");
        c
    }
    fn war(&self, args: &[&str]) -> Output {
        self.cmd(crate::war_cmd::war()).args(args).output().unwrap()
    }
    fn config(&self) -> Option<String> {
        std::fs::read_to_string(self.dir.join("openwarrant.toml")).ok()
    }
}

fn text(o: &Output) -> String {
    format!(
        "exit {:?}\n{}{}",
        o.status.code(),
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

fn has_verify(config: &str) -> bool {
    config.lines().any(|l| l.trim() == "[verify]")
}

#[test]
fn plain_init_writes_no_verifier_with_a_harness_on_path() {
    let r = Repo::new();
    r.harness("claude");
    let o = r.war(&["init"]);
    assert!(o.status.success(), "{}", text(&o));
    let config = r.config().expect("init writes openwarrant.toml");
    assert!(
        !has_verify(&config),
        "plain init wrote a verifier:\n{config}"
    );
    assert!(!text(&o).contains("[verify]"), "{}", text(&o));
}

#[test]
fn init_verify_writes_the_harness_it_finds() {
    let r = Repo::new();
    r.harness("claude");
    let o = r.war(&["init", "--verify"]);
    assert!(o.status.success(), "{}", text(&o));
    let config = r.config().unwrap();
    assert!(has_verify(&config), "{config}");
    assert!(config.contains("argv = [\"claude\""), "{config}");
}

#[test]
fn init_verify_adds_the_verifier_to_an_existing_configuration() {
    let r = Repo::new();
    r.harness("codex");
    assert!(r.war(&["init"]).status.success());
    assert!(!has_verify(&r.config().unwrap()));
    let o = r.war(&["init", "--verify"]);
    assert!(o.status.success(), "{}", text(&o));
    let config = r.config().unwrap();
    assert!(
        has_verify(&config) && config.contains("argv = [\"codex\""),
        "{config}"
    );
}

#[test]
fn init_verify_with_no_harness_refuses_and_writes_nothing() {
    let r = Repo::new();
    let o = r.war(&["init", "--verify"]);
    assert!(!o.status.success(), "{}", text(&o));
    assert!(text(&o).contains("init.no-harness"), "{}", text(&o));
    assert_eq!(r.config(), None, "a refused init wrote openwarrant.toml");
    assert!(!Path::new(&r.dir.join(".git/hooks/reference-transaction")).exists());
}
