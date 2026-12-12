+++
id = "OW-1KXB"
title = "Release 1.0: the seven acts that close the plan, deferred to the owner's signature"
[done]
[[done.prove]]
claim = "the tree is relicensed and the register names the attestation namespace; scope: `LICENSE`, `NOTICE`, `Cargo.toml`, every SPDX header, `docs/authority/allowed_signers`."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "every signature is the owner's, made at the workstation; scope: the SAS acceptance, three authorizations, and OW-WAR-0042's resolution."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "corrections cover every drift and the tag exists; scope: every `deliverable.digest-drift` on a resolved Warrant; `v1.0.0`."
cmd = "./target/debug/war check --generated"
+++
## Problem

The 1.0 plan's performer half is landed (36 reviewed commits on
`feat/battery-split`). Seven acts remain, and every one is a human's: a
licence change, four signatures of acceptance and authorization, twenty-six
corrections, a reviewed application of a recorded draft with its
verification and resolution, an edit to a human-written register, and a
release tag. An agent attempting them is refused twice over: by the key's
confirm dialog and by the harness's permission classifier.

## Desired Outcome

The seven acts are on record as stages of one Warrant, each performed by the
owner at the workstation, in an order that signs final bytes last; the tag
`v1.0.0` exists; the battery reads 264/264.

## Scope

Exactly the seven acts, in the order the work order gives. The relicense's
mechanical remainder (headers, NOTICE, ADR, docs, re-pins) is the performer's
once the owner has changed `LICENSE` and the manifest's licence string.

## Non-goals

- No act here is performed by an agent, on any instruction. The owner's
  provisional approval is recorded in `rationale.toml` as a blocking unknown
  whose resolution is the signature itself.
- Publishing to crates.io is the release workflow's, gated on the tag and the
  licence.

## SAS and Roadmap Traceability

`sas://WAR-SAS-RQ-030` (authorized Contract Revisions are immutable: the
corrections supersede, never regenerate), `sas://WAR-SAS-RQ-036`,
`sas://WAR-SAS-RQ-085`; `roadmap://OW-PHASE-9/release`.

Carried over from 1.x OW-WAR-0067 (docs/warrants/OW-WAR-0067); the upgrade commit removed it from the tree, and git log shows it.
