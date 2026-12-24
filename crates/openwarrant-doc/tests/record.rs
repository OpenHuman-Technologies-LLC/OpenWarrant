// SPDX-License-Identifier: Apache-2.0
//! The record, leases, signatures and derived state (#517 stage 2), each
//! guarantee beside the refusal that shows it holds. Every repository here is
//! a throwaway one with no global or system git config and a scratch HOME;
//! every git call drops SSH_AUTH_SOCK and SSH_AGENT_PID, and the one signing
//! key is generated in the scratch dir. Nothing reaches the owner's keys.

use openwarrant_doc::lease::{self, Liveness, Proc, Session, Took};
use openwarrant_doc::record::{self, Event, PassCache, Recorded};
use openwarrant_doc::sign::{self, Signers};
use openwarrant_doc::{
    CondResult, Doc, Evaluator, Facts, Git, Ground, Outcome, Phase, State, derive,
};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

struct Repo {
    dir: PathBuf,
    git: Git,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A plain command with the isolation every git call here gets.
fn sealed(program: &str, dir: &Path, home: &Path) -> Command {
    let mut c = Command::new(program);
    c.current_dir(dir)
        .env_remove("SSH_AUTH_SOCK")
        .env_remove("SSH_AGENT_PID")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", home);
    c
}

fn sh(c: &mut Command) -> String {
    let out = c.output().unwrap();
    assert!(
        out.status.success(),
        "{c:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn repo() -> Repo {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ow-doc-record-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let work = dir.join("repo");
    std::fs::create_dir_all(&work).unwrap();
    let home = dir.join("home");
    std::fs::create_dir_all(&home).unwrap();
    let git = |args: &[&str]| {
        sh(sealed("git", &work, &home)
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args))
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::create_dir_all(work.join("work")).unwrap();
    std::fs::write(work.join("src.txt"), "one\n").unwrap();
    std::fs::write(
        work.join("work/a.md"),
        "+++\nid = \"OW-AAAA\"\ntitle = \"A\"\n[done]\nrun = [\"true\"]\n+++\n",
    )
    .unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "init"]);
    let g = Git::new(&work)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", &home);
    Repo { dir, git: g }
}

impl Repo {
    fn work(&self) -> PathBuf {
        self.dir.join("repo")
    }
    fn home(&self) -> PathBuf {
        self.dir.join("home")
    }
    fn raw(&self, oid: &str) -> String {
        sh(sealed("git", &self.work(), &self.home()).args(["cat-file", "commit", oid]))
    }
    fn head(&self) -> String {
        self.git.resolve("HEAD").unwrap().unwrap()
    }
}

fn kinds(evs: &[Recorded]) -> Vec<&str> {
    evs.iter().map(|r| r.event.kind.as_str()).collect()
}

// ── The record (§8) ─────────────────────────────────────────────────────────

#[test]
fn an_event_keeps_lines_it_does_not_know_byte_for_byte() {
    let msg = "ow-event: result\nid: OW-AAAA\next.acme.ticket: 42\nnot a field at all\n\nrun: x | PASS | 0.1s | sha256:00\n";
    let e = Event::parse(msg);
    assert_eq!(e.kind, "result");
    assert_eq!(e.field("ext.acme.ticket"), Some("42"));
    assert_eq!(e.render(), msg);
    let alien = Event::parse("Merge branch x\n\nbody\n");
    assert_eq!((alien.kind.as_str(), alien.lines.len()), ("", 3));
    // A value never breaks onto a second line.
    let e = Event::new("edited", "OW-AAAA").with("note", "a\nb\rc");
    assert_eq!(e.render(), "ow-event: edited\nid: OW-AAAA\nnote: a b c\n");
}

#[test]
fn each_event_is_an_empty_tree_commit_on_the_previous_one() {
    let r = repo();
    let a = record::append(&r.git, "OW-AAAA", &Event::new("created", "OW-AAAA")).unwrap();
    let b = record::append(
        &r.git,
        "OW-AAAA",
        &Event::new("started", "OW-AAAA").with("by", "s1"),
    )
    .unwrap();
    let empty =
        sh(sealed("git", &r.work(), &r.home()).args(["hash-object", "-t", "tree", "/dev/null"]));
    for (oid, parent) in [(&a, None), (&b, Some(&a))] {
        let raw = r.raw(oid);
        assert!(raw.starts_with(&format!("tree {empty}\n")), "{raw}");
        let parents: Vec<_> = raw
            .lines()
            .filter_map(|l| l.strip_prefix("parent "))
            .collect();
        assert_eq!(
            parents,
            parent.map(|p| vec![p.as_str()]).unwrap_or_default()
        );
        assert!(!raw.contains("gpgsig"), "never signed by the record writer");
    }
    let evs = record::events(&r.git, "OW-AAAA").unwrap();
    assert_eq!(kinds(&evs), ["created", "started"]);
    assert_eq!(evs[1].event.field("by"), Some("s1"));
    assert_eq!(evs[1].oid, b);
}

