# shellcheck shell=bash
# A refusal about who holds or closed the work names the sessions (Argos 0.8
# trial 4: the cheap agent saw `work.closed` and could not tell who held what,
# concluded its own identity was wrong, and wrapped war in identity-override
# scripts). Sessions are named as the record names them, `<harness>:<id>`.
#
# Each claim beside its refusal:
# - s1 takes A. s2's `war done` (no id) is refused `done.which`, naming s2
#   as asking and A as held by s1, in one line.
#   Refused: s1's own `war done` is not refused; it closes A.
# - s2's `war take A` while s1 holds it is `take.held`, naming s1 and s2.
# - Once A is closed, s2's `war take A` is `work.closed`, naming s1 as the
#   session that closed it and s2 as asking.
# - `war done` on an open document nobody took names the asking session.

echo "== refusals name the holding and the asking session =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L437
R="$L437/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null

f2 "$R" s1 new "Write the changelog" --owns 'docs/**' --done true; L437_A=$(f2_id "$F2_OUT")
f2 "$R" s2 done; L437_WHICH=$F2_OUT; L437_WHICH_RC=$F2_RC
f2 "$R" s2 take "$L437_A"; L437_HELD=$F2_OUT; L437_HELD_RC=$F2_RC
if [[ $L437_WHICH_RC == 1 && $(wc -l <<<"$L437_WHICH") == 1 \
    && "$L437_WHICH" == "done.which: this session (shell:s2) holds no work here and none claims done; held: $L437_A by shell:s1" ]]; then
    f2_ok "done.which names both sessions" "'$L437_WHICH'"
else
    f2_fail "done.which names both sessions" "exit $L437_WHICH_RC '$L437_WHICH'"
fi
if [[ $L437_HELD_RC == 1 && $(wc -l <<<"$L437_HELD") == 1 && "$L437_HELD" == "take.held: $L437_A is held by "*"s1"* \
    && "$L437_HELD" == *"; asking: shell:s2" ]]; then
    f2_ok "take.held names both sessions" "'$L437_HELD'"
else
    f2_fail "take.held names both sessions" "exit $L437_HELD_RC '$L437_HELD'"
fi

f2 "$R" s1 done; L437_DONE=$F2_HEAD; L437_DONE_RC=$F2_RC
f2 "$R" s2 take "$L437_A"; L437_CLOSED=$F2_OUT; L437_CLOSED_RC=$F2_RC
if [[ $L437_DONE_RC == 0 && "$L437_DONE" == "$L437_A done" && $L437_CLOSED_RC == 1 \
    && "$L437_CLOSED" == "work.closed: $L437_A is closed (done by shell:s1); asking: shell:s2; war log $L437_A" ]]; then
    f2_ok "work.closed names who closed it" "'$L437_CLOSED'"
else
    f2_fail "work.closed names who closed it" "s1 done exit $L437_DONE_RC '$L437_DONE'; then exit $L437_CLOSED_RC '$L437_CLOSED'"
fi

f2 "$R" s1 new "Publish the release" --owns 'rel/**' --done true --open; L437_B=$(f2_id "$F2_OUT")
f2 "$R" s2 done "$L437_B"; L437_NT=$F2_OUT; L437_NT_RC=$F2_RC
if [[ $L437_NT_RC == 1 && "$L437_NT" == "done.not-taken: $L437_B is open, not claimed done; asking: shell:s2; its last ## Progress line \`- done\`, committed, claims it" ]]; then
    f2_ok "done.not-taken names the asker" "'$L437_NT'"
else
    f2_fail "done.not-taken names the asker" "exit $L437_NT_RC '$L437_NT'"
fi
