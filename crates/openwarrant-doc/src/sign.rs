// SPDX-License-Identifier: Apache-2.0
//! Signatures (§9). Verification (§9.3): a `signed` event counts for a signer
//! when its signature, or the signature of the batch it names (`batch:`), is
//! accepted by `git verify-commit` against an allowed-signers file holding only
//! that signer's keys from `[signers]`, and its `covers:` hash equals the
//! document's current blob (`phase: start`) or the finished tree (`phase:
//! done`). Signing (§9.2): one batch commit per sitting, signed by the
//! signer's own agent through git, and one unsigned `signed` event per item
//! with the batch as its last parent. Nothing here reads a private key.

use crate::git::Git;
use crate::record::{self, Event, Recorded};
use crate::{Outcome, Phase, Refusal, refuse};
use std::collections::BTreeMap;
use toml::Table;

/// The first line of a batch commit's message (§9.2).
pub const BATCH: &str = "ow-batch: signed";

/// `[signers]`: a name and its public SSH keys (§9.1).
pub type Signers = BTreeMap<String, Vec<String>>;

/// The `[signers]` table of `openwarrant.toml`. A malformed table configures
/// no signer, so every `sign` condition is UNKNOWN, never PASS.
pub fn signers(config: &Table) -> Signers {
    let table = config.get("signers").cloned();
    table.and_then(|t| t.try_into().ok()).unwrap_or_default()
}

/// Whether `oid` carries a valid SSH signature by one of `name`'s keys.
/// Err when verification could not run.
pub fn signed_by(git: &Git, oid: &str, name: &str, keys: &[String]) -> Result<bool, String> {
    let file = git.scratch("allowed").map_err(|e| e.to_string())?;
    let lines: String = keys.iter().map(|k| format!("{name} {k}\n")).collect();
    std::fs::write(&file, lines).map_err(|e| e.to_string())?;
    let allowed = format!("gpg.ssh.allowedSignersFile={}", file.display());
    let out = git.output(
        &[
            "-c",
            &allowed,
            "-c",
            "gpg.ssh.program=ssh-keygen",
            "verify-commit",
            oid,
        ],
        None,
    );
    let _ = std::fs::remove_file(&file);
    let out = out.map_err(|e| e.to_string())?;
    let err = String::from_utf8_lossy(&out.stderr);
    if !out.status.success() && err.contains("ssh-keygen") && err.contains("No such file") {
        return Err("ssh-keygen is not available".into());
    }
    Ok(out.status.success())
}

fn has_signature(git: &Git, oid: &str) -> bool {
    git.commit_parts(oid).is_some_and(|(_, signed, _)| signed)
}

