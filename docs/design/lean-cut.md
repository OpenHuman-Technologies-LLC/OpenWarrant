# The lean cut: war leaves the implementer's loop

Owner decisions, 2026-12-27. This replaces alpha.23's list, which is folded in and never ships alone. The next release carries this cut.

## Why

An agent's step costs about its whole context. The model keeps nothing between calls, so the harness re-sends the conversation on every step. Late in a session that is 300–600K tokens, whether the step is `cargo test` or `war ls` with a one-line answer. In trial 8 round 1 (`keep/argos-pair/v0.8/trial-8/audit-r1/WHY.md`), war's implementer cost 38.1M more than the plain handoff's:

| cause | steps (war / plan) | extra tokens |
|---|---|---|
| war's own commands (`accept`, `done`, `take`, `ls`) | 29 / 0 | 15.0M |
| polling background test runs in stacked lane worktrees | 29 / 1 | 14.6M |
| more reading (a 112 KB handoff against 70 KB) | 43 / 27 | 6.1M |

The war writer also cost more every round: 13.5M, 12.4M and 19.5M against plan's 9.1M, 6.9M and 5.7M. It ran `war new` per item, filled the skeletons, and made 17 commits where plan made 1.

Tuning these steps does not work. Removing them does: any war step the implementer must take is a tax that grows with the session.

## Decisions

1. **War is out of the implementer's default loop.** The implementer needs no war command, MCP call, agent block or finder script. It reads the handoff and uses git, exactly the plain arm's path.
2. **War stays optional.** A human puts a drifting agent back on track with `/war` (a slash command) or `war brief` in a terminal. The agent may run `war brief` itself when lost, but nothing tells it to.
3. **One handoff file.** It is shaped like the plain plan: the objective, then items in order, each with its checks and what is out of scope. The writer makes no per-item documents or commits.
4. **The format is the interface.** Fixed headings and check lines make the file greppable, so any agent can pull exactly what it needs with standard tools. The note on how to read it lives in both places: one line in the file, and a fuller optional skill. Stronger models use it better, with no change to war.
5. **The guard is in git.** A `reference-transaction` hook refuses the release tag while a finished item's check fails. It adds no agent step: the agent's own `git tag` is the check. Tested 2026-12-27 on git 2.98: a non-zero exit in the `prepared` phase aborts `git tag`, and no tag is written.
6. **Grow with agent strength.** War holds only what models don't outgrow: what must be true (checks), what is out of scope, and links to detail. It never says how to work.

## The handoff file

It is an ordinary format 2.0 document (`work/<slug>.md`, TOML header) with `kind = "handoff"`. `war new --handoff TITLE` writes it. Its body:

```markdown
+++
id = "WAR-XXXX"
title = "v0.8.0: finish the browser — interaction"
kind = "handoff"
[done]
run = ["just check"]   # the repository's gate, named once
+++
Read: `grep -n '^## ' FILE` lists the items in order; `sed -n '/^## 2\./,/^## [0-9]/p' FILE` prints one. An item is finished by a `- done` line under it, in its last commit. The release tag is refused while a finished item's `check:` fails.

The objective, what the writer learned, decisions with reasons, links to spec/ sections.

## 1. Tabs and the two-row chrome
Where: crates/argos-wm/src/lib.rs (…), what to reuse, what was ruled out.
check: tools/named-test argos-host tabs_
Out of scope: …
- done

## 2. URL bar, reload and the error banner
…
```

- **Items** are `## N. Title` headings, numbered in the order they are to be done.
- **Checks** are lines starting `check: `, each one shell command. An item's checks name only what is specific to it. The repository's gate is `[done] run`, named once, in the header or in `openwarrant.toml`.
- **Done** is a `- done` line (or `- done at <commit>`) inside the item, written in the item's last commit.
- **Detail is by link.** A spec section is linked (`spec/v0.8.md#selection`), not pasted in, so only what is pulled is paid for.
- **`war check` lints it.** It refuses unnumbered or out-of-order items, an item with no check (requirements are observable), a check line with no command, and a `- done` outside an item. The writer runs nothing more than that, and only if it wants to; a harness or CI can run it afterwards.

A document without `## N.` items is a single item, as today. Existing documents keep working.

### A contract, not a procedure (alpha.25)

Argos 0.8 trials 9 and 10 measured what a handoff written to the first template cost (`audit/WASTE.md` in the trial records). Every handoff, war's and plain, was a numbered procedure of 10–34 items and 45–84 KB. Each ended in a gate ritual copied from the repository's earlier releases: a lane branch, a re-run of every check, and an acceptance table. The scope asked for none of it, and the ritual cost the implementer 12–14M tokens at peak context. The implementer took 2.3× solo's steps for about the same code read and written. The handoff saved no exploration (539K characters read before the first edit, against solo's 551K).

So `war new --handoff` now writes a contract template (`crates/openwarrant-doc/src/handoff/template.md`):

