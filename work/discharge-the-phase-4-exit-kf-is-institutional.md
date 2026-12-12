+++
id = "OW-XP3Q"
title = "Discharge the Phase 4 exit: KF is institutional authority, Git stays Source Holder"
[done]
[[done.prove]]
claim = "a real KF instance answered typed actions; scope: one running Knowledge Fabric instance, named and version-pinned."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the enterprise identifier came from KF, not from us; scope: §12.4 and §91.3 test 20."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "Git remained Source Holder after registration; scope: §91.3 test 21, for the registered Warrant."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "a §68 round trip preserved semantic and digest identity; scope: the registered Warrant, exported into an empty compatible instance."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "§91.3 and §91.13 are planted; scope: §91.3 tests 19 and 22, §91.13 tests 91 through 95."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the KF seam, read-only, against the live service"
agent = "Confirm from the change: the KF seam, read-only, against the live service"
[[done.prove]]
claim = "the seam's two refusals"
agent = "Confirm from the change: the seam's two refusals"
[[done.prove]]
claim = "KF was already running; nothing needed standing up"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "the blocker was on this side: no HTTP client existed"
agent = "Confirm from the change: EV-002"
[[done.prove]]
claim = "TLS is absent by LICENSE, and the gate is what said so"
agent = "Confirm from the change: EV-002"
[[done.prove]]
claim = "the missing TLS is a recorded limitation, not a latent failure"
agent = "Confirm from the change: the missing TLS is a recorded limitation, not a latent failure"
[[done.prove]]
claim = "the §68 export and round-trip plants"
agent = "Confirm from the change: the §68 export and round-trip plants"
[[done.prove]]
claim = "the §68 export REFUSES, naming four absent contents"
agent = "Confirm from the change: EV-003"
[[done.prove]]
claim = "the vacuous round trip is refused, and the refusal can fail"
agent = "Confirm from the change: EV-003"
[[done.prove]]
claim = "KF's `recorded_at` is a server column, and the envelope has no field for it"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "the write stopped at an empty action registry, not at authorization"
agent = "Confirm from the change: EV-001"
[[done.prove]]
claim = "OBL-001, OBL-002 and OBL-004 are held, not narrowed"
agent = "Confirm from the change: OBL-001, OBL-002 and OBL-004 are held, not narrowed"
+++
## Problem

§98 Phase 4's exit is "registered WARs use KF as institutional authority
while Git may remain Source Holder." OW-WAR-0028 and OW-WAR-0029 delivered §67's
32 typed actions, the §67.1 envelope, optimistic concurrency, idempotency, and
the §12 identity layers.

Nothing has been registered. Every Warrant here carries `enterprise_id = ""`,
which the manifest validator ENFORCES — a non-empty value is refused as
fabricated (§12.4). That refusal has never been tested against a real allocator,
because there has never been one.

The two authorities in the exit criterion are the whole difficulty. KF becomes
institutional authority; Git stays Source Holder. A registration that quietly
takes source authority too would satisfy a careless reading and destroy the
property §91.3 test 21 exists to protect.

## Desired Outcome

At least one Warrant registered through real KF typed actions, holding a
real allocated enterprise identifier, with Git still authoritative for its
source bytes and a round trip proving it.

## Scope

§67 in full, §83, §12, §68 preservation, §91.3 tests 19 and 22, §91.13 tests 91–95.

## Non-goals

- No migration of the whole corpus. One registered Warrant discharges the
  exit; forty is throughput, not proof.
- No clinical or regulated deployment of KF.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-003`, `WAR-SAS-RQ-004`, `WAR-SAS-RQ-005` — Complete; §12 and §83 govern.
- Discharges §98 Phase 4 exit and §99 criteria 12, 13 and 24.

Carried over from 1.x OW-WAR-0044 (docs/warrants/OW-WAR-0044); the upgrade commit removed it from the tree, and git log shows it.
