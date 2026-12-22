# shellcheck shell=bash
# The plan review: when `war done` closes the last open document, the tool
# runs one blind review of everything the plan changed, on the finished tree
# (crates/openwarrant-doc/src/plan.rs; FORMAT-2.0 §11 `[plan]`). A fake
# verifier stands in for a model.
#
# Each claim beside its refusal:
# - A close that leaves a document open runs no review; the last close runs
#   exactly one, over every document of the plan, and a PASS is one line.
# - A FAIL exits 1 (plan.review-fail), prints the findings, and leaves an
#   open follow-up document holding them, taken, each finding one `--prove`
#   claim and no open `[done.review]` (Argos 0.8 trial 5: such a follow-up
#   FAILed 12 times, each on a new edge case). Refused: the planted FAIL must
#   not read as a clean close.
# - No verdict is UNKNOWN: one line, exit 0, nothing opened.
# - The last open document dropped: the review still runs, and its packet
#   names the dropped one with the drop's reason (trial 5: the CLI wiring
#   was dropped as "implemented" and no review read it).
# - `[plan] review = false` runs nothing.

echo "== the plan review: one blind review when the last document closes =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L429
R="$L429/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L429/ctl"
f2_verify "$R" "$CTL"
l429_calls() { cat "$CTL/calls" 2>/dev/null || echo 0; }

# ── two documents: only the last close reviews, once ───────────────────────
f2 "$R" perf new "Downloads write to disk" --owns 'dl/**' --done true
L429_A=$(f2_id "$F2_OUT")
f2 "$R" perf new "Tabs open from the keyboard" --owns 'tabs/**' --done true --open
L429_B=$(f2_id "$F2_OUT")
mkdir -p "$R/dl" && echo dl >"$R/dl/x.txt"
f2 "$R" perf done "$L429_A"
L429_FIRST=$F2_HEAD; L429_C1=$(l429_calls)
f2 "$R" perf take "$L429_B" >/dev/null
mkdir -p "$R/tabs" && echo tabs >"$R/tabs/y.txt"
f2 "$R" perf done "$L429_B"
L429_LAST=$F2_HEAD; L429_LAST_RC=$F2_RC; L429_C2=$(l429_calls)
L429_PKT=$(cat "$CTL/packet.1" 2>/dev/null)
if [[ "$L429_FIRST" == "$L429_A done" && $L429_C1 == 0 && $L429_LAST_RC == 0 && $L429_C2 == 1 \
    && "$L429_LAST" == "$L429_B done"$'\n'"plan review: PASS over 2 documents: fake PASS for claim 0" \
    && "$L429_PKT" == *"### $L429_A: Downloads write to disk"* && "$L429_PKT" == *"### $L429_B: "* ]]; then
    f2_ok "the last close reviews the plan once" "first close: no run; last: one run over $L429_A and $L429_B, PASS one line"
else
    f2_fail "the last close reviews the plan once" "calls $L429_C1 $L429_C2; '$L429_FIRST' / exit $L429_LAST_RC '$L429_LAST'"
fi

# ── FAIL: exit 1, findings, an open follow-up with [done.review] ──────────
printf '{"claims":[{"index":0,"verdict":"FAIL","reason":"downloads never reach the repaint loop; new tabs skip the net policy"}]}' >"$CTL/reply"
f2 "$R" perf new "History survives a restart" --owns 'hist/**' --done true
L429_C=$(f2_id "$F2_OUT")
mkdir -p "$R/hist" && echo h >"$R/hist/z.txt"
f2 "$R" perf done "$L429_C"
L429_FAIL=$F2_OUT; L429_FAIL_RC=$F2_RC
/usr/bin/rm -f "$CTL/reply"
L429_FF="$R/work/plan-review-downloads-never-reach-the-repaint.md"
f2 "$R" perf ls
L429_LS=$F2_OUT
l429_follow_up() {  # RC TEXT FILE: a FAIL that left work to do
    [[ $1 != 0 && "$2" == "plan.review-fail: "*"FAILED; "*" taken with the findings"* \
        && "$2" == *"  - new tabs skip the net policy"* && -f "$3" ]] \
        && grep -q '^claim = "this no longer holds: new tabs skip the net policy"$' "$3" \
        && ! grep -q '^\[done.review\]' "$3" && grep -q '^- downloads never reach the repaint loop$' "$3"
}
if l429_follow_up "$L429_FAIL_RC" "$L429_FAIL" "$L429_FF" && [[ $L429_FAIL_RC == 1 && "$L429_LS" == *"Plan review: downloads"* ]] \
    && ! l429_follow_up 0 "$L429_C done" "$L429_FF"; then
    f2_ok "a FAIL leaves an open follow-up" "exit 1, findings listed, follow-up taken, each finding a claim; a planted clean close refused"
