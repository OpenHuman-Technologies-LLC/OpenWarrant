+++
id = "OW-JYFB"
title = "Close the alpha residue: the gaps alpha carried forward and one false claim"
[done]
[[done.prove]]
claim = "the false claim is corrected by amendment, not by editing; scope: OW-WAR-0005's OBL-002 scope line, which claims §91.2 test 10."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the §91.2 residue is implemented or narrowed, with the choice recorded; scope: §91.2 tests 10, 11, 13, 14, 15."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the negative scope note matches reality; scope: the `check.rs` note naming §91.2 tests 14 and 15 as unchecked."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the untracked work is dispositioned, with a reviewer; scope: OW-WAR-0005 M4 — the ADR Overview shipped with no Warrant."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the §91.2 test 10 plants"
agent = "Confirm from the change: the §91.2 test 10 plants"
[[done.prove]]
claim = "the misclassified ADR atoms"
agent = "Confirm from the change: the misclassified ADR atoms"
[[done.prove]]
claim = "all six ADR atoms claimed they could be written by a binding Warrant"
agent = "Confirm from the change: EV-002"
[[done.prove]]
claim = "test 10 is implemented, not narrowed"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "the claim in OW-WAR-0005 is now true, so there is nothing to amend"
agent = "Confirm from the change: the claim in OW-WAR-0005 is now true, so there is nothing to amend"
[[done.prove]]
claim = "four tests are narrowed, each for a different reason"
agent = "Confirm from the change: four tests are narrowed, each for a different reason"
+++
## Problem

Alpha closed with three named gaps carried forward and one defect nobody
had noticed.

The named gaps are in the roadmap's "Phase 1 is resolved but not whole" section.
§91.2 test 10 is not implemented. §91.2 tests 11, 13, 14 and 15 are recorded as
explicitly out of scope, and `check.rs` names tests 14 and 15 in a note whose
only job is to say they are unchecked. OW-WAR-0005 M4 records untracked work
under §95, committed against this repository's own obligation.

The defect is worse, because it is a false claim inside a resolved Warrant.
OW-WAR-0005's OBL-002 lists §91.2 test 10 in its scope. The roadmap records the
same test as not implemented. There is no implementation. A resolved Warrant is
therefore claiming coverage it does not have, in the repository whose entire
purpose is preventing exactly that.

## Desired Outcome

The §91.2 residue implemented or explicitly narrowed, the false claim in
OW-WAR-0005 corrected by amendment rather than quietly edited, and OW-WAR-0005 M4's
untracked work dispositioned.

## Scope

§91.2 tests 10, 11, 13, 14, 15; the OW-WAR-0005 M2 and M4 gaps; and §28's amendment path for correcting a resolved Warrant.

## Non-goals

- No silent edit of OW-WAR-0005. §31 says an amendment records what
  changed and why; editing an obligation in place would erase the fact that it
  was wrong.

## SAS and Roadmap Traceability

- Closes the three carried-forward Phase 1 milestones named in the roadmap.
- §91.2 tests 10, 11, 13, 14, 15.

Carried over from 1.x OW-WAR-0049 (docs/warrants/OW-WAR-0049); the upgrade commit removed it from the tree, and git log shows it.
