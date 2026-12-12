# shellcheck shell=bash
# Everyday output stays inside a byte budget (#467).
#
# Every byte a command prints is paid again on every later model turn (Argos
# v0.7 pair round: ~97% of tokens were cache reads), so a command that grows
# is a cost nobody chose. One scripted ticket-and-lane session, each command's
# stdout+stderr bytes measured, a compact table printed, and each command
# held to a budget. A budget is the issue's where the binary is under it. Target
# `-` means the issue named none (init, lane new): measured + ~10%. `status
# --verbose` in a ticket-only repository: target 1,500 (alpha.10 cleanup), held
# to measured + ~10%. `start --json` is held to the issue's 4,096 (compact, without what the
# brief and the packet say twice); a repeat `war start` by the same agent session
# to 400 (#477: parts it already gave are `unchanged (<digest8>)`). The plan rows
# (OW-ADR-0040: apply, apply again, show, a refused apply) are measured + ~10%, as
# are the two `running` answers of a done_test in the background (#492).
#
# Each claim beside its refusal:
# - Every command stays within its budget, over a `done` refused for an
#   outside path with 500 planted files (the list is capped, not 500 names).
# - Refused: a synthetic output past a budget is flagged (the check can go
#   red), and the 500-path refusal names a few paths, not all of them.

echo "== everyday output stays inside a byte budget (#467) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
BG_WAR="$REPO_ROOT/${WAR#./}"
bg_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
bg_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
BG_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$BG_T")
BG_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1
    OPENWARRANT_SESSION_ID=plant-370)
BG_R="$BG_T/repo"
BG_ROWS=()
BG_OVER=0
bg_in() { (cd "$BG_R" && "${BG_ENV[@]}" "$@" </dev/null 2>&1); }
# bg_over BYTES BUDGET: true when the output is past its budget.
bg_over() { [[ "$1" -gt "$2" ]]; }
# bg_run NAME BUDGET TARGET CMD...: run, record bytes (stdout+stderr), judge.
bg_run() {
    local name=$1 budget=$2 target=$3; shift 3
    bg_in "$@" >"$BG_T/out" 2>&1
    local bytes; bytes=$(wc -c <"$BG_T/out")
    cp "$BG_T/out" "$BG_T/last"
    local verdict=ok
    if bg_over "$bytes" "$budget"; then verdict=OVER; BG_OVER=$((BG_OVER + 1)); fi
    BG_ROWS+=("$(printf '%-26s %7s %7s %7s  %s' "$name" "$bytes" "$budget" "$target" "$verdict")")
}

mkdir -p "$BG_R/src/api" "$BG_R/src/db" && echo a >"$BG_R/src/api/a.rs" && echo d >"$BG_R/src/db/d.rs"
(cd "$BG_R" && "${BG_ENV[@]}" git init -q -b main) || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }

#            name                     budget target
bg_run "init"                           475     -  "$BG_WAR" init --format 1
bg_run "lane new api"                   200     -  "$BG_WAR" plan lane new api --paths 'src/api/**'
bg_run "lane new db"                    200     -  "$BG_WAR" plan lane new db --paths 'src/db/**'
bg_run "create (2 items, test)"         200   200  "$BG_WAR" create "api one" --lane api --item "do a" --item "do b" --test true
BG_ID=$(awk '{print $1; exit}' "$BG_T/last")
bg_run "create (db, 1 item, test)"      200   200  "$BG_WAR" create "db one" --lane db --item "do c" --test true
[[ "$BG_ID" == [tw]-* ]] || { printf 'PLANT SETUP FAILED: create said: %s\n' "$(head -c 200 "$BG_T/last")" >&2; exit 9; }
(cd "$BG_R" && "${BG_ENV[@]}" git add -A && "${BG_ENV[@]}" git commit -qm seed) >/dev/null 2>&1
bg_run "start --lane"                  2048  2048  "$BG_WAR" start --lane api
grep -q "^claimed by runner" "$BG_T/last" || { printf 'PLANT SETUP FAILED: start said: %s\n' "$(head -c 200 "$BG_T/last")" >&2; exit 9; }

