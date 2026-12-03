// SPDX-License-Identifier: Apache-2.0
//! What this agent session was already given (#477): a repeat `war start`,
//! `war context` or `war status` by the same session in the same checkout
//! prints `unchanged (<digest8>)` for each part it delivered and that has not
//! changed, and only what changed. `--full` reprints.
//!
//! The record is keyed by the harness session id (`CLAUDE_CODE_SESSION_ID`,
//! `OPENCODE_SESSION_ID`, ...: [`crate::session_usage::Harness`]) and the
//! checkout, and holds only digests. It lives under
//! `<git common dir>/openwarrant/seen/`, so it is never tracked. With no
//! session id there is no record and nothing is ever elided: a fresh context
//! must never be told "unchanged".

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use camino::{Utf8Path, Utf8PathBuf};

static FULL: AtomicBool = AtomicBool::new(false);

/// `--full`: print everything, as a first call would.
pub fn set_full(full: bool) {
    FULL.store(full, Ordering::Relaxed);
}

/// The first eight hex digits of the digest of `text`.
#[must_use]
pub fn digest8(text: &str) -> String {
    openwarrant_compiler::sha256_hex(text.as_bytes())[..8].to_owned()
}

/// What a session was last given under one key: its digest, and its text
/// while that is small enough to say what changed from it.
#[derive(Default, serde::Serialize, serde::Deserialize)]
struct Entry {
    d: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    t: Option<String>,
}

/// The most text kept per key to diff against.
const KEPT: usize = 16 * 1024;

/// What changed from `old` to `new`, as the lines that went (`- `) and the
/// lines that came (`+ `), in the order of the text they are in. `None` when
/// the same lines only moved.
fn changes(old: &str, new: &str) -> Option<String> {
    let mut count: BTreeMap<&str, i64> = BTreeMap::new();
    for l in old.lines() {
        *count.entry(l).or_default() += 1;
    }
    for l in new.lines() {
        *count.entry(l).or_default() -= 1;
    }
    let mut out = String::new();
    let mut gone = count.clone();
    for l in old.lines() {
        if let Some(n) = gone.get_mut(l)
            && *n > 0
        {
            *n -= 1;
            out.push_str(&format!("- {l}\n"));
        }
    }
    let mut came = count;
    for l in new.lines() {
        if let Some(n) = came.get_mut(l)
            && *n < 0
        {
            *n += 1;
            out.push_str(&format!("+ {l}\n"));
        }
    }
    (!out.is_empty()).then(|| out.trim_end().to_owned())
}

/// Where this session's record in the checkout at `root` lives: `None` with
/// no session id, outside a git checkout, or in a hosted run.
fn record_path(root: &Utf8Path) -> Option<Utf8PathBuf> {
    if crate::vfs::is_hosted() {
        return None;
    }
    let session = crate::session_usage::Harness::from_env()?.digest();
    let layout = crate::ticket::claim::git_layout(root)?;
    let name =
        openwarrant_compiler::sha256_hex(format!("{session}\n{}", layout.toplevel).as_bytes());
    Some(
        layout
            .common_dir
            .join("openwarrant")
            .join("seen")
            .join(format!("{}.json", &name[..32])),
    )
}

/// `war admin seen --reset`: drop this session's record, so its next call is
/// full (the harness compacted its context). Silent when there is none.
pub fn reset(root: &Utf8Path) {
    if let Some(path) = record_path(root) {
        let _ = std::fs::remove_file(path);
    }
}

/// Records untouched for this long are of sessions that are over.
const STALE_DAYS: u64 = 7;

/// The records under the checkout's git common dir untouched for more than
/// [`STALE_DAYS`]; removed when `apply`. Returns how many.
pub fn prune(root: &Utf8Path, apply: bool) -> usize {
    let Some(layout) = crate::ticket::claim::git_layout(root) else {
        return 0;
    };
    let Ok(dir) = std::fs::read_dir(layout.common_dir.join("openwarrant").join("seen")) else {
        return 0;
    };
    let limit = std::time::Duration::from_secs(STALE_DAYS * 24 * 3600);
    let mut n = 0;
    for e in dir.flatten() {
        let old = e
            .metadata()
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|age| age > limit);
        if old && e.path().extension().is_some_and(|x| x == "json") {
            if apply && std::fs::remove_file(e.path()).is_err() {
                continue;
            }
            n += 1;
        }
    }
    n
}

