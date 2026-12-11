+++
id = "OW-YF2F"
title = "Report unsupported telemetry as unknown without changing historical baselines"
[done]
[[done.prove]]
claim = "unsupported eligibility is unknown; scope: public telemetry CLI over a Git-backed fixture; no complete admission claim."
agent = "Confirm from the change: missing eligibility collector yields `not_measurable_yet`, never `value: 0`; actual zero amendments remains a measured zero."
[[done.prove]]
claim = "collection gaps do not invent history; scope: unsupported interview, replay, reopening and post-resolution metrics."
agent = "Confirm from the change: reasons describe absent collection capability; real Git candidate detection still produces observations."
[[done.prove]]
claim = "provenance remains intact; scope: shared unresolved telemetry deliveries and original baseline."
agent = "Confirm from the change: old digests retained as inputs, original baseline unchanged, generated corpus and full gate pass."
+++
Repair unsupported telemetry claims in OW41/OW39 shared delivery. Unmeasured authorization eligibility must remain unknown, and collector gaps must not assert events never happened. Preserve historical baseline bytes and signed records. This follow-up covers repair and evidence only; original derived metrics and historical-before-tuning obligations remain with OW41.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-cli/src/telemetry.rs, crates/openwarrant-cli/tests/telemetry_integrity_cli.rs, docs/warrants/OW-WAR-0039/deliverables.toml, docs/warrants/OW-WAR-0041/deliverables.toml, docs/warrants/OW-WAR-0041/implementation/**, docs/warrants/OW-WAR-0100/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0100 (docs/warrants/OW-WAR-0100); the upgrade commit removed it from the tree, and git log shows it.
