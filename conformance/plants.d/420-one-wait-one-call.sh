# shellcheck shell=bash
# No forced polling (#532): one long wait is one call, and a document sets
# its own timeouts (FORMAT-2.0 §4.8, §10.2).
#
# Each claim beside its refusal:
# - `war_ask` with wait=20m, answered later, returns the answer from that one
#   call, as does `war ask --wait 20m`. Refused: a harness that ends a call
#   sooner (simulated: OPENWARRANT_CALL_LIMIT) gets one reply before its
#   limit, saying how much of the 20m is left, and the resumed call receives
#   the answer. A wait that is not a duration is refused.
# - `[done] timeout = "1s"` stops a hung `run`, `prove.cmd` or verifier: each
#   is UNKNOWN (exit 2), never FAIL. Refused: the same commands inside a
#   longer timeout pass, so it is the document's timeout that stopped them;
#   a document's longer timeout also outlasts [verify]'s shorter one; and a
#   timeout that is not a duration is refused when the header is read.
#   The last close then runs the plan review (plan.rs), under [verify]'s own
#   2s, not the document's: its 3s verifier is one UNKNOWN line.

echo "== one wait is one call; a document's own timeout (#532) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L420
R="$L420/repo"
mkdir -p "$R"
f2_repo "$R"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null

cat >"$L420/ask.py" <<'PY'
import json, re, subprocess, sys, time
war, rest = sys.argv[1], sys.argv[2:]
p = subprocess.Popen([war, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(i, method, params=None):
    msg = {"jsonrpc": "2.0", "id": i, "method": method}
    if params is not None:
        msg["params"] = params
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())["result"]
call(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                       "clientInfo": {"name": "plant", "version": "0"}})
p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
t = time.monotonic()
args = {"question": "Which port?", "wait": rest[0]} if len(rest) == 1 else {"resume": rest[0], "wait": rest[1]}
r = call(2, "tools/call", {"name": "war_ask", "arguments": args})
print("calls=1 secs=%d %s %s" % (time.monotonic() - t, "error" if r.get("isError") else "ok", r["content"][0]["text"]), end="")
p.stdin.close(); p.wait(timeout=10)
PY
# l420_bg NAME CMD...: CMD in R as worker, orphaned, in the background.
l420_bg() {
    local name=$1; shift
    (cd "$R" && "${F2_ENV[@]}" OPENWARRANT_SESSION_ID=worker bash -c \
        'o=$1; shift; "$@" >"$o" 2>&1 </dev/null; echo $? >"$o.rc"' _ "$L420/$name" "$@" &)
}
l420_join() { for _ in $(seq 1 400); do [[ -s "$L420/$1.rc" ]] && break; sleep 0.1; done; }
l420_pending() { # the id of the pending question
    for _ in $(seq 1 100); do
        f2 "$R" orch questions
        L420_Q=$(grep -oE '^q-[0-9A-Z]{5}' <<<"$F2_OUT" | head -1)
        [[ -n $L420_Q ]] && return
        sleep 0.2
    done
}

# ── one call, answered late ────────────────────────────────────────────────
l420_bg mcp env OPENWARRANT_CALL_LIMIT=30m timeout 120 python3 "$L420/ask.py" "$F2_WAR" 20m
l420_pending; L420_Q1=$L420_Q
sleep 4
L420_EARLY=$(cat "$L420/mcp.rc" 2>/dev/null)
f2 "$R" orch answer "${L420_Q1:-q-NONE0}" 8080
l420_join mcp; L420_MCP=$(cat "$L420/mcp")
l420_bg cli timeout 120 "$F2_WAR" ask "Which host?" --wait 20m
l420_pending; L420_Q2=$L420_Q
sleep 2
f2 "$R" orch answer "${L420_Q2:-q-NONE0}" localhost
l420_join cli; L420_CLI=$(cat "$L420/cli")
if [[ -z $L420_EARLY && "$L420_MCP" =~ ^calls=1\ secs=([0-9]+)\ ok\ $L420_Q1\ answer\ \(from\ the\ owner\):\ 8080$ \
    && ${BASH_REMATCH[1]} -ge 3 && "$L420_CLI" == "$L420_Q2 answer (from the owner): localhost" ]]; then
    f2_ok "one long wait is one call" "war_ask: '$L420_MCP'; war ask --wait 20m: '$L420_CLI'"
else
    f2_fail "one long wait is one call" "early '$L420_EARLY'; mcp '$L420_MCP'; cli '$L420_CLI'"
fi

# ── the harness's limit forces a return ────────────────────────────────────
l420_bg cut env OPENWARRANT_CALL_LIMIT=4s timeout 60 python3 "$L420/ask.py" "$F2_WAR" 20m
l420_join cut; L420_CUT=$(cat "$L420/cut")
L420_Q3=$(grep -oE 'q-[0-9A-Z]{5}' <<<"$L420_CUT" | head -1)
f2 "$R" orch answer "${L420_Q3:-q-NONE0}" 9090
l420_bg again timeout 60 python3 "$L420/ask.py" "$F2_WAR" "${L420_Q3:-q-NONE0}" 1197s
l420_join again; L420_AGAIN=$(cat "$L420/again")
f2 "$R" worker ask "Which one?" --wait soon; L420_BAD_RC=$F2_RC
if [[ "$L420_CUT" == "calls=1 secs=3 ok $L420_Q3 no answer yet; it stays open. 1197s of the wait left: war_ask resume=$L420_Q3 wait=1197s" \
    && "$L420_AGAIN" == *"$L420_Q3 answer (from the owner): 9090" && $L420_BAD_RC == 2 ]]; then
    f2_ok "a forced return says what is left" "'$L420_CUT'; resumed: 9090; --wait soon refused"
