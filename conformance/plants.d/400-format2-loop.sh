# shellcheck shell=bash
# Format 2.0: the whole loop, its refusals and its budgets (#517 stage 3;
# docs/format/FORMAT-2.0.md §4, §6, §11.1, §14; plant-port G4, G9, G10, G16,
# G21, G28, G29).
#
# Each claim beside its refusal:
# - init --format 2 writes no agent files and init --agents writes the block;
#   new, done, ls, log: one call starts the work and one
#   finishes it. Refused: a duplicate (similar intent) and overlapping owns
#   at new, each naming the other id; --distinct admits the similar one.
# - A failing run refuses done and prints its last lines, stderr included;
#   a passing one closes. An UNKNOWN condition keeps the work open, exit 2.
# - The performer cannot judge its own agent claim (prove.self-evaluation);
#   another session gets a different UNKNOWN, so the rule is the performer's.
# - A change outside owns is recorded, not refused (Argos 0.8 trial 5: 14
#   refusals became 14 drops): the close names it grouped, capped at 10
#   names, the full list in a report, and its event holds
#   `ext.limits.outside`. A missing signature waits.
# - Every successful reply is at most 200 bytes (take's body and a closing
#   done's state lines aside, plant 435), the
#   agent block at most 6 lines, help lists only the 2.0 verbs (brief among them). The budget
#   reader refuses a planted 201-byte reply, a 7-line block and an extra verb.
# - war mcp serves the two tools the CLI cannot replace (#532); war mcp --all
#   serves the six verbs and the question tools (#515), and its text is the
#   CLI's bytes. Refused: without --all, calling a verb's tool is an error.

echo "== format 2.0: the loop, its refusals and budgets (#517) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L4
R="$L4/repo"
mkdir -p "$R"
f2_repo "$R"
L4_OK=()  # the raw output files of every successful reply
L4_OK+=("$F2_RAW")
L4_INIT_RC=$F2_RC; L4_INIT=$F2_OUT
# The lean cut: plain init puts nothing in front of an agent; --agents writes the block.
L4_BARE=$([[ -e "$R/AGENTS.md" || -e "$R/work/next" ]] && echo wrote || echo bare)
f2 "$R" "" init --agents
L4_INIT+=" / $F2_OUT"; [[ $F2_RC == 0 && $L4_BARE == bare ]] || L4_INIT_RC="$F2_RC$L4_BARE"

# ── init: config, block, help ──────────────────────────────────────────────
L4_BLOCK=$(awk '/<!-- openwarrant:begin -->/{f=1} f{print} /<!-- openwarrant:end -->/{f=0}' "$R/AGENTS.md")
L4_BLOCK_N=$(wc -l <<<"$L4_BLOCK")
l4_block_ok() { [[ $(wc -l <<<"$1") -le 6 ]] && grep -q 'openwarrant:begin' <<<"$1" && grep -q 'openwarrant:end' <<<"$1"; }
L4_BLOCK7=$(awk 'NR == 2 {while (n++ < 2) print "an extra line, to seven"} {print}' <<<"$L4_BLOCK")
if [[ $L4_INIT_RC == 0 ]] && grep -qx 'format = 2' "$R/openwarrant.toml" \
    && l4_block_ok "$L4_BLOCK" && ! l4_block_ok "$L4_BLOCK7"; then
    f2_ok "init --format 2: config and block" "'$L4_INIT'; block $L4_BLOCK_N lines; a planted 7-line block refused"
else
    f2_fail "init --format 2: config and block" "exit $L4_INIT_RC '$L4_INIT'; block $L4_BLOCK_N lines"
fi

l4_section() { awk '$0 == "Commands:" {f=1; next} /^[^ ]/ || /^$/ {f=0} f && /^  [a-z]/ {print $1}' <<<"$1" | tr '\n' ' ' | sed 's/ $//'; }
L4_WANT="new brief next take done ls log drop run accept ask questions answer check init upgrade"
f2 "$R" "" --help
L4_HELP=$F2_OUT
L4_PLANTED=$(sed 's/^  check /  frob     A planted verb\n  check /' <<<"$L4_HELP")
if [[ $F2_RC == 0 && "$(l4_section "$L4_HELP")" == "$L4_WANT" && "$(l4_section "$L4_PLANTED")" != "$L4_WANT" ]]; then
    f2_ok "help lists only the 2.0 verbs" "$L4_WANT; a planted verb refused"
