// SPDX-License-Identifier: Apache-2.0
//! Condition evaluation (§4): every condition is PASS, FAIL or UNKNOWN.
//!
//! Without a [`Ground`] nothing is read beyond the document, so `ci`, `sign`
//! and `review` are UNKNOWN and say why. With one, `sign` is verified against
//! the record and `[signers]` (§9.3), and a command's PASS is reused for the
//! same command over the same tree (§8.4). `ci` stays UNKNOWN until its stage.
//!
//! An `agent` claim and `[done.review] by = "agent"` are judged by the blind
//! verifier ([`crate::verify`]): when the ground carries one and commands
//! run, every such condition not already PASS on this tree goes to it in one
//! run, after the deterministic conditions, and only when those all hold.
//! With no verifier configured they are UNKNOWN ([`crate::verify::NONE`]),
//! and an `agent` claim evaluated by its own performer carries
//! `prove.self-evaluation`: nobody in the room may judge it.

use crate::git::Git;
use crate::record::{Blocker, PassCache, Recorded};
use crate::sign::{self, Signers};
use crate::verify::{self, Claim};
use crate::{Doc, number};
use std::fmt;
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use toml::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Start,
    Done,
}

impl Phase {
    pub fn key(self) -> &'static str {
        match self {
            Phase::Start => "start",
            Phase::Done => "done",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Pass,
    Fail,
    Unknown,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Outcome::Pass => "PASS",
            Outcome::Fail => "FAIL",
            Outcome::Unknown => "UNKNOWN",
        })
    }
}

/// One condition's result. `key` names it as the conformance cases do
/// (`done.run[0]`, `done.review`, `done.quorum`); `kind` is its condition key.
#[derive(Debug, Clone, PartialEq)]
pub struct CondResult {
    pub key: String,
    pub kind: String,
    /// What the condition names: a command, a claim, a signer entry.
    pub subject: String,
    pub outcome: Outcome,
    pub detail: String,
    pub refusal: Option<&'static str>,
    /// A command that ran: how long, and the tail of its stdout and stderr
    /// interleaved. None for a reused PASS or a condition that runs nothing.
    pub ran: Option<Ran>,
    /// The blind verifier that judged it, when one did.
    pub judged: Option<Judged>,
}

/// Who judged an `agent` claim or review: the verifier's program, and on the
/// first verdict of a run, what the run cost when the verifier said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    pub program: String,
    pub usage: Option<String>,
    /// A FAIL's script that exits non-zero while it holds ([`crate::repro`]).
    pub reproduce: Option<String>,
}

/// A command's run: its duration and the last [`KEEP`] bytes of its output.
#[derive(Debug, Clone, PartialEq)]
pub struct Ran {
    pub took: Duration,
    pub output: Vec<u8>,
}

/// One evaluation before it is keyed: outcome, why, and the run if any.
type Eval = (Outcome, String, Option<Ran>);

/// Who evaluates, where, and for how long each command may run.
pub struct Evaluator<'a> {
    /// The work tree's root: commands run here.
    pub root: &'a Path,
    /// A command still running after its document's own `timeout` (§4.8), or
    /// after this when the caller sets one, is stopped and is UNKNOWN: it gave
    /// no exit status, so it could not be evaluated (§4.1). None is no limit:
    /// this tool picks none.
    pub timeout: Option<Duration>,
    /// The evaluating session.
    pub session: &'a str,
    /// The session that holds the work.
    pub performer: &'a str,
    /// What the record and repository say; None evaluates the document alone.
    pub ground: Option<Ground<'a>>,
}

/// The record and repository a document is evaluated against.
pub struct Ground<'a> {
    pub git: &'a Git,
    /// This document's events (§8).
    pub events: &'a [Recorded],
    pub signers: &'a Signers,
    /// The work tree evaluated: the pass-reuse key and what a `done`
    /// signature covers.
    pub tree: Option<&'a str>,
    /// The document's current blob: what a `start` signature covers.
    pub blob: Option<&'a str>,
    pub cache: Option<&'a PassCache>,
    /// False derives state without running anything: a command with no
    /// reusable PASS is UNKNOWN.
    pub rerun: bool,
    /// The blind verifier and what its packet carries (`war done`). Its
    /// starter and deadline also detach `run` commands ([`RUNNING_CMDS`]).
    pub verify: Option<&'a Verify>,
}

/// What a verifier run needs beside the ground: `[verify]` as read, and the
/// document's text and take base for the packet.
pub struct Verify {
    /// `[verify]`, or why it cannot be used.
    pub config: Result<verify::Config, String>,
    pub id: String,
    /// The document's path, relative to the root.
    pub rel: String,
    /// The document's text as it stands in the tree.
    pub text: String,
    /// What the diff starts from: the take's base tree or commit.
    pub base: String,
    /// Starts the verifier and `run` commands detached ([`crate::job`]);
    /// None runs them in the call.
    pub start: Option<crate::job::Starter>,
    /// When the call stops waiting for a detached verifier: its claims are
    /// then [`RUNNING`] and the run carries on.
    pub deadline: std::time::Instant,
}

impl Evaluator<'_> {
    /// [`Self::evaluate`], with `runs` (openwarrant.toml's `[done] run`,
    /// [`Doc::with_runs`]) before a `[done]`'s own, under their own keys.
    pub fn evaluate_with(
        &self,
        doc: &Doc,
        phase: Phase,
        runs: Option<&Vec<Value>>,
    ) -> Vec<CondResult> {
        let merged = runs
            .filter(|_| phase == Phase::Done)
            .and_then(|r| doc.with_runs(r));
        let Some((doc, keys)) = merged else {
            return self.evaluate(doc, phase);
        };
        let mut out = self.evaluate(&doc, phase);
        for r in &mut out {
            let i = r
                .key
                .strip_prefix("done.run[")
                .and_then(|k| k.strip_suffix(']'));
            if let Some(k) = i
                .and_then(|i| i.parse().ok())
                .and_then(|i: usize| keys.get(i))
            {
                r.key.clone_from(k);
            }
        }
        out
    }

    /// Evaluate every condition of `[start]` or `[done]`, in key order.
    /// `pin` is not evaluated: it constrains later documents (§4.6).
    pub fn evaluate(&self, doc: &Doc, phase: Phase) -> Vec<CondResult> {
        let mut out = Vec::new();
        let mut pending: Vec<Claim> = Vec::new();
        let Some(table) = doc.phase(phase) else {
            return out;
        };
        // The document's own `timeout` stands in for the caller's, and names
        // itself when it stops a command.
        let own = phase_timeout(table);
        let limit = own.or(self.timeout);
        let by = if own.is_some() {
            format!("this document's [{}] timeout", phase.key())
        } else {
            "the caller's timeout".to_owned()
        };
        let by = by.as_str();
        for (kind, value) in table {
            let at = |i: Option<usize>| match i {
                Some(i) => format!("{}.{kind}[{i}]", phase.key()),
                None => format!("{}.{kind}", phase.key()),
            };
            let mut push = |key: String, subject: String, (outcome, detail, ran): Eval, refusal| {
                out.push(CondResult {
                    key,
                    kind: kind.clone(),
                    subject,
                    outcome,
                    detail,
                    refusal,
                    ran,
                    judged: None,
                })
            };
            let text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_owned);
            let field = |v: &Value, k: &str| {
                let t = v.as_table().and_then(|t| t.get(k));
                t.and_then(Value::as_str).unwrap_or("").to_owned()
            };
            let items = value
                .as_array()
                .map(|a| a.iter().collect())
                .unwrap_or_else(|| vec![value]);
            match kind.as_str() {
                "pin" | "timeout" => {}
                "run" => {
                    let cmds: Vec<Option<&str>> = items.iter().map(|v| v.as_str()).collect();
                    for (i, (v, e)) in items.iter().zip(self.runs(&cmds, limit, by)).enumerate() {
                        push(at(Some(i)), text(v), e, None);
                    }
                }
                "bench" => items.iter().enumerate().for_each(|(i, v)| {
                    push(
                        at(Some(i)),
                        field(v, "metric"),
                        self.bench(v, limit, by),
                        None,
                    )
                }),
                "prove" => {
                    for (i, v) in items.iter().enumerate() {
                        let claim = Claim {
                            key: at(Some(i)),
                            kind: "prove",
                            text: field(v, "claim"),
                            instruction: field(v, "agent"),
                        };
                        let (result, refusal) = self.prove(v, &claim, limit, by);
                        if result.1 == PENDING {
                            pending.push(claim);
                        }
                        push(at(Some(i)), field(v, "claim"), result, refusal);
                    }
                }
                "sign" if self.ground.is_some() => {
                    let g = self.ground.as_ref().expect("checked");
                    let current = if phase == Phase::Start {
                        g.blob
                    } else {
                        g.tree
                    };
                    for (i, v) in items.iter().enumerate() {
                        let entry = v.as_str().unwrap_or("");
                        let (o, why, refusal) =
                            sign::evaluate(g.git, g.events, g.signers, entry, phase, current);
                        push(at(Some(i)), entry.into(), (o, why, None), refusal);
                    }
                }
                "ci" | "sign" => {
                    let why = if kind == "ci" {
                        "no CI query or [ci] mapping is read in this stage"
                    } else {
                        "no signer is configured and no record is read in this stage"
                    };
                    for (i, v) in items.iter().enumerate() {
                        push(at(Some(i)), text(v), unknown(why), None);
                    }
                }
                "review" if field(value, "by") == "agent" => {
                    let focus = field(value, "focus");
                    let claim = Claim {
                        key: at(None),
                        kind: "review",
                        text: if focus.is_empty() {
                            verify::DEFAULT_FOCUS.into()
                        } else {
                            focus
                        },
                        instruction: String::new(),
                    };
                    let result = self.agent(&claim).unwrap_or_else(|| unknown(PENDING));
                    if result.1 == PENDING {
                        pending.push(claim);
                    }
                    push(at(None), "agent".into(), result, None);
                }
                "review" => push(
                    at(None),
                    field(value, "by"),
                    unknown("a human review is a signed verdict (§9), not read in this stage"),
                    None,
                ),
                "ext" => {
                    for name in value.as_table().into_iter().flat_map(|t| t.keys()) {
                        if name == "accept"
                            && let Some(g) = &self.ground
                        {
                            let (o, detail) = crate::accept::condition(g);
                            let e = if o == Outcome::Unknown {
                                unknown(&detail)
                            } else {
                                (o, detail, None)
                            };
                            push(format!("{}.accept", at(None)), "accept".into(), e, None);
                            continue;
                        }
                        push(
                            format!("{}.{name}", at(None)),
                            name.clone(),
                            unknown("extension condition unknown to this reader"),
                            None,
                        );
                    }
                }
                _ => push(
                    at(None),
                    kind.clone(),
                    unknown("condition key unknown to this reader (§4.7)"),
                    None,
                ),
            }
        }
        if !pending.is_empty() {
            self.judge(&pending, own, &mut out);
        }
        out
    }

    /// An `agent` claim or agent review before any verifier runs: a PASS
    /// reused for this claim over this tree (§8.4), or why it cannot be
    /// judged here. None when the verifier will judge it ([`PENDING`]).
    fn agent(&self, claim: &Claim) -> Option<Eval> {
        let Some(g) = &self.ground else {
            return Some(unknown(verify::NONE));
        };
        if let (Some(cache), Some(tree)) = (g.cache, g.tree)
            && cache.hit(&claim.cache_key(), tree)
        {
            return Some((Outcome::Pass, format!("{}: cached", claim.key), None));
        }
        match g.verify.map(|v| &v.config) {
            None => Some(unknown(verify::NONE)),
            Some(Err(why)) => Some(unknown(why)),
            Some(Ok(_)) if !g.rerun || g.cache.is_none() || g.tree.is_none() => Some(unknown(
                "no verdict for this tree yet; war done runs the verifier",
            )),
            Some(Ok(_)) => None,
        }
    }

    /// One verifier run for every pending claim, after the deterministic
    /// conditions: the claims are judged only when every `run`, `bench` and
    /// `cmd` claim is PASS, so a model is never asked about a tree that
    /// already fails. A PASS is cached by (claim, tree).
    fn judge(&self, pending: &[Claim], timeout: Option<Duration>, out: &mut [CondResult]) {
        let g = self.ground.as_ref().expect("pending needs a ground");
        let (Some(v), Some(tree)) = (g.verify, g.tree) else {
            return;
        };
        let Ok(cfg) = &v.config else {
            return;
        };
        let is_pending = |r: &CondResult| pending.iter().any(|c| c.key == r.key);
        let blocking = out.iter().find(|r| {
            !is_pending(r)
                && r.outcome != Outcome::Pass
                && matches!(r.kind.as_str(), "run" | "bench" | "prove")
        });
        if let Some(b) = blocking {
            let why = format!(
                "not judged: {} is {}; the verifier runs once commands pass",
                b.key, b.outcome
            );
            for r in out.iter_mut().filter(|r| is_pending(r)) {
                r.detail = why.clone();
            }
            return;
        }
        let mut cfg = cfg.clone();
        if let Some(t) = timeout {
            (cfg.timeout, cfg.budget) = (Some(t), "this document's timeout".into());
        }
        if crate::repro::first(g, self.root, pending, cfg.timeout, out) {
            return;
        }
        let results: Vec<CondResult> = out.iter().filter(|r| !is_pending(r)).cloned().collect();
        let diff = verify::diff(g.git, &v.base, tree) + &verify::removed(g.git, &v.base, tree);
        let packet = verify::packet(&v.id, &v.rel, &v.text, &diff, &results, pending);
        let Some(run) = crate::job::judge(
            g.git,
            &cfg,
            tree,
            &packet,
            pending.len(),
            &v.id,
            v.start,
            v.deadline,
        ) else {
            for r in out.iter_mut().filter(|r| is_pending(r)) {
                r.detail = RUNNING.into();
            }
            return;
        };
        let mut usage = run.usage.clone();
        for (i, (c, verdict)) in pending.iter().zip(&run.verdicts).enumerate() {
            let Some(r) = out.iter_mut().find(|r| r.key == c.key) else {
                continue;
            };
            r.outcome = verdict.outcome;
            r.detail = format!("verifier: {}", verdict.reason);
            r.judged = Some(Judged {
                program: run.program.clone(),
                usage: usage.take(),
                reproduce: run.reproduce.get(i).cloned().flatten(),
            });
            if verdict.outcome == Outcome::Pass
                && let Some(cache) = g.cache
            {
                cache.store(&c.cache_key(), tree);
            }
        }
    }

    /// Every `run` command, each not already PASS for this tree: detached
    /// when `war done` can wait no longer than its caller, else in the call.
    fn runs(&self, cmds: &[Option<&str>], limit: Option<Duration>, by: &str) -> Vec<Eval> {
        let g = self.ground.as_ref();
        let reuse = g.and_then(|g| Some((g.cache?, g.tree?, g.rerun)));
        let hit = |c: &str| reuse.is_some_and(|(cache, tree, _)| cache.hit(c, tree));
        let todo: Vec<&str> = cmds.iter().flatten().copied().filter(|c| !hit(c)).collect();
        let exits = if todo.is_empty() || reuse.is_some_and(|r| !r.2) {
            Some(vec![])
        } else {
            crate::job::commands(g, self.root, &todo, limit)
        };
        cmds.iter()
            .map(|c| {
                let Some(c) = *c else {
                    return unknown("not a command");
                };
                let Some(i) = todo.iter().position(|t| *t == c) else {
                    return (Outcome::Pass, format!("{c}: cached"), None);
                };
                let Some(exits) = &exits else {
                    return unknown(RUNNING_CMDS);
                };
                let Some(exit) = exits.get(i) else {
                    return unknown(&format!("{c}: no PASS for this tree, not rerun"));
                };
                match exit.clone() {
                    Ok((ok, out, took)) => {
                        let ran = Some(Ran {
                            took,
                            output: out.into_bytes(),
                        });
                        if !ok {
                            return (Outcome::Fail, format!("{c}: nonzero exit"), ran);
                        }
                        if let Some((cache, tree, _)) = reuse {
                            cache.store(c, tree);
                        }
                        (Outcome::Pass, format!("{c}: exit 0"), ran)
                    }
                    Err(e) => unknown(&format!("{c}: {}", named(&e, by))),
                }
            })
            .collect()
    }

    fn prove(
        &self,
        v: &Value,
        claim: &Claim,
        limit: Option<Duration>,
        by: &str,
    ) -> (Eval, Option<&'static str>) {
        let t = v.as_table();
        let field = |k| t.and_then(|t| t.get(k)).and_then(Value::as_str);
        match (field("cmd"), field("agent")) {
            (Some(cmd), None) => (self.runs(&[Some(cmd)], limit, by).remove(0), None),
            (None, Some(_)) => match self.agent(claim) {
                None => (unknown(PENDING), None),
                // No verifier: the session at hand is all there is, and the
                // performer may not judge its own claim (§4.3).
                Some((o, why, ran)) if why == verify::NONE && self.session == self.performer => (
                    (
                        o,
                        format!("the performer cannot judge its own agent claim; {why}"),
                        ran,
                    ),
                    Some("prove.self-evaluation"),
                ),
                Some(e) => (e, None),
            },
            _ => (unknown("a claim needs exactly one of cmd or agent"), None),
        }
    }

    fn bench(&self, v: &Value, limit: Option<Duration>, by: &str) -> Eval {
        let t = v.as_table();
        let field = |k| t.and_then(|t| t.get(k));
        let (Some(cmd), Some(metric), Some(target), Some(dir)) = (
            field("cmd").and_then(Value::as_str),
            field("metric").and_then(Value::as_str),
            field("target").and_then(number),
            field("direction").and_then(Value::as_str),
        ) else {
            return unknown("bench needs cmd, metric, target and direction");
        };
        let stdout = match sh(cmd, self.root, limit, Some(Stdio::null())) {
            Ok((true, out)) => out,
            Ok((false, _)) => return (Outcome::Fail, format!("{cmd}: nonzero exit"), None),
            Err(e) => return unknown(&format!("{cmd}: {}", named(&e, by))),
        };
        let Some(value) = metric_value(&stdout, metric) else {
            return unknown(&format!("{cmd}: no {metric} on the last line"));
        };
        match compare(dir, value, target) {
            Some(true) => (
                Outcome::Pass,
                format!("{metric} = {value} {dir} {target}"),
                None,
            ),
            Some(false) => (
                Outcome::Fail,
                format!("{metric} = {value}, not {dir} {target}"),
                None,
            ),
            None => unknown(&format!("direction {dir:?} unknown")),
        }
    }
}

/// What [`sh`] says when a command outlived its limit.
pub const NO_EXIT: &str = "no exit status within";

/// `e`, when it is a command stopped at its limit, with the setting that set
/// the limit named: a limit is always somebody's, and only a user's.
fn named(e: &str, by: &str) -> String {
    if e.starts_with(NO_EXIT) {
        format!("{e}: its budget, {by}")
    } else {
        e.to_owned()
    }
}

/// A phase's `timeout` (§4.8): `"20m"` or whole seconds, at most a week.
/// None when absent or not one; [`Doc::validate`] refuses the latter.
pub fn phase_timeout(t: &toml::Table) -> Option<Duration> {
    let secs = match t.get("timeout")? {
        Value::String(s) => crate::ask::parse_duration(s)?,
        Value::Integer(n) => u64::try_from(*n).ok()?,
        _ => return None,
    };
    (1..=7 * 86_400)
        .contains(&secs)
        .then(|| Duration::from_secs(secs))
}

/// The detail of an `agent` claim or review the verifier is about to judge;
/// [`Evaluator::judge`] replaces it.
const PENDING: &str = "awaiting the blind verifier";
/// A claim whose verifier was still running when the call stopped waiting.
pub const RUNNING: &str = "the blind verifier is still running";
/// A `run` command's detail while its detached job carries on.
pub const RUNNING_CMDS: &str = "still running without you";

