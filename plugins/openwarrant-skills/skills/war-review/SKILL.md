---
name: war-review
description: Two-axis review since a fixed point (Matt Pocock's code-review); the Spec axis is the work document.
disable-model-invocation: true
argument-hint: "<fixed point> [work document]"
---

Call the Skill tool with "openwarrant-skills:code-review" ("code-review" if that name is not listed) and follow it exactly, with one source fixed: the spec is the work document. Take it from the arguments, else the one `work/*.md` this branch changed, else ask. Give the Spec sub-agent that file and the `spec/*.md` sections it links to, and nothing from this conversation, so the review stays independent. Report both axes side by side, as code-review does. Record nothing with war: the review advises.
