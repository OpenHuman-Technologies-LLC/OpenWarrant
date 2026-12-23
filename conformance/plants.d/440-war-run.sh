# shellcheck shell=bash
# `war run <id>`: one document worked by a fresh agent session, in its own
# worktree (Argos 0.8 trial 4: each step of one long session re-reads all of
# it, about 100K tokens a step at the start and 600K at the end; a document
# carries its own brief, so it can be worked without that history).
#
# Each claim beside its refusal:
# - `war run` takes the document for its run session, starts `[run] argv`
#   with the document on stdin, and waits for it as long as its caller may
#   (alpha.20; trial 6: `war run` was never used, and a caller that had to
#   poll pays a step for each look). The run's own `war done` closes it (the
#   run holds the claim); the reply says how it ended, the document's state,
#   and the run's last words. A caller that waits gets the run in its own
#   checkout when nothing is taken there: nothing to merge.
# - `--wait 0` starts it in the document's worktree and returns at once, for
#   runs side by side; the next war command says once that it ended.
# - A run still going is joined by asking again, never started twice. Its
#   reply names the time left and the lever, `war run <id> --wait <secs>`.
# - A run stopped at `[run] timeout` says so and names that setting.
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
echo x >>"$L440/calls.\$id"
case "\$p" in *SLOW*) sleep 4;; esac
case "\$p" in *HANG*) sleep 30;; esac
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

# ── a waiting run works its document here and says how it ended ──────────
f2 "$R" s1 new "Make the output" --owns 'out/**' --done "test -f out/x.txt" --open
L440_A=$(f2_id "$F2_OUT")
f2 "$R" s1 run "$L440_A"
L440_RUN=$F2_OUT; L440_RUN_RC=$F2_RC
f2 "$R" s1 ls
L440_LS=$F2_OUT
L440_DONE=$(cat "$L440/done.$L440_A" 2>/dev/null)
L440_CWD=$(cat "$L440/cwd.$L440_A" 2>/dev/null)
L440_BRANCH=$(f2_git "$R" branch --list "work/$L440_A")
if [[ $L440_RUN_RC == 0 \
    && "$L440_RUN" == "$L440_A: its run ended (exit 0); $L440_A is done; report: .git/ow/reports/$L440_A-run.txt"$'\n'"REPORT: made out/x.txt for $L440_A" \
    && "$L440_CWD" == "$R" && -f "$R/out/x.txt" && -z "$L440_BRANCH" \
    && "$(cat "$L440/prompt.$L440_A" 2>/dev/null)" == *"$L440_A taken: Make the output"* \
    && "$L440_DONE" == "$L440_A done"*"rc=0" && "$L440_LS" != *"its run ended"* ]]; then
    f2_ok "a waiting run works here and reports" "ran in this checkout, closed by its own done; the reply is its outcome and last words; nothing to merge"
else
    f2_fail "a waiting run works here and reports" "run $L440_RUN_RC '$L440_RUN'; cwd '$L440_CWD'; done '$L440_DONE'; branch '$L440_BRANCH'; ls '$L440_LS'"
fi

# ── --wait 0: its own worktree, at once; the next command says it ended ────
f2 "$R" s1 new "Side output" --owns 'side/**' --done "test -f out/x.txt" --open
L440_W=$(f2_id "$F2_OUT")
f2 "$R" s1 run "$L440_W" --wait 0
L440_W0=$F2_OUT; L440_W0_RC=$F2_RC
l440_ended "$L440_W"
f2 "$R" s1 ls
L440_WLS=$F2_OUT
f2 "$R" s1 ls
L440_WLS2=$F2_OUT
L440_WCWD=$(cat "$L440/cwd.$L440_W" 2>/dev/null)
if [[ $L440_W0_RC == 0 && "$L440_W0" == "$L440_W running in "*" as run-$L440_W, 0s of at most 60s ([run] timeout in openwarrant.toml)"* \
    && -n "$L440_WCWD" && "$L440_WCWD" != "$R" && "$L440_WCWD" != "$R/"* \
    && "$L440_WLS" == *"$L440_W: its run ended; $L440_W is done; report: .git/ow/reports/$L440_W-run.txt"$'\n'"REPORT: made out/x.txt for $L440_W"$'\n'"its branch is work/$L440_W"* \
    && "$L440_WLS2" != *"its run ended"* ]]; then
    f2_ok "--wait 0 runs side by side" "returned at once; ran in $(basename "$L440_WCWD"); the next ls said it ended, once"
