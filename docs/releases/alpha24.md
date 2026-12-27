# OpenWarrant 1.0.0-alpha.24: one done vocabulary, and the verifier opt-in

This unverified alpha fixes what Argos 0.8 trial 9 measured on alpha.23 (the lean cut). In that trial, an Opus 5.5 writer wrote each handoff once and DeepSeek V4.1 Flash implemented it, over 3 rounds.
- **The result was a tie, not a win.** The war handoff used 66.2M tokens against the plain handoff's 68.7M, with failed checks within one per run and 3 false completions each.
- **War's own spread from round to round (44M to 97M) set a 79% band.** Most of the top of that range came from two detours that war itself caused, both in round 3.

What changes for a user:

- **`war --help` names a handoff's done line.**
  - `war done`'s summary said "every item whose last `## Progress` line says done", which is a ticket's form.
  - The writer copied it into the handoff, and the implementer followed it. The `## Progress` heading ended item 1, so its `- done` counted for nothing.
  - The implementer then spent 36 steps, 10.4M tokens, reading the war binary to find the rule.
  - The help now names the handoff's `- done` line first.
- **A `## Progress` under a handoff's item stays in the item,** so a `- done` written under it counts. Every other `## ` heading still ends an item.
- **A link written from the root says so.**
  - A markdown link is read from its document's directory, so `[s](docs/s.md)` in `work/` means `work/docs/s.md`.
  - When that path exists from the root, `war check` now says so and how to write it: in a code span, or relative to the document.
  - The writer that met the bare "no such file" spent about a third of its run probing the checker.
- **A pass after a FAIL on the same tree says so.**
  - The release hook keeps a FAIL by command and tree under `.git/ow/fail/`.
  - A later PASS of that command on that tree prints `(FAILed on this tree before)`, and its pass file records it.
  - The tag is still made, since judging a flaky check is not the hook's job.
- **The blind verifier is opt-in.**
  - Plain `war init` and `war upgrade` no longer write a `[verify]` table when a harness CLI is on PATH. The default verifier is an agent that runs commands unprompted.
  - `war init --verify` writes it. With no harness on PATH, it refuses with `init.no-harness` and writes nothing.

Compatibility:
- **Format 2.0:** unchanged; a handoff's items read as before.
- **Existing repositories:** `war upgrade` from 1.x writes no `[verify]`; add one with `war init --verify`.
- **`.git/ow/fail/`:** new local state beside `.git/ow/pass/`, never committed.

Evidence: `keep/argos-pair/v0.8/trial-9/VERDICT.md` and `operator-log.md`, with the token audits in `trial-9/audit-r1..r3/`.
