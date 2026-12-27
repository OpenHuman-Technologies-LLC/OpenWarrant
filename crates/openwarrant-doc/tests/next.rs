// SPDX-License-Identifier: Apache-2.0
//! The arrival read (alpha.22) through the library, each guarantee beside the
//! refusal that shows it holds: `war new` writes a skeleton whose words make
//! no duplicate; `war next` puts objectives first and offers the oldest ready
//! item with the spec sections it links to; `war take` right after it says so
//! in one line; a claim of done closes untaken work, and only once it is
//! committed and names a commit in this history. Every repository is a
//! throwaway one; no call reaches a signing agent.

use openwarrant_doc::lease::Session;
use openwarrant_doc::next;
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

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env_remove("SSH_AUTH_SOCK")
        .env_remove("SSH_AGENT_PID")
        .env("GIT_AUTHOR_NAME", "Tess")
        .env("GIT_AUTHOR_EMAIL", "t@invalid")
        .env("GIT_COMMITTER_NAME", "Tess")
        .env("GIT_COMMITTER_EMAIL", "t@invalid")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn commit(dir: &Path, msg: &str) -> String {
    git(dir, &["add", "-A"]);
    git(dir, &["-c", "commit.gpgsign=false", "commit", "-qm", msg]);
    git(dir, &["rev-parse", "HEAD"])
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

/// A repository on 2.0 with one commit, `war init` and its files committed.
fn repo() -> (Scratch, Repo) {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ow-doc-next-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(dir.join("src/a.txt"), "a\n").unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    commit(&dir, "seed");
    let r = verbs::init(&dir, Some("OW"));
    assert_eq!(r.code, 0, "{}", r.text);
    commit(&dir, "init");
    let repo = Repo::open(&dir).unwrap();
    (Scratch(dir), repo)
}

fn new(repo: &Repo, me: &Session, title: &str, done: &str, objective: bool) -> Reply {
    let a = NewArgs {
        title: title.into(),
        done: vec![done.into()],
        open: true,
        objective,
        ..NewArgs::default()
    };
    verbs::new(repo, &a, me)
}

fn id(r: &Reply) -> String {
    assert_eq!(r.code, 0, "{}", r.text);
    r.id.clone().expect("a reply naming its id")
}

/// The work file of `id`.
fn file(repo: &Repo, id: &str) -> PathBuf {
    let dir = repo.root.join("work");
    std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.extension().is_some_and(|e| e == "md")
                && std::fs::read_to_string(p)
                    .unwrap()
                    .contains(&format!("id = \"{id}\""))
        })
        .unwrap_or_else(|| panic!("no work file for {id}"))
}

fn append(path: &Path, text: &str) {
    let mut t = std::fs::read_to_string(path).unwrap();
    t.push_str(text);
    std::fs::write(path, t).unwrap();
}

#[test]
fn a_claim_is_the_newest_progress_entry_starting_with_done() {
    for yes in [
        "## Progress\n- started\n- done at abc1234: it works\n",
        "## Progress\n1. **Done** at abc1234\n",
        "## Progress\n* done.\n",
    ] {
        assert!(next::claim_text(yes).is_some(), "{yes:?}");
    }
    for no in [
        "## Progress\n- done at abc1234\n- one more fix\n",
        "## Progress\n- doneness review\n",
        "## Where\n- done at abc1234\n",
        "## Progress\n### Done\n",
        "",
    ] {
        assert!(next::claim_text(no).is_none(), "{no:?}");
    }
}

#[test]
fn new_writes_the_skeleton_and_its_words_make_no_duplicate() {
    let (_s, repo) = repo();
    let me = session("a");
    let a = id(&new(&repo, &me, "Sync over the relay", "true", false));
    let text = std::fs::read_to_string(file(&repo, &a)).unwrap();
    for h in ["## Where", "## Done when", "## Out of scope", "## Progress"] {
        assert!(text.contains(h), "{h} missing:\n{text}");
    }
    // Both carry the skeleton, and a different title is still not a duplicate.
    id(&new(&repo, &me, "Write the user guide", "true", false));
    // Refused: a restated title still is one.
    let r = new(&repo, &me, "Sync over the relay again", "true", false);
    assert_eq!(r.rule.as_deref(), Some("new.similar"), "{}", r.text);
}

