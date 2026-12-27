---
name: war-grill
description: Grill the user about a plan with Matt Pocock's grilling, asking each round through the question dialog, then offer to write the result as a work document.
disable-model-invocation: true
---

Call the Skill tool with "openwarrant-skills:grilling" ("grilling" if that name is not listed) and follow it exactly, with one change of medium:

- Ask each round through the AskUserQuestion tool when you have it: up to 4 questions per call and 2 to 4 options each, your recommended answer first with "(Recommended)" after its label. Split a larger round across consecutive calls. Make each question readable on its own: the dialog can hide what you wrote before it.
- Without that tool (inside a subagent, or in another harness), use the text format grilling gives.

When the user confirms a shared understanding, offer once to write it down as a handoff: `war new --handoff "<title>"`, then fill its objective and numbered items, each with `Where:`, `check:` lines and `Out of scope:`, from the session (the `war-handoff` skill has the layout). Without war, write the same shape to `work/<slug>.md`.
