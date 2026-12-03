# shellcheck shell=bash
# Claims across worktrees of one session (#457, #458). Each claim beside its
# refusal or negative case:
#   a start settles usage only for the claim held in its own worktree: a
#   second worktree of the same session writes nothing for the first's ticket,
#   and a second start in the same worktree still hands over its own;
#   a start on a live claim is refused naming the holder, the lease and the
#   workspace; once the lease has run out it takes the claim, journals
#   claim_reclaimed from the old holder, and the new holder's done succeeds
#   (the old holder's done was refused until then);
#   a claim whose workspace is no longer a worktree is taken the same way,
#   and refused while the worktree stands;
#   the views show a lapsed claim as expired or workspace gone, a live one plain.

echo "== claims across worktrees: usage per workspace, expired and dead claims =="
for v in OPENWARRANT_SESSION_ID KATANA_SESSION_ID OPENCODE_SESSION_ID OPENCODE CODEX_THREAD_ID CODEX_SESSION_ID \
         CLAUDE_CODE_SESSION_ID OPENWARRANT_ACTOR; do unset "$v"; done
CL_T=$(mktemp -d)
cl_ok() { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
cl_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
CL_WAR="$REPO_ROOT/${WAR#./}"
CL_R="$CL_T/repo"
CL_SID=0f1c2d3e-0000-4000-8000-0000000a8e43
mkdir -p "$CL_T/claude/projects/-fixture" "$CL_R"
cp "$REPO_ROOT/conformance/fixtures/usage/before.jsonl" "$CL_T/claude/projects/-fixture/$CL_SID.jsonl"
# cl_war <actor> <root> args...: one session id for every worktree.
cl_war() {
    local who=$1 root=$2; shift 2
    env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u OPENWARRANT_VERBOSE OPENWARRANT_NO_PROJECTS=1 \
        CLAUDE_CODE_SESSION_ID="$CL_SID" CLAUDE_CONFIG_DIR="$CL_T/claude" CODEX_HOME="$CL_T/no-codex" \
        HERDR_SOCKET_PATH="$CL_T/no.sock" OPENWARRANT_ACTOR="$who" "$CL_WAR" --root "$root" "$@" </dev/null
}
cl_git() { git -C "$CL_R" -c user.name=plant -c user.email=plant@invalid -c commit.gpgsign=false "$@"; }
cl_new() { cl_war a "$CL_R" --json create "$1" | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["id"])'; }
# cl_lapse <ticket>: its lock's lease ran out an hour ago.
cl_lapse() {
    python3 - "$(git -C "$CL_R" rev-parse --path-format=absolute --git-common-dir)/openwarrant/claims/$1.lock" <<'PY'
import json, os, sys, time
p = sys.argv[1]; d = json.load(open(p)); n = int(time.time())
d["since_unix"] = n - 7200; d["lease_until_unix"] = n - 3600; d["lease_until"] = "2000-01-01T00:00:00Z"
json.dump(d, open(p, "w")); os.utime(p, (n - 7200, n - 7200))
PY
}
cl_events() { cat "$(ev "$CL_R" "$1")" 2>/dev/null; }

git -C "$CL_R" init -q -b main .
cl_war a "$CL_R" init --namespace CL >/dev/null 2>&1
CL_1=$(cl_new "One"); CL_2=$(cl_new "Two"); CL_3=$(cl_new "Three"); CL_4=$(cl_new "Four")
cl_git add -A; cl_git commit -qm init
CL_A="$CL_T/wa"; CL_B="$CL_T/wb"; CL_C="$CL_T/wc"
cl_git worktree add -q "$CL_A" -b wa >/dev/null 2>&1
cl_git worktree add -q "$CL_B" -b wb >/dev/null 2>&1
cl_git worktree add -q "$CL_C" -b wc >/dev/null 2>&1

# ---- usage is settled per (session, workspace) ---------------------------------------
cl_war a "$CL_A" start "$CL_1" >/dev/null 2>&1
cl_war b "$CL_B" start "$CL_2" >/dev/null 2>&1
if ! grep -q 'work.usage' <<<"$(cl_events "$CL_1")" && [[ -z $(git -C "$CL_B" status --short) ]] \
    && [[ -z $(git -C "$CL_A" status --short) ]]; then
    cl_ok "a start settles only its own claim" "b's start wrote no usage for a's ticket; no tracked diff in either worktree"
else
    cl_fail "a start settles only its own claim" "$(cl_events "$CL_1" | cut -c1-200) | $(git -C "$CL_B" status --short | tr '\n' '|')"
fi
cl_war a "$CL_A" start "$CL_3" >/dev/null 2>&1
if grep -q 'work.usage' <<<"$(cl_events "$CL_1")" && ! grep -q 'work.usage' <<<"$(cl_events "$CL_2")"; then
    cl_ok "the same worktree still hands over" "a's second start settled a's first ticket, not b's"
else
    cl_fail "the same worktree still hands over" "one: $(grep -c work.usage <<<"$(cl_events "$CL_1")"), two: $(grep -c work.usage <<<"$(cl_events "$CL_2")")"
fi

# ---- a live claim is refused naming holder, lease and workspace -------------------------
CL_OUT=$(cl_war b "$CL_B" start "$CL_3" 2>&1); CL_S=$?
if [[ $CL_S -ne 0 ]] && grep -qF 'work.claimed-by-other' <<<"$CL_OUT" && grep -qF 'claimed by a ' <<<"$CL_OUT" \
    && grep -qF "(workspace ${CL_A##*/})" <<<"$CL_OUT" && grep -qF 'lease runs out in' <<<"$CL_OUT" \
    && ! grep -qF '# ' <<<"$CL_OUT"; then
    cl_ok "a live claim refuses start" "exit $CL_S, work.claimed-by-other naming a, the lease and a's workspace; no brief"
else
    cl_fail "a live claim refuses start" "exit $CL_S: $(tr '\n' '|' <<<"$CL_OUT" | cut -c1-300)"
fi
cl_war b "$CL_B" done "$CL_3" >/dev/null 2>&1; CL_S=$?
if [[ $CL_S -ne 0 ]]; then cl_ok "a live claim refuses done" "exit $CL_S"; else cl_fail "a live claim refuses done" "b closed a's ticket"; fi
CL_VIEW=$(cl_war b "$CL_B" view tickets 2>&1)
if grep -qE "^$CL_3 .*\[claimed: a\]" <<<"$CL_VIEW"; then
    cl_ok "a live claim shows plain" "[claimed: a]"
else
    cl_fail "a live claim shows plain" "$(grep "$CL_3" <<<"$CL_VIEW")"
fi

# ---- an expired claim is shown, then taken --------------------------------------------
cl_lapse "$CL_3"
CL_VIEW=$(cl_war b "$CL_B" view tickets 2>&1)
if grep -qE "^$CL_3 .*\[claimed: a \(expired 1h" <<<"$CL_VIEW"; then
    cl_ok "an expired claim is shown as such" "$(grep -o '\[claimed: a ([^)]*)\]' <<<"$CL_VIEW" | head -1)"
else
    cl_fail "an expired claim is shown as such" "$(grep "$CL_3" <<<"$CL_VIEW")"
fi
CL_OUT=$(cl_war b "$CL_B" start "$CL_3" 2>&1); CL_S=$?
cl_war b "$CL_B" done "$CL_3" >/dev/null 2>&1; CL_S2=$?
if [[ $CL_S -eq 0 && $CL_S2 -eq 0 ]] && grep -qF "# $CL_3" <<<"$CL_OUT" \
    && grep -qE '"from":"a".*"type":"work.claim_reclaimed"' "$(ev "$CL_R" "$CL_3")"; then
    cl_ok "an expired claim is taken" "b's start took it (claim_reclaimed from a), b's done closed it"
else
    cl_fail "an expired claim is taken" "start $CL_S, done $CL_S2: $(tr '\n' '|' <<<"$CL_OUT" | cut -c1-200)"
fi

# ---- a claim whose worktree is gone is dead -------------------------------------------
cl_war c "$CL_C" start "$CL_4" >/dev/null 2>&1
CL_OUT=$(cl_war b "$CL_B" start "$CL_4" 2>&1); CL_S=$?
if [[ $CL_S -ne 0 ]] && grep -qF 'work.claimed-by-other' <<<"$CL_OUT"; then
    cl_ok "a claim in a standing worktree holds" "exit $CL_S"
else
    cl_fail "a claim in a standing worktree holds" "exit $CL_S: $(tr '\n' '|' <<<"$CL_OUT" | cut -c1-200)"
fi
cl_git worktree remove --force "$CL_C" >/dev/null 2>&1
CL_VIEW=$(cl_war b "$CL_B" view tickets 2>&1)
if grep -qE "^$CL_4 .*\[claimed: c \(workspace gone\)\]" <<<"$CL_VIEW"; then
    cl_ok "a dead claim is shown as such" "[claimed: c (workspace gone)]"
else
    cl_fail "a dead claim is shown as such" "$(grep "$CL_4" <<<"$CL_VIEW")"
fi
CL_OUT=$(cl_war b "$CL_B" start "$CL_4" 2>&1); CL_S=$?
if [[ $CL_S -eq 0 ]] && grep -qF "# $CL_4" <<<"$CL_OUT" \
    && grep -qE '"from":"c".*"type":"work.claim_reclaimed"' "$(ev "$CL_R" "$CL_4")"; then
    cl_ok "a dead claim is taken" "claim_reclaimed from c"
else
    cl_fail "a dead claim is taken" "exit $CL_S: $(tr '\n' '|' <<<"$CL_OUT" | cut -c1-200)"
fi

command rm -rf "$CL_T"
unset CL_T CL_WAR CL_R CL_SID CL_A CL_B CL_C CL_1 CL_2 CL_3 CL_4 CL_OUT CL_S CL_S2 CL_VIEW
unset -f cl_ok cl_fail cl_war cl_git cl_new cl_lapse cl_events
