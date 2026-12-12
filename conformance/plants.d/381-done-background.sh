# shellcheck shell=bash
# #492: a long `[tickets] done_test` runs on in the background, and a later
# `war done` reports it. A slow fake test (sleep) under a 1 s threshold. Each
# claim beside its refusal:
#   with no history, war done waits the threshold, then answers `running` in
#   one line, refused (exit 2), the item not done; the run survives the call;
#   a repeat while it runs is the same one line;
#   after a fail, the repeat refuses with the end of the output, ticks nothing,
#   and journals the run;
#   once the last run took longer than the threshold, war done answers at once,
#   and --dry-run says it would;
#   after a pass, the repeat ticks at observed; a cached pass stays instant;
#   a killed run is UNKNOWN (ticket.check-lost), never a pass, and the next
#   war done runs it again;
#   two war done at once start one run, and both name it;
#   it renews the lease of the claim its war done held, never another
#   actor's, and stops when it ends;
#   below the threshold, and with `done_test_background = 0`, the answer is
#   the foreground one, byte for byte;
#   MCP `war_done` answers the same.

echo "== a long done_test runs on in the background (#492) =="
for v in OPENWARRANT_SESSION_ID KATANA_SESSION_ID OPENCODE_SESSION_ID OPENCODE CODEX_THREAD_ID CODEX_SESSION_ID \
         CLAUDE_CODE_SESSION_ID OPENWARRANT_ACTOR; do unset "$v"; done
DB_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$DB_T")
db_ok() { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
db_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
DB_WAR="$REPO_ROOT/${WAR#./}"
dbw() { env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u OPENWARRANT_VERBOSE OPENWARRANT_NO_PROJECTS=1 OPENWARRANT_ACTOR=plant-agent \
    "$DB_WAR" --root "$DB_R" "$@" </dev/null; }
db_id() { python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["id"])'; }
db_state() { dbw --json view show "$1" | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["ticket"]["state"])'; }
# Milliseconds on a monotonic clock (CLOCK_BOOTTIME), for durations: the wall
# clock (`date`) can be stepped backwards by NTP on a CI VM mid-test, which made
# a 2 s foreground run read as 1612 ms (#511). Wall time only where a run logs
# its own start, for the diagnostic.
db_ms() { if [[ -r /proc/uptime ]]; then awk '{printf "%d\n", $1 * 1000}' /proc/uptime; else date +%s%3N; fi; }
db_runs() { if [[ -f "$DB_T/count" ]]; then wc -l < "$DB_T/count" | tr -d ' '; else echo 0; fi; }
# The run record of the one background run, while there is one.
db_record() { ls "$DB_R"/.git/openwarrant/done-test/run-*.json 2>/dev/null | grep -v '\.result\.json$' | head -n 1; }
# Wait (at most 20 s) until no background run is going.
db_settle() { local n=0; while [[ -n "$(ps -eo args | grep -F -- "__done-test-run" | grep -F -- "$(basename "$DB_T")" | grep -v grep)" && $n -lt 1200 ]]; do sleep 0.1; n=$((n + 1)); done; }
DB_R="$DB_T/repo"; mkdir -p "$DB_R"; git -C "$DB_R" init -q .
# The test: counts its runs, prints a marker, sleeps, passes when `ok` exists
# (outside the work tree, so the tree, and so the cache key, stays put).
printf 'echo run >> "%s"\necho "slow test: the marker line"\nsleep 3\ntest -f "%s"\n' "$DB_T/count" "$DB_T/ok" > "$DB_T/slow.sh"
dbw init --format 1 --namespace DB >/dev/null 2>&1 || { printf 'PLANT SETUP FAILED: init\n' >&2; exit 9; }
printf '\n[tickets]\ndone_test = "sh %s"\ndone_test_background = 1\n' "$DB_T/slow.sh" >> "$DB_R/openwarrant.toml"
(cd "$DB_R" && git add -A && git -c user.name=plant -c user.email=plant@invalid -c commit.gpgsign=false commit -qm seed) \
    || { printf 'PLANT SETUP FAILED: commit\n' >&2; exit 9; }

# ---- no history: waits the threshold, then runs on ---------------------------------
DB_ID=$(dbw --json create "Slow" | db_id)
dbw start "$DB_ID" >/dev/null 2>&1
DB_0=$(db_ms); DB_OUT=$(dbw done "$DB_ID" 2>&1); DB_S=$?; DB_MS=$(( $(db_ms) - DB_0 ))
if [[ $DB_S -eq 2 && $(wc -l <<<"$DB_OUT") == 1 && $DB_MS -ge 1000 ]] \
    && grep -qE '^refused \(ticket\.check-running\): running \(r-[0-9a-f]{12}, .*\), war done '"$DB_ID"' again for the result$' <<<"$DB_OUT" \
    && [[ "$(db_state "$DB_ID")" != done && -n "$(db_record)" ]]; then
    db_ok "a first run waits, then runs on" "${DB_MS} ms, one line, exit 2, not done"
else
    db_fail "a first run waits, then runs on" "exit $DB_S, ${DB_MS} ms: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-240)"
fi
DB_RUN=$(grep -oE 'r-[0-9a-f]{12}' <<<"$DB_OUT")

# ---- it runs in the shared build slot ------------------------------------------------------
# Under load the runner may take a moment to reach the slot: look for 10 s.
for _ in $(seq 1 100); do [[ -f "$DB_R/.git/openwarrant/slots/build.0.json" ]] && break; sleep 0.1; done
DB_SLOT=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["pid"])' "$DB_R/.git/openwarrant/slots/build.0.json" 2>/dev/null)
DB_PID=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["pid"])' "$(db_record)" 2>/dev/null)
if [[ -n "$DB_SLOT" && "$DB_SLOT" == "$DB_PID" ]]; then
    db_ok "it holds the build slot" "the slot's holder is the run (pid $DB_PID)"