else
    f2_fail "help lists only the 2.0 verbs" "exit $F2_RC, Commands: '$(l4_section "$L4_HELP")'"
fi

# ── the loop: one call to start, one to finish ─────────────────────────────
f2 "$R" perf new "Refresh expired tokens" --owns 'src/**' --done 'test -f src/a.txt'
L4_NEW=$F2_OUT; L4_NEW_RC=$F2_RC; L4_OK+=("$F2_RAW")
L4_ID=$(f2_id "$L4_NEW")
f2 "$R" perf ls; L4_LS1=$F2_OUT; L4_OK+=("$F2_RAW")
echo b >"$R/src/b.txt"
f2 "$R" perf done
L4_DONE=$F2_HEAD; L4_DONE_RC=$F2_RC; L4_OK+=("$F2_HEAD_RAW")
# Documents only: `work/next`, the finder `war init` writes, is not one.
L4_LEFT=$(find "$R/work" -maxdepth 1 -name '*.md' 2>/dev/null | wc -l)
L4_CHAIN=$(f2_git "$R" for-each-ref --format='%(refname)' "refs/ow/$L4_ID" | wc -l)
L4_ARCH=$(f2_git "$R" log --format=%s refs/ow/archive 2>/dev/null | grep -c "ow-archive: $L4_ID")
if [[ $L4_NEW_RC == 0 && "$L4_NEW" == "$L4_ID taken" && "$L4_LS1" == *"$L4_ID taken: Refresh expired tokens"* \
    && $L4_DONE_RC == 0 && "$L4_DONE" == "$L4_ID done" && $L4_LEFT == 0 && $L4_CHAIN == 0 && $L4_ARCH == 1 ]]; then
    f2_ok "one call starts, one finishes" "'$L4_NEW' then '$L4_DONE'; file removed, chain folded into the archive"
else
    f2_fail "one call starts, one finishes" "new exit $L4_NEW_RC '$L4_NEW'; ls '$L4_LS1'; done exit $L4_DONE_RC '$L4_DONE'; files $L4_LEFT chain $L4_CHAIN archive $L4_ARCH"
fi

f2 "$R" perf ls; L4_LS2=$F2_OUT; L4_OK+=("$F2_RAW")
f2 "$R" perf log; L4_LOG=$F2_OUT; L4_OK+=("$F2_RAW")
if [[ "$L4_LS2" == "next: "* && "$L4_LOG" == "$L4_ID done: Refresh expired tokens" ]]; then
    f2_ok "ls and log after done" "ls '$L4_LS2'; log '$L4_LOG'"
else
    f2_fail "ls and log after done" "ls '$L4_LS2'; log '$L4_LOG'"
fi

# ── duplicates (§6.2, §6.3) ────────────────────────────────────────────────
f2 "$R" perf new "Refresh the expired tokens" --done true
L4_SIM=$F2_OUT; L4_SIM_RC=$F2_RC
f2 "$R" perf new "Refresh the expired tokens" --done true --open --distinct "the cache, not the session"
L4_DIST=$F2_OUT; L4_DIST_RC=$F2_RC; L4_OK+=("$F2_RAW")
if [[ $L4_SIM_RC == 1 && "$L4_SIM" == "new.similar: similar to $L4_ID"* && $L4_DIST_RC == 0 && "$L4_DIST" == *" open" ]]; then
    f2_ok "a similar title is refused" "'${L4_SIM:0:60}…'; with --distinct: '$L4_DIST'"
else
    f2_fail "a similar title is refused" "exit $L4_SIM_RC '$L4_SIM'; distinct exit $L4_DIST_RC '$L4_DIST'"
fi

