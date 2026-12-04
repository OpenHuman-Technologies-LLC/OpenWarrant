# shellcheck shell=bash
# #500: a ticket's own check (`evaluates <the ticket's alias>`) runs when the
# ticket closes, and a failing one blocks the close.
#
# Claim: `war done <ticket>` runs the check; passing lets the ticket close, and
# a pass over an unchanged tree is kept (OW-ADR-0038): a second ticket with the
# same command does not run it again. `war done --dry-run` lists it.
# Refusals: the same check failing refuses `war done <ticket>` with check.failed
# and ticks nothing, and refuses the tick of the last item (not the first); a
# check that cannot complete is UNKNOWN and refuses too.

echo "== a ticket's own check runs at close (#500) =="
TC_ROOT=$(scratch_corpus TC)
[[ -d "${TC_ROOT:-}/.git" ]] || { printf 'PLANT SETUP FAILED: no scratch corpus (run through conformance/plant.sh)\n' >&2; exit 9; }
TC_WAR="$REPO_ROOT/${WAR#./}"
TC_T=$(mktemp -d)
tc_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
tc_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
tc_war() { env -u OPENWARRANT_ACTOR -u SSH_AUTH_SOCK -u SSH_AGENT_PID OPENWARRANT_ACTOR=plant-agent "$TC_WAR" --root "$TC_ROOT" "$@" </dev/null; }
tc_commit() { git -C "$TC_ROOT" add -A >/dev/null 2>&1 && git -C "$TC_ROOT" -c user.email=plant@invalid -c user.name=plant commit -qm "$1" >/dev/null 2>&1; }
tc_doc() { cat "$(tk "$TC_ROOT/docs/tickets/$1.md")"; }
tc_runs() { if [[ -f "$TC_T/count" ]]; then wc -l < "$TC_T/count" | tr -d ' '; else echo 0; fi; }
# tc_ticket <alias> <uuid> <items> <run>: a Format 1.0 ticket whose one check evaluates the ticket.
tc_ticket() {
    mkdir -p "$TC_ROOT/docs/tickets"
    printf -- '---\nformat: openwarrant/1.0\nprofile: ticket\nalias: %s\nuuid: %s\nsummary: Plant ticket check %s.\n---\n# Plant ticket check %s\n\n## Checklist\n%b\n## CHK-accept · check — the ticket as a whole\nrun: %s\nevaluates %s\n' \
        "$1" "$2" "$1" "$1" "$3" "$4" "$1" > "$(tk "$TC_ROOT/docs/tickets/$1.md")"
}
TC_CMD="echo run >> $TC_T/count; test -f gate.txt"

# ---- a failing ticket-level check blocks war done <ticket> ----------------------------
tc_ticket t-ac01 01a0e1c2-0b7d-7c11-8f2e-5d6c7b8a1c01 "- [ ] first (i-ac11)\n- [ ] second (i-ac12)\n" "$TC_CMD"
tc_ticket t-ac02 01a0e1c2-0b7d-7c11-8f2e-5d6c7b8a1c02 "- [ ] only (i-ac21)\n" "$TC_CMD"
tc_commit "tickets with a ticket-level check"
tc_war start t-ac01 >/dev/null 2>&1
tc_war start t-ac02 >/dev/null 2>&1
TC_DRY=$(tc_war done t-ac01 --dry-run 2>&1)
if grep -qF 'ticket t-ac01: ' <<<"$TC_DRY" && grep -qF 'gate.txt' <<<"$TC_DRY" && [[ $(tc_runs) == 0 ]]; then
    tc_ok "dry run lists the ticket's check" "a ticket line with the check command; nothing ran"
else
    tc_fail "dry run lists the ticket's check" "$(tr '\n' '|' <<<"$TC_DRY" | cut -c1-300)"
fi
TC_OUT=$(tc_war done t-ac01 2>&1); TC_RC=$?
if [[ $TC_RC == 2 && "$TC_OUT" == *check.failed* && "$(tc_doc t-ac01)" != *"[x]"* && $(tc_runs) == 1 ]]; then
    tc_ok "a failing ticket check blocks done" "check.failed, exit 2, no item ticked, the check ran once"
else
    tc_fail "a failing ticket check blocks done" "exit $TC_RC, runs $(tc_runs): $(tr '\n' '|' <<<"$TC_OUT" | cut -c1-300)"
fi

