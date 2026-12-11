+++
id = "OW-JQNP"
title = "Discharge the Phase 7 exit: compatible WARs execute without duplicating BLUT"
[done]
[[done.prove]]
claim = "a real BLUT execution produced real receipts; scope: one stage graph, one execution."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "an incompatible lowering was refused; scope: §49.2 and §91.7 test 47."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "BLUT's lineage was referenced, not reproduced; scope: §49.3, for the executed stage."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "BLUT's verdict on a lowering OpenWarrant generated"
agent = "Confirm from the change: BLUT's verdict on a lowering OpenWarrant generated"
[[done.prove]]
claim = "the neighbour-trust plant battery"
agent = "Confirm from the change: the neighbour-trust plant battery"
[[done.prove]]
claim = "the §49.3 lineage plants"
agent = "Confirm from the change: the §49.3 lineage plants"
[[done.prove]]
claim = "BLUT refused the lowering, naming the unresolvable stage"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "BLUT's verdict after the adapter stopped guessing stage names"
agent = "Confirm from the change: BLUT's verdict after the adapter stopped guessing stage names"
[[done.prove]]
claim = "BLUT ACCEPTED a two-stage lowering"
agent = "Confirm from the change: EV-004"
[[done.prove]]
claim = "a verdict OpenWarrant cannot attribute is refused, not recorded"
agent = "Confirm from the change: EV-002"
[[done.prove]]
claim = "a Warrant restating BLUT's lineage is refused; one describing the rule is not"
agent = "Confirm from the change: EV-003"
[[done.prove]]
claim = "the refusal is the correct answer, not a defect in the adapter"
agent = "Confirm from the change: the refusal is the correct answer, not a defect in the adapter"
[[done.prove]]
claim = "the refusal was the adapter's defect, misread as the registry rule"
agent = "Confirm from the change: the refusal was the adapter's defect, misread as the registry rule"
[[done.prove]]
claim = "OBL-001 remains open, and this does not narrow it"
agent = "Confirm from the change: OBL-001 remains open, and this does not narrow it"
+++
## Problem

§98 Phase 7's exit is "compatible computational WARs execute without
duplicating BLUT." OW-WAR-0027 delivered §49's lowering, the adapter duties, and
the lineage receipt as a REFERENCE rather than a copy.

Nothing has been lowered. BLUT is checked out at `training/engine` in the
LamQuant tree and is the most accessible of the four neighbours, which makes this
the cheapest live integration and a good early beta target.

The word "duplicating" is the whole risk. §49.3 says BLUT's execution lineage
stays authoritative in BLUT. An adapter that copies lineage across produces a
second answer to a question that should have one, and the copies diverge
silently.

## Desired Outcome

One compatible stage graph lowered into BLUT, executed, and its lineage
referenced — not reproduced — in the Warrant.

## Scope

§49 in full and §91.7 test 47.

## Non-goals

- No BLUT feature work. The adapter is ours; the engine is not.
- No incompatible lowering. §49.2 says reject, not degrade.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-063` — Complete; §49 governs.
- Discharges §98 Phase 7 exit and §99 criterion 16.

Carried over from 1.x OW-WAR-0047 (docs/warrants/OW-WAR-0047); the upgrade commit removed it from the tree, and git log shows it.
