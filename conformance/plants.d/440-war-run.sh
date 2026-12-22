# shellcheck shell=bash
# `war run <id>`: one document worked by a fresh agent session, in its own
# worktree (Argos 0.8 trial 4: each step of one long session re-reads all of
# it, about 100K tokens a step at the start and 600K at the end; a document
# carries its own brief, so it can be worked without that history).
#
# Each claim beside its refusal:
# - `war run` takes the document for its run session, starts `[run] argv` in
#   the document's worktree with the document on stdin, and returns at once.
#   The run's own `war done` closes it (the run holds the claim); the caller's
#   next war command says once that the run ended, and names its report.
# - Refused: a run cannot start another run (`run.nested`); with no `[run]`
#   and no `[verify]` harness there is no runner (`run.none`); a document
#   another session holds is not taken from it (`take.held`).
# - A run that leaves its document open gives the claim back: the caller can
#   take it afterwards.
# - Outside any repository `war run --help` is the 2.0 verb, not 1.x's.
# - `war take` names the verifier of a document with judged claims, what it
#   is given and what it judges; a document with none gets no such line.

echo "== war run: a document worked by a fresh session =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L440
R="$L440/repo"
mkdir -p "$R"
f2_repo "$R"

# The runner: reads its prompt, does the work, closes the document itself.
cat >"$L440/runner.sh" <<EOF
#!/bin/sh
p=\$(cat)
id=\$(printf '%s' "\$p" | grep -oE 'document, [A-Z][A-Z0-9]*-[0-9A-Z]+' | head -1 | sed 's/document, //')
printf '%s\n' "\$p" >"$L440/prompt.\$id"
pwd >"$L440/cwd.\$id"
case "\$p" in *LEAVE-OPEN*) echo "REPORT: left \$id open"; exit 0;; esac
mkdir -p out && echo made >out/x.txt
"$F2_WAR" done "\$id" >"$L440/done.\$id" 2>&1; echo "rc=\$?" >>"$L440/done.\$id"
echo "REPORT: made out/x.txt for \$id"
EOF
chmod +x "$L440/runner.sh"
printf '\n[run]\nargv = ["%s"]\ntimeout = 60\n' "$L440/runner.sh" >>"$R/openwarrant.toml"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null

l440_ended() {
    local i=0
    until [[ -s "$R/.git/ow/reports/$1-run.txt" ]] || [[ $i -ge 300 ]]; do sleep 0.1; i=$((i + 1)); done
    sleep 0.3
}

# ── a run does the work and closes it ──────────────────────────────────────
f2 "$R" s1 new "Make the output" --owns 'out/**' --done "test -f out/x.txt" --open
L440_A=$(f2_id "$F2_OUT")
f2 "$R" s1 run "$L440_A"
L440_RUN=$F2_OUT; L440_RUN_RC=$F2_RC
l440_ended "$L440_A"
f2 "$R" s1 ls
L440_LS=$F2_OUT
L440_DONE=$(cat "$L440/done.$L440_A" 2>/dev/null)
L440_CWD=$(cat "$L440/cwd.$L440_A" 2>/dev/null)
L440_REPORT=$(cat "$R/.git/ow/reports/$L440_A-run.txt" 2>/dev/null)
L440_LOG=$(f2_git "$R" log --format=%s "work/$L440_A" 2>/dev/null | head -3 | tr '\n' '|')
if [[ $L440_RUN_RC == 0 && "$L440_RUN" == "$L440_A running in "*" as run-$L440_A, up to 1m;"* \
    && -n "$L440_CWD" && "$L440_CWD" != "$R" && "$L440_CWD" != "$R/"* \
    && "$(cat "$L440/prompt.$L440_A" 2>/dev/null)" == *"$L440_A taken: Make the output"* \
    && "$L440_DONE" == "$L440_A done"*"rc=0" \
    && "$L440_LOG" == *"$L440_A: done"* \
    && "$L440_REPORT" == *"REPORT: made out/x.txt for $L440_A"* \
    && "$L440_LS" == *"$L440_A: its run ended; report: .git/ow/reports/$L440_A-run.txt; its branch is work/$L440_A"* ]]; then
    f2_ok "a run works and closes its document" "returned at once; ran in $(basename "$L440_CWD"); its own done closed it; notice and report"
else
    f2_fail "a run works and closes its document" "run $L440_RUN_RC '$L440_RUN'; cwd '$L440_CWD'; done '$L440_DONE'; log '$L440_LOG'; ls '$L440_LS'; report '$L440_REPORT'"
fi

