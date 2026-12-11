+++
id = "OW-9SXQ"
title = "Amending an authorization keeps the superseded one beside it, as a retired response is kept"
[done]
[[done.prove]]
claim = "an amendment keeps the signed revision, and its attestation still verifies; scope: `war sign <alias> --ssh-sign` for revision 1 and revision 2 of"
cmd = "bash conformance/plant-isolated.sh"
[[done.prove]]
claim = "nothing is overwritten and a dry run keeps nothing; scope: the same scratch corpus."
cmd = "bash conformance/plant-isolated.sh"
[[done.prove]]
claim = "the kept file is not a second authorization; scope: `war check` and `war sign --list` on the scratch corpus after"
cmd = "bash conformance/plant-isolated.sh"
+++
## Problem

Recording an amended revision rewrites `authorization.toml` in place. The
revision the owner signed before is gone from the tree, and every
attestation over it stops verifying: on 2026-09-24, recording revision 2 of
27 Warrants produced 27 `attest.subject-drift` errors. The performer
restored each prior file from git history by the digest its attestation
names (commit 244f538e), which is what this Warrant makes the tool do.

Responses are already treated this way: a response a later act replaces is
retired beside its path as `<name>.<digest8>.response.toml` (§34.4:
supersede, never erase), and `war attest --verify` finds it there.
Authorizations were not, because until that day no attested authorization
had been amended.

## Desired Outcome

- Before `war authorize` (and `war sign`, and a batch) writes a new
  `authorization.toml`, the existing one is kept beside it as
  `authorization.<digest8>.toml`, `<digest8>` the first eight hex digits of
  its own sha256. Nothing is overwritten that a signature covered.
- `war attest --all --verify` passes across an amendment with no manual
  step.
- A dry run writes nothing, as today.

## Non-goals

- Changing the authorization record's schema, or keeping revision history
  inside one file.
- Retiring other records (`resolution.toml` is written once; corrections
  are already a chain).
- Any change to what an authorization means, or who may sign it.

Carried over from 1.x OW-WAR-0144 (docs/warrants/OW-WAR-0144); the upgrade commit removed it from the tree, and git log shows it.
