# shellcheck shell=bash
# `war admin annotate` and the PostToolUse hook that carries it (#478): one
# line on the agent's own Read/Grep of a governed file, silence everywhere else.
#
# Each claim beside its refusal:
# - Fires: an ADR with amendments (in force), a file a resolved Warrant pins,
#   a path outside the lane the worktree runs, a path another workspace's
#   live claim declares.
# - Silent: a plain source file, an ADR without amendments, a historical pin,
#   a path inside the lane, a path nothing declares, a path no record names.
# - The hook prints valid PostToolUse JSON for a governed read and nothing for
#   a free one.
# - The index follows the records: a pin added after the first answer shows up
#   on the next call, and an unchanged index answers without being rebuilt.

echo "== annotate: one line on governed files, silence elsewhere (#478) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
AN_WAR="$REPO_ROOT/${WAR#./}"
AN_HOOK="$REPO_ROOT/.claude/hooks/annotate.sh"
an_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
an_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
AN_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$AN_T")
AN_BIN="$AN_T/bin" && mkdir -p "$AN_BIN" && ln -s "$AN_WAR" "$AN_BIN/war"
AN_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner PATH="$AN_BIN:$PATH"
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
# an_at DIR ARGS...: run annotate in DIR, stdout only.
an_at() { local d=$1; shift; (cd "$d" && "${AN_ENV[@]}" "$AN_WAR" admin annotate "$@" </dev/null 2>/dev/null); }
# an_expect NAME DIR PATH REGEX|-: the line matches REGEX, or (-) there is none.
an_expect() {
    local out; out=$(an_at "$2" "$3")
    if [[ "$4" == "-" ]]; then
        [[ -z "$out" ]] && an_ok "$1" "silent" || an_fail "$1" "wanted silence, got: $out"
    else
        [[ $(wc -l <<<"$out") -eq 1 && "$out" =~ $4 ]] && an_ok "$1" "$out" || an_fail "$1" "wanted /$4/, got: $out"
    fi
}

