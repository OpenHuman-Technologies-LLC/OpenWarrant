//! Judged conditions a plan carries: `war new --prove` and `--review`
//! (FORMAT-2.0 §4.3, §4.4), which the blind verifier judges on the finished
//! tree rather than on the tests alone.

use crate::lease::Session;
use crate::work::Repo;
use toml_edit::{ArrayOfTables, Item, Table, value};

/// What `--review` asks the blind verifier (§4.4).
pub const REVIEW_FOCUS: &str = "Does the finished tree do what the title and every claim say, on every path a user can reach? Look for paths no test exercises.";

/// A `--prove` claim's instruction (§4.3): the whole finished tree, not the tests alone.
const PROVE: &str = ". Find every code path the claim covers and read it; run what you need. \
A test that passes is evidence, not proof: FAIL a path that breaks the claim.";

/// Write `--prove` claims as `[[done.prove]]` with an `agent` instruction,
/// and `--review` as `[done.review] by = "agent"`, into a new `[done]`.
pub fn judged(done: &mut Table, prove: &[String], review: bool) {
    if !prove.is_empty() {
        let mut claims = ArrayOfTables::new();
        for claim in prove {
            let mut t = Table::new();
            t["claim"] = value(claim.trim());
            t["agent"] = value(format!(
                "Establish on this tree that: {}{PROVE}",
                claim.trim()
            ));
            claims.push(t);
        }
        done["prove"] = Item::ArrayOfTables(claims);
    }
    if review {
        let mut t = Table::new();
        t["by"] = value("agent");
        t["focus"] = value(REVIEW_FOCUS);
        done["review"] = Item::Table(t);
    }
}

/// What `war done` does, said once per session and checkout, on its first
/// take: an agent learns it from the tool instead of probing it.
pub const DONE_NOTE: &str = "\nwar done: runs this item's [done] checks on what changed since the take, refuses \
a changed path outside `owns` (formatting included), sends agent claims to a blind verifier, then \
closes it or names what fails.\n";

/// [`DONE_NOTE`] the first time `me` takes work in this checkout, else "".
pub fn done_note(repo: &Repo, me: &Session) -> &'static str {
    let Some(seen) = crate::verbs::seen_path(repo, me) else {
        return "";
    };
    let mark = seen.with_extension("done-note");
    if mark.exists() || std::fs::write(&mark, "").is_err() {
        return "";
    }
    DONE_NOTE
}