#[test]
fn a_compare_and_swap_race_keeps_every_event() {
    let r = repo();
    record::append(&r.git, "OW-AAAA", &Event::new("created", "OW-AAAA")).unwrap();
    // The control: a swap against a stale old value is refused.
    let head = r.git.resolve("refs/ow/OW-AAAA").unwrap().unwrap();
    record::append(&r.git, "OW-AAAA", &Event::new("edited", "OW-AAAA")).unwrap();
    assert!(!r.git.swap("refs/ow/OW-AAAA", &head, Some(&head)).unwrap());
    // Eight writers, five events each, all at once.
    std::thread::scope(|s| {
        for w in 0..8 {
            let git = &r.git;
            s.spawn(move || {
                for n in 0..5 {
                    let e = Event::new("result", "OW-AAAA").with("writer", &format!("{w}.{n}"));
                    record::append(git, "OW-AAAA", &e).unwrap();
                }
            });
        }
    });
    let evs = record::events(&r.git, "OW-AAAA").unwrap();
    let mut seen: Vec<_> = evs.iter().filter_map(|e| e.event.field("writer")).collect();
    seen.sort();
    let mut want: Vec<_> = (0..8)
        .flat_map(|w| (0..5).map(move |n| format!("{w}.{n}")))
        .collect();
    want.sort();
    assert_eq!(seen, want, "no event lost to a race");
    assert_eq!(evs.len(), 42);
}

#[test]
fn the_archive_fold_keeps_every_event_byte_for_byte() {
    let r = repo();
    for id in ["OW-AAAA", "OW-BBBB"] {
        record::append(&r.git, id, &Event::new("created", id)).unwrap();
        record::append(&r.git, id, &Event::new("result", id).with("ext.x.y", "z")).unwrap();
        record::append(&r.git, id, &Event::new("done", id)).unwrap();
    }
    let before = record::events(&r.git, "OW-AAAA").unwrap();
    let bytes: Vec<_> = before.iter().map(|e| r.raw(&e.oid)).collect();
    record::fold(&r.git, "OW-AAAA").unwrap();
    record::fold(&r.git, "OW-BBBB").unwrap();
    record::fold(&r.git, "OW-AAAA").unwrap(); // idempotent
    assert_eq!(
        r.git.resolve("refs/ow/OW-AAAA").unwrap(),
        None,
        "chain ref deleted"
    );
    let refs = sh(sealed("git", &r.work(), &r.home()).args([
        "for-each-ref",
        "--format=%(refname)",
        "refs/ow",
    ]));
    assert_eq!(refs, "refs/ow/archive", "open documents plus one");
    let after = record::events(&r.git, "OW-AAAA").unwrap();
    assert_eq!(after, before);
    assert_eq!(
        after.iter().map(|e| r.raw(&e.oid)).collect::<Vec<_>>(),
        bytes
    );
    assert_eq!(
        record::closing(&after).map(|e| e.kind.as_str()),
        Some("done")
    );
    // The archive head is a two-parent merge: the previous head and the chain.
    let raw = r.raw(&r.git.resolve(record::ARCHIVE).unwrap().unwrap());
    assert_eq!(raw.lines().filter(|l| l.starts_with("parent ")).count(), 2);
    // Refusals: a closed chain takes no new event, and an id with no record
    // here is "not fetched", never an empty history.
    let e = record::append(&r.git, "OW-AAAA", &Event::new("edited", "OW-AAAA")).unwrap_err();
    assert_eq!(e.code, "record.closed");
    assert_eq!(
        record::events(&r.git, "OW-ZZZZ").unwrap_err().code,
        "record.not-fetched"
    );
}

#[test]
fn a_result_keeps_a_digest_and_at_most_twenty_tail_lines() {
    let out: String = (1..=50).map(|i| format!("line {i}\n")).collect();
    let lines = record::result_lines(
        "run",
        "cargo test",
        Outcome::Pass,
        Some((Duration::from_millis(4200), out.as_bytes())),
    );
    assert!(
        lines[0].starts_with("run: cargo test | PASS | 4.2s | sha256:"),
        "{}",
        lines[0]
    );
    assert_eq!(
        lines[0].len(),
        "run: cargo test | PASS | 4.2s | sha256:".len() + 64
    );
    assert_eq!(lines.len(), 21);
    assert_eq!(
        (lines[1].as_str(), lines[20].as_str()),
        ("tail: line 31", "tail: line 50")
    );
    let cached = record::result_lines("run", "cargo test", Outcome::Pass, None);
    assert_eq!(cached, ["run: cargo test | PASS | cached"]);
}

// ── Pass reuse (§8.4) ──────────────────────────────────────────────────────

