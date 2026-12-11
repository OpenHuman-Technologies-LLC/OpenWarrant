+++
id = "OW-NF3H"
title = "cargo test passes on the 2.0 tree: 1.x tests read fixtures, not this repository"

[done]
run = ["cargo nextest run --locked --workspace"]
+++
## Problem

After `war upgrade`, `cargo nextest run --workspace` on this repository's
own tree fails 96 of 2,306 tests (2026-12-11). Every one is a 1.x test that
uses this repository as its fixture: it runs a 1.x verb at the workspace
root, copies `openwarrant.toml`, or reads a Warrant under `docs/warrants/`.
They pass on the 1.x view (`conformance/as-1x.py view`), which is where CI
and `conformance/ci-local.sh` run them, but a contributor who runs `cargo
test` in a checkout sees 96 failures that say nothing about their change.
The groups: `verification_subject_cli` (most), `eval_subject_cli`,
`json_envelope`, `mcp_stdio`, `overview`, `diff_target`, `sdk_cli`,
`alpha6_loop`, `authority_transition_cli`, `progress_viewer`,
`suggested_commands`, and `perform::tests` in the library.

## Done means

- Each of those tests builds what it needs: a scratch 1.x corpus
  (`war init` in a temporary directory, as the plants' `scratch_corpus`
  does), or a fixture under `conformance/fixtures/`, never this
  repository's root.
- `cargo nextest run --workspace` passes on the 2.0 tree, and the CI tests
  jobs drop their `as-1x.py view` step.
