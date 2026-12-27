# shellcheck shell=bash
# The Claude Code plugin on Format 2.0 (#532 lean surface): the war MCP
# server and one SessionStart hook that loads the work a session holds; the
# optional openwarrant-skills plugin carries two wrappers. Each claim is paired with its refusal:
#
# - The loader prints the held document, within 2048 bytes: a short one
#   whole, a long one cut at a line naming the file. It prints nothing with
#   nothing held, for work another session holds, in a 1.x repository,
#   outside any repository, and without `war` on PATH; it exits 0 on bad
#   input too.
# - After a compaction it forgets what the session was given, so `war ls`
#   prints in full again; another session's record is left alone.
# - hooks.json registers that one hook, compaction included, and its script
#   exists; the same check fails on a hooks.json without it.
# - The skills' frontmatter, loaded every turn, is within budget (256 bytes
#   each, 512 together); a planted long description is refused.
# - Nothing the plugin ships names a command 2.0 does not have (`war
#   authorize`, `war view prime`, `war start --lane`, ...); a planted one is
#   refused by file.
# - The plugin starts no MCP server (the lean cut: `war init --agents` writes
#   a repository's `.mcp.json`); a planted `mcpServers` key, or a `.mcp.json`
#   at the plugin root, is found. `war mcp` in a 2.0 repository serves the
#   2.0 tools and none of 1.x's.

echo "== the 2.0 plugin: context loader, skills, MCP =="
PL_T=$(mktemp -d)
PL_WAR="$REPO_ROOT/${WAR#./}"
PL_LOADER="$REPO_ROOT/.claude/hooks/load-context.sh"
pl_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
pl_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
mkdir -p "$PL_T/bin" "$PL_T/nowar" "$PL_T/outside"
ln -s "$PL_WAR" "$PL_T/bin/war"
# Resolved once: the "no war" case runs with a PATH that holds no tool at all.
PL_TIMEOUT=$(command -v timeout); PL_BASH=$(command -v bash)
pl_git() { git -C "$1" -c user.email=plant@invalid -c user.name=plant -c commit.gpgsign=false "${@:2}"; }
pl_repo() { # <dir>: a git repository with one commit
    mkdir -p "$1/src"; printf 'a\n' > "$1/src/a.txt"
    git -C "$1" init -q -b main .
    pl_git "$1" config user.email plant@invalid; pl_git "$1" config user.name plant
    pl_git "$1" add -A; pl_git "$1" commit -qm seed
}
PL_R="$PL_T/two"; pl_repo "$PL_R"
(cd "$PL_R" && env -u SSH_AUTH_SOCK -u SSH_AGENT_PID PATH="$PL_T/bin:/usr/bin:/bin" war init --format 2 --namespace PL >/dev/null 2>&1)
pl_git "$PL_R" add -A; pl_git "$PL_R" commit -qm "format 2"
PL_ONE="$PL_T/one"; pl_repo "$PL_ONE"
(cd "$PL_ONE" && env -u SSH_AUTH_SOCK -u SSH_AGENT_PID OPENWARRANT_NO_PROJECTS=1 "$PL_WAR" init --format 1 >/dev/null 2>&1)

# pl_load <dir> <session> [source] [PATH]: the loader as Claude Code runs it
# (cwd <dir>, the SessionStart payload on stdin); stdout in PL_OUT, exit in PL_RC.
pl_load() {
    local payload
    payload=$(printf '{"session_id":"%s","hook_event_name":"SessionStart","source":"%s","cwd":"%s"}' "$2" "${3:-startup}" "$1")
    PL_OUT=$(cd "$1" && printf '%s' "$payload" | env -u SSH_AUTH_SOCK -u SSH_AGENT_PID \
        PATH="${4:-$PL_T/bin:/usr/bin:/bin}" "$PL_TIMEOUT" 20 "$PL_BASH" "$PL_LOADER" 2>/dev/null)
    PL_RC=$?
}
# pl_claude <session> <war args...>: war as Claude Code's Bash tool runs it,
# a child of a process named claude with the session's id. The process stays
# alive (its lease is live while it does) until pl_end; stdout in PL_OUT.
PL_PIDS=()
pl_claude() {
    local sid=$1; shift
    : > "$PL_T/claude.out"; rm -f "$PL_T/claude.rc"
    ( cd "$PL_R" && exec -a claude bash -c 'CLAUDE_CODE_SESSION_ID="$0" PATH="$1:/usr/bin:/bin" war "${@:3}" >"$2/claude.out" 2>&1; echo $? >"$2/claude.rc"; exec sleep 600' \
        "$sid" "$PL_T/bin" "$PL_T" "$@" ) &
    PL_PIDS+=($!)
    for _ in $(seq 1 300); do [[ -s "$PL_T/claude.rc" ]] && break; sleep 0.1; done
    PL_OUT=$(cat "$PL_T/claude.out")
}
pl_end() { local p; for p in ${PL_PIDS[@]+"${PL_PIDS[@]}"}; do kill "$p" 2>/dev/null; wait "$p" 2>/dev/null; done; PL_PIDS=(); }

