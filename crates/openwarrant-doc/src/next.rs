// SPDX-License-Identifier: Apache-2.0
//! The arrival read (alpha.22, owner decisions 2026-12-24): what an agent
//! reads when it arrives, computed from the files each time and never
//! stored. `war init` commits `work/next`, a POSIX script that prints it with
//! no install: the objectives, a one-line index of `spec/`, the open items,
//! then the item to work on, whole and last, with the spec sections it links
//! to. `war next` and `war take` run the same script, so the three never
//! disagree; war adds what only it can see, who has taken what.
//!
//! Also the two facts war reads from a work file's body and header: a claim
//! of done (the newest entry under `## Progress` starts with "done"), which
//! `war done` checks and closes without a take, and `kind = "objective"`,
//! which is shown first and never offered as the item to work on.

use crate::lease::{self, Session};
use crate::record::{Event, Recorded};
use crate::verbs::{Reply, TAKE_HEAD, refused, who};
use crate::work::{Open, Repo};
use crate::{Doc, Refusal};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::OnceLock;

/// The script, with `@VERSION@`, `@TAG@` and `@SHA256@` to fill.
pub const TEMPLATE: &str = include_str!("next.sh");
/// Its name in the work directory.
pub const FILE: &str = "next";
/// The closing event's fields for work closed on a claim: who claimed it
/// (the author git names) and the commit the claim names.
pub const CLAIM_BY: &str = "ext.claim.by";
pub const CLAIM_AT: &str = "ext.claim.commit";
/// The body a new document starts with: a template, never a gate.
pub const SKELETON: &str = "\
This file is the whole handoff: what to do, where, and how it is checked.
Log progress under ## Progress, newest last; without war, finish with a line: - done at <commit>

## Where

## Done when

## Out of scope

## Progress
";

static RELEASE: OnceLock<(String, String)> = OnceLock::new();

/// The version the script offers to install and the SHA-256 of that
/// release's `install.sh`, set once by the front end. Unset: this crate's
/// version, and no checksum (the script then refuses to install).
pub fn set_release(version: &str, install_sha256: &str) {
    let _ = RELEASE.set((version.to_owned(), install_sha256.to_owned()));
}

/// The script as `war init` writes it and `war next` runs it.
pub fn script() -> String {
    let (v, sha) = RELEASE
        .get()
        .cloned()
        .unwrap_or_else(|| (env!("CARGO_PKG_VERSION").to_owned(), String::new()));
    TEMPLATE
        .replace("@VERSION@", &v)
        .replace("@TAG@", &format!("v{v}"))
        .replace("@SHA256@", &sha)
}

