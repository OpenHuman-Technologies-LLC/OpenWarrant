---
name: war
description: "OpenWarrant 2.0 work docs (work/*.md) and the war CLI: new, take, done, drop, ls, log, check. Use when the user says war or OpenWarrant, or names a work doc."
---

# war

A work document is one file, `work/<slug>.md`: a TOML header between two
`+++` lines, then a free markdown body. The header says what the work may
change and what it takes to be done; the body says why. Git is the record.

```toml
+++
title   = "Refresh expired tokens"
owns    = ["src/auth/**"]        # paths this work may change
after   = ["<id>"]               # documents finished first
context = ["src/auth/mod.rs"]    # what to read first
[done]
run = ["cargo test -p auth"]     # exit 0 is PASS
[[done.prove]]
claim   = "an expired token is refused, over the fixtures in tests/auth/"
cmd     = "cargo test -p auth expired"
refuses = true
+++
Why, the decisions and their reasons, what is out of scope.
```

| command | what it does |
| --- | --- |
| `war ls` | open work, its state, and the next ready item |
| `war new "<title>" --owns <glob> --done "<cmd>"` | writes the document and takes it; `--open` leaves it for another session |
| `war take <id>` | takes open work and prints the document and its `context` |
| `war done [<id>]` | evaluates `[done]`: closes the work, or says what fails or waits |
| `war drop <id> "<why>"` | closes the work as dropped, with the reason |
| `war log [<words> or <id>]` | finished work |
| `war check` | validates every document and every path it points at |

Each condition is PASS, FAIL or UNKNOWN. UNKNOWN means it could not be
evaluated: it is neither a pass nor a failure, and a document with one is
not done. Report it as UNKNOWN.

Your own verdict on your own work does not count. A `[[done.prove]]` claim
with an `agent` instruction, and `[done.review] by = "agent"`, are judged
by a blind verifier that `war done` starts; no command takes a verdict from
the session that did the work. Add `[done.review]` when the work needs a
second reader.

`war done` refuses a change outside `owns`. Widen `owns` in the header on
purpose, or leave that file alone.
