+++
id = "OW-KXMM"
title = "Implement content-bearing preservation archives and honest import round trips"
owns = ["conformance/plants.d/00-corpus.sh", "conformance/fixtures/preservation/**"]
[done]
[[done.prove]]
claim = "complete content-bearing archive; scope: every populated §68.2 category in a retained fixture and real corpus sample."
agent = "Confirm from the change: exact bytes/digests preserved; omission of each required populated"
[[done.prove]]
claim = "real isolated round trip; scope: source-detached archive import and re-export, local destination and empty compatible KF instance."
agent = "Confirm from the change: canonical bytes and semantics identical; missing external evidence,"
[[done.prove]]
claim = "history and authority remain distinct; scope: superseded, disputed and annulled fixture records and imported signatures."
agent = "Confirm from the change: all history survives; importer grants no authority; missing trust"
[[done.prove]]
claim = "input and version safety; scope: archive parsing, evidence resolution and destination writes."
agent = "Confirm from the change: traversal, duplicate paths, symlinks/special files, digest mismatch,"
[[done.prove]]
claim = "compatible delivery and honest reporting; scope: legacy envelope/digest, new format decision, CLI and shared KF contract."
agent = "Confirm from the change: old pinned bytes unchanged; no false round-trip success; real"
+++
Replace the false export round-trip claim with a content-bearing preservation path.
A user can export retained Warrant records, move the archive away from its source,
import into an empty compatible destination, and re-export identical canonical
bytes while preserving historical states and evidence identities.

This follows OW30's unfulfilled preservation outcome without rewriting its signed
history. Out of scope: granting imported execution authority, inventing missing
history or evidence, deleting source records, or redefining old export digests.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-compiler/src/preservation.rs, crates/openwarrant-compiler/src/lib.rs, crates/openwarrant-cli/src/preservation.rs, crates/openwarrant-cli/src/export.rs, crates/openwarrant-cli/src/main.rs, crates/openwarrant-cli/tests/preservation.rs, docs/warrants/OW-WAR-0030/implementation/**, docs/warrants/OW-WAR-0111/**, docs/warrants/generated/**, crates/openwarrant-cli/src/preservation/**, docs/warrants/OW-WAR-0030/deliverables.toml, docs/warrants/OW-WAR-0063/deliverables.toml, docs/warrants/OW-WAR-0075/journal.jsonl.

Carried over from 1.x OW-WAR-0111 (docs/warrants/OW-WAR-0111); the upgrade commit removed it from the tree, and git log shows it.
