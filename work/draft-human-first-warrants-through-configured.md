+++
id = "OW-HE7R"
title = "Draft human-first Warrants through configured agent harnesses"
owns = [".claude/skills/war-spec/SKILL.md"]
[done]
[[done.prove]]
claim = "model-neutral draft survives validation; scope: configured synthetic process, real SDK and reference HTTP/storage."
agent = "Confirm from the change: prompt plus exact context produces validated editable source; save"
[[done.prove]]
claim = "invalid or unavailable work cannot become a draft; scope: process, context, cost and API boundaries."
agent = "Confirm from the change: malformed/extra authority fields, stale context digest, unknown cost"
[[done.prove]]
claim = "UI and history preserve work boundaries; scope: browser preview/save, immutable attempt records, current execution suite."
agent = "Confirm from the change: no automatic save, signing or execution; browser preview does not"
+++
Let users ask a configured local or cloud agent harness to draft a human-first
Warrant, inspect/edit the result, and save through the existing SDK. Remove manual
copying between a model response and the reference workbench without granting
execution or qualification authority.

No built-in provider credentials, model routing, semantic context compiler, human
signature, automatic execution or real-provider qualification claim is included.
Actual local/cloud observations remain required for Phase 3 qualification.

1.x gave it these paths too, which OW-MQ60 owns: docs/warrants/OW-WAR-0105/**, docs/warrants/generated/**, docs/warrants/OW-WAR-0068/deliverables.toml, docs/warrants/OW-WAR-0068/attempts/agent-drafting-20260918/**.

1.x gave it these paths too, which OW-0E45 owns: apps/openwarrant-web/**.

Carried over from 1.x OW-WAR-0105 (docs/warrants/OW-WAR-0105); the upgrade commit removed it from the tree, and git log shows it.
