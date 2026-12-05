---
format: openwarrant/1.0
profile: ticket
alias: w-efb7
uuid: 01a2462c-2784-7443-9794-566cce2fb2a2
priority: 2
created_at: "2026-12-05T12:27:08Z"
created_by: "claude"
summary: "Parse the configuration file"
paths:
  - "src/cfg/**"
---
# Parse the configuration file

Read src/cfg/default.toml at startup.

## Checklist

## CHK-test-1 · check — test-1
run: test -f src/cfg/default.toml
on: done
evaluates w-efb7
