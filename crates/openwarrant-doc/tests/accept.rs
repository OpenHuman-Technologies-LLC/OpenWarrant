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
    repo_with(
        &[],
        "\n[accept]\nfrom = \"docs/scope.md#Acceptance checks\"\n",
        extra,
    )
}

/// The same repository with `files` committed beside the scope, and
/// `accept` (the acceptance configuration) appended to `openwarrant.toml`
/// before `extra`.
fn repo_with(files: &[(&str, &str)], accept: &str, extra: &str) -> (Scratch, Repo) {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ow-doc-accept-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(dir.join("docs/scope.md"), SCOPE).unwrap();
    for (path, text) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }
    git(&dir, &["init", "-q", "-b", "main"]);
    commit(&dir, "seed");
    let r = verbs::init(&dir, Some("OW"));
    assert_eq!(r.code, 0, "{}", r.text);
    let toml = dir.join("openwarrant.toml");
    let mut cfg = std::fs::read_to_string(&toml).unwrap();
    cfg.push_str(accept);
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
    // Refused: `war ls` observes nothing (alpha.23: the list is checked at
    // the gate). A commit that breaks the check leaves it on the last one.
    std::fs::remove_file(repo.root.join("greet.txt")).unwrap();
    commit(&repo.root, "greet gone");
    let ls = verbs::ls(&repo, false, &me()).text;
    assert!(
        ls.starts_with("acceptance: 1 of 2 PASS; 1 no check on main@"),
        "{ls}"
    );
    assert!(!ls.contains("observing"), "{ls}");
    let l = ledger(&repo);
    assert!(l.contains("AC-1 FAIL"), "`war accept` observes it: {l}");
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

// ── several ledgers (alpha.22): one per spec area ──────────────────────────

/// A second spec area: its own numbered list.
const AREA: &str = "# observe\n\n## Required behaviour\n\n\
1. **Logs.** `log.txt` exists.\n\n2. **Quiet.** Nothing else is printed.\n\n\
## Out of scope\n\n3. not a requirement\n";

/// Two ledgers: the scope's list (`AC`, the default) and the area's (`OB`).
const TWO: &str = "\n[[accept]]\nfrom = \"docs/scope.md#Acceptance checks\"\n\n\
[[accept]]\nfrom = \"spec/observe.md#Required behaviour\"\nprefix = \"OB\"\n";

fn two(extra: &str) -> (Scratch, Repo) {
    repo_with(&[("spec/observe.md", AREA)], TWO, extra)
}

fn one_req(repo: &Repo, id: &str) -> Reply {
    accept(
        repo,
        Args {
            id: Some(id.into()),
            ..Args::default()
        },
    )
}

/// The messages of chain `id`'s events.
fn chain(repo: &Repo, id: &str) -> String {
    let out = Command::new("git")
        .args(["log", "--format=%B", &format!("refs/ow/{id}")])
        .current_dir(&repo.root)
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

const AC: &str = "acceptance AC (docs/scope.md#Acceptance checks): ";
const OB: &str = "acceptance OB (spec/observe.md#Required behaviour): ";

#[test]
fn two_ledgers_are_listed_and_observed_independently() {
    let (_s, repo) = two("");
    let l = ledger(&repo);
    assert!(l.starts_with(AC), "in the order configured: {l}");
    assert!(l.contains(OB), "{l}");
    for want in [
        "AC-1 no check",
        "AC-2 no check",
        "OB-1 no check",
        "OB-2 no check",
    ] {
        assert!(l.contains(want), "{want}: {l}");
    }
    assert!(!l.contains("AC-3") && !l.contains("OB-3"), "{l}");
    assert_eq!(l.matches("add a check:").count(), 1, "{l}");
    // Each list is its own ledger: its own id and its own chain.
    let ids: Vec<String> = accept::configs(&repo.config)
        .unwrap()
        .unwrap()
        .into_iter()
        .map(|c| c.id)
        .collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    assert_eq!(add(&repo, "AC-1", "test -f greet.txt", &[]).code, 0);
    let r = add(&repo, "ob-1", "test -f log.txt", &[]);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("OB-1 check 1 added"), "{}", r.text);
    let (ac, ob) = (chain(&repo, &ids[0]), chain(&repo, &ids[1]));
    assert!(
        ac.contains("test -f greet.txt") && !ac.contains("test -f log.txt"),
        "{ac}"
    );
    assert!(
        ob.contains("test -f log.txt") && !ob.contains("test -f greet.txt"),
        "{ob}"
    );
    // The scope's work lands: a PASS there does not pass the area.
    std::fs::write(repo.root.join("greet.txt"), "hello\n").unwrap();
    commit(&repo.root, "greet");
    let l = ledger(&repo);
    assert!(l.contains("AC-1 PASS (1 check)"), "{l}");
    assert!(l.contains("OB-1 FAIL (1 check)"), "{l}");
    let ls = verbs::ls(&repo, false, &me()).text;
    assert!(
        ls.starts_with(&format!("{AC}1 of 2 PASS; 1 no check")),
        "{ls}"
    );
    assert!(
        ls.contains(&format!("{OB}0 of 2 PASS; 1 FAIL, 1 no check")),
        "{ls}"
    );
    // A ledger already observed at its head is not observed again when
    // another ledger's checks move; its own new check is, by `war accept`
    // (alpha.23: adding a check observes nothing).
    let observed = |id: &str| {
        chain(&repo, id)
            .matches("ext.accept.event: observed")
            .count()
    };
    let before = observed(&ids[0]);
    assert_eq!(add(&repo, "OB-2", "true", &[]).code, 0);
    ledger(&repo);
    assert_eq!(observed(&ids[0]), before, "{}", chain(&repo, &ids[0]));
    assert_eq!(add(&repo, "AC-2", "true", &[]).code, 0);
    assert_eq!(observed(&ids[0]), before, "adding a check observed it");
    ledger(&repo);
    assert_eq!(observed(&ids[0]), before + 1);
    let l = ledger(&repo);
    assert!(l.contains(&format!("{AC}2 of 2 PASS")), "{l}");
    assert!(l.contains(&format!("{OB}1 of 2 PASS; 1 FAIL")), "{l}");
    // One requirement: its own ledger's text and checks.
    let one = one_req(&repo, "OB-1").text;
    assert!(one.contains("**Logs.** `log.txt` exists."), "{one}");
    assert!(one.contains("check 1 cmd: test -f log.txt"), "{one}");
    assert!(!one.contains("greet"), "{one}");
    let r = one_req(&repo, "OB-9");
    assert!(
        r.text
            .contains("no requirement OB-9; the 2 in force: OB-1 OB-2"),
        "only its own ledger's: {}",
        r.text
    );
}

