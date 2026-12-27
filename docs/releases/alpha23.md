# OpenWarrant 1.0.0-alpha.23: war leaves the implementer's loop

This unverified alpha takes war out of what an implementer does while it works (owner decisions, 2026-12-26 and 2026-12-27; `docs/design/lean-cut.md`). war is an addition to a plain handoff, so it must do no worse than one.

Trial 8 round 1 showed where it lost:
- **The totals:** war's implementer took 209 steps and 83.1M tokens; the plain plan's took 138 steps and 45.0M.
- **Where the 38.1M gap went:** 15.0M came from 29 steps of war's own commands, run item by item (`accept`, `done`, `take`, `ls`), and 14.6M from polling background test runs (`trial-8/audit-r1/WHY.md`).
- **The writer:** war's writer cost 12–20M per round against the plain writer's 6–9M.

Every agent step re-sends its whole context, so tuning those steps saves little. This alpha removes them.

What is new for a user:

- **The handoff is one file.** `war new --handoff "<title>"` writes `work/<slug>.md` with `kind = "handoff"`: one reading line, the objective, then numbered items (`## 1. Title`), each with `check:` lines.
  - An item is finished by a `- done` line under it, in its last commit.
  - The file reads with `grep` and `sed` alone, so an agent pulls only the item it needs, and nothing requires war.
  - `war check` refuses an item with no check or an empty one, and items numbered out of order (Format 2.0 §3.4).
- **The release tag is the gate.** `war init` installs a git `reference-transaction` hook. A tag matching `[release] tags` (default `v*`) is refused while:
  - the tag does not name HEAD, or the tree is not clean;
  - an open handoff has an item without `- done`;
  - `[done] run` or any item's check does not pass on the tagged tree.

  Each check's line prints as it finishes, as the output of `git tag` itself, so the gate adds no step. A check that passed is not run again on the same tree, so a tag cut short by a harness's time limit carries on where it stopped. An existing hook is kept and runs first.
- **`war brief`, and `/war` in the Claude Code plugin,** print the current item of each open handoff, the gate, and the spec sections the item links. They are for a human putting a drifting agent back on track, or for an agent that is lost. Nothing tells an agent to run them.
- **`war done <handoff>`** gives the same verdict on HEAD's tree and closes the handoff on a PASS, so later releases no longer run its checks.
- **The repository's checks are named once.** `[done] run = ["just check"]` in `openwarrant.toml` runs before a document's own `[done]`, under `repo.run[<i>]`.

What `war init` no longer writes by default (`war init --agents` writes them):
- the block in AGENTS.md;
- the finder `work/next`;
- each harness's question capture and MCP server.

The plugin no longer starts the MCP server.

From the work on alpha.23 before the cut:
- `war done` with no id checks every item that claims done, in order.
- `war ls` and `war next` never start an acceptance observation.
- Replies during work lost their notes, meters and `war take` hints.
- The skeleton has no onboarding lines.

Fixed (Argos 0.8 trial 8, PR #573):
- A killed acceptance observation no longer leaves git's `index.lock` behind and stops every observation after it.
- A failed observation is reported as UNKNOWN with the last line it wrote, never left as "observing".

Compatibility:
- **Format 2.0** gains §3.4, handoffs (a `kind` with a rule; `[done]` optional in one), and an informative `[release]` row in §11. Documents without numbered items read as before.
- **The record** gains result keys `repo.run[<i>]`.
- **Three refusals are reworded.** `done.which` and `done.not-taken` are reworded. `war init`'s output no longer lists AGENTS.md, `work/next` or capture files unless `--agents` is given.

Not in this alpha:
- war still never removes a worktree that `war take --worktree` or `war run` made.
- The verifier, `war run`, takes and asks remain, off the default path. Whether to delete them waits for the next trial.
