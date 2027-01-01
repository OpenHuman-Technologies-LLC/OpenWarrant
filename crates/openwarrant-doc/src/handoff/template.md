{read}

The objective in one sentence, linking the scope (`docs/<scope>.md#<heading>`) instead of restating it.

Everything from here to `## 1.` is for the writer: replace it with the handoff. The implementer re-reads this whole file on every step, so every line costs it once per step. Write only what saves it work:

- **Read**: the exact regions the work touches (`path:120-180`) and the interfaces to use, so it reads those and nothing else.
- **Decisions**: choices that are costly to reverse, one line each, with the reason.
- **Traps**: what fails before any work (`war check --baseline` runs every check on this tree) and the paths already ruled out.

Ask for nothing the scope does not: no branches, worktrees, reports or re-runs, because the release tag runs every check. Give no numbered steps; the implementer decides how. Use one item when the work fits one session. When it will not, write one handoff per fresh session (`war new --handoff` again), each with its own checks and the interfaces it leaves for the next. Each `check:` runs with `sh -c` in the repository's root, and exit 0 passes. Use the scope's acceptance checks as it words them, the suite that must stay green, and at least one check that drives the built program the way a user would, where the behaviour shows only there.

## 1. The scope

check:
