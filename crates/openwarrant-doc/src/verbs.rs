// SPDX-License-Identifier: Apache-2.0
//! The verbs an agent uses (§14): `new`, `take`, `done`, `ls`, `log`,
//! `drop`, and `init --format 2`. Each returns a [`Reply`]: the exact bytes to
//! print and an exit status. The CLI prints them and the MCP server returns
//! them, so both say the same thing.
//!
//! Output budget: one line on success, at most 200 bytes, except `take`,
//! whose reply is the document's body (the start packet) and its `context`.
//! A refusal is one line naming its rule (`new.owns-overlap: …`) and what
//! would be accepted; a FAIL at `done` adds the failing command's last lines, capped.
//!
//! Exit status: 0 done, open, taken or waiting; 1 refused or FAIL; 2 not
//! ready because something is UNKNOWN (§4.1).

use crate::lease::{self, Session, Took};
use crate::record::{self, Event, PassCache, Recorded};
use crate::sign::{self, Signers};
use crate::usage::{self, Budget};
use crate::work::{Index, Open, Repo, utc};
use crate::{
    CondResult, Derived, Doc, Evaluator, Facts, Ground, Outcome, Phase, Refusal, State, Verify,
    check_new, derive, mint_id, path_in, split_header, state_after_done, str_list,
};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;
use toml::{Table, Value};

/// A command still running after this is stopped and is UNKNOWN, unless its
/// document sets its own `timeout` (§4.8).
pub const RUN_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Lines of a failing command's output `war done` prints.
pub const FAIL_TAIL: usize = 10;
/// Paths a limits refusal names before it points at its report (§11.1).
pub const NAMES_SHOWN: usize = 10;
/// Finished documents a new one is compared with (§6.3 "recently finished").
pub const RECENT: usize = 50;
/// `limits.deny` names that are not paths; enforced by the live guard (a
/// later stage), never at `done`.
pub const TOOL_NAMES: &[&str] = &["net"];

/// What a verb says: the exact bytes, the exit status, and for a refusal
/// its rule, for the JSON envelope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub text: String,
    pub code: u8,
    pub rule: Option<String>,
    pub id: Option<String>,
}

impl Reply {
    pub fn ok(id: Option<&str>, text: impl Into<String>) -> Reply {
        let mut text = text.into();
        if !text.ends_with('\n') {
            text.push('\n');
        }
        Reply {
            text,
            code: 0,
            rule: None,
            id: id.map(str::to_owned),
        }
    }
    pub fn not(code: u8, rule: &str, id: Option<&str>, text: impl Into<String>) -> Reply {
        Reply {
            code,
            rule: Some(rule.to_owned()),
            ..Reply::ok(id, text)
        }
    }
}

/// The remedy for a refusal from the reader or the record, by its rule.
fn remedy_for(code: &str, other: Option<&str>) -> String {
    match (code, other) {
        ("new.owns-overlap", _) => "disjoint --owns is accepted".into(),
        ("new.similar", Some(o)) => format!("or war take {o}"),
        ("new.slug-collision" | "new.id-collision", Some(o)) => {
            format!("war take {o}, or change the title")
        }
        ("header.done-missing" | "header.done-empty", _) => "pass --done \"<test command>\"".into(),
        _ => String::new(),
    }
}

/// A refusal as a reply: one line, the rule, what happened, and the remedy
/// when there is one.
pub fn refused(r: Refusal) -> Reply {
    let mut line = format!("{}: {}", r.code, r.detail);
    let remedy = remedy_for(r.code, r.other.as_deref());
    if !remedy.is_empty() {
        line.push_str("; ");
        line.push_str(&remedy);
    }
    Reply::not(1, r.code, r.other.as_deref(), line)
}

/// How a session is named in events and leases: `<harness>:<id>`.
pub fn who(s: &Session) -> String {
    format!("{}:{}", s.harness, s.id)
}

fn stamp(e: Event, me: &Session) -> Event {
    e.with("by", &who(me)).with("at", &utc(lease::now()))
}

// ── new ────────────────────────────────────────────────────────────────────

/// `war new` (§6, §14).
#[derive(Debug, Clone, Default)]
pub struct NewArgs {
    pub title: String,
    pub owns: Vec<String>,
    pub done: Vec<String>,
    pub after: Vec<String>,
    pub open: bool,
    pub distinct: Option<String>,
    /// `--worktree [PATH]`: Some(None) for the default path.
    pub worktree: Option<Option<PathBuf>>,
}

/// A new document's header, written through `toml_edit` (§3.3).
fn header_text(id: &str, a: &NewArgs) -> String {
    use toml_edit::{Array, DocumentMut, Item, value};
    let arr = |v: &[String]| value(v.iter().map(String::as_str).collect::<Array>());
    let mut d = DocumentMut::new();
    d["id"] = value(id);
    d["title"] = value(a.title.trim());
    if !a.owns.is_empty() {
        d["owns"] = arr(&a.owns);
    }
    if !a.after.is_empty() {
        d["after"] = arr(&a.after);
    }
    if let Some(why) = &a.distinct {
        d["distinct"] = value(why.as_str());
    }
    let mut done = toml_edit::Table::new();
    if !a.done.is_empty() {
        done["run"] = arr(&a.done);
    }
    d["done"] = Item::Table(done);
    d.to_string()
}

/// Rewrite the header of a document's text through `toml_edit`: comments,
/// key order and unknown keys survive (§3.3). The body is untouched.
pub fn edit_header(
    text: &str,
    f: impl FnOnce(&mut toml_edit::DocumentMut),
) -> Result<String, Refusal> {
    let (header, body) = split_header(text)?;
    let mut doc: toml_edit::DocumentMut = header
        .parse()
        .map_err(|e| Refusal::new("header.toml", format!("{e}")))?;
    f(&mut doc);
    let mut header = doc.to_string();
    if !header.is_empty() && !header.ends_with('\n') {
        header.push('\n');
    }
    Ok(format!("+++\n{header}+++\n{body}"))
}

/// Recently finished documents as the similarity check reads them: id and title.
fn finished_docs(repo: &Repo, idx: &Index) -> Result<Vec<Doc>, Refusal> {
    Ok(repo
        .finished(idx, RECENT)?
        .into_iter()
        .map(|(id, e)| {
            let mut header = Table::new();
            header.insert("id".into(), Value::String(id));
            let title = e.field("title").unwrap_or("").to_owned();
            header.insert("title".into(), Value::String(title));
            Doc {
                slug: String::new(),
                header,
                body: String::new(),
            }
        })
        .collect())
}

pub fn new(repo: &Repo, a: &NewArgs, me: &Session) -> Reply {
    new_inner(repo, a, me).unwrap_or_else(refused)
}

