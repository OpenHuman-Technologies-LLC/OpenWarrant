# shellcheck shell=bash
# One ticket layout (#455).
#
# Each claim beside its refusal:
# - Tickets `war admin import table` wrote under docs/tickets/ are named by
#   `war admin doctor`; `war admin migrate` moves them (and their journals) to
#   docs/work/ keeping their aliases, after which doctor is quiet.
# - Refused: a repository whose tickets are all in docs/work/ gets no layout
#   warning; the agents-md block names docs/work/.

echo "== one ticket layout (#455) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
TL_WAR="$REPO_ROOT/${WAR#./}"
tl_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
tl_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
TL_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$TL_T")
TL_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
tl_in() { local d=$1; shift; (cd "$d" && "${TL_ENV[@]}" "$@" </dev/null 2>&1); }

TL_R="$TL_T/repo"
mkdir -p "$TL_R" && tl_in "$TL_R" git init -q -b main >/dev/null && tl_in "$TL_R" "$TL_WAR" init --format 1 >/dev/null \
    || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
printf '## Plan\n\n| Milestone | Outcome | Depends |\n|---|---|---|\n| A1 | First thing | |\n| A2 | Second thing | A1 |\n' > "$TL_R/plan.md"

# Refusal: nothing old yet, no layout warning.
none=$(tl_in "$TL_R" "$TL_WAR" admin doctor)
tl_in "$TL_R" "$TL_WAR" admin import table plan.md --section Plan >/dev/null
ids=$(ls "$TL_R/docs/tickets" 2>/dev/null | sed -n 's/^\(t-[0-9a-f]*\)\.md$/\1/p' | sort | tr '\n' ' ')
before=$(tl_in "$TL_R" "$TL_WAR" admin doctor)
tl_in "$TL_R" "$TL_WAR" admin migrate >/dev/null
after=$(tl_in "$TL_R" "$TL_WAR" admin doctor)
kept=1
TL_VT=$(tl_in "$TL_R" "$TL_WAR" view tickets)
for id in $ids; do
    compgen -G "$TL_R/docs/work/$id/$id-*.md" >/dev/null && [[ -f "$TL_R/docs/work/$id/journal.jsonl" && ! -e "$TL_R/docs/tickets/$id.md" ]] || kept=0
    [[ "$TL_VT" == *"$id "* ]] || kept=0
done
if ! grep -q 'doctor.ticket-layout' <<<"$none" && grep -q 'doctor.ticket-layout' <<<"$before" \
    && ! grep -q 'doctor.ticket-layout' <<<"$after" && [[ -n "$ids" && $kept -eq 1 ]]; then
    tl_ok "imported tickets move to docs/work" "doctor names $ids; after migrate: same ids, journals moved, doctor quiet"
else
    tl_fail "imported tickets move to docs/work" "ids '$ids' kept $kept; before: $(grep -c ticket-layout <<<"$before") after: $(grep -c ticket-layout <<<"$after") none: $(grep -c ticket-layout <<<"$none")"
fi

tl_in "$TL_R" "$TL_WAR" admin agents-md --block >/dev/null
blk=$(cat "$TL_R/AGENTS.md")
if grep -q 'docs/work/' <<<"$blk" && ! grep -q "Don't read.*docs/tickets/ directly" <<<"$blk"; then
    tl_ok "the agents-md block names docs/work" "points at the live layout"
else
    tl_fail "the agents-md block names docs/work" "$(grep -n 'docs/' <<<"$blk" | head -n 3)"
fi