#[test]
fn pass_reuse_is_keyed_by_command_and_tree() {
    let r = repo();
    let cache = PassCache::open(&r.git).unwrap();
    let counter = r.dir.join("runs");
    let cmd = format!("echo x >> {}", counter.display());
    let doc = Doc::parse(&format!("+++\n[done]\nrun = ['{cmd}']\n+++\n")).unwrap();
    let signers = Signers::new();
    let check_run = |tree: &str, rerun: bool| {
        let ev = Evaluator {
            root: &r.work(),
            timeout: Some(Duration::from_secs(30)),
            session: "v",
            performer: "p",
            ground: Some(Ground {
                git: &r.git,
                events: &[],
                signers: &signers,
                tree: Some(tree),
                blob: None,
                cache: Some(&cache),
                rerun,
                verify: None,
            }),
        };
        ev.evaluate(&doc, Phase::Done).remove(0)
    };
    let runs = || std::fs::read_to_string(&counter).map_or(0, |s| s.lines().count());
    let t1 = r.git.work_tree().unwrap();
    assert_eq!(
        t1,
        r.git.tree_of("HEAD").unwrap(),
        "a clean worktree is HEAD's tree"
    );
    assert_eq!(
        check_run(&t1, false).outcome,
        Outcome::Unknown,
        "nothing cached, not rerun"
    );
    assert_eq!(runs(), 0);
    assert_eq!(check_run(&t1, true).outcome, Outcome::Pass);
    assert_eq!(runs(), 1);
    // Record writes change no tree: the PASS is reused, the command not rerun.
    record::append(&r.git, "OW-AAAA", &Event::new("signed", "OW-AAAA")).unwrap();
    let again = check_run(&r.git.work_tree().unwrap(), true);
    assert_eq!(
        (again.outcome, again.detail.ends_with("cached")),
        (Outcome::Pass, true)
    );
    assert_eq!(runs(), 1);
    // A source change, even uncommitted, is another tree: no reuse.
    std::fs::write(r.work().join("src.txt"), "two\n").unwrap();
    let t2 = r.git.work_tree().unwrap();
    assert_ne!(t1, t2);
    assert_eq!(check_run(&t2, false).outcome, Outcome::Unknown);
    assert_eq!(check_run(&t2, true).outcome, Outcome::Pass);
    assert_eq!(runs(), 2);
    // A FAIL is never cached.
    let fail = Doc::parse("+++\n[done]\nrun = ['exit 1']\n+++\n").unwrap();
    let _ = Evaluator {
        root: &r.work(),
        timeout: Some(Duration::from_secs(30)),
        session: "v",
        performer: "p",
        ground: None,
    }
    .evaluate(&fail, Phase::Done);
    assert!(!cache.hit("exit 1", &t2));
}

// ── Taking work and leases (§7.2, §10.1) ───────────────────────────────────

fn session(harness: &'static str, id: &str, pid: u32, start: u64, daemon: bool) -> Session {
    Session {
        harness,
        id: id.into(),
        pid,
        start,
        daemon,
    }
}

/// A session whose harness process is this test process: live.
fn live(id: &str) -> Session {
    let me = std::process::id();
    session("claude", id, me, lease::proc_start(me).unwrap(), false)
}

