// SPDX-License-Identifier: Apache-2.0
//! Question routing (#515) through the library: each guarantee beside the
//! refusal that shows it holds. Sessions are given, never detected; a dead
//! asker is a child process this test ends; a daemon is a fake HTTP server
//! in this process. No call leaves loopback and none reaches a signing agent.

use openwarrant_doc::ask::{self, Ask, Opt, Waited};
use openwarrant_doc::capture::{self, Outcome};
use openwarrant_doc::lease::{self, DaemonSays, Liveness, Session};
use openwarrant_doc::verbs::{self, NewArgs};
use openwarrant_doc::work::Repo;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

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
    assert!(out.status.success(), "git {args:?}");
}

fn shell(id: &str) -> Session {
    Session {
        harness: "shell",
        id: id.into(),
        pid: 0,
        start: 0,
        daemon: false,
    }
}

/// A 2.0 repository with `extra` appended to its configuration.
fn repo(extra: &str) -> (Scratch, Repo) {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ow-doc-ask-{}-{}",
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
    assert_eq!(verbs::init(&dir, Some("OW")).code, 0);
    let cfg = dir.join("openwarrant.toml");
    let text = std::fs::read_to_string(&cfg).unwrap();
    std::fs::write(&cfg, format!("{text}{extra}")).unwrap();
    let r = Repo::open(&dir).unwrap();
    (Scratch(dir), r)
}

fn colour(recommended: Option<&str>, human: bool) -> Ask {
    Ask {
        header: "Colour".into(),
        text: "Which colour?".into(),
        options: vec![
            Opt {
                label: "Red".into(),
                description: "warm".into(),
            },
            Opt {
                label: "Green".into(),
                description: "calm".into(),
            },
        ],
        recommended: recommended.map(str::to_owned),
        human,
        ..Ask::default()
    }
}

#[test]
fn a_question_is_answered_by_number_and_delivered_once() {
    let (_s, r) = repo("");
    let q = ask::post(&r, &shell("w1"), &colour(None, false)).unwrap();
    let list = ask::pending(&r).unwrap();
    assert_eq!(list.len(), 1);
    let out = ask::questions(&r, &shell("orch"), None).text;
    assert!(out.starts_with("mode owner"), "{out}");
    assert!(
        out.contains(&q.id) && out.contains("  2. Green: calm"),
        "{out}"
    );
    let a = ask::answer(&r, &shell("orch"), &q.id, "2", false);
    assert_eq!(a.code, 0, "{}", a.text);
    let again = ask::answer(&r, &shell("orch"), &q.id, "1", false);
    assert_eq!(again.rule.as_deref(), Some("answer.already"));
    match ask::wait(&r, &q.id, Duration::from_secs(1)).unwrap() {
        Waited::Answered(_, a) => assert_eq!(a.text, "Green"),
        w => panic!("{w:?}"),
    }
    // Delivered: no work item, so it is gone.
    let gone = ask::wait(&r, &q.id, Duration::from_millis(10)).unwrap_err();
    assert_eq!(gone.code, "ask.unknown");
    assert!(ask::pending(&r).unwrap().is_empty());
}

#[test]
fn a_dead_askers_question_is_dropped_and_a_live_ones_is_not() {
    let (_s, r) = repo("");
    let mut child = Command::new("sleep").arg("30").spawn().unwrap();
    let pid = child.id();
    let asker = Session {
        harness: "claude",
        id: "c1".into(),
        pid,
        start: lease::proc_start(pid).unwrap(),
        daemon: false,
    };
    let q = ask::post(&r, &asker, &colour(None, false)).unwrap();
    assert_eq!(ask::pending(&r).unwrap().len(), 1, "live: listed");
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(ask::pending(&r).unwrap().is_empty(), "dead: dropped");
    let a = ask::answer(&r, &shell("orch"), &q.id, "Red", false);
    assert_eq!(a.rule.as_deref(), Some("answer.unknown"), "{}", a.text);
}

