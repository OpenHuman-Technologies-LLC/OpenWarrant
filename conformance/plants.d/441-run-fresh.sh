# shellcheck shell=bash
# `[run] fresh = true`: one document per agent session, never one it wrote
# (alpha.20). Each step of a session re-reads all of it, so a document worked
# in the session that planned it pays for the whole plan on every step (Argos
# 0.8 trial 6: one 1,009-step session; a fresh session per document would
# have used a fifth of the tokens). The document is the handoff, given once.
#
# An agent's session is stood in for by a script named `claude`: the process
# a harness is known by (lease.rs `harness_of`).
#
# Each claim beside its refusal:
# - An agent's `war new` leaves the document open and names `war run`; its
#   `war take` of a document it wrote is refused (`take.fresh`), naming
#   `war run`; `war run` works it.
# - An agent's session may take one document it did not write; a second is
#   refused. A run takes only its own document.
# - Never a person's shell: `war new` takes and `war take` works as before.
# - Never without a runner: with `[run] fresh` but no harness to run, an
#   agent's `war new` takes as before.

echo "== [run] fresh: one document per agent session =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L441
R="$L441/repo"
mkdir -p "$R" "$L441/bin"
f2_repo "$R"
cat >"$L441/bin/claude" <<EOF
#!/bin/sh
CLAUDE_CODE_SESSION_ID="\$AGENT" "$F2_WAR" "\$@"
EOF
chmod +x "$L441/bin/claude"
cat >"$L441/runner.sh" <<EOF
#!/bin/sh
p=\$(cat)
id=\$(printf '%s' "\$p" | grep -oE 'document, [A-Z][A-Z0-9]*-[0-9A-Z]+' | head -1 | sed 's/document, //')
mkdir -p one && echo made >one/x.txt
"$F2_WAR" done "\$id" >"$L441/done.\$id" 2>&1
echo "REPORT: made one/x.txt"
EOF
chmod +x "$L441/runner.sh"
printf '\n[run]\nargv = ["%s"]\ntimeout = 60\nfresh = true\n' "$L441/runner.sh" >>"$R/openwarrant.toml"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
# l441 REPO AGENT ARGS...: war as the agent session AGENT.
l441() { local d=$1; AGENT=$2 f2run "$d" "" "$L441/bin/claude" "${@:3}"; }

# ── what an agent writes, a fresh session works ────────────────────────────
l441 "$R" a1 new "Piece one" --owns 'one/**' --done "test -f one/x.txt"
L441_A=$(f2_id "$F2_OUT"); L441_NEW=$F2_OUT; L441_NEW_RC=$F2_RC
l441 "$R" a1 take "$L441_A"
L441_TAKE=$F2_OUT; L441_TAKE_RC=$F2_RC
l441 "$R" a1 run "$L441_A"
L441_RUN=$F2_OUT; L441_RUN_RC=$F2_RC
if [[ $L441_NEW_RC == 0 && "$L441_NEW" == "$L441_A open: \`war run $L441_A\` works it in a fresh session given only this document" \
    && $L441_TAKE_RC == 1 && "$L441_TAKE" == "take.fresh: $L441_A: this session wrote it; \`war run $L441_A\` works it in a fresh session, given only the document" \
    && $L441_RUN_RC == 0 && "$L441_RUN" == "$L441_A: its run ended (exit 0); $L441_A is done"* ]]; then
    f2_ok "an agent's own document goes to a run" "new left it open naming war run; take.fresh; war run closed it"
else
    f2_fail "an agent's own document goes to a run" "new $L441_NEW_RC '$L441_NEW'; take $L441_TAKE_RC '$L441_TAKE'; run $L441_RUN_RC '$L441_RUN'"
fi

# ── one document per agent session; a run only its own ─────────────────────
f2 "$R" p1 new "Piece two" --owns 'two/**' --done true --open
L441_B=$(f2_id "$F2_OUT")
f2 "$R" p1 new "Piece three" --owns 'three/**' --done true --open
L441_C=$(f2_id "$F2_OUT")
l441 "$R" a2 take "$L441_B"
L441_FIRST=$F2_OUT; L441_FIRST_RC=$F2_RC
l441 "$R" a2 take "$L441_C"
L441_SECOND=$F2_OUT; L441_SECOND_RC=$F2_RC
OPENWARRANT_RUN=run-ELSE f2 "$R" "" take "$L441_C"
L441_RUNS=$F2_OUT; L441_RUNS_RC=$F2_RC
if [[ $L441_FIRST_RC == 0 && "$L441_FIRST" == "$L441_B taken"* \
    && $L441_SECOND_RC == 1 && "$L441_SECOND" == "take.fresh: $L441_C: this session already worked $L441_B; \`war run $L441_C\` works it in a fresh session" \
    && $L441_RUNS_RC == 1 && "$L441_RUNS" == "take.fresh: $L441_C: a run works only its own document, ELSE; \`war run $L441_C\` works it in a fresh session" ]]; then
    f2_ok "one per agent session; a run only its own" "first take worked; the second take.fresh; a run's take of another take.fresh"
else
    f2_fail "one per agent session; a run only its own" "first $L441_FIRST_RC '$L441_FIRST'; second $L441_SECOND_RC '$L441_SECOND'; run $L441_RUNS_RC '$L441_RUNS'"
fi

# ── never a person's shell ─────────────────────────────────────────────────
f2 "$R" p1 new "Piece four" --owns 'four/**' --done true
L441_D=$(f2_id "$F2_OUT"); L441_P=$F2_OUT; L441_P_RC=$F2_RC
f2 "$R" p1 take "$L441_C"
L441_PT=$F2_OUT; L441_PT_RC=$F2_RC
if [[ $L441_P_RC == 0 && "$L441_P" == "$L441_D taken"* && $L441_PT_RC == 0 && "$L441_PT" == "$L441_C taken"* ]]; then
    f2_ok "a person's shell is never refused" "new took $L441_D; take of a second worked"
else
    f2_fail "a person's shell is never refused" "new $L441_P_RC '$L441_P'; take $L441_PT_RC '$L441_PT'"
fi

# ── never without a runner ─────────────────────────────────────────────────
N="$L441/none"
mkdir -p "$N"
f2_repo "$N"
printf '\n[run]\nfresh = true\n' >>"$N/openwarrant.toml"
f2_git "$N" add -A && f2_git "$N" commit -qm "war init" >/dev/null
l441 "$N" a3 new "Unrunnable piece" --owns 'u/**' --done true
L441_N=$F2_OUT; L441_N_RC=$F2_RC
if [[ $L441_N_RC == 0 && "$L441_N" == *" taken"* && "$L441_N" != *"war run"* ]]; then
    f2_ok "no runner, no rule" "with nothing to run it, an agent's new took it"
else
    f2_fail "no runner, no rule" "new $L441_N_RC '$L441_N'"
fi