# ---- this repository's own records, read only ---------------------------------
AN_ADR=$(grep -lE '^## (Amendment|Current rule)' "$REPO_ROOT"/docs/adr/atoms/*.md | head -n 1)
AN_PLAIN=$(grep -LE '^## (Amendment|Current rule)' "$REPO_ROOT"/docs/adr/atoms/OW-ADR-0*.md | head -n 1)
[[ -n "$AN_ADR" && -n "$AN_PLAIN" ]] || { printf 'PLANT SETUP FAILED: no ADR fixtures\n' >&2; exit 9; }
an_expect "an ADR with amendments"        "$REPO_ROOT" "${AN_ADR#"$REPO_ROOT"/}" '^in force: .*war context OW-ADR-'
an_expect "an ADR without amendments"     "$REPO_ROOT" "${AN_PLAIN#"$REPO_ROOT"/}" -
an_expect "a resolved pin"                "$REPO_ROOT" crates/openwarrant-cli/src/show.rs '^pinned by OW-WAR-[0-9]+; edits need a signed correction$'
an_expect "a historical pin"              "$REPO_ROOT" crates/openwarrant-cli/src/check.rs -
an_expect "a plain source file"           "$REPO_ROOT" Cargo.toml -
an_expect "a path no record names"        "$REPO_ROOT" no/such/file.rs -
an_expect "outside the repository"        "$REPO_ROOT" /etc/hostname -

# ---- the hook ------------------------------------------------------------------
AN_FX="$REPO_ROOT/conformance/fixtures/hooks"
an_hook() { (cd "$REPO_ROOT" && "${AN_ENV[@]}" bash "$AN_HOOK" <"$1" 2>/dev/null); }
out=$(an_hook "$AN_FX/read-pinned.json")
if python3 -c 'import sys, json
d = json.loads(sys.argv[1])["hookSpecificOutput"]
assert d["hookEventName"] == "PostToolUse" and d["additionalContext"].startswith("pinned by OW-WAR-")' "$out" 2>/dev/null; then
    an_ok "the hook emits PostToolUse JSON" "$out"
else an_fail "the hook emits PostToolUse JSON" "$out"; fi
out=$(an_hook "$AN_FX/grep-pinned.json")
[[ "$out" == *'show.rs: pinned by'* && "$out" != *Cargo.toml* ]] \
    && an_ok "grep: only governed files named" "$out" || an_fail "grep: only governed files named" "$out"
# Shapes captured from a live `claude -p` (v2.1.334): Grep content mode puts
# `path:line:text` in `content` with `filenames` empty; Glob lists `filenames`.
out=$(an_hook "$AN_FX/grep-live-content.json")
[[ "$out" == *'show.rs: pinned by'* || "$out" == *'pinned by'* ]] \
    && an_ok "live grep content shape is annotated" "$out" || an_fail "live grep content shape is annotated" "$out"
out=$(an_hook "$AN_FX/glob-live.json")
[[ "$out" == *'pinned by'* ]] \
    && an_ok "live glob shape is annotated" "$out" || an_fail "live glob shape is annotated" "$out"
out=$(an_hook "$AN_FX/grep-live-nomatch.json")
[[ -z "$out" ]] && an_ok "a grep with no match is silent" "nothing printed" || an_fail "a grep with no match is silent" "$out"
out=$(an_hook "$AN_FX/read-free.json")
[[ -z "$out" ]] && an_ok "the hook is silent on a free file" "nothing printed" || an_fail "the hook is silent on a free file" "$out"
out=$(printf 'not json' | (cd "$REPO_ROOT" && "${AN_ENV[@]}" bash "$AN_HOOK" 2>/dev/null); echo "rc=$?")
[[ "$out" == "rc=0" ]] && an_ok "the hook fails silent" "garbage in, exit 0, nothing out" || an_fail "the hook fails silent" "$out"

# ---- a scratch program: lane, claim, and the index following the records -------
AN_R="$AN_T/repo" && mkdir -p "$AN_R/src/api" "$AN_R/src/db" "$AN_R/src/web"
(cd "$AN_R" && "${AN_ENV[@]}" git init -q -b main && "${AN_ENV[@]}" "$AN_WAR" init >/dev/null 2>&1) \
    || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
an_war() { (cd "$AN_R" && "${AN_ENV[@]}" "$AN_WAR" "$@" </dev/null 2>/dev/null); }
an_war plan lane new api --paths src/api >/dev/null
an_war create "api work" --lane api >/dev/null
OTHER=$(an_war create "web work" --path 'src/web/**' --item x | sed -n 's/^\([tw]-[0-9a-f]*\) .*/\1/p' | head -n 1)
(cd "$AN_R" && "${AN_ENV[@]}" git add -A >/dev/null 2>&1 && "${AN_ENV[@]}" git commit -qm seed >/dev/null 2>&1)
AN_O="$AN_T/other"
(cd "$AN_R" && "${AN_ENV[@]}" git worktree add -q "$AN_O" -b other >/dev/null 2>&1)
[[ -n "$OTHER" ]] || { printf 'PLANT SETUP FAILED: second ticket\n' >&2; exit 9; }
an_expect "no claim, no lane line"        "$AN_R" src/db/x.rs -
(cd "$AN_O" && "${AN_ENV[@]}" OPENWARRANT_ACTOR=other "$AN_WAR" start "$OTHER" </dev/null >/dev/null 2>&1)
an_expect "a path another workspace claims" "$AN_R" src/web/page.rs '^claimed by .*\(other\)$'
an_expect "a path nobody declares"        "$AN_R" src/db/x.rs -
an_war start --lane api >/dev/null
an_expect "outside the lane held"         "$AN_R" src/db/x.rs "^lane api doesn't own this; war plan lane widen api src/db/\*\*\$"
an_expect "inside the lane held"          "$AN_R" src/api/x.rs -
an_expect "own work is not 'claimed'"     "$AN_O" src/web/page.rs -

# A pin added after the index was built shows up: copy a resolved Warrant under
# a new alias that pins a new path.
an_expect "before the pin exists"         "$AN_R" src/api/new-pin.rs -
AN_CACHE=$(ls "$AN_R"/.git/openwarrant/annotate/*.json 2>/dev/null | head -n 1)
[[ -n "$AN_CACHE" ]] && an_ok "the index is cached" "${AN_CACHE##*/}" || an_fail "the index is cached" "no file under .git/openwarrant/annotate"
AN_CACHE_ID=$(stat -c '%i %Y' "$AN_CACHE" 2>/dev/null)
an_at "$AN_R" src/api/new-pin.rs >/dev/null
[[ "$(stat -c '%i %Y' "$AN_CACHE" 2>/dev/null)" == "$AN_CACHE_ID" ]] \
    && an_ok "a hit does not rebuild" "same index file" || an_fail "a hit does not rebuild" "index rewritten with no record changed"
AN_SRC="$REPO_ROOT/docs/warrants/OW-WAR-0033"
mkdir -p "$AN_R/docs/warrants" && cp -r "$AN_SRC" "$AN_R/docs/warrants/AN-WAR-9001"
sed -i 's#^target_ref = "crates/openwarrant-cli/src/show.rs"#target_ref = "src/api/new-pin.rs"#' "$AN_R/docs/warrants/AN-WAR-9001/deliverables.toml"
an_expect "after the pin is added"        "$AN_R" src/api/new-pin.rs '^pinned by AN-WAR-9001; edits need a signed correction$'
rm -rf "$AN_R/docs/warrants/AN-WAR-9001"
an_expect "after the pin is removed"      "$AN_R" src/api/new-pin.rs -

# ---- the opencode plugin is the one init installs ------------------------------
if cmp -s "$REPO_ROOT/.opencode/plugins/war-annotate/server.js" "$REPO_ROOT/crates/openwarrant-cli/templates/opencode-annotate.js"; then
    an_ok "the shipped plugin is the template" "same bytes"
else an_fail "the shipped plugin is the template" "differs"; fi
AN_I="$AN_T/init-oc" && mkdir -p "$AN_I/.opencode" && (cd "$AN_I" && "${AN_ENV[@]}" git init -q -b main && "${AN_ENV[@]}" "$AN_WAR" init >/dev/null 2>&1)
[[ -f "$AN_I/.opencode/plugins/war-annotate/server.js" ]] \
    && an_ok "init installs it where opencode is configured" ".opencode/plugins/war-annotate/server.js" || an_fail "init installs it where opencode is configured" "missing"
# A repository with no opencode of its own gets no plugin only where the USER has none
# either (#496): a clean HOME, no XDG_CONFIG_HOME, a PATH of git alone, and no OPENCODE*.
AN_CLEAN="$AN_T/clean" && mkdir -p "$AN_CLEAN/bin" "$AN_CLEAN/home" && ln -s "$(command -v git)" "$AN_CLEAN/bin/git"
AN_J="$AN_T/init-plain" && mkdir -p "$AN_J" && (cd "$AN_J" && "${AN_ENV[@]}" git init -q -b main \
    && "${AN_ENV[@]}" env -u XDG_CONFIG_HOME -u OPENCODE -u OPENCODE_SESSION_ID HOME="$AN_CLEAN/home" PATH="$AN_CLEAN/bin" "$AN_WAR" init >/dev/null 2>&1)
[[ ! -e "$AN_J/.opencode" ]] \
    && an_ok "init leaves other repositories alone" "no .opencode" || an_fail "init leaves other repositories alone" ".opencode written"
