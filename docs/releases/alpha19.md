# OpenWarrant 1.0.0-alpha.19: bounded review, nothing dropped unseen

This unverified alpha addresses the tool causes of war's loss on the cheap tier of Argos 0.8 trial 5. War used 707M tokens against plain's 157M, and failed 11 checks against plain's 5. A token audit traced the loss to loops that war drove or failed to bound:
- refusals that became drops;
- a follow-up review that found a new edge case every round;
- dropped work that no review ever read.

What is new for a user:

- **Changes outside `owns` are recorded, not refused.** `war done` closes, lists the paths, and records them in the closing event (`ext.limits.outside`). `limits.deny` still refuses.
- **The plan review reads dropped documents.** Each is named with the reason given for its drop. Dropping the last open document runs the review, as closing it does.
- **A failed plan review's follow-up is its findings.** Each finding, up to six, becomes a `--prove` claim, so the verifier judges those and nothing new.
- **The verifier judges only the claims.** Anything else it notices is a note, not a FAIL. Nothing that exists only after the close (its commit, a merge, a tag) is required.
- **`war take`** names the verifier of a judged document, what it is given and what it judges.
- **A closing `war done`** gives the session's context size beside `war run <id>`, read from opencode's or Claude Code's own record.
- **Outside any repository**, `war run`, `take`, `log`, `drop` and help are 2.0's.
- **`war new`** accepts `--prove` or `--review` without a `--done` command.

Compatibility:
- Format 2.0 changes in one place: §11.1 now records a change outside `owns` instead of refusing it (`ext.limits.outside`). The plan-review paragraph, which is informative, is updated. The interop schemas are unchanged.
- 1.x repositories keep working.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