else
    db_fail "it holds the build slot" "slot holder '$DB_SLOT', run '$DB_PID'"
fi

# ---- a repeat while it runs: the same one line -----------------------------------------
DB_OUT=$(dbw done "$DB_ID" 2>&1); DB_S=$?
if [[ $DB_S -eq 2 && $(wc -l <<<"$DB_OUT") == 1 ]] && grep -qF "running ($DB_RUN" <<<"$DB_OUT" \
    && [[ "$(db_state "$DB_ID")" != done && $(db_runs) -le 1 ]]; then
    db_ok "a repeat while it runs" "one line naming $DB_RUN, nothing started again"
else
    db_fail "a repeat while it runs" "exit $DB_S, runs $(db_runs): $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-240)"
fi

# ---- after a fail: refused with the tail ------------------------------------------------
db_settle
DB_OUT=$(dbw done "$DB_ID" 2>&1); DB_S=$?
DB_J="$(tk "$DB_R/docs/tickets/$DB_ID/journal.jsonl")"
if [[ $DB_S -eq 2 ]] && grep -qF 'refused (ticket.check-failed)' <<<"$DB_OUT" && grep -qF 'last lines:' <<<"$DB_OUT" \
    && grep -qF 'slow test: the marker line' <<<"$DB_OUT" && grep -q '"type":"work.check_run"' "$DB_J" \
    && ! grep -q 'work.item_done' "$DB_J" && [[ -z "$(db_record)" ]]; then
    db_ok "a repeat after a fail" "ticket.check-failed with its last lines, journalled, nothing ticked"
else
    db_fail "a repeat after a fail" "exit $DB_S: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-300)"
fi

# ---- with history past the threshold: at once, and --dry-run says so ------------------------
: > "$DB_T/ok"
DB_DRY=$(dbw done --dry-run "$DB_ID" 2>&1)
# "At once" is measured against the run itself: the call returns well inside
# the last run's duration, which the test cannot beat (it sleeps 3 s).
DB_LAST=$(grep -oE 'last run [0-9]+s' <<<"$DB_DRY" | grep -oE '[0-9]+')
DB_0=$(db_ms); DB_OUT=$(dbw done "$DB_ID" 2>&1); DB_S=$?; DB_MS=$(( $(db_ms) - DB_0 ))
if [[ $DB_S -eq 2 && -n "$DB_LAST" && $DB_MS -lt $(( DB_LAST * 1000 / 2 )) ]] && grep -qF 'ticket.check-running' <<<"$DB_OUT" \
    && grep -qE 'at close: .*\(in the background: last run [0-9]+s, over 1s\)' <<<"$DB_DRY"; then
    db_ok "past the threshold, at once" "${DB_MS} ms; --dry-run: $(grep -o '(in the background[^)]*)' <<<"$DB_DRY")"
else
    db_fail "past the threshold, at once" "exit $DB_S, ${DB_MS} ms: $(tr '\n' '|' <<<"$DB_OUT$DB_DRY" | cut -c1-300)"
fi
DB_DRY=$(dbw done --dry-run "$DB_ID" 2>&1)
if grep -qE 'at close: .*\(running in the background \(r-[0-9a-f]{12}\)\)' <<<"$DB_DRY"; then
    db_ok "--dry-run names the running one" "$(grep -o 'running in the background ([^)]*)' <<<"$DB_DRY")"