#[test]
fn an_id_with_no_ledgers_prefix_is_refused_naming_the_prefixes() {
    let (_s, repo) = two("");
    let r = one_req(&repo, "XY-1");
    assert_eq!(r.code, 1, "{}", r.text);
    assert!(r.text.contains("accept.unknown"), "{}", r.text);
    assert!(
        r.text.contains("AC-<n> (docs/scope.md#Acceptance checks)")
            && r.text
                .contains("OB-<n> (spec/observe.md#Required behaviour)"),
        "{}",
        r.text
    );
    // A change to it records nothing on either ledger.
    let r = add(&repo, "XY-1", "true", &[]);
    assert!(r.text.contains("accept.unknown"), "{}", r.text);
    assert!(!ledger(&repo).contains("(1 check)"));
    // The pair: an id of a known prefix reaches its ledger.
    assert_eq!(add(&repo, "OB-2", "true", &[]).code, 0);
    assert!(ledger(&repo).contains("OB-2 PASS (1 check)"));
}

#[test]
fn a_prefix_or_a_list_named_twice_is_refused() {
    let table = |s: &str| s.parse::<toml::Table>().unwrap();
    let refused = |s: &str| accept::configs(&table(s)).unwrap().unwrap_err();
    let r = refused("[[accept]]\nfrom = \"a.md#A\"\n[[accept]]\nfrom = \"b.md#B\"\n");
    assert_eq!(r.code, "accept.prefix-twice", "{r}");
    assert!(r.detail.contains("[[accept]] 1 and 2"), "{r}");
    let r = refused(
        "[[accept]]\nfrom = \"a.md#A\"\nprefix = \"OB\"\n[[accept]]\nfrom = \"b.md#B\"\nprefix = \"ob\"\n",
    );
    assert_eq!(
        r.code, "accept.prefix-twice",
        "case makes no other prefix: {r}"
    );
    let r = refused(
        "[[accept]]\nfrom = \"a.md#Required\"\n[[accept]]\nfrom = \"a.md# required \"\nprefix = \"B\"\n",
    );
    assert_eq!(r.code, "accept.from-twice", "{r}");
    let r = refused("[[accept]]\nfrom = \"a.md#A\"\n[[accept]]\nprefix = \"B\"\n");
    assert_eq!(r.code, "accept.config", "{r}");
    assert!(r.detail.contains("[[accept]] 2 needs from"), "{r}");
    // The pair: distinct lists and prefixes are two ledgers, and the first
    // keeps the id `[accept]` gives its list, so its chain carries over.
    let ok = accept::configs(&table(
        "[[accept]]\nfrom = \"a.md#A\"\n[[accept]]\nfrom = \"a.md#B\"\nprefix = \"B\"\n",
    ))
    .unwrap()
    .unwrap();
    assert_eq!(ok.len(), 2);
    assert_ne!(ok[0].id, ok[1].id);
    let single = accept::config(&table("[accept]\nfrom = \"a.md#A\"\n"))
        .unwrap()
        .unwrap();
    assert_eq!(ok[0].id, single.id);
    // Through the verbs: named by `war accept` and by `war ls`.
    let dup = "\n[[accept]]\nfrom = \"docs/scope.md#Acceptance checks\"\n\n\
[[accept]]\nfrom = \"spec/observe.md#Required behaviour\"\n";
    let (_s, repo) = repo_with(&[("spec/observe.md", AREA)], dup, "");
    let r = accept(&repo, Args::default());
    assert_eq!(r.code, 1, "{}", r.text);
    assert!(r.text.starts_with("accept.prefix-twice: "), "{}", r.text);
    let ls = verbs::ls(&repo, false, &me()).text;
    assert!(
        ls.starts_with("acceptance: [[accept]] 1 and 2 both number requirements AC-<n>"),
        "{ls}"
    );
}

