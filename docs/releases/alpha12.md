# OpenWarrant 1.0.0-alpha.12: One Document

This unverified alpha replaces OpenWarrant's document types with one document standard, Format 2.0 (OW-ADR-0042, accepted 2026-12-05). There are no Warrants, Tickets or Orders. There is one kind of work document, `work/<slug>.md`. Its TOML header says what finishing takes: from nothing, through an agent's test command, up to a human signature. Git is the only record.

What is new for a user:

- **One document, strict only where asked.** A header declares its own completion conditions:
  - `run` commands;
  - `[[done.prove]]` claims, proven by a command or judged by an agent;
  - `[done.review]`;
  - `[[done.bench]]` metric checks;
  - `ci`;
  - `sign`;
  - `pin` for delivered paths.

  Each condition is PASS, FAIL or UNKNOWN, and UNKNOWN never counts as either. State is derived, never stored.
- **Git is the record.** Each open document has one ref, `refs/ow/<id>`, a chain with one commit per event. On done or drop the chain folds into `refs/ow/archive`. There are no journals, event files, ledger or committed views. `war log` searches the record, and plain git can read it.
- **As fast as git.** A handful of verbs:
  - `war new`, `take`, `done`, `drop`, `ls`, `log` and `check`;
  - `war upgrade`, which brings any 1.x repository to Format 2.0 in one commit, asking nobody anything.

  Leases belong to the live harness session that took the work, on this machine.
- **A blind verifier.** `war done` runs your configured headless agent (`[verify] argv`) on a blind packet in a throwaway worktree, once per call. It records the verdict, and a PASS is reused for an unchanged tree.
- **Questions go to one orchestrator.** Worker sessions' native questions in Claude Code, opencode, Codex, Gemini and Antigravity are routed to one orchestrator session (`war questions`, `war answer`). The owner answers them, or the orchestrator does, as configured.
- **A lean surface.** What a model sees on every turn is capped and tested:
  - `war mcp` serves two tools in 842 bytes;
  - the agent block is 310 bytes;
  - there's no forced polling;
  - a usage meter shows each session's real tokens and cost.
- **`war sign`: one confirmation per sitting.** Everything waiting on a signer is shown on one screen and signed in one commit by the signer's own SSH agent. The tool never touches a private key, and MCP has no signing tool.
- **Other tools can read it.** Pinned JSON Schemas cover the header and each verb's `--json` report. `docs/format/INTEROP.md` explains how to read OpenWarrant from outside. A plant refuses any change that breaks a reader unless the interop version is bumped.
- **A docs module.** `war docs` keeps marked blocks in markdown in step with:
  - command output;
  - extracted declarations (Rust, Python, TypeScript, Go);
  - sections of other files.

  `war docs --check` fails on a stale block. With `[docs]` set, `war check` also reports code references that no longer exist.
- **Importers.** Beads, OpenSpec and Spec Kit work can be read in place (`[[import]]`), or converted once with `war upgrade --from`.

Compatibility:
- 1.x repositories keep working until you run `war upgrade`. The 1.x commands still run in a 1.x repository.
- `war upgrade --dry-run` shows everything it would change.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
