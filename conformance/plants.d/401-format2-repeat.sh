# shellcheck shell=bash
# Format 2.0: a repeat prints `unchanged (<digest>)`, and `war ls` ends with
# one `next:` line (#517 stage 3; the spirit of 1.x plants 373 and 281).
#
# Each claim beside its refusal:
# - Within one session, a repeat `take`, `ls` or `log` whose bytes did not
#   change is one line, `unchanged (<8 hex>): ...`. Refused: `--full` reprints;
#   another session is given everything; with no session identity the repeat
#   is the full answer; a change in state reprints.
# - `war ls` ends with exactly one `next:` line naming the next ready
#   document and the command to take it. Refused: a document blocked by
#   `after` is never named next; when nothing is ready the line says so; once
#   its prerequisite is done, the blocked one is named.

echo "== format 2.0: repeats say unchanged; ls names what is next (#517) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L401
R="$L401/repo"
mkdir -p "$R"
f2_repo "$R"

f2 "$R" s1 new "Write the changelog" --done true --open
L401_A=$(f2_id "$F2_OUT")
f2 "$R" s1 new "Publish the release" --done true --open --after "$L401_A"
L401_B=$(f2_id "$F2_OUT")

f2 "$R" s1 ls; L401_LS1=$F2_OUT; L401_LS1_RC=$F2_RC
f2 "$R" s1 ls; L401_LS2=$F2_OUT
L401_NEXTS=$(grep -c '^next:' <<<"$L401_LS1")
if [[ $L401_LS1_RC == 0 && $L401_NEXTS == 1 && "$(tail -1 <<<"$L401_LS1")" == "next: war take $L401_A (Write the changelog)" \
    && "$L401_LS1" == *"$L401_B blocked on $L401_A: Publish the release"* ]]; then
    f2_ok "ls ends with one next: line" "'$(tail -1 <<<"$L401_LS1")'; $L401_B shown blocked on $L401_A, not next"
else
    f2_fail "ls ends with one next: line" "exit $L401_LS1_RC: $L401_LS1"
fi

if [[ "$L401_LS2" =~ ^unchanged\ \([0-9a-f]{8}\):\  ]]; then
    f2_ok "a repeat ls says unchanged" "'$L401_LS2'"
else
    f2_fail "a repeat ls says unchanged" "'$L401_LS2'"
fi

f2 "$R" s1 ls --full; L401_FULL=$F2_OUT
f2 "$R" s2 ls; L401_S2=$F2_OUT
f2 "$R" "" ls; f2 "$R" "" ls; L401_ANON=$F2_OUT
if [[ "$L401_FULL" == "$L401_LS1" && "$L401_S2" == "$L401_LS1" && "$L401_ANON" == "$L401_LS1" ]]; then
    f2_ok "--full, another session, no session" "each prints the whole listing"
else
    f2_fail "--full, another session, no session" "full '$L401_FULL'; s2 '$L401_S2'; anonymous '$L401_ANON'"
fi

# take, twice: the document, then unchanged; a change in state reprints ls.
f2 "$R" s1 take "$L401_A"; L401_T1=$F2_OUT; L401_T1_RC=$F2_RC
f2 "$R" s1 take "$L401_A"; L401_T2=$F2_OUT
f2 "$R" s1 ls; L401_LS3=$F2_OUT
if [[ $L401_T1_RC == 0 && "$L401_T1" == "$L401_A taken: Write the changelog"* && "$L401_T2" =~ ^unchanged\ \([0-9a-f]{8}\):\  \
    && "$L401_LS3" == *"$L401_A taken: Write the changelog"* && "$(tail -1 <<<"$L401_LS3")" == "next: nothing ready" ]]; then
    f2_ok "a repeat take; a state change reprints" "take then '$L401_T2'; ls reprinted with '$(tail -1 <<<"$L401_LS3")'"
else
    f2_fail "a repeat take; a state change reprints" "take '$L401_T1' then '$L401_T2'; ls '$L401_LS3'"
fi

# done: the blocked one becomes next; log repeats, then reprints after more work.
f2 "$R" s1 done "$L401_A"; L401_DONE=$F2_HEAD
f2 "$R" s1 ls; L401_LS4=$F2_OUT
f2 "$R" s1 log; L401_L1=$F2_OUT
f2 "$R" s1 log; L401_L2=$F2_OUT
f2 "$R" s1 take "$L401_B"; f2 "$R" s1 done "$L401_B"
f2 "$R" s1 log; L401_L3=$F2_OUT
if [[ "$L401_DONE" == "$L401_A done" && "$(tail -1 <<<"$L401_LS4")" == "next: war take $L401_B (Publish the release)" \
    && "$L401_L1" == "$L401_A done: Write the changelog" && "$L401_L2" =~ ^unchanged\ \([0-9a-f]{8}\):\  \
    && "$L401_L3" == *"$L401_B done: Publish the release"* ]]; then
    f2_ok "next follows after; log repeats" "after $L401_A: '$(tail -1 <<<"$L401_LS4")'; log '$L401_L2', then reprinted"
else
    f2_fail "next follows after; log repeats" "done '$L401_DONE'; ls '$L401_LS4'; log '$L401_L1' / '$L401_L2' / '$L401_L3'"
fi
