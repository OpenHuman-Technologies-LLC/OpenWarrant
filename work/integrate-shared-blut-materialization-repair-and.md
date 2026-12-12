+++
id = "OW-1SW5"
title = "Integrate shared BLUT materialization repair and retained OW47 runtime evidence"
[done]
[[done.prove]]
claim = "provider retains owned dataset bytes; scope: standard cookbook materialize_dataset_path and declared source identities."
agent = "Confirm from the change: regression fails before fix; retained bytes survive source deletion;"
[[done.prove]]
claim = "original graph executes and invalid ports refuse; scope: original OW47 three-record corpus and two-stage PlanSpec, one real local run."
agent = "Confirm from the change: done status, both artifact receipts, equal expected bytes and external"
[[done.prove]]
claim = "integration preserves provenance and history; scope: new OW47 implementation records and this unsigned integration Warrant."
agent = "Confirm from the change: original failures retained, signed sources unchanged, no lineage graph"
+++
Make the existing OW47 two-stage corpus graph runnable through a source-pinned
BLUT standard cookbook, and integrate its truthful runtime evidence. The observed
provider failed to package a locator-only dataset; the repair retains owned bytes.
This is shared integration work, not a rewrite or resolution of signed OW47.

Out of scope: new graph semantics, relaxed artifact checks, copied lineage,
training/model calls, provider publication, SAS acceptance and assurance awards.

1.x gave it these paths too, which OW-MQ60 owns: docs/warrants/OW-WAR-0047/implementation/**, docs/warrants/OW-WAR-0108/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0108 (docs/warrants/OW-WAR-0108); the upgrade commit removed it from the tree, and git log shows it.
