// SPDX-License-Identifier: Apache-2.0
//! Questions (#515): every interactive question a worker session would ask
//! goes to one orchestrator session, and the answer comes back.
//!
//! The store is local, under `<common git dir>/ow/questions/`, one file per
//! question (`<qid>.toml`) and its answer beside it (`<qid>.answer`). Nothing
//! is pushed and nothing enters the tree, except that an answer to a question
//! asked on a work item is appended to that document's body under
//! `Decisions:` at its next `war done` ([`fold_decisions`]).
//!
//! A question is asked by a session ([`lease::detect`]); when that session is
//! dead its unanswered questions are dropped (a daemon's session must be
//! running, [`lease::session_liveness`]; a plain shell's lasts
//! [`lease::SHELL_LEASE_SECS`] past its last wait). Who answers is
//! `openwarrant.toml [questions] answered_by`: `owner` (default), or
//! `orchestrator`, where the orchestrator agent answers `for = "any"`
//! questions itself and passes `for = "human"` ones to the owner. With
//! `auto_after = "<duration>"` (off by default; a document may set its own
//! under `[questions]`) an unanswered `for = "any"` question with a
//! recommended option takes it, recorded as automatic. A `for = "human"`
//! question is never answered automatically.
//!
//! `war questions` registers its caller as the orchestrator. Native capture
//! ([`crate::capture`]) only routes while an orchestrator is alive, and never
//! the orchestrator's own questions: those go to the owner as usual.

use crate::lease::{self, Liveness, SHELL_LEASE_SECS, Session};
use crate::verbs::{Reply, refused};
use crate::work::Repo;
use crate::{Refusal, refuse};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use toml::{Table, Value};

/// Most options a question may carry: what keeps a block's overhead under
/// [`OVERHEAD`].
pub const MAX_OPTIONS: usize = 8;
/// Bytes of a `war questions` block beyond the question's own words.
pub const OVERHEAD: usize = 200;
/// The longest wait anyone may ask for: a day.
pub const MAX_WAIT_SECS: u64 = 86_400;
/// Seconds of a harness's tool-call limit left for the reply.
const MARGIN: u64 = 10;
/// `OPENWARRANT_CALL_LIMIT=<duration>`: the tool-call limit of a harness set
/// to other than its default.
pub const LIMIT_VAR: &str = "OPENWARRANT_CALL_LIMIT";
const POLL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Opt {
    pub label: String,
    pub description: String,
}

/// One question as asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    /// `q-` and five Crockford characters.
    pub id: String,
    pub asker: Session,
    /// The work item it was asked on, if any.
    pub work: Option<String>,
    /// A short tag (Claude's `header`); may be empty.
    pub header: String,
    pub text: String,
    pub options: Vec<Opt>,
    /// The label of the recommended option.
    pub recommended: Option<String>,
    pub multi: bool,
    /// `for = "human"`: only the owner answers it.
    pub human: bool,
    pub created: u64,
}

/// What a question asks, before it is stored.
#[derive(Debug, Clone, Default)]
pub struct Ask {
    pub header: String,
    pub text: String,
    pub options: Vec<Opt>,
    pub recommended: Option<String>,
    pub multi: bool,
    pub human: bool,
    pub work: Option<String>,
}

/// Who gave an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum By {
    Owner,
    Orchestrator,
    /// The recommended option, after `auto_after`.
    Auto,
}

impl By {
    fn word(self) -> &'static str {
        match self {
            By::Owner => "owner",
            By::Orchestrator => "orchestrator",
            By::Auto => "auto",
        }
    }
    fn from_word(s: &str) -> Option<By> {
        Some(match s {
            "owner" => By::Owner,
            "orchestrator" => By::Orchestrator,
            "auto" => By::Auto,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub text: String,
    pub by: By,
    pub at: u64,
}

/// `openwarrant.toml [questions]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// `answered_by = "orchestrator"`.
    pub orchestrator: bool,
    /// `auto_after`, in seconds; None is off.
    pub auto_after: Option<u64>,
    /// `capture = false` turns native capture off (and `war upgrade`
    /// removes the installed capture files).
    pub no_capture: bool,
}

/// `90s`, `10m`, `2h`, `1d`, or bare seconds.
pub fn parse_duration(s: &str) -> Option<u64> {
    let s = s.trim();
    let (n, unit) = match s.find(|c: char| !c.is_ascii_digit()) {
        Some(i) => (&s[..i], s[i..].trim()),
        None => (s, "s"),
    };
    let n: u64 = n.parse().ok()?;
    let mul = match unit {
        "s" | "sec" | "secs" => 1,
        "m" | "min" | "mins" => 60,
        "h" | "hour" | "hours" => 3600,
        "d" | "day" | "days" => 86_400,
        _ => return None,
    };
    n.checked_mul(mul).filter(|v| *v > 0)
}

pub(crate) fn duration_text(secs: u64) -> String {
    match secs {
        s if s % 86_400 == 0 => format!("{}d", s / 86_400),
        s if s % 3600 == 0 => format!("{}h", s / 3600),
        s if s % 60 == 0 => format!("{}m", s / 60),
        s => format!("{s}s"),
    }
}

// ── how long one call may wait ─────────────────────────────────────────────

/// How a waiting call was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    /// `war ask` in the harness's shell.
    Shell,
    /// `war_ask` over MCP.
    Mcp,
}