#[test]
fn two_takers_one_wins() {
    let r = repo();
    let base = r.head();
    let wt = r.work();
    // The primitive: creating work/<id> with a zero old value fails once it exists.
    assert!(r.git.swap("refs/heads/work/OW-CCCC", &base, None).unwrap());
    assert!(!r.git.swap("refs/heads/work/OW-CCCC", &base, None).unwrap());
    let results: Vec<_> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..8)
            .map(|i| {
                let (git, base, wt) = (&r.git, &base, &wt);
                s.spawn(move || lease::take(git, "OW-AAAA", base, &live(&format!("s{i}")), wt))
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let won: Vec<_> = results.iter().filter(|r| r.is_ok()).collect();
    assert_eq!(won.len(), 1, "{results:?}");
    assert_eq!(won[0].as_ref().unwrap(), &Took::New);
    for e in results.iter().filter_map(|r| r.as_ref().err()) {
        assert_eq!(e.code, "take.held");
    }
    assert!(lease::held(&r.git, "OW-AAAA").unwrap());
}

#[test]
fn a_dead_session_frees_the_work_at_once_and_a_live_one_holds() {
    let r = repo();
    let (base, wt) = (r.head(), r.work());
    let mut child = Command::new("sleep").arg("60").spawn().unwrap();
    let start = lease::proc_start(child.id()).unwrap();
    let a = session("codex", "a", child.id(), start, false);
    let b = live("b");
    assert_eq!(
        lease::take(&r.git, "OW-AAAA", &base, &a, &wt).unwrap(),
        Took::New
    );
    assert_eq!(
        lease::take(&r.git, "OW-AAAA", &base, &a, &wt).unwrap(),
        Took::Already
    );
    let held = lease::take(&r.git, "OW-AAAA", &base, &b, &wt).unwrap_err();
    assert_eq!(held.code, "take.held", "a live session holds");
    assert!(held.detail.contains("codex session a"), "{}", held.detail);
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(!lease::held(&r.git, "OW-AAAA").unwrap());
    match lease::take(&r.git, "OW-AAAA", &base, &b, &wt).unwrap() {
        Took::Ended(Some(l)) => assert_eq!(l.session.id, "a"),
        t => panic!("{t:?}"),
    }
    // A reused pid with another start time is not the session.
    let me = std::process::id();
    let imposter = session("claude", "c", me, lease::proc_start(me).unwrap() + 1, false);
    assert_eq!(
        lease::take(&r.git, "OW-BBBB", &base, &imposter, &wt).unwrap(),
        Took::New
    );
    assert!(!lease::held(&r.git, "OW-BBBB").unwrap());
    assert!(matches!(
        lease::take(&r.git, "OW-BBBB", &base, &b, &wt).unwrap(),
        Took::Ended(_)
    ));
}

#[test]
fn a_daemon_session_is_unknown_and_holds() {
    let r = repo();
    let (base, wt) = (r.head(), r.work());
    // Its daemon pid is gone, yet the session behind it may live: UNKNOWN holds.
    let d = session("opencode", "ses_x", 999_999_999, 1, true);
    lease::take(&r.git, "OW-AAAA", &base, &d, &wt).unwrap();
    let (_, l) = lease::lease(&r.git, "OW-AAAA").unwrap().unwrap();
    assert_eq!(l, Liveness::Unknown);
    let e = lease::take(&r.git, "OW-AAAA", &base, &live("b"), &wt).unwrap_err();
    assert_eq!(e.code, "take.held");
}

#[test]
fn a_shell_lease_is_timed_and_renewed_and_a_removed_worktree_ends_a_lease() {
    let r = repo();
    let (base, wt) = (r.head(), r.work());
    let shell = session("shell", "sid-1", 0, 0, false);
    lease::take(&r.git, "OW-AAAA", &base, &shell, &wt).unwrap();
    assert_eq!(
        lease::take(&r.git, "OW-AAAA", &base, &live("b"), &wt)
            .unwrap_err()
            .code,
        "take.held"
    );
    // Taking again renews the holder's lease.
    assert_eq!(
        lease::take(&r.git, "OW-AAAA", &base, &shell, &wt).unwrap(),
        Took::Already
    );
    // Let it lapse: rewrite its expiry into the past.
    let path = r.git.local_dir("leases").unwrap().join("OW-AAAA");
    let text = std::fs::read_to_string(&path).unwrap();
    let lapsed: String = text
        .lines()
        .map(|l| {
            if l.starts_with("expires=") {
                "expires=1".into()
            } else {
                l.to_owned()
            }
        })
        .map(|l| l + "\n")
        .collect();
    std::fs::write(&path, lapsed).unwrap();
    assert!(matches!(
        lease::take(&r.git, "OW-AAAA", &base, &live("b"), &wt).unwrap(),
        Took::Ended(_)
    ));
    // A live session's lease ends when its worktree is removed.
    let gone = r.dir.join("wt-gone");
    std::fs::create_dir_all(&gone).unwrap();
    lease::take(&r.git, "OW-BBBB", &base, &live("c"), &gone).unwrap();
    assert_eq!(
        lease::take(&r.git, "OW-BBBB", &base, &live("d"), &wt)
            .unwrap_err()
            .code,
        "take.held"
    );
    std::fs::remove_dir(&gone).unwrap();
    assert!(matches!(
        lease::take(&r.git, "OW-BBBB", &base, &live("d"), &wt).unwrap(),
        Took::Ended(_)
    ));
    lease::release(&r.git, "OW-BBBB").unwrap();
    assert!(lease::lease(&r.git, "OW-BBBB").unwrap().is_none());
}

fn proc(pid: u32, comm: &str, argv: &[&str], environ: &[&str]) -> Proc {
    Proc {
        pid,
        ppid: 0,
        start: u64::from(pid) * 10,
        comm: comm.into(),
        argv: argv.iter().map(|s| s.to_string()).collect(),
        environ: environ.iter().map(|s| s.to_string()).collect(),
    }
}

#[test]
fn the_nearest_harness_process_names_the_session_and_leaked_hints_are_ignored() {
    let env = |vars: &'static [(&'static str, &'static str)]| {
        move |k: &str| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| v.to_string())
        }
    };
    let zsh = proc(5, "zsh", &["/usr/bin/zsh", "-c", "x"], &[]);
    // Claude Code: the claude process, its session id from the env.
    let claude = proc(7, "claude", &["claude", "--resume", "x"], &[]);
    let s = lease::session_from(
        &[zsh.clone(), claude.clone()],
        &env(&[("CLAUDE_CODE_SESSION_ID", "c1")]),
    );
    assert_eq!(
        (s.harness, s.id.as_str(), s.pid, s.daemon),
        ("claude", "c1", 7, false)
    );
    // Gemini nested under Claude (the spike's chain): the nearest harness is
    // gemini's relaunched node child; the leaked Claude id does not name it.
    let gem = proc(
        9,
        "node",
        &["/usr/bin/node", "--max-old-space-size=1", "/x/gemini"],
        &[],
    );
    let gem2 = proc(
        9,
        "node",
        &["/usr/bin/node", "/x/bin/gemini", "-p", "x"],
        &[],
    );
    let chain = [zsh.clone(), gem2, gem, claude.clone()];
    let s = lease::session_from(&chain, &env(&[("CLAUDE_CODE_SESSION_ID", "c1")]));
    assert_eq!((s.harness, s.id.as_str(), s.pid), ("gemini", "pid-9-90", 9));
    // A hint equal to the harness's own inherited value leaked from above.
    let inner = proc(11, "claude", &["claude"], &["CLAUDE_CODE_SESSION_ID=outer"]);
    let s = lease::session_from(
        std::slice::from_ref(&inner),
        &env(&[("CLAUDE_CODE_SESSION_ID", "outer")]),
    );
    assert_eq!(s.id, "pid-11-110");
    let s = lease::session_from(&[inner], &env(&[("CLAUDE_CODE_SESSION_ID", "inner")]));
    assert_eq!(s.id, "inner");
    // Codex: `codex exec` is the session; the app-server is a shared daemon.
    let exec = proc(13, "codex", &["codex", "exec", "--json"], &[]);
    let s = lease::session_from(&[exec], &env(&[("CODEX_THREAD_ID", "t1")]));
    assert_eq!((s.harness, s.id.as_str(), s.daemon), ("codex", "t1", false));
    let app = proc(
        14,
        "codex",
        &["/usr/lib/chatgpt/resources/codex", "app-server"],
        &[],
    );
    assert!(lease::session_from(&[app], &env(&[])).daemon);
    // opencode's tools run under its shared server; Antigravity's under its language server.
    let oc = proc(
        15,
        "bun",
        &["bun", "/$bunfs/root/opencode", "serve", "--stdio"],
        &[],
    );
    let s = lease::session_from(&[oc], &env(&[("OPENCODE_SESSION_ID", "ses_1")]));
    assert_eq!(
        (s.harness, s.id.as_str(), s.daemon),
        ("opencode", "ses_1", true)
    );
    // Seen live on the dev box: the server runs as `opencode.exe serve --service`.
    let exe = "/home/u/.bun/install/global/node_modules/@opencode/cli/bin/opencode.exe";
    let oc = proc(18, "opencode.exe", &[exe, "serve", "--service"], &[]);
    assert_eq!(lease::harness_of(&oc), Some(("opencode", true)));
    let tui = proc(
        19,
        "opencode",
        &["/home/u/.bun/bin/opencode", "--session", "ses_2"],
        &[],
    );
    assert_eq!(lease::harness_of(&tui), Some(("opencode", false)));
    let ag = proc(
        16,
        "language_server",
        &["/opt/Antigravity/resources/bin/language_server"],
        &[],
    );
    let s = lease::session_from(&[ag], &env(&[("ANTIGRAVITY_CONVERSATION_ID", "conv")]));
    assert_eq!(
        (s.harness, s.id.as_str(), s.daemon),
        ("antigravity", "conv", true)
    );
    // Another product's language_server is not Antigravity.
    let other = proc(17, "language_server", &["/opt/other/language_server"], &[]);
    assert_eq!(lease::harness_of(&other), None);
    // No harness: a plain shell, its id from OPENWARRANT_SESSION_ID when set.
    let s = lease::session_from(
        &[zsh],
        &env(&[
            ("OPENWARRANT_SESSION_ID", "me"),
            ("CLAUDE_CODE_SESSION_ID", "leak"),
        ]),
    );
    assert_eq!((s.harness, s.id.as_str(), s.pid), ("shell", "me", 0));
}

