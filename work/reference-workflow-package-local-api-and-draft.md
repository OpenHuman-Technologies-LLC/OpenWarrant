+++
id = "OW-W6BA"
title = "Reference workflow package: local API and draft webapp"
[done]
[[done.prove]]
claim = "Draft authoring persists exact source and revisions; scope: local reference API and browser operations exercised by HTTP/QA fixtures."
agent = "Confirm from the change: create, SDK-valid source, revision history, restart and unchanged old bytes."
[[done.prove]]
claim = "Unauthorized and stale writes refuse; scope: named HTTP and persistence boundary fixtures, not a production security claim."
agent = "Confirm from the change: missing/wrong token, foreign Host/Origin, unsupported fields, malformed"
[[done.prove]]
claim = "Existing records are reconciled without invented authority; scope: every current legacy Warrant inventoried at the named source revision."
agent = "Confirm from the change: recorded implementation and legacy states stay distinct; pending routes"
[[done.prove]]
claim = "Independent review and structure; scope: exact implementation diff and its bounded evidence."
agent = "Confirm from the change: separate review contexts and repository gate; no self-issued Verified mark."
+++
## Problem
The read-only tracker cannot author SDK documents or supply a workflow API.

## Desired Outcome
A separate local reference workflow package serves a browser app and authenticated
HTTP API for versioned Warrant drafts through the existing SDK CLI boundary.
Existing repository Warrant progress remains inspectable without altering history.

## Scope
Create, read, list and revise unverified drafts; preserve exact prior source bytes;
refuse stale revision writes and unauthorized calls; retain state across restart.
Produce a full existing-Warrant reconciliation inventory for release preparation.

## Non-goals
Agent launch, execution claims, human signing, qualification, merge/deploy,
semantic compilation, shared hosting and final Phase 3 qualification are later slices.

Carried over from 1.x OW-WAR-0093 (docs/warrants/OW-WAR-0093); the upgrade commit removed it from the tree, and git log shows it.