/// Run the script in `repo` as war: no install prompt, and `env` passed in.
pub fn run(repo: &Repo, args: &[&str], env: &[(&str, String)]) -> Result<String, Refusal> {
    let out = std::process::Command::new("sh")
        .arg("-c")
        .arg(script())
        .arg(FILE)
        .args(args)
        .current_dir(&repo.root)
        .env("OW_WORK", repo.root.join(repo.work_dir()))
        .env("OW_VIA_WAR", "1")
        .envs(env.iter().map(|(k, v)| (*k, v.as_str())))
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| Refusal::new("next.sh", format!("sh could not run: {e}")))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(Refusal::new("next.sh", crate::verbs::cap(err.trim(), 200)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The key under which [`crate::verbs::repeat`] remembers a work file a session was shown.
fn key(rel: &str) -> String {
    format!("doc {rel}")
}

/// Whether `war next` showed `me` the work file `rel` as it now reads,
/// kept in [`crate::verbs::repeat`]'s file. `record` notes it; otherwise the note is
/// consumed, so only the first `war take` after `war next` is shortened and
/// a later one reprints. `repeat` itself still governs a repeated take.
fn noted(repo: &Repo, me: &Session, rel: &str, text: &str, record: bool) -> bool {
    let Some(path) = crate::verbs::seen_path(repo, me) else {
        return false;
    };
    let digest = crate::record::hex(&Sha256::digest(text.as_bytes()));
    let (prefix, old) = (
        format!("{}\t", key(rel)),
        std::fs::read_to_string(&path).unwrap_or_default(),
    );
    let line = format!("{prefix}{}", &digest[..8]);
    let hit = old.lines().any(|l| l == line);
    let mut kept: Vec<&str> = old.lines().filter(|l| !l.starts_with(&prefix)).collect();
    if record {
        kept.push(&line);
    }
    if record || hit {
        let _ = std::fs::write(
            &path,
            kept.iter().map(|l| format!("{l}\n")).collect::<String>(),
        );
    }
    hit
}

/// `war next`: the arrival read, with who has taken what, the work this
/// session holds first, and the acceptance ledger's line.
pub fn next(repo: &Repo, me: &Session, full: bool) -> Reply {
    let go = || -> Result<Reply, Refusal> {
        let idx = repo.index()?;
        let (open, _) = repo.open_docs(&idx)?;
        let (mut taken, mut mine) = (vec![], vec![]);
        for o in open.iter().filter(|o| o.here) {
            let Some(id) = o.doc.id() else { continue };
            if let Some((l, live)) = lease::lease(&repo.git, id)?
                && live != lease::Liveness::Dead
            {
                if who(&l.session) == who(me) {
                    mine.push(id.to_owned());
                }
                taken.push(format!("{id}={}", who(&l.session)));
            }
        }
        let mut env = vec![("OW_TAKEN", taken.join(" ")), ("OW_MINE", mine.join(" "))];
        if let Some(line) = crate::accept::line(repo) {
            env.push(("OW_ACCEPT", line.trim_end().to_owned()));
        }
        let text = run(repo, if full { &["--full"] } else { &[] }, &env)?;
        // So that `war take` of the item shown need not print it again.
        let prefix = format!("== {}/", repo.work_dir());
        if let Some(rel) = text
            .lines()
            .rev()
            .find_map(|l| l.strip_prefix("== ").filter(|_| l.starts_with(&prefix)))
            && let Ok(t) = std::fs::read_to_string(repo.root.join(rel))
        {
            noted(repo, me, rel, &t, true);
        }
        Ok(Reply::ok(None, text))
    };
    go().unwrap_or_else(refused)
}

/// What `war take` prints of the document at `rel`: the spec sections it
/// links to, then the file, as the script renders them. A session that
/// `war next` just showed it gets one line instead; asking again reprints.
/// None when the script cannot run, and the caller prints the body.
pub fn task(repo: &Repo, me: &Session, rel: &str) -> Option<String> {
    let file = std::fs::read_to_string(repo.root.join(rel)).ok()?;
    let text = run(repo, &["--doc", rel], &[]).ok()?;
    if noted(repo, me, rel, &file, false) {
        return Some(format!(
            "(its spec sections and {rel} are as `war next` printed them; `war take` again reprints)\n"
        ));
    }
    Some(text)
}

/// `kind = "objective"`: shown first, never the item to work on.
pub fn is_objective(doc: &Doc) -> bool {
    doc.header.get("kind").and_then(toml::Value::as_str) == Some("objective")
}

fn is_item(l: &str) -> bool {
    let digits = l.bytes().take_while(u8::is_ascii_digit).count();
    l.starts_with("- ") || l.starts_with("* ") || (digits > 0 && l[digits..].starts_with(". "))
}

/// The newest entry under `## Progress` when it claims done (`- done at
/// <commit>: …`): the script's reading, exactly.
pub fn claim_text(body: &str) -> Option<&str> {
    let (mut progress, mut last) = (false, None);
    for l in body.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            progress = h.trim().eq_ignore_ascii_case("progress");
        } else if progress && is_item(l) {
            last = Some(l);
        }
    }
    let l = last?;
    let rest = l.split_once(' ')?.1.trim_start();
    let rest = rest.strip_prefix("**").unwrap_or(rest).to_ascii_lowercase();
    let after = rest.strip_prefix("done")?;
    after
        .chars()
        .next()
        .is_none_or(|c| !c.is_ascii_lowercase())
        .then_some(l)
}

/// Work claimed done without a take: who claimed it, the commit it names,
/// and what the change is measured from, the commit that added the file.
pub struct Claim {
    pub by: String,
    pub commit: Option<String>,
    pub base: String,
    pub head: String,
}