else
    f2_fail "a FAIL leaves an open follow-up" "exit $L429_FAIL_RC '$L429_FAIL'; file $( [[ -f $L429_FF ]] && echo present || echo missing ); ls '$L429_LS'"
fi
f2 "$R" perf drop "$(f2_id "$(sed -n 's/.*FAILED; //p' <<<"$L429_FAIL")")" "next case" >/dev/null

# ── UNKNOWN: one line, nothing opened ──────────────────────────────────────
echo 3 >"$CTL/rc"
f2 "$R" perf new "Bookmarks keep their order" --owns 'bm/**' --done true
L429_D=$(f2_id "$F2_OUT")
f2 "$R" perf done "$L429_D"
L429_UNK=$F2_HEAD; L429_UNK_RC=$F2_RC
/usr/bin/rm -f "$CTL/rc"
f2 "$R" perf ls
if [[ $L429_UNK_RC == 0 && $(wc -l <<<"$L429_UNK") == 2 \
    && "$L429_UNK" == "$L429_D done"$'\n'"plan review: UNKNOWN over "*", nothing opened: verifier fake-verifier exited 3"* \
    && "$F2_OUT" != *"Plan review"* ]]; then
    f2_ok "no verdict is one UNKNOWN line" "exit 0, '$(tail -1 <<<"$L429_UNK" | cut -c1-80)…'; nothing opened"
else
    f2_fail "no verdict is one UNKNOWN line" "exit $L429_UNK_RC '$L429_UNK'; ls '$F2_OUT'"
fi

# ── the last document dropped: reviewed, the dropped named ─────────────────
f2 "$R" perf new "Wire downloads into the CLI" --owns 'cli/**' --done true --open
L429_G=$(f2_id "$F2_OUT")
f2 "$R" perf new "Save files from the picker" --owns 'save/**' --done true
L429_H=$(f2_id "$F2_OUT")
mkdir -p "$R/save" && echo s >"$R/save/s.txt"
f2 "$R" perf done "$L429_H"
L429_HC=$(l429_calls)
f2 "$R" perf drop "$L429_G" "wired already, under the picker's work"
L429_DROP=$F2_OUT; L429_DROP_RC=$F2_RC; L429_N=$(l429_calls)
L429_DPKT=$(cat "$CTL/packet.$L429_N" 2>/dev/null)
if [[ $L429_DROP_RC == 0 && "$L429_DROP" == "$L429_G dropped"$'\n'"plan review: PASS over "* \
    && $L429_N == $((L429_HC + 1)) \
    && "$L429_DPKT" == *"### $L429_G: Wire downloads into the CLI (dropped: wired already, under the picker's work)"* ]]; then
    f2_ok "a drop that ends the plan is reviewed" "one run; its packet names $L429_G dropped, with the reason"
else
    f2_fail "a drop that ends the plan is reviewed" "calls $L429_HC -> $L429_N; exit $L429_DROP_RC '$L429_DROP'"
fi

# ── [plan] review = false ──────────────────────────────────────────────────
printf '\n[plan]\nreview = false\n' >>"$R/openwarrant.toml"
f2_git "$R" commit -qam "plan review off" >/dev/null
L429_B4=$(l429_calls)
f2 "$R" perf new "Search keeps its history" --owns 'search/**' --done true
L429_E=$(f2_id "$F2_OUT")
f2 "$R" perf done "$L429_E"
if [[ $F2_RC == 0 && "$F2_HEAD" == "$L429_E done" && $(l429_calls) == "$L429_B4" ]]; then
    f2_ok "[plan] review = false runs nothing" "'$F2_OUT'; no verifier run"
else
    f2_fail "[plan] review = false runs nothing" "exit $F2_RC '$F2_OUT'; calls $L429_B4 -> $(l429_calls)"
fi
