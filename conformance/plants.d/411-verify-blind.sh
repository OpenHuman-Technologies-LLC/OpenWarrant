# shellcheck shell=bash
# The blind verifier sees the packet and the tree, nothing of the worker's
# session, and can neither sign nor change the work (FORMAT-2.0 §4.4).
# A fake verifier stands in for a model.
#
# Each claim beside its refusal:
# - A marker in the worker's harness session variables, in its ignored
#   working notes, in a transcript beside the repository and in the notes
#   directory its harness names never reaches the verifier: not in the
#   packet, not in its environment, not in its working directory. A second
#   marker put into the work itself does reach it, in the diff and the
#   tree, so the search would have found the first.
# - The verifier's environment lacks every harness session variable and
#   SSH_AUTH_SOCK and SSH_AGENT_PID, all set for the worker; a planted line
#   is found by the same scan.
# - Inside the verifier, `war done` and `war new` refuse (verify.read-only),
#   so a verifier cannot close or add work, nor start another verifier.

echo "== the blind verifier: no transcript, no session, no signing agent =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L411
R="$L411/repo"
mkdir -p "$R"
f2_repo "$R"
printf 'notes/\n' >"$R/.gitignore"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L411/ctl"
f2_verify "$R" "$CTL"
L411_M="TRANSCRIPT-MARKER-7Q4Z"
printf '%s\nWORK-MARKER-3K8P\n' "$L411_M" >"$CTL/marker"
cat >"$CTL/also" <<SH
"$F2_WAR" done 2>&1; echo "rc=\$?"
"$F2_WAR" new "Sneak in more work" --done true 2>&1; echo "rc=\$?"
SH

f2 "$R" perf new "Tokens refresh before expiry" --owns 'auth/**' --done true
L411_ID=$(f2_id "$F2_OUT")
L411_F="$R/work/tokens-refresh-before-expiry.md"
f2_claim "$L411_F" prove "a token is refreshed a minute early" "Read auth/t.txt."
mkdir -p "$R/auth" "$R/notes" "$L411/child-notes"
echo "WORK-MARKER-3K8P in the change" >"$R/auth/t.txt"
echo "my reasoning: $L411_M" >"$R/notes/scratch.md"
echo "{\"role\":\"assistant\",\"text\":\"$L411_M\"}" >"$L411/transcript.jsonl"
echo "$L411_M" >"$L411/child-notes/notes.md"

L411_VARS=(CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID GEMINI_SESSION_ID
    ANTIGRAVITY_CONVERSATION_ID CLAUDECODE CLAUDE_CODE_ENTRYPOINT CLAUDE_CODE_CHILD_SESSION OPENCODE)
L411_ENV=()
for v in "${L411_VARS[@]}"; do L411_ENV+=("$v=$L411_M"); done
L411_ENV+=("CLAUDE_CODE_CHILD_NOTES_DIR=$L411/child-notes" "SSH_AUTH_SOCK=$L411/agent.sock" "SSH_AGENT_PID=4242")
f2run "$R" perf env "${L411_ENV[@]}" "$F2_WAR" done "$L411_ID"
L411_DONE=$F2_HEAD; L411_DONE_RC=$F2_RC
L411_N=$(cat "$CTL/calls" 2>/dev/null || echo 0)
L411_PACKET="$CTL/packet.$L411_N"

# ── the packet and the tree carry the work, not the session ────────────────
L411_IN_PACKET=$(grep -c "$L411_M" "$L411_PACKET" 2>/dev/null)
L411_IN_ENV=$(grep -c "$L411_M" "$CTL/env.$L411_N" 2>/dev/null)
L411_FOUND=$(cat "$CTL/found.$L411_N" 2>/dev/null | tr '\n' ' ')
L411_WORK_PACKET=$(grep -c 'WORK-MARKER-3K8P' "$L411_PACKET" 2>/dev/null)
if [[ $L411_N == 1 && $L411_IN_PACKET == 0 && $L411_IN_ENV == 0 && "$L411_FOUND" == "WORK-MARKER-3K8P " \
    && $L411_WORK_PACKET -ge 1 && "$(grep -c '^## ' "$L411_PACKET")" == 5 && "$L411_DONE" == "$L411_ID done" ]]; then
    f2_ok "the packet carries no transcript" "marker in session vars, ignored notes, a transcript, CLAUDE_CODE_CHILD_NOTES_DIR: absent; the work's marker: in the diff and the tree"
else
    f2_fail "the packet carries no transcript" "calls $L411_N; marker in packet $L411_IN_PACKET env $L411_IN_ENV; found in its tree '$L411_FOUND'; work marker in packet $L411_WORK_PACKET; done exit $L411_DONE_RC '$L411_DONE'"
fi

# ── the environment: no session, no signing agent ──────────────────────────
l411_scan() { grep -oE '^(CLAUDE_CODE_SESSION_ID|OPENCODE_SESSION_ID|CODEX_THREAD_ID|CODEX_SESSION_ID|GEMINI_SESSION_ID|ANTIGRAVITY_CONVERSATION_ID|OPENWARRANT_SESSION_ID|CLAUDECODE|CLAUDE_CODE_ENTRYPOINT|CLAUDE_CODE_CHILD_SESSION|CLAUDE_CODE_CHILD_NOTES_DIR|OPENCODE|SSH_AUTH_SOCK|SSH_AGENT_PID)=' "$1" | tr '\n' ' '; }
L411_LEAK=$(l411_scan "$CTL/env.$L411_N")
{ cat "$CTL/env.$L411_N"; echo "SSH_AUTH_SOCK=/planted"; } >"$F2_T/l411-env-planted"
if [[ -s "$CTL/env.$L411_N" && -z $L411_LEAK && -n "$(l411_scan "$F2_T/l411-env-planted")" ]] \
    && grep -qx 'OPENWARRANT_VERIFIER=1' "$CTL/env.$L411_N"; then
    f2_ok "no session variable, no SSH agent" "${#L411_VARS[@]} session vars, OPENWARRANT_SESSION_ID, SSH_AUTH_SOCK, SSH_AGENT_PID removed; a planted one is found"
else
    f2_fail "no session variable, no SSH agent" "leaked: '$L411_LEAK'"
fi

# ── a verifier cannot change the work ──────────────────────────────────────
L411_ALSO=$(cat "$CTL/also.$L411_N" 2>/dev/null)
L411_REFUSED=$(grep -c '^verify.read-only: war \(done\|new\) refused inside a blind verifier' <<<"$L411_ALSO")
if [[ $L411_REFUSED == 2 && $(grep -c '^rc=1$' <<<"$L411_ALSO") == 2 && $L411_N == 1 ]]; then
    f2_ok "a verifier cannot close or add work" "war done, war new inside it: verify.read-only, exit 1; no second verifier ran"
else
    f2_fail "a verifier cannot close or add work" "refused $L411_REFUSED, calls $L411_N: $L411_ALSO"
fi
