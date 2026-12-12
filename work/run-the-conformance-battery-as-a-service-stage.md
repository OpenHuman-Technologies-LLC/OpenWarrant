+++
id = "OW-CS06"
title = "Run: the conformance battery as a service stage"
[done]
[[done.prove]]
claim = "a service stage runs, receipts, and submits only what a run may request; scope: STAGE-001 under `war run`."
cmd = "true"
[[done.prove]]
claim = "the battery passes as a stage; scope: STAGE-002 under `war run`."
cmd = "bash conformance/plant-isolated.sh"
+++
Run the conformance battery as a service stage of a Warrant, so that a run —
not a code change, not a document — is a kind of work OpenWarrant can
dispatch, bound in time, receipt, and hand to a human as a submission that
asks only to be verified or to be unblocked.

## Out of scope

Scheduling, retries, and containment (cgroups, sandboxes): a run is bounded
in wall time and nothing else in 1.0.

Carried over from 1.x OW-WAR-0066 (docs/warrants/OW-WAR-0066); the upgrade commit removed it from the tree, and git log shows it.
