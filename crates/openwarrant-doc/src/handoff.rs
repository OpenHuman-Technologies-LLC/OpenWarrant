// SPDX-License-Identifier: Apache-2.0
//! A handoff (`kind = "handoff"`): the one file a writer leaves for an
//! implementer (docs/design/lean-cut.md). It holds the objective, then numbered
//! items (`## 1. Title`), each with `check:` lines and, once finished, a
//! `- done` line written in its last commit.
//!
//! Nothing here asks the implementer for a step, because every agent step
//! re-sends its whole context. The template (`handoff/template.md`) asks the
//! writer for a contract, not a procedure: the checks, the regions to read,
//! the costly decisions and the traps, and nothing the scope does not ask
//! (Argos 0.8: every handoff of trials 9 and 10 added a gate ritual that cost
//! the implementer 12-14M tokens at the end; `audit/WASTE.md`). `war brief`
//! prints the current item. `war check` lints the file, and `war check
//! --baseline` runs its checks once before any work ([`baseline`]). Git's
//! `reference-transaction` hook ([`gate`]) runs the checks when a release tag
//! is made, and refuses the tag while one fails.

mod baseline;
pub use baseline::run as baseline;

use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use crate::lease::Session;
use crate::record::{Event, PassCache};
use crate::verbs::Reply;
use crate::work::{Open, Repo};
use crate::{Doc, Refusal};

pub const KIND: &str = "handoff";

/// The line every handoff starts with. It is for a reader with nothing else
/// to go on; a strong one can skip it.
pub fn read_line(rel: &str) -> String {
    format!(
        "Read: this file once, whole (`grep -n '^## ' {rel}` lists its items). \
         Then read only the line ranges it names, not the files around them, and \
         each reference under Not checked here before writing that path. Write each \
         unit whole, then run the checks together, quietly. An item is finished by \
         a `- done` line under it, in its last commit. The release tag runs every \
         `check:` and is refused while one fails, so nothing else needs re-running \
         or reporting unless the scope asks."
    )
}

/// The body `war new --handoff` writes: the template, which `war check`
/// refuses until its item has a check.
pub fn skeleton(rel: &str) -> String {
    include_str!("handoff/template.md").replace("{read}", &read_line(rel))
}

pub fn is_handoff(doc: &Doc) -> bool {
    doc.header.get("kind").and_then(toml::Value::as_str) == Some(KIND)
}

/// A handoff with items, every one of which says done.
pub fn finished(doc: &Doc) -> bool {
    let items = items(&doc.body);
    is_handoff(doc) && !items.is_empty() && items.iter().all(|i| i.done)
}

/// One numbered item: its heading's number and title, its text from the
/// heading to the next `#`/`##` heading, its checks, and whether it says done.
#[derive(Debug)]
pub struct Item<'a> {
    pub n: u32,
    pub title: &'a str,
    /// 1-based line of its heading in the body.
    pub line: usize,
    pub text: String,
    pub checks: Vec<&'a str>,
    /// `check:` lines with nothing after them.
    pub empty: usize,
    pub done: bool,
}

/// `## 12. Title` gives (12, "Title").
fn heading(l: &str) -> Option<(u32, &str)> {
    let rest = l.strip_prefix("## ")?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let n = rest[..digits].parse().ok()?;
    let title = rest[digits..].strip_prefix(". ")?.trim();
    Some((n, title))
}

/// A list line that says done: `- done`, `- done at 3f2c1ab: …`, `* **Done**`.
fn says_done(l: &str) -> bool {
    let Some(rest) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) else {
        return false;
    };
    let rest = rest.trim_start();
    let rest = rest.strip_prefix("**").unwrap_or(rest).to_ascii_lowercase();
    rest.strip_prefix("done").is_some_and(|after| {
        after
            .chars()
            .next()
            .is_none_or(|c| !c.is_ascii_alphanumeric())
    })
}

