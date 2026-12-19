# shellcheck shell=bash
# `run` commands that take longer than their caller may wait (Argos 0.8
# trial 3: `war done` blocked 528 s and 600 s on a whole CI gate inline). They
# carry on detached like the verifier (plant 430): `war done` exits 2
# `done.verifying`, the next war command says they finished, and `war done`
# again records their exits without running them twice.
#
# Each claim beside its refusal:
# - Past the limit, `war done` exits 2 at once and records nothing.
#   Refused: a command still running must not read as done.
# - A slow command that fails is a FAIL once it ends, never a PASS.
# - A command that changes the tree it runs over is UNKNOWN, not PASS: its
#   exit says nothing about the tree as it now is.

echo "== run commands that outlive the call: verifying, then recorded =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L431
R="$L431/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
l431_finished() {
    local i=0
    until compgen -G "$R/.git/ow/verify-jobs/*/result" >/dev/null || [[ $i -ge 200 ]]; do
        sleep 0.1; i=$((i + 1))
    done
}

# ── a slow PASS: verifying, the notice once, then done ─────────────────────
f2 "$R" perf new "Gate the build" --owns 'gate/**' --done "sleep 3 && echo ran >>'$L431/runs'"
L431_A=$(f2_id "$F2_OUT")
mkdir -p "$R/gate" && echo g >"$R/gate/x.txt"
L431_T0=$(date +%s)
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L431_A"
L431_V=$F2_OUT; L431_V_RC=$F2_RC; L431_SECS=$(( $(date +%s) - L431_T0 ))
L431_STILL=$( [[ -f "$R/work/gate-the-build.md" ]] && echo yes )
l431_finished
f2 "$R" perf ls
L431_LS=$F2_OUT
f2 "$R" perf done "$L431_A"
L431_D=$F2_OUT; L431_D_RC=$F2_RC
L431_RUNS=$(wc -l <"$L431/runs" 2>/dev/null | tr -d ' ')
if [[ $L431_V_RC == 2 && "$L431_V" == "done.verifying: $L431_A: its \`run\` commands have run "* \
    && $L431_SECS -lt 3 && $L431_STILL == yes \
    && "$L431_LS" == *"$L431_A: its \`run\` commands have finished; \`war done $L431_A\` records them"* \
    && $L431_D_RC == 0 && "$L431_D" == "$L431_A done"* && $L431_RUNS == 1 ]]; then
    f2_ok "slow commands: verifying, then recorded" "exit 2 in ${L431_SECS}s, kept; notice; done with one run"
else
    f2_fail "slow commands: verifying, then recorded" "verifying: $L431_V_RC '$L431_V' (${L431_SECS}s, kept=$L431_STILL); ls: '$L431_LS'; done: $L431_D_RC '$L431_D'; runs $L431_RUNS"
fi

# ── a slow FAIL is FAIL ────────────────────────────────────────────────────
f2 "$R" perf new "Gate that fails" --owns 'fail/**' --done "sleep 2 && false"
L431_B=$(f2_id "$F2_OUT")
mkdir -p "$R/fail" && echo f >"$R/fail/x.txt"
OPENWARRANT_CALL_LIMIT=1s f2 "$R" perf done "$L431_B"
L431_FV_RC=$F2_RC
l431_finished
f2 "$R" perf done "$L431_B"
L431_F=$F2_OUT; L431_F_RC=$F2_RC
if [[ $L431_FV_RC == 2 && $L431_F_RC == 1 && "$L431_F" == "done.fail: $L431_B done.run[0] FAIL"* \
    && -f "$R/work/gate-that-fails.md" ]]; then
    f2_ok "a slow failing command is FAIL" "verifying, then exit 1 done.run[0] FAIL; document kept"
else
    f2_fail "a slow failing command is FAIL" "verifying $L431_FV_RC; done: $L431_F_RC '$L431_F'"
fi
f2 "$R" perf drop "$L431_B" "next case"

# ── a command that changes its own tree is UNKNOWN ─────────────────────────
f2 "$R" perf new "Gate that writes" --owns 'wr/**' --done "sleep 1 && echo more >>wr/x.txt"
L431_C=$(f2_id "$F2_OUT")
mkdir -p "$R/wr" && echo w >"$R/wr/x.txt"
OPENWARRANT_CALL_LIMIT=20s f2 "$R" perf done "$L431_C"
L431_K=$F2_OUT; L431_K_RC=$F2_RC
if [[ $L431_K_RC == 2 && "$L431_K" == *"done.run[0] UNKNOWN"*"the tree changed while it ran"* \
    && -f "$R/work/gate-that-writes.md" ]]; then
    f2_ok "a command that changes its tree is UNKNOWN" "exit 2, 'the tree changed while it ran'; never PASS"
else
    f2_fail "a command that changes its tree is UNKNOWN" "done: $L431_K_RC '$L431_K'"
fi
