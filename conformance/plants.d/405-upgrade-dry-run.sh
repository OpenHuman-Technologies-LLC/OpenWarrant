# shellcheck shell=bash
# war upgrade --dry-run writes nothing, and says what the real run does (#512).
#
# Each claim beside its refusal:
# - On each era, the working tree's hash, the index, HEAD, the git config
#   and every path under .git (type, mode, size, mtime to the nanosecond) are
#   the same before and after --dry-run. The comparison refuses a planted
#   one-byte change to the tree, and a planted mtime-only change to
#   .git/index: what a `git status` that refreshes the index does. That
#   write was seen before only when a minute turned between the listings,
#   through the `..` line of `ls -la .git/hooks`.
# - The dry run prints the same change lines as the real run, then a
#   summary saying nothing was written.

echo "== war upgrade --dry-run writes nothing (#512) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L405

# l405_gitdir DIR: every path under DIR/.git with its type, mode, size and
# mtime. Under objects/, names only: f2_treehash re-stamps a loose object it
# would write again, so an object's time there is the plant's, not war's.
l405_gitdir() {
    (cd "$1/.git" && find . -path './objects*' -printf '%P\n' -o -printf '%P %y %m %s %T@\n' | LC_ALL=C sort)
}

L405_PARTS=(tree HEAD index config .git)
l405_state() {
    local d=$1
    printf '%s\n' "$(f2_treehash "$d")" "$(f2_git "$d" rev-parse HEAD)" \
        "$(f2_git "$d" ls-files -s | sha256sum)" "$(f2_git "$d" config --local --list | sha256sum)" \
        "$(l405_gitdir "$d" | sha256sum)"
}

# l405_diff A B: the parts of two states that differ, or none.
l405_diff() {
    local -a a b
    local i out=
    mapfile -t a <<<"$1"
    mapfile -t b <<<"$2"
    for i in "${!L405_PARTS[@]}"; do
        [[ "${a[i]}" == "${b[i]}" ]] || out+="${out:+,}${L405_PARTS[i]}"
    done
    echo "${out:-none}"
}

for era in sep2026 alpha7 alpha11; do
    R="$L405/$era"
    f2_fixture "$era" "$R"
    f2_git "$R" config merge.war-ticket.name "war: ticket checklists"
    L405_A=$(l405_state "$R")
    f2 "$R" "" upgrade --dry-run
    L405_DRY=$F2_OUT; L405_DRY_RC=$F2_RC
    L405_B=$(l405_state "$R")
    touch -r "$R/.git/index" "$L405/index-time"
    touch -d @0 "$R/.git/index"
    L405_D=$(l405_state "$R")
    touch -r "$L405/index-time" "$R/.git/index"
    echo x >>"$R/README.md"
    L405_C=$(l405_state "$R")
    f2_git "$R" checkout -q -- README.md
    L405_BYTE=$(l405_diff "$L405_A" "$L405_C"); L405_MTIME=$(l405_diff "$L405_A" "$L405_D")
    L405_SEEN="byte: $L405_BYTE; index mtime: $L405_MTIME"
    if [[ $L405_DRY_RC == 0 && "$L405_A" == "$L405_B" && "$L405_BYTE" == tree* && "$L405_MTIME" == .git \
        && "$(tail -1 <<<"$L405_DRY")" == "dry run: "*" changes; nothing written" ]]; then
        f2_ok "$era: --dry-run writes nothing" "tree $(head -1 <<<"$L405_A" | cut -c1-12) and .git before and after; planted, seen: $L405_SEEN"
    else
        f2_fail "$era: --dry-run writes nothing" "exit $L405_DRY_RC; changed: $(l405_diff "$L405_A" "$L405_B"); planted, seen: $L405_SEEN; '$L405_DRY'"
    fi
    f2 "$R" "" upgrade
    L405_REAL=$F2_OUT
    if [[ "$(sed '$d' <<<"$L405_DRY")" == "$(sed '$d' <<<"$L405_REAL")" && -n "$(sed '$d' <<<"$L405_DRY")" ]]; then
        f2_ok "$era: dry run lines are the run's" "$(sed '$d' <<<"$L405_DRY" | wc -l) lines alike"
    else
        f2_fail "$era: dry run lines are the run's" "$(diff <(sed '$d' <<<"$L405_DRY") <(sed '$d' <<<"$L405_REAL") | head -5)"
    fi
done