else
    db_fail "--dry-run names the running one" "$(tr '\n' '|' <<<"$DB_DRY" | cut -c1-200)"
fi

# ---- after a pass: the repeat ticks; a cached pass is instant --------------------------------
db_settle
DB_OUT=$(dbw done "$DB_ID" 2>&1); DB_S=$?
if [[ $DB_S -eq 0 ]] && grep -qxF 'ticked at observed: default passed' <<<"$DB_OUT" && [[ "$(db_state "$DB_ID")" == done ]]; then
    db_ok "a repeat after a pass ticks" "observed, done"
else
    db_fail "a repeat after a pass ticks" "exit $DB_S: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-240)"
fi
DB_ID2=$(dbw --json create "Same tree" | db_id)
dbw start "$DB_ID2" >/dev/null 2>&1
DB_N=$(db_runs)
DB_0=$(db_ms); DB_OUT=$(dbw done "$DB_ID2" 2>&1); DB_S=$?; DB_MS=$(( $(db_ms) - DB_0 ))
if [[ $DB_S -eq 0 && $DB_MS -lt $(( DB_LAST * 1000 / 2 )) && $(db_runs) == "$DB_N" ]] && grep -qF 'tree unchanged' <<<"$DB_OUT"; then
    db_ok "a cached pass stays instant" "${DB_MS} ms, nothing ran"
else
    db_fail "a cached pass stays instant" "exit $DB_S, ${DB_MS} ms, runs $DB_N -> $(db_runs): $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-200)"
fi

# ---- a killed run is UNKNOWN, never a pass ---------------------------------------------------
echo a > "$DB_R/changed.txt"
DB_ID3=$(dbw --json create "Killed" | db_id)
dbw start "$DB_ID3" >/dev/null 2>&1
DB_OUT=$(dbw done "$DB_ID3" 2>&1)
DB_PID=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["pid"])' "$(db_record)" 2>/dev/null)
[[ -n "$DB_PID" ]] && kill -9 "$DB_PID" 2>/dev/null
sleep 0.3
DB_OUT=$(dbw done "$DB_ID3" 2>&1); DB_S=$?
DB_OUT2=$(dbw done "$DB_ID3" 2>&1); DB_S2=$?
if [[ -n "$DB_PID" && $DB_S -eq 2 ]] && grep -qF 'UNKNOWN (ticket.check-lost)' <<<"$DB_OUT" && ! grep -q 'ticked at\|default passed' <<<"$DB_OUT" \
    && [[ "$(db_state "$DB_ID3")" != done && $DB_S2 -eq 2 ]] && grep -qF 'ticket.check-running' <<<"$DB_OUT2"; then
    db_ok "a killed run is UNKNOWN" "ticket.check-lost, not done; the next war done runs it again"
else
    db_fail "a killed run is UNKNOWN" "pid '$DB_PID', exit $DB_S/$DB_S2: $(tr '\n' '|' <<<"$DB_OUT$DB_OUT2" | cut -c1-300)"
fi
db_settle; dbw done "$DB_ID3" >/dev/null 2>&1

# ---- two at once start one run ---------------------------------------------------------------
echo b > "$DB_R/changed.txt"
DB_ID4=$(dbw --json create "Twice" | db_id)
dbw start "$DB_ID4" >/dev/null 2>&1
DB_N=$(db_runs)
dbw done "$DB_ID4" >"$DB_T/c1" 2>&1 & DB_P1=$!
dbw done "$DB_ID4" >"$DB_T/c2" 2>&1 & DB_P2=$!
wait "$DB_P1" "$DB_P2"
db_settle
DB_A=$(grep -oE 'r-[0-9a-f]{12}' "$DB_T/c1"); DB_B=$(grep -oE 'r-[0-9a-f]{12}' "$DB_T/c2")
if [[ $(db_runs) == $((DB_N + 1)) && -n "$DB_A" && "$DB_A" == "$DB_B" ]]; then
    db_ok "two at once start one run" "one run ($DB_A), both named it"
else
    db_fail "two at once start one run" "runs $DB_N -> $(db_runs); $(tr '\n' '|' <"$DB_T/c1" | cut -c1-150) / $(tr '\n' '|' <"$DB_T/c2" | cut -c1-150)"
fi
DB_OUT=$(dbw done "$DB_ID4" 2>&1); DB_S=$?
[[ $DB_S -eq 0 ]] || db_fail "two at once: the result" "exit $DB_S: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-200)"