fn unknown(why: &str) -> Eval {
    (Outcome::Unknown, why.to_owned(), None)
}

/// `value <dir> target`, or None for a direction that is not one of
/// `<= >= < > ==`.
pub(crate) fn compare(dir: &str, value: f64, target: f64) -> Option<bool> {
    Some(match dir {
        "<=" => value <= target,
        ">=" => value >= target,
        "<" => value < target,
        ">" => value > target,
        "==" => value == target,
        _ => return None,
    })
}

/// The metric from the last non-empty line: a JSON object holding it, or
/// `metric=value` (§4.5).
fn metric_value(stdout: &str, metric: &str) -> Option<f64> {
    let last = stdout.lines().rev().find(|l| !l.trim().is_empty())?.trim();
    if last.starts_with('{') {
        return serde_json::from_str::<serde_json::Value>(last)
            .ok()?
            .get(metric)?
            .as_f64();
    }
    let (k, v) = last.split_once('=')?;
    (k.trim() == metric).then(|| v.trim().parse().ok())?
}

/// Keep at most this much of a command's stdout: enough for a metric line.
pub const KEEP: usize = 64 * 1024;

/// How long [`sh`] reads output after the command has exited, when a
/// process that left its group still holds the pipe.
const DRAIN: Duration = Duration::from_secs(2);

