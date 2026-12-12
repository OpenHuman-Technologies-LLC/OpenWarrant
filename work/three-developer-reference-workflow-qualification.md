+++
id = "OW-9XCE"
title = "Three-developer reference workflow qualification study"
owns = ["conformance/study/**"]
[done]
[[done.prove]]
claim = "Three real consenting participants; scope: P1,P2,P3 sessions using exact pinned workflow builds and disposable repositories."
agent = "Confirm from the change: Redacted consent confirmation and observed session records; missing consent or synthetic participants refuse qualification."
[[done.prove]]
claim = "Low-friction thresholds measured; scope: Every participant, not an average: setup ≤600 seconds and administration ≤60 seconds."
agent = "Confirm from the change: Reproducible totals from classified event intervals; missing measurements, assistance and over-threshold cases remain visible and cannot pass silently."
[[done.prove]]
claim = "Real completion and retained failures; scope: One declared Warrant outcome per participant."
agent = "Confirm from the change: Exact result/evidence pointers, observed completion and independent review of the study; interrupted or failed attempts are retained and do not become completed sessions."
+++
## Problem
Synthetic fixtures cannot establish whether developers can use the reference workflow with low friction.

## Desired Outcome
Three consenting developers each onboard a repository and complete one bounded Warrant using
the actual reference workflow. Retain measured times, failures and exact build/scenario identities.

## Scope
A formative three-person study: active setup at most 600 seconds (10 minutes) per participant and administration
at most 60 seconds per Warrant. Measure substantive review, implementation and waiting separately.

## Non-goals
Population-wide usability claims, covert telemetry, production deployment, signature delegation,
substituting agents for participants or deleting failures to improve results.

1.x gave it these paths too, which OW-MQ60 owns: .github/workflows/study-checks.yml, docs/warrants/OW-WAR-0095/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0095 (docs/warrants/OW-WAR-0095); the upgrade commit removed it from the tree, and git log shows it.
