+++
id = "OW-7HQR"
title = "Generate the schema pack and implement protocol versioning"
[done]
[[done.prove]]
claim = "schemas generate from the types; scope: the IR, manifest, Dispatch, Submission, and gate schemas."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the pack is digested and pinned; scope: §64."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "generated schemas cannot drift; scope: the generation step."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "TypeScript consumes rather than reimplements; scope: §83.4."
cmd = "./target/debug/war check --generated"
+++
## Problem

`FormatBasis` names a schema pack `openwarrant-schema-pack` version `0.1.0` that does not exist as an artifact. §64 requires it to transitively pin core schema, profiles, vocabularies, gate schemas, and the Dispatch and Submission protocols. §83.4 requires KF's TypeScript to consume GENERATED schemas rather than reimplement WAR semantics — impossible while nothing is generated.

## Desired Outcome

The schema pack is a real, digested artifact. JSON Schema is generated from the Rust types, TypeScript consumes it, and protocol versioning is enforced.

## Scope

Schema pack assembly and digesting (§64), semantic versioning and additive evolution (§69.1–§69.2), breaking-change handling (§69.3), and unknown extensions (§69.4).

## Non-goals

- No TypeScript implementation of WAR semantics. §77.3 and §83.4 keep TS as an integration layer.

## SAS and Roadmap Traceability

No §106 requirement maps here directly; enabling work named in the Production Roadmap.

Carried over from 1.x OW-WAR-0032 (docs/warrants/OW-WAR-0032); the upgrade commit removed it from the tree, and git log shows it.
