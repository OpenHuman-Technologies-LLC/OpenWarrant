---
schema: oh.war/atom/v1
adr_uuid: 01a2391b-635f-7a9e-a453-b4bbbf537363
local_alias: OW-ADR-0038
role: adr
jurisdiction: bound
order: 30
classification: internal
status: superseded
---

# ADR OW-0038: The done gate runs per ticket, and claims stay local

## Status

Superseded 2026-12-05 by OW-ADR-0042 (Format 2.0), before acceptance: its decision is folded into 2.0's conditions, requirements module and `owns`/`after`. The 1.x tool keeps the behaviour until 2.0 ships.

Proposed 2026-12-02, for alpha.10. From the Argos v0.7.0 pair round, where the `war`
arm lost to a plain arm by 25% of tokens and 51 minutes: 22 item ticks each ran
the whole `[tickets] done_test`, 56 minutes inside `war done` (issues #459, #462).
From dogfooding on a PR-only repository: closing work needed its own PR, and claims
committed home paths and session ids (#453, #454). No format revision: the journal
envelope is unchanged; only where four event types are kept moves.

## Context

`[tickets] done_test` decides a tick where no check of the ticket's own applies. It
ran once per `war done`, whatever that ticked, and was reused only when the same
ticket's tracked journal held a pass over the same bytes. `war start` and `war
start --release` appended `work.claimed` and `work.released`, with the claimer's
absolute workspace path and session, to the tracked `journal.jsonl`; the claim lock
itself already lived under git's common directory.

## Decision

1. **An item tick runs the item's own test, and nothing else.** An item with a test
   of its own (`war plan add <t>/<i> --test`, or a check that evaluates exactly that
   item) runs it on a plain `war done <item>` and ticks at `observed` when it passes.
   An item with none ticks at `claimed`; `done_test` does not run.
2. **Closing the ticket runs `done_test` once.** The tick of a ticket's last open
   item, or `war done <ticket>`, runs it, unless the ticket as a whole has a check of
   its own. A fail refuses the close and ticks nothing. Where an item's least tick is
   `observed` (a preset floor, a milestone), `done_test` still runs for that item, as
   before: the cache below makes the repeat cheap.
3. **A pass is cached by `(command, tree)`.** `tree` is the git tree of the working
   tree (tracked changes and new files git does not ignore), with work records left
   out (journals, check output, Format 1.0 work documents), so a tick never stales
   its own cache. The pass is kept at `<git common dir>/openwarrant/done-test/
   <sha256(command NUL tree)>.json`, shared by every worktree of the clone, never
   tracked. A hit says `passed at <run>, tree unchanged` and does not run. Only a
   pass is kept. A tree that cannot be read is never a hit.
4. **The close says what `done_test` stands for.** When it runs and some items have
   no test of their own: `N of M items have no test of their own; done_test is the
   only evidence`.
5. **Claim, release and usage events are local.** `work.claimed`,
   `work.claim_reclaimed`, `work.claim_stolen`, `work.released` and `work.usage` go
   to `<git common dir>/openwarrant/events/<id>/journal.jsonl`, in the same envelope
   and hash chain rules as the tracked journal. Readers (estimates, usage, episode
   numbers) read both. Outside git, nothing is local and they stay in the tracked
   journal. `war start` therefore leaves no tracked diff.
6. **Done rides in the work PR.** `war done` writes the tick and `work.item_done`
   into the branch it runs in; they become true on the default branch when that
   branch merges. When the tick closes the ticket on a branch other than the default
   one, `war done` also writes `<git common dir>/openwarrant/done/<id>.json`
   (`{branch, commit}`): while that branch exists and the ticket is still open in a
   checkout, the ticket is not ready there and a claim is refused, naming the
   branch. A deleted branch, or the ticket done locally, ends the marker.
7. **Existing tracked claim events stay.** They are history; nothing rewrites them,
   and readers keep reading them. Only new ones are written locally.

## Options considered

- **A git tree of HEAD only.** Rejected: an uncommitted change would hit a pass from
  before it.
- **The source-basis digest as the key.** It holds HEAD's commit, so a commit with
  the same tree would rerun. It still decides the journal reuse it decided before.
- **`war done --pending-merge`, or a `Closes:` trailer read on main.** Rejected: a
  new flag or a second source of truth. The tick in the branch already merges.
- **Hold the claim until merge.** Rejected: claims have leases; a merge can take
  days.

## Consequences

- Items without tests tick at `claimed`. `war status` shows the level; a reader who
  wants every item `observed` gives items tests, or sets a preset floor, which keeps
  the per-item run.
- A done-test that reads work records (journals, ticket documents) is not
  invalidated by them. Such a test should be the ticket's own check instead.
- Estimates and usage are per clone: another clone's claims are not in them.
- The cache trusts the command to be a function of the tree. One that reads the
  network or the clock should not be `done_test`.

## Amendment (2026-12-02)

Decision 6 left a lane stalled: its next item ran after the one closed on the lane's
branch, which the main checkout still read as open. A ticket closed on an unmerged branch
now counts as done for the items after it **in its own lane**, which resume in the lane's
worktree on top of that branch. It is still never ready nor claimable itself. A dependent
outside the lane, and a lane that runs `after` it, keep waiting for the merge: they start
from the default branch, which does not hold the work yet.
