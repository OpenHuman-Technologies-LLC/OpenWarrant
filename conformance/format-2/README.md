# Format 2.0 conformance cases (proposed, OW-ADR-0042)

Each case is a directory holding documents and `expected.json`. Cases numbered `0xx` must pass and cases numbered `1xx` must refuse, as GOVERNANCE.md requires.

- `valid`: whether the header is accepted.
- `conditions`: each condition's result (`PASS`, `FAIL` or `UNKNOWN`) when evaluated by a session that does not hold the work, with no signers configured.
- `state` / `state_after_done`: the derived state (FORMAT-2.0 §7).
- `new.md`: a document offered to `war new` against the case's `work/`. `new_refused` and `refusal` give the outcome.

Refusal codes are the reference tool's names. Another implementation must refuse the same inputs, but may name the refusals differently.

These cases are **not yet executable**: no 2.0 reader exists until the ADR is accepted and the core is built. `conformance/format/run.py` does not run them. They become a CI step together with the 2.0 reader.
