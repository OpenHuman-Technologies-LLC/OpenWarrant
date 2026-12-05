# shellcheck shell=bash
# The blind verifier's PASS is reused by (claim, tree), like a command's
# (FORMAT-2.0 §8.4). A fake verifier stands in for a model and counts
# its calls.
#
# Each claim beside its refusal:
# - A second `war done` on the same tree does not run the verifier again:
#   the PASS of the claim and of the review are reused and recorded as
#   cached. Refused: a changed tree runs it again.
# - A FAIL is never reused: the same tree runs the verifier again.

echo "== the blind verifier: a PASS is reused on the same tree only =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L412
R="$L412/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L412/ctl"
f2_verify "$R" "$CTL"
l412_calls() { cat "$CTL/calls" 2>/dev/null || echo 0; }

f2 "$R" perf new "Release notes list every change" --owns 'notes/**' --done true
L412_ID=$(f2_id "$F2_OUT")
L412_F="$R/work/release-notes-list-every-change.md"
f2_claim "$L412_F" prove "every merged change is listed" "Read notes/n.txt."
f2_claim "$L412_F" review "Is anything missing?"
sed -i 's/^\[done\]$/[done]\nsign = ["owner"]/' "$L412_F"
mkdir -p "$R/notes" && echo one >"$R/notes/n.txt"

f2 "$R" perf done "$L412_ID"
L412_1=$F2_OUT; L412_1_RC=$F2_RC; L412_C1=$(l412_calls)
f2 "$R" perf done "$L412_ID"
L412_2=$F2_OUT; L412_2_RC=$F2_RC; L412_C2=$(l412_calls)
f2 "$R" perf log "$L412_ID"
L412_CACHED=$(grep -cE '(prove: every merged change is listed|review: agent) \| PASS \| cached' <<<"$F2_OUT")
echo two >>"$R/notes/n.txt"
f2 "$R" perf done "$L412_ID"
L412_3=$F2_OUT; L412_3_RC=$F2_RC; L412_C3=$(l412_calls)
L412_WAIT="$L412_ID waiting on sign owner"
if [[ $L412_1_RC == 0 && "$L412_1" == "$L412_WAIT" && $L412_C1 == 1 \
    && $L412_2_RC == 0 && "$L412_2" == "$L412_WAIT" && $L412_C2 == 1 && $L412_CACHED == 2 \
    && $L412_3_RC == 0 && "$L412_3" == "$L412_WAIT" && $L412_C3 == 2 ]]; then
    f2_ok "a PASS is reused on the same tree" "calls 1, 1 (claim and review cached), then 2 after a change"
else
    f2_fail "a PASS is reused on the same tree" "calls $L412_C1 $L412_C2 $L412_C3; cached $L412_CACHED; '$L412_1' / '$L412_2' / '$L412_3'"
fi

# ── a FAIL is judged again ─────────────────────────────────────────────────
f2 "$R" perf new "Changelog names its authors" --owns 'log/**' --done true
L412_FID=$(f2_id "$F2_OUT")
f2_claim "$R/work/changelog-names-its-authors.md" prove "every entry has an author (false)" "Read log/."
L412_B=$(l412_calls)
f2 "$R" perf done "$L412_FID"
L412_F1_RC=$F2_RC
f2 "$R" perf done "$L412_FID"
L412_F2_RC=$F2_RC
L412_FC=$(( $(l412_calls) - L412_B ))
if [[ $L412_F1_RC == 1 && $L412_F2_RC == 1 && $L412_FC == 2 ]]; then
    f2_ok "a FAIL is not reused" "two done on one tree: two verifier runs, both FAIL"
else
    f2_fail "a FAIL is not reused" "exits $L412_F1_RC $L412_F2_RC; runs $L412_FC"
fi