fn new_inner(repo: &Repo, a: &NewArgs, me: &Session) -> Result<Reply, Refusal> {
    if a.done.is_empty() {
        return Err(Refusal::new(
            "header.done-missing",
            "a document needs at least one [done] condition (§3.3)",
        ));
    }
    let idx = repo.index()?;
    let (open, _) = repo.open_docs(&idx)?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let title = a.title.trim();
    let taken = repo.taken_ids(&idx, &open);
    let id = mint_id(repo.ns(), title, &nanos.to_string(), &who(me), &taken);
    let text = format!("+++\n{}+++\n", header_text(&id, a));
    let candidate = Doc::parse(&text)?;
    candidate.validate(true)?;
    let docs: Vec<Doc> = open.iter().map(|o| o.doc.clone()).collect();
    check_new(&candidate, &docs, &finished_docs(repo, &idx)?)?;
    let rel = format!("{}/{}.md", repo.work_dir(), candidate.slug);
    if repo.root.join(&rel).exists() {
        return Err(Refusal::new(
            "new.slug-collision",
            format!("{rel} exists; change the title"),
        ));
    }
    let write = |root: &Path| -> Result<(), Refusal> {
        let path = root.join(&rel);
        let io = |e: std::io::Error| Refusal::new("new.io", e.to_string());
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(io)?;
        }
        std::fs::write(&path, &text).map_err(io)?;
        crate::Git::new(root).commit_paths(&[&rel], &format!("{id}: new {title}"))?;
        Ok(())
    };
    let created = stamp(Event::new("created", &id), me)
        .with("title", title)
        .with("slug", &candidate.slug);
    // In a new worktree the file is written there, after the take makes it;
    // otherwise here, before the take, so the take's base holds it.
    let worktree = match (&a.worktree, a.open) {
        (Some(path), false) => Some(path.clone().unwrap_or_else(|| default_worktree(repo, &id))),
        _ => None,
    };
    if worktree.is_none() {
        write(&repo.root)?;
    }
    record::append(&repo.git, &id, &created)?;
    if a.open {
        return Ok(Reply::ok(Some(&id), format!("{id} open")));
    }
    let (_, base) = take_into(repo, &id, me, worktree.as_deref())?;
    let mut text = format!("{id} taken");
    if let Some(path) = &worktree {
        write(path)?;
        let _ = write!(text, " {}", path.display());
    }
    started(repo, &id, me, &base)?;
    Ok(Reply::ok(Some(&id), text))
}

/// A directory's name, for a default worktree and a namespace.
fn dir_name(root: &Path) -> String {
    root.file_name()
        .map_or_else(|| "work".into(), |n| n.to_string_lossy().into_owned())
}

fn default_worktree(repo: &Repo, id: &str) -> PathBuf {
    let parent = repo.root.parent().unwrap_or(&repo.root);
    let name = dir_name(&repo.root);
    parent.join(format!("{name}-{}", id.to_ascii_lowercase()))
}

fn started(repo: &Repo, id: &str, me: &Session, base: &str) -> Result<(), Refusal> {
    let e = stamp(Event::new("started", id), me).with("base", base);
    record::append(&repo.git, id, &e).map(|_| ())
}

/// Take `id` at HEAD (§7.2): the lease and `work/<id>`, and with a path,
/// a worktree on that branch. Returned with how it went: the tree of the
/// checkout as it stands now, uncommitted changes included, which the
/// `started` event records as `base:` and `done` diffs against (§11.1).
/// Whatever was already changed when the work was taken is not its change.
fn take_into(
    repo: &Repo,
    id: &str,
    me: &Session,
    worktree: Option<&Path>,
) -> Result<(Took, String), Refusal> {
    let head = repo
        .git
        .resolve("HEAD")?
        .ok_or_else(|| Refusal::new("take.no-commit", "this repository has no commit yet"))?;
    let place = worktree.unwrap_or(&repo.root);
    let took = lease::take(&repo.git, id, &head, me, place)?;
    if let Some(path) = worktree.filter(|p| !p.exists()) {
        let p = path.to_string_lossy();
        let branch = format!("work/{id}");
        if !repo.git.ok(&["worktree", "add", "-q", &p, &branch])? {
            lease::release(&repo.git, id)?;
            return Err(Refusal::new(
                "take.worktree",
                format!("git could not add a worktree at {p}"),
            ));
        }
    }
    let base = crate::Git::new(place).work_tree()?;
    Ok((took, base))
}

// ── reading one document's state ───────────────────────────────────────────

/// The open document `id`, which must validate (§3.3, §4): a header the
/// reader refuses is never taken or evaluated.
fn find<'a>(idx: &Index, open: &'a [Open], id: &str) -> Result<&'a Open, Refusal> {
    if let Some(o) = open.iter().find(|o| o.doc.id() == Some(id)) {
        o.doc
            .validate(true)
            .map_err(|r| Refusal::new(r.code, format!("{}: {}; war check", o.rel, r.detail)))?;
        return Ok(o);
    }
    if idx.archived.contains_key(id) || idx.chains.contains(id) {
        return Err(Refusal::new(
            "work.closed",
            format!("{id} is closed; war log {id}"),
        ));
    }
    Err(Refusal::new(
        "work.unknown-id",
        format!("no open document {id}; war ls"),
    ))
}

fn last_field<'a>(events: &'a [Recorded], kind: &str, key: &str) -> Option<&'a str> {
    events
        .iter()
        .rev()
        .filter(|r| r.event.kind == kind)
        .find_map(|r| r.event.field(key))
}

fn strings<'a>(doc: &'a Doc, key: &str) -> Vec<&'a str> {
    str_list(doc.header.get(key))
}

/// One open document with what evaluating it reads, read once: its record,
/// the configured signers, and the blob of its file here (§4, §9.3).
struct Subject<'a> {
    repo: &'a Repo,
    o: &'a Open,
    id: &'a str,
    events: Vec<Recorded>,
    signers: Signers,
    blob: Option<String>,
}

impl<'a> Subject<'a> {
    fn new(repo: &'a Repo, idx: &Index, o: &'a Open) -> Result<Subject<'a>, Refusal> {
        let id = o.doc.id().unwrap_or(&o.doc.slug);
        let events = if idx.chains.contains(id) {
            record::events(&repo.git, id)?
        } else {
            vec![]
        };
        let file = repo.root.join(&o.rel);
        Ok(Subject {
            repo,
            o,
            id,
            events,
            signers: repo.signers(),
            blob: o.here.then(|| repo.git.blob_of(&file).ok()).flatten(),
        })
    }

    /// The session that took the work: its last `started` event's `by:`.
    fn performer(&self) -> Option<&str> {
        last_field(&self.events, "started", "by")
    }

    /// `phase` evaluated in `root` over `tree`, by session `me`. With a pass
    /// cache commands run, and a PASS is reused or stored (§8.4); without
    /// one nothing runs, and a command with no reusable PASS is UNKNOWN.
    /// With `verify`, `agent` claims and an agent review go to the blind
    /// verifier (`war done` only).
    #[allow(clippy::too_many_arguments)]
    fn evaluate(
        &self,
        phase: Phase,
        root: &Path,
        tree: Option<&str>,
        me: &str,
        performer: &str,
        cache: Option<&PassCache>,
        verify: Option<&Verify>,
    ) -> Vec<CondResult> {
        let ground = Ground {
            git: &self.repo.git,
            events: &self.events,
            signers: &self.signers,
            tree,
            blob: self.blob.as_deref(),
            cache,
            rerun: cache.is_some(),
            verify,
        };
        let evaluator = Evaluator {
            root,
            timeout: RUN_TIMEOUT,
            session: me,
            performer,
            ground: Some(ground),
        };
        evaluator.evaluate(&self.o.doc, phase)
    }
}

