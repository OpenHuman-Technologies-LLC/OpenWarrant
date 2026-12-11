+++
id = "OW-3ZCZ"
title = "Implement prerequisites and Preflight"
[done]
[[done.prove]]
claim = "all six dimensions are addressed; scope: §32.1 contract, §32.2 context, §32.3 graph, §32.4 runtime,"
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "an unchecked dimension BLOCKS; scope: a dimension Preflight cannot exercise locally."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the report names what it could not exercise; scope: every Preflight run."
cmd = "./target/debug/war check --generated"
+++
## Problem

`war check` says WELL-FORMED and explicitly refuses to say READY, because §32
defines readiness as including Preflight and Preflight does not exist. Every
report carries that caveat. A Warrant can be perfectly well-formed and completely
unexecutable — its gates may name tools that are absent, its context may be
unresolvable, its authority may be missing.

## Desired Outcome

`war preflight` exercises the real actor path (§32.7) and readiness becomes a claim about executability, not just about the record. The WELL-FORMED caveat is removed because it is no longer needed.

## Scope

Contract, context, graph, runtime, gates, and authority readiness (§32.1–§32.6), and the Preflight command.

## Non-goals

- No execution. Preflight proves a stage COULD run; running it is OW-WAR-0023.
- No gate execution; Preflight checks a gate is ASKABLE, which is §44.1 and
  arrives with OW-WAR-0020.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-035` — see the SAS section named in Basis. Complete.

Carried over from 1.x OW-WAR-0011 (docs/warrants/OW-WAR-0011); the upgrade commit removed it from the tree, and git log shows it.
