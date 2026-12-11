+++
id = "OW-3E85"
title = "Implement the BLUT adapter: PlanSpec lowering and lineage receipt"
[done]
[[done.prove]]
claim = "lowering produces a valid PlanSpec; scope: WAR stage graphs using named typed ports."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "lineage receipts are consumed; scope: §49.2."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "verified against real BLUT; scope: the checkout at `training/engine`."
cmd = "./target/debug/war check --generated"
+++
## Problem

BLUT owns typed computational execution and lineage (RQ-063). A computational stage cannot reach it: there is no lowering from a WAR stage graph to a BLUT PlanSpec, and no consumption of BLUT's lineage receipt. Unlike Katana, BLUT IS available on this host at `training/engine`, so this seam can be exercised.

## Desired Outcome

A computational stage lowers to a BLUT PlanSpec and its lineage receipt is consumed, without OpenWarrant duplicating BLUT's DAG, scheduler, or lineage model.

## Scope

Lowering (§49.1), adapter duties (§49.2), and the authority boundary (§49.3).

## Non-goals

- No DAG execution, no scheduling, no lineage computation. All three are BLUT's (RQ-064).

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-063` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0027 (docs/warrants/OW-WAR-0027); the upgrade commit removed it from the tree, and git log shows it.
