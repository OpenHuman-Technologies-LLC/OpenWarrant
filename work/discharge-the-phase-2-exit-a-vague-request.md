+++
id = "OW-8RSS"
title = "Discharge the Phase 2 exit: a vague request becomes a reviewable draft"
[done]
[[done.prove]]
claim = "a real agent answered over the §75.2 seam; scope: one drafting agent, named and version-pinned, on this host."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "one vague sentence produced an applied draft; scope: a single request, recorded verbatim before the run."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the model wrote no file; scope: the whole run in OBL-002."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "§91.8's seven tests are planted, not unit-tested; scope: §91.8 tests 52 through 58."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the §91.8 plant battery"
agent = "Confirm from the change: the §91.8 plant battery"
[[done.prove]]
claim = "two of §91.8's controls did not exist and two were unreachable"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "the fixtures use no corpus mutation, so no plant can silently no-op"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "tests 53 and 54 are enforced by shape, not by a check"
agent = "Confirm from the change: tests 53 and 54 are enforced by shape, not by a check"
[[done.prove]]
claim = "OBL-001, OBL-002 and test 57 are open, and none is narrowed"
agent = "Confirm from the change: OBL-001, OBL-002 and test 57 are open, and none is narrowed"
+++
## Problem

§98 Phase 2's exit is "a vague engineering request produces a reviewable
valid draft without direct model file mutation." OW-WAR-0034 and OW-WAR-0035
delivered the Draft Proposal protocol, §74.3's seven atom operations, §74.4's
eight-step gauntlet, and `war plan` as both halves of §75.2's seam.

No agent has ever been on the other end of that seam. `war plan` emits a request
and stops, and says so. Every test of the return path uses a proposal this
project wrote about itself, which is the performer grading its own work in
another costume.

§91.8's seven tests (52–58) have zero citations anywhere in the repository.

## Desired Outcome

A real drafting agent receives a request over §75.2's protocol, returns a
Draft Proposal it authored, and that proposal is validated, diffed, reviewed and
applied — or refused — without the model ever writing a file.

## Scope

§74 in full, §75's adapter protocol, §71.3–§71.4, and §91.8 tests 52–58.

## Non-goals

- No Katana execution. That is OW-WAR-0045; this is planning only.
- No claim that the agent's drafts are good. §74.8 constrains honesty, not quality.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-071` — Complete; §71.3 governs.
- `WAR-SAS-RQ-072` — Complete; §74 governs.
- Discharges §98 Phase 2 exit and §99 criteria 1, 2 and 3.

Carried over from 1.x OW-WAR-0042 (docs/warrants/OW-WAR-0042); the upgrade commit removed it from the tree, and git log shows it.