/// Seconds the harness lets one call run before it ends it. `env` reads the
/// environment; `codex` is `.codex/config.toml`'s text in this repository.
///
/// | harness | MCP tool call | shell command |
/// |---|---|---|
/// | Claude Code | 1800, its idle limit on a stdio server; less when `MCP_TOOL_TIMEOUT` says | 120, or `BASH_DEFAULT_TIMEOUT_MS` |
/// | Codex | the `tool_timeout_sec` `war init` installs (600), else 60 | 120 |
/// | Gemini CLI | 600, the `timeout` `war init` installs | 120 |
/// | Antigravity | 600 | 120 |
/// | opencode, others | 60 | 120 |
fn call_limit(harness: &str, via: Via, codex: &str, env: &dyn Fn(&str) -> Option<String>) -> u64 {
    if let Some(s) = env(LIMIT_VAR).and_then(|v| parse_duration(&v)) {
        return s;
    }
    let ms = |k: &str| Some(env(k)?.trim().parse::<u64>().ok()? / 1000).filter(|s| *s > 0);
    match (via, harness) {
        (Via::Shell, "claude") => ms("BASH_DEFAULT_TIMEOUT_MS").unwrap_or(120),
        (Via::Shell, _) => 120,
        (Via::Mcp, "claude") => ms("MCP_TOOL_TIMEOUT").unwrap_or(1800).min(1800),
        (Via::Mcp, "codex") => codex
            .parse::<Table>()
            .ok()
            .and_then(|t| {
                crate::number(
                    t.get("mcp_servers")?
                        .get("openwarrant")?
                        .get("tool_timeout_sec")?,
                )
            })
            .map_or(60, |s| s as u64),
        (Via::Mcp, "gemini" | "antigravity") => 600,
        (Via::Mcp, _) => 60,
    }
}

/// The wait one call gets: what was asked for, or close to the limit when
/// nothing was. Over MCP the limit also caps what was asked for; in a shell
/// the caller sets its own command's limit, so it does not.
fn grant(asked: Option<u64>, limit: u64, via: Via) -> u64 {
    let room = limit.saturating_sub(MARGIN.min(limit / 4));
    match (asked, via) {
        (None, _) => room,
        (Some(a), Via::Shell) => a,
        (Some(a), Via::Mcp) => a.min(room),
    }
    .min(MAX_WAIT_SECS)
}

/// The wait `me`'s call gets here ([`grant`]), in seconds.
pub fn wait_secs(repo: &Repo, me: &Session, asked: Option<u64>, via: Via) -> u64 {
    let codex = std::fs::read_to_string(repo.root.join(".codex/config.toml")).unwrap_or_default();
    let env = |k: &str| std::env::var(k).ok();
    grant(asked, call_limit(me.harness, via, &codex, &env), via)
}

fn auto_of(t: Option<&Value>, at: &str) -> Result<Option<u64>, Refusal> {
    match t.and_then(|q| q.get("auto_after")) {
        None => Ok(None),
        Some(Value::String(s)) if s == "off" || s.is_empty() => Ok(None),
        Some(Value::String(s)) => parse_duration(s).map(Some).ok_or_else(|| {
            Refusal::new(
                "questions.auto-after",
                format!("{at} [questions] auto_after = {s:?}: want 90s, 10m, 2h or 1d"),
            )
        }),
        Some(Value::Integer(n)) if *n > 0 => Ok(Some(*n as u64)),
        Some(v) => refuse(
            "questions.auto-after",
            format!("{at} [questions] auto_after = {v}: want a duration"),
        ),
    }
}

impl Config {
    pub fn of(repo: &Repo) -> Result<Config, Refusal> {
        let q = repo.config.get("questions");
        let orchestrator = match q.and_then(|q| q.get("answered_by")) {
            None => false,
            // FORMAT-2.0 §10.2 first wrote "human" for the owner.
            Some(Value::String(s)) if s == "owner" || s == "human" => false,
            Some(Value::String(s)) if s == "orchestrator" => true,
            Some(v) => {
                return refuse(
                    "questions.answered-by",
                    format!(
                        "openwarrant.toml [questions] answered_by = {v}: want \"owner\" or \"orchestrator\""
                    ),
                );
            }
        };
        let no_capture = q
            .and_then(|q| q.get("capture"))
            .and_then(Value::as_bool)
            .is_some_and(|b| !b);
        Ok(Config {
            orchestrator,
            auto_after: auto_of(q, "openwarrant.toml")?,
            no_capture,
        })
    }
}

// ── the store ──────────────────────────────────────────────────────────────

fn dir(repo: &Repo) -> Result<PathBuf, Refusal> {
    repo.git.local_dir("questions")
}

fn io(what: &Path, e: std::io::Error) -> Refusal {
    Refusal::new("ask.io", format!("{}: {e}", what.display()))
}

fn write_atomic(path: &Path, text: &str) -> Result<(), Refusal> {
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text)
        .and_then(|()| std::fs::rename(&tmp, path))
        .map_err(|e| io(path, e))
}

fn session_table(s: &Session, t: &mut Table) {
    t.insert("harness".into(), s.harness.into());
    t.insert("session".into(), s.id.clone().into());
    t.insert("pid".into(), i64::from(s.pid).into());
    t.insert("start".into(), (s.start as i64).into());
    t.insert("daemon".into(), s.daemon.into());
}

