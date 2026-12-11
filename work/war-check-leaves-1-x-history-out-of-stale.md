+++
id = "OW-878E"
title = "war check leaves 1.x history out of stale references"
owns = ["crates/openwarrant-doc/src/refs.rs", "conformance/ci-local.sh"]

[done]
run = ["cargo test -p openwarrant-doc refs"]
+++
## Problem

After `war upgrade`, `war check` in this repository reports 4,075 stale
references in 278 files and exits 1. Almost all are in what the upgrade kept
as 1.x history, or in 1.x views: `docs/generated/CURRENT.md` (1,480),
`docs/generated/HISTORY.md` (1,166), `archive/legacy-20260914/` (758),
`docs/warrants/` (resolved Warrants and their `generated/`), `docs/tickets/`,
`docs/adr/generated/`. They point at a 1.x world that is gone, which is their
meaning (FORMAT-2.0 §15: every 1.0 document stays readable, with its 1.0
meaning). A real repository has the same shape in vendored docs and in a
changelog. So every upgraded repository fails `war check` on files nobody
should edit, and CI here runs `war check --no-refs` until this is fixed.

## Done means

- `war check` reads no reference in 1.x history or in a generated view, and
  says how many files it left out; a stale reference in a live doc still
  fails, with a planted case of each.
- CI here runs `war check` with references on (`.github/workflows/fast.yml`,
  `ci.yml`, `conformance/ci-local.sh`), and the remaining stale references in
  live docs are fixed or the files named as history.
