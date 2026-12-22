# shellcheck shell=bash
# The blind verifier: `war done` spawns it, and its verdict is recorded
# (FORMAT-2.0 §4.3, §4.4, §8.2). A fake verifier stands in for a model.
#
# Each claim beside its refusal:
# - An agent claim and an agent review judged PASS are recorded as `result`
#   events by `verifier`, naming its program and reason, and the work closes
#   in the same `war done`. One verifier run covers both.
# - A claim the verifier judges FAIL refuses done (exit 1), printing its
#   reason; the document stays and no done event is written.
# - With no [verify], an agent claim and an agent review are UNKNOWN with the
#   one line `no verifier: set [verify] argv in openwarrant.toml` (exit 2):
#   the review no longer passes for `waiting`. The performer's own claim
#   still carries prove.self-evaluation.
# - Nothing a verifier says reaches the default output as a word about
#   signing.

echo "== the blind verifier: PASS closes, FAIL refuses, none is one line =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L409
R="$L409/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L409/ctl"
L409_OUTS=()

# ── no verifier: one line, UNKNOWN ─────────────────────────────────────────
f2 "$R" perf new "Error messages name their line" --owns 'msg/**' --done true
L409_N=$(f2_id "$F2_OUT")
L409_NF="$R/work/error-messages-name-their-line.md"
f2_claim "$L409_NF" prove "the refusal names line 14" "Run war check and read it."
f2 "$R" other done "$L409_N"
L409_NONE=$F2_OUT; L409_NONE_RC=$F2_RC
f2 "$R" perf done "$L409_N"
L409_SELF=$F2_OUT; L409_SELF_RC=$F2_RC
f2 "$R" perf drop "$L409_N" "next case"
f2 "$R" perf new "Review of the loader" --owns 'loader/**' --done true
L409_R=$(f2_id "$F2_OUT")
f2_claim "$R/work/review-of-the-loader.md" review "Does it load?"
f2 "$R" perf done "$L409_R"
L409_RNONE=$F2_OUT; L409_RNONE_RC=$F2_RC
f2 "$R" perf drop "$L409_R" "next case"
L409_LINE="no verifier: set [verify] argv in openwarrant.toml"
if [[ $L409_NONE_RC == 2 && "$L409_NONE" == "done.unknown: $L409_N done.prove[0] UNKNOWN: $L409_LINE" \
    && $L409_SELF_RC == 2 && "$L409_SELF" == "prove.self-evaluation: $L409_N done.prove[0] UNKNOWN"*"$L409_LINE" \
    && $L409_RNONE_RC == 2 && "$L409_RNONE" == "done.unknown: $L409_R done.review UNKNOWN: $L409_LINE" ]]; then
    f2_ok "no [verify] is one UNKNOWN line" "claim and review exit 2, '$L409_LINE'; performer: prove.self-evaluation"
else
    f2_fail "no [verify] is one UNKNOWN line" "other: $L409_NONE_RC '$L409_NONE'; self: $L409_SELF_RC '$L409_SELF'; review: $L409_RNONE_RC '$L409_RNONE'"
fi

f2_verify "$R" "$CTL"

# ── PASS: recorded, and done ───────────────────────────────────────────────
f2 "$R" perf new "Loader names the missing file" --owns 'load/**' --done true
L409_P=$(f2_id "$F2_OUT")
L409_PF="$R/work/loader-names-the-missing-file.md"
f2_claim "$L409_PF" prove "the error names the path" "Read load/x.txt."
f2_claim "$L409_PF" review "Does the change match the title?"
mkdir -p "$R/load" && echo x >"$R/load/x.txt"
f2 "$R" perf done "$L409_P"
L409_PASS=$F2_HEAD; L409_PASS_RC=$F2_RC; L409_OUTS+=("$F2_HEAD_RAW")
f2 "$R" perf log "$L409_P"
L409_PLOG=$F2_OUT
L409_CALLS=$(cat "$CTL/calls" 2>/dev/null || echo 0)
# The two documents dropped above are part of the plan, so its review runs
# too (Argos 0.8 trial 5: dropped work is reviewed): two verifier runs.
if [[ $L409_PASS_RC == 0 && "$L409_PASS" == "$L409_P done"$'\n'"plan review: PASS over 3 documents"* && $L409_CALLS == 2 \
    && "$L409_PLOG" == *"result "*" verifier key: done.prove[0]; verifier: fake-verifier; prove: the error names the path | PASS; why: fake PASS for claim 0"* \
    && "$L409_PLOG" == *"verifier key: done.review; verifier: fake-verifier; review: agent | PASS"* \
    && ! -f "$L409_PF" ]]; then
    f2_ok "PASS is recorded, then done" "'$L409_PASS'; one verifier run for claim and review, one for the plan; events by: verifier"