/// One open document read without running anything: `[start]`, and
/// `[done]` over the finished tree with that tree when it can wait on
/// someone else and the work was taken (what tells `waiting` from `taken`).
struct Read {
    start: Vec<CondResult>,
    done: Option<(String, Vec<CondResult>)>,
}

impl Subject<'_> {
    fn read(&self, me: &Session) -> Result<Read, Refusal> {
        let (repo, o) = (self.repo, self.o);
        let lease_root = lease::lease(&repo.git, self.id)?
            .map(|(l, _)| l.worktree)
            .filter(|w| w.exists());
        let root = lease_root.or_else(|| o.here.then(|| repo.root.clone()));
        let at = root.as_deref().unwrap_or(&repo.root);
        let (me, performer) = (who(me), self.performer().unwrap_or(""));
        let head_tree = repo.git.tree_of("HEAD").ok();
        let start = self.evaluate(
            Phase::Start,
            at,
            head_tree.as_deref(),
            &me,
            performer,
            None,
            None,
        );
        let waits = o
            .doc
            .phase(Phase::Done)
            .is_some_and(|t| ["sign", "review", "ci"].iter().any(|k| t.contains_key(*k)));
        let done_tree = match (&root, waits && self.performer().is_some()) {
            (Some(r), true) => crate::Git::new(r).work_tree().ok(),
            _ => None,
        };
        let done = done_tree.map(|t| {
            let d = self.evaluate(Phase::Done, at, Some(&t), &me, performer, None, None);
            (t, d)
        });
        Ok(Read { start, done })
    }
}

/// §7.1 for one open document, without running anything.
fn state_of(open: &[Open], s: &Subject, me: &Session) -> Result<Derived, Refusal> {
    let (repo, o) = (s.repo, s.o);
    let superseded = open
        .iter()
        .any(|x| x.doc.header.get("supersedes").and_then(Value::as_str) == Some(s.id));
    let held = lease::held(&repo.git, s.id)?;
    let Read { start, done } = s.read(me)?;
    let done = done.map(|(_, d)| d);
    Ok(derive(&Facts {
        events: &s.events,
        superseded,
        after: record::after_blocker(&repo.git, &strings(&o.doc, "after"))?,
        start: &start,
        done: done.as_deref(),
        held,
    }))
}

// ── take ───────────────────────────────────────────────────────────────────

pub fn take(repo: &Repo, target: &str, me: &Session, worktree: Option<Option<PathBuf>>) -> Reply {
    take_inner(repo, target, me, worktree).unwrap_or_else(refused)
}

fn take_inner(
    repo: &Repo,
    target: &str,
    me: &Session,
    worktree: Option<Option<PathBuf>>,
) -> Result<Reply, Refusal> {
    let id = repo.full_id(target);
    let idx = repo.index()?;
    let (open, _) = repo.open_docs(&idx)?;
    let o = find(&idx, &open, &id)?;
    let s = Subject::new(repo, &idx, o)?;
    let d = state_of(&open, &s, me)?;
    match d.state {
        State::Superseded => {
            return Err(Refusal::new(
                "take.superseded",
                format!("{id} is superseded"),
            ));
        }
        State::Blocked if d.on.is_some() => {
            return Err(Refusal::new("take.blocked", format!("{id} is {d}")));
        }
        _ => {}
    }
    // [start] is evaluated for real here: commands run (§4).
    let tree = repo.git.tree_of("HEAD").ok();
    let cache = PassCache::open(&repo.git)?;
    let me_s = who(me);
    let start = s.evaluate(
        Phase::Start,
        &repo.root,
        tree.as_deref(),
        &me_s,
        &me_s,
        Some(&cache),
        None,
    );
    if let Some(r) = start.iter().find(|r| r.outcome != Outcome::Pass) {
        let code = if r.outcome == Outcome::Fail { 1 } else { 2 };
        let line = format!("take.start: {id} {} {}: {}", r.key, r.outcome, r.detail);
        return Ok(Reply::not(code, "take.start", Some(&id), line));
    }
    let path = worktree.map(|p| p.unwrap_or_else(|| default_worktree(repo, &id)));
    let (took, base) = take_into(repo, &id, me, path.as_deref())?;
    if took != Took::Already {
        started(repo, &id, me, &base)?;
    }
    let title = o.doc.title().unwrap_or("");
    let mut text = format!("{id} taken: {title} ({})", o.rel);
    if let Some(p) = &path {
        let _ = write!(text, " in {}", p.display());
    }
    text.push('\n');
    let body = o.doc.body.trim();
    if !body.is_empty() {
        text.push_str(body);
        text.push('\n');
    }
    for c in strings(&o.doc, "context") {
        let _ = writeln!(text, "context: {c}");
    }
    Ok(Reply::ok(Some(&id), text))
}

// ── done ───────────────────────────────────────────────────────────────────

/// Which open document `war done` with no id means: the one this session holds.
fn which(repo: &Repo, open: &[Open], me: &Session) -> Result<String, Refusal> {
    let held: Vec<String> = lease::held_by(&repo.git, me)?
        .into_iter()
        .filter(|id| open.iter().any(|o| o.here && o.doc.id() == Some(id)))
        .collect();
    match held.as_slice() {
        [one] => Ok(one.clone()),
        [] => Err(Refusal::new(
            "done.which",
            "this session holds no work here; war done <id>",
        )),
        many => Err(Refusal::new(
            "done.which",
            format!("this session holds {}; name one", many.join(", ")),
        )),
    }
}

pub fn done(repo: &Repo, target: Option<&str>, me: &Session) -> Reply {
    done_inner(repo, target, me).unwrap_or_else(refused)
}

