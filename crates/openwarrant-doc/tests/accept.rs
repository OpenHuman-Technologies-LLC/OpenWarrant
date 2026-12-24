// SPDX-License-Identifier: Apache-2.0
//! The acceptance ledger (alpha.21) through the library: requirements read
//! from the owner's list, checks that grow, observation on the integrated
//! branch, the ratchet that keeps the doer from weakening its own exam, and
//! the release condition. Every guarantee sits beside the refusal that shows
//! it holds. Repositories are throwaway; observations run inline (no
//! starter), and any verifier is a local script, never a model.

use openwarrant_doc::accept::{self, Args};
use openwarrant_doc::lease::Session;
use openwarrant_doc::verbs::{self, NewArgs, Reply};
use openwarrant_doc::work::Repo;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = Command::new("git")
            .current_dir(&self.0)
            .args(["worktree", "prune"])
            .output();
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

fn commit(dir: &Path, msg: &str) {
    git(dir, &["add", "-A"]);
    git(dir, &["-c", "commit.gpgsign=false", "commit", "-qm", msg]);
}

fn me() -> Session {
    Session {
        harness: "shell",
        id: "worker".into(),
        pid: 0,
        start: 0,
        daemon: false,
    }
}

const SCOPE: &str = "# scope\n\n## 4. Acceptance checks\n\n\
1. **Greets.** `greet.txt` exists.\n   - Refusal: nothing else is written.\n\n\
2. **Second.** The second check passes.\n\n## 5. Later\n\n3. not a requirement\n";

/// A 2.0 repository on `main` with the scope committed and `[accept]` set;
/// `extra` is appended to `openwarrant.toml`.
fn repo(extra: &str) -> (Scratch, Repo) {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ow-doc-accept-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/scope.md"), SCOPE).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    commit(&dir, "seed");
    let r = verbs::init(&dir, Some("OW"));
    assert_eq!(r.code, 0, "{}", r.text);
    let toml = dir.join("openwarrant.toml");
    let mut cfg = std::fs::read_to_string(&toml).unwrap();
    cfg.push_str("\n[accept]\nfrom = \"docs/scope.md#Acceptance checks\"\n");
    cfg.push_str(extra);
    std::fs::write(&toml, cfg).unwrap();
    std::fs::write(dir.join(".gitignore"), "target/\n").unwrap();
    commit(&dir, "accept");
    let repo = Repo::open(&dir).unwrap();
    (Scratch(dir), repo)
}

fn accept(repo: &Repo, a: Args) -> Reply {
    accept::accept(repo, &a, &me())
}

fn add(repo: &Repo, id: &str, cmd: &str, files: &[&str]) -> Reply {
    accept(
        repo,
        Args {
            id: Some(id.into()),
            cmd: Some(cmd.into()),
            files: files.iter().map(|f| (*f).into()).collect(),
            ..Args::default()
        },
    )
}

fn weaken(repo: &Repo, id: &str, drop: Option<usize>, confirm: Option<usize>) -> Reply {
    accept(
        repo,
        Args {
            id: Some(id.into()),
            drop,
            confirm,
            why: Some("covered elsewhere".into()),
            ..Args::default()
        },
    )
}

fn ledger(repo: &Repo) -> String {
    accept(repo, Args::default()).text
}

#[test]
fn the_ledger_lists_the_owners_items_and_observes_the_integrated_branch() {
    let (_s, repo) = repo("");
    let l = ledger(&repo);
    assert!(l.contains("AC-1 no check"), "{l}");
    assert!(l.contains("AC-2 no check"), "{l}");
    assert!(
        !l.contains("AC-3"),
        "an item under another heading is not a requirement: {l}"
    );
    // A check that fails until the work lands.
    let r = add(&repo, "AC-1", "test -f greet.txt", &[]);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("AC-1 check 1 added"), "{}", r.text);
    let l = ledger(&repo);
    assert!(l.contains("AC-1 FAIL"), "{l}");
    assert!(l.contains("0 of 2 PASS; 1 FAIL, 1 no check"), "{l}");
    // The work lands on main: observed PASS there, by war.
    std::fs::write(repo.root.join("greet.txt"), "hello\n").unwrap();
    commit(&repo.root, "greet");
    let l = ledger(&repo);
    assert!(l.contains("AC-1 PASS"), "{l}");
    assert!(l.contains("1 of 2 PASS"), "{l}");
    // `war ls` leads with the same line.
    let ls = verbs::ls(&repo, false, &me()).text;
    assert!(ls.starts_with("acceptance: 1 of 2 PASS"), "{ls}");
}

#[test]
fn a_work_branch_does_not_move_the_ledger() {
    let (_s, repo) = repo("");
    add(&repo, "AC-1", "test -f greet.txt", &[]);
    git(&repo.root, &["switch", "-q", "-c", "work/x"]);
    std::fs::write(repo.root.join("greet.txt"), "hello\n").unwrap();
    commit(&repo.root, "greet, unmerged");
    // The main checkout has work/x out now; name the integrated branch.
    let mut cfg = std::fs::read_to_string(repo.root.join("openwarrant.toml")).unwrap();
    cfg = cfg.replace("[accept]\n", "[accept]\nbranch = \"main\"\n");
    std::fs::write(repo.root.join("openwarrant.toml"), cfg).unwrap();
    let repo = Repo::open(&repo.root).unwrap();
    let l = ledger(&repo);
    assert!(
        l.contains("AC-1 FAIL"),
        "unmerged work is not observed: {l}"
    );
}

