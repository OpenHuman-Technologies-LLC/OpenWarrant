// SPDX-License-Identifier: Apache-2.0
//! The session-start brief (`war hook context <harness>`): the work a
//! session holds, put in front of the agent by its harness at every start and
//! after every compaction, with no call (§1 goal 2). Its own module so the
//! verbs keep their budget (conformance/budgets/core-lines.toml).

use crate::lease::{self, Session};
use crate::verbs::cap;
use crate::work::{Open, Repo};
use crate::{Refusal, str_list};
use std::fmt::Write as _;
use std::path::Path;

/// The most [`held`] prints: a harness adds it to the agent's context at
/// every session start and after every compaction, unasked (§1 goal 2).
pub const BUDGET: usize = 2048;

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
            for c in str_list(o.doc.header.get("context")) {
                let _ = writeln!(text, "context: {}", cap(c, 200));
            }
            let body = crate::next::shown(&o.doc.body);
            let body = body.trim();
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

/// The agent block (at most 6 lines, markers included), between the markers
/// 1.x uses in `AGENTS.md`: the whole of what war tells an implementer, read
/// once at the start (alpha.23: no war step while working; claims, order and
/// checks are war's, at the gate).
pub const AGENT_BLOCK: &str = "<!-- openwarrant:begin -->
Work is in `work/*.md`. A handoff lists its items as `## 1. Title`, `## 2. Title` with `check:` lines; `spec/` holds what must stay true.
An item's last commit finishes it, with a line `- done` under it.
The release tag runs every check and is refused while one fails. `war brief` prints the current item.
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

/// `war init --agents`: what puts war in front of an agent on every turn, off
/// by default since the lean cut (docs/design/lean-cut.md): the block in
/// AGENTS.md, the finder `work/next`, and each harness's question capture
/// and MCP server (#515). What it wrote, by path.
pub fn init_agents(root: &Path) -> Result<Vec<String>, Refusal> {
    let mut wrote = vec![];
    let (capture, _) = crate::capture::plan(root, true);
    crate::capture::apply(root, &capture)?;
    if !capture.is_empty() {
        wrote.push(format!("{} question capture files", capture.len()));
    }
    let agents = root.join("AGENTS.md");
    let old = std::fs::read_to_string(&agents).unwrap_or_default();
    let new = upsert_block(&old)?;
    if new != old {
        std::fs::write(&agents, new).map_err(|e| Refusal::new("init.io", e.to_string()))?;
        wrote.push("AGENTS.md".to_owned());
    }
    wrote.extend(crate::next::install(root)?);
    Ok(wrote)
}