# ---- it keeps its claim's lease alive, and only its own ----------------------------------------
# A 3 s lease and a 6 s test: the run renews the lock of the claim its war done
# held, as heartbeat does; another actor's claim on another ticket is not touched,
# and the renewing stops with the run.
printf 'sleep 6\n' > "$DB_T/long.sh"
sed -i "s|^done_test = .*|done_test = \"sh $DB_T/long.sh\"\nclaim_lease_minutes = 0.05|" "$DB_R/openwarrant.toml"
echo l > "$DB_R/changed.txt"
DB_IDL=$(dbw --json create "Lease" | db_id)
DB_IDO=$(dbw --json create "Someone else's" | db_id)
dbw start "$DB_IDL" >/dev/null 2>&1
env -u SSH_AUTH_SOCK -u SSH_AGENT_PID OPENWARRANT_NO_PROJECTS=1 OPENWARRANT_ACTOR=other-agent "$DB_WAR" --root "$DB_R" start "$DB_IDO" </dev/null >/dev/null 2>&1
db_lock() { find "$DB_R/.git" "$DB_R/.openwarrant" -name "$1.lock" 2>/dev/null | head -n 1; }
db_mtime() { stat -c %Y "$(db_lock "$1")" 2>/dev/null; }
DB_O0=$(db_mtime "$DB_IDO")
DB_OUT=$(dbw done "$DB_IDL" 2>&1)
DB_L0=$(db_mtime "$DB_IDL")
sleep 4.5
DB_L1=$(db_mtime "$DB_IDL"); DB_O1=$(db_mtime "$DB_IDO")
db_settle
DB_L2=$(db_mtime "$DB_IDL"); sleep 2.5; DB_L3=$(db_mtime "$DB_IDL")
if grep -qF 'ticket.check-running' <<<"$DB_OUT" && [[ -n "$DB_L0" && -n "$DB_O0" && $DB_L1 -ge $((DB_L0 + 3)) \
    && "$DB_O1" == "$DB_O0" && "$DB_L3" == "$DB_L2" ]]; then
    db_ok "it keeps its own lease alive" "lock renewed ${DB_L0}->${DB_L1}; the other actor's untouched; stopped with the run"
else
    db_fail "it keeps its own lease alive" "own $DB_L0/$DB_L1/$DB_L2/$DB_L3, other $DB_O0/$DB_O1: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-160)"
fi
DB_OUT=$(dbw done "$DB_IDL" 2>&1); DB_S=$?
[[ $DB_S -eq 0 ]] || db_fail "the lease run's result" "exit $DB_S: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-200)"
sed -i -e '/^claim_lease_minutes/d' -e "s|^done_test = .*|done_test = \"sh $DB_T/slow.sh\"|" "$DB_R/openwarrant.toml"

# ---- MCP war_done answers the same -----------------------------------------------------------
echo c > "$DB_R/changed.txt"
DB_ID5=$(dbw --json create "Over MCP" | db_id)
{
    printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"plant","version":"1"}}}'
    printf '%s\n' '{"jsonrpc":"2.0","method":"notifications/initialized"}'
    printf '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"war_start","arguments":{"target":"%s","actor":"mcp-agent"}}}\n' "$DB_ID5"
    printf '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"war_done","arguments":{"target":"%s","actor":"mcp-agent"}}}\n' "$DB_ID5"
} > "$DB_T/tx"
DB_MCP=$(cd "$DB_R" && env -u SSH_AUTH_SOCK -u SSH_AGENT_PID OPENWARRANT_NO_PROJECTS=1 timeout 240 python3 "$REPO_ROOT/conformance/fixtures/mcp/drive.py" "$DB_WAR" "$DB_T/tx" 2>/dev/null)
db_settle
sed -i '/war_start/d' "$DB_T/tx"
DB_MCP2=$(cd "$DB_R" && env -u SSH_AUTH_SOCK -u SSH_AGENT_PID OPENWARRANT_NO_PROJECTS=1 timeout 240 python3 "$REPO_ROOT/conformance/fixtures/mcp/drive.py" "$DB_WAR" "$DB_T/tx" 2>/dev/null)
if grep -qF 'ticket.check-running' <<<"$DB_MCP" && grep -qF 'ticked at observed: default passed' <<<"$DB_MCP2"; then
    db_ok "war_done over MCP is the same" "running, then observed on the repeat"
else
    db_fail "war_done over MCP is the same" "$(cut -c1-200 <<<"$DB_MCP") / $(cut -c1-200 <<<"$DB_MCP2")"
fi