bg_run "repeat start --lane api"        400   400  "$BG_WAR" start --lane api
BG_REPEAT=$(cat "$BG_T/last")

# 500 files outside the lane; the refusal must not list them all.
for i in $(seq 1 500); do echo "$i" >"$BG_R/new$i.txt"; done
bg_run "done (refused, 500 paths)"     1536  1536  "$BG_WAR" done --note x
BG_REF=$(cat "$BG_T/last")
rm -f "$BG_R"/new*.txt
bg_run "done (pass)"                    400   400  "$BG_WAR" done --note "did it"
BG_PASS=$(cat "$BG_T/last")
bg_run "status"                        1536  1536  "$BG_WAR" status
bg_run "status --verbose"              1070  1500  "$BG_WAR" status --verbose
bg_run "view prime"                    2560  2560  "$BG_WAR" view prime
bg_run "start --json"                  4096  4096  "$BG_WAR" start --lane db --json
# The MCP prefix (#494): the server's initialize reply (its instructions) and the
# default tools/list, each a line of JSON-RPC a client caches behind everything
# else. Measured at 1,195 and 5,664 bytes; held to measured + ~4%.
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"plant","version":"0"}}}' \
    '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
    '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}' >"$BG_T/mcp.jsonl"
bg_mcp() { python3 "$REPO_ROOT/conformance/fixtures/mcp/drive.py" "$BG_WAR" "$BG_T/mcp.jsonl" | sed -n "$1p"; }
bg_run "mcp initialize"                1250     -  bash -c "$(declare -f bg_mcp); BG_WAR='$BG_WAR' BG_T='$BG_T' REPO_ROOT='$REPO_ROOT' bg_mcp 1"
bg_run "mcp tools/list"                5900     -  bash -c "$(declare -f bg_mcp); BG_WAR='$BG_WAR' BG_T='$BG_T' REPO_ROOT='$REPO_ROOT' bg_mcp 2"
BG_TL=$(cat "$BG_T/last")

# A plan (OW-ADR-0040, #495): two lanes beside the two above, applied in one
# call; again (nothing new); shown; and refused for checks with no test.
mkdir -p "$BG_R/src/pa" "$BG_R/src/pb" "$BG_R/docs/plans"
bg_plan() {  # bg_plan NAME LANE-PREFIX RUN-LINE
    printf -- '---\nformat: openwarrant/1.0\nprofile: plan\n---\n# %s\n\n' "$1"
    printf '## L-%sa · lane — plan lane a\npaths: src/%sa/**\n\n- [ ] a one (i-a01)\n- [ ] a two (i-a02, after i-a01)\n\n' "$2" "$2"
    printf '## L-%sb · lane — plan lane b\npaths: src/%sb/**\n\n- [ ] b one (i-b01)\n\n' "$2" "$2"
    printf '## CHK-a · check — a holds\n%bevaluates i-a01, i-a02\n\n## CHK-b · check — b holds\n%bevaluates i-b01\n' "$3" "$3"
}
bg_plan p p 'run: true\n' >"$BG_R/docs/plans/p.md"
bg_plan q q '' >"$BG_R/docs/plans/q.md"
bg_run "lane apply (plan, 2 lanes)"     224     -  "$BG_WAR" plan lane apply p
bg_run "lane apply (again)"             224     -  "$BG_WAR" plan lane apply p
BG_AGAIN=$(cat "$BG_T/last")
bg_run "lane show (plan)"               336     -  "$BG_WAR" plan lane show p
bg_run "lane apply (refused)"           288     -  "$BG_WAR" plan lane apply q
BG_PLANREF=$(cat "$BG_T/last")

# A done_test past its threshold (#492): the call that starts it and a repeat
# while it runs are one line each. Measured + ~10%.
printf '\n[tickets]\ndone_test = "sleep 3"\ndone_test_background = 1\n' >>"$BG_R/openwarrant.toml"
BG_BID=$(bg_in "$BG_WAR" create "background one" | awk '{print $1; exit}')
bg_in "$BG_WAR" start "$BG_BID" >/dev/null 2>&1
bg_run "done (running)"                 120     -  "$BG_WAR" done "$BG_BID"
BG_BG=$(cat "$BG_T/last")
bg_run "done (repeat, running)"         120     -  "$BG_WAR" done "$BG_BID"
BG_BG2=$(cat "$BG_T/last")
# Let the run finish before the scratch goes (at most 10 s).
for _ in $(seq 1 100); do
    [[ -n "$(ps -eo args | grep -F -- "__done-test-run" | grep -F -- "$(basename "$BG_T")")" ]] || break
    sleep 0.1
