+++
id = "OW-K0M5"
title = "Native systems keep artifact authority: OpenWarrant references, never re-owns, what another system holds"
[done]
[[done.prove]]
claim = "a native reference must name a holder that is not Git; scope: `deliverable.rs` validation, exercised by"
cmd = "bash conformance/plant-isolated.sh"
[[done.prove]]
claim = "nothing reads, rewrites or corrects a native-held artifact; scope: `war pins --refresh`, `war pins`, `war correct` and"
cmd = "bash conformance/plant-isolated.sh"
[[done.prove]]
claim = "a native deliverable neither passes nor reads as missing; scope: `war resolve --dry-run` and `war status` on the scratch"
cmd = "bash conformance/plant-isolated.sh"
[[done.prove]]
claim = "the verifier is told what it cannot see; scope: `war verify --bundle` on the scratch Warrant."
cmd = "bash conformance/plant-isolated.sh"
[[done.prove]]
claim = "the chosen form is a parsed, proposed ADR; scope: `docs/adr/atoms/OW-ADR-0026-native-held-deliverables.md`."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "every existing Warrant is unaffected; scope: every `deliverables.toml` in this repository at the delivery"
cmd = "./target/debug/war check --generated"
+++
## Problem

RQ-065 says native systems retain artifact authority. §11 names them: CAD,
datasets, instruments, invoices, payments, QMS records and other
domain-native facts. §13 gives `external` as a Source Holder kind, and §37.1
shows `target_ref` as a URI (`git://...`), not only a path.

OpenWarrant can only declare a deliverable as a file in this repository.
Every read of a deliverable joins `target_ref` to the repository root:
`resolve.rs` (existence and digests, §56.1 requirements 2 and 3),
`check.rs` (drift), `pins.rs` (refresh), `correct.rs` (corrections),
`bundle.rs` (the verification bundle) and `status.rs` (digest state). All
238 deliverables in this corpus are repository files.

So a Warrant whose real output lives in a native system has two options,
and both are wrong:

- copy the artifact into Git and declare the copy. The Warrant then owns
  it under OW-ADR-0021, pins its bytes, and `war correct` can "correct" it.
  That is OpenWarrant taking authority RQ-065 leaves with the native system.
- declare a reference anyway. Every reader then treats it as a missing
  file: `pins.unreadable`, drift, and "does not exist". That reports a
  question nobody could ask here as a failure (Law 15).

## Desired Outcome

A deliverable can name an artifact held by a native system. OpenWarrant
records the reference and never takes the artifact over:

- a native reference is recognized in one place (`deliverable.rs`) and
  must carry its holder: provenance with a non-`git` Source Holder, and a
  content digest when it claims content addressing;
- no command reads its bytes from the repository, rewrites its digest, or
  corrects it. Each says which system holds it;
- where a command needs the bytes and cannot have them, it says so by name.
  A native deliverable never passes a byte check here, and never reports as
  missing either;
- every existing Warrant is unaffected: repository paths parse, pin and
  own exactly as before;
- a proposed ADR records the reference form the owner chose.

## Non-goals

- Fetching anything from a native system, or any network access.
- Establishing a native artifact's digest so a Warrant can resolve on it.
  That needs a receipt nobody produces yet (U-002); this Warrant reports
  it as unestablished.
- Changing §56.1's thirteen booleans to three-valued results.
- `war document review` over a native-held document.
- Anything Knowledge Fabric does with native artifacts, and RQ-060
  (OW-WAR-0126).

Carried over from 1.x OW-WAR-0127 (docs/warrants/OW-WAR-0127); the upgrade commit removed it from the tree, and git log shows it.