#[test]
fn next_puts_objectives_first_and_offers_the_oldest_ready_item_whole_and_last() {
    let (_s, repo) = repo();
    let me = session("a");
    id(&new(&repo, &me, "Ship 0.8", "true", true));
    let a = id(&new(&repo, &me, "Sync over the relay", "true", false));
    let b = id(&new(&repo, &me, "Write the user guide", "true", false));
    std::fs::create_dir_all(repo.root.join("spec")).unwrap();
    std::fs::write(
        repo.root.join("spec/argos.md"),
        "# Argos\n\n## Sync\n1. Two peers converge.\n\n## Auth\n1. Tokens expire.\n",
    )
    .unwrap();
    append(
        &file(&repo, &a),
        "- read relay.rs\n- tests 3/5; see spec/argos.md#sync\n",
    );
    commit(&repo.root, "spec");

    let t = next::next(&repo, &me, false).text;
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s:?} missing:\n{t}"));
    assert!(
        at("Objectives:\n- Ship 0.8") < at("spec/argos.md#sync: Sync"),
        "{t}"
    );
    assert!(at("spec/argos.md#auth: Auth") < at(&format!("Next: {a} Sync over the relay")));
    assert!(
        at(&format!("{b} Write the user guide")) < at("Next:"),
        "{t}"
    );
    // The linked section, then the item last, with only its newest entry.
    assert!(at("== spec/argos.md#sync\n## Sync\n1. Two peers converge.") < at("== work/"));
    assert!(
        t.contains("(1 earlier entry: see work/") && t.contains("- tests 3/5"),
        "{t}"
    );
    assert!(
        !t.contains("== spec/argos.md#auth"),
        "an unlinked section is only indexed:\n{t}"
    );
    // Refused: the objective is never the item, nor is work another session holds.
    assert!(!t[at("Next:")..].contains("Ship 0.8"), "{t}");
    let r = verbs::take(&repo, &a, &session("b"), None);
    assert_eq!(r.code, 0, "{}", r.text);
    let t = next::next(&repo, &me, false).text;
    assert!(
        t.contains(&format!("Next: {b} Write the user guide")),
        "{t}"
    );
    assert!(
        t.contains(&format!("{a} Sync over the relay (work/")) && t.contains("[taken by shell:b]")
    );
    // The holder's own view puts its work first.
    let t = next::next(&repo, &session("b"), false).text;
    assert!(
        t.contains(&format!("Yours: {a} Sync over the relay")),
        "{t}"
    );
    // `[next] full = true`: the whole spec, and no index.
    append(
        &repo.root.join("openwarrant.toml"),
        "\n[next]\nfull = true\n",
    );
    let t = next::next(&repo, &me, false).text;
    assert!(
        t.contains("== spec/argos.md\n# Argos") && !t.contains("Spec index"),
        "{t}"
    );
}

#[test]
fn take_right_after_next_says_so_in_one_line_and_again_reprints() {
    let (_s, repo) = repo();
    let me = session("a");
    let a = id(&new(&repo, &me, "Sync over the relay", "true", false));
    next::next(&repo, &me, false);
    let t = verbs::take(&repo, &a, &me, None).text;
    assert!(t.contains("as `war next` printed them"), "{t}");
    assert!(!t.contains("== work/"), "printed again:\n{t}");
    // Once: the next take prints the document, as the line says.
    let t = verbs::take(&repo, &a, &me, None).text;
    assert!(t.contains("== work/"), "{t}");
    // Refused: a session that was shown nothing gets the document whole.
    let b = id(&new(&repo, &me, "Write the user guide", "true", false));
    let t = verbs::take(&repo, &b, &session("c"), None).text;
    assert!(t.contains("== work/"), "{t}");
}