/// Prints the session this process detects (`--ignored --nocapture`).
#[test]
#[ignore = "prints this machine's harness detection"]
fn print_detected_session() {
    eprintln!("detected: {:?}", lease::detect());
    for pid in std::fs::read_dir("/proc")
        .unwrap()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
    {
        if let Some(p) = lease::read_proc(pid)
            && let Some((h, daemon)) = lease::harness_of(&p)
        {
            eprintln!(
                "harness process: pid {pid} {} daemon={daemon} comm={}",
                h, p.comm
            );
        }
    }
}

// ── Signatures (§9) ────────────────────────────────────────────────────────

struct Key {
    private: PathBuf,
    public: String,
}

/// A throwaway ed25519 key in the scratch dir. Fails closed: the key path
/// must be inside the scratch dir, and ssh-keygen runs with no agent.
fn key(r: &Repo, name: &str) -> Key {
    let private = r.dir.join(name);
    assert!(private.starts_with(std::env::temp_dir()));
    sh(sealed("ssh-keygen", &r.dir, &r.home())
        .args(["-q", "-t", "ed25519", "-N", "", "-C", name, "-f"])
        .arg(&private));
    let public = std::fs::read_to_string(private.with_extension("pub")).unwrap();
    Key {
        private,
        public: public.trim().to_owned(),
    }
}

/// Append `event` as a commit signed with `key` (what `war sign` will do
/// through the signer's own agent; here, a scratch key file and no agent).
fn append_signed(r: &Repo, id: &str, event: &Event, key: &Key) -> String {
    let empty = sh(sealed("git", &r.work(), &r.home())
        .args(["mktree"])
        .stdin(std::process::Stdio::null()));
    let old = r.git.resolve(&format!("refs/ow/{id}")).unwrap();
    let mut c = sealed("git", &r.work(), &r.home());
    c.arg("-c")
        .arg(format!("user.signingkey={}", key.private.display()));
    c.args([
        "-c",
        "gpg.format=ssh",
        "-c",
        "gpg.ssh.program=ssh-keygen",
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
    ]);
    c.args(["commit-tree", "-S", &empty, "-m", event.render().trim_end()]);
    if let Some(o) = &old {
        c.args(["-p", o]);
    }
    let oid = sh(&mut c);
    assert!(
        r.git
            .swap(&format!("refs/ow/{id}"), &oid, old.as_deref())
            .unwrap()
    );
    oid
}

