# OpenWarrant 1.0.0-alpha.10: Cheaper Context

This unverified alpha fixes what the first Argos pair round found. In that round, two opencode agents built the same release, one of them with `war`. The `war` agent used 25% more tokens and 51 more minutes, and it shipped a regression its done gate never tested. Nearly all of an agent's tokens are context it reads again on every call. So every byte `war` prints is paid for on each later turn, and every extra call pays for the whole context again. This release makes each `war` call save calls and print fewer bytes. A test now holds it to that.

What is new for a user:

- **`war` is tested against grep.** Plant 371 asks six everyday questions two ways, once with the shortest grep/cat/git path and once with `war`. It scores both on calls and on bytes carried in context. CI fails if `war` loses either score on any question:
  - what can I start;
  - who holds this ticket;
  - what must it pass before done;
  - which rule governs this path;
  - what changed since I started;
  - may I edit this file.

  Plant 370 also caps the bytes of each everyday command.
- **Pointers, not bodies.** `war start` lists the rules in force as `path:line — title`, plus the checks per item and the lane's paths. The agent reads those lines itself. `start --json` shrinks from 6.2 KB to 2.8 KB.
- **No repeats.** Within one agent session, a repeat `war start`, `war context` or `war status` prints `unchanged (<digest>)` for what that session already holds, and only what changed. `--full` reprints. With no session id, output is always full. After a harness compacts its context, the next call is full again (Claude Code `SessionStart` `compact`; opencode `session.compaction.ended`).
- **One line on governed files.** When the agent's own Read or Grep touches a governed file, a hook adds one line to the result. That line says which ADR amendments are in force, that the file is pinned by a resolved Warrant, that it lies outside the lane, or who holds a claim on it. It costs no extra call and about 5 ms. The Claude Code `PostToolUse` hook and the opencode plugin (`.opencode/plugins/war-annotate/`, installed by `war init` where opencode is configured) were both verified in live sessions.
- **The done gate is fast and targeted** (OW-ADR-0038, proposed):
  - ticking an item runs that item's own test;
  - closing the ticket runs `done_test` once;
  - a pass is cached by command and tree.

  `war done --dry-run` lists what would run, notes a cached pass, and names a lane refusal it would hit, all without writing anything.
- **ADR amendments are records** (OW-ADR-0039, proposed). `war context <ADR>` leads with the current rule and the amendments in force, and shows superseded text as stubs. `--history` gives everything. The new checks are `adr.amendment-status-inconsistent`, `adr.current-rule-stale` and `adr.oversize`. `war admin migrate adr-amendments` drafts the record lines.
- **Terse output:**
  - a long list is grouped by directory and capped at 10, with the full list written to a report file;
  - `war create` prints the id and one line;
  - a held ticket's refusal is one line;
  - `war init` writes only non-default config;
  - `war status --verbose` in a ticket-only repository falls from 3.3 KB to under 1 KB;
  - prime and the agents-md block carry a short lane recipe.
- **Done rides in the work's branch.** A ticket closed on a branch other than the default one
  stays out of `ready` elsewhere, and claims on it are refused, until the branch is gone. Within
  its lane it counts as done, so the lane's next item continues on top of that branch.
- **Tickets are seen everywhere.** `war check` reports ticket records the loader refused, `war plan frontier`
  lists the ready ones, `war admin doctor` names tickets still in the old `docs/tickets/` layout, and
  `war init` names the project from the git remote, then Cargo.toml or package.json, before the directory.
- **Claims:** an expired lease, or a claim whose worktree is gone, can be taken, and the taking is journalled. `war start` never succeeds silently on a ticket another agent holds. Usage is settled per worktree.
- **One build dir per checkout:** `{worktree}` in `[resources.env]`, with third-party dependencies seeded by hard link. This works with both of cargo's build-dir layouts, and an unrecognised layout seeds nothing.
- **Fewer passes:** the cleanup pass is opt-in (`[lanes] cleanup = true`), and when it is on it is one ticket.

Fixed since alpha.9:

- In a lane, an item closed on its unmerged branch no longer stalls the next item.
- A ticket under a repository profile that extends `ticket` is no longer refused.
- `war check` no longer reports a ticket fault twice.
- An amendment headed by a date is not read as amendment number 2026.

Compatibility:
- `war start --json` drops `result.markdown` and the packet's records list, and adds `result.pointers`. `oh.war/task-context/v1` makes those fields optional.
- `[resources.env]` accepts `{worktree}`.
- Claim and usage events move to the git common dir, out of tracked files.

This is an unverified alpha preview, not Stable 1.0. Legacy reconciliation, independent qualification, secure human acceptance and the adoption study remain incomplete. No deployment permission is granted.