/// Why a `signed` event does not count, as (refusal, detail); Err when
/// verification could not run. Ok(None): signed by a listed key of `by`.
type Check = Result<Option<(&'static str, String)>, String>;

/// A `signed` event's own signature.
fn check_own(git: &Git, r: &Recorded, by: &str, keys: &[String]) -> Check {
    if !has_signature(git, &r.oid) {
        let why = format!("{} claims {by} but is not signed", r.oid);
        return Ok(Some(("sign.unsigned", why)));
    }
    Ok((!signed_by(git, &r.oid, by, keys)?).then(|| {
        let why = format!("{} is not signed by a listed key of {by}", r.oid);
        ("sign.unlisted-key", why)
    }))
}

/// A `signed` event through its batch (§9.2): the batch is a parent of the
/// event commit, is signed by a listed key of `by`, names `by`, and lists
/// exactly this event's `item: <id> | <phase> | <covers>`.
fn check_batch(git: &Git, r: &Recorded, batch: &str, by: &str, keys: &[String]) -> Check {
    let mismatch = |why: String| Ok(Some(("sign.batch-mismatch", why)));
    let Some((parents, _, _)) = git.commit_parts(&r.oid) else {
        return Err(format!("{} cannot be read here", r.oid));
    };
    if !parents.iter().any(|p| p == batch) {
        return mismatch(format!("{batch} is not a parent of {}", r.oid));
    }
    let Some((_, signed, msg)) = git.commit_parts(batch) else {
        return Err(format!("batch {batch} cannot be read here"));
    };
    let e = &r.event;
    let item = format!(
        "item: {} | {} | {}",
        e.field("id").unwrap_or(""),
        e.field("phase").unwrap_or(""),
        e.field("covers").unwrap_or("")
    );
    let lines: Vec<&str> = msg.lines().collect();
    if lines.first() != Some(&BATCH) {
        return mismatch(format!("{batch} is not a batch"));
    }
    if lines.iter().find_map(|l| l.strip_prefix("by: ")) != Some(by) {
        return mismatch(format!("batch {batch} is not by {by}"));
    }
    if !lines.contains(&item.as_str()) {
        return mismatch(format!("batch {batch} does not list `{item}`"));
    }
    if !signed {
        let why = format!("batch {batch} claims {by} but is not signed");
        return Ok(Some(("sign.unsigned", why)));
    }
    Ok((!signed_by(git, batch, by, keys)?).then(|| {
        let why = format!("batch {batch} is not signed by a listed key of {by}");
        ("sign.unlisted-key", why)
    }))
}

/// Evaluate one `sign` entry (`"owner"` or `"a|b"`) against a document's
/// events. `current` is the blob (start) or tree (done) it must cover, None
/// when unknown.
///
/// PASS: a verified signature by a named signer covering `current`, on the
/// event itself or on the batch it names. FAIL: a `signed` event claiming a
/// named signer whose signature is absent (`sign.unsigned`), not by a listed
/// key of that signer (`sign.unlisted-key`), whose batch is not its parent or
/// does not list it (`sign.batch-mismatch`), or covering another hash
/// (`sign.covers-other`). UNKNOWN: no signed event yet, no named signer
/// configured, or verification could not run.
pub fn evaluate(
    git: &Git,
    events: &[Recorded],
    signers: &Signers,
    entry: &str,
    phase: Phase,
    current: Option<&str>,
) -> (Outcome, String, Option<&'static str>) {
    let names: Vec<&str> = entry.split('|').map(str::trim).collect();
    if !names.iter().any(|n| signers.contains_key(*n)) {
        let why = format!("{entry}: no key configured in [signers]");
        return (Outcome::Unknown, why, None);
    }
    let Some(current) = current else {
        let why = format!("{entry}: the covered hash is not known here");
        return (Outcome::Unknown, why, None);
    };
    let mut fail = None;
    for r in events.iter().rev() {
        let e = &r.event;
        let by = e.field("by").unwrap_or("");
        if e.kind != "signed" || e.field("phase") != Some(phase.key()) || !names.contains(&by) {
            continue;
        }
        let Some(keys) = signers.get(by) else {
            continue;
        };
        let checked = match e.field("batch") {
            Some(batch) => check_batch(git, r, batch, by, keys),
            None => check_own(git, r, by, keys),
        };
        let refusal = match checked {
            Err(why) => return (Outcome::Unknown, why, None),
            Ok(Some(refusal)) => refusal,
            Ok(None) if e.field("covers") == Some(current) => {
                return (Outcome::Pass, format!("signed by {by}"), None);
            }
            Ok(None) => (
                "sign.covers-other",
                format!(
                    "{by} signed {}, not the current {current}",
                    e.field("covers").unwrap_or("nothing")
                ),
            ),
        };
        fail = fail.or(Some(refusal));
    }
    match fail {
        Some((code, why)) => (Outcome::Fail, why, Some(code)),
        None => (
            Outcome::Unknown,
            format!("waiting for {entry} to sign"),
            None,
        ),
    }
}

// ── signing (§9.2) ─────────────────────────────────────────────────────────

/// One condition set waiting on a signer: a document's `[start]` over its
/// blob, or its `[done]` over the finished tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub phase: Phase,
    pub covers: String,
}

impl Item {
    /// `<id> | <phase> | <covers>`: the batch's `item:` value.
    pub fn line(&self) -> String {
        format!("{} | {} | {}", self.id, self.phase.key(), self.covers)
    }
}

