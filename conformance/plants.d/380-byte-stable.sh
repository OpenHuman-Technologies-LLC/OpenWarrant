# shellcheck shell=bash
# The same corpus state prints the same bytes (#493).
#
# Prompt caching is prefix-based: an answer that is identical for an identical
# state costs nothing to carry, and a reprint after compaction matches what
# the model already holds. Ages are bucketed (`<15m`, `30m`, `2h`, `3d`, never
# seconds), the lease's moving end is not listed (every command of its holder
# renews it), and nothing is read from a hash map's or a directory's order.
#
# One scratch corpus: lanes, tickets in several states, an applied plan, claims
# by two actors, a ticket that waits on another, notes and an ADR. It is
# snapshotted; every command below runs on a fresh copy of the snapshot, twice:
# the clock at its own time and moved 9 minutes (an LD_PRELOAD clock shim, as in
# 377), and with a different TMPDIR. The audited commands: start (text, --json,
# a fresh session, a repeat), status (plain, --verbose, --json, -q), context,
# check, done --dry-run, plan lane show, view prime, view show, view ready, view
# warrants, and the MCP tools war_status, war_context, war_check, war_start.
#
# Each claim beside its refusal:
# - Every command prints byte-identical output across the moved clock and the
#   other TMPDIR; the same command run five times in one state agrees too (the
#   per-process hash seed moves, so a map's order would show).
#   Refused: the comparison flags a planted volatile field (a seconds age, a
#   lease end, a temp path), and the clock shim is live: moved three days, the
#   claim ages differ, so the equal output above is not a dead shim.
# - No answer prints an age in seconds.
#   Refused: the same check flags `claimed by runner (47s ago)`.
# - `create` prints a freshly minted id, so it is not a state print; it is held
#   to the other bytes of its line.

echo "== the same corpus state prints the same bytes (#493) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
BS_WAR="$REPO_ROOT/${WAR#./}"
bs_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
bs_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
BS_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$BS_T")
BS_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1
    OPENWARRANT_SESSION_ID=plant-380)
BS_R="$BS_T/repo"
BS_SNAP="$BS_T/snap"
bs_w() { (cd "$BS_R" && "${BS_ENV[@]}" "$BS_WAR" "$@" </dev/null 2>&1); }

if ! command -v gcc >/dev/null 2>&1 || ! command -v python3 >/dev/null 2>&1; then
    printf 'PLANT SETUP FAILED: gcc and python3 are needed for the clock shim and the MCP driver\n' >&2; exit 9
fi
cat >"$BS_T/shim.c" <<'C'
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
gcc -shared -fPIC -o "$BS_T/shim.so" "$BS_T/shim.c" -ldl 2>/dev/null || { printf 'PLANT SETUP FAILED: the clock shim did not build\n' >&2; exit 9; }

# ---- the corpus
mkdir -p "$BS_R/src/api" "$BS_R/src/db" "$BS_R/docs/plans" "$BS_R/docs/adr/atoms"
echo a >"$BS_R/src/api/a.rs"; echo d >"$BS_R/src/db/d.rs"
(cd "$BS_R" && "${BS_ENV[@]}" git init -q -b main) || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
bs_w init --format 1 >/dev/null
bs_w plan lane new api --paths 'src/api/**' >/dev/null
bs_w plan lane new db --paths 'src/db/**' >/dev/null
BS_API=$(bs_w create "api one" --lane api --item "do a" --item "do b" --test true | awk '{print $1; exit}')
BS_DB=$(bs_w create "db one" --lane db --item "do c" --test true | awk '{print $1; exit}')
BS_SIDE=$(bs_w create "side" --test true | awk '{print $1; exit}')
BS_OTHER=$(bs_w create "other" --test true | awk '{print $1; exit}')
bs_w create "waits on db" --depends-on "$BS_DB" --test true >/dev/null
for n in 1 2 3 4 5 6 7 8 9 10 11 12; do bs_w create "filler $n" --test true >/dev/null; done
bs_w plan note "$BS_SIDE" "a note here" >/dev/null
printf -- '---\nschema: oh.war/atom/v1\nadr_uuid: 01a239b1-960f-79c5-bec4-5b100977ad19\nlocal_alias: CT-ADR-0001\nrole: adr\njurisdiction: bound\norder: 30\nclassification: internal\nstatus: accepted\n---\n\n# ADR CT-0001: Solver\n\n## Status\n\nAccepted.\n\n## Decision\n\nBASE.\n' >"$BS_R/docs/adr/atoms/CT-ADR-0001-solver.md"
printf -- '---\nformat: openwarrant/1.0\nprofile: plan\n---\n# p\n\n## L-pa · lane — plan lane a\npaths: src/pa/**\n\n- [ ] a one (i-a01)\n- [ ] a two (i-a02, after i-a01)\n\n## L-pb · lane — plan lane b\npaths: src/pb/**\n\n- [ ] b one (i-b01)\n\n## CHK-a · check — a holds\nrun: true\nevaluates i-a01, i-a02\n\n## CHK-b · check — b holds\nrun: true\nevaluates i-b01\n' >"$BS_R/docs/plans/p.md"
BS_APPLY=$(bs_w plan lane apply p)
BS_PA=$(awk '$2=="pa"{print $5; exit}' <<<"$BS_APPLY")
BS_PB=$(awk '$2=="pb"{print $5; exit}' <<<"$BS_APPLY")
(cd "$BS_R" && "${BS_ENV[@]}" git add -A && "${BS_ENV[@]}" git commit -qm seed) >/dev/null 2>&1
# Claims: the runner takes the api ticket and plan lane a; bob takes "other".
bs_w start "$BS_API" >/dev/null
bs_w start "$BS_PA" >/dev/null
(cd "$BS_R" && "${BS_ENV[@]}" OPENWARRANT_ACTOR=bob OPENWARRANT_SESSION_ID=bob-380 "$BS_WAR" start "$BS_OTHER" </dev/null >/dev/null 2>&1)
if [[ "$BS_API" != [tw]-* || "$BS_PA" != [tw]-* || "$BS_PB" != [tw]-* ]]; then
    printf 'PLANT SETUP FAILED: ids api=%s pa=%s pb=%s; apply said: %s\n' "$BS_API" "$BS_PA" "$BS_PB" "$(head -c 200 <<<"$BS_APPLY")" >&2; exit 9
