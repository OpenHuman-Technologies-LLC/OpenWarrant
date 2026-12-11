+++
id = "OW-2HXS"
title = "Implement `war diff`: semantic difference between revisions"
[done]
[[done.prove]]
claim = "diff is semantic, not textual; scope: two revisions differing only in rendering."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "digest movement is attributed; scope: a revision whose contract digest moved."
cmd = "./target/debug/war check --generated"
+++
## Problem

There is no way to see what changed between two contract revisions except reading both. A textual diff of a generated parent shows rendering churn alongside meaning; §71.10 asks for a SEMANTIC difference, over the IR rather than the Markdown.

## Desired Outcome

`war diff` reports what changed semantically between two revisions or two Bases — which obligations moved, which atoms changed, whether the contract digest moved and why.

## Scope

`war diff --from contract:N --to contract:M` over the IR, and semantic diff for agent proposals (§74.2).

## Non-goals

- No merge, no conflict resolution. Diff reports; it does not reconcile.

## SAS and Roadmap Traceability

No §106 requirement maps here directly; enabling work named in the Production Roadmap.

Carried over from 1.x OW-WAR-0037 (docs/warrants/OW-WAR-0037); the upgrade commit removed it from the tree, and git log shows it.
