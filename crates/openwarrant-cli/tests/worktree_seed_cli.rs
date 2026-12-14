// SPDX-License-Identifier: Apache-2.0
//! A new worktree of a Cargo repository on 2.0 starts with a warm build
//! dir: `war init` installs a git post-checkout hook that runs `war hook
//! seed` after `git worktree add`, and `war new --worktree` seeds too. Each
//! claim beside the input it refuses: a branch switch, no `Cargo.toml`,
//! `[worktree] seed = false`, an unrecognised layout, a broken `war`.
//!
//! Every command runs with `CARGO_BUILD_BUILD_DIR=<tmp>/build/{workspace-path-hash}`
//! (one build dir per checkout path, the case that compiles cold), so no
//! test reads or writes a build dir outside its own temp dir.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

struct Fixture {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    main: PathBuf,
}

const UNIT: &str = "0123456789abcdef";

impl Fixture {
    fn build_var(&self) -> String {
        format!("{}/build/{{workspace-path-hash}}", self.base.display())
    }

    fn env(&self, mut c: Command) -> Command {
        c.env("CARGO_BUILD_BUILD_DIR", self.build_var())
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_TARGET_DIR")
            .env("OPENWARRANT_WAR", env!("CARGO_BIN_EXE_war"))
            .env("OPENWARRANT_NO_PROJECTS", "1")
            .env("OPENWARRANT_NO_UPDATE_CHECK", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@localhost")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@localhost")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("SSH_AUTH_SOCK")
            .env_remove("OPENWARRANT_ACTOR");
        c
    }

    fn git(&self, dir: &Path, args: &[&str]) -> Output {
        let mut c = self.env(Command::new("git"));
        c.current_dir(dir).args(args).output().unwrap()
    }

    fn war(&self, dir: &Path, args: &[&str]) -> Output {
        let mut c = self.env(crate::war_cmd::war());
        c.current_dir(dir).args(args).output().unwrap()
    }

    /// A checkout's build dir, as cargo names it.
    fn build_dir(&self, dir: &Path) -> PathBuf {
        let out = self
            .env(Command::new("cargo"))
            .current_dir(dir)
            .args([
                "metadata",
                "--no-deps",
                "--format-version",
                "1",
                "--offline",
            ])
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        PathBuf::from(v["build_directory"].as_str().unwrap())
    }

