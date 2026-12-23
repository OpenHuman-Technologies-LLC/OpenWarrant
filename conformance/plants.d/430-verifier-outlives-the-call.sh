# shellcheck shell=bash
# A blind verifier that takes longer than its caller may wait (Argos 0.8
# trial 2: an agent slept 217 minutes guessing how long `war done` would take).
# `war done` waits only as long as the call may run (OPENWARRANT_CALL_LIMIT
# here); the verifier carries on detached, the next war command says when it
# has answered, and `war done` again records the verdict. A fake verifier
# stands in for a model.
#
# Each claim beside its refusal:
# - Past the limit, `war done` exits 2 `done.verifying` at once, and nothing
#   is recorded: the document stays taken. Refused: a still-running verdict
#   must not read as done.
# - The next war command says the verifier has answered, once.
# - `war done` again records the verdict without a second verifier run, and
#   a FAIL prints the verifier's whole reason, not a cut of it.
# - A verifier that died without a verdict is UNKNOWN, never FAIL.
# - The verifying reply names the time left and the lever, `war done <id>
#   --wait <secs>`; with it the call waits that long, past its limit
#   (alpha.20; trial 6: 127 `war done` steps, each re-reading the session).
# - A tree changed since the job started: the next `war done` stops the job
#   judging the old tree, its verifier process with it, and says so. Refused:
#   asking again over the same tree stops nothing.

echo "== a verifier that outlives the call: verifying, then the verdict =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L430
R="$L430/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L430/ctl"
f2_verify "$R" "$CTL"
l430_calls() { cat "$CTL/calls" 2>/dev/null || echo 0; }
# l430_answered: wait until a detached verifier has written its verdict.
l430_answered() {
    local i=0
    until compgen -G "$R/.git/ow/verify-jobs/*/result" >/dev/null || [[ $i -ge 200 ]]; do
        sleep 0.1; i=$((i + 1))
    done
}

# ── slow PASS: verifying, then the notice, then done ───────────────────────
f2 "$R" perf new "Downloads stream to disk" --owns 'dl/**' --done true
L430_A=$(f2_id "$F2_OUT")
f2_claim "$R/work/downloads-stream-to-disk.md" review "Does it stream?"
mkdir -p "$R/dl" && echo dl >"$R/dl/x.txt"
echo 4 >"$CTL/sleep"
L430_T0=$(date +%s)
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_A"
L430_V=$F2_OUT; L430_V_RC=$F2_RC; L430_SECS=$(( $(date +%s) - L430_T0 ))
L430_STILL=$( [[ -f "$R/work/downloads-stream-to-disk.md" ]] && echo yes )
l430_answered
f2 "$R" perf ls
L430_LS=$F2_OUT
f2 "$R" perf ls
L430_LS2=$F2_OUT
f2 "$R" perf done "$L430_A"
L430_D=$F2_OUT; L430_D_RC=$F2_RC
if [[ $L430_V_RC == 2 && "$L430_V" == "done.verifying: $L430_A: the blind verifier has run "* && $L430_SECS -lt 4 \
    && $L430_STILL == yes \
    && "$L430_LS" == *"$L430_A: the verifier has answered; \`war done $L430_A\` records it"* \
    && "$L430_LS2" != *"has answered"* \
    && $L430_D_RC == 0 && "$L430_D" == "$L430_A done"* && $(l430_calls) == 1 ]]; then
    f2_ok "verifying, then recorded" "exit 2 in ${L430_SECS}s, document kept; notice once; done with one verifier run"
else
    f2_fail "verifying, then recorded" "verifying: $L430_V_RC '$L430_V' (${L430_SECS}s, kept=$L430_STILL); ls: '$L430_LS' / '$L430_LS2'; done: $L430_D_RC '$L430_D'; calls $(l430_calls)"
fi

# ── slow FAIL: the whole reason ────────────────────────────────────────────
L430_WHY="Alt+Left and Alt+Right must go Back and Forward everywhere, but in session.rs on_key the URL field takes them first, so with the field focused Alt+Left moves the caret instead of going back; plan default 32 puts them before text entry"
printf '{"claims":[{"index":0,"verdict":"FAIL","reason":"%s"}]}\n' "$L430_WHY" >"$CTL/reply"
f2 "$R" perf new "URL field shortcuts" --owns 'url/**' --done true
L430_B=$(f2_id "$F2_OUT")
f2_claim "$R/work/url-field-shortcuts.md" review "Shortcuts?"
mkdir -p "$R/url" && echo u >"$R/url/x.txt"
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_B"
L430_FV_RC=$F2_RC
l430_answered
f2 "$R" perf done "$L430_B"
L430_F=$F2_OUT; L430_F_RC=$F2_RC
if [[ $L430_FV_RC == 2 && $L430_F_RC == 1 && "$L430_F" == *"done.review FAIL: verifier: $L430_WHY"* \
    && -f "$R/work/url-field-shortcuts.md" ]]; then
    f2_ok "a FAIL says why, whole" "exit 1 with the verifier's ${#L430_WHY}-character reason"
else
    f2_fail "a FAIL says why, whole" "verifying $L430_FV_RC; done: $L430_F_RC '$L430_F'"
fi
/usr/bin/rm -f "$CTL/reply" "$CTL/sleep"

