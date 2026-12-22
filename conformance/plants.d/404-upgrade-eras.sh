# shellcheck shell=bash
# war upgrade: every 1.x era reaches the same minimal 2.0 state (#512;
# FORMAT-2.0 §15, Appendix B).
#
# Each claim beside its refusal:
# - The 2026-09 scaffold, an alpha.7 repository and an alpha.11 one each
#   upgrade in one commit to: openwarrant.toml holding only [project] (name,
#   namespace, format = 2), [signers] where keys were configured, and [check]
#   history naming the folders whose finished records stayed (OW-878E); the 2.0
#   agent block; open work as work/*.md, each validating under `war check`;
#   finished records left in place. The state reader refuses a planted
#   config that kept a 1.x table.
# - The owner's text outside the markers survives byte for byte; a planted
#   edit of it is told apart.
# - A file 1.x shipped is removed; an edited copy of one stays.
# - Testable acceptance becomes a command (a ticket's test, a gate's argv);
#   an obligation with none becomes an agent claim. No `sign` is carried.

echo "== war upgrade: each 1.x era to one minimal 2.0 state (#512) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L404

# l404_tables FILE: the config's top-level tables, sorted, space separated.
l404_tables() { python3 -c 'import sys,tomllib; print(" ".join(sorted(tomllib.load(open(sys.argv[1],"rb")))))' "$1"; }

