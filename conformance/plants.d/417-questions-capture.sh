# shellcheck shell=bash
# Question routing (#515): each harness's native question, captured by the
# file `war init --agents` installs, answered by `war answer`, and returned
# the way that harness reads it. Payloads are the shapes the #515 spike saw.
#
# Claims, each beside its refusal:
# - Claude Code: the AskUserQuestion hook returns `allow` with
#   `updatedInput.answers` keyed by the question, the questions kept.
# - Codex: the request_user_input hook can only deny; the reason carries
#   the answer, free text included.
# - opencode (when node is installed): the plugin's replaced `question`
#   tool returns the answer as its own output.
# - Refused: with no orchestrator, and for the orchestrator's own question,
#   the hook prints nothing and the opencode tool runs its native ask.

echo "== questions: native capture per harness (#515) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L417
R="$L417/repo"
mkdir -p "$R"
f2_repo "$R"
f2 "$R" "" init --agents  # capture is opt-in (the lean cut)
[[ $F2_RC == 0 ]] || { printf 'PLANT SETUP FAILED: war init --agents: %s\n' "$F2_OUT" >&2; exit 9; }

# l417_bg NAME SESSION STDIN CMD...: CMD in R, orphaned, in the background;
# its output in $L417/NAME, its status in $L417/NAME.rc.
l417_bg() {
    local name=$1 s=$2 in=$3; shift 3
    (cd "$R" && "${F2_ENV[@]}" OPENWARRANT_SESSION_ID="$s" bash -c 'o=$1; shift; "$@" <"$0" >"$o" 2>&1; echo $? >"$o.rc"' \
        "$in" "$L417/$name" "$@" &)
}
l417_join() { for _ in $(seq 1 600); do [[ -s "$L417/$1.rc" ]] && break; sleep 0.05; done; }
# l417_answer CHOICE: wait for one pending question, answer it; its id.
l417_answer() {
    local q=""
    for _ in $(seq 1 150); do
        f2 "$R" orch questions
        q=$(grep -oE '^q-[0-9A-Z]{5}' <<<"$F2_OUT" | head -1)
        [[ -n $q ]] && break
        sleep 0.2
    done
    f2 "$R" orch answer "${q:-q-NONE0}" "$1"
    printf '%s' "$q"
}

cat >"$L417/claude.json" <<'J'
{"session_id":"f0d44aa1","hook_event_name":"PreToolUse","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Which colour?","header":"Colour","options":[{"label":"Red","description":"warm"},{"label":"Green","description":"calm"}],"multiSelect":false}]},"tool_use_id":"toolu_1"}
J
cat >"$L417/codex.json" <<'J'
{"session_id":"01a24553","hook_event_name":"PreToolUse","tool_name":"request_user_input","tool_input":{"questions":[{"header":"Colour","id":"color","question":"Which colour?","options":[{"label":"Red","description":"warm"},{"label":"Green","description":"calm"}]}]},"tool_use_id":"call_1"}
J
cat >"$L417/oc.mjs" <<'JS'
import { pathToFileURL } from "node:url";
const plugin = (await import(pathToFileURL(process.argv[2]).href)).default;
const tool = { name: "question", execute: async () => ({ output: { answers: [["NATIVE"]] }, content: "native" }) };
const editor = { get: (n) => (n === "question" ? tool : undefined), update: (n, f) => f(tool), add() {}, list() { return []; } };
const ctx = { tool: { transform: async (fn) => { fn(editor); return { dispose: async () => {} }; } } };
const dispose = await plugin.setup(ctx);
const input = { questions: [{ question: "Which colour?", header: "Colour",
  options: [{ label: "Red", description: "warm" }, { label: "Green", description: "calm" }] }] };
const r = await tool.execute(input, { sessionID: "ses_1", id: "call_1" });
console.log(JSON.stringify(r.output));
await dispose();
JS
L417_PLUGIN="$R/.opencode/plugins/openwarrant-ask.js"