else
    f2_fail "a forced return says what is left" "cut '$L420_CUT'; resumed '$L420_AGAIN'; bad wait $L420_BAD_RC"
fi

# ── the document's timeout ─────────────────────────────────────────────────
# l420_doc FILE LINE: LINE put under FILE's [done].
l420_doc() { awk -v l="$2" '{print} /^\[done\]$/{print l}' "$1" >"$1.tmp" && /usr/bin/mv -f "$1.tmp" "$1"; }
f2 "$R" perf new "Slow command" --done 'sleep 3'
L420_A=$(f2_id "$F2_OUT"); L420_AF="$R/work/slow-command.md"
l420_doc "$L420_AF" 'timeout = "1s"'
f2 "$R" perf done "$L420_A"; L420_RUN=$F2_OUT; L420_RUN_RC=$F2_RC
sed -i 's/^timeout = .*/timeout = "soon"/' "$L420_AF"
f2 "$R" perf done "$L420_A"; L420_SOON=$F2_OUT; L420_SOON_RC=$F2_RC
sed -i 's/^timeout = .*/timeout = "20m"/' "$L420_AF"
f2 "$R" perf done "$L420_A"; L420_LONG=$F2_HEAD
if [[ $L420_RUN_RC == 2 && "$L420_RUN" == "done.unknown: $L420_A done.run[0] UNKNOWN: sleep 3: no exit status within 1s: its budget, this document's [done] timeout" \
    && $L420_SOON_RC == 1 && "$L420_SOON" == "condition.timeout: "* && "$L420_LONG" == "$L420_A done" ]]; then
    f2_ok "run: the document's timeout" "1s: '$L420_RUN'; 20m: done; soon: refused"
else
    f2_fail "run: the document's timeout" "1s $L420_RUN_RC '$L420_RUN'; soon $L420_SOON_RC '$L420_SOON'; 20m '$L420_LONG'"
fi

f2 "$R" perf new "Slow claim" --done true
L420_B=$(f2_id "$F2_OUT"); L420_BF="$R/work/slow-claim.md"
l420_doc "$L420_BF" 'timeout = "1s"'
awk -v add=$'[[done.prove]]\nclaim = "it is quick"\ncmd = "sleep 3"' 'BEGIN{n=0} /^\+\+\+$/{n++; if(n==2) print add} {print}' \
    "$L420_BF" >"$L420_BF.tmp" && /usr/bin/mv -f "$L420_BF.tmp" "$L420_BF"
f2 "$R" perf done "$L420_B"; L420_PROVE=$F2_OUT; L420_PROVE_RC=$F2_RC
sed -i 's/^timeout = .*/timeout = "20m"/' "$L420_BF"
f2 "$R" perf done "$L420_B"; L420_PROVE2=$F2_HEAD
# The verifier: [verify] gives it 2 s; the document 1 s, then 20 m, over a 3 s run.
f2_verify "$R" "$L420/ctl" 2
echo 3 >"$L420/ctl/sleep"
f2 "$R" perf new "Slow verdict" --done true
L420_C=$(f2_id "$F2_OUT"); L420_CF="$R/work/slow-verdict.md"
f2_claim "$L420_CF" prove "the names read well" "Read them."
f2 "$R" perf done "$L420_C"; L420_V0=$F2_OUT
l420_doc "$L420_CF" 'timeout = "1s"'
f2 "$R" perf done "$L420_C"; L420_V1=$F2_OUT; L420_V1_RC=$F2_RC
sed -i 's/^timeout = .*/timeout = "20m"/' "$L420_CF"
f2 "$R" perf done "$L420_C"; L420_V2=$F2_HEAD
if [[ $L420_PROVE_RC == 2 && "$L420_PROVE" == "done.unknown: $L420_B done.prove[0] UNKNOWN: "*"within 1s: its budget, this document's [done] timeout" && "$L420_PROVE2" == "$L420_B done" \
    && "$L420_V0" == *"no verdict within 2s: its budget, [verify] timeout in openwarrant.toml" \
    && $L420_V1_RC == 2 && "$L420_V1" == *"UNKNOWN: verifier: verifier gave no verdict within 1s: its budget, this document's timeout" \
    && "$L420_V2" == "$L420_C done"$'\n'"plan review: UNKNOWN over "*"within 2s: its budget, [verify] timeout in openwarrant.toml" ]]; then
    f2_ok "prove.cmd and the verifier too" "1s: UNKNOWN each, naming the document's timeout; 20m: done, past [verify]'s own 2s, named"
else
    f2_fail "prove.cmd and the verifier too" "prove $L420_PROVE_RC '$L420_PROVE' / '$L420_PROVE2'; verifier '$L420_V0' / $L420_V1_RC '$L420_V1' / '$L420_V2'"
fi