fn done_inner(repo: &Repo, target: Option<&str>, me: &Session) -> Result<Reply, Refusal> {
    let idx = repo.index()?;
    let (open, _) = repo.open_docs(&idx)?;
    let id = match target {
        Some(t) => repo.full_id(t),
        None => which(repo, &open, me)?,
    };
    let o = find(&idx, &open, &id)?;
    if !o.here {
        let place = lease::lease(&repo.git, &id)?.map_or_else(
            || o.branch.clone().unwrap_or_default(),
            |(l, _)| l.worktree.display().to_string(),
        );
        return Err(Refusal::new(
            "done.elsewhere",
            format!("{id} is not in this checkout; it is in {place}"),
        ));
    }
    // #515: answers given on this work become its `Decisions:`.
    crate::ask::fold_decisions(repo, &id, if o.foreign { "" } else { &o.rel })?;
    let s = Subject::new(repo, &idx, o)?;
    let Some(performer) = s.performer() else {
        return Err(Refusal::new(
            "done.not-taken",
            format!("{id} is open, not taken; war take {id}"),
        ));
    };
    // `base:` is a tree written at take; if git has since pruned it, the
    // commit the branch was made at stands in.
    let base = last_field(&s.events, "started", "base")
        .filter(|b| {
            repo.git
                .ok(&["cat-file", "-e", &format!("{b}^{{tree}}")])
                .unwrap_or(false)
        })
        .map_or_else(|| format!("refs/heads/work/{id}"), str::to_owned);
    let tree = repo.git.work_tree()?;
    if let Some(r) = limits(repo, &o.doc, &o.rel, &base, &tree)? {
        return Ok(r);
    }
    let cache = PassCache::open(&repo.git)?;
    // The blind verifier (§4.3, §4.4): spawned here, by the tool, never
    // answered by the caller.
    let verify = crate::verify::config(&repo.config).map(|config| Verify {
        config,
        id: id.clone(),
        rel: o.rel.clone(),
        text: if o.foreign {
            o.doc.render()
        } else {
            std::fs::read_to_string(repo.root.join(&o.rel)).unwrap_or_default()
        },
        base: base.clone(),
    });
    let results = s.evaluate(
        Phase::Done,
        &repo.root,
        Some(&tree),
        &who(me),
        performer,
        Some(&cache),
        verify.as_ref(),
    );
    for r in &results {
        let mut e = stamp(Event::new("result", &id).with("tree", &tree), me).with("key", &r.key);
        let cached =
            r.ran.is_none() && r.outcome == Outcome::Pass && r.detail.ends_with(": cached");
        if let Some(j) = &r.judged {
            // The verifier's verdict, in its name: the reason's first line.
            e = Event::new("result", &id)
                .with("tree", &tree)
                .with("by", "verifier")
                .with("at", &utc(lease::now()))
                .with("key", &r.key)
                .with("verifier", &j.program)
                .with(&r.kind, &format!("{} | {}", r.subject, r.outcome))
                .with(
                    "why",
                    &cap(
                        r.detail.strip_prefix("verifier: ").unwrap_or(&r.detail),
                        crate::verify::REASON_CAP,
                    ),
                );
            if let Some(u) = &j.usage {
                e = e.with("usage", u);
            }
        } else if r.ran.is_some() || cached {
            let ran = r.ran.as_ref().map(|x| (x.took, x.output.as_slice()));
            e.lines
                .extend(record::result_lines(&r.kind, &r.subject, r.outcome, ran));
        } else {
            e = e
                .with(&r.kind, &format!("{} | {}", r.subject, r.outcome))
                .with("why", &r.detail);
        }
        record::append(&repo.git, &id, &e)?;
    }
    // The meter (§12.4): the verifier's run above included.
    let budget = Budget::of(&o.doc)?;
    let spent = usage::totals(repo, &id, &record::events(&repo.git, &id)?);
    let meter = spent
        .as_ref()
        .and_then(|t| usage::line(t, budget.as_ref()))
        .map_or_else(String::new, |l| format!("{l}\n"));
    let title = o.doc.title().unwrap_or("").to_owned();
    let failing: Vec<&CondResult> = results
        .iter()
        .filter(|r| r.outcome != Outcome::Pass)
        .collect();
    match state_after_done(&results) {
        State::Done => {
            if let Some(r) = budget.and_then(|b| b.refusal(&id, spent.as_ref())) {
                return Ok(r);
            }
            let mut e =
                stamp(Event::new("done", &id).with("tree", &tree), me).with("title", &title);
            if let Some(u) = spent.as_ref().and_then(usage::event_value) {
                e = e.with("usage", &u);
            }
            close(
                repo,
                &id,
                if o.foreign { "" } else { &o.rel },
                &e,
                &format!("{id}: done {title}"),
            )?;
            Ok(Reply::ok(Some(&id), format!("{id} done\n{meter}")))
        }
        State::Waiting => {
            let on: Vec<String> = failing
                .iter()
                .map(|r| format!("{} {}", r.kind, r.subject).trim_end().to_owned())
                .collect();
            Ok(Reply::ok(
                Some(&id),
                format!("{id} waiting on {}\n{meter}", on.join(", ")),
            ))
        }
        _ => {
            let r = failing
                .iter()
                .find(|r| r.outcome == Outcome::Fail)
                .unwrap_or(&failing[0]);
            let fail = r.outcome == Outcome::Fail;
            let rule = r
                .refusal
                .unwrap_or(if fail { "done.fail" } else { "done.unknown" });
            let mut text = format!(
                "{rule}: {id} {} {}: {}",
                r.key,
                r.outcome,
                cap(&r.detail, 120)
            );
            if failing.len() > 1 {
                let _ = write!(text, " (+{} more)", failing.len() - 1);
            }
            text.push('\n');
            if let Some(ran) = r.ran.as_ref().filter(|_| fail) {
                let out = String::from_utf8_lossy(&ran.output);
                let lines: Vec<&str> = out.lines().filter(|l| !l.trim().is_empty()).collect();
                for l in &lines[lines.len().saturating_sub(FAIL_TAIL)..] {
                    let _ = writeln!(text, "  {}", cap(l, 160));
                }
            }
            text.push_str(&meter);
            Ok(Reply::not(if fail { 1 } else { 2 }, rule, Some(&id), text))
        }
    }
}

/// `s` cut to at most `n` characters, control characters as spaces.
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

/// §7.3 and §8.3: the closing event, the file removed in a commit, the chain
/// folded, the lease ended, and a `work/<id>` branch that only marked the
/// take (checked out nowhere, merged into HEAD) deleted. Pushing the branch
/// and the record (§8.5) is a later stage.
fn close(repo: &Repo, id: &str, rel: &str, e: &Event, message: &str) -> Result<(), Refusal> {
    record::append(&repo.git, id, e)?;
    let path = repo.root.join(rel);
    if !rel.is_empty() && path.is_file() {
        std::fs::remove_file(&path).map_err(|e| Refusal::new("close.io", e.to_string()))?;
        repo.git.commit_paths(&[rel], message)?;
    }
    record::fold(&repo.git, id)?;
    lease::release(&repo.git, id)?;
    let branch = format!("refs/heads/work/{id}");
    if let Some(oid) = repo.git.resolve(&branch)? {
        let wl = repo.git.run(&["worktree", "list", "--porcelain"], None)?;
        let out = !wl.lines().any(|l| l == format!("branch {branch}"));
        if out
            && repo
                .git
                .ok(&["merge-base", "--is-ancestor", &oid, "HEAD"])?
        {
            repo.git.ok(&["update-ref", "-d", &branch, &oid])?;
        }
    }
    Ok(())
}

// ── limits (§11.1) ─────────────────────────────────────────────────────────

