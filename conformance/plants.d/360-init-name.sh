# shellcheck shell=bash
# `war init` names the project from the git remote, then a package manifest, then
# the directory; says where the name came from; writes only non-default keys;
# and `war admin config --effective` prints the whole configuration (#464).
#
# Each claim beside its refusal:
# - A remote named Argos.git beats a Cargo.toml and the directory; with no remote
#   the manifest wins (Cargo, package.json, pyproject.toml); with neither the
#   directory. Refused: a manifest with no name (a virtual workspace) is not a name.
# - The written file has no [paths], [generated], [plan] or zeroed keys; an
#   alpha.9-style full file still loads, and gives the same effective view.

echo "== init: name from the repository, minimal config (#464) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
IN_WAR="$REPO_ROOT/${WAR#./}"
in_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
in_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
IN_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$IN_T")
IN_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant GIT_COMMITTER_EMAIL=plant@invalid)
in_in() { local d=$1; shift; (cd "$d" && "${IN_ENV[@]}" "$@" </dev/null 2>&1); }
in_make() { # dir
    mkdir -p "$1" && in_in "$1" git init -q -b main >/dev/null
}

# 1. remote beats manifest and directory
IN_A="$IN_T/war-dir"
in_make "$IN_A"
in_in "$IN_A" git remote add origin git@example.com:Org/Argos.git >/dev/null
printf '[package]\nname = "cargoname"\nversion = "0.1.0"\n' > "$IN_A/Cargo.toml"
out=$(in_in "$IN_A" "$IN_WAR" init --format 1)
if grep -q '^name Argos, from the git remote; namespace ARGOS' <<<"$out" \
    && grep -q '^name = "Argos"$' "$IN_A/openwarrant.toml" && grep -q '^namespace = "ARGOS"$' "$IN_A/openwarrant.toml"; then
    in_ok "remote name first" "Argos from the remote, not cargoname or war-dir"
else
    in_fail "remote name first" "$(tr '\n' '|' <<<"$out" | cut -c1-300)"
fi

# 2. manifests in order, no remote
IN_B="$IN_T/dir-b"; in_make "$IN_B"
printf '[workspace]\nmembers = []\n[workspace.package]\nname = "wsname"\n' > "$IN_B/Cargo.toml"
IN_C="$IN_T/dir-c"; in_make "$IN_C"
printf '{"name": "@scope/webthing"}\n' > "$IN_C/package.json"
IN_D="$IN_T/dir-d"; in_make "$IN_D"
printf '[project]\nname = "pyname"\n' > "$IN_D/pyproject.toml"
ok=1
for pair in "$IN_B:wsname:Cargo.toml" "$IN_C:webthing:package.json" "$IN_D:pyname:pyproject.toml"; do
    IFS=: read -r d n f <<<"$pair"
    out=$(in_in "$d" "$IN_WAR" init --format 1)
    grep -q "^name $n, from $f;" <<<"$out" || { ok=0; in_fail "manifest name" "$f: $(tr '\n' '|' <<<"$out" | cut -c1-200)"; }
done
[[ $ok -eq 1 ]] && in_ok "manifest names" "Cargo [workspace.package], package.json (scope dropped), pyproject.toml"

# 3. refusal: a manifest without a name is not a name; no remote falls to the directory
IN_E="$IN_T/plain-dir"; in_make "$IN_E"
printf '[workspace]\nmembers = []\n' > "$IN_E/Cargo.toml"
out=$(in_in "$IN_E" "$IN_WAR" init --format 1)
if grep -q '^name plain-dir, from the directory name; namespace PD' <<<"$out"; then
    in_ok "no name: the directory" "a nameless Cargo workspace is skipped"
else
    in_fail "no name: the directory" "$(tr '\n' '|' <<<"$out" | cut -c1-200)"
fi

# 4. minimal file: no default sections; effective view has them; a full file loads the same
lines=$(grep -c . "$IN_A/openwarrant.toml")
eff=$(in_in "$IN_A" "$IN_WAR" admin config --effective)
if ! grep -qE '^\[(paths|generated|plan|verify|run|policy|context)\]|drafter_argv|max_excerpt_bytes' "$IN_A/openwarrant.toml" \
    && [[ $lines -le 45 ]] && grep -q '^\[paths\]' <<<"$eff" && grep -q 'drafter_argv' <<<"$eff"; then
    in_ok "config is minimal" "$lines lines written; --effective shows [paths] and the defaults"
else
    in_fail "config is minimal" "$lines lines: $(grep -E '^\[' "$IN_A/openwarrant.toml" | tr '\n' ' ')"
fi
cp "$IN_A/openwarrant.toml" "$IN_A/short.toml"
in_in "$IN_A" "$IN_WAR" admin config --effective > "$IN_A/full.toml"
( cd "$IN_A" && cp full.toml openwarrant.toml )
eff2=$(in_in "$IN_A" "$IN_WAR" admin config --effective)
in_in "$IN_A" "$IN_WAR" check >/dev/null; crc=$?
if [[ "$eff" == "$eff2" && $crc -le 1 ]]; then
    in_ok "a full config still loads" "the effective view is the same from the full file; check exit $crc"
else
    in_fail "a full config still loads" "check $crc; effective differs: $(diff <(echo "$eff") <(echo "$eff2") | head -4 | tr '\n' '|')"
fi