/// Run `sh -c cmd` in `root`. Ok((success, output tail)), or Err when it could
/// not start or did not finish in `timeout`; None is no limit. With no `err` the tail is stdout and
/// stderr interleaved, as a terminal shows them (what `war done` prints on a
/// FAIL); with one, stdout alone (a bench's metric line), and stderr goes there. On timeout its
/// process group is killed, so a command's own children do not outlive it.
pub fn sh(
    cmd: &str,
    root: &Path,
    timeout: Option<Duration>,
    err: Option<Stdio>,
) -> Result<(bool, String), String> {
    let (reader, writer) = std::io::pipe().map_err(|e| format!("could not start: {e}"))?;
    let err: Stdio = match err {
        Some(err) => err,
        None => writer
            .try_clone()
            .map_err(|e| format!("could not start: {e}"))?
            .into(),
    };
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(cmd)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(writer)
        .stderr(err)
        .process_group(0);
    let spawned = command.spawn();
    // The parent's copies of the write end must close, or the reader never
    // sees end of file.
    drop(command);
    let mut child = spawned.map_err(|e| format!("could not start: {e}"))?;
    let mut stdout = reader;
    let (tx, rx) = mpsc::channel();
    // Shared, so what was read is kept even when something the command left
    // behind holds the pipe open past the end.
    let read = Arc::new(Mutex::new(Vec::new()));
    let tail = Arc::clone(&read);
    std::thread::spawn(move || {
        let mut buf = [0u8; 8192];
        while let Ok(n @ 1..) = stdout.read(&mut buf) {
            let Ok(mut tail) = tail.lock() else { break };
            tail.extend_from_slice(&buf[..n]);
            if tail.len() > 2 * KEEP {
                let cut = tail.len() - KEEP;
                tail.drain(..cut);
            }
        }
        let _ = tx.send(());
    });
    let group = format!("-{}", child.id());
    let deadline = timeout.map(|t| Instant::now() + t);
    let mut nap = Duration::from_millis(1);
    let status = loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("could not wait: {e}"))?
        {
            break status;
        }
        if let (Some(at), Some(t)) = (deadline, timeout)
            && Instant::now() >= at
        {
            let _ = Command::new("kill")
                .args(["-KILL", "--", &group])
                .stderr(Stdio::null())
                .status();
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!("{NO_EXIT} {t:?}"));
        }
        std::thread::sleep(nap);
        nap = (nap * 2).min(Duration::from_millis(20));
    };
    // The command has ended, and so does what it left running in its group:
    // its exit status is the result, and a child it backgrounded neither
    // outlives it nor holds `war done` open on its pipe (alpha.21, I6).
    let _ = Command::new("kill")
        .args(["-KILL", "--", &group])
        .stderr(Stdio::null())
        .status();
    // Output still in flight is read until the pipe closes, or for DRAIN when
    // a process that left the group holds it: not a bound on the work, which
    // is over, only on collecting what it already wrote.
    let _ = rx.recv_timeout(DRAIN);
    let tail = read
        .lock()
        .map(|t| String::from_utf8_lossy(&t).into_owned());
    Ok((status.success(), tail.unwrap_or_default()))
}

