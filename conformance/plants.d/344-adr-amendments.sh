# shellcheck shell=bash
# ADR amendments as records (OW-ADR-0039, #451). One ADR of 25 amendments:
# am-15 supersedes am-2, am-16 partly supersedes am-7, am-20 rejected,
# am-21 withdrawn, am-24 and am-25 proposed. Each claim has its refusal.
# - `war context <ADR>` fits the default budget, the current rule first, then
#   the in-force amendments newest first; superseded/rejected/withdrawn text
#   appears only as [S] stubs (refusal: AM-2-TEXT is absent).
# - `--history` gives every amendment's text, am-2 included.
# - `<ADR>#am-15` gives am-15 and am-2; an unknown am-99 is refused.
# - `war check` is silent on the clean ADR, and fires
#   adr.amendment-status-inconsistent (heading vs record), adr.current-rule-stale
#   (an accepted amendment missing from built_from) and adr.oversize (warning).
# - `war admin migrate adr-amendments` drafts nothing on disk without --apply;
#   with it, an unannotated ADR gets record lines and a Current rule stub.

echo "== ADR amendments: the rule in force, not the history =="
AA_TMP=$(mktemp -d)
AA_WAR="$REPO_ROOT/${WAR#./}"
AA_ADR="$AA_TMP/repo/docs/adr/atoms/CT-ADR-0001-solver.md"
aa_ok() { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
aa_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
aa_war() {
    env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u OPENWARRANT_SESSION_ID -u KATANA_SESSION_ID \
        -u CODEX_THREAD_ID -u CODEX_SESSION_ID -u CLAUDE_CODE_SESSION_ID \
        -u OPENCODE_SESSION_ID -u OPENCODE OPENWARRANT_NO_CACHE=1 \
        OPENWARRANT_ACTOR=plant timeout 120 "$AA_WAR" --root "$AA_TMP/repo" "$@" </dev/null
}
# aa_fixture [mismatch|bare]: mismatch puts "proposed" in am-10's heading over
# its accepted record; bare writes headings only, no record lines.
aa_fixture() {
    local mode=${1:-} n st head rel rec built=""
    for n in $(seq 1 23); do
        case $n in 2|20|21) ;; *) built="$built${built:+, }am-$n" ;; esac
    done
    {
        printf -- '---\nschema: oh.war/atom/v1\nadr_uuid: 01a239b1-960f-79c5-bec4-5b100977ad19\nlocal_alias: CT-ADR-0001\nrole: adr\njurisdiction: bound\norder: 30\nclassification: internal\nstatus: accepted\n---\n\n# ADR CT-0001: Solver profile\n\n## Status\n\nAccepted 2026-10-01.\n\n## Context\n\nBASE-CONTEXT-TEXT why a profile.\n\n## Decision\n\nBASE-DECISION-TEXT the first rule.\n\n'
        [[ $mode == bare ]] || printf '## Current rule\nbuilt_from %s\n\nCURRENT-RULE-TEXT the rule as it stands.\n\n' "$built"
        for n in $(seq 1 25); do
            st=accepted rel="" head=""
            case $n in
                15) rel=$'\nsupersedes am-2' head="; supersedes amendment 2" ;;
                16) rel=$'\npartly_supersedes am-7' head="; partly supersedes amendment 7" ;;
                20) st=rejected ;;
                21) st=withdrawn ;;
                24|25) st=proposed ;;
            esac
            local hs=$st
            [[ $n == 10 && $mode == mismatch ]] && hs=proposed
            rec=$(printf 'status: %s\ndate: 2026-11-%02d%s' "$st" "$n" "$rel")$'\n'
            [[ $mode == bare ]] && rec=""
            printf '## Amendment %d (%s 2026-11-%02d) — change %d%s\n%s\nAM-%d-TEXT %s\n\n' \
                "$n" "$hs" "$n" "$n" "$head" "$rec" "$n" "$(printf 'detail %.0s' $(seq 1 50))"
        done
    } > "$AA_ADR"
}
mkdir -p "$AA_TMP/repo"
git -C "$AA_TMP/repo" init -q .
aa_war init --format 1 >/dev/null 2>&1
mkdir -p "$(dirname "$AA_ADR")"
aa_fixture
git -C "$AA_TMP/repo" add -A >/dev/null 2>&1
git -C "$AA_TMP/repo" -c user.email=plant@invalid -c user.name=plant -c commit.gpgSign=false commit -qm fixture >/dev/null 2>&1

