# shellcheck shell=bash
# Never print the same thing twice, and print stable bytes first (#476, #477).
#
# About 97% of agent tokens are cache reads, so a byte printed once is paid on
# every later turn. A repeat `war start`, `war context` or `war status` by the
# SAME agent session in the same checkout says `unchanged (<digest8>)` for each
# part it already delivered; the stable part of every agent-facing answer
# (start, context, status, prime) carries no timestamp, absolute path or
# per-checkout id, and so is byte-identical across two clones at different
# paths, with the volatile state (claim, place, ages) after it.
#
# Each claim beside its refusal:
# - Two clones at different paths print byte-identical stable sections.
#   Refused: the check flags a pair that differs (a planted path in one).
# - A repeat start by the same session is under 400 bytes and says unchanged;
#   so do a repeat context and status.
#   Refused: with no session id the repeat is the full answer; another session
#   is told nothing is unchanged; `--full` reprints; after a ticket edit the
#   changed lines are printed (`+ `/`- `) while the part that did not change is not.
# - The pointers name the rules by path:line, the check of each item, and the
#   paths, with no body: the rule's own text is absent from start.

echo "== a repeat prints only what changed; stable bytes come first (#477) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
DO_WAR="$REPO_ROOT/${WAR#./}"
do_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
do_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
DO_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$DO_T")
DO_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
do_war() { local d=$1; shift; (cd "$d" && "${DO_ENV[@]}" "$DO_WAR" "$@" </dev/null 2>&1); }

# do_fixture DIR: a repository with a rule (a requirement, a constraint, an ADR's
# current rule), and a ticket that implements them. Ticket and rule ids are
# written, not drawn, so two clones hold the same bytes.
do_fixture() {
    local d=$1
    mkdir -p "$d/docs/work/t-0372" "$d/docs/adr/atoms" "$d/src/api" && echo a >"$d/src/api/a.rs"
    git -C "$d" init -q -b main
    do_war "$d" init --done-test true >/dev/null
    cat >"$d/SPEC.md" <<'SPEC'
---
format: openwarrant/1.0
profile: spec
uuid: 01a0e1c2-0b7d-7c11-8f2e-5d6c7b8a9e01
version: 0.3.0
summary: Password reset for the account service.
---
# Account service

## Purpose
Users who forget a password regain access without support staff.

## Scope
In: reset by email link. Out: SMS.

## REQ-reset-1 · requirement — a reset link works once
statement: RULEBODY-REQ a reset link MUST be accepted at most once.
rationale: a reused link is a takeover path.
verify: reuse a consumed link; expect refusal.

## CON-1 · constraint — no new datastore
statement: RULEBODY-CON reset state MUST live in the existing accounts database.
constrains REQ-reset-1
SPEC
    printf -- '---\nschema: oh.war/atom/v1\nadr_uuid: 01a239b1-960f-79c5-bec4-5b100977ad19\nlocal_alias: CT-ADR-0001\nrole: adr\njurisdiction: bound\norder: 30\nclassification: internal\nstatus: accepted\n---\n\n# ADR CT-0001: Solver profile\n\n## Status\n\nAccepted 2026-10-01.\n\n## Decision\n\nBASE the first rule.\n\n## Current rule\nbuilt_from am-1\n\nThe solver profile MUST stay under 2 MB, measured on the release build of the reference model with caching off, RULEBODY-ADR.\n\n## Amendment 1 (accepted 2026-11-01) — size\nstatus: accepted\ndate: 2026-11-01\n\nAM-1 text.\n' >"$d/docs/adr/atoms/CT-ADR-0001-solver.md"
    printf -- '---\nformat: openwarrant/1.0\nprofile: ticket\nalias: t-0372\nuuid: 01a0e1c2-0b7d-7c11-8f2e-5d6c7b8a9e72\nsummary: Password reset by email.\nimplements: REQ-reset-1, CT-ADR-0001\npaths: src/api/**\n---\n# Password reset by email\n\n## Intent\nUsers reset a password with a link sent by email.\n\n## Checklist\n- [ ] Email template (i-4d11)\n- [ ] Endpoint (i-4d12)\n\n## CHK-test-1 · check — template\nrun: true\non: done\nevaluates i-4d11\n' >"$d/docs/work/t-0372/t-0372-reset.md"
    (cd "$d" && "${DO_ENV[@]}" git add -A && "${DO_ENV[@]}" git commit -qm seed) >/dev/null 2>&1
}
# do_stable TEXT: the part of an answer before its state (the claim line, the
# counts line, the open list).
do_stable() { sed -e '/^claimed by /,$d' -e '/^From `/,$d' <<<"$1"; }

