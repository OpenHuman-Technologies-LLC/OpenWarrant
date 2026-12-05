# shellcheck shell=bash
# war upgrade refuses what it must, and keeps what is not its own (#512).
#
# Each claim beside its refusal:
# - A dirty tree is refused, naming the path, writing nothing; clean, the
#   same repository upgrades.
# - --keep-signing with no keys in [signers] is refused, writing nothing;
#   with keys it carries `sign` onto each Warrant 1.x wanted signed.
# - A file under a 1.x install directory that is not a version 1.x shipped
#   stays; the shipped one beside it goes (also in 404).
# - The repository's hooks run on the upgrade commit: a pre-commit hook that
#   refuses stops it with the hook's words and the changes left in place; the
#   next run finishes the same upgrade (only its own changes are in the
#   tree), and an unrelated change beside them is still refused.
# - In a 1.x repository `war admin upgrade` is the same command.

echo "== war upgrade: its refusals (#512) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L407

R="$L407/dirty"
f2_fixture alpha11 "$R"
echo change >>"$R/README.md"
L407_A=$(f2_treehash "$R")
f2 "$R" "" upgrade; L407_OUT=$F2_OUT; L407_RC=$F2_RC
L407_B=$(f2_treehash "$R")
f2_git "$R" checkout -q -- README.md
f2 "$R" "" admin upgrade; L407_CLEAN_RC=$F2_RC
if [[ $L407_RC == 1 && "$L407_OUT" == "upgrade.dirty: "*"README.md"* && "$L407_A" == "$L407_B" && $L407_CLEAN_RC == 0 ]] \
    && grep -q 'format = 2' "$R/openwarrant.toml"; then
    f2_ok "a dirty tree is refused" "'$L407_OUT'; clean, war admin upgrade passes"
else
    f2_fail "a dirty tree is refused" "exit $L407_RC '$L407_OUT'; clean $L407_CLEAN_RC"
fi

R="$L407/nosigners"
f2_fixture alpha11 "$R"
L407_A=$(f2_treehash "$R")
f2 "$R" "" upgrade --keep-signing; L407_OUT=$F2_OUT; L407_RC=$F2_RC
L407_B=$(f2_treehash "$R")
R2="$L407/signers"
f2_fixture sep2026 "$R2"
mkdir -p "$R2/docs/authority"
/usr/bin/cp "$REPO_ROOT/conformance/fixtures/upgrade/alpha7/docs/authority/allowed_signers" "$R2/docs/authority/"
f2_git "$R2" add -A && f2_git "$R2" commit -qm keys
f2 "$R2" "" upgrade --keep-signing; L407_KEEP=$F2_OUT; L407_KEEP_RC=$F2_RC
L407_SIGNED=$(grep -l '^sign = \["casey"\]$' "$R2"/work/*.md 2>/dev/null | wc -l)
if [[ $L407_RC == 1 && "$L407_OUT" == "upgrade.keep-signing: "* && "$L407_A" == "$L407_B" \
    && $L407_KEEP_RC == 0 && $L407_SIGNED -ge 1 ]]; then
    f2_ok "--keep-signing needs signers" "refused without keys, nothing written; with keys $L407_SIGNED document(s) keep sign"
else
    f2_fail "--keep-signing needs signers" "exit $L407_RC '$L407_OUT'; with keys $L407_KEEP_RC, $L407_SIGNED signed; '$L407_KEEP'"
fi

R="$L407/notours"
f2_fixture alpha7 "$R"
f2 "$R" "" upgrade; L407_OUT=$F2_OUT
if [[ -f "$R/.claude/skills/war-grill/SKILL.md" && ! -e "$R/.claude/skills/war/SKILL.md" ]] \
    && grep -q '^keep .claude/skills/war-grill/SKILL.md: it differs' <<<"$L407_OUT" \
    && grep -q '^remove .claude/skills/war/SKILL.md: a file 1.x shipped' <<<"$L407_OUT"; then
    f2_ok "a file 1.x did not ship stays" "war-grill/SKILL.md kept and said so; war/SKILL.md removed"
else
    f2_fail "a file 1.x did not ship stays" "$L407_OUT"
fi

R="$L407/hook"
f2_fixture sep2026 "$R"
printf '#!/bin/sh\necho "hook: no commits today" >&2\nexit 1\n' >"$R/.git/hooks/pre-commit"
chmod +x "$R/.git/hooks/pre-commit"
L407_HEAD=$(f2_git "$R" rev-parse HEAD)
f2 "$R" "" upgrade; L407_OUT=$F2_OUT; L407_RC=$F2_RC
L407_HEAD2=$(f2_git "$R" rev-parse HEAD)
echo stray >"$R/stray.txt"
f2 "$R" "" upgrade; L407_STRAY=$F2_OUT; L407_STRAY_RC=$F2_RC
/usr/bin/rm -f "$R/stray.txt" "$R/.git/hooks/pre-commit"
f2 "$R" "" upgrade; L407_RESUME=$F2_OUT; L407_RESUME_RC=$F2_RC
if [[ $L407_RC == 1 && "$L407_OUT" == *"hook: no commits today"* && "$L407_HEAD" == "$L407_HEAD2" \
    && $L407_STRAY_RC == 1 && "$L407_STRAY" == "upgrade.dirty: "*"stray.txt"* \
    && $L407_RESUME_RC == 0 && "$(tail -1 <<<"$L407_RESUME")" == "upgraded to format 2: "* \
    && "$(f2_git "$R" rev-parse HEAD~1)" == "$L407_HEAD" && -z "$(f2_git "$R" status --porcelain)" ]]; then
    f2_ok "hooks run; an upgrade resumes" "hook refused, its words shown; a stray file refused; then one commit"
else
    f2_fail "hooks run; an upgrade resumes" "exit $L407_RC '$L407_OUT'; stray $L407_STRAY_RC '$L407_STRAY'; resume $L407_RESUME_RC '$L407_RESUME'"
fi