# --- nothing held, then a held document --------------------------------------------
pl_load "$PL_R" plant-s1
PL_EMPTY_RC=$PL_RC; PL_EMPTY=$PL_OUT
pl_claude plant-s1 new "Refresh expired tokens" --owns 'src/**' --done true
PL_ID=$(awk 'NR==1 && $2 == "taken" {print $1}' <<<"$PL_OUT")
PL_DOC="$PL_R/work/refresh-expired-tokens.md"
python3 - "$PL_DOC" <<'PY'
import sys
p = sys.argv[1]; t = open(p).read().replace("+++\n", '+++\ncontext = ["src/a.txt"]\n', 1)
open(p, "w").write(t + "MARKER-BODY why it matters.\n")
PY
pl_load "$PL_R" plant-s1
PL_B=$(printf '%s' "$PL_OUT" | wc -c)
if [[ $PL_EMPTY_RC -eq 0 && -z $PL_EMPTY && -n $PL_ID && $PL_RC -eq 0 && $PL_B -le 2048 \
    && $PL_OUT == *"OpenWarrant: this session holds $PL_ID: Refresh expired tokens (work/refresh-expired-tokens.md)"* \
    && $PL_OUT == *"context: src/a.txt"* && $PL_OUT == *MARKER-BODY* ]]; then
    pl_ok "the held document is loaded" "$PL_B bytes; nothing before it was taken"
else
    pl_fail "the held document is loaded" "empty: exit $PL_EMPTY_RC '$PL_EMPTY'; id '$PL_ID'; exit $PL_RC, $PL_B bytes: $(tr '\n' '|' <<<"$PL_OUT" | cut -c1-300)"
fi

# --- silent: another session, 1.x, outside, no war, bad input ------------------------
PL_BAD=""
pl_load "$PL_R" plant-other
[[ $PL_RC -eq 0 && -z $PL_OUT ]] || PL_BAD="$PL_BAD [another session: exit $PL_RC, $(cut -c1-80 <<<"$PL_OUT")]"
pl_load "$PL_ONE" plant-s1
[[ $PL_RC -eq 0 && -z $PL_OUT ]] || PL_BAD="$PL_BAD [1.x: exit $PL_RC, $(cut -c1-80 <<<"$PL_OUT")]"
pl_load "$PL_T/outside" plant-s1
[[ $PL_RC -eq 0 && -z $PL_OUT ]] || PL_BAD="$PL_BAD [outside: exit $PL_RC, $(cut -c1-80 <<<"$PL_OUT")]"
pl_load "$PL_R" plant-s1 startup "$PL_T/nowar"
[[ $PL_RC -eq 0 && -z $PL_OUT ]] || PL_BAD="$PL_BAD [no war: exit $PL_RC, $(cut -c1-80 <<<"$PL_OUT")]"
PL_OUT=$(cd "$PL_R" && printf 'not json' | PATH="$PL_T/bin:/usr/bin:/bin" "$PL_TIMEOUT" 20 "$PL_BASH" "$PL_LOADER" 2>/dev/null); PL_RC=$?
[[ $PL_RC -eq 0 ]] || PL_BAD="$PL_BAD [bad input: exit $PL_RC]"
if [[ -z $PL_BAD ]]; then
    pl_ok "the loader is silent otherwise" "another session, 1.x, outside, no war on PATH; exit 0 on bad input"
else
    pl_fail "the loader is silent otherwise" "$PL_BAD"
fi

