# shellcheck shell=bash
# Question routing (#515): a worker's `war_ask` over MCP, answered by
# `war answer` in another process; `war questions` as an orchestrator reads it.
#
# Claims, each beside its refusal:
# - war_ask blocks until `war answer` (another process) answers, and returns
#   that answer. Refused: a short wait with nobody answering says "no answer
#   yet" and names `war ask --resume`, and that then receives the answer.
# - `war questions` prints the mode on its first line, then one block per
#   question with numbered options, at most 200 bytes beyond the question's
#   own words. Refused: the budget reader rejects a planted padded block.
# - `war answer` refuses an id it does not hold, and a second answer.
# - Neither the questions output nor the MCP replies say "sign",
#   "authorize" or "role"; a planted "sign" is caught.

echo "== questions: war_ask over MCP, answered by war answer (#515) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L415
R="$L415/repo"
mkdir -p "$R"
f2_repo "$R"
l415_words() { grep -oiE 'sign|authorize|role' "$1" | sort | uniq -c | tr '\n' ' '; }

cat >"$L415/mcp.py" <<'PY'
import json, subprocess, sys
war, out = sys.argv[1], sys.argv[2]
p = subprocess.Popen([war, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(i, method, params=None):
    msg = {"jsonrpc": "2.0", "id": i, "method": method}
    if params is not None:
        msg["params"] = params
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())
call(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                       "clientInfo": {"name": "plant", "version": "0"}})
p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
args = {"question": "Which colour should the banner be?", "header": "Banner",
        "options": [{"label": "Red", "description": "warm and loud"},
                    {"label": "Green", "description": "calm"}],
        "recommended": "Green", "wait": "60s"}
r = call(2, "tools/call", {"name": "war_ask", "arguments": args})["result"]
open(out, "w").write(r["content"][0]["text"])
print("error" if r.get("isError") else "ok")
p.stdin.close(); p.wait(timeout=10)
PY

# The worker asks over MCP, in the background and orphaned (lib.sh's f2run):
# no harness process is its ancestor.
(cd "$R" && "${F2_ENV[@]}" OPENWARRANT_SESSION_ID=worker bash -c \
    'timeout 90 python3 "$1" "$2" "$3" >"$4" 2>&1 </dev/null; echo $? >"$5"' _ \
    "$L415/mcp.py" "$F2_WAR" "$L415/ask.txt" "$L415/mcp.out" "$L415/mcp.rc" &)
L415_QID=""
for _ in $(seq 1 100); do
    f2 "$R" orch questions
    L415_QID=$(grep -oE '^q-[0-9A-Z]{5}' <<<"$F2_OUT" | head -1)
    [[ -n $L415_QID ]] && break
    sleep 0.2
done
L415_Q=$F2_OUT; L415_QRAW="$L415/questions.txt"; /usr/bin/cp "$F2_RAW" "$L415_QRAW"
f2 "$R" orch answer "$L415_QID" 1; L415_ANS=$F2_OUT; L415_ANS_RC=$F2_RC
for _ in $(seq 1 300); do [[ -s "$L415/mcp.rc" ]] && break; sleep 0.1; done
L415_GOT=$(cat "$L415/ask.txt" 2>/dev/null)
if [[ -n $L415_QID && $L415_ANS_RC == 0 && "$(cat "$L415/mcp.rc" 2>/dev/null)" == 0 \
    && "$(cat "$L415/mcp.out")" == ok && "$L415_GOT" == "$L415_QID answer (from the owner): Red" ]]; then
    f2_ok "war_ask returns war answer's choice" "$L415_GOT"
else
    f2_fail "war_ask returns war answer's choice" "qid '$L415_QID'; answer $L415_ANS_RC '$L415_ANS'; mcp $(cat "$L415/mcp.rc" 2>/dev/null) '$(cat "$L415/mcp.out")'; got '$L415_GOT'"
fi

