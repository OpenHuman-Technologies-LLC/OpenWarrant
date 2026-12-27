// SPDX-License-Identifier: Apache-2.0
//! The record (§8): one chain of empty-tree event commits per open document
//! at `refs/ow/<id>`, folded into `refs/ow/archive` when it closes. Appends
//! are compare-and-swap; a lost swap re-reads the chain and retries, so two
//! racing writers both land. Nothing else is the record.

use crate::{Outcome, Refusal, git::Git, refuse};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

pub const ARCHIVE: &str = "refs/ow/archive";
/// Lost swaps tolerated before an append or fold gives up.
const RETRIES: usize = 256;
/// Output lines a result keeps (§8.2).
pub const TAIL: usize = 20;

/// One event: its type and every line after the first, in order and
/// verbatim, so lines this reader does not know survive (§8.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub kind: String,
    pub lines: Vec<String>,
}

/// An event with the commit that carries it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recorded {
    pub oid: String,
    pub event: Event,
}

/// A value on one line: control characters become spaces (Appendix A).
fn clean(v: &str) -> String {
    v.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

impl Event {
    /// `ow-event: <kind>` with `id:`.
    pub fn new(kind: &str, id: &str) -> Event {
        Event {
            kind: kind.into(),
            lines: vec![format!("id: {id}")],
        }
    }

    /// Add `key: value`.
    pub fn with(mut self, key: &str, value: &str) -> Event {
        self.lines.push(format!("{key}: {}", clean(value)));
        self
    }

    /// The first value of `key`.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.lines
            .iter()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix(": "))
    }

    /// A commit message. One not starting `ow-event: ` keeps every line,
    /// with an empty kind.
    pub fn parse(msg: &str) -> Event {
        let mut lines: Vec<String> = msg
            .strip_suffix('\n')
            .unwrap_or(msg)
            .split('\n')
            .map(Into::into)
            .collect();
        let kind = match lines[0].strip_prefix("ow-event: ") {
            Some(kind) => kind.to_owned(),
            None => {
                return Event {
                    kind: String::new(),
                    lines,
                };
            }
        };
        lines.remove(0);
        Event { kind, lines }
    }

    pub fn render(&self) -> String {
        let head = format!("ow-event: {}", self.kind);
        std::iter::once(&head)
            .chain(&self.lines)
            .map(|l| format!("{l}\n"))
            .collect()
    }
}