fn session_of(t: &Table) -> Option<Session> {
    let harness = lease::HARNESSES
        .into_iter()
        .find(|h| t.get("harness").and_then(Value::as_str) == Some(*h))?;
    Some(Session {
        harness,
        id: t.get("session")?.as_str()?.to_owned(),
        pid: u32::try_from(t.get("pid")?.as_integer()?).ok()?,
        start: u64::try_from(t.get("start")?.as_integer()?).ok()?,
        daemon: t.get("daemon")?.as_bool()?,
    })
}

impl Question {
    fn render(&self) -> String {
        let mut t = Table::new();
        t.insert("id".into(), self.id.clone().into());
        session_table(&self.asker, &mut t);
        if let Some(w) = &self.work {
            t.insert("work".into(), w.clone().into());
        }
        t.insert("header".into(), self.header.clone().into());
        t.insert("question".into(), self.text.clone().into());
        if let Some(r) = &self.recommended {
            t.insert("recommended".into(), r.clone().into());
        }
        t.insert("multi".into(), self.multi.into());
        t.insert(
            "for".into(),
            if self.human { "human" } else { "any" }.into(),
        );
        t.insert("created".into(), (self.created as i64).into());
        let opts: Vec<Value> = self
            .options
            .iter()
            .map(|o| {
                let mut t = Table::new();
                t.insert("label".into(), o.label.clone().into());
                t.insert("description".into(), o.description.clone().into());
                Value::Table(t)
            })
            .collect();
        t.insert("options".into(), Value::Array(opts));
        toml::to_string(&t).expect("a table serializes")
    }