#[test]
fn auto_after_takes_the_recommended_option_and_is_off_by_default() {
    let (_s, off) = repo("");
    let q = ask::post(&off, &shell("w"), &colour(Some("green"), false)).unwrap();
    assert_eq!(q.recommended.as_deref(), Some("Green"));
    assert!(matches!(
        ask::wait(&off, &q.id, Duration::from_millis(1300)).unwrap(),
        Waited::NotYet(_)
    ));

    let (_s2, on) = repo("\n[questions]\nauto_after = \"1s\"\n");
    let q = ask::post(&on, &shell("w"), &colour(Some("Green"), false)).unwrap();
    match ask::wait(&on, &q.id, Duration::from_secs(4)).unwrap() {
        Waited::Answered(_, a) => {
            assert_eq!(a.text, "Green");
            assert_eq!(a.by, ask::By::Auto);
            assert!(
                ask::waited_text(&Waited::Answered(q.clone(), a), ask::Via::Shell, 0)
                    .contains("automatic")
            );
        }
        w => panic!("{w:?}"),
    }
    // No recommended option: nothing to take.
    let none = ask::post(&on, &shell("w"), &colour(None, false)).unwrap();
    assert!(matches!(
        ask::wait(&on, &none.id, Duration::from_millis(1300)).unwrap(),
        Waited::NotYet(_)
    ));
    // A bad duration is refused, not ignored.
    let (_s3, bad) = repo("\n[questions]\nauto_after = \"soon\"\n");
    assert_eq!(
        ask::Config::of(&bad).unwrap_err().code,
        "questions.auto-after"
    );
}

#[test]
fn for_human_is_never_automatic_and_needs_the_owner_in_orchestrator_mode() {
    let (_s, r) = repo("\n[questions]\nanswered_by = \"orchestrator\"\nauto_after = \"1s\"\n");
    let h = ask::post(&r, &shell("w"), &colour(Some("Red"), true)).unwrap();
    assert!(matches!(
        ask::wait(&r, &h.id, Duration::from_millis(1500)).unwrap(),
        Waited::NotYet(_)
    ));
    let out = ask::questions(&r, &shell("o"), None).text;
    assert!(out.starts_with("mode orchestrator"), "{out}");
    assert!(out.contains(&format!("{} for human", h.id)), "{out}");
    let agent = Session {
        harness: "claude",
        ..shell("orch")
    };
    let refused = ask::answer(&r, &agent, &h.id, "Red", false);
    assert_eq!(refused.rule.as_deref(), Some("answer.needs-owner"));
    assert!(ask::read(&r, &h.id).unwrap().unwrap().1.is_none());
    let ok = ask::answer(&r, &agent, &h.id, "Red", true);
    assert_eq!(ok.code, 0, "{}", ok.text);
    match ask::wait(&r, &h.id, Duration::from_millis(10)).unwrap() {
        Waited::Answered(_, a) => assert_eq!(a.by, ask::By::Owner),
        w => panic!("{w:?}"),
    }
    // A "for any" question the agent answers itself is the orchestrator's.
    let any = ask::post(&r, &shell("w"), &colour(None, false)).unwrap();
    assert_eq!(ask::answer(&r, &agent, &any.id, "Green", false).code, 0);
    match ask::wait(&r, &any.id, Duration::from_millis(10)).unwrap() {
        Waited::Answered(_, a) => assert_eq!(a.by, ask::By::Orchestrator),
        w => panic!("{w:?}"),
    }
}

#[test]
fn an_answer_on_work_becomes_a_decision_at_done() {
    let (_s, r) = repo("");
    let me = shell("perf");
    let a = NewArgs {
        title: "Pick a colour".into(),
        prove: vec![],
        review: false,
        owns: vec!["src/**".into()],
        done: vec!["true".into()],
        ..NewArgs::default()
    };
    let made = verbs::new(&r, &a, &me);
    assert_eq!(made.code, 0, "{}", made.text);
    let id = made.id.clone().unwrap();
    let q = ask::post(&r, &me, &colour(None, false)).unwrap();
    assert_eq!(q.work.as_deref(), Some(id.as_str()), "the held work");
    let local = ask::post(
        &r,
        &me,
        &Ask {
            work: None,
            ..colour(None, false)
        },
    )
    .unwrap();
    assert_eq!(ask::answer(&r, &shell("o"), &q.id, "Red", false).code, 0);
    assert!(matches!(
        ask::wait(&r, &q.id, Duration::from_millis(10)).unwrap(),
        Waited::Answered(..)
    ));
    assert!(ask::read(&r, &q.id).unwrap().is_some(), "kept for done");
    let done = verbs::done(&r, Some(&id), &me);
    assert_eq!(done.code, 0, "{}", done.text);
    let log = Command::new("git")
        .current_dir(&r.root)
        .args(["log", "-p", "--format=%s", "-n", "3"])
        .output()
        .unwrap();
    let log = String::from_utf8_lossy(&log.stdout);
    assert!(log.contains(&format!("{id}: decisions")), "{log}");
    assert!(
        log.contains(&format!("+- Which colour? Red (owner, {})", q.id)),
        "{log}"
    );
    assert!(ask::read(&r, &q.id).unwrap().is_none(), "folded");
    // The other question was asked on the same work too (held), and is
    // unanswered: it never becomes a decision.
    assert!(!log.contains(&local.id), "{log}");
}

