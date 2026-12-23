# OpenWarrant 1.0.0-alpha.20: one document per session, and waits that end

This unverified alpha addresses the tool causes of war's loss on the cheap tier of Argos 0.8 trial 6. War used 421M tokens against plain's 157M.

- **One long session.** One session did all the work: 1,009 steps, with its context growing to 624K, so every step re-read the whole plan.
- **Polling.** It asked `war done` 127 times, and `war run` was never used.
- **Lost or repeated verifier work.** Six of 15 verifier jobs gave no verdict, and repeated FAILs each went to a new verifier session.

Measured on the same run, a fresh session per document would have used about a fifth of the worker's tokens.

No bound in this release is a number the tool picked. Each comes from the document, the evidence, or a budget the user set.

What is new for a user:

- **`[run] fresh = true`** (off by default) gives each document its own agent session.
  - An agent's session works one document, never one it wrote. Its `war new` leaves the document open and names `war run`, and its `war take` is refused with the same lever.
  - It never binds a person's shell, and never applies without a runner.
- **`war run` waits for its run**, as long as the caller does (`--wait`).
  - Asking again joins a run that is still going.
  - When no work is taken in the caller's checkout, the run works there, so there is nothing to merge. `--wait 0` runs it side by side in its own worktree.
  - The reply says how the run ended, the document's state, and the run's last paragraph. A run that leaves its document open exits 1 (`run.open`).
- **`war done --wait <secs>`.** The verifying reply gives the time used, the limit, and the command that waits for the rest.
- **A stale verifier job is stopped.** A job judging a tree the worker has since changed is stopped when the next `war done` starts one, together with its verifier's processes and throwaway checkouts.
- **Reproducers.** A verifier's FAIL may carry a script that exits non-zero while the failure holds.
  - The worker is given it.
  - Before a verifier is asked again, `war done` runs it: if it still fails, the claim FAILs again with no verifier call.
  - A script never passes a claim.
- **Timeouts name their setting** as the user's budget: `[verify] timeout`, `[run] timeout`, or the document's own `timeout`.
- **The plan review's six-finding cap is gone.** A failed review's follow-up carries every finding the verifier gave.

Compatibility:
- Format 2.0 is unchanged in its normative text. §11's informative rows for `[run]`, `[verify]` and the plan review describe the new behaviour.
- A reproducer is kept as `ext.reproduce` lines of the verifier's `result` event.
- The interop schemas are unchanged.
- 1.x repositories keep working.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
