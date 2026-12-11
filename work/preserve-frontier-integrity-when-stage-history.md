+++
id = "OW-30AX"
title = "Preserve frontier integrity when stage history is damaged"
[done]
[[done.prove]]
claim = "readable history has an open stage; scope: disposable inbox CLI fixture."
agent = "Confirm from the change: successful frontier with open count greater than zero."
[[done.prove]]
claim = "damaged history cannot produce open work; scope: malformed journal, directory container and invalid milestones fixtures."
agent = "Confirm from the change: nonzero CLI result naming damaged input, no frontier result on malformed journal."
[[done.prove]]
claim = "absent journal is distinct from damaged journal; scope: fixture after removing journal."
agent = "Confirm from the change: frontier succeeds."
+++
Prevent damaged stage history or source inputs from appearing as open work. Follow-up to OW68 deliverable 4; preserve all original signed scope and unresolved skill/runtime obligations.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-cli/src/frontier.rs, crates/openwarrant-cli/tests/frontier_integrity_cli.rs, docs/warrants/OW-WAR-0068/deliverables.toml, docs/warrants/OW-WAR-0068/implementation/frontier-integrity.md, docs/warrants/OW-WAR-0099/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0099 (docs/warrants/OW-WAR-0099); the upgrade commit removed it from the tree, and git log shows it.
