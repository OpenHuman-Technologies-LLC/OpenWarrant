+++
id = "OW-VFTY"
title = "Adopt the exact RC.2 build basis without rewriting history"
[done]
[[done.prove]]
claim = "the bounded result is observed; scope: Candidate source-set review and the existing SAS acceptance boundary; Exact RC.2 adoption and compatibility basis."
agent = "Confirm from the change: Recompute all candidate manifest entries; demonstrate that the proposed adoption record binds the SAS, format contract, schemas and fixtures. Independently review the legacy-to-RC.2 mapping. The authorized human accepts the exact candidate and adoption ADR through the approved procedure."
[[done.prove]]
claim = "the controls reject their stated counterexamples; scope: the refusal cases within Candidate source-set review and the existing SAS acceptance boundary."
agent = "Confirm from the change: A changed companion contract or manifest must invalidate the reviewed basis. An old 1.0.0 signature must not count as RC.2 acceptance. A proposal over the currently configured legacy SAS must not be mislabeled RC.2."
[[done.prove]]
claim = "independent evidence supports acceptance of the exact result; scope: this Warrant's final deliverable revision and the two obligations above."
agent = "Confirm from the change: a separate verifier reproduces required observations, reviews exact source/fixture/build digests and reports bounded findings; the authorized human accepts or resolves through the applicable process. Performer tests alone cannot establish this obligation."
[[done.prove]]
claim = "the delivered Warrant records remain structurally valid; scope: this Warrant's authored records and their current repository references; no claim of runtime feature correctness."
cmd = "./target/debug/war check --generated"
+++
## Problem

The RC.2 build requires the bounded result below; the existing implementation
does not establish this new contract merely by having similar legacy commands.

## Desired Outcome

1. The owner can review and adopt the exact RC.2 source set and its migration decisions; subsequent work has an explicit governing basis.
2. A reviewer can reproduce the named positive and refusal observations at
   Candidate source-set review and the existing SAS acceptance boundary.

## Scope

Preparation: Exact RC.2 adoption and compatibility basis.

## Non-goals

No work outside this bounded result. No historical signatures are rewritten.
No tracker TUI, service, browser, agent launcher, hotline or sibling integration
is required before Stable 1.0. Those workflows belong to Phase 3.

## SAS and Roadmap Traceability

The current SAS requirement WAR-SAS-RQ-050 governs bounded acceptance obligations.
The candidate feature/case mapping above defines the prospective RC.2 behavior.
The implementation roadmap records this Warrant's prerequisite edges and phase.

Carried over from 1.x OW-WAR-0074 (docs/warrants/OW-WAR-0074); the upgrade commit removed it from the tree, and git log shows it.
