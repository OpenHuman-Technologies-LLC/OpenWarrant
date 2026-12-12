+++
id = "OW-H07R"
title = "Implement portable preservation: one-file export and round trip"
[done]
[[done.prove]]
claim = "the export is complete; scope: §68.2's five categories, for sections that exist."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the round trip is byte-stable; scope: RQ-083."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "history survives; scope: RQ-084."
cmd = "./target/debug/war check --generated"
+++
## Problem

`WAR.json` carries sources and relations. §68.2 requires an export to include contract, sources, receipts, assurance, and resolution — most of which do not exist yet — and §68.3 requires export→import→export to preserve semantic identity. A minimal round trip is already tested; the full one is not, because there is nothing to round trip.

## Desired Outcome

One file carries a complete Warrant: contract, sources, receipts, assurance case, and resolution. Export→import→export is byte-stable, and superseded, disputed, and annulled records remain available (RQ-084).

## Scope

The one-file export (§68.1), its contents (§68.2), and round-trip preservation (§68.3).

## Non-goals

- No cross-version migration; §69's additive evolution covers forward compatibility and breaking changes are a protocol decision.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-082` — Complete; governing section in Basis.
- `WAR-SAS-RQ-083` — Complete; governing section in Basis.
- `WAR-SAS-RQ-084` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0030 (docs/warrants/OW-WAR-0030); the upgrade commit removed it from the tree, and git log shows it.