# ---- a passing one lets it close, and the pass is kept ---------------------------------
: > "$TC_ROOT/gate.txt"
command cp -f "$TC_ROOT/docs/generated/llms.txt" "$TC_T/llms.txt" 2>/dev/null
TC_OUT=$(tc_war done t-ac01 2>&1); TC_RC=$?
TC_DONE=$(tc_doc t-ac01 | grep -c '\[x\]')
if [[ $TC_RC == 0 && $TC_DONE == 2 && $(tc_runs) == 2 ]]; then
    tc_ok "a passing ticket check lets it close" "both items ticked; the check ran again (2 runs)"
else
    tc_fail "a passing ticket check lets it close" "exit $TC_RC, ticked $TC_DONE, runs $(tc_runs): $(tr '\n' '|' <<<"$TC_OUT" | cut -c1-300)"
fi
# A tick regenerates a tracked view (docs/generated/llms.txt), which is part of
# the work tree; put it back as it was before the close, so the tree is the one the pass was kept for.
command cp -f "$TC_T/llms.txt" "$TC_ROOT/docs/generated/llms.txt" 2>/dev/null
TC_OUT=$(tc_war done t-ac02/i-ac21 2>&1); TC_RC=$?
if [[ $TC_RC == 0 && $(tc_runs) == 2 && "$(tc_doc t-ac02)" == *"[x]"* ]]; then
    tc_ok "the same pass is not run again" "last item of a second ticket: closed, still 2 runs (OW-ADR-0038 cache)"
else
    tc_fail "the same pass is not run again" "exit $TC_RC, runs $(tc_runs): $(tr '\n' '|' <<<"$TC_OUT" | cut -c1-300)"
fi

# ---- the last item's tick runs it too; the first does not need it ---------------------
command rm -f "$TC_ROOT/gate.txt"
tc_ticket t-ac03 01a0e1c2-0b7d-7c11-8f2e-5d6c7b8a1c03 "- [ ] one (i-ac31)\n- [ ] two (i-ac32)\n" "echo run >> $TC_T/count; test -f other.txt"
tc_commit "a third ticket"
tc_war start t-ac03 >/dev/null 2>&1
TC_OUT1=$(tc_war done t-ac03/i-ac31 2>&1); TC_RC1=$?
TC_OUT2=$(tc_war done t-ac03/i-ac32 2>&1); TC_RC2=$?
if [[ $TC_RC1 == 0 && $TC_RC2 == 2 && "$TC_OUT2" == *check.failed* ]] && [[ $(tc_doc t-ac03 | grep -c '\[x\]') == 1 ]]; then
    tc_ok "the closing tick is blocked too" "item one ticks; item two (the last) refused check.failed, left open"
else
    tc_fail "the closing tick is blocked too" "exit $TC_RC1/$TC_RC2: $(tr '\n' '|' <<<"$TC_OUT1$TC_OUT2" | cut -c1-300)"
fi
: > "$TC_ROOT/other.txt"
TC_OUT=$(tc_war done t-ac03/i-ac32 2>&1); TC_RC=$?
if [[ $TC_RC == 0 && $(tc_doc t-ac03 | grep -c '\[x\]') == 2 ]]; then
    tc_ok "fixed, the last tick closes it" "other.txt added: exit 0, both ticked"
else
    tc_fail "fixed, the last tick closes it" "exit $TC_RC: $(tr '\n' '|' <<<"$TC_OUT" | cut -c1-300)"
fi

# ---- a check that cannot complete refuses too ------------------------------------------
tc_ticket t-ac04 01a0e1c2-0b7d-7c11-8f2e-5d6c7b8a1c04 "- [ ] solo (i-ac41)\n" "gate://no-such-gate@1.0.0"
tc_commit "a check naming a gate nobody holds"
tc_war start t-ac04 >/dev/null 2>&1
TC_OUT=$(tc_war done t-ac04 2>&1); TC_RC=$?
if [[ $TC_RC == 2 && "$(tc_doc t-ac04)" != *"[x]"* ]]; then
    tc_ok "UNKNOWN is not a pass" "exit 2, nothing ticked: $(grep -oE 'check\.[a-z-]+' <<<"$TC_OUT" | head -1)"
else
    tc_fail "UNKNOWN is not a pass" "exit $TC_RC: $(tr '\n' '|' <<<"$TC_OUT" | cut -c1-300)"
fi

command rm -rf "$TC_T"
unset TC_ROOT TC_WAR TC_T TC_CMD TC_DRY TC_OUT TC_OUT1 TC_OUT2 TC_RC TC_RC1 TC_RC2 TC_DONE
unset -f tc_ok tc_fail tc_war tc_commit tc_doc tc_runs tc_ticket
