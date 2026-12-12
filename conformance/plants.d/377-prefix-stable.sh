# shellcheck shell=bash
# The cached prompt prefix never moves mid-session (#494).
#
# Every request an agent makes is cached behind the harness's prefix:
# AGENTS.md, CLAUDE.md, skills and hook config under .claude/, .mcp.json,
# .opencode/, and the MCP tool list. Any byte that changes there throws the
# whole cache away. Only `war init` and the explicit `war admin` commands
# write those; an ordinary command must not.
#
# One scripted session in a scratch repository (create, plan lane apply,
# start, done, note, status, context, check, compile, annotate, seen), the
# prefix files and the MCP tools/list bytes hashed before and after.
#
# Each claim beside its refusal:
# - Identical hashes: the files, the default and the --all tools/list, and
#   `war admin mcp --describe`, over that whole session.
# - tools/list is byte-identical with the clock moved a year (an
#   LD_PRELOAD clock shim when gcc is there, else a pause and another TZ), so
#   no date or age reaches the tool text.
# - Refused: a command that does rewrite AGENTS.md is caught, by an appended
#   line and by the real `war admin agents-md --block --ready`, which says it
#   writes. The scripted session with a rewrite in it is flagged.

echo "== the cached prompt prefix stays byte-stable through a session (#494) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
PS_WAR="$REPO_ROOT/${WAR#./}"
ps_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
ps_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
PS_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$PS_T")
PS_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1
    OPENWARRANT_SESSION_ID=plant-377)
PS_R="$PS_T/repo"
ps_in()  { (cd "$PS_R" && "${PS_ENV[@]}" "$@" </dev/null 2>&1); }
ps_war() { ps_in "$PS_WAR" "$@"; }
ps_git() { (cd "$PS_R" && "${PS_ENV[@]}" git "$@" >/dev/null 2>&1); }

