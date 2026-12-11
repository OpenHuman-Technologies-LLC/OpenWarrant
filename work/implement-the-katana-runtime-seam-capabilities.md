+++
id = "OW-K6ZY"
title = "Implement the Katana runtime seam, capabilities, and receipts"
[done]
[[done.prove]]
claim = "a Dispatch maps to a Katana request without a PromptIR; scope: §48.2."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "receipts are consumed, never minted; scope: §48.4."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the seam declares itself unverified; scope: the absence of a live Katana."
cmd = "./target/debug/war check --generated"
+++
## Problem

Katana owns the agent runtime and PromptIR (RQ-062), and OpenWarrant must not
duplicate it (RQ-064). What OpenWarrant owes is its side: compiling a Dispatch
Katana can execute, and consuming the runtime receipt Katana returns.

Neither exists. Katana also has no checkout on this host, so the seam can be
built but not exercised.

## Desired Outcome

OpenWarrant compiles a Dispatch to Katana's expected shape and consumes its runtime receipt, without owning PromptIR, capabilities, or the agent loop.

## Scope

The runtime seam (§48.1), the PromptIR boundary (§48.2), capability declaration (§48.3), runtime receipts (§48.4), and taint (§48.5).

## Non-goals

- **No PromptIR.** §48.2 gives Katana ownership; constructing one here would be
  the duplication RQ-064 forbids.
- No live execution — Katana is not checked out. Integration is beta.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-044` — Complete; governing section in Basis.
- `WAR-SAS-RQ-062` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0026 (docs/warrants/OW-WAR-0026); the upgrade commit removed it from the tree, and git log shows it.
