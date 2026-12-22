# shellcheck shell=bash
# `war done` judges `owns` against this document's own change (Argos 0.8
# trial 4: the gate document was taken, a fix document was done in its own
# lane and merged in, and `war done` on the gate refused `limits.outside-owns`
# on the fix's files; the agent dropped and recreated the gate twice). A path
# that, since the take, only commits named for another document (`<ID>: …`)
# changed is that document's, not this one's. Since Argos 0.8 trial 5 a path
# outside `owns` is recorded at the close, not refused, so what is A's is
# what the close names.
#
# Each claim beside its counter-case:
# - A and B own disjoint paths. A is taken; B is taken in its own worktree,
#   changed in a commit named `B: …`, done there, and merged (--no-ff) into
#   A's branch after A's take. `war done A` closes.
#   Refused: when A also changes a path outside its owns, `war done A` is
#   still `limits.outside-owns`, naming only that path, not B's.
# - Refused: a path B's commit changed that A's own commit also changed is
#   A's change too, and is named.
# - Refused: a commit on A's own line is A's whatever it names. A change
#   outside A's owns committed in A's worktree as `B: …` is still named.

echo "== done judges owns against this document's own commits =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L434

# l434_setup NAME: a repo with A (owns a/**) taken by s1 and B (owns b/**)
# done by s2 in a worktree and merged into main after A's take. Sets R, A, B.
l434_setup() {
    R="$L434/$1"
    mkdir -p "$R/a" "$R/b"
    echo a >"$R/a/x.txt"; echo b >"$R/b/x.txt"
    f2_repo "$R"
    f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
    f2 "$R" s1 new "Gate the release" --owns 'a/**' --done true --open; A=$(f2_id "$F2_OUT")
    f2 "$R" s1 new "Fix the loader" --owns 'b/**' --done true --open; B=$(f2_id "$F2_OUT")
    f2 "$R" s1 take "$A"
    f2 "$R" s2 take "$B" --worktree "$R-b"
    echo fixed >>"$R-b/b/x.txt"
    f2_git "$R-b" commit -qam "$B: fix the loader" >/dev/null
    f2 "$R-b" s2 done "$B"; L434_BDONE=$F2_HEAD
    f2_git "$R" merge -q --no-ff "work/$B" -m "Merge the loader fix" >/dev/null 2>&1
}

l434_setup merged
f2 "$R" s1 done "$A"; L434_OK=$F2_HEAD; L434_OK_RC=$F2_RC
if [[ "$L434_BDONE" == "$B done" && $L434_OK_RC == 0 && "$L434_OK" == "$A done" ]]; then
    f2_ok "another document's merge is not A's" "B done in its lane, merged; then '$L434_OK'"
else
    f2_fail "another document's merge is not A's" "B: '$L434_BDONE'; A: exit $L434_OK_RC '$L434_OK'"
fi

l434_setup outside
mkdir -p "$R/c" && echo c >"$R/c/y.txt"
f2_git "$R" add c/y.txt && f2_git "$R" commit -qm "$A: and c" >/dev/null
f2 "$R" s1 done "$A"; L434_OUT=$F2_HEAD; L434_OUT_RC=$F2_RC
if [[ $L434_OUT_RC == 0 && "$L434_OUT" == "$A done"$'\n'"recorded: 1 path(s) outside owns;"* \
    && "$L434_OUT" == *"c/: y.txt"* && "$L434_OUT" != *"b/:"* ]]; then
    f2_ok "A's own change outside owns is recorded" "names c/y.txt only"
else
    f2_fail "A's own change outside owns is recorded" "exit $L434_OUT_RC '$L434_OUT'"
fi

l434_setup both
echo also >>"$R/b/x.txt"
f2_git "$R" commit -qam "$A: and the loader too" >/dev/null
f2 "$R" s1 done "$A"; L434_BOTH=$F2_HEAD; L434_BOTH_RC=$F2_RC
if [[ $L434_BOTH_RC == 0 && "$L434_BOTH" == "$A done"$'\n'"recorded: 1 path(s) outside owns;"* \
    && "$L434_BOTH" == *"b/: x.txt"* ]]; then
    f2_ok "a path both changed is A's too" "names b/x.txt"
else
    f2_fail "a path both changed is A's too" "exit $L434_BOTH_RC '$L434_BOTH'"
fi

l434_setup misnamed
mkdir -p "$R/c" && echo c >"$R/c/z.txt"
f2_git "$R" add c/z.txt && f2_git "$R" commit -qm "$B: not really B's" >/dev/null
f2 "$R" s1 done "$A"; L434_MIS=$F2_HEAD; L434_MIS_RC=$F2_RC
if [[ $L434_MIS_RC == 0 && "$L434_MIS" == "$A done"$'\n'"recorded: 1 path(s) outside owns;"* \
    && "$L434_MIS" == *"c/: z.txt"* ]]; then
    f2_ok "a commit on A's line is A's" "named for B, still names c/z.txt"
else
    f2_fail "a commit on A's line is A's" "exit $L434_MIS_RC '$L434_MIS'"
fi