# --- a long document is cut, and says where the rest is ------------------------------
printf 'A line of a long plan, which no session start needs whole.\n%.0s' $(seq 1 200) >> "$PL_DOC"
pl_load "$PL_R" plant-s1
PL_B=$(printf '%s\n' "$PL_OUT" | wc -c)
PL_FULL=$(wc -c < "$PL_DOC")
if [[ $PL_RC -eq 0 && $PL_B -le 2048 && $PL_FULL -gt 2048 \
    && $PL_OUT == *"… cut to 2048 bytes; the rest is in work/refresh-expired-tokens.md" \
    && $PL_OUT == *"context: src/a.txt"* ]]; then
    pl_ok "a long document is cut to budget" "$PL_B of a $PL_FULL-byte document, naming the file"
else
    pl_fail "a long document is cut to budget" "exit $PL_RC, $PL_B bytes: $(tail -c 200 <<<"$PL_OUT")"
fi

# --- compaction forgets what the session was given -----------------------------------
pl_claude plant-s1 ls
PL_LS1=$PL_OUT
pl_claude plant-s1 ls
PL_LS2=$PL_OUT
pl_claude plant-s1 ls   # asked again right after `unchanged`: in full (plant 433)
PL_LS2B=$PL_OUT
pl_load "$PL_R" plant-other compact
pl_claude plant-s1 ls
PL_LS3=$PL_OUT
pl_load "$PL_R" plant-s1 compact
PL_COMPACT=$PL_OUT
pl_claude plant-s1 ls
PL_LS4=$PL_OUT
if [[ $PL_LS1 == *"$PL_ID"* && $PL_LS2 == "unchanged ("* && $PL_LS2B == "$PL_LS1" && $PL_LS3 == "unchanged ("* \
    && $PL_COMPACT == *"holds $PL_ID"* && $PL_LS4 == "$PL_LS1" ]]; then
    pl_ok "compaction reloads and forgets" "the brief again; war ls in full; another session's compact left it"
else
    pl_fail "compaction reloads and forgets" "ls: '$(head -1 <<<"$PL_LS1")' '$PL_LS2' '$PL_LS3' '$(head -1 <<<"$PL_LS4")'; compact: $(head -1 <<<"$PL_COMPACT")"
fi
pl_end

# --- hooks.json ------------------------------------------------------------------------
cat > "$PL_T/hooks-check.py" <<'PY'
import json, os, re, sys
path, root = sys.argv[1], sys.argv[2]
config = json.load(open(path, encoding="utf-8"))["hooks"]
loader = False
for event, groups in config.items():
    for group in groups:
        for hook in group["hooks"]:
            found = re.search(r"\$\{CLAUDE_PLUGIN_ROOT\}/([^\"]+)", hook["command"])
            if not found or not os.path.isfile(os.path.join(root, found.group(1))):
                sys.exit(f"{event}: no script for {hook['command']}")
            matcher = group.get("matcher", "")
            loader |= (event == "SessionStart" and found.group(1).endswith("load-context.sh")
                       and (not matcher or "compact" in matcher.split("|")))
if set(config) != {"SessionStart"} or not loader:
    sys.exit(f"want SessionStart only, running load-context.sh on compact too; have {sorted(config)}")
print("ok")
PY
PL_JSON="$REPO_ROOT/.claude/hooks/hooks.json"
PL_HK=$(python3 "$PL_T/hooks-check.py" "$PL_JSON" "$REPO_ROOT" 2>&1); PL_RC=$?
sed 's/startup|resume|clear|compact/startup|resume|clear/' "$PL_JSON" > "$PL_T/nocompact.json"
sed 's/load-context\.sh/not-there.sh/' "$PL_JSON" > "$PL_T/dangling.json"
python3 -c 'import json,sys
c=json.load(open(sys.argv[1])); c["hooks"]["Stop"]=c["hooks"]["SessionStart"]; json.dump(c,open(sys.argv[2],"w"))' "$PL_JSON" "$PL_T/stop.json"
PL_NC=$(python3 "$PL_T/hooks-check.py" "$PL_T/nocompact.json" "$REPO_ROOT" 2>&1); PL_RC2=$?
PL_DG=$(python3 "$PL_T/hooks-check.py" "$PL_T/dangling.json" "$REPO_ROOT" 2>&1); PL_RC3=$?
PL_ST=$(python3 "$PL_T/hooks-check.py" "$PL_T/stop.json" "$REPO_ROOT" 2>&1); PL_RC4=$?
if [[ $PL_RC -eq 0 && $PL_RC2 -ne 0 && $PL_RC3 -ne 0 && $PL_RC4 -ne 0 ]]; then
    pl_ok "hooks.json registers the loader only" "refused: no compact; a dangling script; a Stop hook"