/// `## Progress`: a ticket's section, which an implementer used to tickets
/// also writes under a handoff's item. It stays in the item, so its `- done`
/// counts (Argos 0.8 trial 9 round 3: a `## Progress` ended item 1, and the
/// implementer spent 36 steps finding out why its `- done` did not count).
fn progress(l: &str) -> bool {
    let t = l.strip_prefix("## ").unwrap_or_default().trim();
    t.trim_end_matches(':').eq_ignore_ascii_case("progress")
}

/// `check: cmd` (or `- check: cmd`): Some(cmd), empty when nothing follows.
fn check(l: &str) -> Option<&str> {
    let l = l.trim_start();
    let l = l
        .strip_prefix("- ")
        .or_else(|| l.strip_prefix("* "))
        .unwrap_or(l);
    l.strip_prefix("check:").map(str::trim)
}

/// The numbered items of a body, in file order, outside code fences.
pub fn items(body: &str) -> Vec<Item<'_>> {
    let mut out: Vec<Item> = Vec::new();
    let mut fence = false;
    let mut open = false;
    for (i, l) in body.lines().enumerate() {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            fence = !fence;
        }
        if !fence && let Some((n, title)) = heading(l) {
            out.push(Item {
                n,
                title,
                line: i + 1,
                text: String::new(),
                checks: vec![],
                empty: 0,
                done: false,
            });
            open = true;
        } else if !fence && (l.starts_with("## ") || l.starts_with("# ")) && !progress(l) {
            open = false;
        }
        let Some(item) = out.last_mut().filter(|_| open) else {
            continue;
        };
        item.text.push_str(l);
        item.text.push('\n');
        if fence {
            continue;
        }
        match check(l) {
            Some("") => item.empty += 1,
            Some(c) => item.checks.push(c),
            None => item.done |= says_done(l),
        }
    }
    out
}

/// What `war check` refuses in a handoff, each with its rule. `text` is the
/// whole file, so a line number is the file's.
pub fn lint(rel: &str, text: &str, doc: &Doc) -> Vec<Refusal> {
    let items = items(&doc.body);
    let offset = text
        .lines()
        .count()
        .saturating_sub(doc.body.lines().count());
    let mut out = vec![];
    if items.is_empty() {
        out.push(Refusal::new(
            "handoff.no-items",
            format!("{rel}: a handoff lists its work as `## 1. Title`, `## 2. Title`, …"),
        ));
    }
    for (want, it) in (1..).zip(&items) {
        let at = format!("{rel}:{}: item {} ({})", it.line + offset, it.n, it.title);
        if it.n != want {
            out.push(Refusal::new(
                "handoff.order",
                format!("{at}: items are numbered 1, 2, … in the order they are done; want {want}"),
            ));
        }
        if it.empty > 0 {
            out.push(Refusal::new(
                "handoff.empty-check",
                format!("{at}: a `check:` line names no command"),
            ));
        }
        if it.checks.is_empty() {
            out.push(Refusal::new(
                "handoff.no-check",
                format!("{at}: no `check:` line; a requirement is observable, so name the command that shows it"),
            ));
        }
    }
    out
}

