+++
id = "OW-MQ60"
title = "Governed Bonsai evidence for pull-request workflow"
owns = ["bonsai.toml", "crates/openwarrant-cli/**", "crates/openwarrant-compiler/**", ".github/**", "docs/warrants/OW-WAR-0050/**", "docs/warrants/**", "docs/gates/**", "docs/adr/**"]
[done]
[[done.prove]]
claim = "scope changes move the Warrant contract; scope: compiler Basis, canonical IR, and generated Warrant projection."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "evidence binds exact candidate and machine policy; scope: `war bonsai check`, scope parser, git binding, JSON evidence."
cmd = "./target/debug/war bonsai verify-evidence --evidence bonsai-evidence.json"
[[done.prove]]
claim = "only scope and architecture block the pilot; scope: Bonsai policy and adapter finding filter."
cmd = "./target/debug/war bonsai verify-evidence --evidence bonsai-evidence.json"
[[done.prove]]
claim = "PR workflow remains report-only pending qualification; scope: PR template, CI workflow, and rollout ADR."
cmd = "./target/debug/war check --generated"
+++
## Problem

OpenWarrant records work and evidence, while Bonsai checks repository structure.
Neither currently binds one pull-request diff to the other. A passing Bonsai
run can therefore be real but unrelated to a Warrant, and a Warrant can name
scope only in prose.

## Desired Outcome

A draft Warrant can bind a repository, policy digest, path scope, and
obligations in `scope.toml`. `war bonsai check` then emits evidence tying that
scope and contract digest to an exact base, head, tree, policy, Bonsai output,
and verdict.

## Scope

OpenWarrant's compiler and CLI seam, the pilot Bonsai policy, pull-request
automation, draft integration ADRs, and qualification plants.

## Non-goals

- This Warrant does not authorize work, verify a result, or resolve any
  obligation. Those remain external human actions.
- Advisory Bonsai signals and leanness are not blocking policy in this pilot.
- No hosted service or change to Bonsai's generic public interface.

Carried over from 1.x OW-WAR-0050 (docs/warrants/OW-WAR-0050); the upgrade commit removed it from the tree, and git log shows it.