    fn parse(text: &str) -> Option<Question> {
        let t: Table = text.parse().ok()?;
        let s = |k: &str| t.get(k).and_then(Value::as_str).map(str::to_owned);
        let options = t
            .get("options")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|o| {
                        Some(Opt {
                            label: o.get("label")?.as_str()?.to_owned(),
                            description: o
                                .get("description")
                                .and_then(Value::as_str)
                                .unwrap_or("")
                                .to_owned(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Question {
            id: s("id")?,
            asker: session_of(&t)?,
            work: s("work"),
            header: s("header").unwrap_or_default(),
            text: s("question")?,
            options,
            recommended: s("recommended"),
            multi: t.get("multi").and_then(Value::as_bool).unwrap_or(false),
            human: s("for").as_deref() == Some("human"),
            created: u64::try_from(t.get("created")?.as_integer()?).ok()?,
        })
    }
}

impl Answer {
    fn render(&self) -> String {
        let mut t = Table::new();
        t.insert("answer".into(), self.text.clone().into());
        t.insert("by".into(), self.by.word().into());
        t.insert("at".into(), (self.at as i64).into());
        toml::to_string(&t).expect("a table serializes")
    }
    fn parse(text: &str) -> Option<Answer> {
        let t: Table = text.parse().ok()?;
        Some(Answer {
            text: t.get("answer")?.as_str()?.to_owned(),
            by: By::from_word(t.get("by")?.as_str()?)?,
            at: u64::try_from(t.get("at")?.as_integer()?).ok()?,
        })
    }
}

/// `q-` and five Crockford characters, from a hash of the time, the process
/// and the text.
fn mint(text: &str, salt: u32) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let mut h = Sha256::new();
    h.update(nanos.to_be_bytes());
    h.update(std::process::id().to_be_bytes());
    h.update(salt.to_be_bytes());
    h.update(text.as_bytes());
    let d = h.finalize();
    let mut acc = u64::from_be_bytes(d[..8].try_into().expect("8 bytes"));
    let mut code = String::new();
    for _ in 0..5 {
        code.push(crate::CROCKFORD[(acc & 31) as usize] as char);
        acc >>= 5;
    }
    format!("q-{code}")
}

/// A question id as typed: `q-7k3qx`, `Q-7K3QX` or `7K3QX`.
pub fn qid(s: &str) -> String {
    let code = s
        .trim()
        .strip_prefix("q-")
        .or_else(|| s.trim().strip_prefix("Q-"))
        .unwrap_or(s.trim());
    format!("q-{}", code.to_ascii_uppercase())
}

fn q_path(d: &Path, id: &str) -> PathBuf {
    d.join(format!("{id}.toml"))
}
fn a_path(d: &Path, id: &str) -> PathBuf {
    d.join(format!("{id}.answer"))
}
fn seen_path(d: &Path, id: &str) -> PathBuf {
    d.join(format!("{id}.seen"))
}

pub fn read(repo: &Repo, id: &str) -> Result<Option<(Question, Option<Answer>)>, Refusal> {
    let d = dir(repo)?;
    let Ok(text) = std::fs::read_to_string(q_path(&d, id)) else {
        return Ok(None);
    };
    let q = Question::parse(&text)
        .ok_or_else(|| Refusal::new("ask.unreadable", format!("{id} does not parse")))?;
    let a = std::fs::read_to_string(a_path(&d, id))
        .ok()
        .and_then(|t| Answer::parse(&t));
    Ok(Some((q, a)))
}

fn remove(d: &Path, id: &str) {
    for p in [q_path(d, id), a_path(d, id), seen_path(d, id)] {
        let _ = std::fs::remove_file(p);
    }
}

/// Every stored question, oldest first, with its answer.
fn all(repo: &Repo) -> Result<Vec<(Question, Option<Answer>)>, Refusal> {
    let d = dir(repo)?;
    let mut out = vec![];
    for e in std::fs::read_dir(&d).map_err(|e| io(&d, e))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(id) = name.strip_suffix(".toml")
            && id.starts_with("q-")
            && let Some(x) = read(repo, id)?
        {
            out.push(x);
        }
    }
    out.sort_by(|a, b| (a.0.created, &a.0.id).cmp(&(b.0.created, &b.0.id)));
    Ok(out)
}

/// Whether the asker of `q` is alive: harness sessions by
/// [`lease::session_liveness`] (a daemon's session must be running); a
/// plain shell's for [`SHELL_LEASE_SECS`] after its last wait.
pub fn asker_liveness(repo: &Repo, q: &Question, now: u64) -> Liveness {
    if q.asker.harness == "shell" {
        let seen = dir(repo)
            .ok()
            .and_then(|d| std::fs::read_to_string(seen_path(&d, &q.id)).ok())
            .and_then(|t| t.trim().parse().ok())
            .unwrap_or(q.created);
        if now < seen + SHELL_LEASE_SECS {
            Liveness::Live
        } else {
            Liveness::Dead
        }
    } else {
        lease::session_liveness(&q.asker, true)
    }
}

/// The work `me` holds, when exactly one item.
pub fn held_work(repo: &Repo, me: &Session) -> Option<String> {
    match lease::held_by(&repo.git, me).ok()?.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// Store a question from `me`. Refused: no text, more than [`MAX_OPTIONS`]
/// options, a recommended option that is not one of them.
pub fn post(repo: &Repo, me: &Session, a: &Ask) -> Result<Question, Refusal> {
    if a.text.trim().is_empty() {
        return refuse("ask.empty", "a question needs its text");
    }
    if a.options.len() > MAX_OPTIONS {
        return refuse(
            "ask.options",
            format!("{} options; at most {MAX_OPTIONS}", a.options.len()),
        );
    }
    let recommended = match a.recommended.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(r) => Some(
            a.options
                .iter()
                .find(|o| o.label.eq_ignore_ascii_case(r))
                .map(|o| o.label.clone())
                .ok_or_else(|| {
                    Refusal::new(
                        "ask.recommended",
                        format!("the recommended option {r:?} is not one of the options"),
                    )
                })?,
        ),
    };
    let d = dir(repo)?;
    let mut q = Question {
        id: String::new(),
        asker: me.clone(),
        work: a.work.clone().or_else(|| held_work(repo, me)),
        header: a.header.trim().to_owned(),
        text: a.text.trim().to_owned(),
        options: a.options.clone(),
        recommended,
        multi: a.multi,
        human: a.human,
        created: lease::now(),
    };
    for salt in 0..64 {
        q.id = mint(&q.text, salt);
        let path = q_path(&d, &q.id);
        let f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        match f {
            Ok(_) => {
                write_atomic(&path, &q.render())?;
                return Ok(q);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(io(&path, e)),
        }
    }
    refuse("ask.io", "no free question id")
}

/// The `auto_after` that applies to `q`: its document's `[questions]`, else
/// the repository's.
fn auto_for(repo: &Repo, cfg: &Config, q: &Question) -> Option<u64> {
    let from_doc = q.work.as_deref().and_then(|id| {
        let idx = repo.index().ok()?;
        let (open, _) = repo.open_docs(&idx).ok()?;
        let o = open.iter().find(|o| o.doc.id() == Some(id))?;
        auto_of(o.doc.header.get("questions"), id).ok()?
    });
    from_doc.or(cfg.auto_after)
}

/// Answer `q` with its recommended option when `auto_after` has passed. Never
/// a `for = "human"` question, never one without a recommended option.
fn maybe_auto(repo: &Repo, auto: Option<u64>, q: &Question, now: u64) -> Option<Answer> {
    let after = auto?;
    let rec = q.recommended.as_ref()?;
    if q.human || now < q.created + after {
        return None;
    }
    let a = Answer {
        text: rec.clone(),
        by: By::Auto,
        at: now,
    };
    let d = dir(repo).ok()?;
    let path = a_path(&d, &q.id);
    // First writer wins: an answer given meanwhile stands.
    let f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .ok()?;
    drop(f);
    write_atomic(&path, &a.render()).ok()?;
    Some(a)
}

/// How a wait ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Waited {
    Answered(Question, Answer),
    /// The timeout passed: asked, no answer yet.
    NotYet(Question),
}

/// Wait for `id`'s answer up to `timeout`, applying `auto_after`. The answer
/// to a question on no work item is consumed (its files removed); one on a
/// work item stays for [`fold_decisions`].
pub fn wait(repo: &Repo, id: &str, timeout: Duration) -> Result<Waited, Refusal> {
    wait_unless(repo, id, timeout, &|| false)
}

/// [`wait`], ended early as not yet when `stop` says the caller has left: a
/// wait nobody reads must not take the answer.
fn wait_unless(
    repo: &Repo,
    id: &str,
    timeout: Duration,
    stop: &dyn Fn() -> bool,
) -> Result<Waited, Refusal> {
    let cfg = Config::of(repo)?;
    let d = dir(repo)?;
    let Some((q, _)) = read(repo, id)? else {
        return refuse(
            "ask.unknown",
            format!("no question {id}: it was dropped or never asked"),
        );
    };
    let auto = auto_for(repo, &cfg, &q);
    let end = Instant::now() + timeout;
    loop {
        if stop() {
            return Ok(Waited::NotYet(q));
        }
        let now = lease::now();
        if q.asker.harness == "shell" {
            let _ = std::fs::write(seen_path(&d, id), now.to_string());
        }
        let a = std::fs::read_to_string(a_path(&d, id))
            .ok()
            .and_then(|t| Answer::parse(&t))
            .or_else(|| maybe_auto(repo, auto, &q, now));
        if let Some(a) = a {
            if q.work.is_none() {
                remove(&d, id);
            }
            return Ok(Waited::Answered(q, a));
        }
        if !q_path(&d, id).exists() {
            return refuse("ask.unknown", format!("{id} was dropped"));
        }
        if Instant::now() >= end {
            return Ok(Waited::NotYet(q));
        }
        std::thread::sleep(POLL);
    }
}

/// The unanswered questions of live (or UNKNOWN) askers, oldest first, each
/// with its asker's liveness. Dead askers' unanswered questions are removed;
/// due `auto_after` answers are written.
pub fn pending(repo: &Repo) -> Result<Vec<(Question, Liveness)>, Refusal> {
    let cfg = Config::of(repo)?;
    let d = dir(repo)?;
    let now = lease::now();
    let mut out = vec![];
    for (q, a) in all(repo)? {
        if a.is_some() {
            continue;
        }
        let live = asker_liveness(repo, &q, now);
        if live == Liveness::Dead {
            remove(&d, &q.id);
            continue;
        }
        if maybe_auto(repo, auto_for(repo, &cfg, &q), &q, now).is_some() {
            continue;
        }
        out.push((q, live));
    }
    Ok(out)
}

// ── the orchestrator ───────────────────────────────────────────────────────

fn orch_path(repo: &Repo) -> Result<PathBuf, Refusal> {
    Ok(dir(repo)?.join("orchestrator"))
}

/// Record `me` as the orchestrator (`war questions` does).
pub fn register(repo: &Repo, me: &Session) -> Result<(), Refusal> {
    let mut t = Table::new();
    session_table(me, &mut t);
    t.insert("at".into(), (lease::now() as i64).into());
    write_atomic(
        &orch_path(repo)?,
        &toml::to_string(&t).expect("a table serializes"),
    )
}

/// The orchestrator session, while it is alive (a shell's for
/// [`SHELL_LEASE_SECS`] after its last `war questions`).
pub fn orchestrator(repo: &Repo) -> Option<Session> {
    let text = std::fs::read_to_string(orch_path(repo).ok()?).ok()?;
    let t: Table = text.parse().ok()?;
    let s = session_of(&t)?;
    let at = u64::try_from(t.get("at")?.as_integer()?).ok()?;
    let live = if s.harness == "shell" {
        lease::now() < at + SHELL_LEASE_SECS
    } else {
        lease::session_liveness(&s, false) != Liveness::Dead
    };
    live.then_some(s)
}

/// Whether a native question from `me` goes to the store: capture is on, an
/// orchestrator is alive, and `me` is not it.
pub fn routes(repo: &Repo, me: &Session) -> bool {
    let on = Config::of(repo).is_ok_and(|c| !c.no_capture);
    on && orchestrator(repo).is_some_and(|o| !(o.harness == me.harness && o.id == me.id))
}

// ── replies ────────────────────────────────────────────────────────────────

fn short(id: &str) -> String {
    id.chars().take(8).collect()
}

fn ago(secs: u64) -> String {
    match secs {
        s if s < 60 => format!("{s}s"),
        s if s < 3600 => format!("{}m", s / 60),
        s => format!("{}h", s / 3600),
    }
}

/// The first line of `war questions`: who answers, and how.
pub fn mode_line(cfg: &Config) -> String {
    let mut l = if cfg.orchestrator {
        "mode orchestrator: war answer <id> <choice>; a \"for human\" question takes the \
         owner's choice only, with --owner"
            .to_owned()
    } else {
        "mode owner: the owner chooses; war answer <id> <choice>".to_owned()
    };
    if let Some(a) = cfg.auto_after {
        let _ = write!(
            l,
            "; after {} a \"for any\" question takes its recommended option",
            duration_text(a)
        );
    }
    l
}

/// One question as a block an orchestrator presents through its own question
/// tool: a line naming it, the question, numbered options. At most
/// [`OVERHEAD`] bytes beyond the question's own words.
pub fn block(q: &Question, live: Liveness, now: u64) -> String {
    let mut b = format!(
        "{} for {}, from {}:{}",
        q.id,
        if q.human { "human" } else { "any" },
        q.asker.harness,
        short(&q.asker.id)
    );
    if let Some(w) = &q.work {
        let _ = write!(b, " on {w}");
    }
    let _ = write!(b, ", {} ago", ago(now.saturating_sub(q.created)));
    if live == Liveness::Unknown {
        b.push_str(", asker liveness unknown");
    }
    b.push('\n');
    if !q.header.is_empty() {
        let _ = write!(b, "[{}] ", q.header);
    }
    let _ = writeln!(b, "{}", q.text);
    for (i, o) in q.options.iter().enumerate() {
        let _ = write!(b, "  {}. {}", i + 1, o.label);
        if q.recommended.as_deref() == Some(&o.label) {
            b.push_str(" (recommended)");
        }
        if !o.description.is_empty() {
            let _ = write!(b, ": {}", o.description);
        }
        b.push('\n');
    }
    b.push_str(if q.multi {
        "  (several: 1,3) or free text\n"
    } else {
        "  or free text\n"
    });
    b
}

/// `war questions`: the mode line, then one block per pending question.
/// Registers `me` as the orchestrator. With `wait`, blocks until one is
/// pending or the time passes.
pub fn questions(repo: &Repo, me: &Session, wait: Option<Duration>) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let cfg = Config::of(repo)?;
        register(repo, me)?;
        let end = wait.map(|w| Instant::now() + w);
        let list = loop {
            let list = pending(repo)?;
            match end {
                Some(e) if list.is_empty() && Instant::now() < e => {
                    std::thread::sleep(POLL * 5);
                    register(repo, me)?;
                }
                _ => break list,
            }
        };
        let mut out = mode_line(&cfg);
        out.push('\n');
        if list.is_empty() {
            out.push_str("no questions pending\n");
        }
        let now = lease::now();
        for (q, live) in &list {
            out.push_str(&block(q, *live, now));
        }
        Ok(Reply::ok(None, out))
    };
    run().unwrap_or_else(refused)
}

