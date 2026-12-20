# OpenWarrant 1.0.0-alpha.18: a document worked by a fresh session

This unverified alpha addresses the tool causes of war's loss on the strong tier of Argos 0.8 trial 4. War used 105.2M tokens against plain's 68.6M.
- One session did all the work, and every step re-read all of it: about 100K tokens a step at the start, 600K at the end.
- `war done` refused the gate document for files a merged lane had changed, and the agent recreated the gate document twice.

What is new for a user:

- **`war run <id>`** works one document in a fresh agent session, in its own worktree. It returns at once.
  - The run's own `war done` closes the document; your next war command says it ended and names its report.
  - It is configured by `[run] argv`/`timeout`. Without them, it uses the `[verify]` harness and model.
- **`war done` judges `owns` by lane.** Files that only another document's merged commits changed are that document's. A commit on this work's own line is its own, whatever it is named.
- **`war check`** no longer calls a path stale while an open document owns it.
- **A closing `war done`** ends with the `war ls` lines.
- **Refusals about held or closed work** name both the holding and the asking session.
- **The agent block** names `take --worktree` and `war run`, and says what `war done` compares.

Compatibility:
- Format 2.0 and the interop schemas are unchanged. `[run]` is tool behaviour (FORMAT-2.0 §11, informative). The take commit is recorded in an `ext.` field.
- 1.x repositories keep working.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
