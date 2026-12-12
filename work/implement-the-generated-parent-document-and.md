+++
id = "OW-1F86"
title = "Implement the generated parent document and drift checking"
[done]
[[done.prove]]
claim = "both projections render from one Basis; scope: the five Warrants in `docs/warrants/`, `full_warrant` and"
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "recompilation on an unchanged tree changes nothing; scope: two consecutive `war compile` runs over an unmodified working tree."
cmd = "./target/debug/war check --generated"
[[done.prove]]
claim = "planted drift is REFUSED; scope: a single-byte mutation of a committed generated parent."
cmd = "./target/debug/war check --generated"
+++
## Problem

A Warrant that exists only as canonical JSON is unreadable by the person who has
to authorize it. The SAS's answer is a generated Markdown parent — one complete
human document projected from the same Basis (§15.2).

The danger in that answer is the reason this Warrant exists separately: a
generated document committed to Git looks exactly like an authored one. Someone
will edit it. Without a drift check, that edit becomes an invisible fork between
what the document says and what the Warrant means, and the document is the thing
people read.

## Desired Outcome

`war compile` produces the human parent and `WAR.json` from one Basis. Every
generated file carries the §17.1 header. `war check --generated` fails when a
committed view differs from a fresh compilation, and that failure has been
observed.

## Scope

The full-Warrant Markdown projection of §103, `WAR.json`, the generated header,
`war compile`, and drift detection.

## Non-goals

- No Work Order or Assurance Case projections yet. §17.5 lists nine views;
  this Warrant delivers `full_warrant` and `canonical_json`.
- No source maps, so no editor integration that maps a parent edit back to its
  atom (§17.4). The minimal v1 CLI is explicitly permitted to simply refuse
  direct parent edits, and it does.

## SAS and Roadmap Traceability

- `WAR-SAS-RQ-012` — generated atoms and parents are not directly editable.
  Complete: the drift check is what makes this enforceable rather than advisory.
- `WAR-SAS-RQ-014` — full WAR Markdown and canonical JSON compile from one
  Basis. Complete, jointly with OW-WAR-0003.
- `WAR-SAS-RQ-075` — generated views are drift-checked. Complete.

Carried over from 1.x OW-WAR-0004 (docs/warrants/OW-WAR-0004); the upgrade commit removed it from the tree, and git log shows it.