/// Changes since `base` outside `owns` or under `limits.deny`, refused with
/// the paths grouped by directory, at most [`NAMES_SHOWN`] named, the full
/// list in a local report. The document's own file is always its to change.
/// The live guard hook in each harness is a later stage; this is the check
/// at `done`.
fn limits(
    repo: &Repo,
    doc: &Doc,
    rel: &str,
    base: &str,
    tree: &str,
) -> Result<Option<Reply>, Refusal> {
    let diff = repo.git.run(
        &["diff", "--name-status", "-z", "--no-renames", base, tree],
        None,
    )?;
    // A document another `war new` added since the base is that work's, not
    // a change of this one.
    let other_doc = |status: &str, p: &str| {
        status == "A"
            && p.strip_prefix(repo.work_dir())
                .and_then(|r| r.strip_prefix('/'))
                .is_some_and(|r| !r.contains('/') && r.ends_with(".md"))
    };
    let fields: Vec<&str> = diff.split('\0').collect();
    let changed: Vec<&str> = fields
        .chunks(2)
        .filter_map(|c| match c {
            [status, p] if !p.is_empty() && *p != rel && !other_doc(status, p) => Some(*p),
            _ => None,
        })
        .collect();
    let owns = doc.owns();
    let own_deny = doc.header.get("limits").and_then(|l| l.get("deny"));
    let mut deny = repo.deny();
    deny.extend(str_list(own_deny));
    deny.retain(|d| !TOOL_NAMES.contains(d));
    let denied: Vec<&str> = changed
        .iter()
        .copied()
        .filter(|p| deny.iter().any(|d| path_in(d, p)))
        .collect();
    // An empty `owns` sets no bound.
    let outside: Vec<&str> = changed
        .iter()
        .copied()
        .filter(|p| !owns.is_empty() && !owns.iter().any(|g| path_in(g, p)))
        .filter(|p| !denied.contains(p))
        .collect();
    if denied.is_empty() && outside.is_empty() {
        return Ok(None);
    }
    let id = doc.id().unwrap_or("");
    let (rule, what, paths) = if denied.is_empty() {
        ("limits.outside-owns", "outside owns", &outside)
    } else {
        ("limits.denied", "under limits.deny", &denied)
    };
    let mut report = String::new();
    for (label, list) in [("denied", &denied), ("outside owns", &outside)] {
        for p in list.iter() {
            let _ = writeln!(report, "{label}\t{p}");
        }
    }
    let shown = repo.report(&format!("{id}-paths.txt"), &report)?;
    let total = denied.len() + outside.len();
    let mut text = format!(
        "{rule}: {id} changed {} path(s) {what}; full list: {shown}\n",
        paths.len()
    );
    if total > paths.len() {
        let _ = writeln!(
            text,
            "  ({} more under the other rule)",
            total - paths.len()
        );
    }
    text.push_str(&grouped(paths, NAMES_SHOWN));
    Ok(Some(Reply::not(1, rule, Some(id), text)))
}

/// Paths grouped by directory, `cap` names at most, then how many more.
pub fn grouped(paths: &[&str], cap: usize) -> String {
    let mut by: std::collections::BTreeMap<&str, Vec<&str>> = Default::default();
    for p in paths {
        let (dir, name) = p.rsplit_once('/').unwrap_or((".", p));
        by.entry(dir).or_default().push(name);
    }
    let (mut out, mut shown) = (String::new(), 0);
    for (dir, names) in by {
        if shown >= cap {
            break;
        }
        let take: Vec<&str> = names.iter().copied().take(cap - shown).collect();
        shown += take.len();
        let rest = names.len() - take.len();
        let _ = write!(out, "  {dir}/: {}", take.join(", "));
        if rest > 0 {
            let _ = write!(out, " (+{rest})");
        }
        out.push('\n');
    }
    if paths.len() > shown {
        let _ = writeln!(out, "  … {} more", paths.len() - shown);
    }
    out
}

// ── drop ───────────────────────────────────────────────────────────────────

pub fn drop(repo: &Repo, target: &str, why: &str, me: &Session) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        if why.trim().is_empty() {
            return Err(Refusal::new("drop.why", "say why: war drop <id> \"<why>\""));
        }
        let id = repo.full_id(target);
        let idx = repo.index()?;
        let (open, _) = repo.open_docs(&idx)?;
        let o = find(&idx, &open, &id)?;
        let title = o.doc.title().unwrap_or("").to_owned();
        let e = stamp(Event::new("dropped", &id), me)
            .with("title", &title)
            .with("why", why.trim());
        let rel = if o.here && !o.foreign {
            o.rel.as_str()
        } else {
            ""
        };
        close(repo, &id, rel, &e, &format!("{id}: dropped {title}"))?;
        Ok(Reply::ok(Some(&id), format!("{id} dropped")))
    };
    run().unwrap_or_else(refused)
}

// ── sign (human only; never served over MCP) ───────────────────────────────

/// How `war sign` was asked.
pub struct SignArgs {
    /// The signer; otherwise the one whose listed key the agent holds.
    pub signer: Option<String>,
    /// Print the batch and sign nothing: the request half.
    pub list: bool,
    /// Sign without asking on the terminal (the agent still confirms).
    pub yes: bool,
    /// Stdin is a terminal a person can answer on.
    pub terminal: bool,
}

/// Whether a `sign` result names `name` (`"owner"` or `"a|b"`).
fn names(r: &CondResult, name: &str) -> bool {
    r.kind == "sign" && r.subject.split('|').any(|n| n.trim() == name)
}

/// Everything waiting on `name` (§9.2): each open document's `[start]`
/// over its blob, and its `[done]` over the finished tree when nothing but
/// someone else's act is left, wherever a `sign` naming `name` is not PASS.
fn waiting_on(repo: &Repo, name: &str, me: &Session) -> Result<Vec<sign::Item>, Refusal> {
    let idx = repo.index()?;
    let (open, _) = repo.open_docs(&idx)?;
    let mut items = Vec::new();
    for o in &open {
        let Some(id) = o.doc.id().filter(|_| o.doc.validate(true).is_ok()) else {
            continue;
        };
        let s = Subject::new(repo, &idx, o)?;
        let read = s.read(me)?;
        let item = |phase, covers: &str| sign::Item {
            id: id.to_owned(),
            title: o.doc.title().unwrap_or("").to_owned(),
            phase,
            covers: covers.to_owned(),
        };
        let unsigned = |r: &CondResult| names(r, name) && r.outcome != Outcome::Pass;
        if let Some(blob) = &s.blob
            && read.start.iter().any(unsigned)
        {
            items.push(item(Phase::Start, blob));
        }
        if let Some((tree, done)) = &read.done {
            let rest: Vec<CondResult> = done.iter().filter(|r| !unsigned(r)).cloned().collect();
            if done.iter().any(unsigned) && state_after_done(&rest) != State::Taken {
                items.push(item(Phase::Done, tree));
            }
        }
    }
    Ok(items)
}

/// `war sign`: one sitting, one confirmation, one signature (§9.2).
pub fn sign(
    repo: &Repo,
    a: &SignArgs,
    me: &Session,
    confirm: &mut dyn FnMut(&str) -> bool,
) -> Reply {
    let mut run = || -> Result<Reply, Refusal> {
        let signers = repo.signers();
        let agent = if a.list && a.signer.is_some() {
            None
        } else {
            Some(sign::agent_keys()?)
        };
        let (name, key) = sign::choose(&signers, agent.as_deref(), a.signer.as_deref())?;
        let items = waiting_on(repo, &name, me)?;
        if items.is_empty() {
            return Ok(Reply::ok(None, format!("nothing waits on {name}")));
        }
        let mut screen = format!("{} waiting on {name}:\n", items.len());
        for i in &items {
            let short = &i.covers[..i.covers.len().min(12)];
            let _ = writeln!(
                screen,
                "  {}  {:<5}  {short}  {}",
                i.id,
                i.phase.key(),
                i.title
            );
        }
        if a.list {
            screen.push_str("signed nothing (--list)\n");
            return Ok(Reply::ok(None, screen));
        }
        if !a.yes && !a.terminal {
            return Err(Refusal::new(
                "sign.not-a-terminal",
                "stdin is not a terminal to confirm on; run war sign in one, or --yes",
            ));
        }
        if !a.yes && !confirm(&screen) {
            return Err(Refusal::new("sign.declined", "signed nothing"));
        }
        let batch = sign::sign_batch(&repo.git, &name, &key, &utc(lease::now()), &items)?;
        Ok(Reply::ok(
            None,
            format!(
                "{name} signed {} in one batch {}",
                items.len(),
                &batch[..batch.len().min(12)]
            ),
        ))
    };
    run().unwrap_or_else(refused)
}

