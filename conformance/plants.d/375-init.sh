# shellcheck shell=bash
# `war init` writes only what differs from the defaults, finds opencode where it
# is configured, and has a dry run (#496).
#
# Every case runs in a scratch directory with a HOME, an XDG_CONFIG_HOME and a
# PATH this plant controls, so the developer's own opencode never leaks in; the
# PATH holds `git` and nothing else.
#
# Each claim beside its refusal:
# - `war init --dry-run` lists every file it would create or modify, with the
#   config text, and writes nothing: the whole tree, `.git` included, hashes the
#   same before and after (the same hash sees a one-byte change). Refused: in an
#   initialised repository it says `would refuse: init.already-initialized` and
#   exits non-zero, as the real init does, and so for a bad namespace.
# - A real init then writes exactly the files the dry run listed, no more.
# - Plain init's config has `schema` and `[project]`, and no `[preset]`,
#   `[roles]` or `[perform]`. Refused: `--team` has `[preset]` and `[roles]`, so
#   the check can see one; `war admin preset vibe` writes one on request; a
#   config carrying all three still reads as the preset it names.
# - opencode is found from the repository, `$XDG_CONFIG_HOME/opencode`,
#   `~/.config/opencode`, an executable `opencode` on PATH, or `OPENCODE` /
#   `OPENCODE_SESSION_ID`, and the plugin is written (never over a file).
#   Refused: with none of them, no plugin; a non-executable `opencode` on PATH,
#   and `~/.config/opencode` when XDG_CONFIG_HOME names another place, are none.