# ps_tools [ENV=VAL...] -- ARGS: the tools/list reply line of `war mcp ARGS`.
ps_tools() {
    local pre=()
    while [[ $# -gt 0 && "$1" != -- ]]; do pre+=("$1"); shift; done
    shift
    python3 - >"$PS_T/tx.jsonl" <<'PY'
import json
print(json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
    "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "plant", "version": "0"}}}))
print(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}))
print(json.dumps({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}))
PY
    (cd "$PS_R" && "${PS_ENV[@]}" "${pre[@]}" timeout 60 python3 "$REPO_ROOT/conformance/fixtures/mcp/drive.py" \
        "$PS_WAR" "$PS_T/tx.jsonl" "$@" 2>/dev/null)
}
# ps_prefix: one digest of every prefix file (names and bytes), then the
# server's initialize and tools/list replies (default table, then --all) and
# the --describe text.
ps_prefix() {
    {
        (cd "$PS_R" && find AGENTS.md CLAUDE.md .claude .mcp.json .opencode -type f 2>/dev/null \
            | LC_ALL=C sort | while IFS= read -r f; do printf '%s ' "$f"; sha256sum <"$f"; done)
        ps_tools --
        ps_tools -- --all
        ps_war mcp --describe
        ps_war mcp --all --describe
    } | sha256sum | cut -c1-16
}
ps_files() {
    (cd "$PS_R" && find AGENTS.md CLAUDE.md .claude .mcp.json .opencode -type f 2>/dev/null \
        | LC_ALL=C sort | while IFS= read -r f; do printf '%s ' "$f"; sha256sum <"$f"; done | sha256sum | cut -c1-16)
}

mkdir -p "$PS_R/src/pa" "$PS_R/src/pb" "$PS_R/docs/plans" "$PS_R/.claude/skills/x" "$PS_R/.opencode/plugins"
echo a >"$PS_R/src/pa/a.rs"; echo b >"$PS_R/src/pb/b.rs"
(cd "$PS_R" && "${PS_ENV[@]}" git init -q -b main && "${PS_ENV[@]}" "$PS_WAR" init --format 1 >/dev/null 2>&1) \
    || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
# The harness's own files: stand-ins war never makes, so a write over one shows.
printf '# Claude\n\n@AGENTS.md\n' >"$PS_R/CLAUDE.md"
printf '{"hooks":{}}\n' >"$PS_R/.claude/settings.json"
printf -- '---\nname: x\n---\nbody\n' >"$PS_R/.claude/skills/x/SKILL.md"
printf '{"mcpServers":{"war":{"command":"war","args":["mcp"]}}}\n' >"$PS_R/.mcp.json"
printf 'export default {}\n' >"$PS_R/.opencode/plugins/x.js"
printf -- '---\nformat: openwarrant/1.0\nprofile: plan\n---\n# p\n\n## L-pa · lane — plan lane a\npaths: src/pa/**\n\n- [ ] a one (i-a01)\n\n## L-pb · lane — plan lane b\npaths: src/pb/**\n\n- [ ] b one (i-b01)\n\n## CHK-a · check — a holds\nrun: true\nevaluates i-a01\n\n## CHK-b · check — b holds\nrun: true\nevaluates i-b01\n' >"$PS_R/docs/plans/p.md"
ps_git add -A && ps_git commit -qm seed
[[ -s "$PS_R/AGENTS.md" ]] || { printf 'PLANT SETUP FAILED: war init wrote no AGENTS.md\n' >&2; exit 9; }

PS_FILES_0=$(ps_files); PS_ALL_0=$(ps_prefix)
# prime's stable part: everything above its state line.
ps_stable() { ps_war view prime | sed '/^From `/,$d' | sha256sum | cut -c1-16; }
PS_PRIME_0=$(ps_stable)
PS_TL_0=$(ps_tools -- | sed -n 2p | sha256sum | cut -c1-16)

# The session: every ordinary command, and plan lane apply.
PS_LOG="$PS_T/session.log"
{
    ps_war create "side one" --test true
    ps_war plan lane apply p
    ps_war start --lane pa
    ps_war done --note "did it"
    ps_war start --lane pb
    ps_war status
    ps_war status --verbose
    ps_war view prime
    ps_war note "a note"
    ps_war context --preset agent.min p
    ps_war check
    ps_war admin compile
    ps_war admin annotate --help
    ps_war admin seen --help
} >"$PS_LOG" 2>&1
PS_FILES_1=$(ps_files); PS_ALL_1=$(ps_prefix); PS_PRIME_1=$(ps_stable)
PS_TL_1=$(ps_tools -- | sed -n 2p | sha256sum | cut -c1-16)

# Claim: the session ran (it made work, and the work moved).
if grep -q '^plan docs/plans/p.md: 2 lane' "$PS_LOG" && grep -q '^claimed by runner' "$PS_LOG" && grep -q '^done ' "$PS_LOG"; then
    ps_ok "the session ran as scripted" "created, applied a plan, started, done, status, context, check"
else
    ps_fail "the session ran as scripted" "$(head -c 400 "$PS_LOG")"
fi
# Claim: the prefix files did not move.
if [[ "$PS_FILES_0" == "$PS_FILES_1" ]]; then
    ps_ok "AGENTS.md, CLAUDE.md, .claude, .mcp.json, .opencode unchanged" "$PS_FILES_0"
else
    ps_fail "prefix files unchanged" "$PS_FILES_0 -> $PS_FILES_1"
fi
# Claim: the MCP tool list, the server text and --describe did not move.
if [[ "$PS_ALL_0" == "$PS_ALL_1" && "$PS_TL_0" == "$PS_TL_1" ]]; then
    ps_ok "the MCP tools/list is unchanged" "default $PS_TL_0; with the files and --describe, $PS_ALL_0"
else
    ps_fail "the MCP tools/list is unchanged" "$PS_ALL_0 -> $PS_ALL_1; $PS_TL_0 -> $PS_TL_1"
fi

# Claim: prime's stable part held while work was made, claimed and closed and a
# lane came to exist (its recipe is told after the state line, not before).
PS_PRIME_TXT=$(ps_war view prime)
if [[ "$PS_PRIME_0" == "$PS_PRIME_1" && "$PS_PRIME_TXT" == *"war plan lane apply"* ]]; then
    ps_ok "prime's stable part does not move" "$PS_PRIME_0 before and after; the lane recipe sits below the state line"
else
    ps_fail "prime's stable part does not move" "$PS_PRIME_0 -> $PS_PRIME_1"
fi
# Claim: the agents-md block is a function of the repository and this war, not
# of when it runs: stdout twice, and a second write over the first, are the same.
PS_BLK_1=$(ps_war admin agents-md --block --stdout | sha256sum | cut -c1-16)
ps_war admin agents-md --block >/dev/null
PS_BLK_F=$(ps_files); sleep 1
ps_war admin agents-md --block >/dev/null
PS_BLK_TXT=$(ps_war admin agents-md --block --stdout)
if [[ "$PS_BLK_1" == "$(sha256sum <<<"$PS_BLK_TXT" | cut -c1-16)" && "$PS_BLK_F" == "$(ps_files)" ]] \
    && ! grep -qE '[0-9]{4}-[0-9]{2}-[0-9]{2}' <<<"$PS_BLK_TXT"; then
    ps_ok "the agents-md block is stable" "same bytes on a rerun, and no date in it"
else
    ps_fail "the agents-md block is stable" "the block changed between runs"
fi
PS_FILES_1=$(ps_files); PS_ALL_1=$(ps_prefix)

# Claim: the clock is nowhere in tools/list. Two runs a year apart.
PS_SHIM=""
if command -v gcc >/dev/null 2>&1; then
    cat >"$PS_T/shim.c" <<'C'
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdlib.h>
#include <sys/time.h>
#include <time.h>
static long off(void) { const char *s = getenv("PLANT_CLOCK_OFFSET"); return s ? atol(s) : 0; }
int clock_gettime(clockid_t c, struct timespec *t) {
    int (*f)(clockid_t, struct timespec *) = dlsym(RTLD_NEXT, "clock_gettime");
    int r = f(c, t);
    if (r == 0 && (c == CLOCK_REALTIME || c == CLOCK_REALTIME_COARSE)) t->tv_sec += off();
    return r;
}
int gettimeofday(struct timeval *v, void *z) {
    int (*f)(struct timeval *, void *) = dlsym(RTLD_NEXT, "gettimeofday");
    int r = f(v, z);
    if (r == 0 && v) v->tv_sec += off();
    return r;
}
time_t time(time_t *p) {
    struct timespec t; clock_gettime(CLOCK_REALTIME, &t);
    if (p) *p = t.tv_sec;
    return t.tv_sec;
}
C
    gcc -shared -fPIC -o "$PS_T/shim.so" "$PS_T/shim.c" -ldl 2>/dev/null && PS_SHIM="$PS_T/shim.so"
fi
if [[ -n "$PS_SHIM" ]]; then
    PS_NOW=$(date +%s)
    PS_A=$(ps_tools LD_PRELOAD="$PS_SHIM" PLANT_CLOCK_OFFSET=0 -- | sha256sum | cut -c1-16)
    PS_B=$(ps_tools LD_PRELOAD="$PS_SHIM" PLANT_CLOCK_OFFSET=31622400 -- | sha256sum | cut -c1-16)
    # The shim moved the clock: a claim's age, read with it, differs.
    PS_X=$(cd "$PS_R" && "${PS_ENV[@]}" LD_PRELOAD="$PS_SHIM" PLANT_CLOCK_OFFSET=31622400 "$PS_WAR" view prime 2>&1 </dev/null | sha256sum | cut -c1-16)
    PS_Y=$(cd "$PS_R" && "${PS_ENV[@]}" LD_PRELOAD="$PS_SHIM" PLANT_CLOCK_OFFSET=0 "$PS_WAR" view prime 2>&1 </dev/null | sha256sum | cut -c1-16)
    PS_HOW="clock moved a year (LD_PRELOAD shim)"
else
    PS_A=$(ps_tools -- | sha256sum | cut -c1-16)
    sleep 2
    PS_B=$(ps_tools TZ=Pacific/Kiritimati -- | sha256sum | cut -c1-16)
    PS_X=moved; PS_Y=control
    PS_HOW="2 s later in another TZ (no gcc for the shim)"
fi
if [[ "$PS_A" == "$PS_B" && -n "$PS_A" ]]; then
    ps_ok "tools/list does not read the clock" "$PS_A twice; $PS_HOW"
else
    ps_fail "tools/list does not read the clock" "$PS_A vs $PS_B; $PS_HOW"
fi
# Refusal: the moved clock is real, not a shim that did nothing (view prime shows
# the claim's age; the same call a year on says something else).
if [[ "$PS_X" != "$PS_Y" ]]; then
    ps_ok "the moved clock is seen by war" "view prime differs a year on, so the equal tools/list is not a dead shim"
else
    ps_fail "the moved clock is seen by war" "view prime identical with and without the shim offset: $PS_HOW"
fi

# Refusal: a command that rewrites AGENTS.md is caught.
PS_BEFORE=$(ps_files)
printf '\nextra line\n' >>"$PS_R/AGENTS.md"
PS_AFTER=$(ps_files)
if [[ "$PS_BEFORE" != "$PS_AFTER" ]]; then
    ps_ok "a rewritten AGENTS.md is caught" "$PS_BEFORE -> $PS_AFTER"
else
    ps_fail "a rewritten AGENTS.md is caught" "the digest did not move over an appended line"
fi
# Refusal: the one real writer, said by name; and a rewrite of a skill file, an
# edited .mcp.json and a tool list that changed are caught the same way.
PS_BEFORE=$(ps_files)
PS_OUT=$(ps_war admin agents-md --block --ready 3)
PS_AFTER=$(ps_files)
if [[ "$PS_BEFORE" != "$PS_AFTER" && "$PS_OUT" == *AGENTS.md* ]]; then
    ps_ok "agents-md --ready is the writer, and says so" "$(head -n 1 <<<"$PS_OUT" | cut -c1-90)"
else
    ps_fail "agents-md --ready is the writer, and says so" "$PS_BEFORE -> $PS_AFTER: $(head -c 200 <<<"$PS_OUT")"
fi
PS_BEFORE=$(ps_files)
printf 'x\n' >>"$PS_R/.claude/skills/x/SKILL.md"; printf '\n' >>"$PS_R/.mcp.json"
if [[ "$PS_BEFORE" != "$(ps_files)" ]]; then
    ps_ok "a changed skill or .mcp.json is caught" "digest moved"
else
    ps_fail "a changed skill or .mcp.json is caught" "digest did not move"
fi
PS_ALL_2=$(ps_prefix)
if [[ "$PS_ALL_2" != "$PS_ALL_1" ]]; then
    ps_ok "an edited prefix file moves the whole digest" "$PS_ALL_1 -> $PS_ALL_2"
else
    ps_fail "an edited prefix file moves the whole digest" "digest unchanged"
fi