// ── ls ─────────────────────────────────────────────────────────────────────

pub fn ls(repo: &Repo, graph: bool, me: &Session) -> Reply {
    ls_with(repo, graph, false, me)
}

/// [`ls`], and with `meter` each taken document's meter (§12.4).
pub fn ls_with(repo: &Repo, graph: bool, meter: bool, me: &Session) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let idx = repo.index()?;
        let (open, _) = repo.open_docs(&idx)?;
        let mut rows = Vec::new();
        let mut meters = std::collections::HashMap::new();
        for o in &open {
            let s = Subject::new(repo, &idx, o)?;
            let first = s.events.first().and_then(|r| r.event.field("at"));
            let at = first.unwrap_or("").to_owned();
            let d = state_of(&open, &s, me)?;
            let line = (meter && d.state == State::Taken)
                .then(|| usage::totals(repo, s.id, &s.events))
                .flatten()
                .and_then(|t| usage::line(&t, Budget::of(&o.doc).ok()?.as_ref()));
            meters.insert(s.id.to_owned(), line);
            rows.push((at, s.id.to_owned(), o, d));
        }
        rows.sort_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)));
        if graph {
            rows = topo(rows);
        }
        let mut text = String::new();
        for (_, id, o, d) in &rows {
            let _ = write!(text, "{id} {d}: {}", cap(o.doc.title().unwrap_or(""), 60));
            let after = strings(&o.doc, "after");
            if graph && !after.is_empty() {
                let _ = write!(text, " <- {}", after.join(", "));
            }
            if let Some(Some(m)) = meters.get(id) {
                let _ = write!(text, "; {m}");
            }
            text.push('\n');
        }
        match rows.iter().find(|r| r.3.state == State::Open) {
            Some((_, id, o, _)) => {
                let t = cap(o.doc.title().unwrap_or(""), 60);
                let _ = writeln!(text, "next: war take {id} ({t})");
            }
            None if rows.is_empty() => {
                text.push_str("next: war new \"<title>\" --done \"<test command>\"\n");
            }
            None => text.push_str("next: nothing ready\n"),
        }
        Ok(Reply::ok(None, text))
    };
    run().unwrap_or_else(refused)
}

/// One `war ls` row: creation time, id, the document, its state.
type Row<'a> = (String, String, &'a Open, Derived);

/// Rows with each `after` id before the rows that name it, otherwise in order.
fn topo(rows: Vec<Row<'_>>) -> Vec<Row<'_>> {
    let mut left = rows;
    let mut out = Vec::new();
    while !left.is_empty() {
        let ids: Vec<String> = left.iter().map(|r| r.1.clone()).collect();
        let i = left
            .iter()
            .position(|r| {
                !strings(&r.2.doc, "after")
                    .iter()
                    .any(|a| ids.iter().any(|x| x == a))
            })
            .unwrap_or(0);
        out.push(left.remove(i));
    }
    out
}

// ── log ────────────────────────────────────────────────────────────────────

/// Finished documents a listing names before it says how many more.
pub const LOG_LINES: usize = 20;

pub fn log(repo: &Repo, query: &[String]) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let idx = repo.index()?;
        if let [one] = query {
            let id = repo.full_id(one);
            if crate::valid_id(&id) && (idx.archived.contains_key(&id) || idx.chains.contains(&id))
            {
                return events_text(repo, &id);
            }
        }
        if idx.order.is_empty() {
            return Ok(Reply::ok(
                None,
                "no finished work here (none finished, or the record is not fetched)",
            ));
        }
        let words: Vec<String> = query.iter().map(|w| w.to_lowercase()).collect();
        let all = repo.finished(&idx, usize::MAX)?;
        let hits: Vec<String> = all
            .iter()
            .filter_map(|(id, e)| {
                let title = e.field("title").unwrap_or("");
                let mut line = format!("{id} {}: {}", e.kind, cap(title, 60));
                if let Some(why) = e.field("why") {
                    let _ = write!(line, " (why: {})", cap(why, 60));
                }
                let hay = line.to_lowercase();
                words
                    .iter()
                    .all(|w| hay.contains(w.as_str()))
                    .then_some(line)
            })
            .collect();
        if hits.is_empty() {
            return Ok(Reply::ok(
                None,
                format!("no finished work matches \"{}\"", query.join(" ")),
            ));
        }
        let mut text: String = hits
            .iter()
            .take(LOG_LINES)
            .map(|l| format!("{l}\n"))
            .collect();
        if hits.len() > LOG_LINES {
            let _ = writeln!(text, "… {} more: war log <words>", hits.len() - LOG_LINES);
        }
        Ok(Reply::ok(None, text))
    };
    run().unwrap_or_else(refused)
}

/// One line per event: kind, time, actor, and what it says.
fn events_text(repo: &Repo, id: &str) -> Result<Reply, Refusal> {
    let mut text = String::new();
    for r in record::events(&repo.git, id)? {
        let e = &r.event;
        let mut line = format!(
            "{} {} {}",
            e.kind,
            e.field("at").unwrap_or("-"),
            e.field("by").unwrap_or("-")
        );
        let skip = ["id", "tree", "by", "at", "tail", "slug", "base"];
        let said: Vec<&str> = e
            .lines
            .iter()
            .filter(|l| {
                let key = l.split_once(": ").map_or(l.as_str(), |(k, _)| k);
                !skip.contains(&key)
            })
            .map(String::as_str)
            .collect();
        if !said.is_empty() {
            let _ = write!(line, " {}", said.join("; "));
        }
        let _ = writeln!(text, "{}", cap(&line, 196));
    }
    Ok(Reply::ok(Some(id), text))
}

// ── repeat suppression ─────────────────────────────────────────────────────

/// A session's identity for repeat suppression, or None: a plain shell with
/// no `OPENWARRANT_SESSION_ID` is no one in particular, and a fresh context
/// must never be told "unchanged".
pub fn identity(s: &Session) -> Option<String> {
    (s.harness != "shell" || !s.id.starts_with("sid-")).then(|| who(s))
}

/// `text`, or `unchanged (<digest8>)` when this session was given exactly
/// these bytes under `key` in this checkout the last time it asked. `full`
/// reprints. The record is digests only, under `<common git dir>/ow/seen/`.
pub fn repeat(repo: &Repo, me: &Session, key: &str, text: &str, full: bool) -> String {
    let Some(path) = seen_path(repo, me) else {
        return text.to_owned();
    };
    let digest = record::hex(&Sha256::digest(text.as_bytes()))[..8].to_owned();
    let old = std::fs::read_to_string(&path).unwrap_or_default();
    let mut kept: Vec<(String, String)> = old
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(k, d)| (k.to_owned(), d.to_owned()))
        .collect();
    let same = kept.iter().any(|(k, d)| k == key && *d == digest);
    kept.retain(|(k, _)| k != key);
    kept.push((key.to_owned(), digest.clone()));
    let body: String = kept.iter().map(|(k, d)| format!("{k}\t{d}\n")).collect();
    let _ = std::fs::write(&path, body);
    if same && !full {
        format!("unchanged ({digest})\n")
    } else {
        text.to_owned()
    }
}

