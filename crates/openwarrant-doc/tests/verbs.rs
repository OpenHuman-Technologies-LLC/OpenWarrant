// SPDX-License-Identifier: Apache-2.0
//! The verbs (#517 stage 3) through the library, each guarantee beside the
//! refusal that shows it holds. Sessions are given, never detected, so the
//! performer and a second session are exact. Every repository is a throwaway
//! one; no call reaches a signing agent.

use openwarrant_doc::lease::Session;
use openwarrant_doc::verbs::{self, NewArgs, Reply};
use openwarrant_doc::work::Repo;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env_remove("SSH_AUTH_SOCK")
        .env_remove("SSH_AGENT_PID")
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@invalid")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@invalid")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn session(id: &str) -> Session {
    Session {
        harness: "shell",
        id: id.into(),
        pid: 0,
        start: 0,
        daemon: false,
    }
}

/// A repository on 2.0 with one commit.
fn repo() -> (Scratch, Repo) {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ow-doc-verbs-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/a.txt"), "a\n").unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["add", "-A"]);
    git(
        &dir,
        &["-c", "commit.gpgsign=false", "commit", "-qm", "seed"],
    );
    let r = verbs::init(&dir, Some("OW"));
    assert_eq!(r.code, 0, "{}", r.text);
    let repo = Repo::open(&dir).unwrap();
    (Scratch(dir), repo)
}

fn new(repo: &Repo, me: &Session, title: &str, owns: &[&str], done: &[&str]) -> Reply {
    let a = NewArgs {
        title: title.into(),
        owns: owns.iter().map(|s| (*s).into()).collect(),
        done: done.iter().map(|s| (*s).into()).collect(),
        ..NewArgs::default()
    };
    verbs::new(repo, &a, me)
}

fn id_of(r: &Reply) -> String {
    r.id.clone().expect("a reply naming its id")
}

#[test]
fn one_call_starts_and_one_finishes() {
    let (_s, repo) = repo();
    let me = session("perf");
    let r = new(
        &repo,
        &me,
        "Refresh expired tokens",
        &["src/**"],
        &["test -f src/a.txt"],
    );
    let id = id_of(&r);
    assert_eq!(r.text, format!("{id} taken\n"));
    std::fs::write(repo.root.join("src/b.txt"), "b\n").unwrap();
    let d = verbs::done(&repo, None, &me);
    assert_eq!(
        (d.code, d.text.as_str()),
        (0, format!("{id} done\n").as_str())
    );
    assert!(!repo.root.join("work/refresh-expired-tokens.md").exists());
    let l = verbs::log(&repo, &[]);
    assert_eq!(l.text, format!("{id} done: Refresh expired tokens\n"));
    let again = verbs::done(&repo, Some(&id), &me);
    assert_eq!(again.rule.as_deref(), Some("work.closed"), "{}", again.text);
}

#[test]
fn duplicates_are_refused_by_name() {
    let (_s, repo) = repo();
    let me = session("perf");
    let first = id_of(&new(
        &repo,
        &me,
        "Library loader cache",
        &["lib/**"],
        &["true"],
    ));
    let sim = new(
        &repo,
        &me,
        "The library loader cache",
        &["other/**"],
        &["true"],
    );
    assert_eq!(sim.rule.as_deref(), Some("new.similar"), "{}", sim.text);
    assert!(sim.text.contains(&first));
    let over = new(
        &repo,
        &me,
        "Plugin manifest reader",
        &["lib/plugins/**"],
        &["true"],
    );
    assert_eq!(
        over.rule.as_deref(),
        Some("new.owns-overlap"),
        "{}",
        over.text
    );
    assert!(over.text.contains(&first));
    let fine = new(
        &repo,
        &me,
        "Plugin manifest reader",
        &["plugins/**"],
        &["true"],
    );
    assert_eq!(fine.code, 0, "{}", fine.text);
    let none = new(&repo, &me, "No done condition", &["x/**"], &[]);
    assert_eq!(none.rule.as_deref(), Some("header.done-missing"));
}

