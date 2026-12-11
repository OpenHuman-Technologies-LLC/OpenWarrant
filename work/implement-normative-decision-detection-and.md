+++
id = "OW-7XF5"
title = "Implement normative-decision detection and proposed-ADR generation"
[done]
[[done.prove]]
claim = "one classifier, not two; scope: OW-WAR-0010 and this Warrant."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "an undocumented normative decision FAILS; scope: §91.4 test 23."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "execution choices are NOT flagged; scope: §19.2."
cmd = "./target/debug/war check --generated"
+++
## Problem

RQ-020 says every normative decision is a first-class ADR, and §91.4 test 23 says a normative decision with no ADR FAILS contract validation. Nothing detects one. The two ADRs in this repository exist because I chose to write them; a third decision made silently would leave no trace.

## Desired Outcome

A normative decision without an ADR fails contract validation. The planner proposes an ADR draft when it detects one, and §19.2's execution choices are correctly excluded.

## Scope

Decision detection (§74.7), the normative/execution distinction (§19.2), ADR creation during execution (§19.5), and proposed-ADR generation (RQ-073).

## Non-goals

- No judgement about whether a decision is GOOD. Detection is about whether a choice is normative, not whether it is right.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-020` — Complete; governing section in Basis.
- `WAR-SAS-RQ-073` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0036 (docs/warrants/OW-WAR-0036); the upgrade commit removed it from the tree, and git log shows it.