AA_OUT=$(aa_war context CT-ADR-0001 2>&1)
AA_FIRST=$(grep -m4 '^\[' <<<"$AA_OUT" | sed -n '2,4p' | cut -d' ' -f2 | tr '\n' ' ')
if [[ ${#AA_OUT} -le 16000 && $AA_FIRST == "CT-ADR-0001#current-rule CT-ADR-0001#am-23 CT-ADR-0001#am-22 " ]] \
    && grep -q '^CURRENT-RULE-TEXT' <<<"$AA_OUT" && grep -q '^AM-23-TEXT' <<<"$AA_OUT" \
    && grep -q '^AM-7-TEXT' <<<"$AA_OUT" && grep -q 'am-7 .*\[partly superseded by am-16\]' <<<"$AA_OUT"; then
    aa_ok "default: current rule, then newest" "${#AA_OUT} bytes; $AA_FIRST"
else
    aa_fail "default: current rule, then newest" "${#AA_OUT} bytes; first: $AA_FIRST"
fi
if grep -q '^\[S\] CT-ADR-0001#am-2 .*\[superseded by am-15\]' <<<"$AA_OUT" \
    && grep -q '^\[S\] CT-ADR-0001#am-20 .*\[rejected\]' <<<"$AA_OUT" \
    && grep -q '^\[S\] CT-ADR-0001#am-21 .*\[withdrawn\]' <<<"$AA_OUT" \
    && ! grep -q -e 'AM-2-TEXT' -e 'AM-20-TEXT' -e 'AM-21-TEXT' <<<"$AA_OUT"; then
    aa_ok "dead amendments only as stubs" "am-2, am-20, am-21 by title; no text"
else
    aa_fail "dead amendments only as stubs" "$(grep -e 'am-2 ' -e 'AM-2-TEXT' <<<"$AA_OUT" | head -c 300)"
fi
AA_HIST=$(aa_war context CT-ADR-0001 --history 2>&1)
AA_N=$(grep -c '^AM-[0-9]*-TEXT' <<<"$AA_HIST")
if [[ $AA_N == 25 ]] && grep -q '^AM-2-TEXT' <<<"$AA_HIST" && grep -q '^BASE-DECISION-TEXT' <<<"$AA_HIST"; then
    aa_ok "--history gives everything" "25 amendments' text, am-2 included"
else
    aa_fail "--history gives everything" "$AA_N amendment texts"
fi
AA_ONE=$(aa_war context 'CT-ADR-0001#am-15' 2>&1)
if grep -q '^AM-15-TEXT' <<<"$AA_ONE" && grep -q '^AM-2-TEXT' <<<"$AA_ONE" && ! grep -q '^AM-3-TEXT' <<<"$AA_ONE"; then
    aa_ok "#am-15 brings what it supersedes" "am-15 and am-2, nothing else"
else
    aa_fail "#am-15 brings what it supersedes" "$(grep '^\[' <<<"$AA_ONE" | head -c 300)"
fi
aa_war context 'CT-ADR-0001#am-99' >"$AA_TMP/o" 2>&1; AA_RC=$?
if [[ $AA_RC -ne 0 ]] && grep -q 'context.target-unknown' "$AA_TMP/o"; then
    aa_ok "an unknown amendment is refused" "context.target-unknown, exit $AA_RC"
else
    aa_fail "an unknown amendment is refused" "exit $AA_RC: $(head -c 200 "$AA_TMP/o")"
fi

AA_CHK=$(aa_war check 2>&1)
if ! grep -q 'adr\.' <<<"$AA_CHK"; then
    aa_ok "check: clean ADR is silent" "no adr.* finding"
else
    aa_fail "check: clean ADR is silent" "$(grep 'adr\.' <<<"$AA_CHK" | head -c 300)"
fi
aa_fixture mismatch
AA_CHK=$(aa_war check 2>&1)
if grep -q 'ERROR adr.amendment-status-inconsistent .*am-10' <<<"$AA_CHK"; then
    aa_ok "check: heading/record mismatch" "adr.amendment-status-inconsistent on am-10"
else
    aa_fail "check: heading/record mismatch" "$(grep 'adr\.' <<<"$AA_CHK" | head -c 300)"
fi
aa_fixture
sed -i 's/, am-23$//' "$AA_ADR"
AA_CHK=$(aa_war check 2>&1)
if grep -q 'ERROR adr.current-rule-stale .*am-23' <<<"$AA_CHK" && ! grep -q 'inconsistent' <<<"$AA_CHK"; then
    aa_ok "check: stale current rule" "adr.current-rule-stale names am-23"
else
    aa_fail "check: stale current rule" "$(grep 'adr\.' <<<"$AA_CHK" | head -c 300)"
fi
aa_fixture
sed -i "s/^AM-5-TEXT /AM-5-TEXT $(printf 'x%.0s' $(seq 1 6000)) /; s/^AM-6-TEXT /AM-6-TEXT $(printf 'x%.0s' $(seq 1 6000)) /" "$AA_ADR"
AA_CHK=$(aa_war check 2>&1)
if grep -q 'WARN adr.oversize' <<<"$AA_CHK" && ! grep -q 'ERROR adr\.' <<<"$AA_CHK"; then
    aa_ok "check: oversize is a warning" "adr.oversize, no adr error"
else
    aa_fail "check: oversize is a warning" "$(grep 'adr\.' <<<"$AA_CHK" | head -c 300)"
fi

aa_fixture bare
AA_SUM=$(sha256sum "$AA_ADR")
AA_DRY=$(aa_war admin migrate adr-amendments CT-ADR-0001 2>&1)
if [[ $(sha256sum "$AA_ADR") == "$AA_SUM" ]] && grep -q 'am-15: status accepted · date 2026-11-15 · supersedes am-2' <<<"$AA_DRY"; then
    aa_ok "migrate: dry run writes nothing" "drafts am-15 supersedes am-2"
else
    aa_fail "migrate: dry run writes nothing" "$(head -c 300 <<<"$AA_DRY")"
fi
aa_war admin migrate adr-amendments CT-ADR-0001 --apply >/dev/null 2>&1
AA_CHK=$(aa_war check 2>&1)
if grep -q '^## Current rule$' "$AA_ADR" && grep -q '^partly_supersedes am-7$' "$AA_ADR" \
    && ! grep -q 'ERROR adr\.' <<<"$AA_CHK"; then
    aa_ok "migrate --apply annotates" "record lines and a Current rule stub; check clean"
else
    aa_fail "migrate --apply annotates" "$(grep -c '^status:' "$AA_ADR") record(s)"
fi

[[ -n "$AA_TMP" && "$AA_TMP" == */tmp.* ]] && /usr/bin/rm -rf "$AA_TMP"
unset AA_TMP AA_WAR AA_ADR AA_OUT AA_FIRST AA_HIST AA_N AA_ONE AA_RC AA_CHK AA_SUM AA_DRY
unset -f aa_ok aa_fail aa_war aa_fixture
