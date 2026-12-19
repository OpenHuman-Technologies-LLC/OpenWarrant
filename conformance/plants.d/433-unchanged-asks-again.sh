# shellcheck shell=bash
# A session that asks again after `unchanged` is given the whole text (Argos
# 0.8 trial 4: an agent cut its first `war take` short with `| head -5`, and
# every take, ls and log after that said only `unchanged (<digest>)`; it
# looped for 3h37m without ever reading its document). The reply names the
# way back, and asking twice is the way back.
#
# Each claim beside its refusal:
# - A repeat `take` says `unchanged`, and the line names `--full`; the next
#   ask prints the whole document again (without the once-only `war done`
#   note the first take carried). Refused: the ask after that is
#   `unchanged` again, so a repeat still costs one line.
# - The same holds for `ls` and `log`.

echo "== a session that asks again after unchanged gets the whole text =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L433
R="$L433/repo"
mkdir -p "$R"
f2_repo "$R"

f2 "$R" s1 new "Write the changelog" --done true --open
L433_A=$(f2_id "$F2_OUT")

f2 "$R" s1 take "$L433_A"; L433_T1=$F2_OUT; L433_T1_RC=$F2_RC
f2 "$R" s1 take "$L433_A"; L433_T2=$F2_OUT
f2 "$R" s1 take "$L433_A"; L433_T3=$F2_OUT
f2 "$R" s1 take "$L433_A"; L433_T4=$F2_OUT
if [[ $L433_T1_RC == 0 && "$L433_T1" == "$L433_A taken: Write the changelog"* \
    && "$L433_T2" =~ ^unchanged\ \([0-9a-f]{8}\):\  && "$L433_T2" == *"--full reprints"* \
    && "$L433_T3" == "$L433_A taken: Write the changelog"* && "$L433_T3" != *unchanged* && "$L433_T4" =~ ^unchanged\ \([0-9a-f]{8}\):\  ]]; then
    f2_ok "take: unchanged names --full; asking again reprints" "'$L433_T2', then the document, then unchanged again"
else
    f2_fail "take: unchanged names --full; asking again reprints" "'$L433_T1' / '$L433_T2' / '$L433_T3' / '$L433_T4'"
fi

for L433_VERB in ls log; do
    f2 "$R" s1 "$L433_VERB"; L433_V1=$F2_OUT
    f2 "$R" s1 "$L433_VERB"; L433_V2=$F2_OUT
    f2 "$R" s1 "$L433_VERB"; L433_V3=$F2_OUT
    f2 "$R" s1 "$L433_VERB"; L433_V4=$F2_OUT
    if [[ -n "$L433_V1" && "$L433_V1" != unchanged* && "$L433_V2" =~ ^unchanged\ \( \
        && "$L433_V3" == "$L433_V1" && "$L433_V4" =~ ^unchanged\ \( ]]; then
        f2_ok "$L433_VERB: asking again after unchanged reprints" "'$L433_V2', then the whole text"
    else
        f2_fail "$L433_VERB: asking again after unchanged reprints" "'$L433_V1' / '$L433_V2' / '$L433_V3' / '$L433_V4'"
    fi
done