/// A derived state (§7.1). [`derive`] computes it; nothing stores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    Blocked,
    Taken,
    Waiting,
    Done,
    Dropped,
    Superseded,
}

impl fmt::Display for State {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            State::Open => "open",
            State::Blocked => "blocked",
            State::Taken => "taken",
            State::Waiting => "waiting",
            State::Done => "done",
            State::Dropped => "dropped",
            State::Superseded => "superseded",
        })
    }
}

/// Open when every `[start]` condition is PASS, otherwise blocked. Unmet
/// `after` ids also block: [`derive`] reads them from the record.
pub fn state_to_take(start: &[CondResult]) -> State {
    if start.iter().all(|r| r.outcome == Outcome::Pass) {
        State::Open
    } else {
        State::Blocked
    }
}

/// After a `done` attempt: done when every condition is PASS; waiting when
/// the rest are UNKNOWN only because someone else must act (`sign`, a human
/// `review`, `ci`); otherwise the work stays taken. An agent review waits on
/// nobody: `war done` runs its verifier. UNKNOWN never counts as PASS.
pub fn state_after_done(done: &[CondResult]) -> State {
    let open: Vec<_> = done.iter().filter(|r| r.outcome != Outcome::Pass).collect();
    let elsewhere = |r: &CondResult| match r.kind.as_str() {
        "sign" | "ci" => true,
        "review" => r.subject != "agent",
        _ => false,
    };
    if open.is_empty() {
        State::Done
    } else if open
        .iter()
        .all(|r| r.outcome == Outcome::Unknown && elsewhere(r))
    {
        State::Waiting
    } else {
        State::Taken
    }
}

/// What §7.1 derives a state from, gathered by the caller from the tree, the
/// record and live leases. Nothing here is stored.
pub struct Facts<'a> {
    /// This document's events.
    pub events: &'a [Recorded],
    /// An open document's `supersedes` names this one.
    pub superseded: bool,
    /// The `after` id still to be done ([`crate::record::after_blocker`]).
    pub after: Option<Blocker>,
    /// `[start]`, evaluated.
    pub start: &'a [CondResult],
    /// `[done]` over the work tree with `rerun: false`, when it is taken or
    /// has been; None when no work tree exists.
    pub done: Option<&'a [CondResult]>,
    /// A live (or UNKNOWN) lease holds it ([`crate::lease::held`]).
    pub held: bool,
}

/// A derived state, and for `blocked` by an `after` id, that id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Derived {
    pub state: State,
    pub on: Option<Blocker>,
}

impl fmt::Display for Derived {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.state)?;
        match &self.on {
            Some(b) if b.dropped => write!(f, " on {} (dropped)", b.id),
            Some(b) => write!(f, " on {}", b.id),
            None => Ok(()),
        }
    }
}

