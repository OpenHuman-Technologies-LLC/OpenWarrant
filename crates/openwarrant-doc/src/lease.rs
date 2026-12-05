// SPDX-License-Identifier: Apache-2.0
//! Taking work (§7.2) and leases (§10.1).
//!
//! A session is (harness, session id) plus the PID and start time of the
//! nearest harness process, found by walking `/proc` parents. Environment
//! variables are hints only: they leak across nested harnesses (#515 spike),
//! so a hint is used only when it is set and differs from the value in the
//! harness process's own environment (a harness sets its id for children).
//!
//! A lease is live exactly while its session is: the process exists with the
//! recorded start time. Under a shared daemon (opencode's server, Antigravity's
//! language server, Codex's app-server) the process says nothing about one
//! session, so liveness is UNKNOWN until #515's session-API hook lands, and
//! UNKNOWN holds the work: live work is never stolen. A plain shell gets a
//! timed lease that each call renews. A removed worktree ends its lease.
//!
//! Leases live under `<common git dir>/ow/leases/` and are never pushed. A
//! take holds an advisory lock on `<id>.lock` for its few milliseconds; the
//! kernel drops it if the process dies, so a crash leaves no stale lock.

use crate::git::Git;
use crate::{Refusal, refuse};
use std::fs::File;
use std::path::{Path, PathBuf};

/// How long a plain shell's lease lasts without a renewing call.
pub const SHELL_LEASE_SECS: u64 = 30 * 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harness {
    Claude,
    Opencode,
    Codex,
    Gemini,
    Antigravity,
    Shell,
}

impl Harness {
    pub fn name(self) -> &'static str {
        match self {
            Harness::Claude => "claude",
            Harness::Opencode => "opencode",
            Harness::Codex => "codex",
            Harness::Gemini => "gemini",
            Harness::Antigravity => "antigravity",
            Harness::Shell => "shell",
        }
    }
    fn session_vars(self) -> &'static [&'static str] {
        match self {
            Harness::Claude => &["CLAUDE_CODE_SESSION_ID"],
            Harness::Opencode => &["OPENCODE_SESSION_ID"],
            Harness::Codex => &["CODEX_THREAD_ID", "CODEX_SESSION_ID"],
            Harness::Gemini => &["GEMINI_SESSION_ID"],
            Harness::Antigravity => &["ANTIGRAVITY_CONVERSATION_ID"],
            Harness::Shell => &["OPENWARRANT_SESSION_ID"],
        }
    }
}

/// One process as `/proc` shows it.
#[derive(Debug, Clone, Default)]
pub struct Proc {
    pub pid: u32,
    pub ppid: u32,
    /// Field 22 of `/proc/<pid>/stat`, clock ticks since boot.
    pub start: u64,
    pub comm: String,
    pub argv: Vec<String>,
    pub environ: Vec<String>,
}

/// A program's base name, without `.exe` (opencode's server runs as
/// `opencode.exe` on Linux, seen live).
fn base(s: &str) -> &str {
    let b = s.rsplit('/').next().unwrap_or(s);
    b.strip_suffix(".exe").unwrap_or(b)
}

/// The harness a process is, and whether it is a shared daemon serving many
/// sessions. Patterns are from the #515 spike's process chains.
pub fn harness_of(p: &Proc) -> Option<(Harness, bool)> {
    let a0 = p.argv.first().map_or("", |a| base(a));
    let a1 = p.argv.get(1).map_or("", |a| base(a));
    let has = |w: &str| p.argv.iter().any(|a| a == w);
    let comm = base(&p.comm);
    if comm == "claude" || a0 == "claude" {
        return Some((Harness::Claude, false));
    }
    if comm == "codex" || a0 == "codex" {
        return Some((Harness::Codex, has("app-server") || has("exec-server")));
    }
    if comm == "opencode" || a0 == "opencode" || a1 == "opencode" {
        return Some((Harness::Opencode, has("serve")));
    }
    if comm == "gemini" || a0 == "gemini" || (a0 == "node" && a1 == "gemini") {
        return Some((Harness::Gemini, false));
    }
    let antigravity = p
        .argv
        .first()
        .is_some_and(|a| a.to_ascii_lowercase().contains("antigravity"));
    if a0.starts_with("language_server") && antigravity {
        return Some((Harness::Antigravity, true));
    }
    if a0 == "agy" {
        return Some((Harness::Antigravity, false));
    }
    None
}

/// The session a call belongs to (the lease key, §10.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    pub harness: Harness,
    pub id: String,
    /// The nearest harness process; 0 for a shell.
    pub pid: u32,
    pub start: u64,
    pub daemon: bool,
}

