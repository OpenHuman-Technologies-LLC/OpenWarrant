# shellcheck shell=bash
# A ticket-only repository is a corpus (#452).
#
# Each claim beside its refusal:
# - `war plan frontier` lists the tickets `war ready` lists (the set `war status` counts), and
#   `war check` neither warns corpus.empty nor misses a broken ticket record.
# - Refused: a ticket whose alias disagrees with its directory is an error; a
#   malformed journal is an error; a depends_on that names nothing is a warning;
#   a repository with no tickets still gets corpus.empty, naming a file that exists.

echo "== a ticket-only repository is a corpus (#452) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
plant_layout work "ticket directories and journals in docs/work/: alias-vs-directory, journal-malformed"
TC_WAR="$REPO_ROOT/${WAR#./}"
tc_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
tc_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
TC_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$TC_T")
TC_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
tc_in() { local d=$1; shift; (cd "$d" && "${TC_ENV[@]}" "$@" </dev/null 2>&1); }

TC_R="$TC_T/repo"
mkdir -p "$TC_R" && tc_in "$TC_R" git init -q -b main >/dev/null && tc_in "$TC_R" "$TC_WAR" init --format 1 >/dev/null \
    || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
rmdir "$TC_R/docs/warrants" 2>/dev/null

# Refusal first: no tickets, no Warrants -> corpus.empty, naming a file that exists.
empty=$(tc_in "$TC_R" "$TC_WAR" check)
if grep -q 'corpus.empty' <<<"$empty" && ! grep -q 'docs/warrants' <<<"$empty" && grep -q 'openwarrant.toml' <<<"$empty"; then
    tc_ok "an empty repository is still empty" "corpus.empty names openwarrant.toml, not a missing docs/warrants"
else
    tc_fail "an empty repository is still empty" "$(head -n 3 <<<"$empty" | tr '\n' '|')"
fi

tc_in "$TC_R" "$TC_WAR" create "first ticket" --item "do it" >/dev/null
tc_in "$TC_R" "$TC_WAR" create "second ticket" --item "do that" >/dev/null
TC_ST=$(tc_in "$TC_R" "$TC_WAR" ready)
st=$(grep -c 'war start ' <<<"$TC_ST")
fr=$(tc_in "$TC_R" "$TC_WAR" plan frontier)
fn=$(sed -n 's/^ready tickets: \([0-9]*\)$/\1/p' <<<"$fr")
chk=$(tc_in "$TC_R" "$TC_WAR" check)
if [[ -n "$st" && "$st" -ge 1 && "$st" == "$fn" ]] && [[ "$fr" == *"war start "* ]] \
    && ! grep -q 'corpus.empty' <<<"$chk"; then
    tc_ok "frontier lists ready tickets" "ready says $st, frontier says $fn; check has no corpus.empty"
else
    tc_fail "frontier lists ready tickets" "$(head -n 4 <<<"$TC_ST" | tr "\n" "|") status '$st' frontier '$fn' $(grep -c corpus.empty <<<"$chk") corpus.empty: $(head -n 3 <<<"$fr" | tr '\n' '|')"
fi

# Refusals: an alias that disagrees with its directory; a broken journal; a dangling depends_on.
TC_A=$(ls "$TC_R/docs/work" | head -n 1)
TC_B=$(ls "$TC_R/docs/work" | sed -n 2p)
TC_M="$TC_R/docs/work/${TC_A}x"
mkdir -p "$TC_M"
sed "s/^alias: .*/alias: $TC_A/" "$TC_R"/docs/work/"$TC_B"/*.md > "$TC_M/${TC_A}x-copy.md"
mis=$(tc_in "$TC_R" "$TC_WAR" check)
/usr/bin/rm -rf "$TC_M"
if grep -q '^ERROR ticket.alias-mismatch' <<<"$mis"; then
    tc_ok "alias must match its directory" "refused: ticket.alias-mismatch"
else
    tc_fail "alias must match its directory" "$(head -n 3 <<<"$mis" | tr '\n' '|')"
fi
echo '{not json' >> "$TC_R/docs/work/$TC_A/journal.jsonl"
bad=$(tc_in "$TC_R" "$TC_WAR" check)
if grep -q '^ERROR work.journal-malformed' <<<"$bad"; then
    tc_ok "a broken journal is an error" "work.journal-malformed"
else
    tc_fail "a broken journal is an error" "$(head -n 3 <<<"$bad" | tr '\n' '|')"
fi
sed -i '$d' "$TC_R/docs/work/$TC_A/journal.jsonl"
sed -i "s/^created_by:.*/&\ndepends_on:\n  - \"w-nope0\"/" "$TC_R"/docs/work/"$TC_A"/*.md
dep=$(tc_in "$TC_R" "$TC_WAR" check)
if grep -q 'w-nope0' <<<"$dep"; then
    tc_ok "a dangling depends_on is said" "$(grep -m1 'w-nope0' <<<"$dep" | cut -c1-80)"
else
    tc_fail "a dangling depends_on is said" "$(head -n 4 <<<"$dep" | tr '\n' '|')"
fi
