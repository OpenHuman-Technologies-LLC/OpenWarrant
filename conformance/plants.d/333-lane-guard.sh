# shellcheck shell=bash
# `war lane held` holds a lane runner to the lane's paths (OW-ADR-0036).
# The 1.x plugin's edit guard denied an edit from this list; the guard is
# retired with the 1.x plugin (Format 2.0 enforces `owns` at `war done`), and
# the list it read is what is tested here, with the guard's own matching.
#
# Refused: holding an item of a lane, a path outside the lane's paths is
#   outside the list, which names the lane.
# Accepted: a path inside them, and the records `war` writes; with no lane
#   item held, the list holds no paths.

echo "== war lane held holds a lane runner to its paths =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
LG_WAR="$REPO_ROOT/${WAR#./}"
lg_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
lg_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
LG_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$LG_T")
LG_BIN="$LG_T/bin" && mkdir -p "$LG_BIN" && ln -s "$LG_WAR" "$LG_BIN/war"
LG_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner PATH="$LG_BIN:$PATH"
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
LG_R="$LG_T/repo" && mkdir -p "$LG_R/src/api" "$LG_R/src/db"
lg_war() { (cd "$LG_R" && "${LG_ENV[@]}" "$LG_WAR" "$@" </dev/null 2>/dev/null); }
# lg_hook <rel>: "deny lane <name>: <rel>" when `war lane held` puts <rel>
# outside the held lane's paths (the guard's glob rules), else nothing.
lg_hook() { lg_war --json lane held | python3 -c 'import sys, json, re
rel = sys.argv[1]
try:
    r = json.load(sys.stdin).get("result", {})
except Exception:
    sys.exit(0)
paths = r.get("paths") or []
def rx(glob):
    out, i = "", 0
    while i < len(glob):
        if glob.startswith("**/", i):
            out += "(?:.*/)?"; i += 3
        elif glob.startswith("**", i):
            out += ".*"; i += 2
        elif glob[i] == "*":
            out += "[^/]*"; i += 1
        elif glob[i] == "?":
            out += "[^/]"; i += 1
        else:
            out += re.escape(glob[i]); i += 1
    return re.compile(out + r"\Z")
if paths and not any(rx(p).match(rel) for p in paths):
    held = r.get("held") or [{}]
    print("\"deny\" lane %s: %s" % (held[0].get("name", "?"), rel))' "$1"; }
(cd "$LG_R" && "${LG_ENV[@]}" git init -q -b main && "${LG_ENV[@]}" "$LG_WAR" init --format 1 >/dev/null 2>&1) \
    || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
lg_war lane new api --paths src/api >/dev/null
lg_war create "api work" --lane api >/dev/null
out=$(lg_hook src/db/x.rs)
[[ "$out" != *'"deny"'* ]] && lg_ok "no lane held" "silent" || lg_fail "no lane held" "$out"
lg_war start --lane api >/dev/null
out=$(lg_hook src/db/x.rs)
[[ "$out" == *'"deny"'* && "$out" == *'lane api'* && "$out" == *'src/db/x.rs'* ]] \
    && lg_ok "outside denied" "names lane api and the file" || lg_fail "outside denied" "$out"
out=$(lg_hook src/api/x.rs)
[[ "$out" != *'"deny"'* ]] && lg_ok "inside allowed" "src/api/x.rs" || lg_fail "inside allowed" "$out"
out=$(lg_hook docs/tickets/x.md)
[[ "$out" != *'"deny"'* ]] && lg_ok "records allowed" "docs/tickets" || lg_fail "records allowed" "$out"
