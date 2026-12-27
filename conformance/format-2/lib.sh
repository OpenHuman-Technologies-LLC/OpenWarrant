# shellcheck shell=bash
# Helpers for the Format 2.0 plants (400-403), sourced by each.
#
# A 2.0 session is found by walking /proc parents to the nearest harness
# process (lease.rs). A plant run from inside an agent harness would make
# every call that harness's session, so `f2` runs `war` orphaned: its parent
# exits first, and no harness process is its ancestor. The session is then
# the plant's shell, or OPENWARRANT_SESSION_ID when one is given.

F2_WAR="$REPO_ROOT/${WAR#./}"
f2_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
f2_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
F2_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDE_CODE_SESSION_ID -u CLAUDECODE
    -u OPENCODE_SESSION_ID -u OPENCODE -u CODEX_THREAD_ID -u CODEX_SESSION_ID
    -u GEMINI_SESSION_ID -u ANTIGRAVITY_CONVERSATION_ID -u OPENWARRANT_SESSION_ID
    GIT_CONFIG_NOSYSTEM=1
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1
    OPENWARRANT_VERIFY_DETECT=off)

# f2_scratch VAR: VAR set to a fresh scratch directory, removed with the
# battery's scratch.
f2_scratch() {
    local d
    d=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
    SCRATCH_CORPORA+=("$d")
    printf -v "$1" '%s' "$d"
}

# f2run DIR SESSION CMD...: CMD in DIR, orphaned, with OPENWARRANT_SESSION_ID
# set to SESSION unless it is empty. Sets F2_OUT (the output),
# F2_RAW (a file holding its exact bytes), F2_BYTES and F2_RC; and F2_HEAD
# and F2_HEAD_RAW, the same without the state lines a closing `war done`
# ends with (f2_head).
F2_N=0
f2run() {
    local d=$1 s=$2; shift 2
    F2_N=$((F2_N + 1))
    local f="$F2_T/out.$F2_N"
    /usr/bin/rm -f "$f" "$f.rc"
    (cd "$d" && "${F2_ENV[@]}" ${s:+OPENWARRANT_SESSION_ID=$s} \
        bash -c '"$@" >"$0" 2>&1 </dev/null; echo $? >"$0.rc"' "$f" "$@" &)
    local i=0
    while [[ ! -s "$f.rc" && $i -lt 1800 ]]; do sleep 0.05; i=$((i + 1)); done
    F2_RC=$(cat "$f.rc" 2>/dev/null || echo timeout)
    F2_RAW=$f
    F2_OUT=$(cat "$f")
    F2_BYTES=$(wc -c <"$f")
    f2_head "$f" >"$f.head"
    F2_HEAD_RAW="$f.head"
    F2_HEAD=$(cat "$f.head")
}

# f2_head FILE: FILE without the state lines a closing `war done` ends with:
# a last `next: ` line, the one `  … N more` line just before it, and the
# `war ls` rows before that. Anything else is kept as it is: an outside-owns
# list ends with its own `  … N more`.
f2_head() {
    awk -v row='^[A-Z][A-Z0-9]*-[0-9A-Z]+ (open|taken|blocked|waiting|superseded)( on [^:]*)?: ' '
        { line[NR] = $0 }
        END {
            n = NR
            if (n > 0 && line[n] ~ /^next: /) {
                n--
                if (n > 0 && line[n] ~ /^  … [0-9]+ more$/) n--
                while (n > 0 && line[n] ~ row) n--
            }
            for (i = 1; i <= n; i++) print line[i]
        }' "$1"
}
f2() { local d=$1 s=$2; shift 2; f2run "$d" "$s" "$F2_WAR" "$@"; }

# f2_repo DIR: a git repository with one commit, set up by `war init --format 2`.
f2_repo() {
    local d=$1
    mkdir -p "$d/src" && echo a >"$d/src/a.txt" && printf '# Demo\n' >"$d/README.md"
    (cd "$d" && "${F2_ENV[@]}" git init -q -b main && "${F2_ENV[@]}" git add -A \
        && "${F2_ENV[@]}" git -c commit.gpgsign=false commit -qm seed) >/dev/null 2>&1 \
        || { printf 'PLANT SETUP FAILED: git init in %s\n' "$d" >&2; exit 9; }
    f2 "$d" "" init --format 2
    [[ $F2_RC == 0 ]] || { printf 'PLANT SETUP FAILED: war init --format 2: %s\n' "$F2_OUT" >&2; exit 9; }
}

# f2_git DIR ARGS...: git in DIR with the plant's identity, never signing.
f2_git() { local d=$1; shift; (cd "$d" && "${F2_ENV[@]}" git -c commit.gpgsign=false "$@"); }

# f2_budget FILE LIMIT: true when FILE holds at most LIMIT bytes.
f2_budget() { [[ $(wc -c <"$1") -le $2 ]]; }

# f2_id TEXT: the first id in TEXT.
f2_id() { grep -oE '[A-Z][A-Z0-9]*-[0-9A-HJKMNP-TV-Z]{4,}' <<<"$1" | head -1; }

f2_scratch F2_T

