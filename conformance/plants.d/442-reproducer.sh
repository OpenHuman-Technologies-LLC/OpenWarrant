# shellcheck shell=bash
# A verifier's FAIL may leave a reproducer: a script that exits non-zero while
# the failure holds (alpha.20; Argos 0.8 trial 6: one claim failed five times
# in a row, each a new verifier session, two re-reporting a defect already
# known). A fake verifier stands in for a model.
#
# Each claim beside its refusal:
# - The FAIL's reply names the script for the worker to run; the result
#   event keeps it as `ext.reproduce` lines.
# - While it still fails, `war done` says so and does not ask the verifier.
# - Once it passes, the verifier is asked again and judges: a script never
#   passes a claim.
# - Refused: a FAIL that left no script goes to the verifier again.

echo "== a FAIL's reproducer: run before the verifier is asked again =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L442
R="$L442/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L442/ctl"
f2_verify "$R" "$CTL"
l442_calls() { cat "$CTL/calls" 2>/dev/null || echo 0; }

f2 "$R" s1 new "Text is new" --owns 'r/**' --done true
L442_A=$(f2_id "$F2_OUT")
f2_claim "$R/work/text-is-new.md" prove "r/x.txt says new" "Read it."
mkdir -p "$R/r" && echo old >"$R/r/x.txt"
printf '{"claims":[{"index":0,"verdict":"FAIL","reason":"r/x.txt says old","reproduce":"grep -q new r/x.txt"}]}\n' >"$CTL/reply"
f2 "$R" s1 done "$L442_A"
L442_F=$F2_OUT; L442_F_RC=$F2_RC; L442_F_CALLS=$(l442_calls)
L442_SH=".git/ow/repro/$L442_A-done.prove_0_.sh"
L442_SH_RC=$(cd "$R" && sh "$L442_SH" >/dev/null 2>&1; echo $?)
L442_EV=$(f2_git "$R" log --format=%B "refs/ow/$L442_A" | grep -c '^ext.reproduce: grep -q new r/x.txt$')
f2 "$R" s1 done "$L442_A"
L442_S=$F2_OUT; L442_S_RC=$F2_RC; L442_S_CALLS=$(l442_calls)
if [[ $L442_F_RC == 1 && "$L442_F" == "done.fail: $L442_A done.prove[0] FAIL: verifier: r/x.txt says old"$'\n'"reproduce: sh $L442_SH exits non-zero while it fails"* \
    && $L442_F_CALLS == 1 && $L442_SH_RC == 1 && $L442_EV -ge 1 \
    && $L442_S_RC == 1 && "$L442_S" == "done.fail: $L442_A done.prove[0] FAIL: still reproduces (sh $L442_SH exits non-zero); it failed as: r/x.txt says old"* \
    && $L442_S_CALLS == 1 ]]; then
    f2_ok "a FAIL's script, given and run first" "named in the reply, kept in the event; while it fails, FAIL again with no verifier run"
else
    f2_fail "a FAIL's script, given and run first" "fail $L442_F_RC '$L442_F' (calls $L442_F_CALLS, script rc $L442_SH_RC, event lines $L442_EV); again $L442_S_RC '$L442_S' (calls $L442_S_CALLS)"
fi

# ── fixed: the verifier is asked again, and it judges ──────────────────────
echo new >"$R/r/x.txt"
/usr/bin/rm -f "$CTL/reply"
f2 "$R" s1 done "$L442_A"
L442_P=$F2_OUT; L442_P_RC=$F2_RC; L442_P_CALLS=$(l442_calls)
if [[ $L442_P_RC == 0 && "$L442_P" == "$L442_A done"* && $L442_P_CALLS == 2 ]]; then
    f2_ok "a passing script asks the verifier" "the verifier ran again and its PASS closed it"
else
    f2_fail "a passing script asks the verifier" "$L442_P_RC '$L442_P' (calls $L442_P_CALLS)"
fi

# ── refused: a FAIL with no script goes to the verifier again ──────────────
f2 "$R" s1 new "Menu is new" --owns 'm/**' --done true
L442_B=$(f2_id "$F2_OUT")
f2_claim "$R/work/menu-is-new.md" prove "m/x.txt says new" "Read it."
mkdir -p "$R/m" && echo old >"$R/m/x.txt"
printf '{"claims":[{"index":0,"verdict":"FAIL","reason":"m/x.txt says old"}]}\n' >"$CTL/reply"
f2 "$R" s1 done "$L442_B"
L442_N1=$F2_OUT; L442_N1_CALLS=$(l442_calls)
f2 "$R" s1 done "$L442_B"
L442_N2=$F2_OUT; L442_N2_RC=$F2_RC; L442_N2_CALLS=$(l442_calls)
/usr/bin/rm -f "$CTL/reply"
if [[ "$L442_N1" != *"reproduce:"* && $L442_N2_RC == 1 && "$L442_N2" == *"FAIL: verifier: m/x.txt says old"* \
    && $L442_N2_CALLS == $((L442_N1_CALLS + 1)) ]]; then
    f2_ok "no script: the verifier again" "no reproducer named; the next done asked the verifier, FAIL again"
else
    f2_fail "no script: the verifier again" "first '$L442_N1'; again $L442_N2_RC '$L442_N2' (calls $L442_N1_CALLS -> $L442_N2_CALLS)"
fi