f2 "$R" perf new "Library loader cache" --owns 'lib/**' --done true --open
L4_LIB=$(f2_id "$F2_OUT")
f2 "$R" perf new "Plugin manifest reader" --owns 'lib/plugins/**' --done true
L4_OV=$F2_OUT; L4_OV_RC=$F2_RC
f2 "$R" perf new "Plugin manifest reader" --owns 'plugins/**' --done true --open
L4_OV2=$F2_OUT; L4_OV2_RC=$F2_RC
if [[ -n $L4_LIB && $L4_OV_RC == 1 && "$L4_OV" == "new.owns-overlap: owns lib/plugins/** overlaps lib/** of $L4_LIB;"* \
    && $L4_OV2_RC == 0 ]]; then
    f2_ok "overlapping owns are refused" "'${L4_OV:0:70}…'; disjoint owns admitted"
else
    f2_fail "overlapping owns are refused" "exit $L4_OV_RC '$L4_OV'; disjoint exit $L4_OV2_RC '$L4_OV2'"
fi

# ── a failing run (§4.2) ───────────────────────────────────────────────────
f2 "$R" perf new "Parser rejects bad input" --owns 'parser/**' \
    --done 'echo building; echo "error: E42 the parser broke" >&2; exit 3'
L4_F=$(f2_id "$F2_OUT")
f2 "$R" perf done "$L4_F"
L4_FAIL=$F2_OUT; L4_FAIL_RC=$F2_RC; L4_FAIL_N=$(wc -l <<<"$F2_OUT")
if [[ $L4_FAIL_RC == 1 && "$L4_FAIL" == "done.fail: $L4_F done.run[0] FAIL"* && "$L4_FAIL" == *"error: E42 the parser broke"* \
    && $L4_FAIL_N -le 11 && -f "$R/work/parser-rejects-bad-input.md" ]]; then
    f2_ok "a failing run refuses done" "exit 1, $L4_FAIL_N lines, stderr tail shown, the document stays"
else
    f2_fail "a failing run refuses done" "exit $L4_FAIL_RC: $L4_FAIL"
fi
f2 "$R" perf drop "$L4_F" "the plant moves on"
[[ $F2_RC == 0 ]] && L4_OK+=("$F2_RAW")
L4_DROP=$F2_OUT

# ── UNKNOWN blocks done (§4.1, §4.7) ───────────────────────────────────────
f2 "$R" perf new "Quorum of reviewers" --owns 'quorum/**' --done true
L4_U=$(f2_id "$F2_OUT")
L4_UF="$R/work/quorum-of-reviewers.md"
sed -i 's/^\[done\]$/[done]\nquorum = 3/' "$L4_UF"
f2 "$R" perf done "$L4_U"
L4_UNK=$F2_OUT; L4_UNK_RC=$F2_RC
f2 "$R" perf log "$L4_U"
L4_UNK_DONE=$(grep -c '^done ' <<<"$F2_OUT")
if [[ $L4_UNK_RC == 2 && "$L4_UNK" == "done.unknown: $L4_U done.quorum UNKNOWN"* && -f "$L4_UF" && $L4_UNK_DONE == 0 \
    && "$F2_OUT" == *"quorum | UNKNOWN"* ]]; then
    f2_ok "an UNKNOWN condition blocks done" "exit 2, '${L4_UNK:0:60}…'; no done event"
else
    f2_fail "an UNKNOWN condition blocks done" "exit $L4_UNK_RC '$L4_UNK'; log '$F2_OUT'"
fi

# ── the performer and its own agent claim (§4.3) ───────────────────────────
f2 "$R" perf new "Error messages name the line" --owns 'msg/**' --done true
L4_A=$(f2_id "$F2_OUT")
awk 'BEGIN{n=0} /^\+\+\+$/{n++; if(n==2){print "[[done.prove]]"; print "claim = \"the refusal names line 14\""; print "agent = \"Run war check on fixture 111 and read it.\""}} {print}' \
    "$R/work/error-messages-name-the-line.md" >"$F2_T/agent.md" && /usr/bin/cp "$F2_T/agent.md" "$R/work/error-messages-name-the-line.md"
