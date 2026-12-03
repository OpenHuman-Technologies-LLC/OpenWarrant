#!/usr/bin/env bash
# SessionStart (matcher: compact): the context was compacted, so what `war
# start`, `war context` and `war status` printed is gone from it. Forget this
# session's seen record so the next call prints in full (#484). Silent, and
# never a failure.
set -uo pipefail

input=$(cat)
field() {
    printf '%s' "$input" | python3 -c 'import sys, json
try:
    print(json.load(sys.stdin).get(sys.argv[1], ""))
except Exception:
    print("")' "$1"
}
cwd=$(field cwd)
if [[ -n "$cwd" ]] && ! cd "$cwd" 2>/dev/null; then
    exit 0
fi
[[ -f openwarrant.toml ]] || exit 0
session=$(field session_id)
[[ -n "$session" ]] || exit 0
if [[ -x ./target/debug/war ]]; then
    war_cmd=./target/debug/war
elif command -v war >/dev/null 2>&1; then
    war_cmd=war
else
    exit 0
fi
CLAUDE_CODE_SESSION_ID=$session "$war_cmd" admin seen --reset </dev/null >/dev/null 2>&1
exit 0