do_sess() { local d=$1; shift; (cd "$d" && "${DO_ENV[@]}" OPENWARRANT_SESSION_ID=sess-372 "$DO_WAR" "$@" </dev/null 2>&1); }
DO_A="$DO_T/a/repo"; DO_B="$DO_T/b-longer-parent/repo"; DO_N="$DO_T/n/repo"
mkdir -p "$DO_A" "$DO_B" "$DO_N"
do_fixture "$DO_A"; do_fixture "$DO_B"; do_fixture "$DO_N"
[[ -f "$DO_B/docs/work/t-0372/t-0372-reset.md" ]] || { printf 'PLANT SETUP FAILED: fixture\n' >&2; exit 9; }

# ---- the first of each: one session in two clones; no session in a third ----------
for c in A B; do
    d=DO_$c; d=${!d}
    printf -v "DO_PRIME_$c" '%s' "$(do_war "$d" view prime)"
    printf -v "DO_PRIME2_$c" '%s' "$(do_war "$d" view prime)"
    printf -v "DO_STATUS_$c" '%s' "$(do_war "$d" status)"
    printf -v "DO_CTX_$c" '%s' "$(do_war "$d" context t-0372)"
    printf -v "DO_START_$c" '%s' "$(do_sess "$d" start t-0372)"
done
DO_START_N1=$(do_war "$DO_N" start t-0372)
DO_START_NS2=$(do_war "$DO_N" start t-0372)
DO_CTX_N1=$(do_war "$DO_N" context t-0372)
DO_CTX_NS2=$(do_war "$DO_N" context t-0372)
DO_STATUS_N1=$(do_war "$DO_N" status)
DO_STATUS_NS2=$(do_war "$DO_N" status)

# ---- stable sections are byte-identical across clones --------------------------------
do_same() { # NAME A B: identical, and no path of either clone in it
    if [[ "$2" == "$3" && "$2" != *"$DO_T"* && -n "$2" ]]; then
        do_ok "$1 is byte-stable across clones" "$(printf '%s' "$2" | wc -c) bytes, no absolute path"
    else
        do_fail "$1 is byte-stable across clones" "$(diff <(printf '%s\n' "$2") <(printf '%s\n' "$3") | head -n 4 | tr '\n' '|')"
    fi
}
do_same "start (before its state)" "$(do_stable "$DO_START_A")" "$(do_stable "$DO_START_B")"
do_same "context" "$DO_CTX_A" "$DO_CTX_B"
do_same "status" "$DO_STATUS_A" "$DO_STATUS_B"
# prime's open list carries the claim state: the stable part is before it.
do_same "prime (before its state)" "$(do_stable "$DO_PRIME_A")" "$(do_stable "$DO_PRIME_B")"
if [[ "$DO_PRIME_A" == "$DO_PRIME2_A" ]]; then
    do_ok "prime twice is identical" "$(printf '%s' "$DO_PRIME_A" | wc -c) bytes"
else
    do_fail "prime twice is identical" "$(diff <(printf '%s\n' "$DO_PRIME_A") <(printf '%s\n' "$DO_PRIME2_A") | head -n 4 | tr '\n' '|')"
fi
# no timestamp in what comes first
if ! grep -qE '[0-9]{4}-[0-9]{2}-[0-9]{2}[T ][0-9]{2}:[0-9]{2}| ago' <<<"$(do_stable "$DO_START_A")
$DO_CTX_A
$(do_stable "$DO_PRIME_A")"; then
    do_ok "no timestamp in the stable parts" "start, context, prime"
