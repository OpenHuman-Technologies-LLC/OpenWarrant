// SPDX-License-Identifier: Apache-2.0
//! `war done --dry-run` lists what `war done` would run and changes nothing.
use std::path::Path;
use std::process::{Command, Output};

fn run(root: &Path, actor: &str, args: &[&str]) -> Output {
    crate::war_cmd::war()
        .args(["--root", root.to_str().unwrap()])
        .args(args)
        .current_dir(root)
        .env("OPENWARRANT_ACTOR", actor)
        .env("OPENWARRANT_NO_PROJECTS", "1")
        .env("OPENWARRANT_NO_UPDATE_CHECK", "1")
        .env_remove("SSH_AUTH_SOCK")
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

fn tree(root: &Path) -> String {
    let out = Command::new("git")
        .args(["status", "--porcelain", "--ignored"])
        .current_dir(root)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn repo() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .current_dir(root.path())
        .output()
        .unwrap();
    root
}

#[test]
fn it_lists_each_test_and_the_close_and_writes_nothing() {
    let root = repo();
    assert!(
        run(root.path(), "a", &["init", "--done-test", "true"])
            .status
            .success()
    );
    let created = text(&run(
        root.path(),
        "a",
        &[
            "create", "Two", "-i", "one", "--test", "echo t", "-i", "two",
        ],
    ));
    let id = created.split_whitespace().next().unwrap().to_owned();
    let before = tree(root.path());
    let out = run(root.path(), "a", &["done", &id, "--dry-run"]);
    let said = text(&out);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("echo t"), "{said}");
    assert!(said.contains("at close: true"), "{said}");
    assert_eq!(tree(root.path()), before, "a dry run writes nothing");
    // Refused: it takes no flag that would write.
    let both = run(root.path(), "a", &["done", &id, "--dry-run", "--note", "x"]);
    assert!(!both.status.success(), "{}", text(&both));
}

#[test]
fn it_is_refused_where_done_is_refused() {
    let root = repo();
    assert!(
        run(root.path(), "a", &["init", "--format", "1"])
            .status
            .success()
    );
    let created = text(&run(root.path(), "a", &["create", "Held", "-i", "one"]));
    let id = created.split_whitespace().next().unwrap().to_owned();
    assert!(run(root.path(), "a", &["start", &id]).status.success());
    let dry = text(&run(root.path(), "b", &["done", &id, "--dry-run"]));
    let real = text(&run(root.path(), "b", &["done", &id]));
    assert!(dry.contains("work.claimed-by-other"), "{dry}");
    assert!(real.contains("work.claimed-by-other"), "{real}");
}
