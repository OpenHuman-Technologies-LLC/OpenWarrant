# OpenWarrant 1.0.0-alpha.25: a handoff that is a contract

This unverified alpha changes what `war new --handoff` asks a writer for. It comes from a token audit of Argos 0.8 trials 9 and 10 (alpha.23 and alpha.24), and from three pilots on trial 10's frozen source. In each, an Opus 5.5 writer wrote the handoff once and DeepSeek V4.1 Flash implemented it.

- **Trial 10 was a tie in both pairs.** Plain cost 67.1M tokens, war 51.0M, and solo (no handoff) 27.2M. Every arm failed the same hold-out, so no arm could win on false completions.
- **The gap was steps, not content.** War's implementer took 126–164 steps against solo's 70–113.
  - Every handoff, war's and plain, was a 10–34-item procedure. Each ended in a gate ritual copied from the repository's earlier releases, which cost 12–14M at peak context.
  - The handoffs saved no exploration.

What changes for a user:

- **`war new --handoff` writes a contract template.**
  - The objective, linking the scope.
  - **Read**: the exact regions to read and the interfaces to use.
  - **Decisions**: choices that are costly to reverse, with reasons.
  - **Traps**: what fails before any work, and what was ruled out.
  - **Not checked here**: each acceptance check no `check:` can run on the machine (a live window, real input, a portal). For each, the path from the input to the effect in the running program, and the working code to copy at each step (`path:lines`, including which callback creates what).
  - Each of the scope's acceptance checks sits under the item that settles it, by the scope's own number.
  - It asks for nothing the scope does not: no branches, worktrees, reports or re-runs, because the release tag runs every check. It gives no numbered steps. A check that only shows the program starts does not count as a live check.
- **The reading line** asks the implementer to read only the line ranges the handoff names, and each Not checked here reference before writing that path. It then writes each unit whole and runs the checks together.
- **`war check --baseline`** runs every check of the open handoffs once on the untouched tree and keeps each result under `.git/ow/baseline/`.
  - At the release tag, a FAIL says how the same command ended before the work: "it also failed before any work", or "it PASSed before the work".
  - A baseline is never reused as a PASS.
- **`war new --handoff` says it committed the template, and where.**
- **An open handoff may name files its work will create.** `war check` no longer calls them stale.

What the pilots measured (one run each, not a scored trial):

| | pilot 1 | pilot 2 | pilot 3 (this release) | trial 10 war, mean | trial 10 solo, mean |
|---|---|---|---|---|---|
| total tokens | 28.4M | 34.9M | 37.3M | 51.0M | 27.2M |
| implementer steps | 83 | 91 | 113 | 142 | 91 |
| scope checks failed | 5 | 2 | 0 | 0.33 | 0.67 |

- Live-only failures went 5, 2, 0 as the template learned to carry the code to copy for what no check reaches.
- **Not solved: tokens against no handoff.** The implementer costs about 29M whatever the handoff says, so a handoff arm costs solo's implementer plus the writer.

Compatibility:
- **Format 2.0:** unchanged. The template is a handoff body like any other.
- **`.git/ow/baseline/`:** new local state beside `.git/ow/pass/` and `.git/ow/fail/`, never committed.

Evidence: `keep/argos-pair/v0.8/trial-10/VERDICT.md`, `PILOT-a25.md` and `operator-log.md`; the waste audit in `keep/argos-pair/v0.8/audit/WASTE.md`.
