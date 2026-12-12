+++
id = "OW-7C08"
title = "Complete read-only master board and batch question workflow"
owns = [".claude/skills/war-grill/**", "docs/design/visual-roadmap.md", "docs/roadmap/view.json"]
[done]
[[done.prove]]
claim = "complete read-only board; scope: CLI fixture and current repository board readers."
agent = "Confirm from the change: all corpus Warrants and frontier rows retained; approvals equal the"
[[done.prove]]
claim = "safe HTML and web presentation; scope: standalone HTML serializer and reference workbench authenticated API/UI."
agent = "Confirm from the change: no executable/network HTML content, escaped hostile strings, actual"
[[done.prove]]
claim = "durable batch questions and integration; scope: adapted war-grill skill and repository integration."
agent = "Confirm from the change: every queue item keeps its identity and unanswered status; no invented"
[[done.prove]]
claim = "configurable visual roadmap; scope: configured roadmap parser, progress snapshot and HTML tree."
agent = "Confirm from the change: mixed and shared Warrant fixtures yield exact distinct counts;"
+++
Finish the read-only master board and explicit batch-question workflow promised
by OW-WAR-0069. Users need one view of objectives, Warrants, stage state, questions
and exact pending approval commands, in CLI and reference web workbench.

Out of scope: signatures, authority activation, assurance awards, worker scheduling,
changing legacy admission semantics, and claiming the whole OW-WAR-0069 resolved.

1.x gave it these paths too, which OW-MQ60 owns: crates/openwarrant-cli/src/board.rs, crates/openwarrant-cli/src/main.rs, crates/openwarrant-cli/tests/board_cli.rs, docs/warrants/OW-WAR-0069/implementation/**, docs/warrants/OW-WAR-0104/**, docs/warrants/generated/**, docs/warrants/OW-WAR-0068/deliverables.toml, docs/warrants/OW-WAR-0068/attempts/batch-grill-20260918/**, crates/openwarrant-cli/src/progress_viewer.rs, crates/openwarrant-cli/src/progress_viewer/**, crates/openwarrant-cli/tests/progress_viewer.rs, .github/workflows/reference-web-checks.yml.

1.x gave it these paths too, which OW-0E45 owns: apps/openwarrant-web/server.py, apps/openwarrant-web/index.html, apps/openwarrant-web/test_workflow.py, apps/openwarrant-web/test_execution.py, apps/openwarrant-web/README.md.

Carried over from 1.x OW-WAR-0104 (docs/warrants/OW-WAR-0104); the upgrade commit removed it from the tree, and git log shows it.