/// §7.1, tested in its order: a closing event; superseded; waiting (complete
/// but for `sign`, `review` or `ci`, whether or not its session is still
/// live); taken; blocked; open.
pub fn derive(f: &Facts) -> Derived {
    let state = |state| Derived { state, on: None };
    if let Some(e) = crate::record::closing(f.events) {
        return state(match e.kind.as_str() {
            "done" => State::Done,
            "dropped" => State::Dropped,
            _ => State::Superseded,
        });
    }
    if f.superseded {
        return state(State::Superseded);
    }
    if f.done
        .is_some_and(|d| state_after_done(d) == State::Waiting)
    {
        return state(State::Waiting);
    }
    if f.held {
        return state(State::Taken);
    }
    if let Some(b) = &f.after {
        let on = Some(b.clone());
        return Derived {
            state: State::Blocked,
            on,
        };
    }
    state(state_to_take(f.start))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(text: &str, session: &str) -> Vec<(String, Outcome)> {
        let doc = Doc::parse(text).unwrap();
        let ev = Evaluator {
            root: Path::new("."),
            timeout: None,
            session,
            performer: "p",
            ground: None,
        };
        ev.evaluate(&doc, Phase::Done)
            .into_iter()
            .map(|r| (r.key, r.outcome))
            .collect()
    }
    fn one(text: &str) -> Outcome {
        eval(text, "v")[0].1
    }

    #[test]
    fn run_pass_fail_unknown() {
        assert_eq!(one("+++\n[done]\nrun = [\"true\"]\n+++\n"), Outcome::Pass);
        assert_eq!(one("+++\n[done]\nrun = [\"exit 3\"]\n+++\n"), Outcome::Fail);
        let doc = Doc::parse("+++\n[done]\nrun = [\"true\"]\n+++\n").unwrap();
        let ev = Evaluator {
            root: Path::new("/no/such/dir"),
            timeout: None,
            session: "v",
            performer: "p",
            ground: None,
        };
        assert_eq!(
            ev.evaluate(&doc, Phase::Done)[0].outcome,
            Outcome::Unknown,
            "cannot start"
        );
    }

    #[test]
    fn a_hung_command_is_unknown_within_the_timeout() {
        let doc = Doc::parse("+++\n[done]\nrun = [\"sleep 30 & sleep 30\"]\n+++\n").unwrap();
        let ev = Evaluator {
            root: Path::new("."),
            timeout: Some(Duration::from_millis(200)),
            session: "v",
            performer: "p",
            ground: None,
        };
        let t = Instant::now();
        assert_eq!(ev.evaluate(&doc, Phase::Done)[0].outcome, Outcome::Unknown);
        assert!(t.elapsed() < Duration::from_secs(5));
    }

    /// With no limit set there is none: a command runs as long as it runs.
    /// A limit somebody set stops it, UNKNOWN, naming the setting.
    #[test]
    fn a_finished_command_takes_what_it_backgrounded_with_it() {
        let dir = std::env::temp_dir().join(format!("ow-sh-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pid = dir.join("pid");
        // A child that would hold the pipe for a minute, and say so if it ran on.
        let cmd = format!(
            "(sleep 60; echo outlived) & echo $! > {}; echo said",
            pid.display()
        );
        let t = Instant::now();
        let (ok, out) = sh(&cmd, &dir, None, None).unwrap();
        assert!(ok);
        assert!(out.contains("said"), "{out}");
        assert!(t.elapsed() < Duration::from_secs(30), "{:?}", t.elapsed());
        let pid = std::fs::read_to_string(&pid).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        // The refusal: the backgrounded child is gone, not left running.
        let alive = Command::new("kill")
            .args(["-0", pid.trim()])
            .stderr(Stdio::null())
            .status()
            .unwrap();
        assert!(!alive.success(), "pid {} still runs", pid.trim());
        // What an escaped process holds open does not cost the output read so far.
        let (ok, out) = sh("echo kept; setsid sleep 3 &", &dir, None, None).unwrap();
        assert!(ok);
        assert!(out.contains("kept"), "{out}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn no_timeout_is_no_limit_and_a_set_one_names_itself() {
        let ev = |timeout| Evaluator {
            root: Path::new("."),
            timeout,
            session: "v",
            performer: "p",
            ground: None,
        };
        let detail = |ev: &Evaluator, text: &str| {
            let doc = Doc::parse(text).unwrap();
            let r = ev.evaluate(&doc, Phase::Done).remove(0);
            (r.outcome, r.detail)
        };
        // Longer than every tiny test timeout above, and over in a second.
        let t = Instant::now();
        let (o, d) = detail(&ev(None), "+++\n[done]\nrun = [\"sleep 1\"]\n+++\n");
        assert_eq!((o, d.as_str()), (Outcome::Pass, "sleep 1: exit 0"));
        assert!(t.elapsed() >= Duration::from_secs(1));
        assert!(sh("true", Path::new("."), None, Some(Stdio::null())).is_ok());
        // The refusal: the document's own timeout stops it and is named.
        let (o, d) = detail(
            &ev(None),
            "+++\n[done]\ntimeout = \"1s\"\nrun = [\"sleep 30\"]\n+++\n",
        );
        assert_eq!(o, Outcome::Unknown);
        assert!(
            d.contains("no exit status within 1s: its budget, this document's [done] timeout"),
            "{d}"
        );
        // The caller's, when it sets one and the document does not.
        let (o, d) = detail(
            &ev(Some(Duration::from_millis(200))),
            "+++\n[done]\nrun = [\"sleep 30\"]\n+++\n",
        );
        assert_eq!(o, Outcome::Unknown);
        assert!(d.contains("its budget, the caller's timeout"), "{d}");
    }

    #[test]
    fn a_documents_timeout_bounds_its_commands() {
        let t = Instant::now();
        let cond = "timeout = \"1s\"\nrun = [\"sleep 30\", \"true\"]";
        let r = eval(
            &format!(
                "+++\n[done]\n{cond}\n[[done.prove]]\nclaim = \"c\"\ncmd = \"sleep 30\"\n+++\n"
            ),
            "v",
        );
        assert!(t.elapsed() < Duration::from_secs(4), "{:?}", t.elapsed());
        let want = [
            ("done.prove[0]", Outcome::Unknown),
            ("done.run[0]", Outcome::Unknown),
            ("done.run[1]", Outcome::Pass),
        ];
        assert_eq!(
            r,
            want.map(|(k, o)| (k.to_owned(), o)),
            "timeout is not a condition"
        );
        // It also lengthens: this evaluator's own limit is 5 s.
        let t = |s: &str| phase_timeout(&s.parse().unwrap());
        assert_eq!(t("timeout = \"20m\""), Some(Duration::from_secs(1200)));
        assert_eq!(t("timeout = 90"), Some(Duration::from_secs(90)));
        for bad in ["\"soon\"", "0", "-1", "1.5", "\"8d\"", "true"] {
            assert_eq!(t(&format!("timeout = {bad}")), None, "{bad}");
        }
    }

    #[test]
    fn bench_reads_the_last_line() {
        let b = |cmd: &str, dir: &str| {
            one(&format!(
                "+++\n[[done.bench]]\ncmd = '{cmd}'\nmetric = \"ms\"\ntarget = 40\ndirection = \"{dir}\"\n+++\n"
            ))
        };
        assert_eq!(b("echo noise; echo ms=37.2", "<="), Outcome::Pass);
        assert_eq!(b("echo ms=41", "<="), Outcome::Fail);
        assert_eq!(b(r#"echo "{\"ms\": 50}""#, ">"), Outcome::Pass);
        assert_eq!(
            b("echo ms=37; echo other=1", "<="),
            Outcome::Unknown,
            "metric not on the last line"
        );
        assert_eq!(b("true", "<="), Outcome::Unknown, "missing output");
        assert_eq!(b("echo ms=1; exit 1", "<="), Outcome::Fail);
    }

    #[test]
    fn ci_sign_review_and_unknown_keys_are_unknown() {
        let r = eval(
            "+++\n[done]\nci = [\"fast\"]\nsign = [\"owner\"]\nquorum = 3\npin = [\"x\"]\n[done.review]\nby = \"agent\"\n[done.ext.example]\nx = 1\n+++\n",
            "v",
        );
        let want = [
            "done.ci[0]",
            "done.ext.example",
            "done.quorum",
            "done.review",
            "done.sign[0]",
        ];
        assert_eq!(
            r.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
            want,
            "pin is not a condition"
        );
        assert!(r.iter().all(|(_, o)| *o == Outcome::Unknown));
    }

    #[test]
    fn the_performer_cannot_evaluate_its_own_agent_claim() {
        let text = "+++\n[[done.prove]]\nclaim = \"c\"\nagent = \"judge\"\n[[done.prove]]\nclaim = \"d\"\ncmd = \"true\"\n+++\n";
        let doc = Doc::parse(text).unwrap();
        let ev = |session| Evaluator {
            root: Path::new("."),
            timeout: None,
            session,
            performer: "p",
            ground: None,
        };
        let own = ev("p").evaluate(&doc, Phase::Done);
        assert_eq!(
            (own[0].outcome, own[0].refusal),
            (Outcome::Unknown, Some("prove.self-evaluation"))
        );
        assert_eq!(own[1].outcome, Outcome::Pass);
        let other = ev("v").evaluate(&doc, Phase::Done);
        assert_eq!(
            (other[0].outcome, other[0].refusal),
            (Outcome::Unknown, None)
        );
    }

    #[test]
    fn states() {
        let r = |kind: &str, outcome| CondResult {
            key: String::new(),
            kind: kind.into(),
            subject: String::new(),
            outcome,
            detail: String::new(),
            refusal: None,
            ran: None,
            judged: None,
        };
        assert_eq!(state_to_take(&[]), State::Open);
        assert_eq!(
            state_to_take(&[r("sign", Outcome::Unknown)]),
            State::Blocked
        );
        assert_eq!(state_after_done(&[r("run", Outcome::Pass)]), State::Done);
        assert_eq!(
            state_after_done(&[r("run", Outcome::Pass), r("sign", Outcome::Unknown)]),
            State::Waiting
        );
        assert_eq!(
            state_after_done(&[r("sign", Outcome::Unknown), r("quorum", Outcome::Unknown)]),
            State::Taken
        );
        assert_eq!(
            state_after_done(&[r("run", Outcome::Fail), r("sign", Outcome::Unknown)]),
            State::Taken
        );
    }
}