#[test]
fn a_sign_condition_verifies_the_key_and_the_covered_hash() {
    let r = repo();
    let owner = key(&r, "owner");
    let stranger = key(&r, "stranger");
    let config: toml::Table = format!("[signers]\nowner = [{:?}]\n", owner.public)
        .parse()
        .unwrap();
    let signers = sign::signers(&config);
    assert_eq!(signers["owner"], std::slice::from_ref(&owner.public));
    let bad: toml::Table = "[signers]\nowner = \"not a list\"\n".parse().unwrap();
    assert!(
        sign::signers(&bad).is_empty(),
        "malformed: no signer configured"
    );
    let id = "OW-AAAA";
    record::append(&r.git, id, &Event::new("created", id)).unwrap();
    let tree = r.git.tree_of("HEAD").unwrap();
    let doc_path = r.work().join("work/a.md");
    let blob = r.git.blob_of(&doc_path).unwrap();
    let check = |entry: &str, phase, current: &str| {
        let evs = record::events(&r.git, id).unwrap();
        sign::evaluate(&r.git, &evs, &signers, entry, phase, Some(current))
    };

    // Nobody has signed: waiting, UNKNOWN. An unconfigured signer: UNKNOWN.
    assert_eq!(check("owner", Phase::Done, &tree).0, Outcome::Unknown);
    assert_eq!(check("lead", Phase::Done, &tree).0, Outcome::Unknown);

    // Refusal: an unsigned event claiming the owner.
    record::append(
        &r.git,
        id,
        &Event::new("signed", id)
            .with("by", "owner")
            .with("phase", "done")
            .with("covers", &tree),
    )
    .unwrap();
    let (o, _, code) = check("owner", Phase::Done, &tree);
    assert_eq!((o, code), (Outcome::Fail, Some("sign.unsigned")));

    // Refusal: signed, but by a key not listed for the owner.
    let forged = Event::new("signed", id)
        .with("by", "owner")
        .with("phase", "done")
        .with("covers", &tree);
    append_signed(&r, id, &forged, &stranger);
    let (o, _, code) = check("owner", Phase::Done, &tree);
    assert_eq!((o, code), (Outcome::Fail, Some("sign.unlisted-key")));

    // The owner's key over this tree: PASS, and "a|b" accepts either.
    append_signed(&r, id, &forged, &owner);
    assert_eq!(check("owner", Phase::Done, &tree).0, Outcome::Pass);
    assert_eq!(check("lead|owner", Phase::Done, &tree).0, Outcome::Pass);

    // A squash-like rewrite: another commit, same tree. The signature still matches.
    let squash = sh(sealed("git", &r.work(), &r.home()).args([
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit-tree",
        "--no-gpg-sign",
        &tree,
        "-m",
        "squashed",
    ]));
    assert_ne!(squash, r.head());
    assert_eq!(
        check("owner", Phase::Done, &r.git.tree_of(&squash).unwrap()).0,
        Outcome::Pass
    );

    // Refusal: a different finished tree.
    std::fs::write(r.work().join("src.txt"), "changed\n").unwrap();
    let other = r.git.work_tree().unwrap();
    assert_ne!(other, tree);
    let (o, _, code) = check("owner", Phase::Done, &other);
    assert_eq!((o, code), (Outcome::Fail, Some("sign.covers-other")));

    // start covers the document's blob; one moved byte is refused.
    let start = Event::new("signed", id)
        .with("by", "owner")
        .with("phase", "start")
        .with("covers", &blob);
    append_signed(&r, id, &start, &owner);
    assert_eq!(check("owner", Phase::Start, &blob).0, Outcome::Pass);
    let text = std::fs::read_to_string(&doc_path).unwrap();
    std::fs::write(&doc_path, text.replace("title = \"A\"", "title = \"B\"")).unwrap();
    let moved = r.git.blob_of(&doc_path).unwrap();
    let (o, _, code) = check("owner", Phase::Start, &moved);
    assert_eq!((o, code), (Outcome::Fail, Some("sign.covers-other")));
    // A done signature never stands in for a start one.
    assert_ne!(check("owner", Phase::Start, &tree).0, Outcome::Pass);

    // Wired into the evaluator.
    let doc = Doc::parse(
        "+++\n[start]\nsign = [\"owner\"]\n[done]\nrun = [\"true\"]\nsign = [\"owner\", \"lead\"]\n+++\n",
    )
    .unwrap();
    let evs = record::events(&r.git, id).unwrap();
    let ev = Evaluator {
        root: &r.work(),
        timeout: Some(Duration::from_secs(30)),
        session: "v",
        performer: "p",
        ground: Some(Ground {
            git: &r.git,
            events: &evs,
            signers: &signers,
            tree: Some(&tree),
            blob: Some(&blob),
            cache: None,
            rerun: true,
            verify: None,
        }),
    };
    let start = ev.evaluate(&doc, Phase::Start);
    assert_eq!(start[0].outcome, Outcome::Pass);
    let done: Vec<_> = ev
        .evaluate(&doc, Phase::Done)
        .iter()
        .map(|c| (c.key.clone(), c.outcome))
        .collect();
    assert_eq!(
        done,
        [
            ("done.run[0]".to_string(), Outcome::Pass),
            ("done.sign[0]".to_string(), Outcome::Pass),
            ("done.sign[1]".to_string(), Outcome::Unknown),
        ]
    );
}

/// A batch commit (§9.2) with `msg`, signed with `key`'s scratch file, or
/// unsigned with None. `war sign` asks the signer's agent instead.
fn batch_commit(r: &Repo, msg: &str, key: Option<&Key>) -> String {
    let empty = sh(sealed("git", &r.work(), &r.home())
        .args(["mktree"])
        .stdin(std::process::Stdio::null()));
    let mut c = sealed("git", &r.work(), &r.home());
    c.args(["-c", "user.name=t", "-c", "user.email=t@t"]);
    match key {
        Some(k) => {
            c.arg("-c")
                .arg(format!("user.signingkey={}", k.private.display()))
                .args(["-c", "gpg.format=ssh", "-c", "gpg.ssh.program=ssh-keygen"])
                .args(["commit-tree", "-S"]);
        }
        None => {
            c.args(["commit-tree", "--no-gpg-sign"]);
        }
    }
    c.args([&empty, "-m", msg.trim_end()]);
    sh(&mut c)
}