done

printf '%-26s %7s %7s %7s  %s\n' command bytes budget target verdict
printf '%s\n' "${BG_ROWS[@]}"

# Claim: the session ran as scripted (the table measures the real thing).
if [[ "$BG_REF" == *"lane.outside-paths"* && "$BG_REF" == *"500 in all"* && "$BG_PASS" == done\ * ]]; then
    bg_ok "the session ran as scripted" "outside-path refusal over 500 files, then a passing done"
else
    bg_fail "the session ran as scripted" "refused: $(head -c 160 <<<"$BG_REF") | pass: $(head -c 100 <<<"$BG_PASS")"
fi

# Claim: the background rows measured the real thing: two running lines.
if [[ "$BG_BG" == *"ticket.check-running"* && "$BG_BG2" == *"ticket.check-running"* ]]; then
    bg_ok "the background rows ran as scripted" "running, then running again"
else
    bg_fail "the background rows ran as scripted" "$(head -c 160 <<<"$BG_BG") | $(head -c 160 <<<"$BG_BG2")"
fi

# Claim: the plan rows measured the real thing: applied, then nothing new, then refused.
if [[ "$BG_AGAIN" == *"applied, nothing new"* && "$BG_PLANREF" == *"plan.check-untested"* ]]; then
    bg_ok "the plan rows ran as scripted" "applied once, nothing new again, refused without tests"
else
    bg_fail "the plan rows ran as scripted" "again: $(head -c 120 <<<"$BG_AGAIN") | refused: $(head -c 120 <<<"$BG_PLANREF")"
fi

# Claim: every command inside its budget.
if [[ $BG_OVER -eq 0 ]]; then
    bg_ok "every command inside its budget" "${#BG_ROWS[@]} commands measured"
else
    bg_fail "every command inside its budget" "$BG_OVER over: $(printf '%s\n' "${BG_ROWS[@]}" | grep ' OVER$' | awk '{print $1,$2,$3,$4,$5}' | head -n 3 | tr '\n' '|')"
fi

# Claim: the repeat is the one-line parts, not the brief again.
if [[ "$BG_REPEAT" == *"unchanged ("* && "$BG_REPEAT" != *"## To do"* ]]; then
    bg_ok "a repeat start says unchanged" "$(head -n 1 <<<"$BG_REPEAT")"
else
    bg_fail "a repeat start says unchanged" "$(head -c 200 <<<"$BG_REPEAT")"
fi

# Refusal: the list is capped, not 500 names.
if [[ "$BG_REF" == *"and 490 more"* && "$BG_REF" != *new499.txt* && "$BG_REF" != *new250.txt* ]]; then
    bg_ok "the path list is capped" "10 names and 'and 490 more', not 500"
else
    bg_fail "the path list is capped" "$(head -c 300 <<<"$BG_REF")"
fi

# Claim: the tools/list row measured the real reply: seven tools, no count in it.
if [[ "$BG_TL" == *'"war_start"'* && "$BG_TL" == *'"war_done"'* && "$BG_TL" != *'war_sign"'* ]]; then
    bg_ok "the tools/list row is the real reply" "$(wc -c <<<"$BG_TL" | tr -d ' ') bytes, war_start and war_done, no signing tool"
else
    bg_fail "the tools/list row is the real reply" "$(head -c 200 <<<"$BG_TL")"
fi

# Refusal: the budget check goes red on an oversized output, and stays green on one inside.
BG_BIG=$(head -c 5000 /dev/zero | wc -c)
if bg_over "$BG_BIG" 1536 && ! bg_over 1536 1536 && bg_over 4097 4096; then
    bg_ok "an oversized output is flagged" "5000 B over 1536, 4097 over 4096; at the budget passes"
else
    bg_fail "an oversized output is flagged" "bg_over does not separate over from within"
fi