# ── a verifier that dies: UNKNOWN, never FAIL ──────────────────────────────
f2 "$R" perf drop "$L430_B" "next case"
f2 "$R" perf new "Menu opens at the pointer" --owns 'menu/**' --done true
L430_C=$(f2_id "$F2_OUT")
f2_claim "$R/work/menu-opens-at-the-pointer.md" review "At the pointer?"
mkdir -p "$R/menu" && echo m >"$R/menu/x.txt"
echo 30 >"$CTL/sleep"
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_C"
L430_KV_RC=$F2_RC
L430_JOB=$(grep -l "$L430_C" "$R"/.git/ow/verify-jobs/*/label 2>/dev/null | head -1)
L430_PID=$(cat "${L430_JOB%/label}/pid" 2>/dev/null)
[[ -n $L430_PID ]] && kill -KILL "$L430_PID" 2>/dev/null
sleep 0.5
f2 "$R" perf done "$L430_C"
L430_K=$F2_OUT; L430_K_RC=$F2_RC
/usr/bin/rm -f "$CTL/sleep"
if [[ $L430_KV_RC == 2 && -n $L430_PID && $L430_K_RC == 2 \
    && "$L430_K" == "done.unknown: $L430_C done.review UNKNOWN: verifier: verifier job ended without a verdict"* ]]; then
    f2_ok "a dead verifier is UNKNOWN" "exit 2, 'verifier job ended without a verdict'; never FAIL"
else
    f2_fail "a dead verifier is UNKNOWN" "verifying $L430_KV_RC; pid '$L430_PID'; done: $L430_K_RC '$L430_K'"
fi

# ── the lever: the time left, and --wait ────────────────────────────────────
f2 "$R" perf drop "$L430_C" "next case"
f2 "$R" perf new "Search is incremental" --owns 'search/**' --done true
L430_W=$(f2_id "$F2_OUT")
f2_claim "$R/work/search-is-incremental.md" review "Incremental?"
mkdir -p "$R/search" && echo s >"$R/search/x.txt"
echo 3 >"$CTL/sleep"
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_W"
L430_WV=$F2_OUT; L430_WV_RC=$F2_RC
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_W" --wait 20
L430_WD=$F2_OUT; L430_WD_RC=$F2_RC
/usr/bin/rm -f "$CTL/sleep"
if [[ $L430_WV_RC == 2 && "$L430_WV" == "done.verifying: $L430_W: the blind verifier has run "*"s of at most 20s and carries on without you."$'\n'"\`war done $L430_W --wait "*"\` waits for the rest; give that command "*"s or more." \
    && $L430_WD_RC == 0 && "$L430_WD" == "$L430_W done"* ]]; then
    f2_ok "the reply names the lever; --wait waits" "time left and \`war done --wait\`; with it the 1s limit is passed and the verdict recorded"
else
    f2_fail "the reply names the lever; --wait waits" "verifying $L430_WV_RC '$L430_WV'; --wait $L430_WD_RC '$L430_WD'"
fi

# ── a changed tree stops the job judging the old one ───────────────────────
f2 "$R" perf new "Tabs restore on start" --owns 'tabs/**' --done true
L430_S=$(f2_id "$F2_OUT")
f2_claim "$R/work/tabs-restore-on-start.md" review "Restored?"
mkdir -p "$R/tabs" && echo one >"$R/tabs/x.txt"
echo 30 >"$CTL/sleep"
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_S"
L430_JOB=$(grep -l "$L430_S" "$R"/.git/ow/verify-jobs/*/label 2>/dev/null | head -1)
L430_P1=$(cat "${L430_JOB%/label}/pid" 2>/dev/null)
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_S"
L430_SAME=$F2_OUT
L430_ALIVE=$( [[ -n $L430_P1 ]] && kill -0 "$L430_P1" 2>/dev/null && echo yes )
# The verifier the job started: a child of the job, in a process group of its own.
L430_KIDS=$( [[ -n $L430_P1 ]] && ps -o pid= --ppid "$L430_P1" | tr -d ' ' | tr '\n' ' ')
echo two >"$R/tabs/x.txt"
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L430_S"
L430_NEW=$F2_OUT; L430_NEW_RC=$F2_RC
sleep 0.3
L430_GONE=$( [[ -n $L430_P1 ]] && ! kill -0 "$L430_P1" 2>/dev/null && echo yes )
L430_JOBS=$(grep -l "$L430_S" "$R"/.git/ow/verify-jobs/*/label 2>/dev/null | wc -l)
L430_KIDS_LEFT=""
for k in $L430_KIDS; do kill -0 "$k" 2>/dev/null && L430_KIDS_LEFT+="$k "; done
# Clean up the job still judging the new tree: it sleeps 30 s.
for j in $(grep -l "$L430_S" "$R"/.git/ow/verify-jobs/*/label 2>/dev/null); do
    p=$(cat "${j%/label}/pid" 2>/dev/null); [[ -n $p ]] && kill -KILL -- "-$p" 2>/dev/null
done
/usr/bin/rm -f "$CTL/sleep"
if [[ $L430_ALIVE == yes && "$L430_SAME" != *"previous tree was stopped"* \
    && $L430_NEW_RC == 2 && "$L430_NEW" == *"the job judging this document's previous tree was stopped"* \
    && $L430_GONE == yes && -n $L430_KIDS && -z $L430_KIDS_LEFT && $L430_JOBS == 1 ]]; then
    f2_ok "a changed tree stops the old job" "same tree: joined, still running; new tree: the old job and its verifier ($L430_KIDS) killed and said, one job left"
else
    f2_fail "a changed tree stops the old job" "pid '$L430_P1' alive-after-same '$L430_ALIVE' gone '$L430_GONE' verifier '$L430_KIDS' left '$L430_KIDS_LEFT' jobs $L430_JOBS; same '$L430_SAME'; new $L430_NEW_RC '$L430_NEW'"
fi