# ── no orchestrator: everything asks as usual ──────────────────────────────
f2run "$R" w bash -c '"$0" hook ask claude <"$1"' "$F2_WAR" "$L417/claude.json"
L417_PASS_RC=$F2_RC; L417_PASS_BYTES=$F2_BYTES
L417_NODE=""
if command -v node >/dev/null 2>&1; then
    L417_NODE=yes
    f2run "$R" w env OPENWARRANT_WAR="$F2_WAR" timeout 60 node "$L417/oc.mjs" "$L417_PLUGIN"
    L417_OC_PASS=$F2_OUT
fi

# ── an orchestrator registers; the Claude hook round trip ──────────────────
f2 "$R" orch questions
l417_bg claude w1 "$L417/claude.json" "$F2_WAR" hook ask claude
L417_CQ=$(l417_answer 2)
l417_join claude
L417_C=$(python3 - "$L417/claude" <<'PY'
import json, sys
h = json.load(open(sys.argv[1]))["hookSpecificOutput"]
u = h["updatedInput"]
print(h["permissionDecision"], u["answers"].get("Which colour?"), u["questions"][0]["header"])
PY
)
if [[ $L417_PASS_RC == 0 && $L417_PASS_BYTES == 0 && -n $L417_CQ && "$(cat "$L417/claude.rc")" == 0 \
    && $L417_C == "allow Green Colour" ]]; then
    f2_ok "Claude Code: a native answer" "allow, updatedInput.answers[\"Which colour?\"] = Green ($L417_CQ); no orchestrator: no output"
else
    f2_fail "Claude Code: a native answer" "pass $L417_PASS_RC/$L417_PASS_BYTES bytes; qid '$L417_CQ'; got '$L417_C' from $(head -c 300 "$L417/claude")"
fi

# ── Codex: the answer in the deny reason ───────────────────────────────────
l417_bg codex w2 "$L417/codex.json" "$F2_WAR" hook ask codex
L417_XQ=$(l417_answer "Blue, please")
l417_join codex
L417_X=$(python3 - "$L417/codex" <<'PY'
import json, sys
h = json.load(open(sys.argv[1]))["hookSpecificOutput"]
print(h["permissionDecision"], "|", h["permissionDecisionReason"])
PY
)
if [[ -n $L417_XQ && $L417_X == "deny | "*'"Which colour?" = "Blue, please"'*"do not ask again"* ]]; then
    f2_ok "Codex: the answer in the reason" "free text carried: ${L417_X:0:120}"
else
    f2_fail "Codex: the answer in the reason" "qid '$L417_XQ'; got '$L417_X'"
fi

# ── the orchestrator's own question is never routed ────────────────────────
f2run "$R" orch bash -c '"$0" hook ask claude <"$1"' "$F2_WAR" "$L417/claude.json"
L417_OWN_RC=$F2_RC; L417_OWN_BYTES=$F2_BYTES
f2 "$R" orch questions; L417_OWN_LIST=$F2_OUT
if [[ $L417_OWN_RC == 0 && $L417_OWN_BYTES == 0 && $L417_OWN_LIST == *"no questions pending"* ]]; then
    f2_ok "the orchestrator's own question passes" "no output, nothing queued"
else
    f2_fail "the orchestrator's own question passes" "rc $L417_OWN_RC, $L417_OWN_BYTES bytes; $L417_OWN_LIST"
fi

# ── opencode: the plugin's replaced question tool ──────────────────────────
if [[ -n $L417_NODE ]]; then
    l417_bg oc w3 /dev/null env OPENWARRANT_WAR="$F2_WAR" timeout 60 node "$L417/oc.mjs" "$L417_PLUGIN"
    L417_OQ=$(l417_answer 1)
    l417_join oc
    L417_O=$(cat "$L417/oc")
    if [[ $L417_OC_PASS == '{"answers":[["NATIVE"]]}' && -n $L417_OQ && $L417_O == '{"answers":[["Red"]]}' ]]; then
        f2_ok "opencode: the tool's own output" "$L417_O; no orchestrator: the native ask ran"
    else
        f2_fail "opencode: the tool's own output" "pass '$L417_OC_PASS'; qid '$L417_OQ'; got '$L417_O'"
    fi
else
    printf 'skip  %-34s node is not installed; the plugin did not run\n' "opencode: the tool's own output"
fi
