# shellcheck shell=bash
# The blind verifier: no verdict is UNKNOWN, never PASS and never FAIL
# (FORMAT-2.0 §4.1, §4.3). A fake verifier stands in for a model.
#
# Each claim beside its refusal:
# - Malformed output, a nonzero exit, a timeout and a claim left out of the
#   reply are each UNKNOWN for that claim: done is blocked (exit 2), the
#   document stays, and no done event is written. The same document with a
#   well-formed PASS then closes, so the block was the verdict's.
# - The throwaway worktree the verifier ran in is removed after every run,
#   a killed one included, and it lived under the git common directory.
# - The verifier does not run while a command fails: one `war done` asks no
#   model about a tree that is already refused.

echo "== the blind verifier: no verdict is UNKNOWN; the worktree goes =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L410
R="$L410/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L410/ctl"
f2_verify "$R" "$CTL" 5

f2 "$R" perf new "Cache evicts the oldest entry" --owns 'cache/**' --done true
L410_ID=$(f2_id "$F2_OUT")
L410_F="$R/work/cache-evicts-the-oldest-entry.md"
f2_claim "$L410_F" prove "the oldest entry goes first" "Read cache/."
f2_claim "$L410_F" prove "a hit refreshes the entry" "Read cache/."
mkdir -p "$R/cache" && echo c >"$R/cache/c.txt"

# l410_case NAME: one `war done` with the control files as set; the result in
# L410_OUT/L410_RC, and whether it left a worktree or a done event.
l410_case() {
    f2 "$R" perf done "$L410_ID"
    L410_OUT=$F2_OUT; L410_RC=$F2_RC
    L410_LEFT=$(f2_wts "$R")
    f2 "$R" perf log "$L410_ID"
    L410_DONE=$(grep -c '^done ' <<<"$F2_OUT")
    /usr/bin/rm -f "$CTL/reply" "$CTL/rc" "$CTL/sleep"
}
l410_check() {  # NAME EXPECTED-DETAIL-GLOB
    if [[ $L410_RC == 2 && "$L410_OUT" == "done.unknown: $L410_ID done.prove[0] UNKNOWN: "$2 \
        && $L410_LEFT == 0 && $L410_DONE == 0 && -f "$L410_F" ]]; then
        f2_ok "$1" "exit 2, '${L410_OUT:0:110}'; no worktree left"
    else
        f2_fail "$1" "exit $L410_RC '$L410_OUT'; worktrees left $L410_LEFT; done events $L410_DONE"
    fi
}

echo "I think both claims hold." >"$CTL/reply"
l410_case
l410_check "malformed output is UNKNOWN" "verifier: verifier output is not a verdict object"*" (+1 more)"

printf '{"claims":[{"index":0,"verdict":"PASS","reason":"ok"},{"index":1,"verdict":"PASS","reason":"ok"}]}' >"$CTL/reply"
echo 3 >"$CTL/rc"
l410_case
l410_check "a nonzero exit is UNKNOWN" "verifier: verifier fake-verifier exited 3"*

L410_T0=$(date +%s)
echo 60 >"$CTL/sleep"
l410_case
L410_TOOK=$(( $(date +%s) - L410_T0 ))
L410_CWD=$(cat "$CTL/cwd.$(cat "$CTL/calls")")
l410_check "a timeout is UNKNOWN" "verifier: verifier gave no verdict within 5s"*
if [[ $L410_TOOK -lt 40 && "$L410_CWD" == "$R/.git/ow/verify/"* && ! -e "$L410_CWD" ]]; then
    f2_ok "a timed-out verifier's worktree goes" "killed after ${L410_TOOK}s; it ran in .git/ow/verify/…, now gone"
else
    f2_fail "a timed-out verifier's worktree goes" "took ${L410_TOOK}s; ran in '$L410_CWD' (exists: $([[ -e $L410_CWD ]] && echo yes || echo no))"
fi

printf '{"claims":[{"index":1,"verdict":"PASS","reason":"ok"}]}' >"$CTL/reply"
l410_case
l410_check "a missing claim is UNKNOWN" "verifier: the verifier gave no verdict for claim 0"

# No model is asked about a tree a command already refuses. The new file
# changes the tree, so neither claim has a PASS to reuse: both wait.
L410_BEFORE=$(cat "$CTL/calls")
echo exit 1 >"$R/cache/fail.sh"
sed -i 's/^run = \["true"\]$/run = ["sh cache\/fail.sh"]/' "$L410_F"
f2 "$R" perf done "$L410_ID"
L410_GATE=$F2_OUT; L410_GATE_RC=$F2_RC
L410_GATE_CALLS=$(( $(cat "$CTL/calls") - L410_BEFORE ))
if [[ $L410_GATE_RC == 1 && "$L410_GATE" == "done.fail: $L410_ID done.run[0] FAIL"*"(+2 more)"* && $L410_GATE_CALLS == 0 ]]; then
    f2_ok "no verifier while a command fails" "'${L410_GATE:0:60}…'; the fake was not called"
else
    f2_fail "no verifier while a command fails" "exit $L410_GATE_RC '$L410_GATE'; verifier calls $L410_GATE_CALLS"
fi
# The control: the same document with a well-formed reply closes.
sed -i 's/^run = \["sh cache\/fail.sh"\]$/run = ["true"]/' "$L410_F"
f2 "$R" perf done "$L410_ID"
L410_CLOSE=$F2_HEAD; L410_CLOSE_RC=$F2_RC
if [[ $L410_CLOSE_RC == 0 && "$L410_CLOSE" == "$L410_ID done" && $(f2_wts "$R") == 0 ]]; then
    f2_ok "a well-formed PASS then closes" "'$L410_CLOSE'; no worktree left"
else
    f2_fail "a well-formed PASS then closes" "exit $L410_CLOSE_RC '$L410_CLOSE'"
fi