/// The session of the calling process.
pub fn detect() -> Session {
    let mut chain = Vec::new();
    let mut pid = read_proc(std::process::id()).map_or(0, |p| p.ppid);
    while pid > 1 && chain.len() < 64 {
        let Some(p) = read_proc(pid) else { break };
        pid = p.ppid;
        let found = harness_of(&p).is_some();
        chain.push(p);
        if found {
            break;
        }
    }
    session_from(&chain, &|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
}

/// [`detect`] over a given process chain (nearest first) and environment.
pub fn session_from(chain: &[Proc], env: &dyn Fn(&str) -> Option<String>) -> Session {
    for p in chain {
        let Some((harness, daemon)) = harness_of(p) else {
            continue;
        };
        let own = |k: &str| {
            let pre = format!("{k}=");
            p.environ
                .iter()
                .find_map(|e| e.strip_prefix(&pre).map(str::to_owned))
        };
        let id = harness
            .session_vars()
            .iter()
            .find_map(|k| env(k).filter(|v| own(k).as_ref() != Some(v)))
            .unwrap_or_else(|| format!("pid-{}-{}", p.pid, p.start));
        return Session {
            harness,
            id,
            pid: p.pid,
            start: p.start,
            daemon,
        };
    }
    let id = env("OPENWARRANT_SESSION_ID")
        .or_else(|| kernel_session().map(|s| format!("sid-{s}")))
        .unwrap_or_else(|| "sid-UNKNOWN".into());
    Session {
        harness: Harness::Shell,
        id,
        pid: 0,
        start: 0,
        daemon: false,
    }
}

/// `pid (comm) state ppid pgrp session … starttime(22) …`; fields count from
/// the last `)`, since `comm` may hold spaces and parentheses.
fn stat_fields(pid: u32) -> Option<Vec<String>> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let rest = &stat[stat.rfind(')')? + 1..];
    Some(rest.split_whitespace().map(str::to_owned).collect())
}

/// A process's start time, or None when it does not exist.
pub fn proc_start(pid: u32) -> Option<u64> {
    stat_fields(pid)?.get(19)?.parse().ok()
}

fn kernel_session() -> Option<u32> {
    stat_fields(std::process::id())?
        .get(3)?
        .parse()
        .ok()
        .filter(|s| *s > 0)
}

