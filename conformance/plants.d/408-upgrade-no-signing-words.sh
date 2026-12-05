# shellcheck shell=bash
# The owner's criterion (#512): after an upgrade, nothing an agent reads by
# default mentions signing or roles.
#
# Claim: on each era, the output of `war ls`, `war take <id>` on a converted
# item, `war done`, `war check` and `war --help`, and the agent block, hold
# no "sign", "signature", "authorize", "role" or "roles.toml" (any case).
# Refusal: the same scan finds a planted "sign" put back in the block.

echo "== after war upgrade, no default output asks for a signature (#512) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L408

l408_scan() { grep -oiE 'sign|authorize|roles\.toml|role' "$1" | sort | uniq -c | tr '\n' ' '; }

for era in sep2026 alpha7 alpha11; do
    R="$L408/$era"
    f2_fixture "$era" "$R"
    f2 "$R" "" upgrade
    : >"$L408/$era.out"
    f2 "$R" s408 ls; printf '%s\n' "$F2_OUT" >>"$L408/$era.out"
    L408_DOC=$(grep -L '^after = ' "$R"/work/*.md | head -1)
    L408_ID=$(f2_id "$(grep -h '^id = ' "$L408_DOC")")
    f2 "$R" s408 take "$L408_ID"; printf '%s\n' "$F2_OUT" >>"$L408/$era.out"; L408_TAKE_RC=$F2_RC
    L408_WT=$(f2_git "$R" worktree list --porcelain | awk '/^worktree /{print $2}' | grep -v "^$R\$" | head -1)
    f2 "${L408_WT:-$R}" s408 done; printf '%s\n' "$F2_OUT" >>"$L408/$era.out"
    f2 "$R" s408 check; printf '%s\n' "$F2_OUT" >>"$L408/$era.out"
    f2 "$R" s408 --help; printf '%s\n' "$F2_OUT" >>"$L408/$era.out"
    sed -n '/openwarrant:begin/,/openwarrant:end/p' "$R/AGENTS.md" >>"$L408/$era.out"
    L408_HITS=$(l408_scan "$L408/$era.out")
    sed 's/<!-- openwarrant:end -->/Ask the owner to sign.\n&/' "$L408/$era.out" >"$L408/$era.planted"
    L408_PLANTED=$(l408_scan "$L408/$era.planted")
    if [[ $L408_TAKE_RC == 0 && -z $L408_HITS && -n $L408_PLANTED && -n $L408_ID ]]; then
        f2_ok "$era: no signing words by default" "ls, take $L408_ID, done, check, help, block: none; planted: $L408_PLANTED"
    else
        f2_fail "$era: no signing words by default" "take $L408_TAKE_RC; found: '$L408_HITS' in: $(grep -iE 'sign|authorize|roles\.toml|role' "$L408/$era.out" | head -3 | tr '\n' '|')"
    fi
done