else
    pl_fail "hooks.json registers the loader only" "$PL_RC $PL_HK; nocompact $PL_RC2; dangling $PL_RC3; stop $PL_RC4"
fi

# --- the skills' frontmatter, loaded every turn ----------------------------------------
cat > "$PL_T/front.py" <<'PY'
import sys
total, bad = 0, []
for path in sys.argv[1:]:
    text = open(path, encoding="utf-8").read()
    parts = text.split("---\n", 2)
    front = len(parts[1].encode()) if len(parts) == 3 and parts[0] == "" else 10**6
    total += front
    if front > 256:
        bad.append(f"{path}: {front} bytes")
if total > 512 or bad or not sys.argv[1:]:
    sys.exit(f"over budget: {total} bytes together; {bad}")
print(total)
PY
mapfile -t PL_SKILLS < <(LC_ALL=C find "$REPO_ROOT/plugins/openwarrant-skills/skills/war-grill" "$REPO_ROOT/plugins/openwarrant-skills/skills/war-review" "$REPO_ROOT/plugins/openwarrant-skills/skills/war-handoff" -name SKILL.md | sort)
PL_FM=$(python3 "$PL_T/front.py" "${PL_SKILLS[@]}" 2>&1); PL_RC=$?
mkdir -p "$PL_T/long"
printf -- '---\nname: long\ndescription: "%s"\n---\nbody\n' "$(printf 'x%.0s' $(seq 1 300))" > "$PL_T/long/SKILL.md"
PL_LONG=$(python3 "$PL_T/front.py" "${PL_SKILLS[@]}" "$PL_T/long/SKILL.md" 2>&1); PL_RC2=$?
if [[ $PL_RC -eq 0 && ${#PL_SKILLS[@]} -eq 3 && $PL_RC2 -ne 0 && $PL_LONG == *"long/SKILL.md"* ]]; then
    pl_ok "skill frontmatter is within budget" "$PL_FM bytes for ${#PL_SKILLS[@]} skills; a 300-byte description refused"
else
    pl_fail "skill frontmatter is within budget" "exit $PL_RC: $PL_FM (${#PL_SKILLS[@]} skills); planted: exit $PL_RC2 $PL_LONG"
fi

# --- no 1.x command in what the plugin ships ---------------------------------------------
cat > "$PL_T/verbs.py" <<'PY'
import json, re, sys
VERBS = {"new", "take", "done", "ls", "log", "drop", "ask", "questions", "answer",
         "check", "docs", "init", "sign", "upgrade", "mcp", "hook", "brief"}
bad = []
for path in sys.argv[1:]:
    text = open(path, encoding="utf-8", errors="replace").read()
    if path.endswith(".md"):
        code = re.findall(r"```.*?```|`[^`\n]+`", text, re.S)
    elif path.endswith(".json"):
        def commands(v):
            if isinstance(v, dict):
                return [x for k, w in v.items() for x in
                        ([" ".join(map(str, [v.get("command", "")] + v.get("args", [])))] if k == "command" else commands(w))]
            if isinstance(v, list):
                return [x for w in v for x in commands(w)]
            return []
        code = commands(json.loads(text))
    elif path.endswith(".sh"):
        code = [text]
    else:
        code = []
    for span in code:
        for verb in re.findall(r"\bwar ([a-z][a-z-]*)", span):
            if verb not in VERBS:
                bad.append(f"{path}: war {verb}")
if bad:
    sys.exit("\n".join(bad))
print(len(sys.argv) - 1)
PY
mapfile -t PL_SHIPS < <(cd "$REPO_ROOT" && LC_ALL=C find .claude-plugin plugins/openwarrant-skills/.claude-plugin plugins/openwarrant-skills/skills/war-grill plugins/openwarrant-skills/skills/war-review plugins/openwarrant-skills/skills/war-handoff .claude/hooks .claude/commands -type f | sort)
PL_V=$(cd "$REPO_ROOT" && python3 "$PL_T/verbs.py" "${PL_SHIPS[@]}" 2>&1); PL_RC=$?
printf -- '---\nname: x\ndescription: y\n---\nRun `war view prime --session`, then `war start --lane a`.\n' > "$PL_T/planted.md"
PL_V2=$(python3 "$PL_T/verbs.py" "$PL_T/planted.md" 2>&1); PL_RC2=$?
if [[ $PL_RC -eq 0 && $PL_RC2 -ne 0 && $PL_V2 == *"war view"* && $PL_V2 == *"war start"* ]]; then
    pl_ok "the plugin names only 2.0 commands" "$PL_V files; planted war view and war start refused"
else
    pl_fail "the plugin names only 2.0 commands" "exit $PL_RC: $(tr '\n' '|' <<<"$PL_V" | cut -c1-300); planted exit $PL_RC2"
fi

# --- .mcp.json: war mcp, serving 2.0 in a 2.0 repository -----------------------------------
pl_tools() { # <dir>: the tool names `war mcp` serves there
    (cd "$1" && python3 "$REPO_ROOT/conformance/fixtures/mcp/drive.py" "$PL_WAR" "$REPO_ROOT/conformance/fixtures/mcp/list-tools.jsonl" 2>/dev/null) \
        | python3 -c 'import json,sys
names=[]
for line in sys.stdin:
    names += [t["name"] for t in json.loads(line).get("result", {}).get("tools", [])]
print(" ".join(sorted(names)))'
}
pl_starts() { # <plugin root>: what of an MCP server the plugin there would start
    python3 -c 'import json,sys; print("mcpServers" if "mcpServers" in json.load(open(sys.argv[1])) else "")' "$1/.claude-plugin/plugin.json" 2>&1
    [[ -e "$1/.mcp.json" ]] && echo ".mcp.json"
}
PL_MCP=$(pl_starts "$REPO_ROOT")
mkdir -p "$PL_T/planted-plugin/.claude-plugin"
python3 -c 'import json,sys; d=json.load(open(sys.argv[1])); d["mcpServers"]="./.mcp.json"; json.dump(d, open(sys.argv[2],"w"))' \
    "$REPO_ROOT/.claude-plugin/plugin.json" "$PL_T/planted-plugin/.claude-plugin/plugin.json"
echo '{}' >"$PL_T/planted-plugin/.mcp.json"
PL_MCP_PLANT=$(pl_starts "$PL_T/planted-plugin" | tr '\n' ' ')
PL_TOOLS2=$(pl_tools "$PL_R")
PL_TOOLS1=$(pl_tools "$PL_ONE")
if [[ -z ${PL_MCP//[[:space:]]/} && $PL_MCP_PLANT == "mcpServers .mcp.json " && " $PL_TOOLS2 " == *" war_ask "* \
    && " $PL_TOOLS2 " != *" war_start "* && " $PL_TOOLS1 " == *" war_start "* ]]; then
    pl_ok "the plugin starts no MCP server; war mcp serves 2.0" "planted: $PL_MCP_PLANT; war mcp in 2.0: $PL_TOOLS2; in 1.x it serves war_start"
else
    pl_fail "the plugin starts no MCP server; war mcp serves 2.0" "'$PL_MCP'; planted '$PL_MCP_PLANT'; 2.0: '$PL_TOOLS2'; 1.x: '$(cut -c1-120 <<<"$PL_TOOLS1")'"
fi

pl_end
command rm -rf "$PL_T"
unset PL_T PL_WAR PL_LOADER PL_TIMEOUT PL_BASH PL_R PL_ONE PL_OUT PL_RC PL_RC2 PL_RC3 PL_RC4 PL_ID PL_DOC PL_B PL_BAD PL_FULL \
    PL_EMPTY PL_EMPTY_RC PL_LS1 PL_LS2 PL_LS3 PL_LS4 PL_COMPACT PL_JSON PL_HK PL_NC PL_DG PL_ST PL_SKILLS PL_FM \
    PL_LONG PL_SHIPS PL_V PL_V2 PL_MCP PL_TOOLS1 PL_TOOLS2 PL_PIDS
unset -f pl_ok pl_fail pl_git pl_repo pl_load pl_claude pl_end pl_tools