/// A choice as typed: an option's number (or several, `1,3`, for a
/// multi-select), its label in any case, or free text.
pub fn choice(q: &Question, typed: &str) -> String {
    let typed = typed.trim();
    let pick = |s: &str| -> Option<String> {
        let s = s.trim();
        if let Ok(n) = s.parse::<usize>() {
            return q.options.get(n.checked_sub(1)?).map(|o| o.label.clone());
        }
        q.options
            .iter()
            .find(|o| o.label.eq_ignore_ascii_case(s))
            .map(|o| o.label.clone())
    };
    if let Some(one) = pick(typed) {
        return one;
    }
    if q.multi && typed.contains(',') {
        let many: Option<Vec<String>> = typed.split(',').map(pick).collect();
        if let Some(m) = many {
            return m.join(", ");
        }
    }
    typed.to_owned()
}

/// `war answer <qid> <choice>`. Refused: an unknown or dropped question, one
/// already answered, an empty answer, and a `for = "human"` question in
/// orchestrator mode from an agent session that does not say the owner chose
/// (`--owner`). A plain shell is the owner.
pub fn answer(repo: &Repo, me: &Session, id: &str, typed: &str, owner: bool) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let cfg = Config::of(repo)?;
        let id = qid(id);
        let Some((q, a)) = read(repo, &id)? else {
            return refuse(
                "answer.unknown",
                format!("no question {id}: it was answered and delivered, dropped, or never asked"),
            );
        };
        if let Some(a) = a {
            return refuse(
                "answer.already",
                format!("{id} was answered: {} ({})", a.text, a.by.word()),
            );
        }
        if asker_liveness(repo, &q, lease::now()) == Liveness::Dead {
            remove(&dir(repo)?, &id);
            return refuse("answer.unknown", format!("{id}: its asker ended; dropped"));
        }
        let text = choice(&q, typed);
        if text.is_empty() {
            return refuse("answer.empty", "an answer needs a choice or text");
        }
        let agent = me.harness != "shell";
        let by = if cfg.orchestrator && agent && !owner {
            if q.human {
                return refuse(
                    "answer.needs-owner",
                    format!(
                        "{id} is for a human: only the owner's choice, given with --owner, \
                         is accepted"
                    ),
                );
            }
            By::Orchestrator
        } else {
            By::Owner
        };
        let a = Answer {
            text: text.clone(),
            by,
            at: lease::now(),
        };
        let path = a_path(&dir(repo)?, &id);
        let f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path);
        match f {
            Ok(_) => write_atomic(&path, &a.render())?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return refuse("answer.already", format!("{id} was answered meanwhile"));
            }
            Err(e) => return Err(io(&path, e)),
        }
        Ok(Reply::ok(
            None,
            format!("{id} answered: {}", cap(&text, 120)),
        ))
    };
    run().unwrap_or_else(refused)
}

