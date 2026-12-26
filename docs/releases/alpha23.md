# OpenWarrant 1.0.0-alpha.23: nothing extra for the implementer to do

This unverified alpha cuts what war asked of an implementer while working (owner decisions, 2026-12-26). war is an addition to a plain handoff, so it should do no worse than one. Trial 8 round 1 showed where it lost: war's implementer took 209 steps and 83.1M tokens; the plain plan's took 138 steps and 45.0M. Of that 38.1M gap, 15.0M came from 29 steps of war's own commands, run item by item (accept, done, take, ls), and 14.6M from polling background test runs (`trial-8/audit-r1/WHY.md`). This alpha removes the text that led to both.

What is new for a user:

- **One implementer claims nothing.** An item is finished by a line `- done` under its `## Progress`, in the item's last commit.
  - `war done` with no id, when this session holds nothing, checks every item that claims done. Each goes after the items its `after` names, and a release goes last. Where things stand is printed once, at the end.
  - An item that claims nothing stays open. A claim whose check fails stays open and is reported by name (`done.fail: <id> <key> FAIL`), and the exit is non-zero.
- **The repository's checks are named once.** `[done] run = ["just check"]` in `openwarrant.toml` runs before every item's own `[done]`.
  - The results are recorded under `repo.run[<i>]`.
  - An item's own command that is already in the list runs once.
  - Each item's `[done]` then names only what is particular to it.
- **The acceptance list is checked at the gate.** `war ls` reports the last observation and never starts one, and `war next` no longer prints it. Adding a check (`war accept <id> --cmd`) observes nothing. `war accept`, or a release's `war done`, observes it.
- **Guidance comes once, in the handoff.** The agent block covers the whole loop in four lines: one item at a time, in order; finish in the commit; checks in the foreground; one `war done` before the release tag. Gone from replies during work:
  - the first take's note on what `war done` does;
  - `take it: war take <id>` in `war next`;
  - `war take` in `war ls`'s `next:` line, which is now `next: <id> (<title>)`;
  - the context meter after a closing `war done`;
  - `(war accept)` and `; observing …` on the ledger line;
  - `work/next`'s closing paragraph and its install line. An interactive terminal still gets the install offer.
- **The skeleton has no onboarding lines.** `war new` writes only the sections, so eight items no longer repeat the same two lines.

Compatibility:
- **Format 2.0's normative text is unchanged.** §11 gains an informative `[done]` row, and the `[accept]` row says when the tool observes.
- **The record** gains result keys `repo.run[<i>]`, for the repository's checks.
- **Two refusals are reworded.** `done.which` now says that nothing claims done. `done.not-taken` now says how a commit claims an item.

Not in this alpha: war still never removes a worktree that `war take --worktree` or `war run` made.
