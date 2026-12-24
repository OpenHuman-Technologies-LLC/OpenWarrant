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
//! session, so the daemon's own session API is asked, over loopback only
//! ([`daemon_says`]): opencode's `GET /api/session/active` and
//! `/api/session/<id>`, Antigravity's `GetConversationMetadata`. Where no API
//! answers (Codex's app-server, a server on stdio, a missing token) liveness
//! is UNKNOWN, and UNKNOWN holds the work: live work is never stolen. A plain
//! shell gets a timed lease that each call renews by taking again. A removed
//! worktree ends its lease.
//!
//! Leases live under `<common git dir>/ow/leases/` and are never pushed. A
//! take holds an advisory lock on `<id>.lock` for its few milliseconds; the
//! kernel drops it if the process dies, so a crash leaves no stale lock.

use crate::git::Git;
use crate::{Refusal, refuse};
use std::fs::File;
use std::path::{Path, PathBuf};

/// How long a plain shell's lease lasts until it takes the work again.
pub const SHELL_LEASE_SECS: u64 = 30 * 60;

/// The harnesses a lease may name; `shell` is none of the others.
pub const HARNESSES: [&str; 6] = [
    "claude",
    "opencode",
    "codex",
    "gemini",
    "antigravity",
    "shell",
];

/// The variables that hint at a harness's session id.
fn hints(harness: &str) -> &'static [&'static str] {
    match harness {
        "claude" => &["CLAUDE_CODE_SESSION_ID"],
        "opencode" => &["OPENCODE_SESSION_ID"],
        "codex" => &["CODEX_THREAD_ID", "CODEX_SESSION_ID"],
        "gemini" => &["GEMINI_SESSION_ID"],
        "antigravity" => &["ANTIGRAVITY_CONVERSATION_ID"],
        _ => &["OPENWARRANT_SESSION_ID"],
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
pub fn harness_of(p: &Proc) -> Option<(&'static str, bool)> {
    let a0 = p.argv.first().map_or("", String::as_str);
    let a1 = p.argv.get(1).map_or("", |a| base(a));
    let is = |n: &str| {
        base(&p.comm) == n || base(a0) == n || (matches!(base(a0), "node" | "bun") && a1 == n)
    };
    let has = |w: &str| p.argv.iter().any(|a| a == w);
    let antigravity = a0.to_ascii_lowercase().contains("antigravity");
    Some(if is("claude") {
        ("claude", false)
    } else if is("codex") {
        ("codex", has("app-server") || has("exec-server"))
    } else if is("opencode") {
        ("opencode", has("serve"))
    } else if is("gemini") {
        ("gemini", false)
    } else if base(a0).starts_with("language_server") && antigravity {
        ("antigravity", true)
    } else if is("agy") {
        ("antigravity", false)
    } else {
        return None;
    })
}

/// The session a call belongs to (the lease key, §10.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// One of [`HARNESSES`].
    pub harness: &'static str,
    pub id: String,
    /// The nearest harness process; 0 for a shell.
    pub pid: u32,
    pub start: u64,
    pub daemon: bool,
}

/// Set by `war run` for the session it starts: every call under it is that
/// run, whatever harness runs it, so the run holds the document it took.
pub const RUN: &str = "OPENWARRANT_RUN";

/// The session of the calling process.
pub fn detect() -> Session {
    if let Some(id) = std::env::var(RUN).ok().filter(|v| !v.is_empty()) {
        return Session {
            harness: "shell",
            id,
            pid: 0,
            start: 0,
            daemon: false,
        };
    }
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
        let id = hints(harness)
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
    let id = env(hints("shell")[0])
        .or_else(|| {
            let sid = stat_fields(std::process::id())?.get(3)?.parse::<u32>().ok();
            sid.filter(|s| *s > 0).map(|s| format!("sid-{s}"))
        })
        .unwrap_or_else(|| "sid-UNKNOWN".into());
    Session {
        harness: "shell",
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

/// A held lease: the session that took the work, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lease {
    pub session: Session,
    pub worktree: PathBuf,
    /// Unix seconds; a shell's lease ends here. 0 for a harness lease.
    pub expires: u64,
}

impl Lease {
    fn of(session: &Session, worktree: &Path, now: u64) -> Lease {
        let shell = session.harness == "shell";
        Lease {
            session: session.clone(),
            worktree: worktree.to_path_buf(),
            expires: if shell { now + SHELL_LEASE_SECS } else { 0 },
        }
    }
    fn render(&self) -> String {
        let s = &self.session;
        format!(
            "harness={}\nsession={}\npid={}\nstart={}\ndaemon={}\nworktree={}\nexpires={}\n",
            s.harness,
            s.id,
            s.pid,
            s.start,
            s.daemon,
            self.worktree.display(),
            self.expires
        )
    }
    fn parse(text: &str) -> Option<Lease> {
        let get = |k: &str| {
            text.lines()
                .find_map(|l| l.strip_prefix(k)?.strip_prefix('='))
        };
        let session = Session {
            harness: HARNESSES.into_iter().find(|h| Some(*h) == get("harness"))?,
            id: get("session")?.into(),
            pid: get("pid")?.parse().ok()?,
            start: get("start")?.parse().ok()?,
            daemon: get("daemon")? == "true",
        };
        Some(Lease {
            session,
            worktree: get("worktree")?.into(),
            expires: get("expires")?.parse().ok()?,
        })
    }
    fn is(&self, me: &Session) -> bool {
        self.session.harness == me.harness && self.session.id == me.id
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
/// otherwise the process must exist with its start time. Under a daemon its
/// session API decides: a session it no longer has is dead; one it runs is
/// live; one it has but is not running (an idle opencode session) and one it
/// does not answer for are UNKNOWN. UNKNOWN holds the work, so nothing live
/// is stolen; the cost is that a dead session under a silent daemon holds
/// its work until its worktree is removed.
pub fn liveness(lease: &Lease, now: u64) -> Liveness {
    let s = &lease.session;
    if !lease.worktree.exists() || (s.harness == "shell" && now >= lease.expires) {
        Liveness::Dead
    } else if s.harness == "shell" {
        Liveness::Live
    } else {
        session_liveness(s, false)
    }
}

/// Whether a harness session is alive: its nearest harness process exists
/// with its start time, and under a daemon the daemon's session API says so.
/// `running`: only a session the daemon is running now counts (a question's
/// asker, whose tool call ended when its session went idle); otherwise an
/// idle session it still has is UNKNOWN (a lease's holder). A daemon that
/// is gone ended a question's tool call, but a lease's session may go on
/// under a restarted daemon (opencode's service mode): UNKNOWN. A shell
/// session has no process to ask: UNKNOWN; its callers time it.
pub fn session_liveness(s: &Session, running: bool) -> Liveness {
    if s.harness == "shell" {
        return Liveness::Unknown;
    }
    if proc_start(s.pid) != Some(s.start) {
        return if s.daemon && !running {
            Liveness::Unknown
        } else {
            Liveness::Dead
        };
    }
    if !s.daemon {
        return Liveness::Live;
    }
    match daemon_says(s) {
        DaemonSays::Running => Liveness::Live,
        DaemonSays::Gone => Liveness::Dead,
        DaemonSays::Idle if running => Liveness::Dead,
        DaemonSays::Idle | DaemonSays::NoAnswer => Liveness::Unknown,
    }
}

// ── daemon session APIs (#515) ─────────────────────────────────────────────

/// What a shared daemon's own API says about one of its sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonSays {
    /// Running a turn now.
    Running,
    /// Known to the daemon, not running.
    Idle,
    /// Not known to the daemon.
    Gone,
    /// No API answered: none is known for this daemon, it listens on no
    /// loopback port, or it refused (a password, a missing token).
    NoAnswer,
}

/// Ask the daemon process `s.pid` about session `s.id`, on the loopback
/// ports that process itself listens on (from `/proc`), never elsewhere.
/// opencode (2.2.7, from its route table): `GET /api/session/active` is
/// `{"data": {<id>: …}}` with "sessions absent from the result are
/// inactive", and `GET /api/session/<id>` is 404 for a session it does not
/// have. Antigravity: `POST /product.v1.ConversationService/
/// GetConversationMetadata`, which needs `ANTIGRAVITY_LS_ADDRESS` and
/// `ANTIGRAVITY_CSRF_TOKEN` in this process's environment (the token is
/// never written down); a conversation it has counts as running, since the
/// metadata names no running state. Codex's app-server: no API is known.
pub fn daemon_says(s: &Session) -> DaemonSays {
    let ports = listen_ports(s.pid);
    match s.harness {
        "opencode" => ports
            .iter()
            .find_map(|p| opencode_says(*p, &s.id))
            .unwrap_or(DaemonSays::NoAnswer),
        "antigravity" => antigravity_says(&ports, &s.id).unwrap_or(DaemonSays::NoAnswer),
        _ => DaemonSays::NoAnswer,
    }
}

fn opencode_says(port: u16, id: &str) -> Option<DaemonSays> {
    let (code, body) = http(port, "GET", "/api/session/active", &[], None)?;
    if code != 200 {
        return None;
    }
    let v: serde_json::Value = serde_json::from_str(&body).ok()?;
    let active = v.get("data").unwrap_or(&v).as_object()?;
    if active.contains_key(id) {
        return Some(DaemonSays::Running);
    }
    let path = format!("/api/session/{}", percent(id));
    match http(port, "GET", &path, &[], None)?.0 {
        200 => Some(DaemonSays::Idle),
        404 => Some(DaemonSays::Gone),
        _ => None,
    }
}

fn antigravity_says(ports: &[u16], id: &str) -> Option<DaemonSays> {
    let addr = std::env::var("ANTIGRAVITY_LS_ADDRESS").ok()?;
    let token = std::env::var("ANTIGRAVITY_CSRF_TOKEN").ok()?;
    let addr = addr.trim_start_matches("http://");
    let (host, port) = addr.rsplit_once(':')?;
    let port: u16 = port.trim_end_matches('/').parse().ok()?;
    if !matches!(host, "127.0.0.1" | "localhost" | "[::1]") || !ports.contains(&port) {
        return None;
    }
    let body = serde_json::json!({ "conversationId": id }).to_string();
    let headers = [
        ("Content-Type", "application/json"),
        ("Connect-Protocol-Version", "1"),
        ("x-antigravity-csrf-token", token.as_str()),
    ];
    let path = "/product.v1.ConversationService/GetConversationMetadata";
    let (code, body) = http(port, "POST", path, &headers, Some(&body))?;
    match code {
        200 => Some(DaemonSays::Running),
        404 => Some(DaemonSays::Gone),
        _ if body.contains("\"not_found\"") => Some(DaemonSays::Gone),
        _ => None,
    }
}

fn percent(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// The TCP ports process `pid` listens on that loopback reaches: its socket
/// inodes (`/proc/<pid>/fd`) matched against the LISTEN rows of
/// `/proc/<pid>/net/tcp{,6}` bound to loopback or to any address.
pub fn listen_ports(pid: u32) -> Vec<u16> {
    let Ok(fds) = std::fs::read_dir(format!("/proc/{pid}/fd")) else {
        return vec![];
    };
    let inodes: std::collections::HashSet<String> = fds
        .flatten()
        .filter_map(|e| {
            let t = std::fs::read_link(e.path()).ok()?;
            let t = t.to_str()?;
            Some(t.strip_prefix("socket:[")?.strip_suffix(']')?.to_owned())
        })
        .collect();
    let mut ports = vec![];
    for table in ["tcp", "tcp6"] {
        let text = std::fs::read_to_string(format!("/proc/{pid}/net/{table}")).unwrap_or_default();
        for row in text.lines().skip(1) {
            let f: Vec<&str> = row.split_whitespace().collect();
            let (Some(local), Some(st), Some(inode)) = (f.get(1), f.get(3), f.get(9)) else {
                continue;
            };
            let Some((ip, port)) = local.split_once(':') else {
                continue;
            };
            let loopback = match ip.len() {
                8 => ip.ends_with("7F") || ip == "00000000",
                _ => {
                    ip == "00000000000000000000000001000000"
                        || ip.chars().all(|c| c == '0')
                        || ip.starts_with("0000000000000000FFFF0000") && ip.ends_with("7F")
                }
            };
            if *st == "0A"
                && loopback
                && inodes.contains(*inode)
                && let Ok(p) = u16::from_str_radix(port, 16)
            {
                ports.push(p);
            }
        }
    }
    ports.sort_unstable();
    ports.dedup();
    ports
}

/// One HTTP/1.1 request to `127.0.0.1:<port>`: its status and body, or None
/// when nothing answered within a second. Loopback only, by construction.
fn http(
    port: u16,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> Option<(u16, String)> {
    use std::io::{Read, Write};
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let t = std::time::Duration::from_millis(1000);
    let mut c = std::net::TcpStream::connect_timeout(&addr, t).ok()?;
    c.set_read_timeout(Some(t)).ok()?;
    c.set_write_timeout(Some(t)).ok()?;
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nAccept: application/json\r\nConnection: close\r\n"
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    let body = body.unwrap_or("");
    req.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    c.write_all(req.as_bytes()).ok()?;
    let mut raw = Vec::new();
    let _ = c.take(1 << 20).read_to_end(&mut raw);
    let text = String::from_utf8_lossy(&raw);
    let (head, rest) = text.split_once("\r\n\r\n")?;
    let code = head.split_whitespace().nth(1)?.parse().ok()?;
    let chunked = head
        .lines()
        .any(|l| l.to_ascii_lowercase().starts_with("transfer-encoding:") && l.contains("chunked"));
    Some((
        code,
        if chunked {
            dechunk(rest)
        } else {
            rest.to_owned()
        },
    ))
}

fn dechunk(mut s: &str) -> String {
    let mut out = String::new();
    while let Some((size, rest)) = s.split_once("\r\n") {
        let n = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16).unwrap_or(0);
        if n == 0 || rest.len() < n {
            break;
        }
        out.push_str(&rest[..n]);
        s = rest[n..].strip_prefix("\r\n").unwrap_or(&rest[n..]);
    }
    out
}

fn lease_path(git: &Git, id: &str) -> Result<PathBuf, Refusal> {
    Ok(git.local_dir("leases")?.join(id))
}

/// The lease on `id` and its liveness, if any. A lease file that does not
/// parse is refused (`lease.unreadable`): it is never taken over.
pub fn lease(git: &Git, id: &str) -> Result<Option<(Lease, Liveness)>, Refusal> {
    let Ok(text) = std::fs::read_to_string(lease_path(git, id)?) else {
        return Ok(None);
    };
    match Lease::parse(&text) {
        Some(l) => {
            let live = liveness(&l, now());
            Ok(Some((l.clone(), run_lives(git, id, &l, live))))
        }
        None => refuse(
            "lease.unreadable",
            format!("the lease on {id} does not parse"),
        ),
    }
}

/// A run's lease ([`crate::run`]) lasts as long as the run's job is alive,
/// whatever time has passed since the shell lease last renewed: the run has
/// no time limit this tool picked, so none may end its hold. A job that is
/// gone leaves the shell's own expiry to end it. `live` otherwise.
fn run_lives(git: &Git, id: &str, lease: &Lease, live: Liveness) -> Liveness {
    let is_run =
        lease.session.harness == "shell" && lease.session.id.strip_prefix("run-") == Some(id);
    if live == Liveness::Dead
        && is_run
        && lease.worktree.exists()
        && crate::job::live(git, &[id, "run"]).is_some()
    {
        Liveness::Live
    } else {
        live
    }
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
            Some((l, _)) if l.is(me) => Took::Already,
            Some((l, Liveness::Dead)) => Took::Ended(Some(l)),
            None => Took::Ended(None),
            Some((l, live)) => {
                let who = format!("{} session {}", l.session.harness, l.session.id);
                let mut r = Refusal::new("take.held", format!("{id} is held by {who} ({live:?})"));
                r.other = Some(id.to_owned());
                return Err(r);
            }
        }
    };
    write_lease(git, id, &Lease::of(me, worktree, now()))?;
    Ok(took)
}

/// The ids whose live lease `me` holds, sorted: what `war done` with no id
/// finishes.
pub fn held_by(git: &Git, me: &Session) -> Result<Vec<String>, Refusal> {
    live_where(git, |l| l.is(me))
}

/// The ids whose live lease places their work in `place`, sorted.
pub fn held_in(git: &Git, place: &Path) -> Result<Vec<String>, Refusal> {
    live_where(git, |l| l.worktree == place)
}

fn live_where(git: &Git, keep: impl Fn(&Lease) -> bool) -> Result<Vec<String>, Refusal> {
    let mut ids = Vec::new();
    for e in std::fs::read_dir(git.local_dir("leases")?)
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.contains('.') {
            continue;
        }
        if let Ok(Some((l, live))) = lease(git, &name)
            && keep(&l)
            && live != Liveness::Dead
        {
            ids.push(name);
        }
    }
    ids.sort();
    Ok(ids)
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