fi
/usr/bin/cp -a "$BS_R" "$BS_SNAP"

# ---- one run of every audited command, each on a fresh copy of the snapshot.
# bs_set OUTDIR CLOCK-OFFSET TMPDIR
bs_set() {
    local o=$1 off=$2 td=$3
    mkdir -p "$o" "$td"
    local P=(env LD_PRELOAD="$BS_T/shim.so" PLANT_CLOCK_OFFSET="$off" TMPDIR="$td")
    bs_rr() {  # NAME ARGS...
        local n=$1; shift
        /usr/bin/rm -rf "$BS_R"; /usr/bin/cp -a "$BS_SNAP" "$BS_R"
        (cd "$BS_R" && "${BS_ENV[@]}" "${P[@]}" "$BS_WAR" "$@" </dev/null >"$o/$n.out" 2>&1)
    }
    bs_rf() {  # NAME ARGS...: the same, as a session that has not seen anything
        local n=$1; shift
        /usr/bin/rm -rf "$BS_R"; /usr/bin/cp -a "$BS_SNAP" "$BS_R"
        (cd "$BS_R" && "${BS_ENV[@]}" "${P[@]}" OPENWARRANT_SESSION_ID=fresh-380 "$BS_WAR" "$@" </dev/null >"$o/$n.out" 2>&1)
    }
    bs_rm() {  # NAME TOOL ARGS-JSON: one MCP tools/call
        local n=$1 tool=$2 args=$3
        /usr/bin/rm -rf "$BS_R"; /usr/bin/cp -a "$BS_SNAP" "$BS_R"
        python3 - "$tool" "$args" >"$o/$n.in" <<'PY'
import json, sys
print(json.dumps({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
    "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "plant", "version": "0"}}}))
print(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}))
print(json.dumps({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {
    "name": sys.argv[1], "arguments": json.loads(sys.argv[2])}}))
PY
        (cd "$BS_R" && "${BS_ENV[@]}" "${P[@]}" timeout 60 python3 "$REPO_ROOT/conformance/fixtures/mcp/drive.py" \
            "$BS_WAR" "$o/$n.in" </dev/null 2>&1 | sed -n 2p >"$o/$n.out")
    }
    bs_rf start-fresh start --lane pb
    bs_rf start-fresh-json start --lane pb --json
    bs_rr status status
    bs_rr status-verbose status --verbose
    bs_rr status-json status --json
    bs_rr status-quiet status -q
    bs_rr context context "$BS_API"
    bs_rr context-json context "$BS_API" --json
    bs_rr context-min context "$BS_PA" --preset agent.min
    bs_rr context-adr context CT-ADR-0001
    bs_rr check check
    bs_rr check-verbose check --verbose
    bs_rr check-json check --json
    bs_rr done-dry done --dry-run
    bs_rr done-dry-ticket done "$BS_API" --dry-run
    bs_rr done-dry-item done "$BS_PA/i-a01" --dry-run --json
    bs_rr lane-show plan lane show p
    bs_rr lane-show-json plan lane show p --json
    bs_rr prime view prime
    bs_rr prime-one view prime "$BS_API"
    bs_rr prime-json view prime --json
    bs_rr show view show "$BS_API"
    bs_rr ready view ready
    bs_rr warrants view warrants
    bs_rr start-repeat start --lane api
    bs_rr start-repeat-json start --lane api --json
    bs_rm mcp-status war_status '{}'
    bs_rm mcp-status-json war_status '{"json":true}'
    bs_rm mcp-context war_context "{\"target\":\"$BS_API\"}"
    bs_rm mcp-check war_check '{}'
    bs_rm mcp-start war_start '{}'
}

BS_NOW=$(date +%s)
bs_set "$BS_T/A" 0 "$BS_T/tmpA"
bs_set "$BS_T/B" 540 "$BS_T/tmpB"
bs_set "$BS_T/C" 0 "$BS_T/tmpC"
bs_set "$BS_T/D" 259200 "$BS_T/tmpD"    # three days: the shim must be seen

# bs_diff DIR1 DIR2: the names of files that differ, space-separated.
bs_diff() {
    local f n out=""
    for f in "$1"/*.out; do
        n=$(basename "$f")
        cmp -s "$f" "$2/$n" || out="$out ${n%.out}"
    done
    printf '%s' "${out# }"
}
BS_COUNT=$(find "$BS_T/A" -name '*.out' | wc -l)
BS_BYTES=$(cat "$BS_T"/A/*.out | wc -c)

# Claim: the session ran, and the commands answered with the real thing.
if grep -q "claimed by runner" "$BS_T/A/prime.out" && grep -q "claimed by bob" "$BS_T/A/prime.out" \
    && grep -q "^lane pb " "$BS_T/A/status.out" && grep -q '"war_status"\|"result"\|Tickets' "$BS_T/A/mcp-status.out" \
    && grep -q "CT-ADR-0001" "$BS_T/A/context-adr.out" && grep -q '^brief:\|^# ' "$BS_T/A/start-fresh.out"; then
    bs_ok "the corpus and the commands ran" "$BS_COUNT answers, $BS_BYTES bytes: two claimants, lanes, a plan, an ADR, MCP replies"
else
    bs_fail "the corpus and the commands ran" "$(head -c 300 "$BS_T/A/prime.out")"
fi

# Claim: the clock moved 9 minutes and another TMPDIR change nothing.
BS_AB=$(bs_diff "$BS_T/A" "$BS_T/B")
if [[ -z "$BS_AB" ]]; then
    bs_ok "a moved clock changes no byte" "$BS_COUNT answers identical, clock +9 min and another TMPDIR"
else
    bs_fail "a moved clock changes no byte" "differ:$BS_AB; $(diff "$BS_T/A/${BS_AB%% *}.out" "$BS_T/B/${BS_AB%% *}.out" | head -n 6 | tr '\n' '|')"
fi
BS_AC=$(bs_diff "$BS_T/A" "$BS_T/C")
if [[ -z "$BS_AC" ]]; then
    bs_ok "a rerun changes no byte" "$BS_COUNT answers identical on a second run (another process, another hash seed)"
else
    bs_fail "a rerun changes no byte" "differ:$BS_AC; $(diff "$BS_T/A/${BS_AC%% *}.out" "$BS_T/C/${BS_AC%% *}.out" | head -n 6 | tr '\n' '|')"
fi

# Claim: the same command five times in one state agrees (the per-process hash
# seed differs per run; a map's order would show).
BS_SAME=1
for c in "view prime" "view prime --json" "status --verbose" "status --json" "view warrants" "check --json"; do
    /usr/bin/rm -rf "$BS_R"; /usr/bin/cp -a "$BS_SNAP" "$BS_R"
    BS_FIRST=$(cd "$BS_R" && "${BS_ENV[@]}" "$BS_WAR" $c </dev/null 2>&1 | sha256sum)
    for i in 1 2 3 4; do
        /usr/bin/rm -rf "$BS_R"; /usr/bin/cp -a "$BS_SNAP" "$BS_R"
        [[ "$(cd "$BS_R" && "${BS_ENV[@]}" "$BS_WAR" $c </dev/null 2>&1 | sha256sum)" == "$BS_FIRST" ]] || { BS_SAME=0; BS_BAD="$c"; }
    done
done
if [[ $BS_SAME -eq 1 ]]; then
    bs_ok "five runs of a command agree" "prime, prime --json, status --verbose, status --json, warrants, check --json x5"
else
    bs_fail "five runs of a command agree" "differs: $BS_BAD"
fi

# Claim: nothing prints an age in seconds.
if ! grep -hE '\b[0-9]+s ago|\b[0-9]+s left|expired [0-9]+s' "$BS_T"/A/*.out >/dev/null \
    && grep -hqE '\((<15m|[0-9]+[mhd]) ago' "$BS_T/A/prime.out"; then
    bs_ok "no age in seconds" "$(grep -ho 'claimed by [a-z]* ([^)]*)' "$BS_T/A/prime.out" | sort -u | head -n 2 | tr '\n' ';')"
else
    bs_fail "no age in seconds" "$(grep -hE '[0-9]+s ago' "$BS_T"/A/*.out | head -n 2)"
fi

# Claim: the lease's moving end is not listed (every command renews it).
if ! grep -q 'lease_until' "$BS_T/A/prime-json.out" "$BS_T/A/status-json.out"; then
    bs_ok "the lease end is not listed" "prime --json and status --json carry the claim, not its renewal"
else
    bs_fail "the lease end is not listed" "$(grep -h lease_until "$BS_T/A/prime-json.out" | head -n 1)"
fi

# Claim: create's one volatile part is the id it mints; the rest of the line is fixed.
/usr/bin/rm -rf "$BS_R"; /usr/bin/cp -a "$BS_SNAP" "$BS_R"
BS_C1=$(bs_w create "zz new" --test true | sed -E 's/^[tw]-[0-9a-f]+/w-ID/')
/usr/bin/rm -rf "$BS_R"; /usr/bin/cp -a "$BS_SNAP" "$BS_R"
BS_C2=$(cd "$BS_R" && "${BS_ENV[@]}" LD_PRELOAD="$BS_T/shim.so" PLANT_CLOCK_OFFSET=540 TMPDIR="$BS_T/tmpB" "$BS_WAR" create "zz new" --test true </dev/null 2>&1 | sed -E 's/^[tw]-[0-9a-f]+/w-ID/')
if [[ "$BS_C1" == "$BS_C2" && "$BS_C1" == "w-ID  zz new  (no items)" ]]; then
    bs_ok "create prints a fixed line around its id" "$BS_C1"
else
    bs_fail "create prints a fixed line around its id" "$BS_C1 | $BS_C2"
fi

# Refusal: the clock shim is live. Three days on, the claim ages (and the
# claims' stale marks) differ, so the equal answers above are not a dead shim.
BS_AD=$(bs_diff "$BS_T/A" "$BS_T/D")
if [[ "$BS_AD" == *prime* && "$(grep -c . "$BS_T/D/prime.out")" -gt 5 ]]; then
    bs_ok "the moved clock is seen by war" "three days on, these differ:$(printf ' %s' ${BS_AD}| cut -c1-90)"
else
    bs_fail "the moved clock is seen by war" "nothing differs three days on: '$BS_AD'"
fi

# Refusal: the comparison is not blind. Each planted volatile field is caught:
# a seconds age, a lease end, a temp path, a timestamp in the first line.
BS_PL="$BS_T/plant"; mkdir -p "$BS_PL/x" "$BS_PL/y"
BS_CAUGHT=0; BS_PLANTS=0
bs_plant() {  # NAME SED-EXPR FILE
    BS_PLANTS=$((BS_PLANTS + 1))
    /usr/bin/cp "$BS_T/A/$3.out" "$BS_PL/x/$3.out"
    sed -E "$2" "$BS_T/A/$3.out" >"$BS_PL/y/$3.out"
    if ! cmp -s "$BS_PL/x/$3.out" "$BS_PL/y/$3.out" && [[ -n "$(bs_diff "$BS_PL/x" "$BS_PL/y")" ]]; then
        BS_CAUGHT=$((BS_CAUGHT + 1))
    else
        printf 'not caught: %s\n' "$1"
    fi
    /usr/bin/rm -f "$BS_PL/x/$3.out" "$BS_PL/y/$3.out"
}
bs_plant "seconds age" 's/\(<15m ago/(47s ago/' prime
bs_plant "lease end" 's/"claims": \[/"lease_until_unix": 1796368064, "claims": [/' prime-json
bs_plant "temp path" "s#^(work in )#\\1/tmp/ow.XXXX/#" start-repeat
bs_plant "timestamp first line" '1s/^/2026-12-04T06:36:29Z /' status
if [[ $BS_CAUGHT -eq $BS_PLANTS && $BS_PLANTS -eq 4 ]]; then
    bs_ok "planted volatile fields are caught" "$BS_CAUGHT of $BS_PLANTS: seconds age, lease end, temp path, timestamp"
else
    bs_fail "planted volatile fields are caught" "$BS_CAUGHT of $BS_PLANTS"
fi
# Refusal: the seconds-age check goes red on the pre-fix wording.
if grep -qE '\b[0-9]+s ago' <<<"claimed by runner (47s ago)" && ! grep -qE '\b[0-9]+s ago' <<<"claimed by runner (<15m ago)"; then
    bs_ok "a seconds age is flagged" "47s ago is red; <15m ago is not"
else
    bs_fail "a seconds age is flagged" "the pattern does not separate them"
fi
