# shellcheck shell=bash
# Question routing (#515): whose questions stay, and who may answer them.
#
# Claims, each beside its refusal:
# - A question from a live harness session is listed; once that session's
#   process ends, its question is dropped and an answer to it is refused.
#   (The harness is a stand-in: a process whose argv[0] is `claude`.)
# - auto_after takes the recommended option and says it was automatic.
#   Refused: with no auto_after (the default) the same question waits.
# - A "for human" question is never answered automatically, and in
#   orchestrator mode an agent session cannot answer it without --owner.
#   With --owner it is answered, as the owner's.

echo "== questions: liveness, auto_after, for human (#515) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L416
l416_repo() { mkdir -p "$1"; f2_repo "$1"; [[ -n ${2:-} ]] && printf '%s\n' "$2" >>"$1/openwarrant.toml"; }
l416_qid() { grep -oE '^q-[0-9A-Z]{5}' <<<"$1" | head -1; }

# ── a dead asker's question is dropped ─────────────────────────────────────
R="$L416/live"; l416_repo "$R"
# The stand-in harness: orphaned, argv[0] `claude`; it asks, then idles.
(cd "$R" && "${F2_ENV[@]}" bash -c 'echo $$ >"$1/fake.pid"; exec -a claude bash -c '\''
    "$0" ask "Keep the old API?" --option yes --option no --timeout 1 >"$1/fake.out" 2>&1
    sleep 300 & echo $! >"$1/sleep.pid"; wait'\'' "$2" "$1"' _ "$L416" "$F2_WAR" &)
for _ in $(seq 1 300); do [[ -s "$L416/sleep.pid" ]] && break; sleep 0.1; done
L416_FAKE=$(cat "$L416/fake.pid" 2>/dev/null)
f2 "$R" orch questions; L416_BEFORE=$F2_OUT
L416_QID=$(l416_qid "$(cat "$L416/fake.out" 2>/dev/null)")
[[ -n $L416_FAKE ]] && kill "$L416_FAKE" 2>/dev/null
[[ -s "$L416/sleep.pid" ]] && kill "$(cat "$L416/sleep.pid")" 2>/dev/null
for _ in $(seq 1 50); do [[ -n $L416_FAKE && ! -e /proc/$L416_FAKE ]] && break; sleep 0.1; done
f2 "$R" orch questions; L416_AFTER=$F2_OUT
f2 "$R" orch answer "${L416_QID:-q-NONE0}" yes; L416_ANS_RC=$F2_RC; L416_ANS=$F2_OUT
if [[ -n $L416_QID && $L416_BEFORE == *"$L416_QID for any, from claude:pid-"* \
    && $L416_AFTER != *"$L416_QID"* && $L416_AFTER == *"no questions pending"* \
    && $L416_ANS_RC == 1 && $L416_ANS == answer.unknown:* ]]; then
    f2_ok "a dead asker's question is dropped" "listed while the claude stand-in (pid $L416_FAKE) lived; gone after; answer refused"
else
    f2_fail "a dead asker's question is dropped" "qid '$L416_QID' fake '$L416_FAKE'; before: $(tr '\n' '|' <<<"$L416_BEFORE"); after: $(tr '\n' '|' <<<"$L416_AFTER"); answer $L416_ANS_RC '$L416_ANS'"
fi

# ── auto_after: on takes the recommended option, off waits ─────────────────
R="$L416/auto"; l416_repo "$R" $'\n[questions]\nauto_after = "1s"'
f2 "$R" w ask "Use the cache?" --option yes --option no --recommended yes --timeout 6
L416_AUTO_RC=$F2_RC; L416_AUTO=$F2_OUT
f2 "$R" orch questions; L416_AUTO_MODE=$(head -1 <<<"$F2_OUT")
R="$L416/off"; l416_repo "$R"
f2 "$R" w ask "Use the cache?" --option yes --option no --recommended yes --timeout 3
L416_OFF_RC=$F2_RC; L416_OFF=$F2_OUT
if [[ $L416_AUTO_RC == 0 && $L416_AUTO == *"answer (automatic: the recommended option, unanswered in time): yes" \
    && $L416_AUTO_MODE == *"after 1s a \"for any\" question takes its recommended option" \
    && $L416_OFF_RC == 2 && $L416_OFF == *"no answer yet"* ]]; then
    f2_ok "auto_after takes the recommended option" "on: '$L416_AUTO'; off by default: waited, no answer"
else
    f2_fail "auto_after takes the recommended option" "on $L416_AUTO_RC '$L416_AUTO' mode '$L416_AUTO_MODE'; off $L416_OFF_RC '$L416_OFF'"
fi

# ── for human: never automatic, never the agent's alone ────────────────────
R="$L416/human"; l416_repo "$R" $'\n[questions]\nanswered_by = "orchestrator"\nauto_after = "1s"'
f2 "$R" w ask "Spend the budget?" --option yes --option no --recommended no --for human --timeout 3
L416_H_RC=$F2_RC; L416_HID=$(l416_qid "$F2_OUT")
# The orchestrator agent: a stand-in harness (argv[0] `claude`) runs war answer.
l416_agent() { # OUT ARGS...: war in R under a stand-in claude, orphaned
    local out=$1; shift
    /usr/bin/rm -f "$out" "$out.rc"
    (cd "$R" && "${F2_ENV[@]}" bash -c 'exec -a claude bash -c '\''"$@" >"$0" 2>&1; echo $? >"$0.rc"'\'' "$@"' _ "$out" "$F2_WAR" "$@" &)
    for _ in $(seq 1 600); do [[ -s "$out.rc" ]] && break; sleep 0.05; done
}
l416_agent "$L416/h1" questions
L416_HQ=$(cat "$L416/h1")
l416_agent "$L416/h2" answer "${L416_HID:-q-NONE0}" yes; L416_H2_RC=$(cat "$L416/h2.rc"); L416_H2=$(cat "$L416/h2")
l416_agent "$L416/h3" answer "${L416_HID:-q-NONE0}" yes --owner; L416_H3_RC=$(cat "$L416/h3.rc")
f2 "$R" w ask --wait "${L416_HID:-q-NONE0}" --timeout 3; L416_H4_RC=$F2_RC; L416_H4=$F2_OUT
if [[ $L416_H_RC == 2 && $L416_HQ == "mode orchestrator:"* && $L416_HQ == *"$L416_HID for human"* \
    && $L416_H2_RC == 1 && $L416_H2 == answer.needs-owner:* && $L416_H3_RC == 0 \
    && $L416_H4_RC == 0 && $L416_H4 == *"answer (from the owner): yes" ]]; then
    f2_ok "for human: no auto, owner only" "not automatic after 1s; the agent refused without --owner; with it, the owner's"
else
    f2_fail "for human: no auto, owner only" "ask $L416_H_RC; list $(head -2 <<<"$L416_HQ" | tr '\n' '|'); agent $L416_H2_RC '$L416_H2'; --owner $L416_H3_RC; wait $L416_H4_RC '$L416_H4'"
fi
