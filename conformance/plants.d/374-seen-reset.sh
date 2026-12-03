# shellcheck shell=bash
# After the harness compacts its context, the next call is full (#484).
#
# A repeat `war status` by one session prints `unchanged (<digest>)`. Once the
# harness has compacted, the model no longer holds what was printed, so the
# plugin runs `war admin seen --reset` and the next call must print in full.
#
# Each claim beside its refusal:
# - After `--reset`, the next status is the full answer.
#   Refused: with no reset, the next status is `unchanged`.
# - A reset by another session does not touch this one.
# - A reset with no record is silent and exits 0.
# - `war admin cleanup --apply` removes records untouched for over 7 days.
#   Refused: a recent record stays, and the dry run removes nothing.
# - The Claude Code hook (matcher `compact`) resets the session named on its
#   stdin; with no session on stdin it does nothing.

echo "== a reset makes the next call full; pruning removes only old records (#484) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
SR_WAR="$REPO_ROOT/${WAR#./}"
sr_ok()   { printf 'ok    %-40s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
sr_fail() { printf 'FAIL  %-40s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
SR_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$SR_T")
SR_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
# sr_as SESSION ARGS...: war as that agent session, in the fixture.
sr_as() { local s=$1; shift; (cd "$SR_T/repo" && "${SR_ENV[@]}" OPENWARRANT_SESSION_ID="$s" "$SR_WAR" "$@" </dev/null 2>&1); }
mkdir -p "$SR_T/repo" && git -C "$SR_T/repo" init -q -b main \
    && (cd "$SR_T/repo" && "${SR_ENV[@]}" "$SR_WAR" init --done-test true >/dev/null 2>&1; "${SR_ENV[@]}" git add -A \
        && "${SR_ENV[@]}" git commit -qm seed) >/dev/null 2>&1
[[ -f "$SR_T/repo/openwarrant.toml" ]] || { printf 'PLANT SETUP FAILED: fixture\n' >&2; exit 9; }
SR_SEEN="$SR_T/repo/.git/openwarrant/seen"

# ---- a repeat is a delta; a reset makes the next call full ---------------------------
SR_FIRST=$(sr_as sess-a status)
SR_AGAIN=$(sr_as sess-a status)
if [[ -n "$SR_FIRST" && "$SR_FIRST" != *unchanged* && "$SR_AGAIN" == "status: unchanged ("* ]]; then
    sr_ok "with no reset the next call is a delta" "${#SR_FIRST} bytes, then ${#SR_AGAIN}"
else
    sr_fail "with no reset the next call is a delta" "$(head -c 160 <<<"$SR_AGAIN" | tr '\n' '|')"
fi
sr_as sess-b status >/dev/null
SR_OUT=$(sr_as sess-b admin seen --reset); SR_RC=$?
SR_OTHER=$(sr_as sess-a status)
if [[ $SR_RC -eq 0 && "$SR_OTHER" == "status: unchanged ("* ]]; then
    sr_ok "a reset in another session spares this one" "sess-a still unchanged after sess-b reset"
else
    sr_fail "a reset in another session spares this one" "rc=$SR_RC $(head -c 160 <<<"$SR_OTHER" | tr '\n' '|')"
fi
SR_OUT=$(sr_as sess-a admin seen --reset); SR_RC=$?
SR_AFTER=$(sr_as sess-a status)
if [[ $SR_RC -eq 0 && -z "$SR_OUT" && "$SR_AFTER" == "$SR_FIRST" ]]; then
    sr_ok "after a reset the next call is full" "silent, exit 0, status ${#SR_AFTER} bytes again"
else
    sr_fail "after a reset the next call is full" "rc=$SR_RC out=$SR_OUT $(head -c 160 <<<"$SR_AFTER" | tr '\n' '|')"
fi
SR_OUT=$(sr_as sess-none admin seen --reset); SR_RC=$?
SR_NOENV=$(cd "$SR_T/repo" && "${SR_ENV[@]}" "$SR_WAR" admin seen --reset </dev/null 2>&1; echo "rc=$?")
if [[ $SR_RC -eq 0 && -z "$SR_OUT" && "$SR_NOENV" == "rc=0" ]]; then
    sr_ok "a reset with no record is silent" "exit 0, no output, with and without a session"
else
    sr_fail "a reset with no record is silent" "rc=$SR_RC out=$SR_OUT noenv=$SR_NOENV"
fi

# ---- the Claude Code hook ------------------------------------------------------------
SR_HOOK="$REPO_ROOT/.claude/hooks/reset-seen.sh"
sr_hook() { # JSON: the hook's stdin, in the fixture
    (cd "$SR_T/repo" && PATH="$(dirname "$SR_WAR"):$PATH" "${SR_ENV[@]}" bash "$SR_HOOK" <<<"$1" 2>&1)
}
# The session id Claude Code sends is the one `war` reads from CLAUDE_CODE_SESSION_ID.
sr_cc() { (cd "$SR_T/repo" && "${SR_ENV[@]}" CLAUDE_CODE_SESSION_ID=cc-1 "$SR_WAR" "$@" </dev/null 2>&1); }
sr_cc status >/dev/null
SR_CC2=$(sr_cc status)
SR_H1=$(sr_hook '{"session_id":"cc-other","cwd":"'"$SR_T/repo"'","source":"compact"}')
SR_CC3=$(sr_cc status)
SR_H2=$(sr_hook '{"cwd":"'"$SR_T/repo"'","source":"compact"}')
SR_CC4=$(sr_cc status)
SR_H3=$(sr_hook '{"session_id":"cc-1","cwd":"'"$SR_T/repo"'","source":"compact"}')
SR_CC5=$(sr_cc status)
if [[ "$SR_CC2" == "status: unchanged ("* && "$SR_CC3" == "status: unchanged ("* && "$SR_CC4" == "status: unchanged ("* \
    && -z "$SR_H1$SR_H2$SR_H3" && "$SR_CC5" == "$SR_FIRST" ]]; then
    sr_ok "the compact hook resets its own session" "another session or none on stdin: unchanged; cc-1: full"
else
    sr_fail "the compact hook resets its own session" "$(head -c 100 <<<"$SR_CC3" | tr '\n' '|') / $(head -c 100 <<<"$SR_CC4" | tr '\n' '|') / $(head -c 100 <<<"$SR_CC5" | tr '\n' '|')"
fi
if grep -q '"matcher": "compact"' "$REPO_ROOT/.claude/hooks/hooks.json" \
    && grep -q 'reset-seen.sh' "$REPO_ROOT/.claude/hooks/hooks.json" \
    && cmp -s "$REPO_ROOT/.opencode/plugins/war-annotate/server.js" "$REPO_ROOT/crates/openwarrant-cli/templates/opencode-annotate.js" \
    && grep -q 'session.compaction.ended' "$REPO_ROOT/.opencode/plugins/war-annotate/server.js"; then
    sr_ok "both plugins are wired to compaction" "hooks.json matcher compact; opencode plugin on session.compaction.ended, template identical"
else
    sr_fail "both plugins are wired to compaction" "hooks.json or the opencode plugin lacks the compaction hook, or the template differs"
fi

# ---- pruning removes only old records ------------------------------------------------
sr_as sess-old status >/dev/null
sr_as sess-new status >/dev/null
SR_OLDF=""; SR_REC=()
for f in "$SR_SEEN"/*.json; do
    [[ -e "$f" ]] || continue
    SR_REC[${#SR_REC[@]}]=$f
done
# Age every record but one; the one left stays recent.
SR_KEEP=${SR_REC[0]}
for f in "${SR_REC[@]:1}"; do touch -d '10 days ago' "$f"; SR_OLDF="$SR_OLDF $f"; done
SR_N=${#SR_REC[@]}
SR_DRY=$(cd "$SR_T/repo" && "${SR_ENV[@]}" "$SR_WAR" admin cleanup </dev/null 2>&1)
SR_AFTER_DRY=$(ls "$SR_SEEN"/*.json 2>/dev/null | wc -l)
if [[ $SR_N -ge 3 && $SR_AFTER_DRY -eq $SR_N && "$SR_DRY" == *"stale seen record(s)"* ]]; then
    sr_ok "a dry run names the old records, removes none" "$SR_N records, $((SR_N - 1)) old, all still there"
else
    sr_fail "a dry run names the old records, removes none" "n=$SR_N after=$SR_AFTER_DRY $(head -c 200 <<<"$SR_DRY" | tr '\n' '|')"
fi
(cd "$SR_T/repo" && "${SR_ENV[@]}" "$SR_WAR" admin cleanup --apply </dev/null >/dev/null 2>&1)
SR_LEFT=$(ls "$SR_SEEN"/*.json 2>/dev/null | wc -l)
if [[ $SR_LEFT -eq 1 && -f "$SR_KEEP" ]]; then
    sr_ok "cleanup removes only records older than 7 days" "$((SR_N - 1)) old removed, the recent one kept"
else
    sr_fail "cleanup removes only records older than 7 days" "left=$SR_LEFT keep=$([[ -f $SR_KEEP ]] && echo present || echo gone)"
fi