fn cap(s: &str, n: usize) -> String {
    let s: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match s.char_indices().nth(n) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s,
    }
}

/// What the asker is told: the answer, or that none came yet, how much of
/// the wait it asked for is `left`, and what resumes it. One line, at most
/// 200 bytes beyond the answer.
pub fn waited_text(w: &Waited, via: Via, left: u64) -> String {
    match w {
        Waited::Answered(q, a) => {
            let how = match a.by {
                By::Owner => "from the owner".to_owned(),
                By::Orchestrator => "from the orchestrator".to_owned(),
                By::Auto => "automatic: the recommended option, unanswered in time".to_owned(),
            };
            format!("{} answer ({how}): {}\n", q.id, a.text)
        }
        Waited::NotYet(q) => {
            let id = &q.id;
            let mut t = format!("{id} no answer yet; it stays open. ");
            let mut wait = String::new();
            if left > 0 {
                wait = duration_text(left);
                let _ = write!(t, "{wait} of the wait left: ");
            }
            match via {
                Via::Shell => {
                    let _ = write!(t, "war ask --resume {id}");
                    if left > 0 {
                        let _ = write!(t, " --wait {wait}");
                    }
                }
                Via::Mcp => {
                    let _ = write!(t, "war_ask resume={id}");
                    if left > 0 {
                        let _ = write!(t, " wait={wait}");
                    }
                }
            }
            t.push('\n');
            t
        }
    }
}

