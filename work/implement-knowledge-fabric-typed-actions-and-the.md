+++
id = "OW-592G"
title = "Implement Knowledge Fabric typed actions and the controlled-action envelope"
[done]
[[done.prove]]
claim = "actions are typed and enveloped; scope: §67."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "direct status edits are REFUSED; scope: RQ-076."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "concurrency and idempotency hold; scope: §67.3, §67.4."
cmd = "./target/debug/war check --generated"
+++
## Problem

Nothing can talk to Knowledge Fabric. §67 requires state change through TYPED ACTIONS rather than direct status edits (RQ-076) — the rule that stops a client from writing a lifecycle field directly. A Knowledge Fabric checkout is available on the development host, so this is buildable and partly testable. The path is deliberately not recorded here: where a developer keeps a checkout is not a fact about the Warrant.

## Desired Outcome

OpenWarrant changes federated state only through typed KF actions, with an action envelope carrying optimistic concurrency and idempotency.

## Scope

The controlled-action vocabulary (§67), the envelope (§67.1), server time (§67.2), optimistic concurrency (§67.3), and idempotency (§67.4).

## Non-goals

- No registration or identity allocation; that is OW-WAR-0029.
- No reimplementation of KF's action kernel — it is TypeScript and stays there (§77.3).

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-076` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0028 (docs/warrants/OW-WAR-0028); the upgrade commit removed it from the tree, and git log shows it.
