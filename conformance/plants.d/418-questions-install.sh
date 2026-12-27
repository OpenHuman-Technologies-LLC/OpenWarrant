# shellcheck shell=bash
# Question routing (#515): the capture files `war init --format 2 --agents` installs
# into the repository, and that `war upgrade` recognizes and removes.
#
# Claims, each beside its refusal:
# - init installs one capture file or entry per harness, beside what the
#   owner already had in those files, which is kept.
# - With `[questions] capture = false`, `war upgrade` removes exactly what
#   it installed, in one commit; the owner's hook and settings stay. A
#   plugin of the same name that is not this tool's is kept, and named.
#   A second run says `already on format 2`; turning capture back on
#   installs the files again.
# - No installed file says "sign", "authorize" or "role"; a planted one is
#   caught.
# - The user-level configurations (~/.claude, ~/.config/opencode, ~/.codex,
#   ~/.gemini) are byte for byte what they were before.

echo "== questions: installed capture files, and their removal (#515) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L418

l418_user() { # a digest of every user-level harness configuration, absent ones named
    local f
    for f in "$HOME/.claude/settings.json" "$HOME/.claude/settings.local.json" \
        "$HOME/.config/opencode/opencode.json" "$HOME/.config/opencode/opencode.jsonc" \
        "$HOME/.codex/config.toml" "$HOME/.codex/hooks.json" "$HOME/.gemini/settings.json"; do
        if [[ -e $f ]]; then printf '%s %s\n' "$(sha256sum <"$f" | cut -c1-16)" "$f"; else printf 'absent %s\n' "$f"; fi
    done
    for f in "$HOME/.config/opencode/plugins" "$HOME/.config/opencode/plugin"; do
        [[ -d $f ]] && printf 'dir %s %s\n' "$(ls -A "$f" | sha256sum | cut -c1-16)" "$f"
    done
}
L418_USER_BEFORE=$(l418_user)

R="$L418/repo"
mkdir -p "$R/.claude" "$R/.codex" "$R/src"
echo a >"$R/src/a.txt"
printf '{\n  "permissions": {"allow": ["Bash(ls)"]},\n  "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "./mine.sh"}]}]}\n}\n' \
    >"$R/.claude/settings.json"
printf 'model = "owner-model"\n' >"$R/.codex/config.toml"
f2_git "$R" init -q -b main && f2_git "$R" add -A && f2_git "$R" commit -qm seed
f2 "$R" "" init --format 2 --agents; L418_INIT=$F2_OUT; L418_INIT_RC=$F2_RC
L418_FILES=(.claude/settings.json .mcp.json .opencode/plugins/openwarrant-ask.js .codex/hooks.json
    .codex/config.toml .agents/hooks.json .gemini/settings.json)
L418_MISSING=""
for f in "${L418_FILES[@]}"; do [[ -f "$R/$f" ]] || L418_MISSING+=" $f"; done
if [[ $L418_INIT_RC == 0 && $L418_INIT == *"7 question capture files"* && -z $L418_MISSING ]] \
    && grep -q '"./mine.sh"' "$R/.claude/settings.json" && grep -q '"war hook ask claude"' "$R/.claude/settings.json" \
    && grep -q 'Bash(ls)' "$R/.claude/settings.json" && grep -qx 'model = "owner-model"' "$R/.codex/config.toml" \
    && grep -q '^# openwarrant:begin' "$R/.codex/config.toml" && grep -q '"matcher": "request_user_input"' "$R/.codex/hooks.json" \
    && grep -q '"openwarrant-ask"' "$R/.agents/hooks.json" && grep -q '"matcher": "ask_user"' "$R/.gemini/settings.json" \
    && [[ "$(head -1 "$R/.opencode/plugins/openwarrant-ask.js")" == "// openwarrant:capture"* ]]; then
    f2_ok "init installs capture, keeps the owner's" "'$L418_INIT'; ./mine.sh and model kept"
else
    f2_fail "init installs capture, keeps the owner's" "exit $L418_INIT_RC '$L418_INIT'; missing:$L418_MISSING"
fi

# No signing words in any installed file.
cat "${L418_FILES[@]/#/$R/}" >"$L418/installed.txt" 2>/dev/null
L418_HITS=$(grep -oiE 'sign|authorize|role' "$L418/installed.txt" | sort | uniq -c | tr '\n' ' ')
{ cat "$L418/installed.txt"; echo '"command": "war sign"'; } >"$L418/planted.txt"
L418_PLANTED=$(grep -oiE 'sign|authorize|role' "$L418/planted.txt" | sort | uniq -c | tr '\n' ' ')
if [[ -z $L418_HITS && -n $L418_PLANTED ]]; then
    f2_ok "installed files say no signing words" "7 files: none; planted: $L418_PLANTED"