/// The `signed` event `war sign` appends for one item of `batch`, with
/// `parent` as its extra parent (the batch itself, unless forged).
fn via_batch(r: &Repo, id: &str, phase: &str, covers: &str, batch: &str, parent: &str) {
    let e = Event::new("signed", id)
        .with("phase", phase)
        .with("covers", covers)
        .with("by", "owner")
        .with("batch", batch);
    record::append_with(&r.git, id, &e, Some(parent)).unwrap();
}

#[test]
fn a_batch_signature_counts_only_for_what_it_lists() {
    let r = repo();
    let owner = key(&r, "owner");
    let stranger = key(&r, "stranger");
    let config: toml::Table = format!("[signers]\nowner = [{:?}]\n", owner.public)
        .parse()
        .unwrap();
    let signers = sign::signers(&config);
    let blob = r.git.blob_of(&r.work().join("work/a.md")).unwrap();
    let tree = r.git.tree_of("HEAD").unwrap();
    let check = |id: &str, signers: &Signers| {
        let evs = record::events(&r.git, id).unwrap();
        sign::evaluate(&r.git, &evs, signers, "owner", Phase::Start, Some(&blob))
    };
    let item = |id: &str, phase: &str, covers: &str| format!("item: {id} | {phase} | {covers}");
    let msg = |by: &str, items: &[String]| {
        format!(
            "{}\nby: {by}\nat: 2026-12-09T00:00:00Z\n{}\n",
            sign::BATCH,
            items.join("\n")
        )
    };

    // PASS: one signed batch lists two documents; each event names it and
    // takes it as a parent. The batch is not an event, and the PASS
    // survives the archive fold.
    let good = batch_commit(
        &r,
        &msg(
            "owner",
            &[
                item("OW-B001", "start", &blob),
                item("OW-B009", "done", &tree),
            ],
        ),
        Some(&owner),
    );
    via_batch(&r, "OW-B001", "start", &blob, &good, &good);
    via_batch(&r, "OW-B009", "done", &tree, &good, &good);
    let (o, why, _) = check("OW-B001", &signers);
    assert_eq!(o, Outcome::Pass, "{why}");
    let evs = record::events(&r.git, "OW-B009").unwrap();
    let done = sign::evaluate(&r.git, &evs, &signers, "owner", Phase::Done, Some(&tree));
    assert_eq!(done.0, Outcome::Pass, "{}", done.1);
    assert_eq!(
        kinds(&record::events(&r.git, "OW-B001").unwrap()),
        ["signed"]
    );
    assert!(
        !r.raw(&good).contains("ow-event"),
        "the batch is one commit, not an event"
    );
    record::fold(&r.git, "OW-B001").unwrap();
    assert_eq!(
        check("OW-B001", &signers).0,
        Outcome::Pass,
        "after the fold"
    );

    // Refusals: the batch lists another hash, another id, another phase.
    let cases = [
        ("OW-B002", item("OW-B002", "start", &tree)),
        ("OW-B003", item("OW-B999", "start", &blob)),
        ("OW-B004", item("OW-B004", "done", &blob)),
    ];
    for (id, listed) in cases {
        let b = batch_commit(&r, &msg("owner", &[listed]), Some(&owner));
        via_batch(&r, id, "start", &blob, &b, &b);
        let (o, why, code) = check(id, &signers);
        assert_eq!(
            (o, code),
            (Outcome::Fail, Some("sign.batch-mismatch")),
            "{id}: {why}"
        );
    }

    // Refusal: the batch names another signer than the event.
    let b = batch_commit(
        &r,
        &msg("lead", &[item("OW-B008", "start", &blob)]),
        Some(&owner),
    );
    via_batch(&r, "OW-B008", "start", &blob, &b, &b);
    let (o, _, code) = check("OW-B008", &signers);
    assert_eq!((o, code), (Outcome::Fail, Some("sign.batch-mismatch")));

    // Refusal: signed by a key not listed for the owner.
    let b = batch_commit(
        &r,
        &msg("owner", &[item("OW-B005", "start", &blob)]),
        Some(&stranger),
    );
    via_batch(&r, "OW-B005", "start", &blob, &b, &b);
    let (o, _, code) = check("OW-B005", &signers);
    assert_eq!((o, code), (Outcome::Fail, Some("sign.unlisted-key")));

    // Refusal: `batch:` names a good batch that is not a parent of the event.
    let b = batch_commit(
        &r,
        &msg("owner", &[item("OW-B006", "start", &blob)]),
        Some(&owner),
    );
    via_batch(&r, "OW-B006", "start", &blob, &b, &good);
    let (o, why, code) = check("OW-B006", &signers);
    assert_eq!(
        (o, code),
        (Outcome::Fail, Some("sign.batch-mismatch")),
        "{why}"
    );
    assert!(why.contains("not a parent"), "{why}");

    // Refusal: an unsigned batch.
    let b = batch_commit(&r, &msg("owner", &[item("OW-B007", "start", &blob)]), None);
    via_batch(&r, "OW-B007", "start", &blob, &b, &b);
    let (o, _, code) = check("OW-B007", &signers);
    assert_eq!((o, code), (Outcome::Fail, Some("sign.unsigned")));

    // UNKNOWN, never PASS, with no signer configured, even over a good batch.
    let (o, _, code) = check("OW-B001", &Signers::new());
    assert_eq!((o, code), (Outcome::Unknown, None));
}