echo "== init: non-default config, opencode detection, --dry-run (#496) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
IT_WAR="$REPO_ROOT/${WAR#./}"
it_ok()   { printf 'ok    %-40s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
it_fail() { printf 'FAIL  %-40s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
IT_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$IT_T")
IT_GIT=$(command -v git) || { printf 'PLANT SETUP FAILED: no git\n' >&2; exit 9; }
mkdir -p "$IT_T/home" "$IT_T/clean" "$IT_T/withbin"
ln -s "$IT_GIT" "$IT_T/clean/git"
ln -s "$IT_GIT" "$IT_T/withbin/git"
printf '#!/bin/sh\nexit 0\n' > "$IT_T/withbin/opencode"; chmod +x "$IT_T/withbin/opencode"
mkdir -p "$IT_T/plainbin"; ln -s "$IT_GIT" "$IT_T/plainbin/git"
printf '#!/bin/sh\nexit 0\n' > "$IT_T/plainbin/opencode"   # present, not executable
# it_war DIR [VAR=value ...] -- ARGS...: war in DIR with a clean HOME, no
# XDG_CONFIG_HOME and a PATH of git alone, unless a VAR=value says otherwise.
it_war() {
    local d=$1; shift
    local over=()
    while [[ $# -gt 0 && "$1" != -- ]]; do over+=("$1"); shift; done
    shift
    (cd "$d" && env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u XDG_CONFIG_HOME \
        -u OPENCODE -u OPENCODE_SESSION_ID \
        HOME="$IT_T/home" PATH="$IT_T/clean" OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1 \
        GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant GIT_COMMITTER_EMAIL=plant@invalid \
        "${over[@]}" "$IT_WAR" "$@" </dev/null 2>&1)
}
it_repo() { mkdir -p "$IT_T/$1" && git -C "$IT_T/$1" init -q -b main; }
# The whole tree, .git included: every path with its type and mode, every file with its bytes.
it_hash() {
    (cd "$1" && { find . -printf '%p %y %m\n' | sort; find . -type f -print0 | sort -z | xargs -0 sha256sum; } | sha256sum | cut -d' ' -f1)
}
# Paths the dry run lists, from its JSON, one per line: "action path".
it_listed() { python3 -c 'import json,sys; v=json.load(sys.stdin); print("\n".join(f["action"]+" "+f["path"] for f in v["result"]["files"]))' 2>/dev/null; }
IT_PLUGIN=.opencode/plugins/war-annotate/server.js

# ---- the dry run writes nothing, and a real init writes what it listed ---------------
it_repo a
printf '# my notes\n' > "$IT_T/a/CLAUDE.md"
IT_BEFORE=$(it_hash "$IT_T/a")
IT_OUT=$(it_war "$IT_T/a" -- init --dry-run); IT_RC=$?
IT_JSON=$(it_war "$IT_T/a" -- --json init --dry-run)
IT_AFTER=$(it_hash "$IT_T/a")
echo x >> "$IT_T/a/CLAUDE.md"
IT_SEES=$(it_hash "$IT_T/a")
printf '# my notes\n' > "$IT_T/a/CLAUDE.md"
if [[ $IT_RC -eq 0 && "$IT_BEFORE" == "$IT_AFTER" && "$IT_SEES" != "$IT_BEFORE" \
    && "$IT_OUT" == *"create openwarrant.toml"* && "$IT_OUT" == *"modify CLAUDE.md"* \
    && "$IT_OUT" == *'namespace = "A"'* && ! -e "$IT_T/a/openwarrant.toml" ]] \
    && [[ $'\n'"$(it_listed <<<"$IT_JSON")"$'\n' == *$'\ncreate openwarrant.toml\n'* ]]; then
    it_ok "--dry-run writes nothing" "tree and .git hash the same; the hash sees a one-byte change; config text and files listed"
else
    it_fail "--dry-run writes nothing" "rc=$IT_RC same=$([[ $IT_BEFORE == "$IT_AFTER" ]] && echo y || echo n) sees=$([[ $IT_SEES != "$IT_BEFORE" ]] && echo y || echo n): $(head -c 300 <<<"$IT_OUT" | tr '\n' '|')"
fi

IT_LIST=$(it_listed <<<"$IT_JSON" | sort)
# Before: files and directories outside .git, with CLAUDE.md's bytes.
IT_PRE=$(cd "$IT_T/a" && find . -path ./.git -prune -o -type f -print | sort)
IT_PRE_CLAUDE=$(sha256sum < "$IT_T/a/CLAUDE.md")
it_war "$IT_T/a" -- init --format 1 >/dev/null; IT_REAL_RC=$?
IT_POST=$(cd "$IT_T/a" && find . -path ./.git -prune -o -type f -print | sort)
IT_NEW=$(comm -13 <(printf '%s\n' "$IT_PRE") <(printf '%s\n' "$IT_POST") | sed 's|^\./||' | sort)
IT_MOD=""
[[ "$(sha256sum < "$IT_T/a/CLAUDE.md")" != "$IT_PRE_CLAUDE" ]] && IT_MOD="CLAUDE.md"
IT_WANT_FILES=$(grep -v '/$' <<<"$(sed -n 's/^create //p' <<<"$IT_LIST")" | sort)
IT_WANT_MOD=$(sed -n 's/^modify //p' <<<"$IT_LIST" | grep -v '^\.git/' | sort)
IT_DIRS_OK=1
while IFS= read -r d; do [[ -d "$IT_T/a/$d" ]] || IT_DIRS_OK=0; done < <(sed -n 's/^create \(.*\/\)$/\1/p' <<<"$IT_LIST")
if [[ $IT_REAL_RC -eq 0 && -n "$IT_WANT_FILES" && "$IT_NEW" == "$IT_WANT_FILES" \
    && "$IT_MOD" == "$IT_WANT_MOD" && $IT_DIRS_OK -eq 1 ]]; then
    it_ok "a real init writes exactly what was listed" "$(wc -l <<<"$IT_NEW") new files, modified: ${IT_MOD:-none}, directories present"
else
    it_fail "a real init writes exactly what was listed" "rc=$IT_REAL_RC new='$(tr '\n' ' ' <<<"$IT_NEW")' listed='$(tr '\n' ' ' <<<"$IT_WANT_FILES")' mod='$IT_MOD' want-mod='$(tr '\n' ' ' <<<"$IT_WANT_MOD")'"
fi

# Outside git the dry run says it would create .git/, and writes nothing.
mkdir -p "$IT_T/nogit"
IT_BEFORE=$(it_hash "$IT_T/nogit")
IT_OUT=$(it_war "$IT_T/nogit" -- init --dry-run)
IT_AFTER=$(it_hash "$IT_T/nogit")
if [[ "$IT_BEFORE" == "$IT_AFTER" && ! -e "$IT_T/nogit/.git" && "$IT_OUT" == *"create .git/"* ]]; then
    it_ok "--dry-run outside git" "lists .git/, creates nothing"
else
    it_fail "--dry-run outside git" "$(head -c 200 <<<"$IT_OUT" | tr '\n' '|')"
fi

# ---- a refusal the real init raises, the dry run reports ------------------------------
IT_BEFORE=$(it_hash "$IT_T/a")
IT_OUT=$(it_war "$IT_T/a" -- init --dry-run); IT_RC=$?
IT_REAL=$(it_war "$IT_T/a" -- init --format 1); IT_REAL_RC=$?
it_repo b
IT_BEFORE_B=$(it_hash "$IT_T/b")
IT_BAD=$(it_war "$IT_T/b" -- init --dry-run --namespace 'bad ns'); IT_BAD_RC=$?
IT_BAD_REAL=$(it_war "$IT_T/b" -- init --format 1 --namespace 'bad ns'); IT_BAD_REAL_RC=$?
IT_AFTER_B=$(it_hash "$IT_T/b")
if [[ $IT_RC -ne 0 && $IT_REAL_RC -ne 0 && "$IT_OUT" == *"would refuse: init.already-initialized"* \
    && "$IT_BEFORE" == "$(it_hash "$IT_T/a")" \
    && $IT_BAD_RC -ne 0 && $IT_BAD_REAL_RC -ne 0 && "$IT_BAD" == *"would refuse: init.namespace"* \
    && "$IT_BEFORE_B" == "$IT_AFTER_B" ]]; then
    it_ok "--dry-run reports a refusal" "initialised: init.already-initialized; bad namespace: init.namespace; both refused by the real init too"
else
    it_fail "--dry-run reports a refusal" "rc=$IT_RC/$IT_REAL_RC '$(head -c 160 <<<"$IT_OUT" | tr '\n' '|')' bad rc=$IT_BAD_RC/$IT_BAD_REAL_RC '$(head -c 160 <<<"$IT_BAD" | tr '\n' '|')'"
fi

# ---- the config: only what differs from the defaults ----------------------------------
IT_CFG="$IT_T/a/openwarrant.toml"
IT_BYTES=$(wc -c < "$IT_CFG")
it_repo team
it_war "$IT_T/team" -- init --team >/dev/null
it_repo vibe
it_war "$IT_T/vibe" -- init --format 1 >/dev/null
IT_VIBE=$(it_war "$IT_T/vibe" -- admin preset vibe)
IT_VIBE_READ=$(it_war "$IT_T/vibe" -- --json admin preset | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["preset"])' 2>/dev/null)
IT_PLAIN_READ=$(it_war "$IT_T/a" -- --json admin preset | python3 -c 'import json,sys; print(json.load(sys.stdin)["result"]["preset"])' 2>/dev/null)
if grep -q '^schema = ' "$IT_CFG" && grep -q '^\[project\]$' "$IT_CFG" \
    && ! grep -qE '^\[(preset|roles|perform)\]' "$IT_CFG" && ! grep -q 'UNKNOWN' "$IT_CFG" \
    && grep -q '^\[preset\]$' "$IT_T/team/openwarrant.toml" && grep -q '^\[roles\]$' "$IT_T/team/openwarrant.toml" \
    && grep -q '^\[preset\]$' "$IT_T/vibe/openwarrant.toml" && [[ "$IT_VIBE_READ" == vibe && "$IT_PLAIN_READ" == None ]]; then
    it_ok "plain init writes no preset, roles or perform" "$IT_BYTES bytes; --team and 'admin preset vibe' write them when asked"
else
    it_fail "plain init writes no preset, roles or perform" "$(tr '\n' '|' < "$IT_CFG" | head -c 300) vibe=$IT_VIBE_READ plain=$IT_PLAIN_READ"
fi
# An existing config that carries them still loads and means the same.
it_repo legacy
it_war "$IT_T/legacy" -- init --vibe >/dev/null
printf '\n[perform]\nallow_unmetered = true\n' >> "$IT_T/legacy/openwarrant.toml"
IT_LEG=$(it_war "$IT_T/legacy" -- --json admin preset | python3 -c 'import json,sys; v=json.load(sys.stdin)["result"]; print(v["preset"], v["roles_declared"])' 2>/dev/null)
IT_LEG_CHECK=$(it_war "$IT_T/legacy" -- admin config --effective | grep -c 'allow_unmetered = true')
if [[ "$IT_LEG" == "vibe True" && "$IT_LEG_CHECK" -ge 1 ]]; then
    it_ok "an older config still loads" "[preset] vibe, [roles] and [perform] read as before"
else
    it_fail "an older config still loads" "preset '$IT_LEG' effective-perform $IT_LEG_CHECK"
fi
# The dry run of --team lists the signing examples and shows [preset]; of plain init, neither.
IT_DT=$(it_war "$IT_T/nogit" -- init --team --dry-run)
if [[ "$IT_DT" == *"create docs/authority/roles.toml.example"* && "$IT_DT" == *"[preset]"* ]] \
    && [[ "$IT_OUT" != *"[preset]"* && "$(it_war "$IT_T/nogit" -- init --dry-run)" != *"docs/authority"* ]]; then
    it_ok "--dry-run shows a chosen preset" "--team: signing examples and [preset]; plain: neither"
else
    it_fail "--dry-run shows a chosen preset" "$(head -c 300 <<<"$IT_DT" | tr '\n' '|')"
fi

# ---- opencode ---------------------------------------------------------------------------
# it_oc NAME [VAR=value ...]: init in a fresh repository; "yes" when the plugin is written.
it_oc() {
    local n=$1; shift
    it_repo "oc-$n"
    it_war "$IT_T/oc-$n" "$@" -- init --format 1 >/dev/null
    [[ -f "$IT_T/oc-$n/$IT_PLUGIN" ]] && echo yes || echo no
}
mkdir -p "$IT_T/uhome/.config/opencode" "$IT_T/xdg/opencode" "$IT_T/otherxdg" "$IT_T/emptyhome"
IT_NONE=$(it_oc none)
IT_USER=$(it_oc userdir HOME="$IT_T/uhome")
IT_XDG=$(it_oc xdg XDG_CONFIG_HOME="$IT_T/xdg")
IT_XDG_OTHER=$(it_oc xdgother HOME="$IT_T/uhome" XDG_CONFIG_HOME="$IT_T/otherxdg")
IT_PATH=$(it_oc path PATH="$IT_T/withbin")
IT_PATH_NOEXEC=$(it_oc pathnoexec PATH="$IT_T/plainbin")
IT_ENV1=$(it_oc env1 OPENCODE=1)
IT_ENV2=$(it_oc env2 OPENCODE_SESSION_ID=ses_x)
it_repo oc-repo; touch "$IT_T/oc-repo/opencode.json"
it_war "$IT_T/oc-repo" -- init --format 1 >/dev/null
IT_REPO=$([[ -f "$IT_T/oc-repo/$IT_PLUGIN" ]] && echo yes || echo no)
if [[ "$IT_USER $IT_XDG $IT_PATH $IT_ENV1 $IT_ENV2 $IT_REPO" == "yes yes yes yes yes yes" ]]; then
    it_ok "opencode is found where it is configured" "~/.config/opencode, XDG_CONFIG_HOME, PATH, OPENCODE, OPENCODE_SESSION_ID, opencode.json: plugin written"
else
    it_fail "opencode is found where it is configured" "user=$IT_USER xdg=$IT_XDG path=$IT_PATH env=$IT_ENV1/$IT_ENV2 repo=$IT_REPO"
fi
if [[ "$IT_NONE $IT_XDG_OTHER $IT_PATH_NOEXEC" == "no no no" && ! -e "$IT_T/oc-none/.opencode" ]]; then
    it_ok "no opencode, no plugin" "clean HOME/XDG/PATH; ~/.config/opencode ignored when XDG_CONFIG_HOME names another; a non-executable opencode on PATH is not one"
else
    it_fail "no opencode, no plugin" "none=$IT_NONE xdg-other=$IT_XDG_OTHER path-noexec=$IT_PATH_NOEXEC"
fi
# The dry run lists the plugin when opencode is found, and not otherwise.
it_repo ocdry
IT_DRY_YES=$(it_war "$IT_T/ocdry" HOME="$IT_T/uhome" -- init --dry-run)
IT_DRY_NO=$(it_war "$IT_T/ocdry" -- init --dry-run)
if [[ "$IT_DRY_YES" == *"create $IT_PLUGIN"* && "$IT_DRY_NO" != *"$IT_PLUGIN"* && ! -e "$IT_T/ocdry/.opencode" ]]; then
    it_ok "--dry-run lists the opencode plugin" "with a user opencode directory: listed; with none: absent; nothing written"
else
    it_fail "--dry-run lists the opencode plugin" "$(head -c 300 <<<"$IT_DRY_YES" | tr '\n' '|')"
fi
# Never over a file already there.
it_repo ocmine; mkdir -p "$IT_T/ocmine/.opencode/plugins/war-annotate"
printf '// mine\n' > "$IT_T/ocmine/$IT_PLUGIN"
it_war "$IT_T/ocmine" HOME="$IT_T/uhome" -- init --format 1 >/dev/null
if [[ "$(cat "$IT_T/ocmine/$IT_PLUGIN")" == "// mine" ]]; then
    it_ok "an existing plugin file is kept" "// mine untouched with opencode detected"
else
    it_fail "an existing plugin file is kept" "$(head -c 100 "$IT_T/ocmine/$IT_PLUGIN")"
fi