/// The lines recording one result (§8.2): `<kind>: <subject> | <outcome> |
/// <seconds>s | sha256:<digest of the whole output>` then at most [`TAIL`]
/// `tail:` lines. `ran = None` is a reused PASS: `| PASS | cached` (§8.4).
pub fn result_lines(
    kind: &str,
    subject: &str,
    outcome: Outcome,
    ran: Option<(std::time::Duration, &[u8])>,
) -> Vec<String> {
    let subject = clean(subject);
    let Some((took, output)) = ran else {
        return vec![format!("{kind}: {subject} | {outcome} | cached")];
    };
    let digest = hex(&Sha256::digest(output));
    let mut v = vec![format!(
        "{kind}: {subject} | {outcome} | {:.1}s | sha256:{digest}",
        took.as_secs_f64()
    )];
    let text = String::from_utf8_lossy(output);
    let all: Vec<&str> = text.lines().collect();
    let tail = &all[all.len().saturating_sub(TAIL)..];
    v.extend(tail.iter().map(|l| format!("tail: {}", clean(l))));
    v
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn chain_ref(id: &str) -> String {
    format!("refs/ow/{id}")
}

/// Append an event to `refs/ow/<id>`; the new event commit's id. Refused
/// for a document whose chain is already in the archive (`record.closed`).
pub fn append(git: &Git, id: &str, event: &Event) -> Result<String, Refusal> {
    append_with(git, id, event, None)
}

/// [`append`], the event commit taking `extra` as its last parent: a
/// `signed` event's batch (§9.2), kept reachable by the chain and, once
/// folded, by the archive. Readers walk first parents only.
pub fn append_with(
    git: &Git,
    id: &str,
    event: &Event,
    extra: Option<&str>,
) -> Result<String, Refusal> {
    let r = chain_ref(id);
    let msg = event.render();
    for _ in 0..RETRIES {
        let old = git.resolve(&r)?;
        if old.is_none() && archived(git, id)?.is_some() {
            return refuse(
                "record.closed",
                format!("{id} is closed; its chain is archived"),
            );
        }
        let parents: Vec<&str> = old.iter().map(String::as_str).chain(extra).collect();
        let new = git.commit(&parents, &msg)?;
        if git.swap(&r, &new, old.as_deref())? {
            return Ok(new);
        }
    }
    refuse("record.contended", format!("{r}: {RETRIES} swaps lost"))
}

/// What the archive holds, newest first: each folded id and the head of
/// its chain, from the archive's first-parent merges (§8.3).
pub fn archive(git: &Git) -> Result<Vec<(String, String)>, Refusal> {
    if git.resolve(ARCHIVE)?.is_none() {
        return Ok(vec![]);
    }
    let log = git.run(
        &[
            "log",
            "--first-parent",
            "--merges",
            "--format=%P%x09%s",
            ARCHIVE,
        ],
        None,
    )?;
    Ok(log
        .lines()
        .filter_map(|l| {
            let (parents, subject) = l.split_once('\t')?;
            let id = subject.strip_prefix("ow-archive: ")?;
            Some((id.to_owned(), parents.split(' ').nth(1)?.to_owned()))
        })
        .collect())
}

/// The head of `id`'s chain in the archive, if it was folded.
pub fn archived(git: &Git, id: &str) -> Result<Option<String>, Refusal> {
    let mut folds = archive(git)?.into_iter();
    Ok(folds.find(|(i, _)| i == id).map(|(_, head)| head))
}

/// Every event of `id`, oldest first, from its chain or else the archive.
/// A document with neither has no record here: `record.not-fetched` (§8.5),
/// never an empty history.
pub fn events(git: &Git, id: &str) -> Result<Vec<Recorded>, Refusal> {
    let head = match git.resolve(&chain_ref(id))? {
        Some(h) => h,
        None => archived(git, id)?
            .ok_or_else(|| Refusal::new("record.not-fetched", format!("no record of {id} here")))?,
    };
    let out = git.output(
        &[
            "log",
            "--first-parent",
            "--reverse",
            "-z",
            "--format=%H%n%B",
            &head,
        ],
        None,
    )?;
    if !out.status.success() {
        return refuse(
            "git",
            String::from_utf8_lossy(&out.stderr).trim().to_owned(),
        );
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .split('\0')
        .filter(|c| !c.is_empty())
        .filter_map(|c| {
            let (oid, msg) = c.split_once('\n')?;
            // A batch (§9.2) is a parent of its events, never an event.
            if msg.starts_with(crate::sign::BATCH) {
                return None;
            }
            Some(Recorded {
                oid: oid.to_owned(),
                event: Event::parse(msg),
            })
        })
        .collect())
}

/// Fold `id`'s chain into the archive (§8.3): a merge of the archive head
/// and the chain head, swapped in, then the chain ref deleted only if it
/// still names that head. An event appended meanwhile is folded on the
/// next turn, so none is lost.
pub fn fold(git: &Git, id: &str) -> Result<(), Refusal> {
    let r = chain_ref(id);
    for _ in 0..RETRIES {
        let Some(head) = git.resolve(&r)? else {
            return match archived(git, id)? {
                Some(_) => Ok(()),
                None => refuse("record.not-fetched", format!("no record of {id} here")),
            };
        };
        let Some(arch) = git.resolve(ARCHIVE)? else {
            let root = git.commit(&[], "ow-archive: root\n")?;
            git.swap(ARCHIVE, &root, None)?;
            continue;
        };
        if !git.ok(&["merge-base", "--is-ancestor", &head, &arch])? {
            let merge = git.commit(&[&arch, &head], &format!("ow-archive: {id}\n"))?;
            if !git.swap(ARCHIVE, &merge, Some(&arch))? {
                continue;
            }
        }
        if git.ok(&["update-ref", "-d", &r, &head])? {
            return Ok(());
        }
    }
    refuse(
        "record.contended",
        format!("{ARCHIVE}: {RETRIES} swaps lost"),
    )
}

/// The last closing event (§7.3): `done`, `dropped` or `superseded`.
pub fn closing(events: &[Recorded]) -> Option<&Event> {
    let closes = |e: &&Event| matches!(e.kind.as_str(), "done" | "dropped" | "superseded");
    events.iter().rev().map(|r| &r.event).find(closes)
}

/// An `after` id that is not done; `dropped` when it was closed as dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blocker {
    pub id: String,
    pub dropped: bool,
}