/// The file [`repeat`] keeps for `me` in this checkout, or None: no
/// identity, or no git directory to keep it in.
fn seen_path(repo: &Repo, me: &Session) -> Option<PathBuf> {
    let who = identity(me)?;
    let file = Sha256::digest(format!("{who}\0{}", repo.root.display()));
    let dir = repo.git.local_dir("seen").ok()?;
    Some(dir.join(&record::hex(&file)[..16]))
}

/// Forget what [`repeat`] recorded for `me` in this checkout. A compacted
/// context no longer holds what `take`, `ls` or `log` printed, so the next
/// call prints in full rather than `unchanged`.
pub fn forget(repo: &Repo, me: &Session) {
    if let Some(path) = seen_path(repo, me) {
        let _ = std::fs::remove_file(path);
    }
}

// ── held: the session-start brief ──────────────────────────────────────────

/// The most [`held`] prints: a harness adds it to the agent's context at
/// every session start and after every compaction, unasked (§1 goal 2).
pub const HELD_BUDGET: usize = 2048;

/// The work `me` holds here, for a harness's session-start hook (`war hook
/// context`), so an agent has it with no call. One held document: its id,
/// title and path, its `context` pointers, then its body. Several: one line
/// each, with their pointers. At most `budget` bytes; a longer brief is cut
/// at a line and says where the rest is. Empty when nothing is held, and on
/// any failure: a session start is never held up.
pub fn held(repo: &Repo, me: &Session, budget: usize) -> String {
    let run = || -> Result<String, Refusal> {
        let ids = lease::held_by(&repo.git, me)?;
        if ids.is_empty() {
            return Ok(String::new());
        }
        let idx = repo.index()?;
        let (open, _) = repo.open_docs(&idx)?;
        let docs: Vec<&Open> = ids
            .iter()
            .filter_map(|id| open.iter().find(|o| o.doc.id() == Some(id.as_str())))
            .collect();
        let mut text = String::new();
        for o in &docs {
            let id = o.doc.id().unwrap_or("");
            let title = cap(o.doc.title().unwrap_or(""), 120);
            let _ = write!(
                text,
                "OpenWarrant: this session holds {id}: {title} ({})",
                o.rel
            );
            if let Some((l, _)) = lease::lease(&repo.git, id)?
                && l.worktree != repo.root
            {
                let _ = write!(text, " in {}", l.worktree.display());
            }
            text.push('\n');
            for c in strings(&o.doc, "context") {
                let _ = writeln!(text, "context: {}", cap(c, 200));
            }
            let body = o.doc.body.trim();
            if docs.len() == 1 && !body.is_empty() {
                text.push_str(body);
                text.push('\n');
            }
        }
        let rel = docs.first().map_or("work/", |o| o.rel.as_str());
        Ok(fit(text, budget, rel))
    };
    run().unwrap_or_default()
}