else
    do_fail "no timestamp in the stable parts" "a timestamp or an age is printed before the state"
fi
# Refused: the check does flag two outputs that differ.
if [[ "$(do_stable "$DO_START_A")" != "$(do_stable "$DO_START_A")$DO_A" && "x$DO_A" == *"$DO_T"* ]]; then
    do_ok "a differing pair is flagged" "an appended path is not equal, and names the temp root"
else
    do_fail "a differing pair is flagged" "the comparison cannot go red"
fi

# ---- the pointers: lines, never bodies ---------------------------------------------
if grep -q '^## Pointers' <<<"$DO_START_A" \
    && grep -qE '^SPEC.md:[0-9]+ — REQ-reset-1: a reset link works once$' <<<"$DO_START_A" \
    && grep -qE '^docs/adr/atoms/CT-ADR-0001-solver.md:[0-9]+ — current rule: ' <<<"$DO_START_A" \
    && grep -q '^item i-4d11: true$' <<<"$DO_START_A" && grep -q '^item i-4d12: no test$' <<<"$DO_START_A" \
    && grep -q '^paths: src/api/\*\*$' <<<"$DO_START_A" \
    && [[ $(sed -n '/^## Pointers/,/^$/p' <<<"$DO_START_A" | grep -c .) -le 10 ]]; then
    do_ok "start points at rules, checks, paths" "path:line, one line each, at most 10 lines"
else
    do_fail "start points at rules, checks, paths" "$(sed -n '/^## Pointers/,/^$/p' <<<"$DO_START_A" | head -n 12 | tr '\n' '|')"
fi
if [[ "$DO_START_A" != *RULEBODY* ]]; then
    do_ok "no rule body is printed" "RULEBODY-REQ/-CON/-ADR absent from start"
else
    do_fail "no rule body is printed" "a rule's text is in start"
fi

# ---- a repeat in the same session --------------------------------------------------
DO_S1=$DO_START_B
DO_S2=$(do_sess "$DO_B" start t-0372)
DO_BYTES=$(printf '%s' "$DO_S2" | wc -c)
if [[ "$DO_S1" == "$DO_START_B"* || "$(do_stable "$DO_S1")" == "$(do_stable "$DO_START_B")" ]] \
    && [[ $DO_BYTES -le 400 ]] && [[ $(grep -c 'unchanged (' <<<"$DO_S2") -eq 3 ]] \
    && grep -qE 'brief: unchanged \([0-9a-f]{8}\)' <<<"$DO_S2" && grep -q '^claimed by runner' <<<"$DO_S2"; then
    do_ok "a repeat start is unchanged, in budget" "$DO_BYTES bytes against $(printf '%s' "$DO_S1" | wc -c) the first time"
else
    do_fail "a repeat start is unchanged, in budget" "$DO_BYTES bytes: $(head -c 300 <<<"$DO_S2" | tr '\n' '|')"
