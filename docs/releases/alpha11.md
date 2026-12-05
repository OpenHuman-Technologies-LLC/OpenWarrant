# OpenWarrant 1.0.0-alpha.11: Cache First

This unverified alpha prepares the Argos rematch. In an agent session, nearly every token is context read again on each call, and cached context costs about a tenth of fresh input. So `war` must keep the prompt prefix byte-stable, and it must save calls. Alpha.11 measured where round 1's war arm lost cache hits and calls, and fixes each cause.

What is new for a user:

- **One plan, one call.** OW-ADR-0040, proposed, defines a standard plan format for agents:
  - one Format 1.0 document per release, `docs/plans/<name>.md`;
  - lane records give each lane's paths, dependencies and items;
  - check records give each test and the items it evaluates.

  `war plan lane apply <plan>` makes every lane and ticket, with each check as its item's test, in one call. Planning round 1's release this way takes 1 call instead of 28. `war check` refuses:
  - a check with no test;
  - an item no check evaluates;
  - overlapping lanes;
  - dangling ids.
- **A stable prefix:**
  - `war go` rewrites `settings.local.json` only when its bytes change;
  - the MCP tool descriptions are shorter;
  - prime's stable part carries no state.

  Plant 377 holds the prefix to the same bytes across runs.
- **Byte-stable output.** The same corpus state prints the same bytes, whatever the clock or temp dir:
  - claim ages and times left are bucketed (`<15m`, `2h`);
  - a live lease's end time is no longer listed.

  Plant 380 runs every everyday command with the clock moved and requires identical bytes.
- **A long done test runs in the background.** `war done` waits for `done_test` at most 90 s, then answers in one line and keeps the run going in the build slot. The next `war done` reports the result. Meanwhile the run renews its own claim's lease. A lost run is UNKNOWN, never a pass.
- **Dry runs that are read-only.** `war done --dry-run` evaluates enforce rules without writing, and live enforcement skips `--dry-run` calls.
- **Closing a ticket runs its own checks.** A ticket-level check that evaluates the ticket itself was skipped at close. Now a failing or UNKNOWN one refuses (#500).
- **`war init`:**
  - writes only `schema` and `[project]`;
  - finds opencode configured at user level, on PATH or in the environment, and installs the annotate plugin;
  - `--dry-run` lists every file it would write, with the config text, and writes nothing.
- **Built-in vibe by default.** A repository with no `[preset]` uses the built-in vibe preset, old ones included: `war done` claims for you. `war admin preset team` restores the strict rules. `war perform` refuses until `[perform] allow_unmetered = true`.
- **FORMAT-1.0 revision 5** (OW-ADR-0041, accepted 2026-12-04): claims are coordination outside the record. Claim events live in the local event store, and only the close is journalled. Readers still accept claim events in existing journals.

Compatibility:
- A repository that relied on the team preset without a `[preset]` table must now run `war admin preset team`.
- `view prime --json` and the ticket rows drop `lease_until` while a lease is live; `--verbose` keeps it.
- `[tickets] done_test_background` (default 90, `0` off) is new.

This is an unverified alpha preview, not Stable 1.0. OW-ADR-0038, 0039 and 0040 remain proposed until the Argos rematch. Legacy reconciliation, independent qualification, secure human acceptance and the adoption study remain incomplete. No deployment permission is granted.
