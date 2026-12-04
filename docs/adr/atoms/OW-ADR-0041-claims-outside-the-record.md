---
schema: oh.war/atom/v1
adr_uuid: 01a23f28-eb6c-74c9-9bcf-b2a5e3206e4d
local_alias: OW-ADR-0041
role: adr
jurisdiction: bound
order: 30
classification: internal
status: proposed
---

# ADR OW-0041: Claims are coordination outside the record; only the close is journalled

## Status

Proposed 2026-12-03 (issue #498). The repository owner decided the direction on
2026-12-03: amend FORMAT-1.0 §11.2. A performer drafted the text and this record. The
editor accepts it, together with OW-ADR-0038, OW-ADR-0039 and OW-ADR-0040, after the
Argos rematch; the 7-day review of `docs/format/GOVERNANCE.md` applies. Until then
FORMAT-1.0 revision 5 is a proposal, and `war` already behaves as it describes.

## Context

FORMAT-1.0 §11.2 lists `work.claimed`, `work.claim_reclaimed`, `work.claim_stolen` and
`work.released` among the core events of a document's journal, and the journal is a
tracked file. §11.3 already says the claim itself (the lock file) is in the claim store
under git's common directory and is never committed. Since alpha.10 (#454, #472,
OW-ADR-0038) `war` also keeps the claim, release and usage events out of the tracked
journal: `ticket::claim::LOCAL_EVENTS` routes `work.claimed`, `work.claim_reclaimed`,
`work.claim_stolen`, `work.released` and `work.usage` to
`<git common dir>/openwarrant/events/<alias>/journal.jsonl`. Outside a git clone they stay
in the tracked journal. The format text and the tool disagreed: the format promised the
events in the record, and a branch that claimed work carried claim lines into its pull
request.

A claim says who is working on something now. It is true for a lease, it is wrong the
moment the holder stops, and it concerns the people working now. The close says what was
done, by whom, when. Only the second belongs to the record of the work.

## Decision

Amend FORMAT-1.0 §11.2, §11.3 and the estimate in §11.5 (revision 5):

1. **Coordination events are not the record.** `work.claimed`, `work.claim_reclaimed`,
   `work.claim_stolen` and `work.released` are written, in a git clone, to the local
   event store beside the claim store, and not to the document's journal. The close,
   `work.item_done`, and the rest of the record stay in the journal.
2. **A journal with no claim events is complete and valid.** `work.item_done` stands
   alone, and the document's states are the same with or without claim events.
3. **Old journals are read forever.** A reader reads coordination events in a journal
   (`v: 1` or `v: 2`, `ticket.*` or `work.*`) with the meaning they had. No state or rule
   depends on them; whether a claim holds now is read from the lock files.
4. **No clone, no store.** A tracker with no git common dir may keep the events in the
   document's journal, as `war` does.
5. **Estimates** read claim events from the local event store and the journal; an item
   done with no claim event in either place is no sample.
6. `work.usage` is an extension type held in the same store. The core does not define it
   (`docs/design/tui-usage.md` already says so).

Version: FORMAT-1.0 is a draft (`1.0.0-draft.3`), so this is revision 5 in place, as
OW-ADR-0035 was revision 4; no version string changes. Were 1.0 normative, the change
would be a **minor** version under GOVERNANCE.md: no valid document becomes invalid and
no model or digest changes (a journal is not in `content_digest`), and a document without
claim events was already valid under the old text, which required none. It is not a
major, because every document written before keeps its meaning. The one outcome that
moves is a §11.5 estimate computed in a clone that lacks the local event store, which
falls back to the prior; the old text already defined `next` over "documents, journals,
claim store and a time".

## Options considered

- **Keep claims in the record and find another way to keep them out of pull requests**
  (the issue's second option): `merge=union` journals, a `.gitignore`d second journal, or
  stripping claim lines before commit. Rejected: the format would still call claims
  record, a reader would still need to tell a claim line that was committed from one that
  was not, and a stale claim from a dead session would stay in history as if it were fact.
  The lock file already carries the live state.
- **Journal a summary at close** (who held it, from when, the lease history) as a field of
  `work.item_done`. Not taken now. It would make the close larger and a second source for
  what the estimate reads, and it would give a reader a claim history only when the close
  carried it. `work.item_done` already names the actor and time; an estimate that wants a
  claimed-at time can still be added later as an optional payload field, which is a
  minor change.
- **Delete claim events from the format.** Rejected: journals written before this
  revision hold them, and readers must read old documents forever.

## Consequences

- A pull request carries the close and the work, not the claims. Two branches that claim
  the same work no longer merge to two claim events in one journal.
- The estimate (§11.5) has samples only in the clone that wrote the events. A fresh
  clone, another machine or CI has none for new work and uses the prior (`prior_secs`)
  until it works items itself. The events written before alpha.10 remain in journals and
  still count.
- The local event store is not backed up with the repository. Losing it loses estimate
  samples and claim history, never the record or a live claim (the lock files).
- The reference tracker `conformance/format/tracker.py` still appends claim events to
  the document's journal. No case observes the journal's bytes after a claim, so every
  case passes, but it does not yet write what the revision says. It is a follow-up and
  changes no tool code.
- `war` and the proposed text differ in one place to settle at acceptance: §11.5 names
  three claim events for an estimate sample as `war` reads them (`estimate.rs`), where
  the earlier text and `tracker.py` name only `work.claimed`.
- Acceptance is the editor's, after the Argos rematch. This ADR changes no tool code.