else
    f2_fail "PASS is recorded, then done" "exit $L409_PASS_RC '$L409_PASS'; calls $L409_CALLS; log: $L409_PLOG"
fi

# ── FAIL: refused with its reason ──────────────────────────────────────────
f2 "$R" perf new "Parser speed holds" --owns 'parse/**' --done true
L409_F=$(f2_id "$F2_OUT")
L409_FF="$R/work/parser-speed-holds.md"
f2_claim "$L409_FF" prove "the parser is under 40 ms" "Time it."
f2_claim "$L409_FF" prove "the parser is under 1 ms (false)" "Time it."
f2 "$R" perf done "$L409_F"
L409_FAIL=$F2_OUT; L409_FAIL_RC=$F2_RC
f2 "$R" perf log "$L409_F"
L409_FDONE=$(grep -c '^done ' <<<"$F2_OUT")
L409_FREC=$(grep -c 'prove: the parser is under 1 ms (false) | FAIL; why: fake FAIL for claim 1' <<<"$F2_OUT")
if [[ $L409_FAIL_RC == 1 && "$L409_FAIL" == "done.fail: $L409_F done.prove[1] FAIL: verifier: fake FAIL for claim 1" \
    && -f "$L409_FF" && $L409_FDONE == 0 && $L409_FREC == 1 ]]; then
    f2_ok "FAIL refuses done with its reason" "exit 1, '$L409_FAIL'; recorded, no done event"
else
    f2_fail "FAIL refuses done with its reason" "exit $L409_FAIL_RC '$L409_FAIL'; done events $L409_FDONE; FAIL recorded $L409_FREC"
fi
L409_OUTS+=("$F2_RAW")

# ── a FAIL reason that is long is capped in the reply ──────────────────────
# The cap is the verifier's reason cap (600 characters, alpha.15): the reason
# is what the fix needs, so it is cut only past that.
# The first claim's PASS is reused on this tree (§8.4), so the one claim
# sent is index 0.
printf '{"claims":[{"index":0,"verdict":"FAIL","reason":"%s"}]}' \
    "$(printf 'x%.0s' $(seq 1 1200))" >"$CTL/reply"
f2 "$R" perf done "$L409_F"
L409_LONG=$F2_OUT; L409_LONG_RC=$F2_RC
/usr/bin/rm -f "$CTL/reply"
if [[ $L409_LONG_RC == 1 && $(wc -l <<<"$L409_LONG") == 1 && ${#L409_LONG} -le 700 && ${#L409_LONG} -ge 600 && "$L409_LONG" == *"…" ]]; then
    f2_ok "a long FAIL reason is capped" "one line, ${#L409_LONG} chars"
else
    f2_fail "a long FAIL reason is capped" "exit $L409_LONG_RC, ${#L409_LONG} chars: ${L409_LONG:0:120}"
fi

# ── no word about signing in what a verifier run prints ────────────────────
L409_HITS=$(cat "${L409_OUTS[@]}" | grep -oiE 'sign|authorize|role' | sort -u | tr '\n' ' ')
echo "Ask the owner to sign." >"$F2_T/l409-planted"
if [[ -z $L409_HITS ]] && grep -qiE 'sign|authorize|role' "$F2_T/l409-planted"; then
    f2_ok "verifier output never mentions signing" "${#L409_OUTS[@]} replies scanned; a planted line is found"
else
    f2_fail "verifier output never mentions signing" "found: '$L409_HITS'"
fi
