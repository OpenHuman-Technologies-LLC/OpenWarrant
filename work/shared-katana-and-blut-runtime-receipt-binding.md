+++
id = "OW-GMZN"
title = "Shared Katana and BLUT runtime receipt binding contract"
owns = ["crates/openwarrant-core/src/document/runtime.rs", "Cargo.lock", "docs/COMMANDS.md", "conformance/plants.d/130-small-surface.sh", "schemas/native-draft/**", "conformance/native_schema_pack.py", "conformance/plants.d/176-native-schema-pack.sh", "conformance/source_workspace.py", "conformance/plants.d/177-source-workspace.sh"]
[done]
[[done.prove]]
claim = "exact dispatch and provider binding; scope: shared adapter receipt capture and assessment for declared runtime stages."
agent = "Confirm from the change: actual provider receipt passes for its recorded dispatch; known but wrong contract, dispatch, stage, attempt, provider or registry is refused by the intended rule before writes. Exact replay changes no stored bytes. Missing historical binding is UNKNOWN."
[[done.prove]]
claim = "authentic provider facts and terminal outcomes; scope: declared Katana/BLUT receipt schemas and exact integration revisions."
agent = "Confirm from the change: positive actual execution plus altered seal, mixed-job artifacts, invalid lineage reference, nonterminal/halted/cancelled/failed run, missing provider verification and unsupported schema controls. Provider verification remains distinct from a local byte checksum. No synthesized PromptIR or copied BLUT lineage."
[[done.prove]]
claim = "retention, limits and basis changes; scope: SDK/CLI imports, current basis assessment and configured limits."
agent = "Confirm from the change: interrupted publication preserves previous receipt, stale contract/attempt refuses, one missing stage cannot satisfy the whole Warrant, unauthorized capability refuses, unmetered hard cap refuses, unknown cost never becomes zero. Missing/invalid milestones never exempts work."
[[done.prove]]
claim = "real cross-project qualification; scope: the shared contract's declared provider revisions and checked integration workflow."
agent = "Confirm from the change: actual Katana and BLUT runs at exact revisions, independent findings, full local/hosted checks and required authorized participant acceptance. Synthetic fixtures and retained historical observations remain labeled. Performer checks do not award assurance or authorize/resolve this Warrant."
+++
Runtime work must return a real provider receipt that OpenWarrant can match to the exact work it sent. Today the resolver has no connected receipt store and cannot establish the runtime requirement for any Katana or BLUT stage.

One shared Warrant governs the adapter boundary across OpenWarrant, Katana and BLUT. Each project implements its own side; no drifting copies of this contract. OpenWarrant owns dispatch bindings, import observations and resolution assessment. Providers own execution facts, receipt sealing and their authoritative logs or lineage.

Outcome: an attributable receipt from an actual run can satisfy the matching requirement for its own dispatch, contract, stage and attempt. Wrong, stale, missing, unverifiable or incomplete records cannot. This does not itself establish independent assurance or human acceptance.

Out of scope: rewriting provider conversations, copying BLUT lineage into a Warrant, changing signed legacy records, signing as a human, inventing a receipt digest or performing paid calls without reliable accounting.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-cli/src/runtime_capture.rs, crates/openwarrant-cli/src/runtime_capture/**, crates/openwarrant-cli/src/resolve.rs, crates/openwarrant-cli/src/resolve/runtime.rs, crates/openwarrant-cli/src/lib.rs, crates/openwarrant-compiler/src/runtime_basis.rs, docs/warrants/OW-WAR-0149/**, docs/warrants/generated/**, crates/openwarrant-cli/src/dispatch.rs, crates/openwarrant-cli/tests/runtime_capture.rs, docs/warrants/OW-WAR-0111/implementation/progress.json, crates/openwarrant-cli/src/preservation.rs, crates/openwarrant-cli/src/preservation/**, crates/openwarrant-cli/Cargo.toml, docs/adr/atoms/OW-ADR-native-inputs-98b57f41.md, crates/openwarrant-cli/tests/collector_signature.rs, crates/openwarrant-cli/src/resolution_cmd.rs, crates/openwarrant-cli/src/authority_check.rs, docs/adr/atoms/OW-ADR-native-policy-e8b574f1.md, crates/openwarrant-cli/src/resolution_cmd/**, crates/openwarrant-cli/src/repo.rs, docs/adr/atoms/OW-ADR-native-acceptance-7d21adfa.md, crates/openwarrant-cli/tests/support/native_acceptance.rs, crates/openwarrant-cli/src/schemas.rs, crates/openwarrant-cli/src/schema_typescript.rs, crates/openwarrant-cli/tests/dispatch_bundle_cli.rs, crates/openwarrant-cli/src/source_workspace.rs, crates/openwarrant-cli/src/dispatch_bundle_cmd.rs, crates/openwarrant-cli/src/output.rs, .github/workflows/reference-web-checks.yml.

1.x gave it these paths too, which OW-0E45 owns: apps/openwarrant-web/server.py, apps/openwarrant-web/test_workflow.py, apps/openwarrant-web/README.md, apps/openwarrant-web/test_execution.py, apps/openwarrant-web/test_verifier_service.py, apps/openwarrant-web/execution.py, apps/openwarrant-web/runtime_link.py, apps/openwarrant-web/test_runtime_recovery.py.

Carried over from 1.x OW-WAR-0149 (docs/warrants/OW-WAR-0149); the upgrade commit removed it from the tree, and git log shows it.