/// `<type> <base64>`: a public key without its comment.
fn key_id(k: &str) -> String {
    k.split_whitespace().take(2).collect::<Vec<_>>().join(" ")
}

/// The public keys the running ssh-agent holds (`ssh-add -L`). Refused
/// (`sign.no-agent`) when there is no agent to ask.
pub fn agent_keys() -> Result<Vec<String>, Refusal> {
    if std::env::var_os("SSH_AUTH_SOCK").is_none_or(|s| s.is_empty()) {
        return refuse("sign.no-agent", "no ssh-agent: SSH_AUTH_SOCK is not set");
    }
    let out = std::process::Command::new("ssh-add")
        .arg("-L")
        .stdin(std::process::Stdio::null())
        .output()
        .or_else(|e| refuse("sign.no-agent", format!("cannot run ssh-add: {e}")))?;
    match out.status.code() {
        Some(0) => Ok(String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(key_id)
            .filter(|k| !k.is_empty())
            .collect()),
        Some(1) => Ok(vec![]),
        _ => refuse(
            "sign.no-agent",
            format!(
                "the ssh-agent cannot be reached: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ),
        ),
    }
}

/// The signer for this sitting, and the listed key of theirs the agent
/// holds. `name` chooses one; otherwise the only signer with a key in the
/// agent. `agent` None (nothing to sign) skips the key: it is then empty.
pub fn choose(
    signers: &Signers,
    agent: Option<&[String]>,
    name: Option<&str>,
) -> Result<(String, String), Refusal> {
    if signers.is_empty() {
        return refuse("sign.no-signers", "openwarrant.toml lists no [signers]");
    }
    let held = |keys: &[String]| {
        let agent = agent.unwrap_or_default();
        keys.iter()
            .find(|k| agent.contains(&key_id(k)))
            .map(|k| key_id(k))
    };
    if let Some(n) = name {
        let Some(keys) = signers.get(n) else {
            return refuse("sign.unknown-signer", format!("{n} is not in [signers]"));
        };
        return match (agent, held(keys)) {
            (None, _) => Ok((n.to_owned(), String::new())),
            (Some(_), Some(k)) => Ok((n.to_owned(), k)),
            (Some(_), None) => refuse(
                "sign.no-key",
                format!("the ssh-agent holds none of {n}'s keys in [signers]"),
            ),
        };
    }
    let found: Vec<(&String, String)> = signers
        .iter()
        .filter_map(|(n, keys)| Some((n, held(keys)?)))
        .collect();
    match found.as_slice() {
        [(n, k)] => Ok(((*n).clone(), k.clone())),
        [] => refuse(
            "sign.no-key",
            "the ssh-agent holds no key listed in [signers]",
        ),
        many => {
            let names: Vec<&str> = many.iter().map(|(n, _)| n.as_str()).collect();
            refuse(
                "sign.ambiguous",
                format!(
                    "the agent holds keys of {}; name one: --as",
                    names.join(", ")
                ),
            )
        }
    }
}

/// The batch commit's message: `ow-batch: signed`, `by:`, `at:`, one
/// `item:` line per item.
pub fn batch_message(by: &str, at: &str, items: &[Item]) -> String {
    let mut m = format!("{BATCH}\nby: {by}\nat: {at}\n");
    for i in items {
        m.push_str(&format!("item: {}\n", i.line()));
    }
    m
}

/// Sign `items` as `by` with `key` (a public key the agent holds): one
/// batch commit signed by the agent, then a `signed` event per item whose
/// commit takes the batch as its last parent. The batch's id.
pub fn sign_batch(
    git: &Git,
    by: &str,
    key: &str,
    at: &str,
    items: &[Item],
) -> Result<String, Refusal> {
    let batch = git.commit_signed(key, &batch_message(by, at, items))?;
    for i in items {
        let e = Event::new("signed", &i.id)
            .with("phase", i.phase.key())
            .with("covers", &i.covers)
            .with("by", by)
            .with("at", at)
            .with("batch", &batch);
        record::append_with(git, &i.id, &e, Some(&batch))?;
    }
    Ok(batch)
}