#[test]
fn one_accept_entry_is_the_table_it_replaces() {
    let one = "\n[[accept]]\nfrom = \"docs/scope.md#Acceptance checks\"\n";
    let (_s, repo) = repo_with(&[], one, "");
    add(&repo, "AC-1", "test -f greet.txt", &[]);
    let l = ledger(&repo);
    assert!(
        l.starts_with("acceptance: 0 of 2 PASS; 1 FAIL, 1 no check"),
        "{l}"
    );
    // With one ledger every id is its own, as before.
    let r = one_req(&repo, "OB-1");
    assert!(
        r.text
            .contains("no requirement OB-1; the 2 in force: AC-1 AC-2"),
        "{}",
        r.text
    );
}

#[test]
fn a_release_closes_only_when_every_ledger_is_complete() {
    let (_s, repo) = two("\n[verify]\nargv = [\"false\"]\nenabled = false\n");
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
    add(&repo, "AC-2", "true", &[]);
    add(&repo, "OB-1", "true", &[]);
    std::fs::write(repo.root.join("greet.txt"), "hello\n").unwrap();
    // The refusal: the scope's ledger is complete and the area's is not.
    let r = verbs::done(&repo, Some(&id), &me);
    assert_ne!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("UNKNOWN"), "{}", r.text);
    assert!(
        r.text.contains(
            "spec/observe.md#Required behaviour: 1 of 2 PASS on this tree: OB-2 no check"
        ),
        "{}",
        r.text
    );
    assert!(
        r.text
            .contains("docs/scope.md#Acceptance checks: 2 of 2 PASS on this tree"),
        "{}",
        r.text
    );
    // A failing requirement fails the release, named with its source.
    add(&repo, "OB-2", "test -f log.txt", &[]);
    let r = verbs::done(&repo, Some(&id), &me);
    assert_ne!(r.code, 0, "{}", r.text);
    assert!(r.text.contains("done.fail"), "{}", r.text);
    assert!(
        r.text
            .contains("spec/observe.md#Required behaviour: 1 of 2 PASS on this tree: OB-2 FAIL"),
        "{}",
        r.text
    );
    std::fs::write(repo.root.join("log.txt"), "seen\n").unwrap();
    let r = verbs::done(&repo, Some(&id), &me);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.contains(&format!("{id} done")), "{}", r.text);
}

#[test]
fn a_dead_observations_git_lock_does_not_stop_the_next() {
    // Argos 0.8 trial 8: a superseded observation was killed mid-checkout, and
    // git's index.lock in the shared checkout failed every observation after it.
    let (_s, repo) = repo("");
    let r = add(&repo, "AC-1", "test -f greet.txt", &[]);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(ledger(&repo).contains("AC-1 FAIL"));
    let tree = accept::checkout_dir(&repo.git).expect("the observation's checkout");
    let out = Command::new("git")
        .current_dir(&tree)
        .args([
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "index.lock",
        ])
        .output()
        .unwrap();
    let lock = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim());
    std::fs::write(&lock, "").unwrap();
    std::fs::write(repo.root.join("greet.txt"), "hello\n").unwrap();
    commit(&repo.root, "greet");
    let l = ledger(&repo);
    assert!(l.contains("AC-1 PASS"), "the stale lock still blocks: {l}");
    assert!(!lock.exists(), "the dead observation's lock is gone");
}

/// A starter whose job "dies" at once, as a killed or failed `war hook
/// verify` would: a pid no process has, and the error its log would hold.
fn dies(dir: &Path) -> std::io::Result<()> {
    std::fs::write(dir.join("pid"), "4294967")?;
    std::fs::write(
        dir.join("log"),
        "war hook verify: git checkout: fatal: Unable to create 'index.lock': File exists.\n",
    )
}

#[test]
fn a_failed_observation_is_reported_never_left_as_observing() {
    let (_s, mut repo) = repo("");
    repo.verify_start = Some(dies);
    // Adding the check observes nothing; `war accept` starts the first
    // job, and nothing has failed yet.
    let r = add(&repo, "AC-1", "test -f greet.txt", &[]);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(!r.text.contains("observing"), "{}", r.text);
    let first = ledger(&repo);
    assert!(!first.contains("failed"), "{first}");
    assert!(first.contains("observing main@"), "{first}");
    // It died without a result: asking again says why, and starts it again.
    let again = ledger(&repo);
    assert!(
        again.contains("acceptance: UNKNOWN, the last observation failed: job ended without a verdict: war hook verify: git checkout: fatal: Unable to create 'index.lock': File exists."),
        "{again}"
    );
    assert!(again.contains("observing main@"), "{again}");
}