fi
DO_C1=$(do_sess "$DO_B" context t-0372); DO_C2=$(do_sess "$DO_B" context t-0372)
DO_T1=$(do_sess "$DO_B" status);         DO_T2=$(do_sess "$DO_B" status)
if [[ "$DO_C1" == "$DO_CTX_B" && "$DO_C2" == context*"unchanged ("* && ${#DO_C2} -lt 120 \
    && -n "$DO_T1" && "$DO_T1" != *unchanged* && "$DO_T2" == "status: unchanged ("* ]]; then
    do_ok "a repeat context and status are unchanged" "context ${#DO_C1} -> ${#DO_C2} bytes, status ${#DO_T1} -> ${#DO_T2}"
else
    do_fail "a repeat context and status are unchanged" "context: $(head -c 120 <<<"$DO_C2" | tr '\n' '|') status: $(head -c 120 <<<"$DO_T2" | tr '\n' '|')"
fi
# The record is under the git common dir, and never tracked.
DO_COMMON=$(git -C "$DO_B" rev-parse --git-common-dir)
case $DO_COMMON in /*) ;; *) DO_COMMON="$DO_B/$DO_COMMON" ;; esac
if [[ -n "$(ls "$DO_COMMON/openwarrant/seen" 2>/dev/null)" && -z "$(git -C "$DO_B" ls-files | grep -i seen)" \
    && -z "$(git -C "$DO_B" status --porcelain | grep -i seen)" ]]; then
    do_ok "the record is not tracked" "$(ls "$DO_COMMON/openwarrant/seen" | head -n 1) under the git common dir"
else
    do_fail "the record is not tracked" "$(ls "$DO_COMMON/openwarrant" 2>&1 | tr '\n' ' ')"
fi

# ---- refusals ------------------------------------------------------------------------
# No session id: the second is the full answer, never `unchanged`.
if [[ "$DO_START_NS2" != *unchanged* && "$DO_START_NS2" == "$DO_START_N1" \
    && "$DO_CTX_NS2" == "$DO_CTX_N1" && "$DO_STATUS_NS2" == "$DO_STATUS_N1" && "$DO_STATUS_NS2" != *unchanged* ]]; then
    do_ok "no session id: never a delta" "the second start, context and status are the full answer"
else
    do_fail "no session id: never a delta" "$(head -c 200 <<<"$DO_START_NS2" | tr '\n' '|')"
fi
# Another session on the same checkout has not been given it.
DO_OTHER=$(cd "$DO_B" && "${DO_ENV[@]}" OPENWARRANT_SESSION_ID=sess-other "$DO_WAR" context t-0372 </dev/null 2>&1)
if [[ "$DO_OTHER" == "$DO_CTX_B" ]]; then
    do_ok "another session is told everything" "context ${#DO_OTHER} bytes, no unchanged"
else
    do_fail "another session is told everything" "$(head -c 160 <<<"$DO_OTHER" | tr '\n' '|')"
fi
# --full reprints.
DO_F=$(do_sess "$DO_B" start t-0372 --full)
DO_CF=$(do_sess "$DO_B" context t-0372 --full)
if [[ "$(do_stable "$DO_F")" == "$(do_stable "$DO_S1")" && "$DO_F" != *unchanged* && "$DO_CF" == *"## Records"* ]]; then
    do_ok "--full reprints" "start $(printf '%s' "$DO_F" | wc -c) bytes, context ${#DO_CF}"
else
    do_fail "--full reprints" "$(head -c 200 <<<"$DO_F" | tr '\n' '|')"
fi
# After a ticket edit, the changed part is said (its new lines, and the old ones gone); what did not change is not.
sed -i 's/^- \[ \] Endpoint (i-4d12)$/- [ ] Endpoint (i-4d12)\n- [ ] EDITED-ITEM (i-4d13)/' "$DO_B/docs/work/t-0372/t-0372-reset.md"
(cd "$DO_B" && "${DO_ENV[@]}" git add -A && "${DO_ENV[@]}" git commit -qm edit) >/dev/null 2>&1
DO_E=$(do_sess "$DO_B" start t-0372)
if [[ "$DO_E" == *"+ - [ ] EDITED-ITEM"* && "$DO_E" == *"brief: changed ("* && "$DO_E" == *"close: unchanged ("* \
    && $(printf '%s' "$DO_E" | wc -c) -lt $(printf '%s' "$DO_S1" | wc -c) ]]; then
    do_ok "an edited ticket says what changed" "$(printf '%s' "$DO_E" | wc -c) bytes against $(printf '%s' "$DO_S1" | wc -c): the new item, the rest unchanged"
else
    do_fail "an edited ticket says what changed" "$(head -c 300 <<<"$DO_E" | tr '\n' '|')"
fi
DO_E2=$(do_sess "$DO_B" start t-0372)
if [[ "$DO_E2" != *EDITED-ITEM* && "$DO_E2" == *"unchanged ("* && $(printf '%s' "$DO_E2" | wc -c) -le 400 ]]; then
    do_ok "and then it is unchanged again" "$(printf '%s' "$DO_E2" | wc -c) bytes"
else
    do_fail "and then it is unchanged again" "$(head -c 300 <<<"$DO_E2" | tr '\n' '|')"
fi
