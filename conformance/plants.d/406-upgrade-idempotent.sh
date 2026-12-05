# shellcheck shell=bash
# A second war upgrade is a no-op (#512).
#
# Each claim beside its refusal:
# - After an upgrade, `war upgrade` and `war upgrade --dry-run` say
#   `already on format 2`, exit 0, and change no byte, no commit.
# - The refusal: on the 1.x tree the same reader is not satisfied (the first
#   run is not `already on format 2`).

echo "== a second war upgrade changes nothing (#512) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L406

for era in sep2026 alpha7 alpha11; do
    R="$L406/$era"
    f2_fixture "$era" "$R"
    f2 "$R" "" upgrade; L406_FIRST=$F2_OUT
    L406_A="$(f2_treehash "$R") $(f2_git "$R" rev-parse HEAD)"
    f2 "$R" "" upgrade; L406_SECOND=$F2_OUT; L406_RC=$F2_RC
    f2 "$R" "" upgrade --dry-run; L406_DRY=$F2_OUT
    f2 "$R" "" admin upgrade; L406_ADMIN=$F2_OUT
    L406_B="$(f2_treehash "$R") $(f2_git "$R" rev-parse HEAD)"
    if [[ $L406_RC == 0 && "$L406_SECOND" == "already on format 2" && "$L406_DRY" == "already on format 2" \
        && "$L406_A" == "$L406_B" && "$L406_FIRST" != "already on format 2" ]]; then
        f2_ok "$era: the second run is a no-op" "'$L406_SECOND'; tree and HEAD unchanged; the first run was not"
    else
        f2_fail "$era: the second run is a no-op" "exit $L406_RC '$L406_SECOND' / '$L406_DRY' / admin '$L406_ADMIN'"
    fi
done