/// The first of `after` that is not done, read from the record (§7.1). A
/// superseded id follows its successor, named by the `superseded` event's
/// `superseded-by:` line; a dropped one blocks and is named. So does an id
/// with no record here (§8.5): it blocks by name, never fails the reading.
pub fn after_blocker(git: &Git, after: &[&str]) -> Result<Option<Blocker>, Refusal> {
    'ids: for first in after {
        let mut id = (*first).to_owned();
        for _ in 0..64 {
            let events = match events(git, &id) {
                Err(r) if r.code == "record.not-fetched" => {
                    return Ok(Some(Blocker { id, dropped: false }));
                }
                read => read?,
            };
            let last = closing(&events);
            match last.map(|e| (e.kind.as_str(), e.field("superseded-by"))) {
                Some(("done", _)) => continue 'ids,
                Some(("superseded", Some(next))) => id = next.to_owned(),
                other => {
                    let dropped = matches!(other, Some(("dropped", _)));
                    return Ok(Some(Blocker { id, dropped }));
                }
            }
        }
        return Ok(Some(Blocker { id, dropped: false }));
    }
    Ok(None)
}

/// Reused PASS results keyed by (command, tree), local under the common git
/// dir (§8.4). A record write changes no tree, so it stales nothing; a
/// source change does. A FAIL is kept beside them (`fail/`), so a PASS of
/// the same command on the same tree says the result rests on more than the
/// tree (Argos 0.8 trial 9 round 2: refused, then passed under another
/// environment on the same tree).
pub struct PassCache {
    dir: PathBuf,
    fails: PathBuf,
}

impl PassCache {
    pub fn open(git: &Git) -> Result<PassCache, Refusal> {
        Ok(PassCache {
            dir: git.local_dir("pass")?,
            fails: git.local_dir("fail")?,
        })
    }
    fn key(cmd: &str, tree: &str) -> String {
        hex(&Sha256::digest(format!("{cmd}\0{tree}")))
    }
    pub fn hit(&self, cmd: &str, tree: &str) -> bool {
        self.dir.join(Self::key(cmd, tree)).exists()
    }
    /// Keep a PASS; the note a report adds to it: empty, or that this
    /// command FAILed on this tree before.
    pub fn store(&self, cmd: &str, tree: &str) -> &'static str {
        let again = self.fails.join(Self::key(cmd, tree)).exists();
        let after = if again {
            "after a FAIL on this tree\n"
        } else {
            ""
        };
        let _ = std::fs::write(
            self.dir.join(Self::key(cmd, tree)),
            format!("{cmd}\n{tree}\n{after}"),
        );
        if again {
            "  (FAILed on this tree before)"
        } else {
            ""
        }
    }
    pub fn fail(&self, cmd: &str, tree: &str) {
        let _ = std::fs::write(
            self.fails.join(Self::key(cmd, tree)),
            format!("{cmd}\n{tree}\n"),
        );
    }
}
