# Format 2.0 conformance cases (OW-ADR-0042)

Each case is a directory holding documents and `expected.json`. Cases numbered `0xx` must pass and cases numbered `1xx` must refuse, as GOVERNANCE.md requires.

- `valid`: whether the header is accepted.
- `conditions`: each condition's result (`PASS`, `FAIL` or `UNKNOWN`) when evaluated by a session that does not hold the work, with no signers configured.
- `state` / `state_after_done`: the derived state (FORMAT-2.0 §7).
- `new.md`: a document offered to `war new` against the case's `work/`. `new_refused` and `refusal` give the outcome.

Refusal codes are the reference tool's names. Another implementation must refuse the same inputs, but may name the refusals differently.

The cases are executable: `cargo test -p openwarrant-doc --test conformance` runs every case against the 2.0 reader (`crates/openwarrant-doc`) and fails on any mismatch, or on an `expected.json` key it does not know. The workspace test step of fast CI runs it. Conditions are evaluated with the case directory as the root, by a session named `verifier` for a performer named `performer`; `evaluated_by_performer` evaluates as the performer. `state` is whether the work may be taken; `state_after_done` is what follows a `done` attempt (the record that closes work is a later stage).

A case with a `record/` directory holds event messages, one file per event, under `record/<id>/` in file order. The runner appends them to a throwaway git repository as `refs/ow/<id>` chains, folds each chain whose last event closes it into `refs/ow/archive`, and checks `derived`: the first document's state (§7.1), from the documents, the record and no lease. A state blocked by an `after` id names it: `blocked on OW-BBBB`, with ` (dropped)` when that id was dropped. A superseded `after` id is followed through its `superseded` event's `superseded-by:` line.
