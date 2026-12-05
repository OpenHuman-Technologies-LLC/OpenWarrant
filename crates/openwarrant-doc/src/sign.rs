// SPDX-License-Identifier: Apache-2.0
//! Signature verification (§9.3). A `signed` event commit counts for a signer
//! when `git verify-commit` accepts it against an allowed-signers file holding
//! only that signer's keys from `[signers]`, and its `covers:` hash equals the
//! document's current blob (`phase: start`) or the finished tree (`phase:
//! done`). This module reads no private key and runs nothing that signs.

use crate::git::Git;
use crate::record::{Recorded, nanos};
use crate::{Outcome, Phase};
use std::collections::BTreeMap;
use toml::Table;

/// `[signers]`: a name and its public SSH keys (§9.1).
pub type Signers = BTreeMap<String, Vec<String>>;

/// The `[signers]` table of `openwarrant.toml`; entries that are not arrays
/// of strings are left out, so a malformed signer is unconfigured.
pub fn signers(config: &Table) -> Signers {
    let table = config.get("signers").and_then(|v| v.as_table());
    table
        .into_iter()
        .flatten()
        .filter_map(|(name, keys)| {
            let keys: Option<Vec<String>> = keys
                .as_array()?
                .iter()
                .map(|k| k.as_str().map(str::to_owned))
                .collect();
            Some((name.clone(), keys?))
        })
        .collect()
}

/// Whether `oid` carries a valid SSH signature by one of `name`'s keys.
/// Err when verification could not run.
pub fn signed_by(git: &Git, oid: &str, name: &str, keys: &[String]) -> Result<bool, String> {
    let file = git
        .local_dir("tmp")
        .map_err(|e| e.to_string())?
        .join(format!("allowed-{}-{}", std::process::id(), nanos()));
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
    git.run(&["cat-file", "commit", oid], None)
        .is_ok_and(|c| c.split("\n\n").next().unwrap_or("").contains("\ngpgsig "))
}

/// Evaluate one `sign` entry (`"owner"` or `"a|b"`) against a document's
/// events. `current` is the blob (start) or tree (done) it must cover, None
/// when unknown.
///
/// PASS: a verified signature by a named signer covering `current`.
/// FAIL: a `signed` event claiming a named signer whose signature is absent,
/// or not by a listed key of that signer (`sign.unlisted-key`), or covering
/// another hash (`sign.covers-other`). UNKNOWN: no signed event yet, no named
/// signer configured, or verification could not run.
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
        let refusal = if !has_signature(git, &r.oid) {
            (
                "sign.unsigned",
                format!("{} claims {by} but is not signed", r.oid),
            )
        } else {
            match signed_by(git, &r.oid, by, keys) {
                Err(why) => return (Outcome::Unknown, why, None),
                Ok(false) => (
                    "sign.unlisted-key",
                    format!("{} is not signed by a listed key of {by}", r.oid),
                ),
                Ok(true) if e.field("covers") == Some(current) => {
                    return (Outcome::Pass, format!("signed by {by}"), None);
                }
                Ok(true) => (
                    "sign.covers-other",
                    format!(
                        "{by} signed {}, not the current {current}",
                        e.field("covers").unwrap_or("nothing")
                    ),
                ),
            }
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
