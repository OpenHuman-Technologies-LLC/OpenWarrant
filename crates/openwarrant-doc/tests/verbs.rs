// SPDX-License-Identifier: Apache-2.0
//! The verbs (#517 stage 3) through the library, each guarantee beside the
//! refusal that shows it holds. Sessions are given, never detected, so the
//! performer and a second session are exact. Every repository is a throwaway
//! one; no call reaches a signing agent.

use openwarrant_doc::brief;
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
        prove: vec![],
        review: false,
        owns: owns.iter().map(|s| (*s).into()).collect(),
        done: done.iter().map(|s| (*s).into()).collect(),
        ..NewArgs::default()
    };
    verbs::new(repo, &a, me)
}

/// What a closing `war done` ends with: the lines `war ls` prints.
fn state(repo: &Repo, me: &Session) -> String {
    verbs::ls(repo, false, me).text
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
    let want = format!("{id} done\n{}", state(&repo, &me));
    assert_eq!((d.code, d.text.as_str()), (0, want.as_str()));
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
fn a_change_outside_owns_is_recorded_and_what_was_there_before_is_not() {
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
    // Argos 0.8 trial 5: a refusal here became a drop, and the record went
    // with it. The close records the path instead.
    let r = verbs::done(&repo, Some(&id), &me);
    assert_eq!((r.code, r.rule.as_deref()), (0, None), "{}", r.text);
    assert!(
        r.text.starts_with(&format!(
            "{id} done\nrecorded: 1 path(s) outside owns; full list: "
        )) && r.text.contains("  ./: stray.txt\n")
            && !r.text.contains("before.txt")
            && !r.text.contains("own/"),
        "{}",
        r.text
    );
    let log = verbs::log(&repo, std::slice::from_ref(&id)).text;
    assert!(log.contains("ext.limits.outside: 1: stray.txt"), "{log}");
}

#[test]
fn a_change_under_limits_deny_is_still_refused() {
    let (_s, repo) = repo();
    let me = session("perf");
    let id = id_of(&new(&repo, &me, "Denied path", &[], &["true"]));
    let path = repo.root.join(repo.work_dir()).join("denied-path.md");
    let text = std::fs::read_to_string(&path).unwrap();
    // A table goes last in the header, before its closing `+++`.
    let end = text.rfind("+++\n").unwrap();
    let text = format!(
        "{}[limits]\ndeny = [\"secret/**\"]\n{}",
        &text[..end],
        &text[end..]
    );
    std::fs::write(&path, text).unwrap();
    std::fs::create_dir_all(repo.root.join("secret")).unwrap();
    std::fs::write(repo.root.join("secret/k.txt"), "k\n").unwrap();
    let r = verbs::done(&repo, Some(&id), &me);
    assert_eq!(
        (r.code, r.rule.as_deref()),
        (1, Some("limits.denied")),
        "{}",
        r.text
    );
    assert!(r.text.contains("secret/: k.txt"), "{}", r.text);
}

#[test]
fn ls_ends_with_next_and_a_repeat_is_unchanged_for_one_session_only() {
    let (_s, repo) = repo();
    let me = session("s1");
    let a = NewArgs {
        title: "Write the changelog".into(),
        prove: vec![],
        review: false,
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
    assert!(
        second.starts_with("unchanged (") && second.contains("--full reprints"),
        "{second}"
    );
    assert_eq!(
        verbs::repeat(&repo, &me, "ls", &ls.text, false),
        ls.text,
        "asking again right after `unchanged` reprints"
    );
    assert!(verbs::repeat(&repo, &me, "ls", &ls.text, false).starts_with("unchanged ("));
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

// ── the blind verifier (§4.4.1) ────────────────────────────────────────────
// A fake verifier, a shell script, stands in for a model: no test reaches one.

const FAKE: &str = r#"#!/bin/sh
d=$1
n=$(( $(cat "$d/calls" 2>/dev/null || echo 0) + 1 )); echo "$n" >"$d/calls"
cat >"$d/packet.$n"
env >"$d/env.$n"
[ -f "$d/sleep" ] && sleep "$(cat "$d/sleep")"
if [ -f "$d/reply" ]; then cat "$d/reply"; else
  awk 'BEGIN{printf "{\"claims\":["; s=""}
       /^\[[0-9]+\] /{i=substr($1,2,length($1)-2); getline t; v=(t ~ /\(false\)/)?"FAIL":"PASS";
         printf "%s{\"index\":%s,\"verdict\":\"%s\",\"reason\":\"fake %s\"}", s, i, v, v; s=","}
       /^## Results/{exit}
       END{print "]}"}' "$d/packet.$n"
fi
exit "$(cat "$d/rc" 2>/dev/null || echo 0)"
"#;

/// A repository whose `[verify]` names the fake, with its control directory.
fn verified(timeout: u64) -> (Scratch, Scratch, Repo, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let (s, repo) = repo();
    let ctl = s.0.with_extension("ctl");
    let _ = std::fs::remove_dir_all(&ctl);
    std::fs::create_dir_all(&ctl).unwrap();
    let fake = ctl.join("fake-verifier");
    std::fs::write(&fake, FAKE).unwrap();
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = repo.root.join("openwarrant.toml");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str(&format!(
        "\n[verify]\nargv = [{:?}, {:?}]\ntimeout = {timeout}\n",
        fake.display().to_string(),
        ctl.display().to_string()
    ));
    std::fs::write(&config, text).unwrap();
    git(&repo.root, &["add", "-A"]);
    git(
        &repo.root,
        &["-c", "commit.gpgsign=false", "commit", "-qm", "verify"],
    );
    let repo = Repo::open(&repo.root).unwrap();
    (s, Scratch(ctl.clone()), repo, ctl)
}

/// Add header lines at the end of a document's header, after its `[done]`.
fn add(repo: &Repo, rel: &str, lines: &str) {
    let path = repo.root.join(rel);
    let text = std::fs::read_to_string(&path).unwrap();
    let end = text.rfind("+++\n").unwrap();
    let out = format!("{}{lines}+++\n{}", &text[..end], &text[end + 4..]);
    std::fs::write(&path, out).unwrap();
}

fn calls(ctl: &Path) -> usize {
    std::fs::read_to_string(ctl.join("calls")).map_or(0, |s| s.trim().parse().unwrap())
}

fn left(repo: &Repo) -> usize {
    std::fs::read_dir(repo.root.join(".git/ow/verify")).map_or(0, |d| d.count())
}

#[test]
fn the_verifier_judges_once_records_and_reuses_a_pass() {
    let (_s, _c, repo, ctl) = verified(20);
    let me = session("perf");
    let id = id_of(&new(
        &repo,
        &me,
        "Notes list every change",
        &["n/**"],
        &["true"],
    ));
    let rel = "work/notes-list-every-change.md";
    add(
        &repo,
        rel,
        "sign = [\"owner\"]\n[[done.prove]]\nclaim = \"every change listed\"\nagent = \"Read n/.\"\n[done.review]\nby = \"agent\"\n",
    );
    std::fs::create_dir_all(repo.root.join("n")).unwrap();
    std::fs::write(repo.root.join("n/a.txt"), "one\n").unwrap();
    let wait = format!("{id} waiting on sign owner\n");
    let d = verbs::done(&repo, Some(&id), &me);
    assert_eq!((d.code, d.text.as_str()), (0, wait.as_str()));
    assert_eq!(calls(&ctl), 1, "one run for the claim and the review");
    let packet = std::fs::read_to_string(ctl.join("packet.1")).unwrap();
    assert!(packet.contains("[0] done.prove[0] (claim)\nclaim: every change listed\n"));
    assert!(packet.contains("[1] done.review (review"));
    assert!(packet.contains("+one"), "the diff from the take's base");
    let env = std::fs::read_to_string(ctl.join("env.1")).unwrap();
    assert!(env.contains("OPENWARRANT_VERIFIER=1"));
    assert!(!env.contains("SSH_AUTH_SOCK=") && !env.contains("OPENWARRANT_SESSION_ID="));
    let log = verbs::log(&repo, std::slice::from_ref(&id)).text;
    assert!(
        log.contains("verifier key: done.prove[0]; verifier: fake-verifier; prove: every change listed | PASS; why: fake PASS"),
        "{log}"
    );
    let again = verbs::done(&repo, Some(&id), &me);
    assert_eq!((again.code, again.text.as_str()), (0, wait.as_str()));
    assert_eq!(calls(&ctl), 1, "the same tree reuses the PASS");
    std::fs::write(repo.root.join("n/a.txt"), "two\n").unwrap();
    verbs::done(&repo, Some(&id), &me);
    assert_eq!(calls(&ctl), 2, "a changed tree runs it again");
    assert_eq!(left(&repo), 0, "the throwaway worktree is gone");
}

#[test]
fn a_fail_refuses_and_no_verdict_is_unknown() {
    let (_s, _c, repo, ctl) = verified(5);
    let me = session("perf");
    let id = id_of(&new(&repo, &me, "Parser stays fast", &["p/**"], &["true"]));
    let rel = "work/parser-stays-fast.md";
    add(
        &repo,
        rel,
        "[[done.prove]]\nclaim = \"under a millisecond (false)\"\nagent = \"Time it.\"\n",
    );
    let f = verbs::done(&repo, Some(&id), &me);
    assert_eq!(
        (f.code, f.rule.as_deref(), f.text.as_str()),
        (
            1,
            Some("done.fail"),
            format!("done.fail: {id} done.prove[0] FAIL: verifier: fake FAIL\n").as_str()
        )
    );
    for (file, body, want) in [
        (
            "reply",
            "not json",
            "verifier output is not a verdict object",
        ),
        ("rc", "4", "exited 4"),
        ("sleep", "60", "no verdict within 5s"),
    ] {
        std::fs::write(ctl.join(file), body).unwrap();
        let u = verbs::done(&repo, Some(&id), &me);
        assert_eq!(
            (u.code, u.rule.as_deref()),
            (2, Some("done.unknown")),
            "{}",
            u.text
        );
        assert!(u.text.contains(want), "{file}: {}", u.text);
        assert!(repo.root.join(rel).exists());
        assert_eq!(left(&repo), 0, "{file}: the throwaway worktree is gone");
        std::fs::remove_file(ctl.join(file)).unwrap();
    }
}

#[test]
fn without_a_verifier_an_agent_review_is_one_unknown_line_not_waiting() {
    let (_s, repo) = repo();
    let me = session("perf");
    let id = id_of(&new(&repo, &me, "Loader review", &["l/**"], &["true"]));
    add(
        &repo,
        "work/loader-review.md",
        "[done.review]\nby = \"agent\"\n",
    );
    let u = verbs::done(&repo, Some(&id), &me);
    assert_eq!(
        (u.code, u.text.as_str()),
        (
            2,
            format!(
                "done.unknown: {id} done.review UNKNOWN: no verifier: set [verify] argv in openwarrant.toml\n"
            )
            .as_str()
        )
    );
}

#[test]
fn init_writes_a_detected_verifier_once() {
    let (_s, repo) = repo();
    let argv = vec!["claude".to_string(), "-p".to_string()];
    let r = verbs::init_with(&repo.root, Some("OW"), Some(("claude", argv.clone())));
    assert_eq!(
        r.text,
        "format 2 (OW): wrote openwarrant.toml; verifier: claude\n"
    );
    let again = verbs::init_with(&repo.root, Some("OW"), Some(("claude", argv)));
    assert_eq!(again.text, "format 2 (OW): already set up\n");
    let c = Repo::open(&repo.root).unwrap();
    let v = openwarrant_doc::verify::config(&c.config).unwrap().unwrap();
    assert_eq!(v.argv, ["claude", "-p"]);
}

// ── the session-start brief (`war hook context`) ───────────────────────────

#[test]
fn the_brief_is_the_held_document_within_budget_and_nothing_else() {
    let (_s, repo) = repo();
    let me = session("holder");
    assert_eq!(brief::held(&repo, &me, brief::BUDGET), "", "nothing held");
    let id = id_of(&new(
        &repo,
        &me,
        "Refresh expired tokens",
        &["src/**"],
        &["true"],
    ));
    let rel = "work/refresh-expired-tokens.md";
    let path = repo.root.join(rel);
    // `context` goes at the top of the header: after `[done]` it would be
    // `done.context`.
    let text = std::fs::read_to_string(&path).unwrap();
    let text = text.replacen("+++\n", "+++\ncontext = [\"src/a.txt\"]\n", 1);
    std::fs::write(&path, format!("{text}MARKER-BODY why it matters.\n")).unwrap();
    let brief = brief::held(&repo, &me, brief::BUDGET);
    assert_eq!(
        brief,
        format!(
            "OpenWarrant: this session holds {id}: Refresh expired tokens ({rel})\n\
             context: src/a.txt\n{}## Progress\nMARKER-BODY why it matters.\n",
            // The skeleton `war new` writes, its empty sections left out.
            openwarrant_doc::next::SKELETON
                .split("\n\n## ")
                .next()
                .unwrap()
                .to_owned()
                + "\n\n"
        )
    );
    // Refusals: another session, open work nobody took, and closed work
    // all print nothing.
    assert_eq!(brief::held(&repo, &session("other"), brief::BUDGET), "");
    let a = NewArgs {
        title: "Write the changelog".into(),
        prove: vec![],
        review: false,
        done: vec!["true".into()],
        open: true,
        ..NewArgs::default()
    };
    id_of(&verbs::new(&repo, &a, &session("other")));
    assert_eq!(brief::held(&repo, &session("other"), brief::BUDGET), "");
    let d = verbs::drop(&repo, &id, "superseded by a plan", &me);
    assert_eq!(d.code, 0, "{}", d.text);
    assert_eq!(brief::held(&repo, &me, brief::BUDGET), "", "closed");
}

#[test]
fn a_long_brief_is_cut_at_a_line_and_says_where_the_rest_is() {
    let (_s, repo) = repo();
    let me = session("holder");
    id_of(&new(&repo, &me, "Long plan", &["src/**"], &["true"]));
    let path = repo.root.join("work/long-plan.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let line = "A line of a long plan, which no session start needs whole.\n";
    std::fs::write(&path, format!("{text}{}", line.repeat(200))).unwrap();
    // 400: past the header line and the skeleton's two lines, so the cut
    // falls inside the plan.
    for budget in [brief::BUDGET, 400] {
        let brief = brief::held(&repo, &me, budget);
        assert!(brief.len() <= budget, "{} > {budget}", brief.len());
        assert!(
            brief.ends_with(&format!(
                "needs whole.\n… cut to {budget} bytes; the rest is in work/long-plan.md\n"
            )),
            "{brief}"
        );
        assert!(brief.starts_with("OpenWarrant: this session holds "));
    }
}

#[test]
fn forgetting_makes_the_next_repeat_print_in_full() {
    let (_s, repo) = repo();
    let me = session("s1");
    verbs::repeat(&repo, &me, "ls", "listing\n", false);
    assert!(verbs::repeat(&repo, &me, "ls", "listing\n", false).starts_with("unchanged ("));
    verbs::forget(&repo, &session("s2"));
    assert_eq!(
        verbs::repeat(&repo, &me, "ls", "listing\n", false),
        "listing\n",
        "asked again right after `unchanged`"
    );
    assert!(
        verbs::repeat(&repo, &me, "ls", "listing\n", false).starts_with("unchanged ("),
        "another session's forget leaves this one's record"
    );
    verbs::forget(&repo, &me);
    assert_eq!(
        verbs::repeat(&repo, &me, "ls", "listing\n", false),
        "listing\n"
    );
}

/// `war new --prove CLAIM --review` writes an `agent` claim and an agent
/// review (§4.3, §4.4) that the reader accepts; without a verifier, `done`
/// leaves both UNKNOWN and the work open (never PASS).
#[test]
fn prove_and_review_reach_the_header_and_never_pass_alone() {
    let (_s, repo) = repo();
    let me = session("perf");
    // No verifier: the claims cannot PASS by themselves (§4.4.1 Unconfigured).
    let toml = repo.root.join("openwarrant.toml");
    let cfg = std::fs::read_to_string(&toml).unwrap();
    let cfg: String = cfg
        .lines()
        .filter(|l| !l.starts_with("argv"))
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&toml, format!("{cfg}\n")).unwrap();
    git(&repo.root, &["add", "-A"]);
    git(
        &repo.root,
        &["-c", "commit.gpgsign=false", "commit", "-qm", "no verifier"],
    );
    let a = NewArgs {
        title: "Every tab load passes policy".into(),
        owns: vec!["src/**".into()],
        done: vec!["true".into()],
        prove: vec!["every new tab load passes the net policy".into()],
        review: true,
        ..NewArgs::default()
    };
    let r = verbs::new(&repo, &a, &me);
    assert_eq!(r.code, 0, "{}", r.text);
    let text =
        std::fs::read_to_string(repo.root.join("work/every-tab-load-passes-policy.md")).unwrap();
    assert!(text.contains("[[done.prove]]"), "{text}");
    assert!(
        text.contains("claim = \"every new tab load passes the net policy\""),
        "{text}"
    );
    assert!(
        text.contains("agent = \"Establish on this tree that: every new tab load"),
        "{text}"
    );
    assert!(
        !text.contains("cmd ="),
        "an agent claim carries no cmd: {text}"
    );
    assert!(text.contains("[done.review]\nby = \"agent\""), "{text}");
    std::fs::write(repo.root.join("src/b.txt"), "b\n").unwrap();
    let d = verbs::done(&repo, None, &me);
    assert_ne!(d.code, 0, "{}", d.text);
    assert!(
        d.text.contains("no verifier"),
        "UNKNOWN for want of a verifier: {}",
        d.text
    );
    assert!(
        repo.root
            .join("work/every-tab-load-passes-policy.md")
            .exists(),
        "still open"
    );
}

// ── the plan review (plan.rs) ──────────────────────────────────────────────

/// The commit messages on the archive's first-parent line.
fn archive_log(repo: &Repo) -> String {
    let out = Command::new("git")
        .current_dir(&repo.root)
        .args(["log", "--first-parent", "--format=%B", "refs/ow/archive"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn open_new(repo: &Repo, me: &Session, title: &str, owns: &str) -> String {
    let a = NewArgs {
        title: title.into(),
        owns: vec![owns.into()],
        done: vec!["true".into()],
        open: true,
        ..NewArgs::default()
    };
    id_of(&verbs::new(repo, &a, me))
}

/// Append `text` to `openwarrant.toml`, committed; the repository read again.
fn configure(repo: &Repo, text: &str) -> Repo {
    let config = repo.root.join("openwarrant.toml");
    let mut t = std::fs::read_to_string(&config).unwrap();
    t.push_str(text);
    std::fs::write(&config, t).unwrap();
    git(&repo.root, &["add", "-A"]);
    git(
        &repo.root,
        &["-c", "commit.gpgsign=false", "commit", "-qm", "config"],
    );
    Repo::open(&repo.root).unwrap()
}

/// Only the last close reviews the plan, once, over every document it
/// closed; a PASS is one line and recorded, and the next plan starts after it.
#[test]
fn the_last_close_reviews_the_plan_once_and_the_next_plan_starts_after_it() {
    let (_s, _c, repo, ctl) = verified(20);
    let me = session("perf");
    let a = open_new(&repo, &me, "Downloads write to disk", "dl/**");
    let b = open_new(&repo, &me, "Tabs open from the keyboard", "tabs/**");
    assert_eq!(verbs::take(&repo, &a, &me, None).code, 0);
    std::fs::create_dir_all(repo.root.join("dl")).unwrap();
    std::fs::write(repo.root.join("dl/x.txt"), "xdl\n").unwrap();
    let d = verbs::done(&repo, Some(&a), &me);
    let want = format!("{a} done\n{}", state(&repo, &me));
    assert_eq!((d.code, d.text.as_str()), (0, want.as_str()));
    assert!(want.contains(&format!("next: war take {b} ")), "{want}");
    assert_eq!(calls(&ctl), 0, "a document is still open: no plan review");

    assert_eq!(verbs::take(&repo, &b, &me, None).code, 0);
    std::fs::create_dir_all(repo.root.join("tabs")).unwrap();
    std::fs::write(repo.root.join("tabs/y.txt"), "ytabs\n").unwrap();
    let d = verbs::done(&repo, Some(&b), &me);
    let want = format!(
        "{b} done\nplan review: PASS over 2 documents: fake PASS\n{}",
        state(&repo, &me)
    );
    assert_eq!((d.code, d.text.as_str()), (0, want.as_str()));
    assert_eq!(calls(&ctl), 1, "exactly one review for the plan");
    let p = std::fs::read_to_string(ctl.join("packet.1")).unwrap();
    assert!(
        p.contains("[0] plan.review (review of the whole plan)\nfocus: Does the finished tree")
    );
    assert!(
        p.contains(&format!("### {a}: Downloads write to disk")),
        "{p}"
    );
    assert!(
        p.contains(&format!("### {b}: Tabs open from the keyboard")),
        "{p}"
    );
    assert!(
        p.contains("+xdl") && p.contains("+ytabs"),
        "the whole plan's diff: {p}"
    );
    let env = std::fs::read_to_string(ctl.join("env.1")).unwrap();
    assert!(env.contains("OPENWARRANT_VERIFIER=1") && !env.contains("SSH_AUTH_SOCK="));
    assert_eq!(left(&repo), 0, "the throwaway worktree is gone");
    let log = archive_log(&repo);
    assert!(
        log.starts_with(&format!("ow-event: review\nid: {b}\ntree: ")),
        "{log}"
    );
    assert!(
        log.contains("key: plan.review\nreview: plan | PASS\nwhy: fake PASS\n"),
        "{log}"
    );
    assert!(log.contains(&format!("ext.plan.docs: {a} {b}\n")), "{log}");
    assert_eq!(verbs::log(&repo, &[]).code, 0, "the record still reads");

    let c = id_of(&new(
        &repo,
        &me,
        "History survives a restart",
        &["hist/**"],
        &["true"],
    ));
    std::fs::create_dir_all(repo.root.join("hist")).unwrap();
    std::fs::write(repo.root.join("hist/z.txt"), "zhist\n").unwrap();
    let d = verbs::done(&repo, Some(&c), &me);
    assert_eq!(
        d.text,
        format!(
            "{c} done\nplan review: PASS over 1 document: fake PASS\n{}",
            state(&repo, &me)
        )
    );
    let p = std::fs::read_to_string(ctl.join("packet.2")).unwrap();
    assert!(
        p.contains(&format!("### {c}: ")) && !p.contains(&format!("### {a}: ")),
        "{p}"
    );
    assert!(
        p.contains("+zhist") && !p.contains("+xdl"),
        "the base is after the review: {p}"
    );
}

/// FAIL: recorded, the findings printed, a follow-up taken whose claims are
/// the findings, and exit 1. The follow-up's verifier judges those and
/// nothing new; a plan of that one document asks nothing more.
#[test]
fn a_failing_plan_review_opens_a_follow_up_and_exits_1() {
    let (_s, _c, repo, ctl) = verified(20);
    let me = session("perf");
    let a = id_of(&new(
        &repo,
        &me,
        "Downloads write to disk",
        &["dl/**"],
        &["test -d dl"],
    ));
    std::fs::create_dir_all(repo.root.join("dl")).unwrap();
    std::fs::write(repo.root.join("dl/x.txt"), "x\n").unwrap();
    std::fs::write(
        ctl.join("reply"),
        r#"{"claims":[{"index":0,"verdict":"FAIL","reason":"downloads never reach the repaint loop; new tabs skip the net policy"}]}"#,
    )
    .unwrap();
    let d = verbs::done(&repo, Some(&a), &me);
    assert_eq!(
        (d.code, d.rule.as_deref()),
        (1, Some("plan.review-fail")),
        "{}",
        d.text
    );
    let f = id_of(&d);
    assert_ne!(f, a);
    let lines: Vec<&str> = d.text.lines().collect();
    assert_eq!(
        lines[0],
        format!(
            "plan.review-fail: {a} closed, but the plan review of 1 document FAILED; {f} taken with the findings"
        )
    );
    assert_eq!(
        lines[1..4],
        [
            "  - downloads never reach the repaint loop",
            "  - new tabs skip the net policy",
            format!("{a} done").as_str()
        ]
    );
    // Then where things stand: the follow-up is the work now held.
    assert_eq!(lines[4..].join("\n") + "\n", state(&repo, &me));
    let rel = "work/plan-review-downloads-never-reach-the-repaint.md";
    let text = std::fs::read_to_string(repo.root.join(rel)).unwrap();
    // Each finding is a claim; nothing asks for a fresh open review (Argos
    // 0.8 trial 5: such a follow-up FAILed 12 times on new edge cases).
    assert!(!text.contains("[done.review]"), "{text}");
    assert!(
        text.contains("claim = \"this no longer holds: new tabs skip the net policy\""),
        "{text}"
    );
    assert!(
        text.contains("run = [\"test -d dl\"]"),
        "the plan's commands: {text}"
    );
    assert!(text.contains("- new tabs skip the net policy\n"), "{text}");
    assert!(archive_log(&repo).contains("review: plan | FAIL\n"));
    assert!(archive_log(&repo).contains(&format!("ext.plan.followup: {f}\n")));
    // Taken by this session: `war done` with no id finds it.
    std::fs::remove_file(ctl.join("reply")).unwrap();
    std::fs::write(repo.root.join("dl/x.txt"), "fixed\n").unwrap();
    let d = verbs::done(&repo, None, &me);
    let want = format!("{f} done\n{}", state(&repo, &me));
    assert_eq!((d.code, d.text.as_str()), (0, want.as_str()));
    assert_eq!(
        calls(&ctl),
        2,
        "the plan review, then the follow-up's own review only"
    );
    let own = std::fs::read_to_string(ctl.join("packet.2")).unwrap();
    assert!(
        own.contains("[0] done.prove[0] (claim)") && own.contains("[1] done.prove[1] (claim)"),
        "{own}"
    );
    assert!(!own.contains("done.review"), "{own}");
}

/// The last open document dropped: the plan review still runs, and names the
/// dropped one with its reason (Argos 0.8 trial 5: the CLI wiring was
/// dropped as "implemented", and no review ever read it). A plan of dropped
/// documents only is not reviewed.
#[test]
fn a_drop_that_ends_the_plan_is_reviewed_with_the_dropped_named() {
    let (_s, _c, repo, ctl) = verified(20);
    let me = session("perf");
    let open = |title: &str, owns: &str| {
        let a = NewArgs {
            title: title.into(),
            owns: vec![owns.into()],
            done: vec!["true".into()],
            open: true,
            ..NewArgs::default()
        };
        id_of(&verbs::new(&repo, &a, &me))
    };
    let a = open("Parse the page", "parse/**");
    let b = open("Wire the parser into the CLI", "cli/**");
    assert_eq!(verbs::take(&repo, &a, &me, None).code, 0);
    assert_eq!(verbs::done(&repo, Some(&a), &me).code, 0);
    assert_eq!(calls(&ctl), 0, "one document still open: no review yet");
    let d = verbs::drop(&repo, &b, "wired already, under the parser's work", &me);
    assert_eq!(d.code, 0, "{}", d.text);
    assert!(
        d.text
            .starts_with(&format!("{b} dropped\nplan review: PASS over 2 documents")),
        "{}",
        d.text
    );
    let packet = std::fs::read_to_string(ctl.join("packet.1")).unwrap();
    assert!(
        packet.contains(&format!(
            "### {b}: Wire the parser into the CLI (dropped: wired already, under the parser's work)"
        )),
        "{packet}"
    );
    let c = open("Only dropped", "x/**");
    let d = verbs::drop(&repo, &c, "not needed", &me);
    assert_eq!(
        (d.code, d.text.as_str()),
        (0, format!("{c} dropped\n").as_str())
    );
    assert_eq!(
        calls(&ctl),
        1,
        "a plan of dropped documents only: no review"
    );
}

/// UNKNOWN is one line, never PASS or FAIL: nothing is opened or recorded.
/// Without `[verify]`, or with `[plan] review = false`, nothing runs.
#[test]
fn an_unknown_plan_review_opens_nothing_and_it_can_be_turned_off() {
    let (_s, repo) = repo();
    let me = session("perf");
    let a = id_of(&new(
        &repo,
        &me,
        "Refresh expired tokens",
        &["src/**"],
        &["true"],
    ));
    let d = verbs::done(&repo, Some(&a), &me);
    assert_eq!(
        d.text,
        format!("{a} done\n{}", state(&repo, &me)),
        "no [verify]: no plan review"
    );

    let repo = configure(&repo, "\n[verify]\nargv = [\"/nonexistent/ow-verifier\"]\n");
    let b = id_of(&new(
        &repo,
        &me,
        "Tokens expire on time",
        &["src/**"],
        &["true"],
    ));
    std::fs::write(repo.root.join("src/b.txt"), "b\n").unwrap();
    let d = verbs::done(&repo, Some(&b), &me);
    assert_eq!(d.code, 0, "{}", d.text);
    let lines: Vec<&str> = d.text.lines().collect();
    assert_eq!(lines.len(), 3, "{}", d.text);
    assert_eq!(lines[0], format!("{b} done"));
    assert!(lines[1].starts_with("plan review: UNKNOWN over 2 documents, nothing opened: verifier /nonexistent/ow-verifier could not start"), "{}", lines[1]);
    assert!(
        !archive_log(&repo).contains("ow-event: review"),
        "nothing recorded"
    );
    assert!(
        verbs::ls(&repo, false, &me)
            .text
            .lines()
            .all(|l| !l.contains("Plan review"))
    );

    let (_s2, _c2, repo2, ctl) = verified(20);
    let repo2 = configure(&repo2, "\n[plan]\nreview = false\n");
    let c = id_of(&new(
        &repo2,
        &me,
        "Refresh expired tokens",
        &["src/**"],
        &["true"],
    ));
    let d = verbs::done(&repo2, Some(&c), &me);
    let want = format!("{c} done\n{}", state(&repo2, &me));
    assert_eq!((d.code, d.text.as_str()), (0, want.as_str()));
    assert_eq!(calls(&ctl), 0, "[plan] review = false: no verifier run");
}

// ── bounds are the user's (owner decision, 2026-12-24) ─────────────────────

/// `openwarrant.toml` with `extra` appended.
fn append_config(repo: &Repo, extra: &str) {
    let path = repo.root.join("openwarrant.toml");
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str(extra);
    std::fs::write(path, text).unwrap();
}

#[test]
fn a_bound_moved_while_the_work_ran_is_recorded_and_named() {
    let (_s, repo) = repo();
    let me = session("perf");
    let id = id_of(&new(
        &repo,
        &me,
        "Moves a bound",
        &["src/**", "openwarrant.toml"],
        &["true"],
    ));
    append_config(
        &repo,
        "\n[run]\ntimeout = 7200\n\n[limits]\ndeny = [\"Cargo.lock\"]\n",
    );
    let r = verbs::done(&repo, Some(&id), &me);
    assert_eq!((r.code, r.rule.as_deref()), (0, None), "{}", r.text);
    let want = "config changed: [run] timeout unset → 7200; [limits] deny +\"Cargo.lock\"\n";
    assert!(r.text.contains(want), "{}", r.text);
    let log = verbs::log(&repo, std::slice::from_ref(&id)).text;
    assert!(
        log.contains(
            "ext.config.changed: [run] timeout unset → 7200; [limits] deny +\"Cargo.lock\""
        ),
        "{log}"
    );
}

#[test]
fn a_bound_left_alone_says_nothing() {
    let (_s, repo) = repo();
    let me = session("perf");
    let id = id_of(&new(&repo, &me, "Leaves bounds", &["src/**"], &["true"]));
    std::fs::write(repo.root.join("src/b.txt"), "b\n").unwrap();
    // A key that is not a bound changes: still no line.
    append_config(&repo, "\n[notes]\nx = 1\n");
    let r = verbs::done(&repo, Some(&id), &me);
    assert_eq!((r.code, r.rule.as_deref()), (0, None), "{}", r.text);
    assert!(!r.text.contains("config changed"), "{}", r.text);
    let log = verbs::log(&repo, std::slice::from_ref(&id)).text;
    assert!(!log.contains("ext.config.changed"), "{log}");
}

fn alive(dir: &Path) -> std::io::Result<()> {
    std::fs::write(dir.join("pid"), std::process::id().to_string())
}

#[test]
fn a_runs_lease_lasts_while_its_job_does_and_no_longer() {
    use openwarrant_doc::{job, lease};
    let (_s, repo) = repo();
    let id = "OW-AAAA";
    let base = repo.git.resolve("HEAD").unwrap().unwrap();
    let me = session(&format!("run-{id}"));
    lease::take(&repo.git, id, &base, &me, &repo.root).unwrap();
    assert!(lease::held(&repo.git, id).unwrap(), "taken now");
    // The shell lease's own expiry has long passed.
    let path = repo.git.local_dir("leases").unwrap().join(id);
    let text = std::fs::read_to_string(&path).unwrap();
    let old: String = text
        .lines()
        .map(|l| {
            if l.starts_with("expires=") {
                "expires=1"
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&path, old + "\n").unwrap();
    assert!(
        !lease::held(&repo.git, id).unwrap(),
        "no job: the shell lease's expiry ends it"
    );
    // Its job is alive: held, however long it has run.
    let job_json = serde_json::json!({"kind": "run", "timeout": null});
    job::detach(&repo.git, &[id, "run"], id, &job_json, &[], alive).unwrap();
    assert!(lease::held(&repo.git, id).unwrap(), "its job is running");
    // Not every expired shell lease: another session's stays ended.
    let other = "OW-BBBB";
    lease::take(&repo.git, other, &base, &session("someone"), &repo.root).unwrap();
    let p2 = repo.git.local_dir("leases").unwrap().join(other);
    let t2 = std::fs::read_to_string(&p2).unwrap();
    let t2 = t2
        .lines()
        .map(|l| {
            if l.starts_with("expires=") {
                "expires=1"
            } else {
                l
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(&p2, t2 + "\n").unwrap();
    job::detach(&repo.git, &[other, "run"], other, &job_json, &[], alive).unwrap();
    assert!(
        !lease::held(&repo.git, other).unwrap(),
        "a job alone holds only a run's own lease"
    );
}
