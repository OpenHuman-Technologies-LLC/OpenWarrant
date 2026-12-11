+++
id = "OW-0MK8"
title = "Preserve question-store errors across hotline readers"
[done]
[[done.prove]]
claim = "damaged storage never becomes empty success; scope: CLI questions, answers, watch and console using fixture repository."
agent = "Confirm from the change: original regression fails before fix and passes after; missing store"
[[done.prove]]
claim = "partial diagnostics survive MCP; scope: real stdio JSON-RPC war_questions and war_answers against same fixture."
agent = "Confirm from the change: healthy blocking record remains visible beside malformed companion;"
[[done.prove]]
claim = "integration remains intact; scope: current repository and inbox/MCP consumers."
agent = "Confirm from the change: targeted suites, clippy, generated checks and full repository gate."
+++
Prevent damaged question storage from appearing as an empty successful hotline
read. Valid missing stores remain empty; damaged stores remain visible. Preserve
readable questions with diagnostics and refuse incomplete answer/queue context.
This repairs existing readers; it does not implement runtime pause/resume.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-cli/src/questions.rs, crates/openwarrant-cli/src/watch.rs, crates/openwarrant-cli/src/console.rs, crates/openwarrant-cli/src/mcp/tools.rs, crates/openwarrant-cli/tests/mcp_stdio.rs, crates/openwarrant-cli/tests/question_integrity_cli.rs, docs/warrants/OW-WAR-0103/**, docs/warrants/generated/**.

Carried over from 1.x OW-WAR-0103 (docs/warrants/OW-WAR-0103); the upgrade commit removed it from the tree, and git log shows it.
