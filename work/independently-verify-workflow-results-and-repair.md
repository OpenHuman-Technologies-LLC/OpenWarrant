+++
id = "OW-APFC"
title = "Independently verify workflow results and repair within limits"
[done]
[[done.prove]]
claim = "independent verification binds exact candidate; scope: configured synthetic processes, real HTTP and separate Git workspaces."
agent = "Confirm from the change: successful isolated verifier with exact source/revision/checks;"
[[done.prove]]
claim = "repair and rebuttal loops preserve gates and limits; scope: configured reference workflow and retained records."
agent = "Confirm from the change: failed check triggers bounded repair and new verification; exhaustion"
[[done.prove]]
claim = "UI and reports remain truthful; scope: reference API/browser and deterministic progress projections."
agent = "Confirm from the change: browser shows findings, repairs and escalation; unknown differs from"
+++
Reference execution can finish implementation and route questions, but it cannot
run the configured independent verification/repair/rebuttal loop. Add that loop
without turning performer reports into independent evidence or human acceptance.

Outcome: a configured exact candidate can be independently reviewed in a separate
workspace/context, repaired within explicit limits, reviewed again, and escalated
when disagreement or uncertainty remains. Prototype completion stays available.

Out of scope: real-model quality benchmarks, human assurance signatures, publishing
Stable, deployment, unknown-writer fencing/replacement and global CLI convergence.

1.x gave it these paths too, which OW-MQ60 owns: docs/warrants/OW-WAR-0107/**, docs/warrants/generated/**.

1.x gave it these paths too, which OW-9VKZ owns: docs/THREAT_MODEL.md.

1.x gave it these paths too, which OW-0E45 owns: apps/openwarrant-web/**.

Carried over from 1.x OW-WAR-0107 (docs/warrants/OW-WAR-0107); the upgrade commit removed it from the tree, and git log shows it.
