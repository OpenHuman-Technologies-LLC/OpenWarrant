# shellcheck shell=bash
# war upgrade --dry-run writes nothing, and says what the real run does (#512).
#
# Each claim beside its refusal:
# - On each era, the working tree's hash, the index, HEAD and the git
#   directory's hooks and config are the same before and after --dry-run.
#   The comparison refuses a planted one-byte change.
# - The dry run prints the same change lines as the real run, then a
#   summary saying nothing was written.

echo "== war upgrade --dry-run writes nothing (#512) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L405

l405_state() {
    local d=$1
    printf '%s\n' "$(f2_treehash "$d")" "$(f2_git "$d" rev-parse HEAD)" \
        "$(f2_git "$d" ls-files -s | sha256sum)" "$(f2_git "$d" config --local --list | sha256sum)" \
        "$(ls -la "$d/.git/hooks" | sha256sum)"
}

for era in sep2026 alpha7 alpha11; do
    R="$L405/$era"
    f2_fixture "$era" "$R"
    f2_git "$R" config merge.war-ticket.name "war: ticket checklists"
    L405_A=$(l405_state "$R")
    f2 "$R" "" upgrade --dry-run
    L405_DRY=$F2_OUT; L405_DRY_RC=$F2_RC
    L405_B=$(l405_state "$R")
    echo x >>"$R/README.md"
    L405_C=$(l405_state "$R")
    f2_git "$R" checkout -q -- README.md
    if [[ $L405_DRY_RC == 0 && "$L405_A" == "$L405_B" && "$L405_A" != "$L405_C" \
        && "$(tail -1 <<<"$L405_DRY")" == "dry run: "*" changes; nothing written" ]]; then
        f2_ok "$era: --dry-run writes nothing" "tree $(head -1 <<<"$L405_A" | cut -c1-12) before and after; a planted byte is seen"
    else
        f2_fail "$era: --dry-run writes nothing" "exit $L405_DRY_RC; same=$([[ "$L405_A" == "$L405_B" ]] && echo y); '$L405_DRY'"
    fi
    f2 "$R" "" upgrade
    L405_REAL=$F2_OUT
    if [[ "$(sed '$d' <<<"$L405_DRY")" == "$(sed '$d' <<<"$L405_REAL")" && -n "$(sed '$d' <<<"$L405_DRY")" ]]; then
        f2_ok "$era: dry run lines are the run's" "$(sed '$d' <<<"$L405_DRY" | wc -l) lines alike"
    else
        f2_fail "$era: dry run lines are the run's" "$(diff <(sed '$d' <<<"$L405_DRY") <(sed '$d' <<<"$L405_REAL") | head -5)"
    fi
done
