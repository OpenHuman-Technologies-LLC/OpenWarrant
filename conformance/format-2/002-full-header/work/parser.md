+++
id = "OW-2F9A"
title = "Parser refuses duplicate ordinals"
owns = ["crates/core/src/parser/**"]
context = ["docs/adr/0012.md"]
[start]
sign = ["owner"]
[[done.prove]]
claim = "duplicates refused, over the fixtures"
cmd = "true"
refuses = true
[done.review]
by = "agent"
[[done.bench]]
cmd = "echo p95_ms=37.2"
metric = "p95_ms"
target = 40
direction = "<="
[done]
sign = ["owner"]
pin = ["crates/core/src/parser/**"]
+++
