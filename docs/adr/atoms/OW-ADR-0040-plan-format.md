---
schema: oh.war/atom/v1
adr_uuid: 01a23d8e-1517-7ca5-a3f9-c7332d226291
local_alias: OW-ADR-0040
role: adr
jurisdiction: bound
order: 30
classification: internal
status: superseded
---

# ADR OW-0040: The plan format: lanes, items, and checks that carry their tests

## Status

Superseded 2026-12-05 by OW-ADR-0042 (Format 2.0), before acceptance: its decision is folded into 2.0's conditions, requirements module and `owns`/`after`. The 1.x tool keeps the behaviour until 2.0 ships.

Proposed 2026-12-03 for alpha.11 (issue #495, tracker #499). From round 1 of the
Argos pair (`keep/argos-pair/v0.7/`, VERDICT.md and cache-attribution.md): the
`war` arm made 282 main-session calls against plain's 209, and each call re-reads
the whole cached context. Seven of its first twenty calls read `--help` to learn how
to lay out lanes. It then shipped a regression, because acceptance check 17
("identical step scroll") was in the lane brief's prose and never linked to any
item's test, so the done gate had nothing to run. Ships as `war` behaviour, a `war`
profile over Format 1.0, with no format revision, as lanes did (OW-ADR-0036).

## Context

What exists:

- **Lanes** (OW-ADR-0036): a work item marked `war.lane: true`, with `paths`, run in
  `depends_on` order. `war check` refuses two lanes running at the same time whose
  paths overlap (`lane.overlap`). `war start --lane <name>` claims the lane's next
  ticket with the lane's paths, and `war done` refuses changes outside them.
- **Resources** (OW-ADR-0037): one worktree and one build dir per lane.
- **The done gate** (OW-ADR-0038): `war done <item>` runs the item's own test and
  ticks it `observed` when the test passes. When the test fails, it refuses and ticks
  nothing. The ticket's close runs `[tickets] done_test` once.
- **Checks** (FORMAT-1.0 §12): a Format 1.0 ticket already holds its tests as `##
  CHK-<id> · check — <title>` records, `run:` plus `evaluates i-…`. `war plan add
  <t>/<i> --test` writes one.
- **Drafting** (`oh.war/draft-proposal/v2`, §74): a JSON proposal of one Warrant's
  atoms, reviewed by a gauntlet before `--apply`.

What is missing: one place where a multi-lane plan is written down, and a check that
every acceptance check in it reaches a test. Today, planning the round-1 shape (4
lanes, about 20 items, each with a test) takes 4 `war plan lane new` calls, 4 `war
create --lane` calls and 20 `war plan add <t>/<i> --test` calls. That is 28 `war`
calls, plus the help reading needed to find them. The plan itself lives in prose that
no check reads. Each harness also plans its own way (todo lists, plan mode, Markdown
notes), so another agent cannot pick up a plan.

## Decision

1. **One plan document per release or round: `docs/plans/<name>.md`.** It is a
   Format 1.0 document with `profile: plan`. That profile is `war`'s and ships in
   the binary. The plan is not a work document: it has no alias and no state of its
   own. Its state lives in the lanes and tickets it creates.
2. **Its syntax is Format 1.0 records, with nothing new.**
   - The preamble holds pointers (the scope document, the gate), not prose.
   - A lane is `## L-<name> · lane — <title>`. It needs `paths: <glob>, <glob>`,
     and may have `war.for`, `war.reuse`, and `depends_on L-<other>` for lanes in
     sequence.
   - A lane's items are list lines in its body, with ids as §3.8 gives them:
     `- [ ] <step> (i-101, after i-100)`.
   - An acceptance check is `## CHK-<id> · check — <what is accepted>`. It needs
     `run: <the test>` and `evaluates i-…`, and may have §12's `on`, `timeout` and
     `gating`.

   Any Format 1.0 reader reads the plan, and an agent writes it from one example,
   with no help pages.
3. **Every check carries its test, and every item has a check.** `war check` checks
   every `docs/plans/*.md`, and `war plan lane apply` refuses before it writes anything
   when it finds one of these errors:
   - `plan.check-untested`: a check without `run`.
   - `plan.check-unlinked`: a check that evaluates no item of the plan.
   - `plan.check-target`: a check that evaluates a lane (a check evaluates items).
   - `plan.item-unchecked`: an item that no check evaluates.
   - `plan.item-id-missing`: an item a check cannot name.
   - `plan.lane-overlap`: two lanes that are not in sequence and whose paths
     overlap. This is `lane.overlap`, checked when the plan is written.
   - `plan.lane-paths-missing`: a lane with no paths.
   - `plan.dangling`: a `depends_on`, `after` or `evaluates` that names nothing in
     the plan. An `after` may also name an existing ticket.
   - `plan.cycle`: lanes that wait on each other.
   - The reader's own `format.*` refusals.
4. **The plan creates the records and is never a second record of state.** `war plan
   lane apply <plan>` (short: `war lane apply`) is one call. It sits under `lane`
   because `war apply` is taken at the top level, where every `war plan` member is
   also spelled. For each lane, in dependency order, it creates:
   - the lane, with `war.plan: <path>#L-<name>`;
   - one ticket in the lane, which holds the lane's items under the plan's own item
     ids, and each check as a §12 record that evaluates its items in that lane;
   - for an `after` across lanes, the line `after <ticket>/<item>`.

   From then on the tickets hold the state: claims, ticks and runs. The plan holds
   the shape. Applying again is idempotent. A lane already applied (found by
   `war.plan`) gets only the items and checks it lacks, and nothing is rewritten or
   removed. `war check` warns `plan.drift` for an applied lane whose ticket lacks a
   planned item or check, or holds a check whose `run` differs. A check is changed
   in both places. `--dry-run` says what would be created and writes nothing.
5. **One ticket per lane.** The items are the steps, and the ticket is the lane's
   unit of claim and close. This is the shape round 1 chose by hand.
6. **When checks run.** An item's checks run when `war done <item>` ticks it, as
   decision 1 of OW-ADR-0038 already sets. On a fail it refuses and ticks nothing.
   The ticket's close runs `[tickets] done_test` once (OW-ADR-0038 decision 2).
   The release gate stays outside the plan, in a join or in CI.
7. **`war start` serves only the slice.** `war start --lane <name>` already gives
   only that lane's ticket: its open items, each item's test, and the lane's paths.
   It adds one pointer, `plan: docs/plans/<name>.md:<line> (L-<name>)`, and nothing
   of the other lanes.
8. **`war plan lane show <plan> [--lane <name>]`** prints the plan as read, with the ids
   each lane was applied as. With `--json` it prints `oh.war/plan/v1`
   (`schemas/format/records/plan.v1.json`). The output is byte-stable: plan order,
   no clock, no absolute paths.
9. **The lane recipe** (the managed agents-md block and `war view prime`) becomes
   the plan workflow, in at most seven lines: write the plan, `war plan lane apply`,
   `war start --lane`, `war done`.
10. **Migration: none is required.** Lanes and tickets made without a plan keep
    working, and `war plan lane new` and `war create --lane` remain. A plan never
    adopts an existing lane: a name clash is refused (`lane.exists`).
11. **`oh.war/draft-proposal/v2` is unchanged.** It drafts one Warrant through
    §74's gauntlet. The plan drafts lanes, and `war plan lane apply --dry-run` is its
    gauntlet.

## Options considered

- **A Markdown table per lane** (`| item | check | test |`). Rejected: test commands
  carry `|`, a table row has no id that a dependency can name, and rows grow wide.
- **A JSON or TOML plan, or a draft-proposal/v2 operation set.** Rejected: a person
  cannot review it as a document, while every harness already reads Markdown. Format
  1.0 already has records, items, relations and checks.
- **The plan as the state** (ticks written into the plan). Rejected: every lane's
  runner would write one file from its own branch, and the merges would conflict.
  Tickets already hold state, one per lane.
- **Records first, with the plan rendered from them.** Rejected as the way in: that
  is round 1's 28 calls. Kept as `war plan lane show`.
- **A `test:` field on each item instead of check records.** Rejected: an acceptance
  check can span items, and §12 records are already how a Format 1.0 ticket runs an
  item's test. A second syntax would be read twice.
- **An item without a check, as a warning.** Rejected: check 17 was such an item,
  and the agents this serves ignore warnings. A step with nothing to test gets a
  check that shows it (`test -f`, `grep -q`), or stays out of the plan.
- **Lane-level checks that run at the ticket's close** (`evaluates L-<name>`).
  Deferred. A §12 record that evaluates its own ticket does not run when that ticket
  closes today: it was observed silent on both the last-item tick and `war done
  <ticket>`. A plan must not promise a run that does not happen. `done_test` covers
  the close until that is fixed.
- **Several tickets per lane.** Deferred. A lane with several merge-sized pieces is
  written as lanes in sequence.
- **Export a plan from existing lanes.** Deferred until a repository asks for it.

## Consequences

- Planning the round-1 shape takes one file write and one `war plan lane apply`, against
  28 `war` calls and the help reading before them (measured in plant 376).
- An acceptance check no test reaches cannot be applied, so it cannot reach `war
  done` unrun.
- The plan and its tickets can drift after apply. `war check` names the drift, and
  applying again adds what is missing but never edits.
- Plan item ids follow §3.8 (`i-` and 3 to 16 hex digits), so `i-101` is valid and
  `i-hit1` is refused by the reader.
- `war.plan` is not critical: a reader that ignores it loses only the pointer back.
- A reader other than `war` reads a plan as `format.profile-unknown`: every profile
  rule over it is `UNKNOWN`, never `PASS`. The profile goes to the editor for the
  core only after the Argos rematch has used it.