    /// The main checkout's build dir, built: one dependency unit (`serde`)
    /// and one member unit (`seedme`), in cargo's old layout; or with
    /// `bad`, a profile dir in no layout this code knows.
    fn warm(&self, bad: bool) {
        let debug = self.build_dir(&self.main).join("debug");
        for d in ["deps", "build"] {
            std::fs::create_dir_all(debug.join(d)).unwrap();
        }
        if !bad {
            let f = debug.join(".fingerprint");
            std::fs::create_dir_all(f.join(format!("serde-{UNIT}"))).unwrap();
            std::fs::create_dir_all(f.join(format!("seedme-{UNIT}"))).unwrap();
            std::fs::write(f.join(format!("serde-{UNIT}/lib-serde")), "fp").unwrap();
            std::fs::write(f.join(format!("seedme-{UNIT}/lib-seedme")), "fp").unwrap();
        }
        std::fs::write(debug.join(format!("deps/libserde-{UNIT}.rlib")), "dep").unwrap();
        std::fs::write(debug.join(format!("deps/libseedme-{UNIT}.rlib")), "me").unwrap();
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

fn ok(o: &Output) -> String {
    assert!(o.status.success(), "{}", text(o));
    String::from_utf8_lossy(&o.stderr).into_owned()
}

/// A git repository holding one crate; `cargo` true for a `Cargo.toml`,
/// `hook` a post-checkout hook already there, then `war init`.
fn fixture(cargo: bool, hook: Option<&str>) -> Fixture {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let main = base.join("main");
    std::fs::create_dir_all(main.join("src")).unwrap();
    let f = Fixture {
        _tmp: tmp,
        base,
        main,
    };
    ok(&f.git(&f.base, &["init", "-q", "-b", "main", "main"]));
    if cargo {
        std::fs::write(
            f.main.join("Cargo.toml"),
            "[package]\nname = \"seedme\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
        )
        .unwrap();
    }
    std::fs::write(f.main.join("src/lib.rs"), "").unwrap();
    std::fs::write(f.main.join(".gitignore"), "target/\n").unwrap();
    ok(&f.git(&f.main, &["add", "-A"]));
    ok(&f.git(&f.main, &["commit", "-qm", "crate"]));
    if let Some(h) = hook {
        let p = f.main.join(".git/hooks/post-checkout");
        std::fs::write(&p, h).unwrap();
        chmod_x(&p);
    }
    ok(&f.war(&f.main, &["init"]));
    ok(&f.git(&f.main, &["add", "-A"]));
    let _ = f.git(&f.main, &["commit", "-qm", "init"]);
    f
}

fn chmod_x(p: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn hook(f: &Fixture) -> PathBuf {
    f.main.join(".git/hooks/post-checkout")
}

/// Whether a `.<name>.seeding-<pid>` dir is anywhere under `dir`.
fn seeding(dir: &Path) -> bool {
    std::fs::read_dir(dir).unwrap().flatten().any(|e| {
        e.file_name().to_string_lossy().contains(".seeding-")
            || (e.file_type().unwrap().is_dir() && seeding(&e.path()))
    })
}

fn has(dir: &Path, rel: &str) -> bool {
    dir.join("debug").join(rel).exists()
}

#[test]
fn a_new_worktree_is_seeded_by_the_hook_and_a_branch_switch_is_not() {
    let f = fixture(true, None);
    let h = std::fs::read_to_string(hook(&f)).unwrap();
    assert!(h.contains("war hook seed"), "{h}");
    f.warm(false);
    let wt = f.base.join("lane-a");
    let said = ok(&f.git(
        &f.main,
        &["worktree", "add", "-q", "../lane-a", "-b", "lane-a"],
    ));
    assert!(!said.contains("war:"), "silent on success: {said}");
    let dest = f.build_dir(&wt);
    assert!(
        has(&dest, &format!("deps/libserde-{UNIT}.rlib")),
        "dependency carried"
    );
    assert!(has(&dest, &format!(".fingerprint/serde-{UNIT}/lib-serde")));
    assert!(
        !has(&dest, &format!("deps/libseedme-{UNIT}.rlib")),
        "member never carried"
    );
    assert!(!has(&dest, &format!(".fingerprint/seedme-{UNIT}")));
    // Refused: a checkout in an existing worktree (old ref not null) seeds nothing.
    std::fs::remove_dir_all(&dest).unwrap();
    ok(&f.git(&wt, &["checkout", "-q", "-b", "other"]));
    assert!(!dest.exists(), "a branch switch is not a new worktree");
}

#[test]
fn an_existing_hook_is_chained_and_still_runs() {
    let theirs = "#!/bin/sh\necho \"$1 $3\" >> \"$(git rev-parse --git-common-dir)/theirs-ran\"\n";
    let f = fixture(true, Some(theirs));
    let chained = f.main.join(".git/hooks/post-checkout.openwarrant-chained");
    assert_eq!(std::fs::read_to_string(&chained).unwrap(), theirs);
    assert!(
        std::fs::read_to_string(hook(&f))
            .unwrap()
            .contains("war hook seed")
    );
    f.warm(false);
    ok(&f.git(
        &f.main,
        &["worktree", "add", "-q", "../lane-b", "-b", "lane-b"],
    ));
    let ran = std::fs::read_to_string(f.main.join(".git/theirs-ran")).unwrap();
    assert!(
        ran.starts_with("0000000000000000000000000000000000000000 1"),
        "{ran}"
    );
    assert!(has(
        &f.build_dir(&f.base.join("lane-b")),
        &format!("deps/libserde-{UNIT}.rlib")
    ));
    // A second init changes nothing: theirs is not chained twice.
    ok(&f.war(&f.main, &["init"]));
    assert_eq!(std::fs::read_to_string(&chained).unwrap(), theirs);
}

#[test]
fn without_cargo_toml_nothing_is_installed_or_seeded() {
    let f = fixture(false, None);
    assert!(
        !hook(&f).exists(),
        "no hook in a repository without Cargo.toml"
    );
    ok(&f.git(
        &f.main,
        &["worktree", "add", "-q", "../lane-c", "-b", "lane-c"],
    ));
    let out = f.war(&f.base.join("lane-c"), &["hook", "seed"]);
    assert_eq!(text(&out), "exit Some(0)\n", "silent no-op");
}

#[test]
fn seed_false_in_openwarrant_toml_turns_it_off() {
    let f = fixture(true, None);
    let cfg = f.main.join("openwarrant.toml");
    let mut c = std::fs::read_to_string(&cfg).unwrap();
    c.push_str("\n[worktree]\nseed = false\n");
    std::fs::write(&cfg, c).unwrap();
    ok(&f.git(&f.main, &["commit", "-qam", "no seed"]));
    f.warm(false);
    ok(&f.git(
        &f.main,
        &["worktree", "add", "-q", "../lane-d", "-b", "lane-d"],
    ));
    assert!(!f.build_dir(&f.base.join("lane-d")).exists());
}

#[test]
fn an_unrecognised_layout_seeds_nothing_and_never_fails_the_checkout() {
    let f = fixture(true, None);
    f.warm(true);
    let out = f.git(
        &f.main,
        &["worktree", "add", "-q", "../lane-e", "-b", "lane-e"],
    );
    let said = ok(&out);
    assert!(
        said.contains("war: build dir not seeded (unrecognised cargo build-dir layout)"),
        "{said}"
    );
    assert!(
        !f.build_dir(&f.base.join("lane-e")).exists(),
        "nothing carried over"
    );
    assert!(
        !seeding(&f.base.join("build")),
        "no half-built dir left behind"
    );
}

#[test]
fn a_broken_or_missing_war_never_fails_the_checkout() {
    let f = fixture(true, None);
    f.warm(false);
    for (i, war) in ["/bin/false", "/nonexistent/war"].iter().enumerate() {
        let mut c = f.env(Command::new("git"));
        let name = format!("lane-f{i}");
        let out = c
            .current_dir(&f.main)
            .env("OPENWARRANT_WAR", war)
            .args(["worktree", "add", "-q", &format!("../{name}"), "-b", &name])
            .output()
            .unwrap();
        ok(&out);
        assert!(f.base.join(&name).join("Cargo.toml").exists());
    }
}

#[test]
fn war_new_worktree_seeds_without_the_hook_and_a_failure_never_fails_it() {
    let f = fixture(true, None);
    std::fs::remove_file(hook(&f)).unwrap();
    f.warm(false);
    let wt = f.base.join("lane-g");
    let out = f.war(
        &f.main,
        &[
            "new",
            "seeded lane",
            "--done",
            "true",
            "--worktree",
            wt.to_str().unwrap(),
        ],
    );
    let said = ok(&out);
    assert!(said.contains("build dir seeded from"), "{said}");
    assert!(has(
        &f.build_dir(&wt),
        &format!("deps/libserde-{UNIT}.rlib")
    ));

    // Refused: an unrecognised layout seeds nothing, and the take still succeeds.
    let g = fixture(true, None);
    std::fs::remove_file(hook(&g)).unwrap();
    g.warm(true);
    let wt = g.base.join("lane-h");
    let out = g.war(
        &g.main,
        &[
            "new",
            "unseeded lane",
            "--done",
            "true",
            "--worktree",
            wt.to_str().unwrap(),
        ],
    );
    let said = ok(&out);
    assert!(
        said.contains("build dir not seeded (unrecognised"),
        "{said}"
    );
    assert!(wt.join("Cargo.toml").exists(), "the worktree was made");
    assert!(!g.build_dir(&wt).exists());
}

#[test]
fn hooks_path_outside_git_dir_is_named_not_written() {
    let tmp = tempfile::tempdir().unwrap();
    let f = Fixture {
        base: tmp.path().canonicalize().unwrap(),
        main: tmp.path().canonicalize().unwrap().join("main"),
        _tmp: tmp,
    };
    std::fs::create_dir_all(&f.main).unwrap();
    ok(&f.git(&f.base, &["init", "-q", "-b", "main", "main"]));
    std::fs::write(
        f.main.join("Cargo.toml"),
        "[package]\nname = \"seedme\"\nversion = \"0.1.0\"\n\n[workspace]\n",
    )
    .unwrap();
    ok(&f.git(&f.main, &["config", "core.hooksPath", ".githooks"]));
    ok(&f.git(&f.main, &["add", "-A"]));
    ok(&f.git(&f.main, &["commit", "-qm", "crate"]));
    let said = ok(&f.war(&f.main, &["init"]));
    assert!(said.contains("core.hooksPath is .githooks"), "{said}");
    assert!(!f.main.join(".githooks/post-checkout").exists());
}