#[test]
fn a_check_that_ran_no_tests_is_unknown_never_pass() {
    let (_s, repo) = repo("");
    add(&repo, "AC-2", "echo 'running 0 tests'", &[]);
    let l = ledger(&repo);
    assert!(l.contains("AC-2 UNKNOWN"), "{l}");
    assert!(l.contains("ran no tests"), "{l}");
}

#[test]
fn adding_is_free_and_weakening_needs_the_verifier() {
    let (_s, repo) = repo("");
    add(&repo, "AC-1", "true", &[]);
    add(&repo, "AC-1", "test -f greet.txt", &[]);
    assert!(ledger(&repo).contains("AC-1 FAIL (2 checks)"));
    // The refusal: no verifier, so the doer cannot drop the check it fails.
    let r = weaken(&repo, "AC-1", Some(2), None);
    assert_eq!(r.code, 2, "{}", r.text);
    assert!(r.text.contains("accept.needs-review"), "{}", r.text);
    assert!(
        ledger(&repo).contains("AC-1 FAIL (2 checks)"),
        "the check stays"
    );
    // A reason is required.
    let r = accept(
        &repo,
        Args {
            id: Some("AC-1".into()),
            drop: Some(2),
            ..Args::default()
        },
    );
    assert!(r.text.contains("accept.why"), "{}", r.text);
}

fn verifier(dir: &Path, verdict: &str) -> String {
    let script = dir.join(format!("verifier-{verdict}.py"));
    std::fs::write(
        &script,
        format!(
            "import sys, re, json\n\
             p = sys.stdin.read()\n\
             n = len(set(re.findall(r'^\\[(\\d+)\\]', p, re.M)))\n\
             print(json.dumps({{'claims': [{{'index': i, 'verdict': '{verdict}', 'reason': 'scripted {verdict}'}} for i in range(n)]}}))\n"
        ),
    )
    .unwrap();
    format!(
        "\n[verify]\nargv = [\"python3\", \"{}\"]\n",
        script.display()
    )
}

