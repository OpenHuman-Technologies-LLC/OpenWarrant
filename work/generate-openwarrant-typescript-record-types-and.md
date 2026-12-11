+++
id = "OW-6J4Q"
title = "Generate OpenWarrant TypeScript record types and integrate KF consumption"
owns = ["schemas/typescript/**", "conformance/integration/typescript/**", "docs/integrations/typescript.md"]
[done]
[[done.prove]]
claim = "deterministic structural declarations; scope: current 15 schema families and explicitly supported generation constructs."
agent = "Confirm from the change: repeat generation is identical; real TypeScript positive fixtures"
[[done.prove]]
claim = "honest limits and drift refusal; scope: generator and artifact/source identity manifest."
agent = "Confirm from the change: unsupported construct/reference refuses; edited output fails normal"
[[done.prove]]
claim = "actual KF consumption; scope: KF Warrant package's real build/import boundary."
agent = "Confirm from the change: pinned generated declaration imports compile in the provider build;"
[[done.prove]]
claim = "preserved history and shared integration evidence; scope: this cross-project work and original OW32 records."
agent = "Confirm from the change: both source revisions and artifact identities retained; one shared"
+++
Complete the missing OW32 TypeScript/KF consumption scope without rewriting its
signed contract or historical outcome. Generate record declarations from current
OpenWarrant schemas and use them in the real KF Warrant package build.

This is one shared work contract. OpenWarrant owns generation and artifact identity;
Knowledge Fabric owns imports and runtime boundary integration. No duplicated
provider Warrant may redefine these requirements. No legacy assurance is awarded.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-cli/src/schemas.rs, crates/openwarrant-cli/src/schema_typescript.rs, crates/openwarrant-cli/src/main.rs, docs/warrants/OW-WAR-0110/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0110 (docs/warrants/OW-WAR-0110); the upgrade commit removed it from the tree, and git log shows it.
