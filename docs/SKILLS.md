# War skills

The Claude Code plugin ships two optional skills. A harness loads each one's
name and description every turn and the rest only when the skill is used, so
both stay short (the plugin plant holds their frontmatter to 256 bytes each,
512 together).

| skill | use it to |
| --- | --- |
| [war](../.claude/skills/war/SKILL.md) | work with Format 2.0 work documents: what a `work/<slug>.md` is, `war new`, `take`, `done`, `drop`, `ls`, `log`, `check`, and why neither your own verdict nor an UNKNOWN closes work |
| [war-grill](../.claude/skills/war-grill/SKILL.md) | grill the user until you hold their whole intent, then write it as a work doc (`war new`, then the header and body) |

Both describe Format 2.0 (OW-ADR-0042, [FORMAT-2.0](format/FORMAT-2.0.md)). A
1.x repository reaches 2.0 with `war upgrade`.

## What else the plugin ships

- The `war mcp` server (`.mcp.json`).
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

## Installation and checks

The Claude plugin discovers `.claude/skills/`. Codex project discovery uses the
`.agents/skills/` links to the same files. `war-grill` adapts Matt Pocock's
grilling method (mattpocock/skills at `3cca18b`, MIT); the notice travels with
it as `.claude/skills/war-grill/LICENSE.mattpocock`.
`conformance/skills/check_skills.py` and `cargo xtask skills` check the
structure; they do not evaluate a model.
