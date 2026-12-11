+++
id = "OW-W663"
title = "Implement Stage Dispatch compilation and actor-specific projection"
[done]
[[done.prove]]
claim = "a Dispatch is self-contained; scope: §47.1."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "projection is actor-specific; scope: §47.3."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "capabilities default to DENIED; scope: §55.2."
cmd = "./target/debug/war check --generated"
+++
## Problem

A stage cannot be handed to anyone. §47 defines a Dispatch as everything ONE
actor needs — exact basis, capabilities, resources, outputs, stop conditions — and
§47.3 requires an actor-specific projection so an actor receives only what its
role requires, not the whole Warrant.

## Desired Outcome

A stage compiles to a Dispatch carrying its exact basis and bounded authority. A stateless actor can execute from the Dispatch alone.

## Scope

The Dispatch schema (§47.1), compilation (§47.2), and actor-specific projection (§47.3).

## Non-goals

- No runtime. Executing a Dispatch is OW-WAR-0026 (Katana) and OW-WAR-0027 (BLUT).

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-042` — Complete; governing section in Basis.
- `WAR-SAS-RQ-043` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0023 (docs/warrants/OW-WAR-0023); the upgrade commit removed it from the tree, and git log shows it.
