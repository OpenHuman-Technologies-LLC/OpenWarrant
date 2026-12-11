+++
id = "OW-Z7FT"
title = "Implement the canonical WAR IR and RFC 8785 digesting"
[done]
[[done.prove]]
claim = "the canonicalization library is selected by ADR and license-cleared; scope: the single dependency implementing RFC 8785."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "a valid Basis lowers to the IR; scope: the five Warrants in `docs/warrants/`, under the `delivery` profile."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "canonical output conforms to RFC 8785; scope: RFC 8785's published test vectors, plus the five Warrants."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "digests are domain-separated; scope: all fifteen domains."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "canonical output is host-independent; scope: two runs, differing in process, working directory, environment"
cmd = "./target/debug/war check --generated"
+++
## Problem

A parsed manifest is a value in one process's memory. Nothing yet gives a
Warrant a canonical form that two hosts agree on byte for byte, and without that
there is no digest, no contract identity, and no export that another system can
verify.

`openwarrant-compiler` currently declares fifteen digest domains and can hash
bytes. It cannot produce the bytes.

## Desired Outcome

A valid Compilation Basis lowers to a canonical WAR IR that serialises to
RFC 8785 canonical JSON, identically on any host, and digests computed over it
are domain-separated so that identical JSON in different semantic domains cannot
collide.

## Scope

The IR shape of §63, the `format_basis` pin of §64, RFC 8785 canonicalization,
and the domain-separated preimage construction of §65.2.

## Non-goals

- No rendering of the human Markdown parent. OW-WAR-0004.
- No `contract` immutability machinery, no attempts, no assurance case. Those IR
  sections exist in the shape but are not populated in Phase 1.
- No Knowledge Fabric export.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-014` — full WAR Markdown and canonical JSON compile from one
  Basis. Partial: the JSON half only; the Markdown half is OW-WAR-0004.
- `WAR-SAS-RQ-080` — the canonical portable WAR is RFC 8785 JSON. Complete.
- `WAR-SAS-RQ-081` — cross-system digests use explicit algorithms and domains.
  Complete.

Carried over from 1.x OW-WAR-0003 (docs/warrants/OW-WAR-0003); the upgrade commit removed it from the tree, and git log shows it.