/// The claim an open, untaken document here makes, checked against git: the
/// file and its claim committed, and a named commit in this checkout's
/// history. None when it makes none.
pub fn claim(repo: &Repo, o: &Open) -> Result<Option<Claim>, Refusal> {
    let Some(text) = claim_text(&o.doc.body).filter(|_| o.here && !o.foreign) else {
        return Ok(None);
    };
    let git = &repo.git;
    let added = git.run(
        &["log", "--diff-filter=A", "--format=%H", "--", &o.rel],
        None,
    )?;
    let clean = git.ok(&["diff", "--quiet", "HEAD", "--", &o.rel])?;
    let (Some(head), true) = (added.lines().last(), clean) else {
        return Err(Refusal::new(
            "done.claim-uncommitted",
            format!(
                "{} claims done; commit the file and its claim, and war done checks it",
                o.rel
            ),
        ));
    };
    // The commit is the word after "at": `- done at 3f2c1ab: …`.
    let words: Vec<&str> = text.split_whitespace().collect();
    let commit = words
        .windows(2)
        .find(|w| w[0].eq_ignore_ascii_case("at"))
        .map(|w| w[1].trim_matches(|c: char| !c.is_ascii_hexdigit()))
        .filter(|c| (7..=40).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_owned);
    if let Some(c) = &commit
        && !git.ok(&["merge-base", "--is-ancestor", c, "HEAD"])?
    {
        return Err(Refusal::new(
            "done.claim-elsewhere",
            format!(
                "{} claims done at {c}, which this checkout's history does not hold",
                o.rel
            ),
        ));
    }
    let base = git
        .resolve(&format!("{head}^{{tree}}"))?
        .unwrap_or_else(|| format!("{head}^{{tree}}"));
    let by = git.run(&["log", "-1", "--format=%an", "--", &o.rel], None)?;
    Ok(Some(Claim {
        by: format!("git:{}", by.trim()),
        commit,
        base,
        head: head.to_owned(),
    }))
}

/// `war init`: write `<work>/next`, executable, and a `next` recipe into an
/// existing justfile that has none. What it wrote, by path.
pub fn install(root: &Path) -> Result<Vec<String>, Refusal> {
    let io = |e: std::io::Error| Refusal::new("init.io", e.to_string());
    let wd = Repo::open(root).map_or_else(|_| "work".to_owned(), |r| r.work_dir().to_owned());
    let rel = format!("{wd}/{FILE}");
    let path = root.join(&rel);
    let body = script();
    let mut wrote = vec![];
    if std::fs::read_to_string(&path).ok().as_deref() != Some(body.as_str()) {
        std::fs::create_dir_all(root.join(&wd)).map_err(io)?;
        std::fs::write(&path, &body).map_err(io)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let exec = std::fs::Permissions::from_mode(0o755);
            std::fs::set_permissions(&path, exec).map_err(io)?;
        }
        wrote.push(rel.clone());
    }
    let just = ["justfile", "Justfile", ".justfile"]
        .into_iter()
        .find_map(|n| Some((n, std::fs::read_to_string(root.join(n)).ok()?)));
    if let Some((name, text)) = just
        && !text
            .lines()
            .any(|l| l.split([' ', ':']).next() == Some("next"))
    {
        let sep = if text.ends_with('\n') || text.is_empty() {
            ""
        } else {
            "\n"
        };
        let recipe = format!(
            "{text}{sep}\n# The next work item, whole (OpenWarrant; no install needed).\nnext *args:\n    @sh {rel} {{{{args}}}}\n"
        );
        std::fs::write(root.join(name), recipe).map_err(io)?;
        wrote.push(name.to_owned());
    }
    Ok(wrote)
}

/// What `war take` prints of an open document: [`task`], or its body when
/// the script cannot run or the document is not a file here.
pub fn taken(repo: &Repo, me: &Session, o: &Open) -> String {
    let task = (o.here && !o.foreign)
        .then(|| task(repo, me, &o.rel))
        .flatten();
    task.unwrap_or_else(|| match shown(&o.doc.body).trim() {
        "" => String::new(),
        b => format!("{b}\n"),
    })
}

