# Plant port classification: 1.x conformance plants to Format 2.0

Issue #518. Source: every file in `conformance/plants.d/` (242), read by header comment and by what it asserts, against `docs/format/FORMAT-2.0.md` (2.0.0-draft.1) and OW-ADR-0042. Nothing was built or run.

Classes:

- **port**: the plant encodes a guarantee 2.0 keeps. It is rewritten against 2.0, once per guarantee (see section 1), not once per plant.
- **retire**: it tests machinery 2.0 removes. The reason is in the row.
- **keep**: it tests something the format does not touch (battery, build slots, hooks, release, MCP and web UI transport). Strings that name 1.x commands inside a kept plant need a mechanical rewrite only.

When a plant mixes kinds it is classified by its main subject and the mix is named in its row (G-numbers refer to section 1).

## 1. Summary

| class | plants |
|---|---|
| port | 84 |
| retire | 121 |
| keep | 37 |
| total | 242 |

### Guarantees to port

A guarantee is ported once. "Port plants" lists the plants classified port that assert it (their assertions are the source for the one rewrite); "also in" lists retire or keep plants whose mix includes it, so the rewrite should check them for a missing case.

| id | guarantee | FORMAT-2.0 | port plants | also in |
|---|---|---|---|---|
| G1 | A performer cannot satisfy its own review or agent-evaluated claim; independence is claimed only where true | §4.3, §4.4 | 58-invalidation, 62-verifier, 84-verify-bundle | 00-corpus, 175-single-actor, 86-run |
| G2 | The blind verifier gets a complete, bounded input (bundle carries gate output, required context present), cannot bypass the reading budget, and an ambiguous or unclear verdict is refused or not established | §4.4 | 47-bundle-output, 62-verifier, 84-budget-dispatch, 84-bundle-budget, 84-direct-verdicts, 84-review-source-closure, 84-verify-bundle | none |
| G3 | UNKNOWN is never PASS and never FAIL (command cannot run, unreadable source, missing CI, unknown condition key) | §4.1, §4.7 | 280-done-default, 84-git-inventory-diagnostics | 192-repos, 197-repos-cargo-pin, 321-claim-ref-moved |
| G4 | `done` refuses a failing condition, runs the declared check at close (also long ones), and lets a passing one finish | §4.2, §7.3 | 280-done-default, 342-done-gate, 378-done-ticket-check, 381-done-background | 106-format-checks, 189-done-enforce |
| G5 | Pins hold: a pinned path changes only through `amends` plus a signer of the original done; the agent can ask what it may not edit | §4.6 | 58-invalidation, 64-corrections, 67-pins-next, 73-plugin, 97-pins, 98-ownership | 372-annotate |
| G6 | An agent cannot forge or perform a signature or human act; only keys in `[signers]` count; the tool holds no private key; two-party and `a|b` rules hold | §9.1, §9.2, §4.6 | 196-order-signer, 198-two-party, 200-one-file-formal, 57-teams, 58-authn, 67-attest, 93-console, 96-authority, 97-tui | 00-corpus, 110-tick-ladder, 141-roles, 184-format-spec-acceptance, 230-mcp-lean, 59-webui-lan, 72-mcp, 95-perform |
| G7 | A signature covers exactly the hash it names (blob for start, tree for done): a moved byte, changed candidate, edited subject or replayed signature is refused | §9.2, §9.3 | 56-acceptance-validity, 58-authn, 67-attest | none |
| G8 | Batch signing is one sitting, idempotent and crash-safe; recovery input never authorizes writes | §9.2 | 143-release-batch, 69-idempotency, 84-batch-recovery, 96-batch | none |
| G9 | Work that declares no signature never involves a human; a missing signature blocks only the sign condition, leaving state `waiting` with the command named | §1.5, §4.6, §7.1 | 101-ordinary-work, 132-first-done, 196-order-signer | 45-tickets |
| G10 | `owns` and `limits.deny` are enforced by the guard hook while work happens and at `done`; refusals group by directory, cap at 10 names, write a full report | §6.2, §11.1 | 165-go-start, 331-lane-outside, 333-lane-guard, 334-output-caps, 73-plugin | 372-annotate |
| G11 | Duplicates and collisions are refused when a document is written: exact id or slug, `owns` overlap (unless sequenced), similar intent (unless `distinct`); other worktrees' and clones' open work counts | §6.1, §6.2, §6.3 | 290-shared-tickets, 291-no-duplicates, 292-shared-remote, 330-lane-overlap | none |
| G12 | Ids are unique, minted without collision across branches and clones (loser refused), and no alias or title stands in for an id | §5.1, §8.5 | 295-id-taken, 51-identity | 31-amendment-ids |
| G13 | Taking work is atomic (one session wins), a lease is live exactly while its session is live, and work happens in the taken worktree | §7.2, §10.1 | 100-concurrency, 100-format-tracking, 102-concurrency-stress, 165-go-start, 210-two-machines, 260-one-place, 343-claims-lease | 163-go-two-runs, 45-tickets |
| G14 | State is derived and never stale: `after` blocks, the fast ready set equals the reference derivation, local registers follow the files | §7.1, §1.3 | 296-register-care, 301-ready-fast, 332-lane-order | 160-go-graph, 184-format-tracking-states |
| G15 | Questions queue to the orchestrator, no responder is UNKNOWN, waits are bounded, the reverse (agent answering for a human) is refused, dead sessions drop theirs | §10.2 | 250-questions-ladder, 52-hotline-defaults, 91-questions | none |
| G16 | Output stays within byte budgets, the same state prints the same bytes, and nothing unrequested enters an agent's context | §1.2, §11.1 | 186-token-budget, 334-output-caps, 370-context-budget, 371-grep-head-to-head, 380-byte-stable, 84-bundle-budget | none |
| G17 | Pass reuse is keyed by (command, tree): a source change stales a cached PASS, record writes (signature, verification, ticket work) do not | §8.4, §9.3 | 181-ssh-verdict-cache, 55-evidence-reuse, 55-evidence-signing, 55-evidence-tickets, 55-evidence-verifications | none |
| G18 | The record is crash-safe and shareable: appends are compare-and-swap, no half-written record, remote sharing reports "record not fetched" rather than empty | §8.1, §8.5 | 210-two-machines, 292-shared-remote, 53-storage | none |
| G19 | Generated blocks and views: drift is caught (`war docs --check`), views are never committed to the default branch | §12.2 | 240-views | 00-corpus, 56-sas-sections |
| G20 | The header JSON Schema, its registry and the conformance corpus agree with the reader; every rule id has a case, every refuse case is refused | §13 | 182-format-schemas, 183-format-corpus, 89-schemas | none |
| G21 | Every refusal is named with its rule and remedy, in text and in the JSON envelope, also on the error path | §14, §6, §11.1 | 66-json, 74-remedy | none |
| G22 | No secret or transcript content reaches the record, files or output (usage totals only; classification labels do not widen disclosure) | §8.2, §12.4 | 220-session-usage, 83-classification | 54-intake |
| G23 | Usage that cannot be read is UNKNOWN, never zero; metrics are never fabricated | §12.4 | 220-session-usage, 52-hotline-defaults, 84-derived-telemetry | 191-tui-honest |
| G24 | Policy (`[standing]`, `[defaults]`, `[signers]`) cannot be loosened by the change it governs: read from the base, changed only by signature | §11, §9.1 | 142-pr-gate, 69-standing | none |
| G25 | `war upgrade` maps exactly what it can, leaves the rest, prints a dry run that writes nothing, and keeps ids | §15 | 178-migrate-json, 294-migrate-work, 320-migrate-parts | none |
| G26 | Resources: one build cache per repository shared by all worktrees; slots wait and name the holder; worktrees are removed after done (all KEEP plants, except 345, whose 1.x assertion is the opposite) | §12.3 | 345-build-dir-isolation | none |
| G27 | A dry run judges and writes nothing and reaches no key | §14, §9.2 | 93-console, 98-ownership | 379-done-dry-enforce, 69-current |
| G28 | The daily verbs meet a speed budget at corpus scale, with a control that can fail | §1.1 | 174-scale-budget, 52-retention | 45-tickets |
| G29 | Help lists exactly the daily verbs, a small surface | §14 | 130-small-surface | none |

