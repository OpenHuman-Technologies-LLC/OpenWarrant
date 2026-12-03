#!/usr/bin/env bash
# PostToolUse hook (Read|Grep|Glob): when the agent's own Read or Grep touched a
# governed file, add ONE line to that result through `additionalContext`:
# what is in force in an ADR, that a resolved Warrant pins the file, that the
# lane does not own it, or that another workspace has claimed it (#478). It
# costs no turn and tens of bytes. Silent for every other path, and silent on
# any failure: the line is a convenience, never a gate.
#
# The line is `war admin annotate`, which answers from a small cached index
# and does not load the corpus. As in `guard-pins.sh` the checkout's own
# binary is preferred over the one on PATH.
#
# Paths come from tool_input (Read: file_path; Grep and Glob: path) and, for
# Grep and Glob, from tool_response when it names files (a `filenames` list or
# one path per line); at most 20.
set -uo pipefail

input=$(cat)
if [[ -x ./target/debug/war ]]; then
    war_cmd=$PWD/target/debug/war
elif command -v war >/dev/null 2>&1; then
    war_cmd=war
else
    exit 0
fi

python3 -c '
import json, os, re, subprocess, sys
war = sys.argv[1]
try:
    d = json.loads(sys.stdin.read())
    ti = d.get("tool_input") or {}
    cwd = d.get("cwd") or os.getcwd()
    if not os.path.isdir(cwd):
        sys.exit(0)
    cand = [ti.get("file_path"), ti.get("path")]
    r = d.get("tool_response")
    if isinstance(r, dict):
        cand += r.get("filenames") or []
        f = r.get("file")
        if isinstance(f, dict):
            cand.append(f.get("filePath"))
        r = r.get("content") if isinstance(r.get("content"), str) else None
    if isinstance(r, str):
        for line in r.splitlines()[:400]:
            m = re.match(r"^(/?[^\s:][^:]*?)(?::\d+(?::|-)|:$|$)", line)
            if m:
                cand.append(m.group(1))
    paths, seen = [], set()
    for p in cand:
        if not isinstance(p, str) or not p or p in seen:
            continue
        seen.add(p)
        if os.path.isfile(os.path.join(cwd, p)):
            paths.append(p)
        if len(paths) == 20:
            break
    if not paths:
        sys.exit(0)
    out = subprocess.run([war, "admin", "annotate", "--", *paths], cwd=cwd, capture_output=True,
                         text=True, timeout=5, stdin=subprocess.DEVNULL).stdout.strip()
    if out:
        print(json.dumps({"hookSpecificOutput": {"hookEventName": "PostToolUse", "additionalContext": out}}))
except Exception:
    pass
' "$war_cmd" <<<"$input" 2>/dev/null
exit 0