else
    f2_fail "--wait 0 runs side by side" "run $L440_W0_RC '$L440_W0'; cwd '$L440_WCWD'; ls '$L440_WLS' / '$L440_WLS2'"
fi

# ── a run still going is joined, not started again ─────────────────────────
f2 "$R" s1 new "SLOW output" --owns 'slow/**' --done "test -f out/x.txt" --open
L440_S=$(f2_id "$F2_OUT")
OPENWARRANT_CALL_LIMIT=1s f2 "$R" s1 run "$L440_S"
L440_S1=$F2_OUT; L440_S1_RC=$F2_RC
f2 "$R" s1 run "$L440_S"
L440_S2=$F2_OUT; L440_S2_RC=$F2_RC
L440_SCALLS=$(wc -l <"$L440/calls.$L440_S" 2>/dev/null | tr -d ' ')
if [[ $L440_S1_RC == 0 && "$L440_S1" == "$L440_S running in this checkout as run-$L440_S, "*"s of at most 60s ([run] timeout in openwarrant.toml)"$'\n'"\`war run $L440_S --wait "*"\` waits for the rest"* \
    && $L440_S2_RC == 0 && "$L440_S2" == "$L440_S: its run ended (exit 0); $L440_S is done"* && $L440_SCALLS == 1 ]]; then
    f2_ok "a run still going is joined" "the first call named the time left and --wait; the second waited for the same run (1 start)"
else
    f2_fail "a run still going is joined" "first $L440_S1_RC '$L440_S1'; second $L440_S2_RC '$L440_S2'; starts $L440_SCALLS"
fi

# ── refusals ───────────────────────────────────────────────────────────────
f2 "$R" s1 new "Second piece" --owns 'two/**' --done "test -f two/x.txt" --open
L440_B=$(f2_id "$F2_OUT")
f2 "$R" s1 new "Third piece" --owns 'four/**' --done "test -f four/x.txt" --open
L440_H=$(f2_id "$F2_OUT")
OPENWARRANT_RUN=run-other f2 "$R" s1 run "$L440_B"
L440_NEST=$F2_OUT; L440_NEST_RC=$F2_RC
f2 "$R" s2 take "$L440_H"
f2 "$R" s1 run "$L440_H"
L440_HELD=$F2_OUT; L440_HELD_RC=$F2_RC
f2 "$R" s2 drop "$L440_H" "held for the refusal only"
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
L440_OPEN=$F2_OUT; L440_OPEN_RC=$F2_RC
f2 "$R" s1 take "$L440_C"
L440_BACK=$F2_OUT; L440_BACK_RC=$F2_RC
if [[ $L440_OPEN_RC == 1 && "$L440_OPEN" == "$L440_C: its run ended (exit 0); $L440_C is open; report: "*"REPORT: left $L440_C open"* \
    && $L440_BACK_RC == 0 && "$L440_BACK" == *"$L440_C taken"* ]]; then
    f2_ok "an open run gives the claim back" "exit 1, '$L440_C is open'; the caller took it after"
else
    f2_fail "an open run gives the claim back" "run $L440_OPEN_RC '$L440_OPEN'; take $L440_BACK_RC '$L440_BACK'"
fi
f2 "$R" s1 drop "$L440_C" "taken back for the plant only"

# ── a run stopped at [run] timeout names that setting ──────────────────────
T="$L440/timed"
mkdir -p "$T"
f2_repo "$T"
printf '\n[run]\nargv = ["%s"]\ntimeout = 2\n' "$L440/runner.sh" >>"$T/openwarrant.toml"
f2_git "$T" add -A && f2_git "$T" commit -qm "war init" >/dev/null
f2 "$T" s1 new "HANG piece" --owns 'h/**' --done "test -f h/x.txt" --open
L440_T=$(f2_id "$F2_OUT")
f2 "$T" s1 run "$L440_T"
L440_TO=$F2_OUT; L440_TO_RC=$F2_RC
if [[ $L440_TO_RC == 1 && "$L440_TO" == "$L440_T: its run ended (stopped at 2s: its budget, [run] timeout in openwarrant.toml); $L440_T is open"* ]]; then
    f2_ok "a run's timeout names its setting" "stopped at 2s: its budget, [run] timeout"
else
    f2_fail "a run's timeout names its setting" "$L440_TO_RC '$L440_TO'"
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