f2 "$R" perf done "$L4_A"
L4_SELF=$F2_OUT; L4_SELF_RC=$F2_RC
f2 "$R" verifier done "$L4_A"
L4_OTHER=$F2_OUT; L4_OTHER_RC=$F2_RC
if [[ $L4_SELF_RC == 2 && "$L4_SELF" == "prove.self-evaluation: $L4_A done.prove[0] UNKNOWN"* \
    && $L4_OTHER_RC == 2 && "$L4_OTHER" == "done.unknown: $L4_A done.prove[0] UNKNOWN"* ]]; then
    f2_ok "the performer cannot judge its claim" "performer: prove.self-evaluation; another session: done.unknown"
else
    f2_fail "the performer cannot judge its claim" "performer exit $L4_SELF_RC '$L4_SELF'; other exit $L4_OTHER_RC '$L4_OTHER'"
fi

# ── owns at done (§11.1) ───────────────────────────────────────────────────
f2 "$R" perf new "Owned change only" --owns 'own/**' --done true
L4_O=$(f2_id "$F2_OUT")
mkdir -p "$R/own" "$R/outside"
echo x >"$R/own/x.txt"
for i in $(seq -w 1 12); do echo y >"$R/outside/y$i.txt"; done
f2 "$R" perf done "$L4_O"
L4_OUT=$F2_HEAD; L4_OUT_RC=$F2_RC
L4_NAMED=$(grep -oE 'y[0-9]+\.txt' <<<"$L4_OUT" | wc -l)
L4_REPORT="$R/.git/ow/reports/$L4_O-paths.txt"
L4_REPORT_N=$(grep -c 'outside' "$L4_REPORT" 2>/dev/null || echo 0)
/usr/bin/rm -rf "$R/outside"
f2 "$R" perf log "$L4_O" --full
L4_LOG=$F2_OUT
if [[ $L4_OUT_RC == 0 && "$L4_OUT" == "$L4_O done"$'\n'"recorded: 12 path(s) outside owns; full list: "* \
    && $L4_NAMED == 10 && "$L4_OUT" != *"x.txt"* && "$L4_OUT" == *"… 2 more"* && $L4_REPORT_N == 12 \
    && "$L4_LOG" == *"ext.limits.outside: 12: outside/y01.txt outside/y02.txt"* ]]; then
    f2_ok "a change outside owns is recorded" "closed; 12 outside: 10 named, report holds 12, event holds them"
else
    f2_fail "a change outside owns is recorded" "exit $L4_OUT_RC named $L4_NAMED report $L4_REPORT_N: $L4_OUT; log: $L4_LOG"
fi

# ── a missing signature waits; nothing else blocks (§4.6, G9) ──────────────
f2 "$R" perf new "Release notes for the owner" --owns 'notes/**' --done true
L4_W=$(f2_id "$F2_OUT")
sed -i 's/^\[done\]$/[done]\nsign = ["owner"]/' "$R/work/release-notes-for-the-owner.md"
f2 "$R" perf done "$L4_W"
L4_WAIT=$F2_OUT; L4_WAIT_RC=$F2_RC; [[ $F2_RC == 0 ]] && L4_OK+=("$F2_RAW")
f2 "$R" perf ls
L4_LSW=$F2_OUT
if [[ $L4_WAIT_RC == 0 && "$L4_WAIT" == "$L4_W waiting on sign owner" && "$L4_LSW" == *"$L4_W waiting:"* ]]; then
    f2_ok "a missing signature waits" "'$L4_WAIT'; ls shows it waiting"
else
    f2_fail "a missing signature waits" "exit $L4_WAIT_RC '$L4_WAIT'; ls '$L4_LSW'"
fi

# ── byte budgets (G16) ─────────────────────────────────────────────────────
L4_OVER=0; L4_MAX=0
for f in "${L4_OK[@]}"; do
    n=$(wc -c <"$f"); ((n > L4_MAX)) && L4_MAX=$n
    f2_budget "$f" 200 || L4_OVER=$((L4_OVER + 1))