for era in sep2026 alpha7 alpha11; do
    R="$L404/$era"
    f2_fixture "$era" "$R"
    L404_BEFORE=$(f2_git "$R" rev-parse HEAD)
    f2 "$R" "" upgrade
    L404_OUT=$F2_OUT; L404_RC=$F2_RC
    L404_AFTER=$(f2_git "$R" rev-parse HEAD)
    L404_PARENT=$(f2_git "$R" rev-parse HEAD~1 2>/dev/null)
    L404_STATUS=$(f2_git "$R" status --porcelain)
    L404_TABLES=$(l404_tables "$R/openwarrant.toml")
    L404_WANT="check project"; [[ $era == alpha7 ]] && L404_WANT="check project signers"
    L404_DOCS=$(ls "$R"/work/*.md 2>/dev/null | wc -l)
    f2 "$R" "" check; L404_CHECK=$F2_OUT; L404_CHECK_RC=$F2_RC
    L404_LAST=$(tail -1 <<<"$L404_OUT")
    if [[ $L404_RC == 0 && $L404_PARENT == "$L404_BEFORE" && -z $L404_STATUS \
        && "$L404_TABLES" == "$L404_WANT" && $L404_DOCS -ge 2 && $L404_CHECK_RC == 0 \
        && "$L404_LAST" == "upgraded to format 2: "*" changes in commit "*"; undo: git revert "* \
        && $(grep -c 'format = 2' "$R/openwarrant.toml") == 1 \
        && $(grep -c 'openwarrant:begin' "$R/AGENTS.md") == 1 ]] && ! grep -q 'war start' "$R/AGENTS.md"; then
        f2_ok "$era upgrades to the minimal state" "tables '$L404_TABLES'; $L404_DOCS documents; check exit 0; one commit"
    else
        f2_fail "$era upgrades to the minimal state" "exit $L404_RC; tables '$L404_TABLES'; docs $L404_DOCS; check $L404_CHECK_RC '$L404_CHECK'; status '$L404_STATUS'; '$L404_OUT'"
    fi
    # The refusal: the same reader on a planted config that kept [roles].
    /usr/bin/cp "$R/openwarrant.toml" "$L404/planted.toml" && printf '\n[roles]\nadmin = "vibe"\n' >>"$L404/planted.toml"
    if [[ "$(l404_tables "$L404/planted.toml")" != "$L404_WANT" ]]; then
        f2_ok "$era: a kept 1.x table is told apart" "planted [roles] reads '$(l404_tables "$L404/planted.toml")'"
    else
        f2_fail "$era: a kept 1.x table is told apart" "planted config read as minimal"
    fi
    declare "L404_OUT_$era=$L404_OUT"
done

# The 2026-09 scaffold: a resolved Warrant stays, the open two convert.
R="$L404/sep2026"
L404_REFUND=$(grep -l 'Refund a charge in full' "$R"/work/*.md | head -1)
if [[ -d "$R/docs/warrants/SEP-WAR-0001" && ! -e "$R/docs/warrants/SEP-WAR-0002" && ! -e "$R/docs/warrants/SEP-WAR-0003" \
    && -n $L404_REFUND && $(grep -c '^cmd = "test -f src/lib.rs"$' "$L404_REFUND") == 1 \
    && $(grep -c '^agent = ' "$L404_REFUND") == 1 ]] && ! grep -qi 'sign' "$L404_REFUND" \
    && grep -q 'history docs/warrants: 1 resolved Warrant kept in place' <<<"$L404_OUT_sep2026"; then
    f2_ok "a gate becomes cmd, an obligation agent" "$(basename "$L404_REFUND"): 1 cmd, 1 agent claim; SEP-WAR-0001 kept as history"
else
    f2_fail "a gate becomes cmd, an obligation agent" "refund doc '$L404_REFUND'; $(ls "$R/docs/warrants" | tr '\n' ' ')"
fi
# Its AGENTS.md was the 2026-09 template: only the 2.0 block remains.
if diff -q <(sed -n '/openwarrant:begin/,/openwarrant:end/p' "$R/AGENTS.md") "$R/AGENTS.md" >/dev/null \
    && grep -q 'the 1.x template text (war 12fc2eead) removed' <<<"$L404_OUT_sep2026"; then
    f2_ok "a 1.x template AGENTS.md is replaced" "only the block is left; the template was 1.x's"
else
    f2_fail "a 1.x template AGENTS.md is replaced" "$(head -5 "$R/AGENTS.md")"
fi

# alpha.7: the owner's text survives byte for byte, in both files.
R="$L404/alpha7"
l404_outside() { awk '/openwarrant:begin/{f=1} !f{print} /openwarrant:end/{f=0}' "$1"; }
L404_SRC="$REPO_ROOT/conformance/fixtures/upgrade/alpha7"
L404_A_OK=0
cmp -s <(l404_outside "$R/AGENTS.md") <(l404_outside "$L404_SRC/AGENTS.md.in") \
    && cmp -s <(l404_outside "$R/CLAUDE.md") <(l404_outside "$L404_SRC/CLAUDE.md.in") && L404_A_OK=1
sed 's/Tag from main only./Tag from anywhere./' "$R/AGENTS.md" >"$L404/edited.md"
if [[ $L404_A_OK == 1 ]] && ! cmp -s <(l404_outside "$L404/edited.md") <(l404_outside "$L404_SRC/AGENTS.md.in") \
    && grep -qF "records changes outside \`owns\`, refuses a worker's own verdict" "$R/CLAUDE.md"; then
    f2_ok "owner text outside the markers kept" "AGENTS.md and CLAUDE.md byte-identical outside; a planted edit differs"
else
    f2_fail "owner text outside the markers kept" "$(diff <(l404_outside "$R/AGENTS.md") <(l404_outside "$L404_SRC/AGENTS.md.in") | head -5)"
fi
# alpha.7: the shipped skill goes, the edited one stays; similar titles get distinct.
if [[ ! -e "$R/.claude/skills/war/SKILL.md" && -f "$R/.claude/skills/war-grill/SKILL.md" \
    && $(grep -l '^distinct = "carried over from 1.x"$' "$R"/work/*.md | wc -l) == 1 \
    && -d "$R/docs/tickets/t-aeb4" && ! -e "$R/docs/tickets/t-6cbc" ]] \
    && grep -q '^\[signers\]' "$R/openwarrant.toml" && grep -q '^casey = \["ssh-ed25519 ' "$R/openwarrant.toml" \
    && ! grep -rqi '^sign' "$R"/work/; then
    f2_ok "shipped file removed, edited kept" "war/SKILL.md removed; war-grill/SKILL.md kept; one distinct; [signers] casey"
else
    f2_fail "shipped file removed, edited kept" "$(ls -R "$R/.claude" 2>&1 | tr '\n' ' '); $(grep -c distinct "$R"/work/*.md | tr '\n' ' ')"
fi

# alpha.11: tests become run, the lane folds into its first item, the Order's sign-off is not carried.
R="$L404/alpha11"
L404_INTRO=$(grep -l 'Write the guide intro' "$R"/work/*.md | head -1)
L404_EX=$(grep -l 'Write the guide examples' "$R"/work/*.md | head -1)
L404_NOTES=$(grep -l 'Ship the release notes' "$R"/work/*.md | head -1)
L404_INTRO_ID=$(f2_id "$(grep '^id = ' "$L404_INTRO")")
if grep -q '^owns = \["docs/guide/\*\*"\]$' "$L404_INTRO" && ! grep -q '^owns' "$L404_EX" \
    && grep -q "^after = .*\"$L404_INTRO_ID\"" "$L404_EX" \
    && grep -q '^run = \["test -f README.md"\]$' "$L404_INTRO" \
    && ! grep -qi 'sign' "$L404_NOTES" && grep -q 'not carried over' <<<"$L404_OUT_alpha11" \
    && [[ ! -e "$R/.opencode/plugins/war-annotate/server.js" && ! -e "$R/.gitattributes" && -d "$R/docs/work/w-6267" ]]; then
    f2_ok "lanes, tests and Orders map" "lane paths on $L404_INTRO_ID; examples after it; release notes carry no sign"
else
    f2_fail "lanes, tests and Orders map" "intro '$L404_INTRO' ex '$L404_EX' notes '$L404_NOTES'; $L404_OUT_alpha11"
fi