/// The sections of `spec/` an item links (`spec/x.md#heading`), each from its
/// heading to the next heading of the same or a higher level.
fn linked(root: &Path, text: &str) -> String {
    let mut out = String::new();
    let mut seen: Vec<&str> = vec![];
    for (at, _) in text.match_indices("spec/") {
        let link = &text[at..];
        let end = link
            .find(|c: char| c.is_whitespace() || matches!(c, ')' | ']' | '`' | '"' | '\'' | ','))
            .unwrap_or(link.len());
        let link = link[..end].trim_end_matches('.');
        let Some((file, anchor)) = link.split_once('#') else {
            continue;
        };
        if seen.contains(&link) || !file.ends_with(".md") {
            continue;
        }
        seen.push(link);
        let Ok(spec) = std::fs::read_to_string(root.join(file)) else {
            let _ = writeln!(out, "\n{link}: not found");
            continue;
        };
        let (mut level, mut took) = (0, String::new());
        for l in spec.lines() {
            let hashes = l.bytes().take_while(|b| *b == b'#').count();
            let is_heading = (1..=6).contains(&hashes) && l[hashes..].starts_with(' ');
            if level > 0 && is_heading && hashes <= level {
                break;
            }
            if level == 0 && is_heading && crate::refs::anchor(l[hashes..].trim()) == anchor {
                level = hashes;
            }
            if level > 0 {
                took.push_str(l);
                took.push('\n');
            }
        }
        if took.is_empty() {
            let _ = writeln!(out, "\n{link}: no such heading");
        } else {
            let _ = write!(out, "\n{file}:\n{took}");
        }
    }
    out
}

/// `war brief`: each open handoff's first unfinished item, whole, with the
/// spec sections it links; `all` prints every handoff whole. It writes nothing.
pub fn brief(repo: &Repo, all: bool) -> Result<Reply, Refusal> {
    let idx = repo.index()?;
    let (open, _) = repo.open_docs(&idx)?;
    let mut text = String::new();
    for o in open
        .iter()
        .filter(|o| o.here && !o.foreign && is_handoff(&o.doc))
    {
        let items = items(&o.doc.body);
        let done = items.iter().filter(|i| i.done).count();
        let title = o.doc.title().unwrap_or("");
        let _ = writeln!(
            text,
            "{} ({title}): {done} of {} items done",
            o.rel,
            items.len()
        );
        if all {
            text.push_str(&o.doc.body);
            continue;
        }
        let gate = runs(repo, &o.doc);
        if !gate.is_empty() {
            let _ = writeln!(text, "The release tag also runs: {}", gate.join("; "));
        }
        match items.iter().find(|i| !i.done) {
            Some(it) => {
                text.push('\n');
                text.push_str(&it.text);
                text.push_str(&linked(&repo.root, &it.text));
            }
            None => text.push_str("every item is done; the release tag runs the checks\n"),
        }
    }
    if text.is_empty() {
        text.push_str("no open handoff here (`war new --handoff TITLE` writes one)\n");
    }
    Ok(Reply::ok(None, text))
}

