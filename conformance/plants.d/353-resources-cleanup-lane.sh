# shellcheck shell=bash
# The cleanup pass is opt-in and one ticket (OW-ADR-0037, amendment 2026-12-02).
#
# Each claim beside its refusal:
# - With `[lanes] cleanup = true` a lane plan gets one `cleanup` ticket (a
#   join, not a lane) waiting on every work lane, with a 3-line checklist; a
#   third work lane joins its `depends_on` and adds no second ticket
#   (idempotent). `war check` passes over it. Refused: the default (no
#   `[lanes]` key) and `cleanup = false` give no cleanup ticket.
# - A lane's brief names its `war.reuse` paths (`Reuse: …`); a lane without
#   them says nothing of reuse.

echo "== resources: the cleanup lane (OW-ADR-0037) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
CL_WAR="$REPO_ROOT/${WAR#./}"
cl_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
cl_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
CL_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$CL_T")
CL_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
cl_in() { local d=$1; shift; (cd "$d" && "${CL_ENV[@]}" "$@" </dev/null 2>&1); }
cl_repo() { mkdir -p "$1" && cl_in "$1" git init -q -b main >/dev/null && cl_in "$1" "$CL_WAR" init --format 1 >/dev/null; }
cl_lanes() { cl_in "$1" "$CL_WAR" status | grep '^lane '; }

CL_R="$CL_T/repo"
cl_repo "$CL_R" || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
printf '\n[lanes]\ncleanup = true\n' >> "$CL_R/openwarrant.toml"
CL_A=$(cl_in "$CL_R" "$CL_WAR" lane new api --paths src/api --reuse src/core/registry.rs | sed -n 's/^lane api \([^ ]*\) .*/\1/p')
CL_B=$(cl_in "$CL_R" "$CL_WAR" lane new db --paths src/db | sed -n 's/^lane db \([^ ]*\) .*/\1/p')
first=$(cl_in "$CL_R" "$CL_WAR" status | grep -c '^join .* cleanup ')
CL_C=$(cl_in "$CL_R" "$CL_WAR" lane new web --paths src/web | sed -n 's/^lane web \([^ ]*\) .*/\1/p')
row=$(cl_in "$CL_R" "$CL_WAR" status | grep '^join .* cleanup ')
n=$(grep -c . <<<"$row")
nlane=$(cl_lanes "$CL_R" | grep -c '^lane cleanup ')
CL_ID=$(awk '{print $2; exit}' <<<"$row")
nitems=$(grep -c '^- \[ \]' "$(tk "$CL_R/docs/tickets/$CL_ID.md")" 2>/dev/null)
cl_in "$CL_R" "$CL_WAR" check >/dev/null; crc=$?
if [[ -n "$CL_A" && -n "$CL_B" && -n "$CL_C" && $first -eq 1 && $n -eq 1 && $nlane -eq 0 && $nitems -eq 3 \
    && "$row" == *"$CL_A"* && "$row" == *"$CL_B"* && "$row" == *"$CL_C"* && $crc -eq 0 ]]; then
    cl_ok "one cleanup ticket, after every lane" "3-line checklist, waits on $CL_A, $CL_B, $CL_C; a third lane added no second; no cleanup lane; check passes"
else
    cl_fail "one cleanup ticket, after every lane" "first $first, now $n, lanes $nlane, items $nitems, check $crc: $row"
fi

# Refusals: the default, and an explicit false, give no cleanup ticket.
CL_F="$CL_T/off"
cl_repo "$CL_F" || { printf 'PLANT SETUP FAILED: second repository\n' >&2; exit 9; }
CL_G="$CL_T/off2"
cl_repo "$CL_G" || { printf 'PLANT SETUP FAILED: third repository\n' >&2; exit 9; }
printf '\n[lanes]\ncleanup = false\n' >> "$CL_G/openwarrant.toml"
for d in "$CL_F" "$CL_G"; do
    cl_in "$d" "$CL_WAR" lane new api --paths src/api >/dev/null
    cl_in "$d" "$CL_WAR" lane new db --paths src/db >/dev/null
done
offs=0
for d in "$CL_F" "$CL_G"; do
    st=$(cl_in "$d" "$CL_WAR" status)
    if [[ "$(cl_lanes "$d" | grep -c .)" -eq 2 && "$st" != *"cleanup"* ]]; then offs=$((offs + 1)); fi
done
if [[ $offs -eq 2 ]]; then
    cl_ok "cleanup is opt-in" "default and cleanup = false: two work lanes, no cleanup ticket"
else
    cl_fail "cleanup is opt-in" "$(cl_in "$CL_F" "$CL_WAR" status | tr '\n' '|')"
fi

# Briefs: Reuse on api, none on db.
CL_I=$(cl_in "$CL_R" "$CL_WAR" create "api work" --lane api | sed -n 's/^\([a-z][a-z]*-[0-9a-f][0-9a-f]*\)  .*/\1/p' | head -n 1)
cl_in "$CL_R" "$CL_WAR" create "db work" --lane db >/dev/null
cl_in "$CL_R" "$CL_WAR" create "web work" --lane web >/dev/null
cl_in "$CL_R" git add -A >/dev/null && cl_in "$CL_R" git commit -qm plan >/dev/null
api=$(cl_in "$CL_R" "$CL_WAR" start --lane api)
db=$(cl_in "$CL_R" "$CL_WAR" start --lane db --as other)
if [[ "$api" == *"Reuse: src/core/registry.rs"* && "$db" != *"Reuse:"* ]]; then
    cl_ok "a lane brief names what to reuse" "api says Reuse: src/core/registry.rs; db says nothing"
else
    cl_fail "a lane brief names what to reuse" "api: $(grep -i reuse <<<"$api") db: $(grep -i reuse <<<"$db")"
fi
