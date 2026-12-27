---
name: war-handoff
description: How an OpenWarrant handoff file is laid out, for writing one or for pulling only what you need from one. Use when writing a handoff for another agent, or when working from a work/*.md file with kind = "handoff".
---

A handoff is one file, `work/<slug>.md`, that a writer leaves for an implementer.

**Layout**

- A TOML header between `+++` lines: `kind = "handoff"`, and optionally `[done] run`, the repository's whole gate (fmt, lint, all tests), named once.
- The body: one reading line, then the objective and what the writer learned (where things are, what to reuse, what was ruled out, decisions with reasons), then the items in the order they are done: `## 1. Title`, `## 2. Title`, …
- Each item has `Where:`, one or more `check: <command>` lines, and `Out of scope:`. A check is a shell command that passes when the item is right. It names only what is specific to the item: the gate lives in `[done] run`.
- Detail lives in `spec/<area>.md` and is linked as `spec/<area>.md#<heading>`, not pasted in.
- An item is finished by a `- done` line under it, written in the item's last commit.
- Making a release tag runs `[done] run` and every item's checks on the tagged tree, through git's `reference-transaction` hook. The tag is refused while a check fails or an item has no `- done`. A check that passed is not run again on the same tree.

**Reading only what you need**

- `grep -n '^## ' FILE`: the items, with line numbers.
- `sed -n '/^## 3\./,/^## [0-9]/p' FILE`: item 3.
- `grep -n '^check:' FILE`: every check.
- `war brief`, where war is installed: the current item, the gate, and the spec sections the item links.

**Writing one**

- `war new --handoff "<title>"` writes the template; a hand-made file in the same shape is the same thing. It is one file, committed once.
- `war check` refuses an item with no check or an empty one, and items numbered out of order.