else
    f2_fail "installed files say no signing words" "found '$L418_HITS'"
fi

# capture = false: upgrade takes out what it installed, and only that.
f2_git "$R" add -A && f2_git "$R" commit -qm "format 2"
printf '\n[questions]\ncapture = false\n' >>"$R/openwarrant.toml"
f2_git "$R" commit -qam "no capture"
L418_HEAD=$(f2_git "$R" rev-parse HEAD)
f2 "$R" "" upgrade; L418_UP=$F2_OUT; L418_UP_RC=$F2_RC
L418_LEFT=""
for f in .mcp.json .opencode/plugins/openwarrant-ask.js .codex/hooks.json .agents/hooks.json .gemini/settings.json; do
    [[ -e "$R/$f" ]] && L418_LEFT+=" $f"
done
L418_COMMITS=$(f2_git "$R" rev-list --count "$L418_HEAD..HEAD")
L418_STATUS=$(f2_git "$R" status --porcelain)
if [[ $L418_UP_RC == 0 && $L418_UP == *"remove .agents/hooks.json: question capture"* && -z $L418_LEFT \
    && $L418_COMMITS == 1 && -z $L418_STATUS ]] && grep -q '"./mine.sh"' "$R/.claude/settings.json" \
    && grep -q 'Bash(ls)' "$R/.claude/settings.json" && ! grep -q 'war hook ask' "$R/.claude/settings.json" \
    && [[ "$(cat "$R/.codex/config.toml")" == 'model = "owner-model"' ]]; then
    f2_ok "upgrade removes the capture files" "$(grep -c '^remove ' <<<"$L418_UP") removed, 2 edited back to the owner's, one commit"
else
    f2_fail "upgrade removes the capture files" "exit $L418_UP_RC; left:$L418_LEFT; commits $L418_COMMITS; status '$L418_STATUS'; $(tr '\n' '|' <<<"$L418_UP")"
fi

# Refusals: an owner's plugin of the same name is kept; a second run does nothing.
mkdir -p "$R/.opencode/plugins"
printf 'export default { id: "mine" };\n' >"$R/.opencode/plugins/openwarrant-ask.js"
f2_git "$R" add -A && f2_git "$R" commit -qm "my plugin"
f2 "$R" "" upgrade; L418_UP2=$F2_OUT; L418_UP2_RC=$F2_RC
sed -i '/^capture = false$/d' "$R/openwarrant.toml" && f2_git "$R" commit -qam "capture on"
f2 "$R" "" upgrade; L418_UP3=$F2_OUT; L418_UP3_RC=$F2_RC
if [[ $L418_UP2_RC == 0 && $L418_UP2 == *"keep .opencode/plugins/openwarrant-ask.js: a plugin of the same name that is not this tool's"* \
    && $L418_UP2 == *"already on format 2" && $L418_UP3_RC == 0 && $L418_UP3 == *"add .agents/hooks.json: question capture"* \
    && "$(cat "$R/.opencode/plugins/openwarrant-ask.js")" == 'export default { id: "mine" };' ]] \
    && grep -q '"war hook ask claude"' "$R/.claude/settings.json"; then
    f2_ok "the owner's plugin is kept; capture comes back" "second run: already on format 2; capture on: installed again"
else
    f2_fail "the owner's plugin is kept; capture comes back" "run 2 $L418_UP2_RC: $(tr '\n' '|' <<<"$L418_UP2"); run 3 $L418_UP3_RC: $(tr '\n' '|' <<<"$L418_UP3")"
fi

L418_USER_AFTER=$(l418_user)
L418_PLANT_USER=$(sed '1s/^[^ ]*/0000000000000000/' <<<"$L418_USER_AFTER")
if [[ "$L418_USER_BEFORE" == "$L418_USER_AFTER" && "$L418_PLANT_USER" != "$L418_USER_AFTER" ]]; then
    f2_ok "user-level configs untouched" "$(grep -vc '^absent' <<<"$L418_USER_AFTER") present, same bytes; a planted change is seen"
else
    f2_fail "user-level configs untouched" "before: $(tr '\n' '|' <<<"$L418_USER_BEFORE") after: $(tr '\n' '|' <<<"$L418_USER_AFTER")"
fi
