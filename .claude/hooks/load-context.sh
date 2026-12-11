#!/usr/bin/env bash
# SessionStart (startup, resume, clear, compact): put the work this session
# holds in front of the agent, so it needs no call to find it, and again
# after a compaction. `war hook context claude` reads the hook's payload and
# prints the held work document within 2048 bytes, or nothing: when nothing
# is held, outside an OpenWarrant 2.0 repository, or when anything fails.
# Without `war` on PATH it prints nothing. It always exits 0, so a session
# start is never held up.
command -v war >/dev/null 2>&1 || exit 0
out=$(war hook context claude 2>/dev/null) || exit 0
[[ -n "${out//[[:space:]]/}" ]] && printf '%s\n' "$out"
exit 0