/// `war ls`'s mark on a row: an objective, or work claimed done.
pub fn tag(o: &Open, id: &str, open: bool) -> String {
    if is_objective(&o.doc) {
        " (objective)".into()
    } else if open && claim_text(&o.doc.body).is_some() {
        format!(" (claimed done: war done {id})")
    } else {
        String::new()
    }
}

/// Whether `war ls` may offer an open document as the next to take.
pub fn offered(o: &Open) -> bool {
    !is_objective(&o.doc) && claim_text(&o.doc.body).is_none()
}

/// Who did the work `war done` evaluates and what its change is measured
/// from: the take's `started` event, or a claim of done ([`claim`]).
pub struct From {
    pub by: String,
    pub base: String,
    pub head: Option<String>,
    claim: Option<Claim>,
}

impl From {
    pub fn of(
        repo: &Repo,
        o: &Open,
        id: &str,
        events: &[Recorded],
        asking: &str,
    ) -> Result<From, Refusal> {
        let last = |key: &str| {
            events
                .iter()
                .rev()
                .filter(|r| r.event.kind == "started")
                .find_map(|r| r.event.field(key))
        };
        if let Some(by) = last("by") {
            // `base:` is a tree written at take; if git has since pruned it,
            // the commit the branch was made at stands in.
            let base = last("base")
                .filter(|b| {
                    repo.git
                        .ok(&["cat-file", "-e", &format!("{b}^{{tree}}")])
                        .unwrap_or(false)
                })
                .map_or_else(|| format!("refs/heads/work/{id}"), str::to_owned);
            let head = last(TAKE_HEAD).map(str::to_owned);
            return Ok(From {
                by: by.to_owned(),
                base,
                head,
                claim: None,
            });
        }
        let Some(c) = claim(repo, o)? else {
            return Err(Refusal::new(
                "done.not-taken",
                format!(
                    "{id} is open, not taken; asking: {asking}; war take {id}, or claim it done under its ## Progress"
                ),
            ));
        };
        Ok(From {
            by: c.by.clone(),
            base: c.base.clone(),
            head: Some(c.head.clone()),
            claim: Some(c),
        })
    }

    /// The closing event, with the claim's fields when it closed on one.
    pub fn stamp(&self, mut e: Event) -> Event {
        if let Some(c) = &self.claim {
            e = e.with(CLAIM_BY, &c.by);
            if let Some(at) = &c.commit {
                e = e.with(CLAIM_AT, at);
            }
        }
        e
    }
}

/// A body as the views print it: a `##` section with nothing under it is
/// left out, as the finder's `render` does, so the skeleton's empty
/// headings never reach a context.
pub fn shown(body: &str) -> String {
    let (mut out, mut held) = (String::new(), String::new());
    for line in body.lines() {
        if line.starts_with("## ") {
            held.clear();
        }
        if line.starts_with("## ") || (!held.is_empty() && line.trim().is_empty()) {
            held.push_str(line);
            held.push('\n');
            continue;
        }
        out.push_str(&held);
        held.clear();
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// The order every view lists work in, the finder's `files`: by the commit
/// that added each file, oldest first, then by path; a file no commit added
/// sorts last, and with no history every file does, as the finder's does.
/// The key for `rel`, a path from the repository root.
pub fn order(repo: &Repo) -> impl Fn(&str) -> String {
    let wd = repo.work_dir().to_owned();
    let log = repo.git.run(
        &[
            "log",
            "--diff-filter=A",
            "--reverse",
            "--format=%x01",
            "--name-only",
            "--",
            &wd,
        ],
        None,
    );
    let log = log.unwrap_or_default();
    let (mut rank, mut commit) = (std::collections::HashMap::new(), 0usize);
    for line in log.lines() {
        if line == "\u{1}" {
            commit += 1;
        } else if !line.is_empty() {
            rank.entry(line.to_owned()).or_insert(commit);
        }
    }
    move |rel: &str| {
        format!(
            "{:020}\0{rel}",
            rank.get(rel).copied().unwrap_or(usize::MAX)
        )
    }
}