/// How long a caller waits, and how it called.
pub struct Wait<'a> {
    /// Seconds asked for; None is as long as one call may ([`wait_secs`]).
    pub asked: Option<u64>,
    pub via: Via,
    /// The caller has left.
    pub stop: &'a dyn Fn() -> bool,
}

/// `war ask`: store a question and wait for its answer, or (`resume`) wait
/// again for one already asked. Exit 0 answered, 2 not yet.
pub fn ask(repo: &Repo, me: &Session, a: Option<&Ask>, resume: Option<&str>, how: &Wait) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let secs = wait_secs(repo, me, how.asked, how.via);
        let id = match (a, resume) {
            (_, Some(r)) => qid(r),
            (Some(a), None) => post(repo, me, a)?.id,
            (None, None) => return refuse("ask.empty", "a question, or one to resume"),
        };
        let w = wait_unless(repo, &id, Duration::from_secs(secs), how.stop)?;
        let left = how
            .asked
            .map_or(0, |a| a.min(MAX_WAIT_SECS).saturating_sub(secs));
        let text = waited_text(&w, how.via, left);
        Ok(match w {
            Waited::Answered(..) => Reply::ok(None, text),
            Waited::NotYet(_) => Reply::not(2, "ask.not-yet", None, text),
        })
    };
    run().unwrap_or_else(refused)
}

// ── decisions (§7.3 of the work document) ──────────────────────────────────

/// Append the answers given on work `id` to its document's body under
/// `Decisions:`, commit that one file, and forget the answers. Called by
/// `war done` before it evaluates. Nothing to fold: no change, no commit.
pub fn fold_decisions(repo: &Repo, id: &str, rel: &str) -> Result<(), Refusal> {
    let mut lines = vec![];
    let mut done_ids = vec![];
    for (q, a) in all(repo)? {
        let (Some(a), Some(w)) = (a, q.work.as_deref()) else {
            continue;
        };
        if w != id {
            continue;
        }
        let by = match a.by {
            By::Auto => "automatic".to_owned(),
            b => b.word().to_owned(),
        };
        lines.push(format!(
            "- {} {} ({by}, {})",
            cap(&q.text, 200),
            cap(&a.text, 200),
            q.id
        ));
        done_ids.push(q.id);
    }
    if lines.is_empty() || rel.is_empty() {
        return Ok(());
    }
    let path = repo.root.join(rel);
    let text = std::fs::read_to_string(&path).map_err(|e| io(&path, e))?;
    std::fs::write(&path, with_decisions(&text, &lines)).map_err(|e| io(&path, e))?;
    repo.git.commit_paths(&[rel], &format!("{id}: decisions"))?;
    let d = dir(repo)?;
    for q in done_ids {
        remove(&d, &q);
    }
    Ok(())
}

