# Skills (optional)

The core plugin ships no skill. The skills are an optional second plugin,
`openwarrant-skills` (`plugins/openwarrant-skills/`), installed only when you
ask for it:

```
/plugin install openwarrant-skills@openwarrant
```

| skill | what it is |
| --- | --- |
| `grilling`, `grill-me`, `code-review` | Matt Pocock's skills (mattpocock/skills at `688f28b`, MIT), unchanged; `VENDORED.md` pins each file's sha256 and the notice is `LICENSE.mattpocock` |
| [war-grill](../plugins/openwarrant-skills/skills/war-grill/SKILL.md) | user-only: runs `grilling` with each round asked through the question dialog, then offers to write the result as a work document |
| [war-review](../plugins/openwarrant-skills/skills/war-review/SKILL.md) | user-only: runs `code-review` with the work document as the Spec axis |
| [war-handoff](../plugins/openwarrant-skills/skills/war-handoff/SKILL.md) | how a handoff is laid out, read with `grep` and `sed`, and written |

The vendored files are updated by re-fetching at a new commit, never by
editing. The old `war` skill is gone: a work document onboards itself and
`war --help` covers the CLI.

## What else the plugin ships

- `/war`: runs `war brief`, which prints the current item of each open
  handoff, the release gate and the spec sections the item links, for a human
  putting a drifting agent back on its work. Nothing tells an agent to run it.
- No MCP server. `war init --agents` writes a repository's `.mcp.json` (and
  each harness's question capture) for a harness with no shell.
- One hook: at session start, and again after a compaction, it puts the work
  document the session holds in front of the agent (`war hook context
  claude`, at most 2048 bytes), so the agent needs no call to find it. It
  prints nothing when the session holds nothing, outside a 2.0 repository, or
  without `war` on PATH. No other hook: nothing per prompt, per tool call or at
  the end of a turn.

## Retired with the 1.x plugin

The 1.x skills (`openwarrant` and its references, `war-spec`, `war-tickets`,
`war-map`, `war-migrate`, `war-review`) and hooks (the edit guard, the end-of-turn
check, the prompt brief, the task bridge, the read annotation and the
compaction reset) described 1.x commands. Their 1.x text is in git history and
in [legacy skills](../archive/legacy-20260914/original/docs/SKILLS.md).

## Checks

`conformance/skills/check_skills.py` and `cargo xtask skills` check the
structure: the core ships no skill, each vendored file matches its sha256 in
`VENDORED.md`, and the two wrappers keep the house rules (no em-dash, at most
120 lines, `disable-model-invocation: true`). They do not evaluate a model.
