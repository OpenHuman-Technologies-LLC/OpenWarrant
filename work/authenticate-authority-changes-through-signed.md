+++
id = "OW-9VKZ"
title = "Authenticate authority changes through signed transitions and protected activation"
owns = ["crates/openwarrant-core/src/authority_transition.rs", "crates/openwarrant-core/src/lib.rs", "scripts/authority-agent-sandbox.sh", "scripts/check-authority-sandbox.py", "docs/cli/authority.md", "docs/THREAT_MODEL.md", "docs/sas/drafts/1.0.0-rc.3/authority-transition.adr.md", "docs/sas/drafts/1.0.0-rc.3/authority-transition-plan.md", "docs/sas/drafts/1.0.0-rc.3/source-set.json"]
[done]
[[done.prove]]
claim = "previous authority governs transitions; scope: public SDK and canonical candidate records exercised by authority_transition tests."
agent = "Confirm from the change: authorized update/recovery pass; self-grants, wrong parent/repository/sequence,"
[[done.prove]]
claim = "CLI verifies and activates exact signed proposals; scope: disposable Ed25519 keys and local CLI store fixtures on Linux."
agent = "Confirm from the change: approval and reload succeed; unsigned, forged, changed, replayed and concurrent"
[[done.prove]]
claim = "storage and isolation claims remain bounded; scope: reference CLI and Linux sandbox fixture."
agent = "Confirm from the change: same-account protected bootstrap refuses; unprotected test mode is labeled;"
[[done.prove]]
claim = "migration preserves history and ergonomic drafting; scope: CLI fixtures and operator commands."
agent = "Confirm from the change: exact legacy bytes export unchanged; no automatic grants; draft/propose are"
+++
Replace prompt-only authority-file protection with inert proposals and authenticated
transitions. Agents can prepare changes without gaining their proposed roles.
Deliver a pure SDK, reference CLI/OpenSSH adapter, protected-store contract,
retained-history migration, and a Linux execution sandbox example.

Out of scope: signing as the owner, accepting SAS RC.3, changing effective authority
in this repository, replacing historical signature subjects, or claiming production
qualification without deployment evidence. Existing legacy record consumers remain
legacy until an explicit trusted workflow cutover; they must not be described as
protected by installing this candidate alone.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-cli/src/main.rs, crates/openwarrant-cli/src/authority_cmd.rs, crates/openwarrant-cli/src/authority_cmd/**, crates/openwarrant-cli/tests/authority_transition_cli.rs, docs/warrants/OW-WAR-0096/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0096 (docs/warrants/OW-WAR-0096); the upgrade commit removed it from the tree, and git log shows it.
