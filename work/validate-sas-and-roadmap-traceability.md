+++
id = "OW-AAP0"
title = "Validate SAS and Roadmap traceability"
[done]
[[done.prove]]
claim = "references resolve; scope: every `sas://` and `roadmap://` ref in this repository."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "an unresolvable reference is REFUSED; scope: a `sas://WAR-SAS-RQ-999`."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "requirements with no Warrant are reported; scope: all 57 requirements in §106."
cmd = "./target/debug/war check --generated"
+++
## Problem

Manifests declare `[[implements]] ref = "sas://WAR-SAS-RQ-014"` and the Warrant
Overview tallies them — but nothing checks the requirement EXISTS. A typo
produces a confident coverage claim for a requirement that was never written.
The Overview already labels its tally "claimed, not verified" for exactly this
reason.

§34.4 also requires architecture-change discovery: work that turns out to change
the architecture must surface a needed SAS revision rather than proceeding.

## Desired Outcome

Every `sas://` reference resolves against the SAS's own §106 index. Unresolvable references fail closed. Requirement status is a separate record from a Warrant's claim (§34.3).

## Scope

Requirement reference resolution, the WAR implementation relation, requirement status as a distinct record, and architecture-change discovery.

## Non-goals

- No verification that a requirement is actually MET; §34.3 makes that a separate
  record, and meeting it is proved by gates (OW-WAR-0020), not by traceability.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-022` — Complete; see Basis for the governing section.

Carried over from 1.x OW-WAR-0013 (docs/warrants/OW-WAR-0013); the upgrade commit removed it from the tree, and git log shows it.