#[test]
fn the_verifier_decides_a_weakening() {
    let dir = std::env::temp_dir().join(format!("ow-doc-accept-v-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (_s, repo) = repo(&verifier(&dir, "FAIL"));
    add(&repo, "AC-1", "true", &[]);
    add(&repo, "AC-1", "test -f greet.txt", &[]);
    let r = weaken(&repo, "AC-1", Some(2), None);
    assert_eq!(r.code, 1, "{}", r.text);
    assert!(
        r.text.contains("accept.weakens: AC-1 check 2 stays"),
        "{}",
        r.text
    );
    assert!(ledger(&repo).contains("AC-1 FAIL (2 checks)"));
    // The same request, judged PASS, drops it.
    let toml = repo.root.join("openwarrant.toml");
    let cfg = std::fs::read_to_string(&toml)
        .unwrap()
        .replace("verifier-FAIL", "verifier-PASS");
    std::fs::write(&toml, cfg).unwrap();
    verifier(&dir, "PASS");
    let repo = Repo::open(&repo.root).unwrap();
    let r = weaken(&repo, "AC-1", Some(2), None);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("dropped: verifier PASS"), "{}", r.text);
    let l = ledger(&repo);
    assert!(l.contains("AC-1 PASS (1 check)"), "{l}");
    assert!(!l.contains("without review"), "{l}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Appendix A's types, and the lines §8.2 defines that the ledger writes.
const TYPES: [&str; 11] = [
    "created",
    "edited",
    "started",
    "result",
    "review",
    "signed",
    "question-decision",
    "done",
    "dropped",
    "superseded",
    "reopened",
];
const LINES: [&str; 7] = ["id", "tree", "by", "at", "key", "verifier", "usage"];

/// Each line of an event message that FORMAT-2.0 does not allow from the
/// ledger: an unknown type, or a line neither §8.2's nor `ext.`.
fn off_format(message: &str) -> Vec<String> {
    let mut lines = message.lines();
    let mut bad = vec![];
    match lines.next().and_then(|h| h.strip_prefix("ow-event: ")) {
        Some(t) if TYPES.contains(&t) => {}
        other => bad.push(format!("type {other:?}")),
    }
    for l in lines.filter(|l| !l.is_empty()) {
        let key = l.split_once(": ").map_or(l, |(k, _)| k);
        let ok_key = key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.');
        if !ok_key || !(LINES.contains(&key) || key.starts_with("ext.")) {
            bad.push(l.to_owned());
        }
    }
    bad
}

#[test]
fn the_ledger_is_an_ordinary_record_in_the_format() {
    let dir = std::env::temp_dir().join(format!("ow-doc-accept-f-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (_s, repo) = repo(&verifier(&dir, "PASS"));
    add(&repo, "AC-1", "true", &[]);
    add(&repo, "AC-1", "test -f greet.txt", &[]);
    assert_eq!(weaken(&repo, "AC-1", Some(2), None).code, 0);
    ledger(&repo);
    let id = accept::config(&repo.config).unwrap().unwrap().id;
    assert!(openwarrant_doc::valid_id(&id), "{id}");
    let out = Command::new("git")
        .args(["log", "--format=%B%x00", &format!("refs/ow/{id}")])
        .current_dir(&repo.root)
        .output()
        .unwrap();
    let log = String::from_utf8(out.stdout).unwrap();
    let events: Vec<&str> = log
        .split('\0')
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .collect();
    for kind in ["created", "edited", "review", "result"] {
        assert!(
            events
                .iter()
                .any(|m| m.starts_with(&format!("ow-event: {kind}\n"))),
            "no {kind} in {events:#?}"
        );
    }
    for m in &events {
        assert_eq!(off_format(m), Vec::<String>::new(), "{m}");
    }
    // No chain of its own besides: the ledger is not `refs/ow/accept`.
    let refs = Command::new("git")
        .args(["for-each-ref", "--format=%(refname)", "refs/ow/"])
        .current_dir(&repo.root)
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&refs.stdout).contains("refs/ow/accept"));
    // The refusal: the shape this replaced is caught.
    assert!(!off_format("ow-event: observed\nid: OW-X\nobs: AC-1 | 1 | PASS | ok").is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn with_the_verifier_off_a_weakening_is_recorded_and_named() {
    let (_s, repo) = repo("\n[verify]\nargv = [\"false\"]\nenabled = false\n");
    add(&repo, "AC-1", "true", &[]);
    add(&repo, "AC-1", "test -f greet.txt", &[]);
    let r = weaken(&repo, "AC-1", Some(2), None);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("dropped without review"), "{}", r.text);
    let l = ledger(&repo);
    assert!(l.contains("AC-1 PASS (1 check)"), "{l}");
    assert!(
        l.contains("weakened without review: AC-1 check 2 dropped without review"),
        "{l}"
    );
}

#[test]
fn a_changed_check_file_is_a_changed_check() {
    let (_s, repo) = repo("\n[verify]\nargv = [\"false\"]\nenabled = false\n");
    std::fs::write(repo.root.join("check2.sh"), "test -f greet.txt\n").unwrap();
    commit(&repo.root, "check 2");
    add(&repo, "AC-2", "sh check2.sh", &["check2.sh"]);
    assert!(ledger(&repo).contains("AC-2 FAIL"));
    // The doer makes its own check pass by editing it.
    std::fs::write(repo.root.join("check2.sh"), "true\n").unwrap();
    commit(&repo.root, "loosen check 2");
    let l = ledger(&repo);
    assert!(
        l.contains("AC-2 UNKNOWN"),
        "an edited check does not pass: {l}"
    );
    assert!(l.contains("changed since recorded: check2.sh"), "{l}");
    // Accepting the edit is a weakening: with the verifier off, recorded and named.
    let r = weaken(&repo, "AC-2", None, Some(1));
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("changed without review"), "{}", r.text);
    let l = ledger(&repo);
    assert!(l.contains("AC-2 PASS"), "{l}");
    assert!(l.contains("AC-2 check 1 changed without review"), "{l}");
}

#[test]
fn the_recorded_text_stays_in_force_when_the_source_changes() {
    let (_s, repo) = repo("");
    ledger(&repo);
    let scope = SCOPE.replace("The second check passes.", "Anything goes.");
    std::fs::write(repo.root.join("docs/scope.md"), scope).unwrap();
    commit(&repo.root, "edit the scope");
    let l = ledger(&repo);
    assert!(l.contains("changed in docs/scope.md since listed"), "{l}");
    let one = accept(
        &repo,
        Args {
            id: Some("AC-2".into()),
            ..Args::default()
        },
    )
    .text;
    assert!(one.contains("The second check passes."), "{one}");
    assert!(!one.contains("Anything goes."), "{one}");
}

#[test]
fn a_release_closes_only_on_a_complete_ledger() {
    let (_s, repo) = repo("\n[verify]\nargv = [\"false\"]\nenabled = false\n");
    let me = me();
    let a = NewArgs {
        title: "Release v1".into(),
        release: true,
        ..NewArgs::default()
    };
    let r = verbs::new(&repo, &a, &me);
    assert_eq!(r.code, 0, "{}", r.text);
    let id = r.id.clone().unwrap();
    add(&repo, "AC-1", "test -f greet.txt", &[]);
    // The refusal: AC-1 fails and AC-2 has no check.
    let r = verbs::done(&repo, Some(&id), &me);
    assert_ne!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("0 of 2 PASS on this tree"), "{}", r.text);
    std::fs::write(repo.root.join("greet.txt"), "hello\n").unwrap();
    add(&repo, "AC-2", "true", &[]);
    let r = verbs::done(&repo, Some(&id), &me);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.contains(&format!("{id} done")), "{}", r.text);
}
