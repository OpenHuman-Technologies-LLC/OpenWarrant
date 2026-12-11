+++
id = "OW-WEZV"
title = "Implement `war plan` and the interview loop"
[done]
[[done.prove]]
claim = "a sentence produces a valid draft; scope: §99 criterion 1."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "questions are counted; scope: §99 criterion 2."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "planning never authorizes; scope: §27.2."
cmd = "./target/debug/war check --generated"
+++
## Problem

A Warrant is authored by hand — every one in this repository was. §99 criterion 1 is that a human can create a draft from one sentence, and criterion 2 that the planner asks only unresolved high-value questions. Neither is possible.

## Desired Outcome

`war plan "<one sentence>"` produces a reviewable, valid draft. The interview asks only what the request left genuinely unresolved.

## Scope

`war plan`, `war interview`, interview generation (§74.6), and the Appendix C interaction shape.

## Non-goals

- No decision-making. The planner drafts; the human authorizes (§27.2 forbids self-authorization).
- No ADR generation; that is OW-WAR-0036.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-071` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0035 (docs/warrants/OW-WAR-0035); the upgrade commit removed it from the tree, and git log shows it.