// ── Derived state (§7.1) ───────────────────────────────────────────────────

fn cond(kind: &str, outcome: Outcome) -> CondResult {
    CondResult {
        key: kind.into(),
        kind: kind.into(),
        subject: String::new(),
        outcome,
        detail: String::new(),
        refusal: None,
        ran: None,
        judged: None,
    }
}

#[test]
fn state_is_derived_from_the_tree_the_record_and_live_leases() {
    let r = repo();
    let (base, wt) = (r.head(), r.work());
    let id = "OW-AAAA";
    record::append(&r.git, "OW-BBBB", &Event::new("created", "OW-BBBB")).unwrap();
    record::append(&r.git, id, &Event::new("created", id)).unwrap();
    let pass = [cond("run", Outcome::Pass)];
    let state = |done: Option<&[CondResult]>, superseded: bool| {
        let evs = record::events(&r.git, id).unwrap();
        derive(&Facts {
            events: &evs,
            superseded,
            after: record::after_blocker(&r.git, &["OW-BBBB"]).unwrap(),
            start: &pass,
            done,
            held: lease::held(&r.git, id).unwrap(),
        })
        .state
    };
    // `after` reads the record: OW-BBBB is not done, so this is blocked.
    assert_eq!(state(None, false), State::Blocked);
    record::append(&r.git, "OW-BBBB", &Event::new("done", "OW-BBBB")).unwrap();
    record::fold(&r.git, "OW-BBBB").unwrap();
    assert_eq!(
        state(None, false),
        State::Open,
        "done, and read from the archive"
    );
    // A start condition not met blocks too.
    let evs = record::events(&r.git, id).unwrap();
    let unmet = [cond("sign", Outcome::Unknown)];
    let f = Facts {
        events: &evs,
        superseded: false,
        after: None,
        start: &unmet,
        done: None,
        held: false,
    };
    assert_eq!(derive(&f).state, State::Blocked);
    // Taken while a live session holds it; open again the moment it dies.
    let mut child = Command::new("sleep").arg("60").spawn().unwrap();
    let s = session(
        "claude",
        "x",
        child.id(),
        lease::proc_start(child.id()).unwrap(),
        false,
    );
    lease::take(&r.git, id, &base, &s, &wt).unwrap();
    assert_eq!(state(None, false), State::Taken);
    child.kill().unwrap();
    child.wait().unwrap();
    assert_eq!(state(None, false), State::Open, "never stale");
    // Waiting: complete but for a signature, even with its session gone.
    let waiting = [cond("run", Outcome::Pass), cond("sign", Outcome::Unknown)];
    assert_eq!(state(Some(&waiting), false), State::Waiting);
    let failing = [cond("run", Outcome::Fail), cond("sign", Outcome::Unknown)];
    assert_eq!(
        state(Some(&failing), false),
        State::Open,
        "not complete: not waiting"
    );
    assert_eq!(state(None, true), State::Superseded);
    // Closing events.
    record::append(
        &r.git,
        id,
        &Event::new("dropped", id).with("why", "obsolete"),
    )
    .unwrap();
    assert_eq!(state(None, false), State::Dropped);
    record::append(&r.git, id, &Event::new("done", id)).unwrap();
    assert_eq!(
        state(Some(&waiting), true),
        State::Done,
        "the closing event decides"
    );
    assert_eq!(state(None, false).to_string(), "done");
}

/// §7.1's order: closing event, superseded, waiting, taken, blocked, open.
/// Every fact is set at first; removing the one that decided reveals the next.
#[test]
fn derive_tests_the_states_in_the_documented_order() {
    let closing = [Recorded {
        oid: String::new(),
        event: Event::new("dropped", "OW-AAAA"),
    }];
    let waiting = [cond("run", Outcome::Pass), cond("sign", Outcome::Unknown)];
    let unmet = [cond("sign", Outcome::Unknown)];
    let blocker = record::Blocker {
        id: "OW-BBBB".into(),
        dropped: true,
    };
    let mut f = Facts {
        events: &closing,
        superseded: true,
        after: Some(blocker),
        start: &unmet,
        done: Some(&waiting),
        held: true,
    };
    let mut seen = vec![derive(&f).to_string()];
    f.events = &[];
    seen.push(derive(&f).to_string());
    f.superseded = false;
    seen.push(derive(&f).to_string());
    f.done = None;
    seen.push(derive(&f).to_string());
    f.held = false;
    seen.push(derive(&f).to_string());
    f.after = None;
    seen.push(derive(&f).to_string());
    f.start = &[];
    seen.push(derive(&f).to_string());
    assert_eq!(
        seen,
        [
            "dropped",
            "superseded",
            "waiting",
            "taken",
            "blocked on OW-BBBB (dropped)",
            "blocked",
            "open"
        ]
    );
}
