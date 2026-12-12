+++
id = "OW-D64E"
title = "Implement KF registration, global identity allocation, and federation"
[done]
[[done.prove]]
claim = "allocation preserves the UUID; scope: §91.3 test 17."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "Source Holder is not transferred; scope: RQ-004, §91.3 test 21."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "offline still works; scope: RQ-070."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "fabrication is still refused; scope: §91.3 test 20."
cmd = "./target/debug/war check --generated"
+++
## Problem

Every Warrant here has `enterprise_id = ""`, and `war check` refuses any locally-set value because §91.3 test 20 forbids fabricating one. That refusal is correct and it is also the whole of federation: there is no way to legitimately OBTAIN an identifier, and no cross-repository reference resolution (RQ-005).

## Desired Outcome

A Warrant registers with KF, receives an official enterprise identifier, and keeps Git as Source Holder (RQ-004). Cross-repository relations resolve through federation.

## Scope

Registration, enterprise identifier allocation (§12.4), the federation record (§12.5), offline creation preserved (§12.6), and stable references (§12.7).

## Non-goals

- No transfer of source authority. §12.5 and RQ-004 are explicit that registration adds authority without taking Git's.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-003` — Complete; governing section in Basis.
- `WAR-SAS-RQ-004` — Complete; governing section in Basis.
- `WAR-SAS-RQ-005` — Complete; governing section in Basis.

Carried over from 1.x OW-WAR-0029 (docs/warrants/OW-WAR-0029); the upgrade commit removed it from the tree, and git log shows it.