# The block: mode first, numbered options, recommended marked, <= 200 bytes overhead.
l415_overhead() { # FILE: bytes of the first block beyond its question's words
    local words=$(( ${#1} ))
    echo $(( $(wc -c <"$2") - words ))
}
sed -n '2,$p' "$L415_QRAW" >"$L415/block.txt"
L415_WORDS="BannerWhich colour should the banner be?Redwarm and loudGreencalm"
L415_OVER=$(l415_overhead "$L415_WORDS" "$L415/block.txt")
{ cat "$L415/block.txt"; printf '%0201d\n' 0; } >"$L415/padded.txt"
L415_PAD=$(l415_overhead "$L415_WORDS" "$L415/padded.txt")
if [[ "$(head -1 "$L415_QRAW")" == "mode owner:"* ]] && grep -q "^  1\. Red: warm and loud$" "$L415/block.txt" \
    && grep -q "^  2\. Green (recommended): calm$" "$L415/block.txt" \
    && [[ $L415_OVER -le 200 && $L415_PAD -gt 200 ]]; then
    f2_ok "war questions: mode line, one block" "overhead $L415_OVER bytes; a padded block ($L415_PAD) refused"
else
    f2_fail "war questions: mode line, one block" "overhead $L415_OVER; output: $(head -4 "$L415_QRAW" | tr '\n' '|')"
fi

# Refusals: an unknown id, a second answer.
f2 "$R" orch answer q-ZZZZZ 1; L415_UNK_RC=$F2_RC; L415_UNK=$F2_OUT
f2 "$R" worker ask "Ship it today?" --option yes --option no --wait 1; L415_NY_RC=$F2_RC; L415_NY=$F2_OUT
L415_NYID=$(grep -oE '^q-[0-9A-Z]{5}' <<<"$L415_NY")
f2 "$R" orch answer "$L415_NYID" no; L415_A1=$F2_RC
f2 "$R" orch answer "$L415_NYID" yes; L415_A2_RC=$F2_RC; L415_A2=$F2_OUT
f2 "$R" worker ask --resume "$L415_NYID" --wait 5; L415_W_RC=$F2_RC; L415_W=$F2_OUT
if [[ $L415_UNK_RC == 1 && $L415_UNK == answer.unknown:* && $L415_NY_RC == 2 \
    && $L415_NY == *"no answer yet; it stays open. war ask --resume $L415_NYID"* && $L415_A1 == 0 \
    && $L415_A2_RC == 1 && $L415_A2 == answer.already:* && $L415_W_RC == 0 && $L415_W == *": no" ]]; then
    f2_ok "not yet, then the answer; refusals" "unknown id refused; 'no answer yet' then --resume got it; a second answer refused"
else
    f2_fail "not yet, then the answer; refusals" "unknown $L415_UNK_RC '$L415_UNK'; ask $L415_NY_RC '$L415_NY'; second $L415_A2_RC '$L415_A2'; wait $L415_W_RC '$L415_W'"
fi

# No signing words in what an orchestrator or a worker reads.
cat "$L415_QRAW" "$L415/ask.txt" >"$L415/said.txt"; printf '%s\n%s\n' "$L415_NY" "$L415_W" >>"$L415/said.txt"
f2 "$R" orch --help; printf '%s\n' "$F2_OUT" >>"$L415/said.txt"
f2 "$R" orch questions --help; printf '%s\n' "$F2_OUT" >>"$L415/said.txt"
f2 "$R" orch answer --help; printf '%s\n' "$F2_OUT" >>"$L415/said.txt"
L415_HITS=$(l415_words "$L415/said.txt")
{ cat "$L415/said.txt"; echo "Ask the owner to sign."; } >"$L415/planted.txt"
L415_PLANTED=$(l415_words "$L415/planted.txt")
if [[ -z $L415_HITS && -n $L415_PLANTED ]]; then
    f2_ok "questions say no signing words" "questions, replies, help: none; planted: $L415_PLANTED"
else
    f2_fail "questions say no signing words" "found: '$L415_HITS': $(grep -iE 'sign|authorize|role' "$L415/said.txt" | head -3 | tr '\n' '|')"
fi
