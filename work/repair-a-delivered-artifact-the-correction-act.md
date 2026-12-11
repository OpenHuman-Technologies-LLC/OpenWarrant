+++
id = "OW-PYCR"
title = "Repair a delivered artifact: the correction act for a resolved Warrant"
[done]
[[done.prove]]
claim = "the act is written down before it is built; scope: §34.4 applied to deliverables."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "an agent cannot correct a deliverable; scope: §27.2."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "uncorrected drift is still an error; scope: `deliverable.digest-drift`."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "a correction record is append-only and cannot be quietly restated; scope: the correction record; the two remaining plants of the six."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "the superseded digest remains available; scope: RQ-084; §34.4 step 4."
cmd = "./target/debug/war check --generated"
+++
## Problem

This repository can deliver an artifact and it can refuse a change to one. It
cannot repair one.

`deliverables.toml` pins the bytes of each delivered file, and `war check` raises
`deliverable.digest-drift` when those bytes move. Once the Warrant is resolved,
that pin has no authorized way to change. Three defects hit that wall on
2026-09-03, all found by other projects reading our seams:

- the Dispatch compiler drops every continuation line of a wrapped instruction,
  so a stateless actor is told less than the contract says
  (`crates/openwarrant-compiler/src/dispatch.rs`, deliverable D-002 of resolved
  OW-WAR-0056);
- `war status` falls back to the literal namespace `"OW"` instead of the
  repository's configured one, so another program's phases render under this
  program's name (`crates/openwarrant-cli/src/status.rs`, deliverable of
  resolved OW-WAR-0055 and OW-WAR-0057);
- neither `war sas accept` nor `war authorize` validates `effective_time`, so a
  placeholder can enter an immutable record
  (`crates/openwarrant-cli/src/sas.rs`, deliverable of resolved OW-WAR-0058).

Each fix is small. None can be made. The gate is not wrong to refuse — a
delivered artifact must not move because the performer noticed something
afterwards. What is missing is the act that lets it move for a reason.

The failure mode is not the defects. It is that known-wrong artifacts accumulate
until somebody decides the digest gate is an obstacle rather than a control, and
routes around it. That decision, once taken, is taken for every artifact.

## Desired Outcome

A named, authorized act supersedes a delivered artifact of a resolved Warrant,
leaving the original record intact and legible as history — with the superseding
act refused unless it carries what makes it answerable.

## Scope

The correction act; what it records; what refuses it; §34.4's shape applied to
deliverables rather than requirements.

## Non-goals

- **No weakening of `deliverable.digest-drift`.** Drift with no correction record
  must stay an error. A repair path that silences the detector has removed the
  control it was meant to complete.
- **No annulment of resolutions.** §56.2 records stay immutable and stay
  satisfied. A corrected artifact does not unmake the judgment that accepted it.
- No fixing of the three defects here. They are the evidence that the act is
  needed, and each is its own work once the act exists.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-020` — Partial; the correction act is a normative decision and
  gets an ADR.
- `WAR-SAS-RQ-084` — Partial; the superseded deliverable record remains
  available.

Carried over from 1.x OW-WAR-0064 (docs/warrants/OW-WAR-0064); the upgrade commit removed it from the tree, and git log shows it.
