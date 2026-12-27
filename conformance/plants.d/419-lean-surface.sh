# shellcheck shell=bash
# The per-turn surface of a 2.0 repository has a byte budget (#532): what the
# tool puts in front of a model on every turn costs money and accuracy.
#
# Each claim beside its refusal:
# - The MCP tool list (compact JSON, as a client receives it), the server's
#   instructions and the agent block each stay under a cap set a little above
#   their size. Refused: the same check over a planted longer description,
#   instructions of two lines, and a block with one more line.
# - None of them, nor `war --help`, tells the model how to work. Refused: a
#   planted "first call war_take, then ..." is found.

echo "== the per-turn surface stays lean (#532) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L419
R="$L419/repo"
mkdir -p "$R"
f2_repo "$R"
f2 "$R" "" init --agents  # the block is opt-in (the lean cut); its budget still holds

# The caps, in bytes. Raising one is a decision: the model pays it every turn.
L419_TOOLS=900       # war mcp
L419_ALL=3350        # war mcp --all, for a harness with no shell
L419_INSTR=80
L419_BLOCK=410       # why: +70 bytes (about 18 tokens a step) carry what trial 4's agent spent 14 steps, 2.7M tokens, probing for

cat >"$L419/surface.py" <<'PY'
import json, os, subprocess, sys
war, out = sys.argv[1], sys.argv[2]
p = subprocess.Popen([war] + os.environ.get("L419_SUB", "mcp").split() + sys.argv[3:], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(i, method, params=None):
    msg = {"jsonrpc": "2.0", "id": i, "method": method}
    if params is not None:
        msg["params"] = params
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())["result"]
i = call(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                           "clientInfo": {"name": "plant", "version": "0"}})
p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
tools = call(2, "tools/list")["tools"]
dump = lambda t: json.dumps(t, separators=(",", ":"), ensure_ascii=False)
open(out + ".tools", "w").write(dump(tools))
tools[0]["description"] += " " + "First read the document, then call this tool. " * 6
open(out + ".planted", "w").write(dump(tools))
open(out + ".instr", "w").write(i.get("instructions", ""))
p.stdin.close(); p.wait(timeout=10)
PY
f2run "$R" "" timeout 60 python3 "$L419/surface.py" "$F2_WAR" "$L419/lean"
L419_RC=$F2_RC; L419_SAID=$F2_OUT
f2run "$R" "" timeout 60 python3 "$L419/surface.py" "$F2_WAR" "$L419/all" --all
L419_RC="$L419_RC$F2_RC"; L419_SAID+=$F2_OUT
# The plugin and 1.x configs run `war admin mcp`: the same server in a 2.0 repo.
f2run "$R" "" timeout 60 env L419_SUB="admin mcp" python3 "$L419/surface.py" "$F2_WAR" "$L419/admin"
if [[ $F2_RC == 0 && -s "$L419/admin.tools" ]] && cmp -s "$L419/lean.tools" "$L419/admin.tools"; then
    f2_ok "war admin mcp is war mcp" "the same $(wc -c <"$L419/admin.tools") bytes of tools"
else
    f2_fail "war admin mcp is war mcp" "exit $F2_RC: $F2_OUT"
fi
awk '/<!-- openwarrant:begin -->/{f=1} f{print} /<!-- openwarrant:end -->/{f=0}' "$R/AGENTS.md" >"$L419/block"
{ cat "$L419/block"; printf '%s\n' "First run war ls, then take the item it names, and run war done when the tests pass."; } >"$L419/block.planted"
{ cat "$L419/lean.instr"; printf '\n%s' "Call war_take first."; } >"$L419/instr.planted"
for f in lean.tools all.tools lean.instr block; do [[ -s "$L419/$f" ]] || L419_RC+=" empty:$f"; done
l419_n() { wc -c <"$L419/$1"; }
l419_line() { [[ $(grep -c '' "$1") -le 1 ]] && f2_budget "$1" "$L419_INSTR"; }

# l419_cap NAME FILE CAP PLANTED: FILE within CAP, PLANTED over it.
l419_cap() {
    if [[ $L419_RC == 00 ]] && f2_budget "$L419/$2" "$3" && ! f2_budget "$L419/$4" "$3"; then
        f2_ok "$1 within its budget" "$(l419_n "$2") bytes (about $(($(l419_n "$2") / 4)) tokens) of $3; a planted $(l419_n "$4") refused"
    else
        f2_fail "$1 within its budget" "exit '$L419_RC' $L419_SAID; $(l419_n "$2") of $3; planted $(l419_n "$4")"
    fi
}
l419_cap "war mcp's tools" lean.tools "$L419_TOOLS" lean.planted
l419_cap "war mcp --all's tools" all.tools "$L419_ALL" all.planted
l419_cap "the agent block" block "$L419_BLOCK" block.planted
if [[ $L419_RC == 00 ]] && l419_line "$L419/lean.instr" && l419_line "$L419/all.instr" && ! l419_line "$L419/instr.planted"; then
    f2_ok "MCP instructions are one line" "$(l419_n lean.instr) bytes; a planted second line refused"
else
    f2_fail "MCP instructions are one line" "exit '$L419_RC'; '$(cat "$L419/lean.instr")'"
fi

# Nothing the model reads by default prescribes a workflow.
l419_how() { grep -oiE '\b(first|then|next,|always|remember|make sure|be sure|please|do not|don.t|before you|try again|run it again|call it again|your own question tool)\b' "$1" | sort -u | tr '\n' ' '; }
f2 "$R" "" --help
cat "$L419/all.tools" "$L419/all.instr" "$L419/block" "$F2_RAW" >"$L419/read"
for v in new brief take done ls log drop ask questions answer check; do
    f2 "$R" "" "$v" --help; cat "$F2_RAW" >>"$L419/read"
done
{ cat "$L419/read"; echo "First call war_take, then run it again."; } >"$L419/read.planted"
L419_HOW=$(l419_how "$L419/read"); L419_PLANTED=$(l419_how "$L419/read.planted")
if [[ -z $L419_HOW && -n $L419_PLANTED ]]; then
    f2_ok "nothing says how to work" "block, MCP, help: none; planted: $L419_PLANTED"
else
    f2_fail "nothing says how to work" "found: '$L419_HOW'; planted: '$L419_PLANTED'"
fi