#[test]
fn a_claim_closes_untaken_work_once_committed_and_in_this_history() {
    let (_s, repo) = repo();
    let me = session("a");
    let a = id(&new(&repo, &me, "Add b", "test -f src/b.txt", false));
    // Refused: open, not taken, and no claim.
    let r = verbs::done(&repo, Some(&a), &me);
    assert_eq!(r.rule.as_deref(), Some("done.not-taken"), "{}", r.text);
    std::fs::write(repo.root.join("src/b.txt"), "b\n").unwrap();
    let work = commit(&repo.root, "add b");
    let path = file(&repo, &a);
    append(&path, &format!("- done at {}: added b\n", &work[..9]));
    // Refused: the claim is not committed.
    let r = verbs::done(&repo, Some(&a), &me);
    assert_eq!(
        r.rule.as_deref(),
        Some("done.claim-uncommitted"),
        "{}",
        r.text
    );
    commit(&repo.root, "claim");
    let r = verbs::done(&repo, Some(&a), &me);
    assert_eq!(r.code, 0, "{}", r.text);
    assert!(r.text.starts_with(&format!("{a} done")), "{}", r.text);
    let log = verbs::log(&repo, std::slice::from_ref(&a)).text;
    assert!(log.contains("ext.claim.by: git:Tess"), "{log}");
    assert!(
        log.contains(&format!("ext.claim.commit: {}", &work[..9])),
        "{log}"
    );
    assert!(!path.exists(), "the closing commit removes the file");
    // Refused: a claim naming a commit this history does not hold.
    let b = id(&new(&repo, &me, "Add c", "true", false));
    append(&file(&repo, &b), "- done at 0123456789abcdef: elsewhere\n");
    commit(&repo.root, "claim c");
    let r = verbs::done(&repo, Some(&b), &me);
    assert_eq!(
        r.rule.as_deref(),
        Some("done.claim-elsewhere"),
        "{}",
        r.text
    );
}

#[test]
fn done_with_nothing_held_closes_every_item_claimed_done_and_only_those() {
    let (_s, repo) = repo();
    let me = session("a");
    let a = id(&new(&repo, &me, "Add b", "test -f src/b.txt", false));
    let b = id(&new(&repo, &me, "Add c", "test -f src/c.txt", false));
    let c = id(&new(&repo, &me, "Add d", "true", false));
    std::fs::write(repo.root.join("src/b.txt"), "b\n").unwrap();
    append(&file(&repo, &a), "- done\n");
    // Refused: b claims done but its check fails; c claims nothing.
    append(&file(&repo, &b), "- done\n");
    commit(&repo.root, "b, and two claims");
    let r = verbs::done(&repo, None, &session("z"));
    assert!(r.text.starts_with(&format!("{a} done\n")), "{}", r.text);
    assert!(
        r.text.contains(&format!("done.fail: {b} done.run[0] FAIL")),
        "{}",
        r.text
    );
    assert!(!r.text.contains(&format!("{c} done")), "{}", r.text);
    assert_ne!(r.code, 0, "a failing claim is not a pass: {}", r.text);
    let ls = verbs::ls(&repo, false, &me).text;
    assert!(
        !ls.contains(&a) && ls.contains(&b) && ls.contains(&c),
        "{ls}"
    );
    // Nothing claims done any more: refused, as before.
    std::fs::write(
        file(&repo, &b),
        std::fs::read_to_string(file(&repo, &b))
            .unwrap()
            .replace("- done\n", "- tried\n"),
    )
    .unwrap();
    commit(&repo.root, "b unclaimed");
    let r = verbs::done(&repo, None, &session("z"));
    assert_eq!(r.rule.as_deref(), Some("done.which"), "{}", r.text);
}

