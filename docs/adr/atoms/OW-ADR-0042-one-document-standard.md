---
schema: oh.war/atom/v1
adr_uuid: 01a24583-a9e1-76a5-af81-beca3ee1e90f
local_alias: OW-ADR-0042
role: adr
jurisdiction: bound
order: 30
classification: internal
status: accepted
---

# ADR OW-0042: One document standard: strictness in the header, git as the record (Format 2.0)

## Status

Accepted 2026-12-05 by the repository owner, as editor and decider, as written. The editor waived the 7-day review of `docs/format/GOVERNANCE.md`. Format 2.0's text stays a draft (`2.0.0-draft.1`) until a conforming reader exists and the conformance cases run; corrections until then are revisions in place, as with FORMAT-1.0.

The owner decided the direction in a design discussion on 2026-12-05 (issues #513, #515; tracker #514). A performer drafted this text and `docs/format/FORMAT-2.0.md`. Acceptance is the editor's act under `docs/format/GOVERNANCE.md`. This is a **major** version: `format = "openwarrant/2"`, and every 1.0 document stays readable forever.

## Context

OpenWarrant exists to make agent work consistent, good, cheap and fast. Measured on real work, the 1.0 era did the opposite in the default path:

- **Process interrupted work.** On BLUT, an agent on a 2026-09 setup kept asking the owner to sign and kept naming roles, so the owner dropped OpenWarrant there (2026-12-05). Three more repositories carry the alpha.7 block and `[roles]`.
- **Context cost.** In the Argos round 1 the war arm spent 25% more tokens than plain and took 282 calls against 209. Causes included a 63-line, 3.8 KB agent block read on every call, 35 KB of help reading, and a 57 KB refusal.
- **Stored state drifted.** Stale leases, a lane stalled on an unmerged branch, claim events in tracked journals, a ticket check that never ran at close (#500), and byte-unstable output (#493). Each needed its own fix.
- **Too much surface.** Three levels (Ticket, Warrant, Order), presets and roles; 12 top-level and 40 admin commands; 291 JSON report kinds; 8 skills; 28 environment variables; 33 state directories; four histories at once (tracked journals, a local event store, a ledger and committed generated views, with merge drivers to hold them together).
- **Duplicate work was not prevented.** Claims stopped two agents taking one ticket, but nothing stopped two tickets for the same feature.
- **Old installs never improved.** A repository kept the instructions it was set up with.

The owner's bar is git: `add`, `commit`, `push`. That is simple, fast, and done by agents all the time.

## Decision

Adopt **OpenWarrant Format 2.0** (`docs/format/FORMAT-2.0.md`):

1. **One document.** Each unit of work is `work/<slug>.md`: a TOML header and a markdown body. There are no document types, levels, presets or roles. `kind` is only a label.
2. **Strictness is data in the header.** `[start]` and `[done]` list conditions:
   - `run` (commands);
   - `prove` (bounded claims, proven by a command or judged by an agent other than the performer);
   - `review` (blind agent or human);
   - `bench` (metric targets);
   - `ci` (named checks, with local stand-ins);
   - `sign` (a listed signer);
   - `pin` (protected deliverables).

   A document that asks for no signature never involves a human. UNKNOWN never satisfies a condition.
3. **State is derived, never written.** The states (open, blocked, taken, waiting, done, dropped, superseded) are computed from the tree, the record and live sessions.
4. **Duplicates are refused at creation:**
   - an identical id or slug, or overlapping `owns`, is always refused;
   - similar intent is refused by a documented deterministic measure, unless `distinct = "<why>"` overrides it.
5. **Git is the only record.**
   - Each open document has one ref, `refs/ow/<id>`, a chain of event commits appended by compare-and-swap.
   - Events bind to tree hashes, so squash and rebase do not break them.
   - On close, the chain folds into `refs/ow/archive`, so refs stay at open documents plus one.
   - Nothing is in the working tree. Journals, the event store, the ledger and committed views are retired.
6. **Signatures:**
   - signers are SSH public keys in `[signers]`;
   - the owner signs with their own key behind the agent's confirmation dialog, one batch per sitting;
   - `[start]` signs the document's bytes, and `[done]` signs the finished tree;
   - account signals (PR approvals, comments) never count, because agents here act with the owner's GitHub account;
   - the tool never handles private keys.
7. **Coordination stays outside the record.**
   - **Leases:** a lease is tied to the live harness session (harness, session id, PID and start time, or the harness's session API where tools run under a shared daemon). It is local to one machine and dies with the session.
   - **Questions:** workers' questions go to one orchestrator queue. Workers raise them through the harness's own question tool where it can be captured, and through `war_ask` everywhere. Whether the owner or the orchestrator agent answers is a config choice; taking the recommended option after a timeout is opt-in. Answers that change the work are written into the document.
8. **Modules:**
   - **requirements:** reified requirement documents, `satisfies`, coverage;
   - **docs** (below);
   - **resources:** one build cache per repository, slots, worktree cleanup;
   - **usage:** per-document totals and budgets.

   Core never depends on a module.
9. **Docs model: one source of truth per fact, not atoms and masters.** Facts from code are extracted from code:
   - command output into marker blocks;
   - language-aware extraction for Rust, Python, TypeScript and Go.

   Facts from the record are views that CI renders and that are never committed. Judgement is hand-written prose in one place, kept honest by these checks:
   - stale-reference checking, on by default in `war check`;
   - executable examples;
   - checked includes.

   Combined manuals and sites are build outputs only.
10. **Interop.** Extensions go under `[ext.<name>]`, `[done.ext.<name>]` and `ext.<name>.<field>:` event lines. Readers keep what they don't know. There is a JSON Schema for the header, a grammar for events, and pass/refuse conformance cases.
11. **Migration.** `war upgrade [--dry-run]` maps any 1.0-era repository onto 2.0 and migrates nothing in place.

## Options considered

1. **Keep 1.0 and make the defaults lighter.** That is what alpha.10 and alpha.11 did. It removed costs one at a time, but every level, store and command stayed for agents to meet, and old repositories stayed on old defaults. Rejected: the surface itself was the cost.
2. **A bare work file with three fields** (`owns`, `done-when`, `after`). It was the first draft on 2026-12-05. Rejected because it lost bounded claims, independent review, authorization before start, pins, metrics, lifecycle, stable ids, requirements, local operation, metering and interop. The owner wanted all of them back as optional keys.
3. **The record as files in the document** (an in-document journal). It survives squash merges, but it brings back merge conflicts and puts history in agents' context. Rejected for git refs bound to tree hashes.
4. **One ref per event.** Clean, but the ref count grows with history and every fetch lists them all. Rejected for one chain per open document plus an archive.
5. **GitHub approval as the signature.** It needs no setup, but agents act with the owner's account here, and an author cannot approve their own PR. Rejected for SSH keys behind a confirmation dialog.
6. **Time-based leases with heartbeats** (the 1.0 claim model). Rejected: a lease bound to the session's own life is never stale and needs no renewal.
7. **Atoms and masters for documentation** (1.0's `generated/` projections). Atoms were the source and masters were committed, generated files. That caused drift checks, conflicts in generated files, a "PRs carry no generated views" rule, and a deploy key just for views. Atoms also fragment what an agent must read. Rejected for one source of truth per fact, with build outputs never committed.

## Consequences

- **Kept, in a new shape:**
  - completion checks, bounded obligations, independent review and authorization;
  - signatures and pins;
  - ordering, claims and history;
  - resource slots, requirements and coverage;
  - views and interop;
  - work without CI or a remote.
- **New:**
  - duplicate work refused at creation;
  - strictness per document;
  - CI re-verification;
  - question routing across five harnesses;
  - leases that cannot go stale;
  - per-document usage and budgets;
  - metric targets;
  - one-command upgrade.
- **Retired:**
  - the three levels, presets and roles;
  - heartbeats;
  - journal merge drivers;
  - committed generated files;
  - the Stop hook;
  - about 34 admin commands.
- **Superseded on acceptance:** OW-ADR-0038 (done gate), OW-ADR-0039 (ADR amendments as records) and OW-ADR-0040 (plan format) are folded into 2.0's conditions, requirements module and `after`/`owns`. OW-ADR-0041 (claims outside the record) is carried forward as §10.
- **Proof before it ships:**
  - The 1.0 plants that encode guarantees 2.0 keeps are ported first. That covers self-verification refused, UNKNOWN never a pass, pins hold, signatures unforgeable by agents, and collisions refused. The new tool must be seen refusing what the old one refused.
  - Plants for retired machinery are deleted, with the reason recorded.
- **Benchmark:** the Argos 0.8.0 pair round (plain against war on 2.0) on real roadmap work.
- **Harness facts this design rests on:** they were seen live in the #515 spikes, and the evidence is kept in `keep/spike-515/`.
  - **Native answers** return in Claude Code and opencode.
  - **Codex, Antigravity and Gemini** take answers only as text in a refusal.
  - **`war_ask` over MCP** works headless where it was tested.
  - **Gemini** exposes no session id to shells.
  - **opencode and Antigravity** run tools under shared daemons.