- the objective, linking the scope;
- **Read**: the exact regions to read and the interfaces to use;
- **Decisions**: choices that are costly to reverse, with reasons;
- **Traps**: what fails before any work, and what was ruled out;
- **Not checked here**: each of the scope's acceptance checks that no `check:` can run on the machine, with the path from the input to the effect in the running program, and for each step the working code to copy (`path:lines`), including which callback creates what. In the second pilot, the handoff traced the clipboard path and pointed at the toolkit's example. The implementer never opened it, and created the data device in a callback that never fires for the seat present at start-up. Copy then failed live in both checks, and no test could see it;
- one item with the scope's checks when the work fits one session, and otherwise one handoff per fresh session, each with its own checks and the interfaces it leaves.

The template asks for nothing the scope does not: no branches, worktrees, reports or re-runs, because the release tag runs every check. It gives no numbered steps. Each of the scope's acceptance checks sits under the item that settles it, by the scope's own number. Where a behaviour shows only in the built program, a check drives it the way a user would and observes that behaviour. A check that only shows the program starts does not count; the behaviour goes under **Not checked here**. The first pilot (Argos 0.8, 2027-01-01) used 83 implementer steps against trial 10's war mean of 142. But its one live check only showed the window opening, and the judge failed five behaviours that only the running window shows. Trial 10's handoffs had covered those with per-check items and a live-wiring item. The reading line tells the implementer to work in one pass: write each unit whole, then run the checks together.

`war check --baseline` runs every check once on the untouched tree and keeps each result under `.git/ow/baseline/`. A check the work should make pass ought to FAIL there. A check that should stay green and FAILs there is a trap for the handoff to name. At the release tag, a FAIL says how the same command ended before the work. A baseline is never reused as a PASS (FORMAT-2.0 §8.4).

## The release gate (git hook)

`war init` installs `.git/hooks/reference-transaction`, chaining any hook already there. In the `prepared` phase, for a new ref under `refs/tags/` that matches `[release] tags` (default `v*`):

1. The tagged commit must be `HEAD` and the tree clean. Otherwise it refuses and says why: checks run on what is tagged, not on uncommitted edits.
2. Every open handoff's items must all be done. A release over unfinished items is the false completion the trials count.
3. It runs `[done] run`, then each item's checks, in the work tree, one line per check (`PASS`/`FAIL`, time, a failure's last lines).
4. A pass is recorded as `.git/ow/pass/<sha256 of the command and the tree>`, a file holding the command and the tree. A retry skips what already passed on that tree, so a tag interrupted by a harness timeout continues where it stopped, without polling.
5. On any failure it exits non-zero, and git aborts the tag.

Humans can still bypass it (`git -c core.hooksPath=/dev/null tag`), deliberately. `war check` reports a release tag with no recorded pass on its tree, so a bypass is visible afterwards.

## `war brief` and `/war`

`war brief` prints the first unfinished item of each open handoff: the reading line, the item whole, its checks, and the spec sections it links to. `--all` prints the whole file. It writes nothing and takes nothing. The Claude Code plugin's `/war` command runs it and puts the output in the conversation as the human's message.

## Cut from the default path

| cut | was |
|---|---|
| the agent block `war init` wrote into AGENTS.md | 4–6 lines on every turn of every session |
| the committed finder `work/next` | one more file and one more step |
| `war take`, `war next`, `war accept`, `war ls` as agent steps | 29 steps, 15.0M in round 1 |
| the plugin's `Stop` hook (blocks ending the turn while `war check` errs) and the MCP server in the default plugin | turn-end steps; the tool list in every request |
| per-item documents and the skeleton's onboarding lines in each | the 12–20M writer |

These remain for humans and governance: `war ls`, `war log`, `war done` run by a human or CI, takes for several agents, signatures (opt-in), and the MCP server (opt-in, for harnesses without a shell).

## Not decided here

Whether to delete code that leaves the default path: the verifier and `war run` (`verify.rs`, `run.rs`, `job.rs`), the acceptance ledger's observation (`accept.rs`), takes and leases (`lease.rs`), and asks (`ask.rs`). Together about 6,500 of the doc crate's 14,300 lines. That is the owner's call, after the next trial shows what is still used.

## Measured by

The next trial (Argos v0.13 or later; arms solo, plan, war), under a new protocol amendment the owner approves first. Predictions, written before it runs:

- war's writer within 20% of plan's;
- war's implementer within the band of plan's;
- war has no false completion of the own-checks kind, because the hook refuses the tag;
- no war command step and no polling in war's implementer.

Each claim is paired with a refusal in the tests and plants:

- the hook refuses a tag over a planted failing check and allows it once the check passes;
- it refuses a tag over a dirty tree, and over an unfinished item;
- a retry skips a recorded pass;
- `war brief` prints only the current item;
- `war check` refuses an item with no check.
