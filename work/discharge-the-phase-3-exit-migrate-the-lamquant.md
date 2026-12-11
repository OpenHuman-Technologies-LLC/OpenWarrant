+++
id = "OW-DY18"
title = "Discharge the Phase 3 exit: migrate the LamQuant ADR corpus, fabricating nothing"
[done]
[[done.prove]]
claim = "the import ran against one named, frozen commit; scope: the LamQuant ADR corpus at exactly one commit."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "every ADR's bytes survive; scope: every ADR in the corpus at the frozen commit — a bounded corpus,"
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "no completion claim became a resolution; scope: §96.3, over the whole frozen corpus."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the parent/child and ADR conformance tests are planted; scope: §91.4 test 24 and §91.5 tests 30 through 35."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the import artifact"
agent = "Confirm from the change: the import artifact"
[[done.prove]]
claim = "the determinism re-run"
agent = "Confirm from the change: the determinism re-run"
[[done.prove]]
claim = "the promotion refusal"
agent = "Confirm from the change: the promotion refusal"
[[done.prove]]
claim = "173 ADRs imported at one frozen commit, zero preservation failures"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "a re-run at the same SHA is byte-identical"
agent = "Confirm from the change: EV-002"
[[done.prove]]
claim = "zero completion claims became resolutions, and promotion is refused by name"
agent = "Confirm from the change: EV-001, EV-003"
[[done.prove]]
claim = "the test 31 plant"
agent = "Confirm from the change: the test 31 plant"
[[done.prove]]
claim = "§91.5 test 31 has a purpose-built control, and it is planted"
agent = "Confirm from the change: EV-004"
[[done.prove]]
claim = "OBL-004 is partly discharged, and the remainder is named"
agent = "Confirm from the change: OBL-004 is partly discharged, and the remainder is named"
+++
## Problem

§98 Phase 3's exit is "no managed normative decision exists only inline."
OW-WAR-0038 delivered §96's importer: the §96.2 mapping table, `HistoricalClaim`
as a type distinct from `Resolution`, and `legacy_declared_unqualified` with no
constructor that skips it.

It has never been run. The LamQuant corpus held 167 ADRs when measured at
`5369da81` on 2026-08-17 and holds more now, and every one of them still exists
only as prose in another repository.

§96.3 is the rule this Warrant exists to honour under pressure: a legacy
`Complete` line with no admissible evidence remains a historical claim, and a
textual gate command is `legacy_declared_unqualified` until it is parsed,
askable, bound, executed, and backed by a Gate Run receipt. Migration is exactly
where that rule is most tempting to bend, because bending it makes the numbers
look better.

## Desired Outcome

The LamQuant ADR corpus imported at a named commit, with every byte
preserved, every gate class preserved, and no completion claim promoted to a
resolution.

## Scope

§96 and §97 in full, §91.4 test 24, and §91.5 tests 30–35.

## Non-goals

- No repair of LamQuant's ADRs. Importing a wrong decision faithfully is
  correct; improving it during import destroys the record.
- No promotion of any historical claim. That needs evidence, which is §98 Phase 6.

## SAS and Roadmap Traceability

- Discharges §98 Phase 3 exit and §99 criteria 7, 8 and 11.
- §96.4's ten preserved classes are already implemented and tested.

Carried over from 1.x OW-WAR-0043 (docs/warrants/OW-WAR-0043); the upgrade commit removed it from the tree, and git log shows it.
