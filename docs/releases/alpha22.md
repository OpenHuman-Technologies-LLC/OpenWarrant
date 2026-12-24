# OpenWarrant 1.0.0-alpha.22: one file is the handoff, and anyone can read it

This unverified alpha makes the work document the handoff (owner decisions, 2026-12-24). A strong model writes it once and a cheaper one implements from it, with or without war installed. Trial 8 of Argos 0.8 measures whether that beats a plain handoff.

What is new for a user:

- **The arrival read.** `war next` prints, from the files each time, what an agent needs on arrival and nothing older:
  - the objectives;
  - a one-line index of `spec/`;
  - the open work;
  - and last, the item to work on, whole, with the `spec/` sections it links to.
  - Of `## Progress` it shows the newest entry and how many came before. `[next] full = true` prints the whole spec instead of the index.
- **`work/next`, no install needed.** `war init` commits a POSIX script (sh, git, awk) that prints the same view.
  - It says plainly that it cannot see who has taken what.
  - Where war is missing, at a terminal it offers to install it, pinned to this release's `install.sh` checksum; otherwise it prints the install line.
  - `war next` and `war take` run the same script, so the views never disagree. A `war take` right after `war next` says so in one line instead of printing the document again.
  - `war init` adds a `next` recipe to an existing justfile.
- **`war new` writes a skeleton.** Two onboarding lines, then `## Where`, `## Done when`, `## Out of scope` and `## Progress`. It is a template, never a gate: the duplicate check leaves its words out, and every view leaves its empty sections out. `--objective` writes `kind = "objective"`, which is listed first and never offered as the next item.
- **Finishing without war.** A document never taken whose newest `## Progress` entry claims done (`- done at <commit>`) is closed by `war done <id>`.
  - war checks the claim from the commit that added the file, and git names who claimed it (`ext.claim.by`, `ext.claim.commit`).
  - An uncommitted claim, or one naming a commit outside this history, is refused by name.
- **One order everywhere.** `war ls` and `work/next` list work by the commit that added each file, so they offer the same item.
- **Several acceptance ledgers.** `[[accept]]` entries are ledgers in their own right, one per spec area, each with its own list, prefix and chain.
  - `war accept <PREFIX>-<n>` acts on the ledger the id names.
  - `[done.ext.accept]` holds only when every requirement of every ledger is observed PASS.
- **Skills are optional.** The core plugin ships none. The separate `openwarrant-skills` plugin vendors Matt Pocock's grilling, grill-me and code-review byte for byte, and adds the user-only wrappers `/war-grill` and `/war-review`. The `war` skill is gone: the document onboards itself.

Compatibility:
- **Format 2.0 is unchanged in its normative text.**
  - `kind = "objective"` is a view label (§3.3).
  - A claim's close is an ordinary `done` event with `ext.claim.<field>:` lines (§8.2).
  - `[next]` and the extended `[accept]` are informative §11 rows, and §14 covers `war next` and `war new --objective`.
- The interop schemas are unchanged.
- 1.x repositories keep working.

Not in this release: an MCP `next` tool, and reading progress from anywhere but `## Progress`.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