Notes:

- Ported guarantees G1 to G25 and G27 to G29 need new 2.0 plants. G26 is a keep: the resource plants stay, with one inversion (345).
- Not covered by any 1.x plant but required by 2.0, so new plants rather than ports: reopens and supersedes states, requirement coverage (war ls --requirements), done.bench, executable docs examples (12.2 item 5), harness-specific lease liveness (opencode, Antigravity). Listed so the port is not read as complete.

## 2. Per-plant table

| file | class | guarantee or reason | 2.0 section |
|---|---|---|---|
| 00-corpus.sh | retire | 1.x Warrant atom and manifest structure catalogue; mixed: independent-report, self-authorize and hand-edited view refusals recur as G1, G6, G19 in their own plants | App. B |
| 100-concurrency.sh | port | G13: one claim wins across worktrees; shared claims; (1.x claim refs retire, the atomic-take guarantee stays) | §7.2, §10.1 |
| 100-format-tracking.sh | port | G13: ten actors race for one item, exactly one wins; mixed: 1.0 journal/revision writes retire | §7.2 |
| 101-agent-text.sh | keep | agent-facing text carries no unscoped prohibition (lint over AGENTS.md block, skills, hook output); rewrite the file list only | §14 |
| 101-ordinary-work.sh | port | G9: ordinary work is never blocked; a failed signature blocks only the sign-off, each beside its refusal | §1.5, §7.1 |
| 102-concurrency-stress.sh | port | G13: 32 checkouts race 100 items, no item taken twice; mixed: claim-remote refs retire | §7.2 |
| 103-one-noun.sh | retire | one id space across Warrant encodings (light/directory) | §3.1 |
| 104-import.sh | retire | Beads/OpenSpec/Spec Kit import and Beads export adapters (not a 2.0 verb); flag: interop may return under §13 | §13 |
| 105-read-in-place.sh | retire | OpenSpec/Spec Kit folders read as Warrants via adapters | §13 |
| 106-format-checks.sh | retire | 1.0 checks and ticks ladder (observed/unbacked ticks); mixed: a tick must be backed by a recorded run (G4) | §4.2 |
| 110-tick-ladder.sh | retire | optional parts and tick ladder; mixed: agent cannot tick a signature item (G6) | §4.6 |
| 120-instruction-block.sh | keep | managed AGENTS.md/CLAUDE.md block: bytes outside markers untouched, idempotent; block text changes under §15 | §15 |
| 121-instruction-records.sh | retire | instruction sections as typed records with revisions and `war impact` | App. B |
| 122-instruction-doctor.sh | retire | `war doctor` reports stale managed block (admin command); the stale-block check moves to `war upgrade` | §15 |
| 130-small-surface.sh | port | G29: `war --help` lists only the daily verbs, with refusal when one is added unlisted | §14 |
| 131-old-spellings.sh | retire | every earlier command spelling equals the grouped one | §14 |
| 132-first-done.sh | port | G9: newcomer reaches first done with daily verbs, no human act; mixed: preset-specific steps retire | §1.1, §14 |
| 140-presets.sh | retire | vibe/team/regulated presets | App. B |
| 141-roles.sh | retire | roles roster, official Warrants; mixed: only a registered human may sign (G6) | §9.1 |
| 142-pr-gate.sh | port | G24: `war check --pr` reads policy from the BASE commit so a PR cannot loosen its own gate | §11, §4.6 |
| 143-release-batch.sh | port | G8: one signature over the release batch; refusals for wrong tag/key | §9.2 |
| 143-release-review-inventory.sh | keep | release review inventory: exact committed subjects, ambiguity refused (release tooling) | §12.4 |
| 144-notify.sh | retire | [notify] command and stop-hook summary | App. B |
| 150-store-types.sh | retire | roadmap/spec/adr store types | §12.1 |
| 151-roadmap-projection.sh | retire | committed ROADMAP.md projection and drift check | §12.2 |
| 152-type-packs.sh | retire | core type packs and `war plan types` | App. B |
| 153-untyped-documents.sh | retire | document coverage of untyped docs | App. B |
| 160-go-graph.sh | retire | `war evidence go` scheduler over node graph (diamonds, dependencies); `after` ordering is G14 | §7.1 |
| 161-go-failures.sh | retire | go scheduler retries, kills, time budget | App. B |
| 162-go-adapters.sh | retire | go executor adapters (agent-hq, bd) and submission | App. B |
| 163-go-two-runs.sh | retire | two go runs never run one node twice; the shared-take guarantee is G13 | §7.2 |
| 164-go-schedule.sh | retire | estimates, critical path, deadlines from journal | App. B |
| 165-go-start.sh | port | G10, G13: `war start` takes one node in its own worktree with session-only settings and a plugin guard inside; mixed: allowed-tools atom retires | §7.2, §11.1 |
| 170-score.sh | retire | compliance score | App. B |
| 171-score-floor.sh | retire | CI score floor | App. B |
| 172-ledger.sh | retire | file ledger | §8.1 |
| 173-ledger-interop.sh | retire | ledger Agent Trace/git-ai import and export | §8.1 |
| 174-scale-budget.sh | port | G28: daily verbs held to a speed budget, with a refusal when over | §1.1 |
| 175-single-actor.sh | retire | [independence] single_actor declaration; mixed: independence dimensions (G1) | §4.4 |
| 176-native-schema-pack.sh | retire | native draft schemas separate from v1 identity (OW149 candidate) | §13 |
| 177-source-workspace.sh | retire | worktree checkpoints as context never authority (OW149 candidate); flag: unsure | §3.3 |
| 178-format-1-0.sh | retire | Format 1.0 single-file document rules (format.* diagnostics) | §15 |
| 178-format-grammar-profiles.sh | retire | Format 1.0 grammar and profile data | §15 |
| 178-migrate-json.sh | port | G25: migration report envelope: success, promotion refusal, read-only verification | §15 |
| 179-context.sh | retire | 1.0 record context compiler and selection digest; the `context` header key is a plain pointer list in 2.0 | §3.3 |
| 180-ticket-cache.sh | retire | local ticket cache used only where valid | §8.4 |
| 181-ssh-verdict-cache.sh | port | G17: cached signature verdict keyed by digest of every byte read; never trusted where it could be wrong | §8.4, §9.3 |
| 182-format-schemas.sh | port | G20: every frozen record has a registered schema; registry in step with schemas dir | §13 |
| 183-format-corpus.sh | port | G20: war passes every conformance case and refuses the 1xx ones; every rule id is covered | §13 |
| 184-format-context-apply.sh | retire | context presets and `war apply` of human package | §3.3 |
| 184-format-spec-acceptance.sh | retire | specification accepted record by record; mixed: signed by listed key only (G6) | §12.1 |
| 184-format-tracking-states.sh | retire | 1.0 state families (phase/checklist/claimed/blocked); derived-state idea is G14 | §7.1 |
| 185-unit-context.sh | retire | unit-context packets with declared cuts | §3.3 |
| 186-token-budget.sh | port | G16: prime is one line per open item, bounded bytes however long the text | §1.2 |
| 187-plant-selection.sh | keep | plant shards and affected-set selection for Fast CI | n/a |
| 188-live-updates.sh | retire | live change notices to running agents | App. B |
| 189-done-enforce.sh | retire | done gate per level (unseen change, widening, Order signature); mixed: G4 | §4.1 |
| 190-first-brief.sh | keep | UserPromptSubmit hook puts the named item's brief in context; wrong brief worse than none | §14 |
| 191-interfaces.sh | retire | interfaces pack documents (status/verify/owner) | §12.1 |
| 191-tui-honest.sh | keep | Mission Control shows only recorded facts; mixed: TOKENS UNKNOWN is G23 | §12.4 |
| 192-init-schemas.sh | retire | init writes no schemas; `--schemas` pack | §13 |
| 192-repos.sh | retire | cross-repository pins through submodule; mixed: missing commit reads UNKNOWN (G3) | §4.1 |
| 193-init-ci.sh | keep | `war init --ci` writes one opt-in PR workflow; rewrite the command it runs | §11 |
| 194-interactive.sh | keep | no verb ever prompts a caller without a terminal; --interactive only at a terminal | §14 |
| 195-surface-folds.sh | retire | folded flag spellings and retirement notices | §14 |
| 196-order-signer.sh | port | G6, G9: done on a document needing a signature leaves it waiting, exit 0, names the command; agent cannot tick or sign it | §7.1, §4.6 |
| 197-repos-cargo-pin.sh | retire | cross-repo pin from Cargo.lock; mixed: unlocked url UNKNOWN (G3) | §4.1 |
| 198-two-party.sh | port | G6: a change needing two owners cannot be closed by an agent or one key | §4.6, §9.2 |
| 199-tui-pty.sh | keep | Mission Control on a real pseudo-terminal, no model | n/a |
| 200-one-file-formal.sh | port | G6: a single-file Warrant is authorized by a person; an agent's authorization refused | §9.1 |
| 210-two-machines.sh | port | G13, G18: two clones share one remote; a claim shows elsewhere; expired lease taken; mixed: claims refs retire | §7.2, §8.5 |
| 220-session-usage.sh | port | G22, G23: usage recorded from harness transcript, content never recorded, unreadable usage is UNKNOWN | §12.4, §8.2 |
| 230-mcp-lean.sh | keep | lean MCP default table, no signing tool, text reply by default; mixed: G6 | §14 |
| 240-views.sh | port | G19: views are written on main only; a PR adding a view is refused | §12.2 |
| 250-questions-ladder.sh | port | G15: question goes up the ladder to its answerer, each refusal names the rule and writes nothing | §10.2 |
| 260-one-place.sh | port | G13: brief names worktree, branch, base; done or note from elsewhere refused | §7.2, §10.1 |
| 270-ladder.sh | retire | two kinds, four tiers, Spec and Roadmap masters | §3.3 |
| 271-master-views.sh | retire | master views ROADMAP/HISTORY pages | §12.2 |
| 280-done-default.sh | port | G4, G3: done runs the default test; failing refuses, cannot-finish is UNKNOWN | §4.1, §4.2 |
| 281-next-without-asking.sh | retire | done names the next ready ticket; flag: a next hint may return in `war ls` | §14 |
| 290-shared-tickets.sh | port | G11: work made in one worktree is visible to every worktree before commit, so duplicate checks see it | §6.1 |
| 291-no-duplicates.sh | port | G11: reworded duplicate refused across worktrees; --force and distinct work accepted | §6.3 |
| 292-shared-remote.sh | port | G11, G18: new work shared via remote ref; clone 2 sees it | §6.1, §8.5 |
| 293-create-master.sh | retire | `war create` writes a docs/work master | §3.1 |
| 294-migrate-work.sh | port | G25: migrate dry run prints and writes nothing; real run equals plan; ids kept | §15 |
| 295-id-taken.sh | port | G12: an id two clones mint at once belongs to one; the loser is refused | §5.1, §8.5 |
| 296-register-care.sh | port | G14: the local register stays true to files; deleted work frees its title | §1.3, §6.2 |
| 297-plant-layouts.sh | retire | battery runs per ticket layout (work/tickets) | n/a |
| 298-master-reads.sh | retire | read counts for docs/work masters (strace) | §3.1 |
| 299-part-of-phase.sh | retire | `--part-of roadmap/<phase>` | §3.3 |
| 300-create-index.sh | retire | agent index llms.txt refresh on create | §12.2 |
| 301-ready-fast.sh | port | G14: the fast ready set equals the reference derivation | §7.1 |
| 302-touched-index.sh | retire | partial rebuild of agent index | §12.2 |
| 31-amendment-ids.sh | retire | amendment ids two branches cannot both mint; the collision-free id guarantee is G12 | §5.1 |
| 310-field-report.sh | retire | single-file delivery Warrant checks, phase membership (alpha.7 field report) | §15 |
| 32-parent-rationale.sh | retire | parent original rationale survives child edits | App. B |
| 320-migrate-parts.sh | port | G25: migrate carries tests/KPIs/milestones only when exact, else leaves ticket (migrate.parts) | §15 |
| 321-claim-ref-moved.sh | retire | remote claim ref moved during read reads UNKNOWN; claims refs retire (G3 idea stays) | §7.2 |
| 330-lane-overlap.sh | port | G11: overlapping owned paths refused unless sequenced (`after`) | §6.2 |
| 331-lane-outside.sh | port | G10: done refused after a change outside the owned paths, naming files, writing nothing | §11.1 |
| 332-lane-order.sh | port | G14: items run in order, a join waits on both; mixed: lane flags retire | §7.1 |
| 333-lane-guard.sh | port | G10: edit guard denies an edit outside owns, names the work | §11.1 |
| 334-output-caps.sh | port | G16, G10: outside-path refusal grouped by directory, at most 10 names, full list in a report | §11.1 |
| 340-parent-state.sh | retire | part_of parent shows in_progress from children | §7.1 |
| 341-item-context-depth.sh | retire | item context depth through REQ records | §3.3 |
| 342-done-gate.sh | port | G4: close runs done_test, failing refuses; item tick without test runs nothing | §4.2 |
| 343-claims-lease.sh | port | G13: lease live while session live; live claim refused naming holder; expired lease taken | §10.1 |
| 344-adr-amendments.sh | retire | ADR with 25 amendments as records and context | §12.1 |
| 345-build-dir-isolation.sh | port | G26 inverted: 1.x set one build dir per checkout so a worktree build cannot run the main checkout's code; 2.0 shares one cache, so the refusal must be rewritten (flag) | §12.3 |
| 350-resources-worktrees.sh | keep | worktrees share one build dir via [resources.env]; repo without [resources] gets none; mixed: lane worktree reuse retires | §12.3 |
| 351-resources-slots.sh | keep | `war run <slot>` waits for a free slot, names the holder, passes exit code | §12.3 |
| 352-resources-cleanup.sh | keep | `war cleanup` prunes merged clean worktrees and branches; dry run removes nothing | §12.3, §7.3 |
| 353-resources-cleanup-lane.sh | retire | cleanup ticket joined to a lane plan | §12.3 |
| 360-init-name.sh | keep | `war init` names project from remote, manifest, directory; writes only non-default keys | §11 |
| 361-ticket-corpus.sh | retire | ticket-only repository is a corpus; frontier equals ready | §7.1 |
| 362-ticket-layout.sh | retire | docs/tickets to docs/work layout doctor and migrate | §15 |
| 370-context-budget.sh | port | G16: every everyday command output held to a byte budget | §1.2 |
| 371-grep-head-to-head.sh | port | G16: `war` costs no more calls or resident bytes than the shortest grep/cat/git path | §1.2 |
| 372-annotate.sh | retire | PostToolUse annotate line on governed files (ADR, pin, lane, claim); the pin/owns warning folds into the guard (G5, G10) | §11.1 |
| 373-delta-output.sh | retire | "unchanged (digest8)" repeat suppression; flag: 2.0 states no equivalent | §1.2 |
| 374-seen-reset.sh | retire | seen-state reset after harness compaction | §1.2 |
| 375-init.sh | keep | `war init` writes only non-default keys, finds opencode, has a dry run | §11 |
| 376-plan-format.sh | retire | plan document lays out lanes and checks (`plan lane apply`) | App. B |
| 377-prefix-stable.sh | keep | ordinary commands never rewrite harness prefix files (AGENTS.md, .claude, .mcp.json) | §1.2 |
| 378-done-ticket-check.sh | port | G4: the ticket's own check runs at close, failing blocks it, a pass over an unchanged tree is kept | §4.2, §8.4 |
| 379-done-dry-enforce.sh | retire | done --dry-run reports done.unseen without writing; mixed: dry run writes nothing (G27) | §14 |
| 380-byte-stable.sh | port | G16: same state prints same bytes (bucketed ages, no map order) | §1.2 |
| 381-done-background.sh | port | G4: a long done_test runs on in the background; repeat reports running, then pass or fail; refused while running | §4.2 |
| 45-tickets.sh | retire | ticket loop (create, ready, claim, done on checklist items); mixed: second claim refused (G13), no human act (G9), timings (G28) | §7.2 |
| 46-webui-tickets.sh | keep | web UI Tickets page on loopback; no key reached; flag: page content is 1.x tickets | n/a |
| 47-bundle-output.sh | port | G2: a verification bundle carries what each gate printed | §4.4 |
| 48-isolated-battery.sh | keep | battery runs in a disposable clone of HEAD and touches nothing | n/a |
| 49-authorization-retained.sh | retire | amended authorization keeps the superseded one beside it; 2.0 events are immutable chain | §8.1 |
| 50-friction.sh | keep | friction measurement keeps its three honesty rules; leaves SSH_AUTH_SOCK as found | n/a |
| 51-identity.sh | port | G12: identity is the UUID/id, no alias stands in for it; collision refused | §5.1 |
| 52-hotline-defaults.sh | port | G15: a blocking question stops only its stage; no responder is UNKNOWN; spend unknown not zero (G23) | §10.2, §12.4 |
| 52-retention.sh | port | G28: synthetic corpus and budget gate that can fail | §1.1 |
| 53-storage.sh | port | G18: atomic writes, crash recovery, named crash damage | §8.1 |
| 54-intake.sh | retire | sentence or issue becomes a draft Warrant or one question; mixed: a planted GH_TOKEN never lands in any file (G22) | §6.1 |
| 55-deliver.sh | retire | `war deliver` provenance on deliverables | §4.6 |
| 55-evidence-bonsai.sh | retire | evidence record for the Bonsai gate | §4.6 |
| 55-evidence-reuse.sh | port | G17: evidence is reused until a source change; compiler source/conflict/omission rules | §8.4 |
| 55-evidence-signing.sh | port | G17: a signature does not stale evidence, a source change still does | §8.4 |
| 55-evidence-tickets.sh | port | G17: ticket work does not stale evidence, source change does | §8.4 |
| 55-evidence-verifications.sh | port | G17: a verification does not stale evidence | §8.4 |
| 55-prepare.sh | retire | `war prepare` takes a Warrant unattended to sign-off | §7.1 |
| 55-shared-gate-prepare.sh | retire | one pre-bound execution for compatible Warrants | §8.4 |
| 55-ticket-projections.sh | retire | ticket work keeps committed projections current | §12.2 |
| 56-acceptance-validity.sh | port | G7: acceptance valid only for the candidate accepted; a changed candidate invalidates it | §9.3 |
| 56-contractor.sh | retire | contractor profile and Work Order | App. B |
| 56-sas-sections.sh | retire | SAS split into sections, section citations, generated index; hand edit refusal is G19 | §12.1 |
| 57-assurance-mark.sh | retire | assurance mark decision record and baseline | §12.1 |
| 57-grammar.sh | retire | docs/GRAMMAR.md bound to the tool; drift control for cited rule ids | §13 |
| 57-teams.sh | port | G6: when more than one person could sign, who may; review assignment retires | §4.6, §9.1 |
| 58-authn.sh | port | G6, G7: presence read from the signature (sk-ssh keys); a signature by another key refused for the actor | §9.1, §9.3 |
| 58-invalidation.sh | port | G1, G5: custody audited, invalidation propagates, no step by the actor who produced the work | §4.4, §4.6 |
| 58-parent-revision.sh | retire | child cites exact revision of parent, moved parent a finding; nearest 2.0 form is `amends` | §4.6 |
| 59-adoption.sh | keep | `war init` in a repository with history, refusals matched on what refused | §15 |
| 59-webui-lan.sh | keep | web UI over LAN: TLS, paired devices, no LAN request starts a signing act (G6) | n/a |
| 60-perform-cancel.sh | retire | `war perform` cancellation, writer handoff, claude adapter | App. B |
| 61-native-authority.sh | retire | deliverable held by a native system is a reference not a file | §4.6 |
| 61-update.sh | keep | war knows its build, notices newer release, self-updates; token never leaks | n/a |
| 62-battery-env.sh | keep | battery gives same answer whatever the caller exports | n/a |
| 62-verifier.sh | port | G1, G2: verifier chooses verdicts only, unclear is not_established, holds no tool, independence claimed only where true | §4.4 |
| 63-webui-refusals.sh | keep | refusal reaches client under load (431 before RST) | n/a |
| 63-webui-verified.sh | keep | web UI act state GET-only, methods 405, progress freshness | n/a |
| 63-webui.sh | keep | hardened loopback web UI; no act starts a signature | n/a |
| 64-corrections.sh | port | G5: a pinned deliverable moves only through a signed correction; agent may only request (2.0: `amends` + signer) | §4.6 |
| 65-defects.sh | retire | malformed effective_time, performer config, multi-signer duplicates (1.x seams) | §9.1 |
| 66-json.sh | port | G21: envelope names the failing rule, error path still JSON, requests ride in result | §14 |
| 67-attest.sh | port | G6, G7: signed act leaves a verifiable envelope; moved byte, edited subject, unknown principal and replayed signature refused (DSSE form retires) | §9.2, §9.3 |
| 67-pins-next.sh | port | G5: the agent can ask what it may not edit and whose act is next | §4.6, §14 |
| 68-agents-md.sh | keep | AGENTS.md written once by init, never silently replaced | §15 |
| 69-board-tree-reads.sh | keep | board web reader complete within HTTP deadline, reuses tree observations | n/a |
| 69-current.sh | retire | CURRENT.md/HISTORY.md projections from relations; mixed: no signing command handed to a human unjudged (G27) | §12.2 |
| 69-idempotency.sh | port | G8: acts idempotent; batch killed mid-record recovers; version negotiation | §8.1, §9.2 |
| 69-overview-tree-reads.sh | retire | overview reader reuses tree observations; 1.x corpus read path | n/a |
| 69-read-verbs-tree-reads.sh | retire | read verbs reuse tree observations; 1.x corpus read path | n/a |
| 69-standing.sh | port | G24: a standing authorization pre-authorizes a class of routine work, only by one signature | §11 |
| 70-roadmap.sh | retire | roadmap is a record; checker holds Warrants to phases | §12.1 |
| 71-hub.sh | keep | `war` from anywhere lists projects, each read through its own records; flag: low confidence | n/a |
| 71-plan.sh | retire | `war plan` drafting seam with fixture drafter | §6.1 |
| 72-mcp.sh | keep | MCP server holds no authority, cannot sign (G6); transport transcripts | §14 |
| 72-model.sh | retire | `war model` compiled corpus document | App. B |
| 73-capabilities.sh | retire | document type chooses its capabilities; manifest pins profile file | App. B |
| 73-plugin.sh | port | G5, G10: plugin pin guard denies an edit to a pinned file; mixed: Stop check retires | §11.1, §4.6 |
| 74-records.sh | retire | records carry identity and revision; typed relations; `war impact` | App. B |
| 74-remedy.sh | port | G21: every diagnostic carries its remedy | §14 |
| 75-init-program.sh | retire | `war init --program` scaffold passes the checker | §15 |
| 75-states.sh | retire | kernel states plus profile refinements | §7.1 |
| 76-pinned-batch.sh | retire | roadmap may not claim a resolution, SAS acceptance date refusal | §12.1 |
| 76-projections.sh | retire | projection targets over records | §12.2 |
| 76-ticket-features.sh | retire | tickets on the kernel, labels, GitHub in/out | §3.3 |
| 77-typed-demo.sh | retire | password-reset demonstration over typed records | §12.1 |
| 77-watch.sh | retire | `war watch` pending set diff | §14 |
| 78-normative-labels.sh | retire | SAS normative extraction drop/mislabel refusals; requirements are authored directly in 2.0 | §12.1 |
| 78-normative.sh | retire | NORMATIVE.md/json compiled and drift-checked | §12.1 |
| 79-host-startup.sh | keep | `war host` and `--version` ask nothing of the working directory before knowing the command | n/a |
| 79-host.sh | retire | `war host` liminal-v1 over `war model`; flag: the host protocol may return | App. B |
| 79-projections.sh | retire | committed timeline/pending projections drift check | §12.2 |
| 80-plan-records.sh | retire | sentence to typed records proposal | §6.1 |
| 80-platform.sh | retire | progress platform page inlining projections | §12.2 |
| 81-progress.sh | retire | progress bundle copy and manifest | §12.2 |
| 82-context.sh | retire | stage-relevant context section selection | §3.3 |
| 83-classification.sh | port | G22: source classification labels survive capture; disclosure never inherits internal | §8.2 |
| 83-dispatch-admission.sh | retire | Dispatch admission on current signed contract | App. B |
| 83-tokens.sh | retire | packet token estimate and budget per stage | §12.4 |
| 84-batch-recovery.sh | port | G8: recovery input does not authorize arbitrary rollback writes | §9.2 |
| 84-budget-dispatch.sh | port | G2: configured verifier adapters cannot bypass the compiled reading budget | §4.4 |
| 84-bundle-budget.sh | port | G2, G16: a verification bundle is bounded, split per obligation, says what it did not carry | §4.4 |
| 84-derived-telemetry.sh | port | G23: exact opt-in metrics, never fabricated observations | §12.4 |
| 84-direct-verdicts.sh | port | G2: ambiguous verdicts refused before anything is written | §4.4 |
| 84-git-inventory-diagnostics.sh | port | G3: a failed source observation is UNKNOWN with bounded cause | §4.1 |
| 84-local-verifier-transport.sh | keep | loopback verifier transport: redirect, model/tool/truncation refusal, immutable input binding; no model called | §4.4 |
| 84-review-source-closure.sh | port | G2: ingestion refused when required review context is missing though digest is right | §4.4 |
| 84-runtime-basis.sh | retire | native runtime SDK: stale/ambiguous/invalid evidence refused (not the CLI); flag | §8.4 |
| 84-study-recorder.sh | keep | study recorder preparation controls (adoption study tooling) | n/a |
| 84-verify-bundle.sh | port | G1, G2: deterministic bundle, missing verifier said, self-verifying verifier refused | §4.4 |
| 85-document-scoped.sh | retire | Warrant-scoped gate argv `<warrant>` for document.review | §4.4 |
| 85-document.sh | retire | document work kind memo review | §4.4 |
| 85-runtime-capture.sh | retire | native runtime source retention capture; flag | §8.2 |
| 86-run.sh | retire | ops/runs work kind and `war submit`; mixed: refusing what self-completion forbids (G1) | §4.4 |
| 86-submission-bindings.sh | retire | submission binds compiled dispatch | App. B |
| 87-eval.sh | retire | `war eval` ladder over scratch programs; flag: an eval of the 2.0 loop is wanted | n/a |
| 88-sas-repin.sh | retire | SAS revision re-pin of authorization | §12.1 |
| 89-schemas.sh | port | G20: JSON Schema pack generated from types, hand edit named; applies to header schema | §13 |
| 90-skills.sh | retire | frontier stage states, glossary in Dispatch, em-dash lint | App. B |
| 91-questions.sh | port | G15: agent asks, human answers, the tool refuses the reverse | §10.2 |
| 92-wizard.sh | retire | 1.0 wizard reports state, writes only on answer | App. B |
| 93-console.sh | port | G6, G27: console and commit describe, never act; sign needs the signer's confirmation | §9.2, §14 |
| 94-requirement-three.sh | retire | §56.1 requirement 3 reads the correction chain | §4.6 |
| 95-perform.sh | retire | `war perform` agent stage and fixtures; mixed: agent cannot resolve (G6) | App. B |
| 96-authority-consumers.sh | retire | protected role consumers | §9.1 |
| 96-authority.sh | port | G6: authority is believed because a human signed it; hand-written authorization record refused | §9.1, §9.3 |
| 96-batch.sh | port | G8: one signature over many pending acts, partial/unsigned refused | §9.2 |
| 97-pins.sh | port | G5: a pin binds only once a resolution accepted the bytes; moved pinned file refused | §4.6 |
| 97-tui.sh | port | G6: the app holds no key or socket, refuses without a terminal, queue equals `sign --list` | §9.2 |
| 98-ownership.sh | port | G27, G5: dry run of acts writes nothing and reaches no key; ownership/pin drift agrees with check | §9.2, §4.6 |
| 99-fixed-tmp.sh | keep | plant using a fixed /tmp path is not run | n/a |
| 99-init.sh | keep | `war init` asks nothing; guided mode opt-in and refused without terminal | §14 |
| 99-plant-order.sh | keep | plant file order decides nothing | n/a |
| 99-quiet-grep.sh | keep | plant piping into quiet grep is not run | n/a |
