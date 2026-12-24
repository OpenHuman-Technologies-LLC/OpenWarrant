# OpenWarrant 1.0.0-alpha.21: the owner's list as the finish line, and no limit war picks

This unverified alpha changes what war optimises. Trials 6 and 7 of Argos 0.8 showed that war's token losses are in steps (cost is steps times accumulated context), which model and harness vendors keep automating. Its output losses come from broken invariants that nobody upstream holds: done reported rather than observed, the doer softening its own exam, and limits nobody chose. This release holds those invariants rather than tuning steps.

What is new for a user:

- **The acceptance ledger.** `[accept] from = "<path>#<heading>"` reads a numbered acceptance list (`AC-1`, `AC-2`, …) as the requirements, and war observes them on the integrated branch.
  - `war accept` lists what was observed. `war accept AC-3 --cmd "<cmd>"` adds a command check (`--file` names files it depends on), and `--agent "<text>"` adds an instruction a blind verifier carries out at release.
  - **Checks are living, under a ratchet.** Adding a check is free. Dropping one (`--drop N`), or keeping one whose named file changed (`--confirm N`), needs the blind verifier's PASS. With the verifier off, it is recorded and named as without review.
  - War runs the command checks on the integrated branch's head, in its own checkout. A run that reports no tests is UNKNOWN, not PASS.
  - `war new --release` writes a release document that is done only when every requirement is observed PASS on the tree being closed.
  - `war ls` shows the ledger's line.
- **The verifier is a setting.** `[verify] enabled = false` turns it off. Agent claims are then UNKNOWN with a line saying so, no plan review runs, and a `cmd` claim or a `run` command still decides. Verifier tokens are counted apart: the meter reads `(verifier Nk)`, and the closing event carries `ext.usage.verifier`. Either setting's cost is measured.
- **No time limit is a number war picked.** The `[run]` 3600 s, `[verify]` 600 s, 30-minute command and 60 s helper defaults are gone.
  - Unset, a command, a verifier or a run is never stopped.
  - A limit the user set stops it as before: UNKNOWN, with a reply naming the setting.
  - A change to `[run]`, `[verify]` or `[limits]` during a document's work is recorded on its closing event and named in the reply (`ext.config.changed`). It needs no signature and changes no result.
- **A finished command takes its leftovers with it.** When a command exits, war ends its process group and keeps what it had already printed. A backgrounded child holding the pipe can no longer hang `war done`.

Compatibility:
- **Format 2.0 is unchanged in its normative text.**
  - The ledger is one requirement document (§12.1) read in place, with its id derived from its source as an import's is (§13.1). Its record is that id's ordinary chain, with §8.2's event types and `ext.accept.<field>:` lines: no new ref and no new event type.
  - §4.8's rule is kept word for word; only its example now says the reference tool has no default.
  - New informative §11 rows cover `[accept]` and `[verify] enabled`, and §14 covers `war accept` and `war new --release`.
- A reader that does not know `[done.ext.accept]` sees it as UNKNOWN (§4.1).
- The interop schemas are unchanged.
- 1.x repositories keep working; `war accept` there answers `format.v1`.

Not in this release: run outcomes in the record, containment for `war run`, and an MCP `accept` tool.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