/// One process from `/proc`, or None when it does not exist.
pub fn read_proc(pid: u32) -> Option<Proc> {
    let f = stat_fields(pid)?;
    let nul = |name: &str| -> Vec<String> {
        std::fs::read(format!("/proc/{pid}/{name}"))
            .map(|b| {
                b.split(|c| *c == 0)
                    .filter(|s| !s.is_empty())
                    .map(|s| String::from_utf8_lossy(s).into_owned())
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(Proc {
        pid,
        ppid: f.get(1)?.parse().ok()?,
        start: f.get(19)?.parse().ok()?,
        comm: std::fs::read_to_string(format!("/proc/{pid}/comm"))
            .unwrap_or_default()
            .trim_end()
            .to_owned(),
        argv: nul("cmdline"),
        environ: nul("environ"),
    })
}

/// A held lease: who took the work, where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub harness: String,
    pub session: String,
    pub pid: u32,
    pub start: u64,
    pub daemon: bool,
    pub worktree: PathBuf,
    /// Unix seconds; a shell's lease ends here. 0 for a harness lease.
    pub expires: u64,
}

impl Lease {
    fn render(&self) -> String {
        format!(
            "harness={}\nsession={}\npid={}\nstart={}\ndaemon={}\nworktree={}\nexpires={}\n",
            self.harness,
            self.session,
            self.pid,
            self.start,
            self.daemon,
            self.worktree.display(),
            self.expires
        )
    }
    fn parse(text: &str) -> Option<Lease> {
        let get = |k: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
        };
        Some(Lease {
            harness: get("harness")?.into(),
            session: get("session")?.into(),
            pid: get("pid")?.parse().ok()?,
            start: get("start")?.parse().ok()?,
            daemon: get("daemon")? == "true",
            worktree: get("worktree")?.into(),
            expires: get("expires")?.parse().ok()?,
        })
    }
    fn is(&self, s: &Session) -> bool {
        self.harness == s.harness.name() && self.session == s.id
    }
    fn of(s: &Session, worktree: &Path, now: u64) -> Lease {
        Lease {
            harness: s.harness.name().into(),
            session: s.id.clone(),
            pid: s.pid,
            start: s.start,
            daemon: s.daemon,
            worktree: worktree.to_path_buf(),
            expires: if s.harness == Harness::Shell {
                now + SHELL_LEASE_SECS
            } else {
                0
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Liveness {
    Live,
    Dead,
    /// Not knowable here; holds the work.
    Unknown,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// §10.1. A removed worktree ends a lease; a shell lease ends at `expires`;
/// a daemon's is UNKNOWN; otherwise the process must exist with its start time.
pub fn liveness(lease: &Lease, now: u64) -> Liveness {
    if !lease.worktree.exists() {
        return Liveness::Dead;
    }
    if lease.harness == Harness::Shell.name() {
        return if now < lease.expires {
            Liveness::Live
        } else {
            Liveness::Dead
        };
    }
    if lease.daemon {
        return daemon_liveness(lease);
    }
    match proc_start(lease.pid) {
        Some(s) if s == lease.start => Liveness::Live,
        _ => Liveness::Dead,
    }
}

/// UNKNOWN until #515's stage asks the daemon's session API (opencode's
/// server, Antigravity's language server, Codex's app-server) whether this
/// session is live. UNKNOWN holds the work, so nothing live is stolen; the
/// cost is that a dead session under a daemon holds its work until its
/// worktree is removed.
fn daemon_liveness(_lease: &Lease) -> Liveness {
    Liveness::Unknown
}

fn lease_path(git: &Git, id: &str) -> Result<PathBuf, Refusal> {
    Ok(git.local_dir("leases")?.join(id))
}

/// The lease on `id`, if any. An unreadable lease file is UNKNOWN.
pub fn lease(git: &Git, id: &str) -> Result<Option<(Option<Lease>, Liveness)>, Refusal> {
    let Ok(text) = std::fs::read_to_string(lease_path(git, id)?) else {
        return Ok(None);
    };
    Ok(Some(match Lease::parse(&text) {
        Some(l) => {
            let live = liveness(&l, now());
            (Some(l), live)
        }
        None => (None, Liveness::Unknown),
    }))
}

/// Whether a session holds `id` now (the `taken` state, §7.1).
pub fn held(git: &Git, id: &str) -> Result<bool, Refusal> {
    Ok(lease(git, id)?.is_some_and(|(_, l)| l != Liveness::Dead))
}

fn locked(git: &Git, id: &str) -> Result<File, Refusal> {
    let path = git.local_dir("leases")?.join(format!("{id}.lock"));
    let io = |e: std::io::Error| Refusal::new("lease.io", format!("{}: {e}", path.display()));
    let f = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(io)?;
    f.lock().map_err(io)?;
    Ok(f)
}

fn write_lease(git: &Git, id: &str, lease: &Lease) -> Result<(), Refusal> {
    let path = lease_path(git, id)?;
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, lease.render())
        .and_then(|()| std::fs::rename(&tmp, &path))
        .map_err(|e| Refusal::new("lease.io", format!("{}: {e}", path.display())))
}

/// How a take succeeded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Took {
    /// `work/<id>` was created at `base`.
    New,
    /// The branch existed and its lease had ended; this session holds it now.
    Ended(Option<Lease>),
    /// This session already held it; the lease is renewed.
    Already,
}

/// Take `id` for `me` (§7.2): create `refs/heads/work/<id>` at `base` with a
/// zero old value, or take over a branch whose lease has ended. Refused while
/// another session's lease is live or UNKNOWN (`take.held`), and when the
/// branch appeared first (`take.lost`).
pub fn take(
    git: &Git,
    id: &str,
    base: &str,
    me: &Session,
    worktree: &Path,
) -> Result<Took, Refusal> {
    let _lock = locked(git, id)?;
    let branch = format!("refs/heads/work/{id}");
    let took = if git.resolve(&branch)?.is_none() {
        if !git.swap(&branch, base, None)? {
            return refuse(
                "take.lost",
                format!("work/{id} was created by another taker"),
            );
        }
        Took::New
    } else {
        match lease(git, id)? {
            Some((Some(l), _)) if l.is(me) => Took::Already,
            Some((l, Liveness::Dead)) => Took::Ended(l),
            None => Took::Ended(None),
            Some((l, live)) => {
                let who = l.map_or("an unreadable lease".into(), |l| {
                    format!("{} session {}", l.harness, l.session)
                });
                let mut r = Refusal::new("take.held", format!("{id} is held by {who} ({live:?})"));
                r.other = Some(id.to_owned());
                return Err(r);
            }
        }
    };
    write_lease(git, id, &Lease::of(me, worktree, now()))?;
    Ok(took)
}

/// Renew `me`'s lease on `id` (each call of a shell session). False when
/// `me` does not hold it.
pub fn renew(git: &Git, id: &str, me: &Session) -> Result<bool, Refusal> {
    let _lock = locked(git, id)?;
    match lease(git, id)? {
        Some((Some(l), _)) if l.is(me) => {
            write_lease(git, id, &Lease::of(me, &l.worktree, now()))?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// End the lease on `id` (the work closed). Nothing reads it afterwards.
pub fn release(git: &Git, id: &str) -> Result<(), Refusal> {
    let _lock = locked(git, id)?;
    match std::fs::remove_file(lease_path(git, id)?) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            refuse("lease.io", format!("{id}: {e}"))
        }
        _ => Ok(()),
    }
}