done
printf '%0201d' 0 | tr 0 x >"$F2_T/planted"
if [[ $L4_OVER == 0 && ${#L4_OK[@]} -ge 9 ]] && ! f2_budget "$F2_T/planted" 200; then
    f2_ok "every success is at most 200 bytes" "${#L4_OK[@]} replies, largest $L4_MAX; a planted 201-byte reply refused"
else
    f2_fail "every success is at most 200 bytes" "${#L4_OK[@]} replies, $L4_OVER over, largest $L4_MAX"
fi

# ── MCP: the same verbs, the same bytes ────────────────────────────────────
# No session id on either side: a repeat would otherwise say "unchanged".
f2 "$R" "" ls
L4_CLI_LS=$F2_RAW
cat >"$F2_T/mcp.py" <<'PY'
import json, subprocess, sys
war, out = sys.argv[1], sys.argv[2]
p = subprocess.Popen([war, "mcp"] + sys.argv[3:], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(i, method, params=None):
    msg = {"jsonrpc": "2.0", "id": i, "method": method}
    if params is not None:
        msg["params"] = params
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())
call(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                       "clientInfo": {"name": "plant", "version": "0"}})
p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
tools = sorted(t["name"] for t in call(2, "tools/list")["result"]["tools"])
if "war_ls" not in tools:
    print(" ".join(tools))
    print("error" in call(3, "tools/call", {"name": "war_ls", "arguments": {}}))
    sys.exit(0)
text = call(3, "tools/call", {"name": "war_ls", "arguments": {}})["result"]["content"][0]["text"]
env = call(4, "tools/call", {"name": "war_ls", "arguments": {"json": True}})["result"]
open(out, "w").write(text)
print(" ".join(tools))
print(env["structuredContent"]["schema"], env["structuredContent"]["result"]["text"] == text)
p.stdin.close(); p.wait(timeout=10)
PY
f2run "$R" "" timeout 60 python3 "$F2_T/mcp.py" "$F2_WAR" "$F2_T/mcp-none.txt"
L4_MCP2=$F2_OUT
f2run "$R" "" timeout 60 python3 "$F2_T/mcp.py" "$F2_WAR" "$F2_T/mcp-ls.txt" --all
L4_MCP=$F2_OUT
if [[ $F2_RC == 0 && "$(head -1 <<<"$L4_MCP")" == "war_answer war_ask war_done war_drop war_log war_ls war_new war_prompt war_questions war_take" \
    && "$L4_MCP2" == $'war_ask war_prompt\nTrue' && "$(sed -n 2p <<<"$L4_MCP")" == "oh.war/report/v1 True" ]] && cmp -s "$L4_CLI_LS" "$F2_T/mcp-ls.txt"; then
    f2_ok "war mcp serves the verbs, same bytes" "war_ask and war_prompt; --all: six verbs and four question tools, no signing tool; war_ls text = CLI ls bytes; json gives the envelope"
else
    f2_fail "war mcp serves the verbs, same bytes" "exit $F2_RC: $L4_MCP; default: $L4_MCP2; cmp $(cmp "$L4_CLI_LS" "$F2_T/mcp-ls.txt" 2>&1)"
fi
# No take explains `war done` (alpha.23: the guidance is the handoff, given once at the start).
f2 "$R" perf new "Second item" --owns 'src2/**' --done 'true' --open; L4_ID2=$(f2_id "$F2_OUT")
f2 "$R" perf take "$L4_ID2"; L4_TAKE2=$F2_OUT
f2 "$R" perf drop "$L4_ID2" "only here to show a take says no guidance"
if [[ "$L4_NEW" == "$L4_ID taken" && "$L4_TAKE2" == "$L4_ID2 taken: Second item"* && "$L4_TAKE2" != *"war done"* ]]; then
    f2_ok "no take explains war done" "first: '$L4_NEW'; next take: '${L4_TAKE2%%$'\n'*}'"
else
    f2_fail "no take explains war done" "first '$L4_NEW'; next take '$L4_TAKE2'"
fi