/// Digests by part key, for one session in one checkout.
pub struct Seen {
    path: Utf8PathBuf,
    digests: BTreeMap<String, Entry>,
    dirty: bool,
    /// The first elided part says how to get it back; the rest need not.
    hinted: bool,
}

impl Seen {
    /// The record of this session in the checkout at `root`: `None` with no
    /// session id (never a delta), outside a git checkout, or in a hosted run.
    #[must_use]
    pub fn open(root: &Utf8Path) -> Option<Self> {
        let path = record_path(root)?;
        let digests = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Some(Self {
            path,
            digests,
            dirty: false,
            hinted: false,
        })
    }

    /// What to print for `text` under `key`: the line `<label>: unchanged
    /// (<digest8>)` when this session already holds exactly it, else `text`
    /// itself. Either way it is now held.
    pub fn deliver(&mut self, key: &str, label: &str, text: &str) -> String {
        let digest = digest8(text);
        let full = FULL.load(Ordering::Relaxed);
        let mut shown = text.to_owned();
        match self.digests.get(key) {
            Some(was) if was.d == digest && !full => {
                let hint = if self.hinted { "" } else { "; --full reprints" };
                self.hinted = true;
                return format!("{label}: unchanged ({digest}){hint}");
            }
            // What went and what came, when that is the smaller answer.
            Some(was) if !full => {
                if let Some(diff) = was.t.as_deref().and_then(|old| changes(old, text))
                    && diff.len() * 2 < text.len()
                {
                    shown = format!("{label}: changed ({} -> {digest})\n{diff}", was.d);
                }
            }
            _ => {}
        }
        let kept = (text.len() <= KEPT).then(|| text.to_owned());
        if self
            .digests
            .get(key)
            .is_none_or(|was| was.d != digest || was.t != kept)
        {
            self.digests
                .insert(key.to_owned(), Entry { d: digest, t: kept });
            self.dirty = true;
        }
        shown
    }

    /// Keep what was delivered. A failed write only costs a reprint.
    pub fn save(&self) {
        if !self.dirty {
            return;
        }
        let Some(dir) = self.path.parent() else {
            return;
        };
        let Ok(body) = serde_json::to_vec(&self.digests) else {
            return;
        };
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let tmp = Utf8PathBuf::from(format!("{}.{}.tmp", self.path, std::process::id()));
        if std::fs::write(&tmp, body).is_err() || std::fs::rename(&tmp, &self.path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// `text` for the command `key` as this session should see it: itself the
/// first time, `unchanged` after.
#[must_use]
pub fn once(root: &Utf8Path, key: &str, text: &str) -> String {
    let Some(mut seen) = Seen::open(root) else {
        return text.to_owned();
    };
    let label = key.split(' ').next().unwrap_or(key);
    let out = seen.deliver(key, label, text);
    seen.save();
    if out == text { out } else { format!("{out}\n") }
}

/// `war start`'s human answer, part by part. `parts` are the stable pieces
/// the answer begins with, joined by newlines; what follows them (state: the
/// claim, the place) is always printed. Untouched when the answer is not
/// built that way, or when a change notice replaced it.
pub fn start(root: &Utf8Path, outcome: &mut crate::ticket::Outcome) {
    let parts = crate::ticket::parts();
    if parts.is_empty() || outcome.is_refused() {
        return;
    }
    let Some(mut seen) = Seen::open(root) else {
        return;
    };
    let joined = crate::ticket::parts_text(&parts);
    let ticket = outcome.result["ticket"].as_str().unwrap_or_default();
    let shown: Vec<String> = parts
        .iter()
        .map(|(name, text)| seen.deliver(&format!("{ticket} {name}"), name, text))
        .collect();
    seen.save();
    if let Some(rest) = outcome.human.strip_prefix(&joined) {
        // Elided parts are one line each; a part printed whole sets itself apart.
        let elided = |i: usize| shown[i] != parts[i].1;
        let mut human = String::new();
        for (i, now) in shown.iter().enumerate() {
            if i > 0 {
                human.push_str(if elided(i) && elided(i - 1) {
                    "\n"
                } else {
                    "\n\n"
                });
            }
            human.push_str(now);
        }
        outcome.human = format!("{human}{rest}");
    }
}