#[test]
fn capture_routes_only_to_a_live_orchestrator_and_never_its_own() {
    let (_s, r) = repo("");
    let p: serde_json::Value = serde_json::json!({"session_id": "w1", "tool_input": {"questions": [
        {"question": "Q?", "header": "H", "options": [{"label": "A", "description": ""}]}]}});
    let quick = Duration::from_millis(50);
    let pass = capture::capture(&r, "claude", &p, shell("w1"), quick).unwrap();
    assert_eq!(pass, Outcome::Pass, "no orchestrator: the harness asks");
    ask::register(&r, &shell("orch")).unwrap();
    let own = capture::capture(&r, "claude", &p, shell("orch"), quick).unwrap();
    assert_eq!(own, Outcome::Pass, "the orchestrator's own question");
    match capture::capture(&r, "claude", &p, shell("w1"), quick).unwrap() {
        Outcome::NotYet(ids) => assert_eq!(ids.len(), 1),
        o => panic!("{o:?}"),
    }
    let (_s2, off) = repo("\n[questions]\ncapture = false\n");
    ask::register(&off, &shell("orch")).unwrap();
    let pass = capture::capture(&off, "claude", &p, shell("w1"), quick).unwrap();
    assert_eq!(pass, Outcome::Pass, "capture = false");
}

/// A fake daemon: answers on a loopback port this process listens on.
fn fake_daemon(routes: &'static [(&'static str, u16, &'static str)]) {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let mut c = c;
            let mut buf = [0u8; 4096];
            let n = c.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).into_owned();
            let path = req.split_whitespace().nth(1).unwrap_or("").to_owned();
            let (code, body) = routes
                .iter()
                .find(|(p, _, _)| *p == path)
                .map_or((404, "{}"), |(_, c, b)| (*c, *b));
            let _ = write!(
                c,
                "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{body}\r\n0\r\n\r\n",
                body.len()
            );
        }
    });
}

#[test]
fn an_opencode_daemon_is_asked_on_its_own_loopback_port() {
    fake_daemon(&[
        (
            "/api/session/active",
            200,
            r#"{"data":{"ses_busy":{"type":"busy"}}}"#,
        ),
        (
            "/api/session/ses_idle",
            200,
            r#"{"data":{"id":"ses_idle"}}"#,
        ),
    ]);
    let me = std::process::id();
    let s = |id: &str| Session {
        harness: "opencode",
        id: id.into(),
        pid: me,
        start: lease::proc_start(me).unwrap(),
        daemon: true,
    };
    assert!(!lease::listen_ports(me).is_empty());
    assert_eq!(lease::daemon_says(&s("ses_busy")), DaemonSays::Running);
    assert_eq!(lease::daemon_says(&s("ses_idle")), DaemonSays::Idle);
    assert_eq!(lease::daemon_says(&s("ses_gone")), DaemonSays::Gone);
    assert_eq!(
        lease::session_liveness(&s("ses_busy"), true),
        Liveness::Live
    );
    assert_eq!(
        lease::session_liveness(&s("ses_gone"), false),
        Liveness::Dead
    );
    assert_eq!(
        lease::session_liveness(&s("ses_idle"), true),
        Liveness::Dead
    );
    assert_eq!(
        lease::session_liveness(&s("ses_idle"), false),
        Liveness::Unknown,
        "an idle session holds its lease"
    );
    // A daemon with no known API, and a dead daemon process.
    let codex = Session {
        harness: "codex",
        ..s("x")
    };
    assert_eq!(lease::daemon_says(&codex), DaemonSays::NoAnswer);
    assert_eq!(lease::session_liveness(&codex, true), Liveness::Unknown);
    let dead = Session {
        start: 1,
        ..s("ses_busy")
    };
    assert_eq!(lease::session_liveness(&dead, true), Liveness::Dead);
    assert_eq!(
        lease::session_liveness(&dead, false),
        Liveness::Unknown,
        "a lease's session may go on under a restarted daemon"
    );
}
