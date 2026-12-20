# shellcheck shell=bash
# The meter (#532, FORMAT-2.0 §12.4): what a document cost, shown when a
# harness's record or the verifier says, and nowhere else.
#
# Each claim beside its refusal:
# - A Claude Code session's transcript gives `war done` one `usage:` line and
#   the closing event its totals; `war ls --usage` shows it on the taken
#   document. Counted from the take on, a repeated message once. Refused:
#   `war ls` without --usage never shows it; a message older than the take
#   is not counted.
# - A verifier's usage alone is shown, labelled as that.
# - Refused: with no transcript, a plain shell, a session that also holds
#   other work, or `[usage] record = false`, nothing is printed.
# - A soft `budget` is shown and closes over its bound. A hard one over it
#   refuses in one line (exit 1) and the work stays; a hard one that cannot be
#   read is UNKNOWN (exit 2); within it, it closes.
# - The message's content is never printed or recorded.

echo "== the meter: shown when recorded, never estimated (#532) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L421
R="$L421/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CC="$L421/claude"
mkdir -p "$CC/projects/p"

# l421 SESSION ARGS...: war under a stand-in Claude Code (argv[0] `claude`),
# its session SESSION, its transcripts under $CC. One stand-in process runs for
# the whole plant and takes commands from a fifo, so its leases stay live.
mkfifo "$L421/in"
(cd "$R" && "${F2_ENV[@]}" CLAUDE_CONFIG_DIR="$CC" bash -c 'echo $$ >"$0/pid"; exec -a claude bash -c '\''
    while IFS= read -r f; do . "$f"; done <"$0/in"'\'' "$0"' "$L421" &)
exec 7<>"$L421/in"
L421_N=0
l421() {
    local s=$1; shift
    L421_N=$((L421_N + 1))
    local o="$L421/out.$L421_N"
    { printf 'CLAUDE_CODE_SESSION_ID=%q ' "$s"; printf '%q ' "$F2_WAR" "$@"
      printf '>%q 2>&1 </dev/null; echo $? >%q\n' "$o" "$o.rc"; } >"$L421/cmd.$L421_N"
    printf '%s\n' "$L421/cmd.$L421_N" >&7
    for _ in $(seq 1 600); do [[ -s "$o.rc" ]] && break; sleep 0.05; done
    L421_RC=$(cat "$o.rc" 2>/dev/null || echo timeout)
    L421_OUT=$(cat "$o" 2>/dev/null)
    L421_HEAD=$(f2_head "$o")
}
# l421_msg SESSION MSGID WHEN TOKENS: one assistant message, as two lines.
l421_msg() {
    local at i; at=$(date -u -d "$3" +%Y-%m-%dT%H:%M:%S.500Z)
    for i in 1 2; do
        printf '{"type":"assistant","timestamp":"%s","message":{"id":"%s","model":"claude-x","content":"FIXTURE-SECRET","usage":{"input_tokens":%s,"output_tokens":1000,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}}}\n' \
            "$at" "$2" "$4"
    done >>"$CC/projects/p/$1.jsonl"
}
# l421_header FILE LINE: LINE put in FILE's header, above [done].
l421_header() { awk -v l="$2" '/^\[done\]$/{print l} {print}' "$1" >"$1.tmp" && /usr/bin/mv -f "$1.tmp" "$1"; }

# ── shown when recorded ────────────────────────────────────────────────────
l421_msg s1 old "-1 hour" 5000000
l421 s1 new "Metered work" --done true; L421_A=$(f2_id "$L421_OUT"); L421_NEW=$L421_OUT
l421_msg s1 m1 "+2 seconds" 181000
l421_header "$R/work/metered-work.md" 'budget = { tokens = 2e6, minutes = 60 }'
l421 s1 ls --usage; L421_LSU=$L421_OUT
l421 s1 ls; L421_LS=$L421_OUT
l421 s1 done; L421_DONE=$L421_HEAD; L421_DONE_RC=$L421_RC
f2 "$R" "" log "$L421_A"; L421_LOG=$F2_OUT
L421_WANT="usage: 182k tokens, <1m (budget 2M tokens, 1h)"
if [[ $L421_DONE_RC == 0 && "$L421_DONE" == "$L421_A done"$'\n'"$L421_WANT" && ${#L421_DONE} -le 200 \
    && "$L421_LSU" == *"$L421_A taken: Metered work; $L421_WANT"* && "$L421_LS" != *usage* && "$L421_LS" == *"$L421_A taken"* \
    && "$L421_LOG" == *"usage: tokens=182000 minutes=0"* ]]; then
    f2_ok "usage is shown when recorded" "done: '${L421_DONE//$'\n'/ | }'; ls --usage the same; ls without it; the event has it"
else
    f2_fail "usage is shown when recorded" "new '$L421_NEW'; done $L421_DONE_RC '$L421_DONE'; ls --usage '$L421_LSU'; ls '$L421_LS'; log '$L421_LOG'"
fi
L421_SECRET=$(printf '%s%s%s' "$L421_DONE" "$L421_LSU" "$L421_LOG" | grep -c FIXTURE-SECRET)
if [[ $L421_SECRET == 0 ]] && grep -q FIXTURE-SECRET "$CC/projects/p/s1.jsonl"; then
    f2_ok "message content is never read out" "no output or event holds it; the transcript does"
else
    f2_fail "message content is never read out" "$L421_SECRET lines hold it"
fi

# ── absent when unknown ────────────────────────────────────────────────────
l421 gone new "No transcript" --done true --owns 'a/**'; L421_B=$(f2_id "$L421_OUT")
l421 gone ls --usage; L421_B_LS=$L421_OUT
l421 gone done; L421_B_DONE=$L421_HEAD
f2 "$R" w new "A plain shell" --done true --owns 'b/**'; L421_C=$(f2_id "$F2_OUT")
f2 "$R" w done; L421_C_DONE=$F2_HEAD
l421 s2 new "One of two" --done true; L421_D=$(f2_id "$L421_OUT")
l421 s2 new "The other" --done true; L421_E=$(f2_id "$L421_OUT")
l421_msg s2 m1 "+2 seconds" 9000
l421 s2 done "$L421_D"; L421_D_DONE=$L421_HEAD
l421 s2 ls --usage; L421_E_LS=$L421_OUT
printf '\n[usage]\nrecord = false\n' >>"$R/openwarrant.toml"
l421 s2 done "$L421_E"; L421_E_DONE=$L421_HEAD
sed -i '/^\[usage\]$/d; /^record = false$/d' "$R/openwarrant.toml"
if [[ "$L421_B_DONE" == "$L421_B done" && "$L421_B_LS" == *"$L421_B taken"* && "$L421_B_LS" != *usage* && "$L421_C_DONE" == "$L421_C done" \
    && "$L421_D_DONE" == "$L421_D done" && "$L421_E_LS" == *"$L421_E taken: The other; usage: 10k tokens"* && "$L421_E_DONE" == "$L421_E done" ]]; then
    f2_ok "nothing when unknown" "no transcript, a shell, two items held, record = false: no line; one item held again: shown"
else
    f2_fail "nothing when unknown" "gone '$L421_B_DONE' ls '$L421_B_LS'; shell '$L421_C_DONE'; two '$L421_D_DONE' then '$L421_E_LS'; off '$L421_E_DONE'"
fi

# ── the verifier's alone ───────────────────────────────────────────────────
f2_verify "$R" "$L421/ctl"
# The meter is one document's; the plan review on the last close (429) is not.
printf '\n[plan]\nreview = false\n' >>"$R/openwarrant.toml"
f2_git "$R" commit -qam "plan review off: this plant reads one document's meter" >/dev/null
cat >"$L421/ctl/reply" <<'J'
{"type":"result","result":"{\"claims\":[{\"index\":0,\"verdict\":\"PASS\",\"reason\":\"ok\"}]}","total_cost_usd":0.41,"usage":{"input_tokens":4000,"output_tokens":200}}
J
f2 "$R" w new "Judged work" --done true --owns 'e/**'; L421_V=$(f2_id "$F2_OUT")
f2_claim "$R/work/judged-work.md" prove "it reads well" "Read it."
f2 "$R" w done; L421_V_DONE=$F2_HEAD
if [[ "$L421_V_DONE" == "$L421_V done"$'\n'"usage (verifier only): 4.2k tokens, \$0.41, <1m" ]]; then
    f2_ok "the verifier's usage, labelled" "'${L421_V_DONE#*$'\n'}'"
else
    f2_fail "the verifier's usage, labelled" "'$L421_V_DONE'"
fi

# ── budgets ────────────────────────────────────────────────────────────────
l421 s3 new "Over budget" --done true --owns 'f/**'; L421_O=$(f2_id "$L421_OUT")
l421_msg s3 m1 "+2 seconds" 181000
L421_OF="$R/work/over-budget.md"
l421_header "$L421_OF" 'budget = { tokens = 100000, hard = true }'
l421 s3 done; L421_HARD=$L421_OUT; L421_HARD_RC=$L421_RC
L421_KEPT=no; [[ -f $L421_OF ]] && L421_KEPT=yes
sed -i 's/^budget = .*/budget = { tokens = 100000 }/' "$L421_OF"
l421 s3 done; L421_SOFT=$L421_HEAD; L421_SOFT_RC=$L421_RC
f2 "$R" w new "Unread budget" --done true --owns 'g/**'; L421_U=$(f2_id "$F2_OUT")
l421_header "$R/work/unread-budget.md" 'budget = { tokens = 100000, hard = true }'
f2 "$R" w done; L421_UNK=$F2_OUT; L421_UNK_RC=$F2_RC
sed -i 's/^budget = .*/budget = { minutes = 60, hard = true }/' "$R/work/unread-budget.md"
f2 "$R" w done; L421_IN=$F2_HEAD
if [[ $L421_HARD_RC == 1 && "$L421_HARD" == "budget.over: $L421_O used 182k tokens of a hard 100k tokens" && $L421_KEPT == yes \
    && $L421_SOFT_RC == 0 && "$L421_SOFT" == "$L421_O done"$'\n'"usage: 182k tokens, <1m (budget 100k tokens)" \
    && $L421_UNK_RC == 2 && "$L421_UNK" == "budget.unknown: $L421_U "* && "$L421_IN" == "$L421_U done" ]]; then
    f2_ok "only a hard budget refuses" "'$L421_HARD'; soft: closed; unread: UNKNOWN; within it: closed"
else
    f2_fail "only a hard budget refuses" "hard $L421_HARD_RC '$L421_HARD' kept $L421_KEPT; soft $L421_SOFT_RC '$L421_SOFT'; unread $L421_UNK_RC '$L421_UNK'; within '$L421_IN'"
fi

exec 7>&-
L421_PID=$(cat "$L421/pid" 2>/dev/null)
[[ -n $L421_PID ]] && kill "$L421_PID" 2>/dev/null
true