# f2_fixture NAME DIR: a git repository at DIR, one commit, from
# conformance/fixtures/upgrade/NAME (#512). Fixture files named `dot-X` become
# `.X` and `*.in` lose the suffix, so this repository holds no live
# `.gitattributes`, `.claude/` or `AGENTS.md` of a fixture's.
f2_fixture() {
    local src="$REPO_ROOT/conformance/fixtures/upgrade/$1" d=$2 f t
    mkdir -p "$d"
    while IFS= read -r f; do
        t=$(sed -E 's#(^|/)dot-#\1.#g; s#\.in$##' <<<"$f")
        mkdir -p "$d/$(dirname "$t")" && /usr/bin/cp "$src/$f" "$d/$t"
    done < <(cd "$src" && find . -type f | LC_ALL=C sort)
    f2_git "$d" init -q -b main >/dev/null && f2_git "$d" add -A && f2_git "$d" commit -qm fixture \
        || { printf 'PLANT SETUP FAILED: fixture %s\n' "$1" >&2; exit 9; }
}

# f2_treehash DIR: the hash of DIR's working tree, untracked files included
# (ignored ones not), through a scratch index: the real index is untouched.
f2_treehash() {
    local idx
    idx=$(mktemp) && /usr/bin/rm -f "$idx"
    (cd "$1" && GIT_INDEX_FILE="$idx" git add -A >/dev/null 2>&1 && GIT_INDEX_FILE="$idx" git write-tree)
    /usr/bin/rm -f "$idx"
}

# ── the blind verifier (409-412) ───────────────────────────────────────────
# A fake verifier stands in for a model in every plant: no plant reaches one.
# Its control directory CTL holds what it does: `reply` (printed verbatim;
# absent: PASS each claim, FAIL one whose text says "(false)"), `rc`, `sleep`,
# `marker` (fixed strings, one a line: it writes those found in its
# working directory) and `also` (a
# script it runs). It writes back `calls`, and per call N `packet.N`,
# `env.N`, `cwd.N`, `found.N`, `also.N`.
f2_fake() {
    [[ -x "$F2_T/fake-verifier" ]] && return 0
    cat >"$F2_T/fake-verifier" <<'SH'
#!/bin/sh
d=$1
n=$(( $(cat "$d/calls" 2>/dev/null || echo 0) + 1 )); echo "$n" >"$d/calls"
cat >"$d/packet.$n"
env >"$d/env.$n"
pwd >"$d/cwd.$n"
[ -f "$d/marker" ] && { grep -rhoF -f "$d/marker" . 2>/dev/null | sort -u >"$d/found.$n"; true; }
[ -f "$d/also" ] && sh "$d/also" >"$d/also.$n" 2>&1
[ -f "$d/sleep" ] && sleep "$(cat "$d/sleep")"
if [ -f "$d/reply" ]; then cat "$d/reply"; else
  awk 'BEGIN{printf "{\"claims\":["; s=""}
       /^\[[0-9]+\] /{i=substr($1,2,length($1)-2); getline t; v=(t ~ /\(false\)/)?"FAIL":"PASS";
         printf "%s{\"index\":%s,\"verdict\":\"%s\",\"reason\":\"fake %s for claim %s\"}", s, i, v, v, i; s=","}
       /^## Results/{exit}
       END{print "]}"}' "$d/packet.$n"
fi
exit "$(cat "$d/rc" 2>/dev/null || echo 0)"
SH
    chmod +x "$F2_T/fake-verifier"
}

# f2_verify REPO CTL [TIMEOUT]: REPO's openwarrant.toml names the fake verifier
# with control directory CTL, committed.
f2_verify() {
    f2_fake; mkdir -p "$2"
    printf '\n[verify]\nargv = ["%s", "%s"]\ntimeout = %s\n' "$F2_T/fake-verifier" "$2" "${3:-20}" >>"$1/openwarrant.toml"
    f2_git "$1" commit -qam "verify: the fake verifier" >/dev/null
}

# f2_claim FILE KIND TEXT [INSTRUCTION]: add `[[done.prove]] agent` (KIND
# prove) or `[done.review] by = "agent"` (KIND review, TEXT its focus) to the
# header of the document FILE.
f2_claim() {
    local f=$1 kind=$2 text=$3 instr=${4:-Read the change.} add
    if [[ $kind == review ]]; then
        add=$(printf '[done.review]\nby = "agent"\nfocus = "%s"' "$text")
    else
        add=$(printf '[[done.prove]]\nclaim = "%s"\nagent = "%s"' "$text" "$instr")
    fi
    awk -v add="$add" 'BEGIN{n=0} /^\+\+\+$/{n++; if(n==2) print add} {print}' "$f" >"$f.tmp" && /usr/bin/mv -f "$f.tmp" "$f"
}

# f2_wts REPO: throwaway verifier worktrees left: under ow/verify and in
# `git worktree list`.
f2_wts() {
    local a b
    a=$(find "$1/.git/ow/verify" -mindepth 1 -maxdepth 1 2>/dev/null | wc -l)
    b=$(f2_git "$1" worktree list --porcelain | grep -c '/ow/verify/')
    echo $((a + b))
}
