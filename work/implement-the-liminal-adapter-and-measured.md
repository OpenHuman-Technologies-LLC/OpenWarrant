+++
id = "OW-MNHB"
title = "Implement the Liminal adapter and measured parity harness"
[done]
[[done.prove]]
claim = "Liminal is available; scope: a checkout on the build host."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the adapter produces canonical IR; scope: the corpus under `docs/warrants/`."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "parity is byte-identical over the WHOLE corpus; scope: every Warrant and ADR, not a sample."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "cutover requires measured parity; scope: §82.4."
cmd = "./target/debug/war check --generated"
+++
## Problem

§20 of the resolved decisions says: define the Liminal protocol now, ship the
constrained Markdown adapter first. The Markdown adapter shipped. The Liminal
protocol does not exist, and §98 Phase 8's exit is that Liminal becomes the
SINGLE production document semantic compiler — meaning the Markdown adapter is
eventually retired.

`Quitetall/liminal` exists as a repository, created 2026-08-18, with no checkout
on this host.

## Desired Outcome

A Liminal adapter produces the same canonical IR as the Markdown adapter for the same sources, proven by a measured parity harness. Cutover happens only after parity is demonstrated, not asserted.

## Scope

The Liminal adapter (§82.2), adapter parity (§82.3), and cutover (§82.4, §97.5).

## Non-goals

- No replacement of the Markdown adapter until parity is measured. §97.5 keeps the old compiler as a compatibility oracle during that period.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-061` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0040 (docs/warrants/OW-WAR-0040); the upgrade commit removed it from the tree, and git log shows it.