/// `text` with `lines` added under its `Decisions:` list (made at the end
/// when there is none).
pub fn with_decisions(text: &str, lines: &[String]) -> String {
    let all: Vec<&str> = text.lines().collect();
    if let Some(at) = all.iter().position(|l| l.trim() == "Decisions:") {
        let mut end = at + 1;
        while end < all.len() && all[end].starts_with("- ") {
            end += 1;
        }
        let mut out: Vec<String> = all[..end].iter().map(|s| (*s).to_owned()).collect();
        out.extend(lines.iter().cloned());
        out.extend(all[end..].iter().map(|s| (*s).to_owned()));
        let mut s = out.join("\n");
        s.push('\n');
        return s;
    }
    let mut s = text.trim_end_matches('\n').to_owned();
    s.push_str("\n\nDecisions:\n");
    for l in lines {
        s.push_str(l);
        s.push('\n');
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations_parse_and_refuse() {
        assert_eq!(parse_duration("90s"), Some(90));
        assert_eq!(parse_duration("10m"), Some(600));
        assert_eq!(parse_duration("2h"), Some(7200));
        assert_eq!(parse_duration("1d"), Some(86_400));
        assert_eq!(parse_duration("45"), Some(45));
        assert_eq!(parse_duration("0s"), None);
        assert_eq!(parse_duration("soon"), None);
        assert_eq!(parse_duration("5w"), None);
    }

    #[test]
    fn one_call_waits_as_long_as_asked_up_to_the_harness_limit() {
        let none = |_: &str| None;
        let limit = |h, via| call_limit(h, via, "", &none);
        // Nothing asked: close to the limit, never a fixed 50 s.
        assert_eq!(grant(None, limit("claude", Via::Mcp), Via::Mcp), 1790);
        assert_eq!(grant(None, limit("gemini", Via::Mcp), Via::Mcp), 590);
        assert_eq!(grant(None, limit("claude", Via::Shell), Via::Shell), 110);
        // Asked: that long, in one call, where the harness allows it.
        assert_eq!(grant(Some(1200), limit("claude", Via::Mcp), Via::Mcp), 1200);
        assert_eq!(grant(Some(1200), 120, Via::Shell), 1200);
        // Refused: more than the harness gives one MCP call, or a day.
        assert_eq!(grant(Some(1200), limit("gemini", Via::Mcp), Via::Mcp), 590);
        assert_eq!(grant(Some(u64::MAX), 120, Via::Shell), MAX_WAIT_SECS);
        // Codex: what its installed configuration gives, else its default.
        let codex = "[mcp_servers.openwarrant]\ntool_timeout_sec = 600\n";
        assert_eq!(call_limit("codex", Via::Mcp, codex, &none), 600);
        assert_eq!(limit("codex", Via::Mcp), 60);
        // The environment's own limits.
        let env = |k: &str| (k == "BASH_DEFAULT_TIMEOUT_MS").then(|| "300000".to_owned());
        assert_eq!(call_limit("claude", Via::Shell, "", &env), 300);
        let set = |k: &str| (k == LIMIT_VAR).then(|| "20m".to_owned());
        assert_eq!(call_limit("opencode", Via::Mcp, "", &set), 1200);
    }

    #[test]
    fn a_wait_cut_short_says_how_much_is_left() {
        let t = waited_text(&Waited::NotYet(q()), Via::Mcp, 610);
        assert!(
            t.contains("610s of the wait left: war_ask resume=q-7K3QX wait=610s"),
            "{t}"
        );
        assert!(t.len() <= 200 && t.lines().count() == 1);
        let t = waited_text(&Waited::NotYet(q()), Via::Shell, 0);
        assert!(t.ends_with("stays open. war ask --resume q-7K3QX\n"), "{t}");
    }

    fn q() -> Question {
        Question {
            id: "q-7K3QX".into(),
            asker: Session {
                harness: "claude",
                id: "f0d44aa1-dce9-4ac6".into(),
                pid: 1,
                start: 2,
                daemon: false,
            },
            work: Some("OW-7K3Q".into()),
            header: "Colour".into(),
            text: "Which colour should I use?".into(),
            options: vec![
                Opt {
                    label: "Red".into(),
                    description: "Warm".into(),
                },
                Opt {
                    label: "Green".into(),
                    description: "Calm".into(),
                },
            ],
            recommended: Some("Red".into()),
            multi: true,
            human: false,
            created: 100,
        }
    }

    #[test]
    fn a_question_round_trips_through_its_file() {
        let q = q();
        assert_eq!(Question::parse(&q.render()), Some(q));
        let a = Answer {
            text: "Red".into(),
            by: By::Auto,
            at: 5,
        };
        assert_eq!(Answer::parse(&a.render()), Some(a));
        assert_eq!(Question::parse("id = 3"), None);
    }

    #[test]
    fn choices_map_numbers_and_labels_and_keep_free_text() {
        let q = q();
        assert_eq!(choice(&q, "2"), "Green");
        assert_eq!(choice(&q, "red"), "Red");
        assert_eq!(choice(&q, "1,2"), "Red, Green");
        assert_eq!(choice(&q, "9"), "9");
        assert_eq!(choice(&q, "Blue, please"), "Blue, please");
    }

    #[test]
    fn a_block_stays_within_its_overhead_even_at_the_option_cap() {
        let mut q = q();
        q.options = (0..MAX_OPTIONS)
            .map(|i| Opt {
                label: format!("L{i}"),
                description: format!("D{i}"),
            })
            .collect();
        q.recommended = Some("L0".into());
        q.work = Some("OPEN-7K3QXYZ".into());
        let b = block(&q, Liveness::Unknown, 100_000);
        let words: usize = q.text.len()
            + q.header.len()
            + q.options
                .iter()
                .map(|o| o.label.len() + o.description.len())
                .sum::<usize>();
        assert!(b.len() - words <= OVERHEAD, "{} over: {b}", b.len() - words);
        let mut q9 = q.clone();
        q9.options.push(Opt::default());
        let b9 = block(&q9, Liveness::Unknown, 100_000);
        assert!(b9.len() > b.len(), "a ninth option costs bytes");
    }

    #[test]
    fn decisions_are_appended_under_one_heading() {
        let l = vec!["- Q? A (owner, q-1)".to_owned()];
        assert_eq!(
            with_decisions("Body.\n", &l),
            "Body.\n\nDecisions:\n- Q? A (owner, q-1)\n"
        );
        let twice = with_decisions(&with_decisions("Body.\n", &l), &l);
        assert_eq!(twice.matches("Decisions:").count(), 1);
        assert_eq!(twice.matches("- Q? A").count(), 2);
        let mid = with_decisions("A\nDecisions:\n- x\n\nZ\n", &l);
        assert_eq!(mid, "A\nDecisions:\n- x\n- Q? A (owner, q-1)\n\nZ\n");
    }

    #[test]
    fn the_mode_line_names_who_answers_and_never_the_words() {
        for cfg in [
            Config::default(),
            Config {
                orchestrator: true,
                auto_after: Some(600),
                no_capture: false,
            },
        ] {
            let l = mode_line(&cfg).to_ascii_lowercase();
            for w in ["sign", "authoriz", "role"] {
                assert!(!l.contains(w), "{w} in {l}");
            }
        }
        assert!(mode_line(&Config::default()).starts_with("mode owner"));
    }
}
