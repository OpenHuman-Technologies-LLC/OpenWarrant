---
schema: oh.war/atom/v1
adr_uuid: 01a239b1-960f-79c5-bec4-5b100977ad18
local_alias: OW-ADR-0039
role: adr
jurisdiction: bound
order: 30
classification: internal
status: superseded
---

# ADR OW-0039: ADR amendments as records, in the ADR's own file

## Status

Superseded 2026-12-05 by OW-ADR-0042 (Format 2.0), before acceptance: its decision is folded into 2.0's conditions, requirements module and `owns`/`after`. The 1.x tool keeps the behaviour until 2.0 ships.

Proposed 2026-12-02 for alpha.10 (issue #451, filed from the WMD/HPR dogfooding
corpus). Ships as `war` behaviour; no format revision.

## Context

Long-lived ADRs grow by `## Amendment N (...)` sections. `HPR-ADR-0015` holds 2,489
lines (165 KB) and 18 amendments locally, 25 upstream. The model knows an ADR's
frontmatter `status` and `supersedes`, not its amendments, so nothing tells a current
amendment from a dead one. `war context` on the file filled its 16 KB budget oldest
first (the base text, whose heading still says "Decision (proposed)", then
amendments 1–7); on the alias it gave one 165 KB stub. Opening the file loads all of
it. Every mention of a busy ADR costs tens of KB, mostly obsolete, and the agent must
work out the rule in force itself.

## Decision

1. **Form (b): records inside the one file.** An amendment section may open, directly
   under its heading, with record lines in the Format 1.0 style:
   `status: proposed|accepted|rejected|withdrawn`, `date: YYYY-MM-DD`,
   `supersedes am-2`, `partly_supersedes am-7, base#decision`. A target is `am-N`,
   `base` (the base text, lead and Status aside) or `base#<slug>`. Without record
   lines, status, date and supersedes are drafted from the heading ("accepted
   2026-11-07", "supersedes amendment 2", "superseded by amendment 15").
2. **`## Current rule`**: the decision as it stands, with `built_from am-1, am-3, …`.
3. **`war context <ADR>`** (alias or path) gives the lead, the current rule, the
   accepted amendments in force newest first, the proposed ones marked
   `[proposed]`, then the base text in force. Superseded, rejected and withdrawn
   amendments, and base text an accepted amendment replaced, are `[S]` stubs, named
   in the Cut. `--history` gives every unit, amendments in date order, with no
   budget unless one is given. `<ADR>#am-N` gives that amendment and what it
   supersedes. An ADR with neither amendments nor a current rule is answered as
   before.
4. **Checks** (`war check`, every ADR): `adr.amendment-status-inconsistent` (error:
   heading status word differs from the record's, a record without `status`, a
   target that is no amendment), `adr.current-rule-stale` (error: an accepted
   amendment in force is not in `built_from`), `adr.oversize` (warning: the text not
   superseded exceeds the 16 KB context budget). All three are silent on an ADR
   without amendments or a current rule.
5. **`war admin migrate adr-amendments [<ADR>] [--apply]`** writes the drafted
   record lines under each unrecorded heading and a stub `## Current rule`; a dry
   run by default. A person reviews the diff and writes the rule.
6. **The managed agents-md block** says to read ADRs with `war context <alias>`.

## Options considered

- **(a) One file per amendment** under `docs/adr/<alias>/amendments/`, numbered by
  `amendment_id.rs`. Cleaner identity, and no two branches mint one number. Not
  taken now: every existing ADR must be split, every link into one rewritten, and
  history reading needs a new directory walk. Form (b) needs no migration to be
  read (headings are drafted) and one reviewed diff to be exact. If amendment
  numbers collide across branches in practice, (a) remains open; the record lines
  move unchanged.
- **A record type `adr-amendment` in the model.** Not needed for the view or the
  checks, which read the ADR's text; it would add a type every profile must know.
- **Staleness by date** (an accepted amendment newer than the rule's date).
  Rejected: amendment numbers and dates do not run together (HPR's am-13 is dated
  after am-12), and an old proposal accepted late would slip past. `built_from`
  names exactly what the rule covers.

## Consequences

- No existing ADR changes meaning: an unannotated ADR's headings already drive the
  view; the checks wait for record lines.
- A heading that states a relation in other words ("replaces decision 4") is not
  read; the record line is the authority.
- The default view is bounded by the existing unit renderer: a single amendment
  larger than the budget is a stub until the current rule consolidates it, which
  `adr.oversize` asks for.
