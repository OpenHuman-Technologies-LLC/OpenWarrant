# shellcheck shell=bash
# `war check` does not call a path stale while a document not yet closed owns
# it (Argos 0.8 trial 4: the plan named the gate's report before the gate
# document wrote it, `war check` refused `check.stale-refs`, and the plan was
# rewritten).
#
# Each claim beside its refusal:
# - An open document owns `docs/x.md` (exactly) and a taken one owns
#   `notes/**` (a glob); a tracked note references both, neither exists, and
#   `war check` passes.
#   Refused: a missing path no open document owns is still stale.
# - Refused: once the owning documents close without creating the files,
#   both references are stale again.

echo "== check: a path an open document owns is not stale =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L436
R="$L436/repo"
mkdir -p "$R/docs"
printf '# Docs\n' >"$R/docs/README.md"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null

f2 "$R" s1 new "Write the report" --owns 'docs/x.md' --done true --open; L436_X=$(f2_id "$F2_OUT")
f2 "$R" s1 new "Gate the notes" --owns 'notes/**' --done true --open; L436_N=$(f2_id "$F2_OUT")
printf '# Plan\n\nThe report is `docs/x.md`; the gate writes [its notes](notes/gate.md).\n' >"$R/PLAN.md"
f2_git "$R" add PLAN.md && f2_git "$R" commit -qm "plan" >/dev/null
/usr/bin/cp "$R/PLAN.md" "$L436/plan"
f2 "$R" s1 take "$L436_N"
f2 "$R" s1 check; L436_OK=$F2_OUT; L436_OK_RC=$F2_RC

printf '\nAnd `docs/y.md`, which nothing owns.\n' >>"$R/PLAN.md"
f2_git "$R" commit -qam "plan names y" >/dev/null
f2 "$R" s1 check; L436_Y=$F2_OUT; L436_Y_RC=$F2_RC
if [[ $L436_OK_RC == 0 && "$L436_OK" == "ok: "* && $L436_Y_RC == 1 \
    && "$L436_Y" == "check.stale-refs: 1 stale reference(s) in 1 file(s);"* && "$L436_Y" == *"docs/y.md (no such file)"* ]]; then
    f2_ok "an owned missing path is not stale" "'$L436_OK'; docs/y.md, owned by none, stale"
else
    f2_fail "an owned missing path is not stale" "exit $L436_OK_RC '$L436_OK'; exit $L436_Y_RC '$L436_Y'"
fi

# The plan as it was at the take: the done diff is unchanged by the y line.
/usr/bin/cp "$L436/plan" "$R/PLAN.md" && f2_git "$R" commit -qam "plan without y" >/dev/null
f2 "$R" s1 done "$L436_N"
f2 "$R" s1 take "$L436_X"
f2 "$R" s1 done "$L436_X"
f2 "$R" s1 check; L436_GONE=$F2_OUT; L436_GONE_RC=$F2_RC
if [[ $L436_GONE_RC == 1 && "$L436_GONE" == "check.stale-refs: 2 stale reference(s) in 1 file(s);"* \
    && "$L436_GONE" == *"docs/x.md (no such file)"* && "$L436_GONE" == *"notes/gate.md (no such file)"* ]]; then
    f2_ok "closed without the file: stale again" "docs/x.md and notes/gate.md named"
else
    f2_fail "closed without the file: stale again" "exit $L436_GONE_RC '$L436_GONE'"
fi
