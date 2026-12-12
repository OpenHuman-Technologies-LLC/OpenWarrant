# shellcheck shell=bash
# Output an agent reads costs context: bounded, and only what applies (alpha.10).
#
# Refused: `war done` on a lane item with 500 files changed outside the lane
#   still refuses `lane.outside-paths` and writes nothing, but the message
#   groups by directory, shows at most 10 names, and names a full list that
#   holds all 500 under .git/openwarrant/reports/.
# Accepted/shown: `war create` is one line; `war status --verbose` in a repository
#   with only tickets and lanes prints no Corpus Status tables; `war view prime`
#   carries the lane recipe (the plan workflow, OW-ADR-0040) once a lane exists
#   (and not before); `war start --json` names a host instruction file without
#   inlining it.

echo "== output stays bounded =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
OC_WAR="$REPO_ROOT/${WAR#./}"
oc_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
oc_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
OC_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$OC_T")
OC_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
oc_war() { (cd "$OC_T" && "${OC_ENV[@]}" "$OC_WAR" "$@" </dev/null 2>/dev/null); }
oc_git() { (cd "$OC_T" && "${OC_ENV[@]}" git "$@" >/dev/null 2>&1); }
oc_id() { python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["id"])' 2>/dev/null; }
mkdir -p "$OC_T/src" "$OC_T/vendor/lib/sub" && echo a >"$OC_T/src/a.rs"
(cd "$OC_T" && "${OC_ENV[@]}" git init -q -b main && "${OC_ENV[@]}" "$OC_WAR" init --format 1 >/dev/null 2>&1) \
    || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
# Before any lane: the prime has no recipe.
prime=$(oc_war view prime)
grep -q 'war plan lane apply' <<<"$prime" && oc_fail "no lane, no recipe" "prime carries it" \
    || oc_ok "no lane, no recipe" "prime has no lane recipe"
block=$(oc_war admin agents-md --block --stdout)
grep -q 'war plan lane apply' <<<"$block" \
    && oc_fail "no lane, no block recipe" "block carries it" || oc_ok "no lane, no block recipe" "block has no lane recipe"
oc_war plan lane new core --paths 'src/**' >/dev/null
created=$(oc_war create "capped work" --lane core --item "step" --test true)
OC_I=${created%% *}
oc_git add -A && oc_git commit -qm seed
if [[ $(wc -l <<<"$created") -eq 1 && "$created" == *"capped work"*"lane core"*"1 item"* && ${#created} -lt 120 ]]; then
    oc_ok "create is one line" "$created"
else
    oc_fail "create is one line" "$created"
fi
prime=$(oc_war view prime)
grep -q 'war plan lane apply' <<<"$prime" && grep -q 'war start --lane' <<<"$prime" \
    && oc_ok "lane recipe in prime" "carried once a lane exists" || oc_fail "lane recipe in prime" "absent"
block=$(oc_war admin agents-md --block --stdout)
grep -q 'war plan lane apply' <<<"$block" \
    && oc_ok "lane recipe in the block" "carried once a lane exists" || oc_fail "lane recipe in the block" "absent"
status=$(oc_war status --verbose)
if ! grep -q 'Corpus Status' <<<"$status" && ! grep -q 'SAS §' <<<"$status" && ! grep -q 'Requirements (' <<<"$status"; then
    oc_ok "ticket-only status" "no corpus tables"
else
    oc_fail "ticket-only status" "$(head -c 200 <<<"$status")"
fi
printf '# Rules\n\nSECRET-HOST-TEXT\n' >"$OC_T/AGENTS.md"
oc_git add -A && oc_git commit -qm host
started=$(oc_war --json start --lane core)
if grep -q 'host:AGENTS.md' <<<"$started" && ! grep -q 'SECRET-HOST-TEXT' <<<"$started"; then
    oc_ok "start --json names host file" "path and digest, no body"
else
    oc_fail "start --json names host file" "$(grep -c SECRET-HOST-TEXT <<<"$started") body copies"
fi
for i in $(seq 1 500); do echo "$i" >"$OC_T/vendor/lib/sub/f$i.c"; done
out=$(oc_war --json done "$OC_I")
rule=$(python3 -c 'import json,sys
d=json.load(sys.stdin); print(" ".join(x.get("rule","") for x in d.get("diagnostics",[]) if x.get("severity")=="error"))' <<<"$out" 2>/dev/null)
msg=$(python3 -c 'import json,sys
d=json.load(sys.stdin); print(" ".join(x.get("message","") for x in d.get("diagnostics",[])))' <<<"$out" 2>/dev/null)
report=$(grep -o '[^ ]*\.git/openwarrant/reports/[^ )]*\.txt' <<<"$msg" | head -1)
if [[ "$rule" == "lane.outside-paths" && ${#msg} -lt 1500 && "$msg" == *"500 files"* && -f "$report" \
    && $(wc -l <"$report") -eq 500 && "$msg" == *"git checkout -- vendor/lib/"* ]]; then
    oc_ok "500 outside files refused, capped" "${#msg} bytes; full list of $(wc -l <"$report") in $(basename "$report")"
else
    oc_fail "500 outside files refused, capped" "rule=$rule len=${#msg} report=$report"
fi