/// The repository's `[done] run`, then the handoff's own, in order, once each.
fn runs(repo: &Repo, doc: &Doc) -> Vec<String> {
    let from = |t: Option<&toml::Value>| -> Vec<String> {
        t.and_then(|d| d.get("run"))
            .and_then(toml::Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    };
    let mut out = from(repo.config.get("done"));
    for c in from(doc.header.get("done")) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// Every command the gate runs for `docs`, in order, once each: each
/// document's `[done] run` (the repository's first), then its items' checks.
fn commands(repo: &Repo, docs: &[&Open]) -> Vec<String> {
    let mut cmds: Vec<String> = vec![];
    for o in docs {
        let checks = items(&o.doc.body)
            .into_iter()
            .flat_map(|i| i.checks)
            .map(str::to_owned);
        cmds.extend(runs(repo, &o.doc).into_iter().chain(checks));
    }
    let mut seen = std::collections::HashSet::new();
    cmds.retain(|c| seen.insert(c.clone()));
    cmds
}

/// The tag patterns `[release] tags` names: `v*` when unset, none when `[]`.
fn patterns(repo: &Repo) -> Vec<String> {
    match repo.config.get("release").and_then(|r| r.get("tags")) {
        Some(toml::Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        Some(toml::Value::String(s)) => vec![s.clone()],
        _ => vec!["v*".to_owned()],
    }
}

/// A glob with `*` only.
fn glob(pat: &str, s: &str) -> bool {
    match pat.split_once('*') {
        None => pat == s,
        Some((head, rest)) => {
            let Some(s) = s.strip_prefix(head) else {
                return false;
            };
            (0..=s.len())
                .filter(|i| s.is_char_boundary(*i))
                .any(|i| glob(rest, &s[i..]))
        }
    }
}

/// The release gate, run by git's `reference-transaction` hook in its
/// `prepared` phase. `updates` are its stdin's lines (`old new ref`). A new
/// release tag needs HEAD tagged on a clean tree, every item of every open
/// handoff done, and every check PASS on that tree. Each check's line goes to
/// `say` as it finishes. A PASS is kept per tree, so a tag interrupted part
/// way (a harness's time limit) carries on from there. Code 0 lets the tag
/// through; anything else makes git refuse it.
pub fn gate(repo: &Repo, updates: &str, say: &mut dyn FnMut(&str)) -> Result<Reply, Refusal> {
    let pats = patterns(repo);
    let tags: Vec<(&str, &str)> = updates
        .lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (_, new, name) = (w.next()?, w.next()?, w.next()?);
            let tag = name.strip_prefix("refs/tags/")?;
            let created = new.bytes().any(|b| b != b'0');
            (created && pats.iter().any(|p| glob(p, tag))).then_some((tag, new))
        })
        .collect();
    let Some(&(tag, new)) = tags.first() else {
        return Ok(Reply::ok(None, ""));
    };
    // No open handoff: nothing to gate, and git behaves as it would without war.
    let idx = repo.index()?;
    let (open, _) = repo.open_docs(&idx)?;
    let handoffs: Vec<&Open> = open
        .iter()
        .filter(|o| o.here && !o.foreign && is_handoff(&o.doc))
        .collect();
    if handoffs.is_empty() {
        return Ok(Reply::ok(None, ""));
    }
    let git = &repo.git;
    let commit = git
        .resolve(&format!("{new}^{{commit}}"))?
        .unwrap_or_default();
    let head = git.resolve("HEAD")?.unwrap_or_default();
    let no = |rule: &str, why: String| {
        Ok(Reply::not(
            1,
            rule,
            None,
            format!("{rule}: {tag} not made: {why}"),
        ))
    };
    if commit != head {
        let short = |s: &str| s.get(..7).unwrap_or(s).to_owned();
        return no(
            "tag.not-head",
            format!(
                "it names {}, not HEAD ({}); the checks run on the checked-out tree, so tag HEAD",
                short(&commit),
                short(&head)
            ),
        );
    }
    if !git.ok(&["diff", "--quiet", "HEAD"])? {
        return no(
            "tag.dirty",
            "uncommitted changes; the checks run on what is tagged, so commit or stash them"
                .to_owned(),
        );
    }
    match verdict(repo, &handoffs, say)? {
        Err((rule, why)) => no(rule, why),
        Ok(line) => Ok(Reply::ok(None, format!("{tag}: {line}"))),
    }
}

/// `war done` on a handoff: the gate's verdict on HEAD's tree, with no tag,
/// and on a PASS the handoff closed (§7.3), so no later release tag runs its
/// checks.
pub fn done(repo: &Repo, o: &Open, id: &str, me: &Session) -> Result<Reply, Refusal> {
    if !repo.git.ok(&["diff", "--quiet", "HEAD"])? {
        let line = "done.dirty: uncommitted changes; the checks run on HEAD's tree, so commit or stash them";
        return Ok(Reply::not(1, "done.dirty", Some(id), line));
    }
    let mut text = String::new();
    let v = verdict(repo, &[o], &mut |l| {
        text.push_str(l);
        text.push('\n');
    })?;
    let line = match v {
        Err((rule, why)) => {
            return Ok(Reply::not(
                1,
                rule,
                Some(id),
                format!("{text}{rule}: {why}"),
            ));
        }
        Ok(line) => line,
    };
    if o.here && !o.foreign {
        let (tree, title) = (repo.git.tree_of("HEAD")?, o.doc.title().unwrap_or(""));
        let e = crate::verbs::stamp(Event::new("done", id).with("tree", &tree), me)
            .with("title", title);
        crate::verbs::close(repo, id, &o.rel, &e, &format!("{id}: done {title}"))?;
    }
    Ok(Reply::ok(Some(id), format!("{text}{line}\n{id} done")))
}

/// Every item of `docs` done, then every check PASS on HEAD's tree: Ok with a
/// summary, or Err with the rule and why. A check that could not run is
/// UNKNOWN, and refuses as a FAIL does: it was not shown to pass.
fn verdict(
    repo: &Repo,
    docs: &[&Open],
    say: &mut dyn FnMut(&str),
) -> Result<Result<String, (&'static str, String)>, Refusal> {
    let mut open: Vec<String> = vec![];
    for o in docs {
        for it in items(&o.doc.body).iter().filter(|i| !i.done) {
            open.push(format!("{} item {} ({})", o.rel, it.n, it.title));
        }
    }
    let cmds = commands(repo, docs);
    if !open.is_empty() {
        let why = format!("no `- done` line under {}", open.join(", "));
        return Ok(Err(("tag.unfinished", why)));
    }
    let tree = repo.git.tree_of("HEAD")?;
    let cache = PassCache::open(&repo.git)?;
    let (mut failed, mut unknown) = (0usize, 0usize);
    for c in &cmds {
        if cache.hit(c, &tree) {
            say(&format!("PASS  {c}  (passed on this tree before)"));
            continue;
        }
        let t = Instant::now();
        say(&match crate::eval::sh(c, &repo.root, None, None) {
            Ok((true, _)) => {
                let again = cache.store(c, &tree);
                format!("PASS  {c}  {}s{again}", t.elapsed().as_secs())
            }
            Ok((false, out)) => {
                failed += 1;
                cache.fail(c, &tree);
                let mut tail: Vec<&str> = out.lines().rev().take(12).collect();
                tail.reverse();
                let note = baseline::note(repo, c);
                let mut line = format!("FAIL  {c}  {}s{note}", t.elapsed().as_secs());
                for l in tail.iter().filter(|l| !l.trim().is_empty()) {
                    let _ = write!(line, "\n      {l}");
                }
                line
            }
            Err(e) => {
                unknown += 1;
                format!("UNKNOWN  {c}: {e}")
            }
        });
    }
    let short = tree.get(..7).unwrap_or(&tree);
    if failed + unknown > 0 {
        let unknown = if unknown > 0 {
            format!(", {unknown} UNKNOWN")
        } else {
            String::new()
        };
        let why = format!(
            "{failed} of {} checks FAIL{unknown} on tree {short}; fix, commit and tag again",
            cmds.len()
        );
        return Ok(Err(("tag.check", why)));
    }
    Ok(Ok(format!(
        "{} checks PASS on tree {short}; {} handoff(s) done",
        cmds.len(),
        docs.len()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = "Read: …\n\nThe objective.\n\n## 1. Tabs\nWhere: a.rs\ncheck: cargo test tabs\n- done\n\n## Notes\n- done is not here\n\n## 2. URL bar\ncheck: cargo test url\n- check: cargo test bar\ncheck:\n```\n## 3. not a heading\ncheck: not a check\n```\n";

    #[test]
    fn items_take_their_checks_and_done_lines_and_stop_at_any_heading() {
        let items = items(BODY);
        assert_eq!(items.len(), 2);
        assert_eq!(
            (items[0].n, items[0].title, items[0].done),
            (1, "Tabs", true)
        );
        assert_eq!(items[0].checks, ["cargo test tabs"]);
        assert_eq!((items[1].n, items[1].done, items[1].empty), (2, false, 1));
        assert_eq!(items[1].checks, ["cargo test url", "cargo test bar"]);
        assert!(items[1].text.contains("## 3. not a heading"));
    }

    #[test]
    fn a_progress_heading_stays_in_its_item_and_any_other_heading_ends_it() {
        let body = "## 1. Tabs\ncheck: cargo test tabs\n\n## Progress\n- done\n\n\
                    ## 2. URL bar\ncheck: cargo test url\n\n## Notes\n- done is not here\n\n\
                    ## 3. Copy\ncheck: cargo test copy\n## progress:\n- done at 3f2c1ab\n";
        let got = items(body);
        let done: Vec<(u32, bool)> = got.iter().map(|i| (i.n, i.done)).collect();
        assert_eq!(done, [(1, true), (2, false), (3, true)]);
        // A `## Progress` before any item belongs to none.
        assert!(
            items("## Progress\n- done\n\n## 1. Tabs\ncheck: x\n")
                .iter()
                .all(|i| !i.done)
        );
    }

    #[test]
    fn done_is_a_list_line_that_starts_with_the_word() {
        for yes in ["- done", "- done at 3f2c1ab: tabs", "* **Done**", "- Done."] {
            assert!(says_done(yes), "{yes}");
        }
        for no in ["done", "- doneness", "- not done", "  text - done"] {
            assert!(!says_done(no), "{no}");
        }
    }

    #[test]
    fn lint_refuses_a_missing_check_an_empty_one_and_a_number_out_of_order() {
        let rules = |text: &str| -> Vec<&'static str> {
            let doc = Doc::parse(text).unwrap();
            lint("work/h.md", text, &doc)
                .iter()
                .map(|r| r.code)
                .collect()
        };
        let head = "+++\ntitle = \"h\"\nkind = \"handoff\"\n+++\n";
        assert_eq!(rules(&format!("{head}{BODY}")), ["handoff.empty-check"]);
        assert_eq!(
            rules(&format!("{head}## 2. Late\nWhere: x\n")),
            ["handoff.order", "handoff.no-check"]
        );
        assert_eq!(rules(&format!("{head}No items.\n")), ["handoff.no-items"]);
        let text = format!("{head}## 2. Late\ncheck: true\n");
        let doc = Doc::parse(&text).unwrap();
        assert!(
            lint("work/h.md", &text, &doc)[0]
                .detail
                .starts_with("work/h.md:5: item 2 (Late)")
        );
    }

    #[test]
    fn the_skeleton_is_refused_until_its_item_has_a_check() {
        let text = format!(
            "+++\ntitle = \"h\"\nkind = \"handoff\"\n+++\n{}",
            skeleton("work/h.md")
        );
        let doc = Doc::parse(&text).unwrap();
        let rules: Vec<&str> = lint("work/h.md", &text, &doc)
            .iter()
            .map(|r| r.code)
            .collect();
        assert_eq!(rules, ["handoff.empty-check", "handoff.no-check"]);
    }

    #[test]
    fn the_template_asks_for_a_contract_and_starts_with_the_reading_line() {
        let body = skeleton("work/h.md");
        assert!(body.starts_with("Read: this file once, whole (`grep -n '^## ' work/h.md`"));
        assert!(!body.contains("{read}"), "{body}");
        for asked in [
            "**Read**",
            "**Decisions**",
            "**Traps**",
            "**Not checked here**",
            "war check --baseline",
            "named by the scope's own number",
        ] {
            assert!(body.contains(asked), "{asked}: {body}");
        }
        assert!(
            body.contains("Ask for nothing the scope does not"),
            "{body}"
        );
        assert_eq!(
            items(&body).len(),
            1,
            "one item when the work fits one session"
        );
    }

    #[test]
    fn globs() {
        assert!(glob("v*", "v0.8.0"));
        assert!(glob("release-*-final", "release-2-final"));
        assert!(!glob("v*", "nightly"));
        assert!(glob("v0.8.0", "v0.8.0"));
    }
}