#[test]
fn the_repository_checks_run_first_under_their_own_keys() {
    let (_s, repo) = repo();
    let me = session("a");
    append(
        &repo.root.join("openwarrant.toml"),
        "\n[done]\nrun = [\"test -f repo.ok\"]\n",
    );
    commit(&repo.root, "the repository's check");
    let repo = Repo::open(&repo.root).unwrap();
    let a = id(&new(&repo, &me, "Add b", "test -f src/b.txt", false));
    std::fs::write(repo.root.join("src/b.txt"), "b\n").unwrap();
    append(&file(&repo, &a), "- done\n");
    commit(&repo.root, "b");
    // Refused: the document's own check passes, the repository's fails.
    let r = verbs::done(&repo, Some(&a), &me);
    assert!(
        r.text
            .starts_with(&format!("done.fail: {a} repo.run[0] FAIL")),
        "{}",
        r.text
    );
    std::fs::write(repo.root.join("repo.ok"), "").unwrap();
    commit(&repo.root, "repo ok");
    let r = verbs::done(&repo, Some(&a), &me);
    assert!(r.text.starts_with(&format!("{a} done")), "{}", r.text);
    let log = verbs::log(&repo, std::slice::from_ref(&a)).text;
    assert!(log.contains("key: repo.run[0]"), "{log}");
    assert!(log.contains("key: done.run[0]"), "{log}");
}

#[test]
fn only_init_agents_writes_the_finder_and_a_just_recipe_once() {
    let (_s, repo) = repo();
    let script = repo.root.join("work/next");
    // The lean cut: plain `war init` puts nothing in front of an agent.
    assert!(!script.exists() && !repo.root.join("AGENTS.md").exists());
    std::fs::write(repo.root.join("justfile"), "build:\n    cargo build\n").unwrap();
    let wrote = verbs::init_agents(&repo.root).unwrap();
    assert!(
        wrote.iter().any(|w| w == "work/next") && wrote.iter().any(|w| w == "AGENTS.md"),
        "{wrote:?}"
    );
    let text = std::fs::read_to_string(&script).unwrap();
    assert!(
        text.starts_with("#!/bin/sh") && !text.contains("@VERSION@"),
        "{text}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&script).unwrap().permissions().mode() & 0o111,
            0o111
        );
    }
    let just = std::fs::read_to_string(repo.root.join("justfile")).unwrap();
    assert!(
        just.contains("next *args:\n    @sh work/next {{args}}"),
        "{just}"
    );
    // Refused: a second run writes neither again.
    let wrote = verbs::init_agents(&repo.root).unwrap();
    assert!(
        !wrote
            .iter()
            .any(|w| w.contains("justfile") || w == "work/next"),
        "{wrote:?}"
    );
}

#[test]
fn ls_and_next_offer_the_same_item_in_the_order_the_files_were_added() {
    let (_s, repo) = repo();
    let me = session("a");
    // Written by hand and committed together, as a writer hands them over:
    // the ids run against the paths, so an order by id would pick the last.
    // `war init` makes no `work/` (the lean cut), so the writer does.
    std::fs::create_dir_all(repo.root.join("work")).unwrap();
    for (path, id, title, kind) in [
        ("a-goal.md", "OW-AAAA", "The goal", "kind = \"objective\"\n"),
        ("b-first.md", "OW-ZZZZ", "First step", ""),
        ("c-second.md", "OW-MMMM", "Second step", ""),
    ] {
        std::fs::write(
            repo.root.join("work").join(path),
            format!("+++\nid = \"{id}\"\ntitle = \"{title}\"\n{kind}\n[done]\nrun = [\"true\"]\n+++\nWhat to do.\n"),
        )
        .unwrap();
    }
    commit(&repo.root, "handoff");
    let ls = verbs::ls(&repo, false, &me).text;
    assert!(ls.contains("next: OW-ZZZZ (First step)"), "{ls}");
    let next = next::next(&repo, &me, false).text;
    assert!(next.contains("Next: OW-ZZZZ First step"), "{next}");
    // Refused: the objective, oldest of all, is offered by neither.
    assert!(!ls.contains("next: OW-AAAA") && !next.contains("Next: OW-AAAA"));
    // The order is the listing's too, not only the pick.
    assert!(
        ls.find("OW-ZZZZ").unwrap() < ls.find("OW-MMMM").unwrap(),
        "{ls}"
    );
}