# The notice is said once.
f2 "$R" s1 ls
if [[ "$F2_OUT" != *"its run ended"* ]]; then
    f2_ok "the notice is said once" "the next ls has no notice"
else
    f2_fail "the notice is said once" "'$F2_OUT'"
fi

# ── refusals ───────────────────────────────────────────────────────────────
f2 "$R" s1 new "Second piece" --owns 'two/**' --done "test -f two/x.txt" --open
L440_B=$(f2_id "$F2_OUT")
OPENWARRANT_RUN=run-other f2 "$R" s1 run "$L440_B"
L440_NEST=$F2_OUT; L440_NEST_RC=$F2_RC
f2 "$R" s2 take "$L440_B"
f2 "$R" s1 run "$L440_B"
L440_HELD=$F2_OUT; L440_HELD_RC=$F2_RC
N="$L440/none"
mkdir -p "$N"
f2_repo "$N"
f2 "$N" s1 new "Nothing to run it" --owns 'n/**' --done true --open
L440_N=$(f2_id "$F2_OUT")
f2 "$N" s1 run "$L440_N"
L440_NONE=$F2_OUT; L440_NONE_RC=$F2_RC
if [[ $L440_NEST_RC == 1 && "$L440_NEST" == "run.nested:"* \
    && $L440_HELD_RC != 0 && "$L440_HELD" == *"take.held"* \
    && $L440_NONE_RC == 1 && "$L440_NONE" == "run.none:"* ]]; then
    f2_ok "nested, held and runnerless are refused" "run.nested; take.held; run.none"
else
    f2_fail "nested, held and runnerless are refused" "nested $L440_NEST_RC '$L440_NEST'; held $L440_HELD_RC '$L440_HELD'; none $L440_NONE_RC '$L440_NONE'"
fi

# ── a run that leaves its document open gives the claim back ───────────────
f2 "$R" s1 new "LEAVE-OPEN piece" --owns 'three/**' --done "test -f three/x.txt" --open
L440_C=$(f2_id "$F2_OUT")
f2 "$R" s1 run "$L440_C"
l440_ended "$L440_C"
f2 "$R" s1 take "$L440_C"
L440_BACK=$F2_OUT; L440_BACK_RC=$F2_RC
if [[ $L440_BACK_RC == 0 && "$L440_BACK" == *"$L440_C taken"* ]]; then
    f2_ok "an open run gives the claim back" "the caller took $L440_C after its run ended"
else
    f2_fail "an open run gives the claim back" "take $L440_BACK_RC '$L440_BACK'"
fi

# ── outside any repository, `war run --help` is the 2.0 verb ───────────────
# Argos 0.8 trial 5: run in /var/tmp it printed 1.x's `run` ("The ops / runs
# work kind"), and the agent never used `war run`. Refused: the 1.x help.
mkdir -p "$L440/norepo"
f2 "$L440/norepo" "" run --help
L440_HELP=$F2_OUT
if [[ "$L440_HELP" == *"Work a document in a fresh agent session"* && "$L440_HELP" != *"ops / runs"* ]]; then
    f2_ok "war run --help outside a repository is 2.0's" "$(head -1 <<<"$L440_HELP" | cut -c1-70)"
else
    f2_fail "war run --help outside a repository is 2.0's" "'$(head -3 <<<"$L440_HELP")'"
fi

# ── `war take` names the verifier of a judged document, and only that ──────
# Trial 5: the agent ran `strings` on the binary to find the verifier's prompt.
R2="$L440/judged"
mkdir -p "$R2"
f2_repo "$R2"
f2_verify "$R2" "$L440/ctl2"
f2 "$R2" s1 new "Judged piece" --owns 'j/**' --done true --prove "the piece is judged" --open
L440_J=$(f2_id "$F2_OUT")
f2 "$R2" s1 take "$L440_J"
L440_TJ=$F2_OUT
f2 "$R2" s1 new "Unjudged piece" --owns 'p/**' --done true --open
L440_P=$(f2_id "$F2_OUT")
f2 "$R2" s2 take "$L440_P"
L440_TP=$F2_OUT
if [[ "$L440_TJ" == *"verifier: fake-verifier, blind; given this document, the diff since the take and a checkout of the tree to read and run, it judges only the claims in [done]"* \
    && "$L440_TP" != *"verifier:"* ]]; then
    f2_ok "take names the verifier of a judged document" "$L440_J names it; $L440_P (no claims) does not"
else
    f2_fail "take names the verifier of a judged document" "judged: '$L440_TJ'; unjudged: '$L440_TP'"
fi
