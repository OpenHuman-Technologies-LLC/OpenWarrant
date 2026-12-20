# shellcheck shell=bash
# A `war done` that closes ends with where things stand, as `war ls` says it
# (Argos 0.8 trial 4: the strong agent called `war ls` 20 times, mostly right
# after `war done` or `war take`).
#
# Each claim beside its refusal:
# - Closing A prints `A done`, then the `war ls` rows and its `next:` line,
#   which names B, the next ready document. The rows are the bytes `war ls`
#   prints from another session.
#   Refused: a `war done` that does not close (a FAIL) prints no state lines.
# - Closing the last document ends with ls's own `next:` line for an empty
#   list.
# - More open documents than the reply repeats are cut to 8 rows and a count.
#   Refused: the count names how many were left out, and `war ls` still
#   prints them all.

echo "== a closing done ends with the state ls prints =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L435
R="$L435/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null

f2 "$R" s1 new "Write the changelog" --owns 'docs/**' --done true; L435_A=$(f2_id "$F2_OUT")
f2 "$R" s1 new "Publish the release" --owns 'rel/**' --done true --open; L435_B=$(f2_id "$F2_OUT")
f2 "$R" s1 done "$L435_A"; L435_DONE=$F2_OUT; L435_DONE_RC=$F2_RC
f2 "$R" s2 ls; L435_LS=$F2_OUT
L435_WANT="$L435_A done"$'\n'"$L435_LS"
if [[ $L435_DONE_RC == 0 && "$L435_DONE" == "$L435_WANT" \
    && "$(tail -1 <<<"$L435_DONE")" == "next: war take $L435_B (Publish the release)" ]]; then
    f2_ok "a closing done ends with the state" "'$L435_A done', ls's rows, then the next: line naming $L435_B"
else
    f2_fail "a closing done ends with the state" "exit $L435_DONE_RC '$L435_DONE'; ls '$L435_LS'"
fi

f2 "$R" s1 new "Fail on purpose" --owns 'f/**' --done false; L435_F=$(f2_id "$F2_OUT")
f2 "$R" s1 done "$L435_F"; L435_FAIL=$F2_OUT; L435_FAIL_RC=$F2_RC
if [[ $L435_FAIL_RC == 1 && "$L435_FAIL" == "done.fail: $L435_F "* && "$L435_FAIL" != *"next:"* \
    && "$L435_FAIL" != *"$L435_B open"* ]]; then
    f2_ok "a done that does not close: no state" "'$(head -1 <<<"$L435_FAIL")'"
else
    f2_fail "a done that does not close: no state" "exit $L435_FAIL_RC '$L435_FAIL'"
fi
f2 "$R" s1 drop "$L435_F" "on purpose"

f2 "$R" s1 take "$L435_B"
f2 "$R" s1 done "$L435_B"; L435_LAST=$F2_OUT
if [[ "$L435_LAST" == "$L435_B done"$'\n''next: war new "<title>" --done "<test command>"' ]]; then
    f2_ok "the last close: ls's empty next:" "'$L435_LAST'"
else
    f2_fail "the last close: ls's empty next:" "'$L435_LAST'"
fi

L435_I=0
for L435_T in "Rotate keys" "Trim logs" "Cache fonts" "Index search" "Resize images" \
    "Retry uploads" "Compress backups" "Audit permissions" "Translate menus" "Measure latency"; do
    L435_I=$((L435_I + 1))
    f2 "$R" s1 new "$L435_T" --owns "o$L435_I/**" --done true --open
done
f2 "$R" s1 new "The one that closes" --owns 'z/**' --done true; L435_Z=$(f2_id "$F2_OUT")
f2 "$R" s1 done "$L435_Z"; L435_MANY=$F2_OUT
f2 "$R" s2 ls; L435_LS2=$F2_OUT
L435_ROWS=$(grep -c ' open: ' <<<"$L435_MANY")
if [[ $L435_ROWS == 8 && "$L435_MANY" == *$'\n''  … 2 more; war ls'$'\n''next: war take '* \
    && $(grep -c ' open: ' <<<"$L435_LS2") == 10 ]]; then
    f2_ok "many open: 8 rows and a count" "8 of 10 rows, '… 2 more; war ls'; ls prints 10"
else
    f2_fail "many open: 8 rows and a count" "$L435_ROWS rows: '$L435_MANY'"
fi