# ---- below the threshold, and off: the foreground answer -------------------------------------
# A fast test, the same failure then pass, answered with the threshold at its
# default and with `done_test_background = 0`; the outputs are the same bytes.
db_fast() { # db_fast DIR SETTING: a repository with a fast test; prints both answers
    DB_R="$DB_T/$1"; mkdir -p "$DB_R"; git -C "$DB_R" init -q .
    dbw init --format 1 --namespace DF >/dev/null 2>&1
    command rm -f "$DB_T/ok-flag"
    printf '\n[tickets]\ndone_test = "echo fast; test -f ../ok-flag"\n%s\n' "$2" >> "$DB_R/openwarrant.toml"
    (cd "$DB_R" && git add -A && git -c user.name=plant -c user.email=plant@invalid -c commit.gpgsign=false commit -qm seed)
    local id; id=$(dbw --json create "Fast" | db_id)
    dbw start "$id" >/dev/null 2>&1
    dbw done "$id" 2>&1; echo "exit $?"
    : > "$DB_T/ok-flag"
    dbw done "$id" 2>&1; echo "exit $?"
}
DB_ON=$(db_fast on "" | sed -E 's/[tw]-[0-9a-f]{4,}/ID/g')
DB_OFF=$(db_fast off "done_test_background = 0" | sed -E 's/[tw]-[0-9a-f]{4,}/ID/g')
if [[ "$DB_ON" == "$DB_OFF" ]] && grep -qF 'ticket.check-failed' <<<"$DB_ON" && grep -qxF 'ticked at observed: default passed' <<<"$DB_ON" \
    && ! grep -q 'running\|last lines' <<<"$DB_ON"; then
    db_ok "below the threshold, unchanged" "fail then pass, the same bytes as with it off"
else
    db_fail "below the threshold, unchanged" "$(diff <(echo "$DB_ON") <(echo "$DB_OFF") | head -n 6 | tr '\n' '|')"
fi
# Off, a slow test runs in the foreground: no running line, it waits for the result.
DB_R="$DB_T/off"
# The test logs each run's start and end (ms), outside the work tree, so a
# pass that came too soon says whether this command ran, when, and for how
# long (#511: once in CI it passed after 1379 ms).
printf 'echo "start $(date +%%s%%3N) $(cut -d\\  -f1 /proc/uptime) $$" >> "%s"\nsleep 2\necho "end $(date +%%s%%3N) $(cut -d\\  -f1 /proc/uptime) $$" >> "%s"\n' "$DB_T/off-runs" "$DB_T/off-runs" > "$DB_T/sleep2.sh"
sed -i "s|^done_test = .*|done_test = \"sh $DB_T/sleep2.sh\"|" "$DB_R/openwarrant.toml"
echo d > "$DB_R/changed.txt"
DB_ID6=$(dbw --json create "Off" | db_id)
dbw start "$DB_ID6" >/dev/null 2>&1
DB_PRE=$(cat "$DB_T/off-runs" 2>/dev/null | tr '\n' ',')
DB_0=$(db_ms); DB_OUT=$(dbw done "$DB_ID6" 2>&1); DB_S=$?; DB_MS=$(( $(db_ms) - DB_0 ))
if [[ $DB_S -eq 0 && $DB_MS -ge 2000 ]] && ! grep -q running <<<"$DB_OUT" && [[ -z "$(db_record)" ]]; then
    db_ok "off, it runs in the foreground" "${DB_MS} ms, ticked, no background run"
else
    db_fail "off, it runs in the foreground" "exit $DB_S, ${DB_MS} ms, done began at $DB_0; runs before done: [${DB_PRE}] all runs: [$(tr '\n' ',' < "$DB_T/off-runs" 2>/dev/null)] cached: [$(ls "$DB_R"/.git/openwarrant/done-test/ 2>/dev/null | tr '\n' ' ' | cut -c1-120)]: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-200)"
fi

# A done_test that takes the build slot itself runs inside the background
# run's place, not waiting on it: a pass, where waiting would time out UNKNOWN.
DB_R="$DB_T/on"
sed -i "s|^done_test = .*|done_test = \"$DB_WAR evidence run build -- true\"\ndone_test_timeout = 8|" "$DB_R/openwarrant.toml"
echo e > "$DB_R/changed.txt"
DB_ID7=$(dbw --json create "Nested slot" | db_id)
dbw start "$DB_ID7" >/dev/null 2>&1
DB_OUT=$(dbw done "$DB_ID7" 2>&1); DB_S=$?
if [[ $DB_S -eq 0 ]] && grep -qxF 'ticked at observed: default passed' <<<"$DB_OUT"; then
    db_ok "a nested slot runs at once" "war evidence run build inside the run: passed, not UNKNOWN"
else
    db_fail "a nested slot runs at once" "exit $DB_S: $(tr '\n' '|' <<<"$DB_OUT" | cut -c1-240)"
fi