#[test]
fn a_failing_run_prints_its_tail_and_the_performer_cannot_judge_its_claim() {
    let (_s, repo) = repo();
    let me = session("perf");
    let cmd = "echo building; echo 'error: E42' >&2; exit 3";
    let id = id_of(&new(
        &repo,
        &me,
        "Parser rejects bad input",
        &["p/**"],
        &[cmd],
    ));
    let f = verbs::done(&repo, Some(&id), &me);
    assert_eq!(
        (f.code, f.rule.as_deref()),
        (1, Some("done.fail")),
        "{}",
        f.text
    );
    assert!(f.text.contains("  error: E42\n"), "{}", f.text);

    let id = id_of(&new(
        &repo,
        &me,
        "Messages name the line",
        &["m/**"],
        &["true"],
    ));
    let path = repo.root.join("work/messages-name-the-line.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let claim = "[[done.prove]]\nclaim = \"names line 14\"\nagent = \"Read it.\"\n+++\n";
    let end = text.rfind("+++\n").unwrap();
    std::fs::write(
        &path,
        format!("{}{claim}{}", &text[..end], &text[end + 4..]),
    )
    .unwrap();
    let own = verbs::done(&repo, Some(&id), &me);
    assert_eq!(
        own.rule.as_deref(),
        Some("prove.self-evaluation"),
        "{}",
        own.text
    );
    let other = verbs::done(&repo, Some(&id), &session("verifier"));
    assert_eq!(
        (other.code, other.rule.as_deref()),
        (2, Some("done.unknown")),
        "{}",
        other.text
    );
}

#[test]
fn a_change_outside_owns_is_refused_and_what_was_there_before_is_not() {
    let (_s, repo) = repo();
    let me = session("perf");
    std::fs::write(repo.root.join("before.txt"), "already here\n").unwrap();
    let id = id_of(&new(
        &repo,
        &me,
        "Owned change only",
        &["own/**"],
        &["true"],
    ));
    std::fs::create_dir_all(repo.root.join("own")).unwrap();
    std::fs::write(repo.root.join("own/x.txt"), "x\n").unwrap();
    std::fs::write(repo.root.join("stray.txt"), "y\n").unwrap();
    let r = verbs::done(&repo, Some(&id), &me);
    assert_eq!(r.rule.as_deref(), Some("limits.outside-owns"), "{}", r.text);
    assert!(
        r.text.contains("stray.txt") && !r.text.contains("before.txt") && !r.text.contains("own/")
    );
    std::fs::remove_file(repo.root.join("stray.txt")).unwrap();
    assert_eq!(
        verbs::done(&repo, Some(&id), &me).text,
        format!("{id} done\n")
    );
}

#[test]
fn ls_ends_with_next_and_a_repeat_is_unchanged_for_one_session_only() {
    let (_s, repo) = repo();
    let me = session("s1");
    let a = NewArgs {
        title: "Write the changelog".into(),
        done: vec!["true".into()],
        open: true,
        ..NewArgs::default()
    };
    let id = id_of(&verbs::new(&repo, &a, &me));
    let ls = verbs::ls(&repo, false, &me);
    assert!(
        ls.text
            .ends_with(&format!("next: war take {id} (Write the changelog)\n")),
        "{}",
        ls.text
    );
    let first = verbs::repeat(&repo, &me, "ls", &ls.text, false);
    let second = verbs::repeat(&repo, &me, "ls", &ls.text, false);
    assert_eq!(first, ls.text);
    assert!(second.starts_with("unchanged (") && second.len() == "unchanged (12345678)\n".len());
    assert_eq!(
        verbs::repeat(&repo, &me, "ls", &ls.text, true),
        ls.text,
        "--full"
    );
    assert_eq!(
        verbs::repeat(&repo, &session("s2"), "ls", &ls.text, false),
        ls.text
    );
    let anon = session("sid-7");
    verbs::repeat(&repo, &anon, "ls", &ls.text, false);
    assert_eq!(
        verbs::repeat(&repo, &anon, "ls", &ls.text, false),
        ls.text,
        "no identity"
    );
    assert_eq!(
        verbs::repeat(&repo, &me, "ls", "changed\n", false),
        "changed\n"
    );
}
