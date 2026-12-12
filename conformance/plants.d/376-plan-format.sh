# shellcheck shell=bash
# The plan format (OW-ADR-0040, #495): one document lays out the lanes, and
# every acceptance check carries the test `war done` runs.
#
# Each claim beside its refusal:
# - `war plan lane apply` makes a 2-lane plan's lanes, one ticket each, the items
#   under the plan's ids and each check as its item's test, in ONE call; a
#   second apply writes nothing and says the same bytes as a third.
# - Refused, nothing written, and `war check` refuses the same plan on disk: a
#   check without a test (plan.check-untested), an item without a check
#   (plan.item-unchecked), overlapping lane paths (plan.lane-overlap), a
#   dangling dependency (plan.dangling).
# - `war start --lane` serves the lane's slice with a pointer into the plan,
#   and nothing of the other lane.
# - `war done <item>` runs the linked check's test: refused (check.failed) and
#   nothing ticked while it fails; ticked `observed` once it passes.
# - Measured, the round-1 shape (4 lanes, 20 items, a test each): `war` calls
#   by hand against one `war plan lane apply`, with the same 20 tests either way.

echo "== a plan applies in one call; a check carries its test (OW-ADR-0040) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
PF_WAR="$REPO_ROOT/${WAR#./}"
pf_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
pf_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
PF_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$PF_T")
PF_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1
    OPENWARRANT_SESSION_ID=plant-376)
PF_R="$PF_T/repo"
pf_in()  { (cd "$PF_R" && "${PF_ENV[@]}" "$@" </dev/null 2>&1); }
pf_war() { pf_in "$PF_WAR" "$@"; }
pf_git() { (cd "$PF_R" && "${PF_ENV[@]}" git "$@" >/dev/null 2>&1); }
pf_rules() { python3 -c 'import json,sys
try: d=json.load(sys.stdin)
except Exception: sys.exit(0)
print(" ".join(x.get("rule","") for x in d.get("diagnostics",[]) if x.get("severity") in ("error","unknown")))'; }
# The work documents under repository $1, whichever layout this battery writes.
pf_docs_in() { grep -rlE '^(alias|summary): ' "$1/docs/work" "$1/docs/tickets" 2>/dev/null | sort; }
pf_docs() { pf_docs_in "$PF_R"; }

mkdir -p "$PF_R/src/api" "$PF_R/src/db" "$PF_R/docs/plans" && echo a >"$PF_R/src/api/a.rs" && echo d >"$PF_R/src/db/d.rs"
(cd "$PF_R" && "${PF_ENV[@]}" git init -q -b main && "${PF_ENV[@]}" "$PF_WAR" init --format 1 >/dev/null 2>&1) \
    || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }

pf_plan() {  # pf_plan FILE: the good 2-lane plan
    cat >"$1" <<'EOF'
---
format: openwarrant/1.0
profile: plan
summary: "r1: api then db"
---
# r1

Scope: docs/scope.md

## L-api · lane — the api
paths: src/api/**
war.for: claude

- [ ] the route (i-101)
- [ ] the page (i-102, after i-101)

## L-db · lane — the db
paths: src/db/**
depends_on L-api

- [ ] the table (i-201, after i-102)

## CHK-1 · check — the route exists
run: test -f src/api/a.rs
evaluates i-101

## CHK-17 · check — the page is done
run: test -f src/api/page.done
evaluates i-102

## CHK-3 · check — the table holds
run: true
evaluates i-201
EOF
}
pf_plan "$PF_R/docs/plans/r1.md"
pf_git add -A && pf_git commit -qm seed

# ---- refusals first: nothing may be written by any of them.
pf_bad() {  # pf_bad LABEL RULE SED-EXPR: the good plan, edited, applied and checked
    local label=$1 rule=$2 expr=$3 before after out rules
    pf_plan "$PF_R/docs/plans/bad.md"
    sed -i "$expr" "$PF_R/docs/plans/bad.md"
    before=$(pf_docs)
    out=$(pf_war --json plan lane apply bad)
    rules=$(pf_rules <<<"$out")
    after=$(pf_docs)
    if [[ " $rules " == *" $rule "* && "$before" == "$after" && -z "$after" ]]; then
        pf_ok "refused: $label" "$rule; nothing written"
    else
        pf_fail "refused: $label" "rules [$rules], docs before [$before] after [$after]"
    fi
    rules=$(pf_war --json check | pf_rules)
    if [[ " $rules " == *" $rule "* ]]; then
        pf_ok "war check refuses: $label" "$rule"
    else
        pf_fail "war check refuses: $label" "rules [$rules]"
    fi
    rm -f "$PF_R/docs/plans/bad.md"
}
pf_bad "a check without a test" plan.check-untested '/^run: true$/d'
pf_bad "an item without a check" plan.item-unchecked 's/^evaluates i-201$/evaluates i-102/'
pf_bad "overlapping lane paths" plan.lane-overlap 's/^depends_on L-api$//; s#^paths: src/db/\*\*#paths: src/**#'
pf_bad "a dangling dependency" plan.dangling 's/^depends_on L-api$/depends_on L-nope/'

# The good plan passes the same check: the refusals were the edits, not the shape.
PF_GOOD=$(pf_war --json check | pf_rules)
[[ " $PF_GOOD " != *" plan."* ]] && pf_ok "war check passes the good plan" "no plan.* error" \
    || pf_fail "war check passes the good plan" "$PF_GOOD"

# ---- one call applies it.
PF_N=0
PF_OUT=$(pf_war plan lane apply r1); PF_N=$((PF_N + 1))
PF_SHOW=$(pf_war --json plan lane show r1)
PF_IDS=$(python3 -c 'import json,sys
d=json.load(sys.stdin)["result"]
print(" ".join((l.get("applied") or {}).get("lane","-")+"/"+(l.get("applied") or {}).get("ticket","-") for l in d["lanes"]))' <<<"$PF_SHOW" 2>/dev/null)
PF_API_T=$(awk '{print $1}' <<<"$PF_IDS" | cut -d/ -f2)
PF_DB_T=$(awk '{print $2}' <<<"$PF_IDS" | cut -d/ -f2)
PF_API_DOC=$(grep -rlE "^alias: \"?$PF_API_T\"?\$" "$PF_R/docs" 2>/dev/null | head -1)
PF_DB_DOC=$(grep -rlE "^alias: \"?$PF_DB_T\"?\$" "$PF_R/docs" 2>/dev/null | head -1)
if [[ $PF_N -eq 1 && "$PF_IDS" =~ ^[tw]-[0-9a-f]+/[tw]-[0-9a-f]+\ [tw]-[0-9a-f]+/[tw]-[0-9a-f]+$ ]] \
    && [[ -n "$PF_API_DOC" && -n "$PF_DB_DOC" ]] \
    && grep -q '(i-101)$' "$PF_API_DOC" && grep -q '(i-102, after i-101)$' "$PF_API_DOC" \
    && grep -q '^## CHK-17 · check' "$PF_API_DOC" && grep -q '^evaluates i-102$' "$PF_API_DOC" \
    && grep -q "(i-201, after $PF_API_T/i-102)\$" "$PF_DB_DOC" && grep -q '^## CHK-3 · check' "$PF_DB_DOC" \
    && ! grep -q 'CHK-17' "$PF_DB_DOC"; then
    pf_ok "a 2-lane plan applies in one call" "$PF_IDS; items under the plan's ids, each check in its lane"
else
    pf_fail "a 2-lane plan applies in one call" "ids [$PF_IDS] out: $(head -c 300 <<<"$PF_OUT")"
fi
pf_git add -A && pf_git commit -qm applied
PF_AGAIN=$(pf_war plan lane apply r1)
PF_THIRD=$(pf_war plan lane apply r1)
PF_DIRTY=$(cd "$PF_R" && git status --porcelain)
if [[ "$PF_AGAIN" == "$PF_THIRD" && "$PF_AGAIN" == *"applied, nothing new"* && -z "$PF_DIRTY" ]]; then
    pf_ok "applying again writes nothing" "same bytes twice, clean tree"
else
    pf_fail "applying again writes nothing" "dirty [$PF_DIRTY] $(head -c 200 <<<"$PF_AGAIN")"
fi

# ---- the slice, and the done gate runs the linked test.
PF_START=$(pf_war start --lane api)
if [[ "$PF_START" == *"plan: docs/plans/r1.md:"*"(L-api)"* && "$PF_START" == *"i-102: test -f src/api/page.done"* \
    && "$PF_START" != *"i-201"* ]]; then
    pf_ok "start serves the lane's slice" "plan pointer, item tests, no other lane"
else
    pf_fail "start serves the lane's slice" "$(head -c 400 <<<"$PF_START")"
fi
PF_D1=$(pf_war done "$PF_API_T/i-101" --note route)
PF_D2=$(pf_war --json done "$PF_API_T/i-102" --note page)
PF_D2R=$(pf_rules <<<"$PF_D2")
if [[ "$PF_D1" == *"observed"*"CHK-1"* && " $PF_D2R " == *" check.failed "* ]] \
    && grep -q '^- \[ \] the page (i-102' "$PF_API_DOC"; then
    pf_ok "done refuses while the check fails" "CHK-17 failed; i-102 not ticked"
else
    pf_fail "done refuses while the check fails" "d1: $(head -c 120 <<<"$PF_D1") d2: [$PF_D2R]"
fi
echo done >"$PF_R/src/api/page.done"
PF_D3=$(pf_war done "$PF_API_T/i-102" --note page)
if [[ "$PF_D3" == *"observed"*"CHK-17 passed"* ]] && grep -q '^- \[x\] the page (i-102' "$PF_API_DOC"; then
    pf_ok "done runs the linked check" "CHK-17 passed; i-102 ticked observed"
else
    pf_fail "done runs the linked check" "$(head -c 300 <<<"$PF_D3")"
fi

# ---- the round-1 shape, measured: by hand against one apply.
PF_H="$PF_T/hand" PF_P="$PF_T/plan"
for d in "$PF_H" "$PF_P"; do
    mkdir -p "$d/docs/plans" && for l in a b c d; do mkdir -p "$d/src/$l" && echo x >"$d/src/$l/x.rs"; done
    (cd "$d" && "${PF_ENV[@]}" git init -q -b main && "${PF_ENV[@]}" "$PF_WAR" init --format 1 >/dev/null 2>&1) \
        || { printf 'PLANT SETUP FAILED: round-1 repository\n' >&2; exit 9; }
done
pf_at() { local d=$1; shift; (cd "$d" && "${PF_ENV[@]}" "$PF_WAR" "$@" </dev/null 2>&1); }
# Each `war` invocation by hand is counted where it runs (never in a subshell).
PF_HAND=0
prev=
for l in a b c d; do
    PF_HAND=$((PF_HAND + 1))
    if [[ -z "$prev" ]]; then pf_at "$PF_H" plan lane new "$l" --paths "src/$l/**" >/dev/null
    else pf_at "$PF_H" plan lane new "$l" --paths "src/$l/**" --after "$prev" >/dev/null; fi
    PF_HAND=$((PF_HAND + 1))
    t=$(pf_at "$PF_H" create "lane $l" --lane "$l" --item "$l one" --item "$l two" --item "$l three" \
        --item "$l four" --item "$l five" | awk '{print $1; exit}')
    doc=$(grep -rlE "^alias: \"?$t\"?\$" "$PF_H/docs" | head -1)
    for i in $(grep -oE '\(i-[0-9a-f]+' "$doc" | tr -d '('); do
        PF_HAND=$((PF_HAND + 1))
        pf_at "$PF_H" plan add "$t/$i" --test "test -f src/$l/x.rs" >/dev/null
    done
    prev=$l
done
{
    printf -- '---\nformat: openwarrant/1.0\nprofile: plan\n---\n# round 1\n'
    prev=
    for l in a b c d; do
        printf '\n## L-%s · lane — lane %s\npaths: src/%s/**\n' "$l" "$l" "$l"
        [[ -n "$prev" ]] && printf 'depends_on L-%s\n' "$prev"
        printf '\n'
        for n in 1 2 3 4 5; do printf -- '- [ ] %s %s (i-%s0%s)\n' "$l" "$n" "$l" "$n"; done
        prev=$l
    done
    for l in a b c d; do for n in 1 2 3 4 5; do
        printf '\n## CHK-%s%s · check — %s %s holds\nrun: test -f src/%s/x.rs\nevaluates i-%s0%s\n' "$l" "$n" "$l" "$n" "$l" "$l" "$n"
    done; done
} >"$PF_P/docs/plans/r1.md"
PF_PLAN=1
pf_at "$PF_P" plan lane apply r1 >/dev/null
PF_HT=$(cat $(pf_docs_in "$PF_H") 2>/dev/null | grep -c '^## CHK-')
PF_PT=$(cat $(pf_docs_in "$PF_P") 2>/dev/null | grep -c '^## CHK-')
printf '      round-1 shape (4 lanes, 20 items, a test each): %s war calls by hand, %s with a plan\n' "$PF_HAND" "$PF_PLAN"
if [[ "$PF_HT" -eq 20 && "$PF_PT" -eq 20 && "$PF_PLAN" -eq 1 && "$PF_HAND" -ge 28 ]]; then
    pf_ok "round-1 shape: one call, same tests" "$PF_HAND calls by hand, 1 by plan; 20 tests each"
else
    pf_fail "round-1 shape: one call, same tests" "tests by hand $PF_HT, by plan $PF_PT; calls $PF_HAND vs $PF_PLAN"
fi