/// `text` within `budget` bytes: whole, or cut at the last line that fits
/// with a closing line naming the file that holds the rest.
fn fit(text: String, budget: usize, rel: &str) -> String {
    if text.len() <= budget {
        return text;
    }
    let tail = format!("… cut to {budget} bytes; the rest is in {rel}\n");
    let mut at = budget.saturating_sub(tail.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let at = text[..at].rfind('\n').map_or(at, |i| i + 1);
    format!("{}{tail}", &text[..at])
}

// ── init --format 2 ────────────────────────────────────────────────────────

/// The agent block (at most 6 lines, markers included), between the markers
/// 1.x uses in `AGENTS.md`.
pub const AGENT_BLOCK: &str = "<!-- openwarrant:begin -->
Work items are `work/*.md` (OpenWarrant 2.0), handled by the `war` CLI: `ls`, `take <id>`,
`new \"<title>\" --owns <glob> --done \"<test>\"`, `done`, `drop <id> \"<why>\"`.
`war done` runs the checks; it refuses changes outside `owns`, and a worker's own verdict.
<!-- openwarrant:end -->
";

const BEGIN: &str = "<!-- openwarrant:begin -->";
const END: &str = "<!-- openwarrant:end -->";

/// `text` with its block set to [`AGENT_BLOCK`]: the lines between the
/// markers replaced, or the block appended. Bytes outside are kept.
pub fn upsert_block(text: &str) -> Result<String, Refusal> {
    let begins = text.lines().filter(|l| l.trim() == BEGIN).count();
    let ends = text.lines().filter(|l| l.trim() == END).count();
    match (begins, ends) {
        (0, 0) => {
            let sep = match text {
                "" => "",
                t if t.ends_with("\n\n") => "",
                t if t.ends_with('\n') => "\n",
                _ => "\n\n",
            };
            Ok(format!("{text}{sep}{AGENT_BLOCK}"))
        }
        (1, 1) => {
            let b = text.find(BEGIN).expect("counted");
            let e = text[b..].find(END).map(|i| b + i).ok_or_else(|| {
                Refusal::new("init.block", "the end marker comes before the begin marker")
            })?;
            let after = text[e + END.len()..]
                .strip_prefix('\n')
                .unwrap_or(&text[e + END.len()..]);
            Ok(format!("{}{AGENT_BLOCK}{after}", &text[..b]))
        }
        _ => Err(Refusal::new(
            "init.block",
            "AGENTS.md holds a broken or second openwarrant block",
        )),
    }
}

/// A namespace from a directory name: its letters and digits, upper case,
/// starting at the first letter, at most 4; `WK` when there are none.
pub fn namespace_from(name: &str) -> String {
    let ns: String = name
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .skip_while(|c| !c.is_ascii_alphabetic())
        .take(4)
        .collect::<String>()
        .to_ascii_uppercase();
    if ns.is_empty() { "WK".into() } else { ns }
}

/// `war init --format 2`: a minimal `openwarrant.toml` and the agent block.
/// Refused in a 1.x repository, which `war upgrade` migrates.
pub fn init(root: &Path, namespace: Option<&str>) -> Reply {
    init_with(root, namespace, None)
}

/// [`init`], and with `verifier` (a harness and its default argv,
/// [`crate::verify::detect`]) a `[verify]` table when the configuration has
/// none, new or existing.
pub fn init_with(
    root: &Path,
    namespace: Option<&str>,
    verifier: Option<(&str, Vec<String>)>,
) -> Reply {
    let run = || -> Result<Reply, Refusal> {
        let git = crate::Git::new(root);
        if !git.ok(&["rev-parse", "--git-dir"])? {
            return Err(Refusal::new("init.no-git", "not a git repository"));
        }
        let config = root.join(crate::work::CONFIG);
        let name = dir_name(root);
        let ns = match namespace {
            Some(ns) => ns.to_owned(),
            None => namespace_from(&name),
        };
        if !crate::valid_id(&format!("{ns}-0000")) {
            return Err(Refusal::new(
                "init.namespace",
                format!("{ns:?} is not [A-Z][A-Z0-9]*"),
            ));
        }
        let mut wrote = vec![];
        let verified = std::cell::Cell::new(None);
        let with_verify = |text: &str| match &verifier {
            Some((h, argv))
                if !text
                    .parse::<Table>()
                    .is_ok_and(|t| t.contains_key("verify")) =>
            {
                verified.set(Some(*h));
                let sep = if text.ends_with('\n') || text.is_empty() {
                    ""
                } else {
                    "\n"
                };
                Some(format!("{text}{sep}{}", crate::verify::table_text(h, argv)))
            }
            _ => None,
        };
        let write_config = |text: &str| {
            std::fs::write(&config, text).map_err(|e| Refusal::new("init.io", e.to_string()))
        };
        match std::fs::read_to_string(&config) {
            Ok(t) if crate::work::is_format2_text(&t) => {
                if let Some(new) = with_verify(&t) {
                    write_config(&new)?;
                    wrote.push(crate::work::CONFIG);
                }
            }
            Ok(_) => {
                return Err(Refusal::new(
                    "init.format-1",
                    "this repository is on 1.x; war upgrade migrates it",
                ));
            }
            Err(_) => {
                let mut d = toml_edit::DocumentMut::new();
                let mut p = toml_edit::Table::new();
                p["name"] = toml_edit::value(name.as_str());
                p["namespace"] = toml_edit::value(ns.as_str());
                p["format"] = toml_edit::value(2);
                d["project"] = toml_edit::Item::Table(p);
                let text = d.to_string();
                write_config(&with_verify(&text).unwrap_or(text))?;
                wrote.push(crate::work::CONFIG);
            }
        }
        // #515: native question capture, into this repository only.
        let (capture, _) = crate::capture::plan(root, true);
        crate::capture::apply(root, &capture)?;
        let agents = root.join("AGENTS.md");
        let old = std::fs::read_to_string(&agents).unwrap_or_default();
        let new = upsert_block(&old)?;
        if new != old {
            std::fs::write(&agents, new).map_err(|e| Refusal::new("init.io", e.to_string()))?;
            wrote.push("AGENTS.md");
        }
        // §8.5: the record travels with the remote once it is fetched.
        if git.ok(&["remote", "get-url", "origin"])? {
            let fetch = git
                .run(&["config", "--get-all", "remote.origin.fetch"], None)
                .unwrap_or_default();
            if !fetch.lines().any(|l| l.contains("refs/ow/")) {
                git.run(
                    &[
                        "config",
                        "--add",
                        "remote.origin.fetch",
                        "+refs/ow/*:refs/ow/*",
                    ],
                    None,
                )?;
            }
        }
        let ns = Repo::open(root).map_or(ns, |r| r.ns().to_owned());
        let capture =
            (!capture.is_empty()).then(|| format!("{} question capture files", capture.len()));
        let wrote: Vec<&str> = wrote.into_iter().chain(capture.as_deref()).collect();
        Ok(Reply::ok(
            None,
            match wrote.as_slice() {
                [] => format!("format 2 ({ns}): already set up"),
                w => {
                    let mut line = format!("format 2 ({ns}): wrote {}", w.join(", "));
                    if let Some(h) = verified.get() {
                        let _ = write!(line, "; verifier: {h}");
                    }
                    line
                }
            },
        ))
    };
    run().unwrap_or_else(refused)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_edit_keeps_comments_order_and_the_body() {
        let text = "+++\n# why this exists\ntitle = \"T\" # inline\nzeta = 1\nalpha = 2\n[done]\nrun = [\"true\"]\n+++\nBody.\n";
        let out = edit_header(text, |d| d["id"] = toml_edit::value("OW-7K3Q")).unwrap();
        assert!(out.contains("# why this exists\ntitle = \"T\" # inline\nzeta = 1\nalpha = 2\n"));
        assert!(out.ends_with("+++\nBody.\n"));
        let doc = Doc::parse(&out).unwrap();
        assert_eq!(doc.id(), Some("OW-7K3Q"));
        assert!(edit_header("no header", |_| {}).is_err());
    }

    #[test]
    fn the_new_header_reads_back_and_validates() {
        let a = NewArgs {
            title: "Refresh \"expired\" tokens".into(),
            owns: vec!["src/auth/**".into()],
            done: vec!["cargo test -p auth".into()],
            after: vec!["OW-AAAA".into()],
            distinct: Some("not the login flow".into()),
            ..NewArgs::default()
        };
        let doc = Doc::parse(&format!("+++\n{}+++\n", header_text("OW-7K3Q", &a))).unwrap();
        doc.validate(true).unwrap();
        assert_eq!(doc.title(), Some("Refresh \"expired\" tokens"));
        assert_eq!(doc.owns(), ["src/auth/**"]);
        assert_eq!(doc.distinct(), Some("not the login flow"));
    }

    #[test]
    fn the_agent_block_is_six_lines_and_upserts_in_place() {
        assert!(AGENT_BLOCK.lines().count() <= 6);
        let once = upsert_block("# Mine\n").unwrap();
        assert_eq!(once, format!("# Mine\n\n{AGENT_BLOCK}"));
        assert_eq!(upsert_block(&once).unwrap(), once, "idempotent");
        let stale = "a\n<!-- openwarrant:begin -->\nold\n<!-- openwarrant:end -->\nz\n";
        assert_eq!(upsert_block(stale).unwrap(), format!("a\n{AGENT_BLOCK}z\n"));
        let two = format!("{AGENT_BLOCK}{AGENT_BLOCK}");
        assert_eq!(upsert_block(&two).unwrap_err().code, "init.block");
        assert_eq!(
            upsert_block("<!-- openwarrant:end -->\n<!-- openwarrant:begin -->\n")
                .unwrap_err()
                .code,
            "init.block"
        );
    }

    #[test]
    fn grouped_caps_names() {
        let paths: Vec<String> = (0..14).map(|i| format!("src/f{i:02}.rs")).collect();
        let mut refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        refs.push("top.txt");
        let out = grouped(&refs, NAMES_SHOWN);
        assert_eq!(out.matches(".rs").count() + out.matches(".txt").count(), 10);
        assert!(out.contains("  … 5 more"), "{out}");
        assert!(out.starts_with("  ./: top.txt\n"), "{out}");
    }

    #[test]
    fn namespaces_from_names() {
        assert_eq!(namespace_from("a12-verbs"), "A12V");
        assert_eq!(namespace_from("9lives"), "LIVE");
        assert_eq!(namespace_from("openwarrant"), "OPEN");
        assert_eq!(namespace_from("123"), "WK");
    }

    #[test]
    fn identity_needs_a_harness_or_a_named_session() {
        let s = |harness, id: &str| Session {
            harness,
            id: id.into(),
            pid: 0,
            start: 0,
            daemon: false,
        };
        assert_eq!(identity(&s("shell", "sid-42")), None);
        assert_eq!(
            identity(&s("shell", "named")).as_deref(),
            Some("shell:named")
        );
        assert_eq!(identity(&s("claude", "abc")).as_deref(), Some("claude:abc"));
    }
}
