# shellcheck shell=bash
# `war` beats the grep path on calls and on carried bytes (#479).
#
# Cost is context size times turns: every byte a command prints is paid again
# on every later turn (Argos v0.7 pair round, ~97% of tokens were cache reads),
# and every extra call re-pays the whole context. So `war` earns its place only
# when a question costs it no more calls and leaves no more bytes resident than
# the shortest grep/cat/git sequence that reaches the same answer.
#
# One fixture repository: twelve tickets (three done), a lane with a chain, a
# ticket another workspace holds, and config with a done_test. Per question a
# fixed grep path and a fixed war path; each is run, its output must contain
# the answer, and each is scored on
#   calls   = commands run (a `;` bundle is one call, on both sides), and
#   carried = sum over command i of bytes_i * (H - i), horizon H = 100 turns.
# A question fails when the war path scores worse than the grep path on either.
#
# Each claim beside its refusal:
# - Each path's output holds the answer, so a cheap path cannot win by saying
#   nothing: the scoring is refused (red) for a path that omits it.
# - Refused: a war path that reprints bodies (a synthetic one 20 KB long) loses.
#
# Later questions, each added by the PR that built its answer: may I edit this
#   file (#478 hook), the rule that governs a path (#476), what changed since I
#   started (#477).

echo "== war beats the grep path on calls and carried bytes (#479) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
HP_WAR="$REPO_ROOT/${WAR#./}"
hp_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
hp_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
HP_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$HP_T")
HP_H=100
HP_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
HP_R="$HP_T/repo"
# Where this battery's `war create` keeps ticket documents (lib.sh PLANT_LAYOUT).
HP_TD=docs/work; [[ "$PLANT_LAYOUT" != tickets ]] || HP_TD=docs/tickets
hp_in() { (cd "$1" && shift && "${HP_ENV[@]}" "$@" </dev/null 2>&1); }
hp_war() { hp_in "$HP_R" "$HP_WAR" "$@"; }
hp_id() { sed -n 's/^\([tw]-[0-9a-f]*\) .*/\1/p' <<<"$1" | head -n 1; }

# hp_score "call" "call"...: run each call (bash -c, in the fixture), leave the
# concatenated output in HP_OUT, the call count in HP_CALLS, carried in HP_CARRY.
hp_score() {
    local i=0 n out
    HP_OUT=""; HP_CALLS=0; HP_CARRY=0
    for c in "$@"; do
        i=$((i + 1))
        out=$(cd "$HP_R" && "${HP_ENV[@]}" bash -c "$c" </dev/null 2>&1)
        n=$(printf '%s\n' "$out" | wc -c)
        HP_CARRY=$((HP_CARRY + n * (HP_H - i)))
        HP_OUT+="$out"$'\n'
    done
    HP_CALLS=$i
}
# hp_loses WAR_CALLS WAR_CARRY GREP_CALLS GREP_CARRY: war is worse on either.
hp_loses() { [[ "$1" -gt "$3" || "$2" -gt "$4" ]]; }
HP_TABLE=()
# hp_question NAME: score HP_GREP and HP_WARC (arrays of calls). Every regex in
# HP_GREQ must match the grep path's output and every one in HP_WREQ the war
# path's, or that path has not reached the answer.
hp_has() { local o=$1 r; shift; for r in "$@"; do grep -qE -- "$r" <<<"$o" || { MISSING=$r; return 1; }; done; }
hp_question() {
    local name=$1 gc wc gk wk gout wout
    hp_score "${HP_GREP[@]}"; gc=$HP_CALLS; gk=$HP_CARRY; gout=$HP_OUT
    hp_score "${HP_WARC[@]}"; wc=$HP_CALLS; wk=$HP_CARRY; wout=$HP_OUT
    HP_TABLE+=("$(printf '%-34s grep %d call(s) %7d   war %d call(s) %7d' "$name" "$gc" "$gk" "$wc" "$wk")")
    if ! hp_has "$gout" "${HP_GREQ[@]}"; then
        hp_fail "$name" "grep path does not reach the answer (no /$MISSING/): $(head -c 200 <<<"$gout" | tr '\n' '|')"
    elif ! hp_has "$wout" "${HP_WREQ[@]}"; then
        hp_fail "$name" "war path does not reach the answer (no /$MISSING/): $(head -c 200 <<<"$wout" | tr '\n' '|')"
    elif hp_loses "$wc" "$wk" "$gc" "$gk"; then
        hp_fail "$name" "war loses: war $wc calls / $wk carried, grep $gc calls / $gk carried"
    else
        hp_ok "$name" "war $wc calls / $wk carried, grep $gc calls / $gk carried"
    fi
}

# ---- the fixture --------------------------------------------------------------
mkdir -p "$HP_R/src/api" "$HP_R/src/db" "$HP_R/src/web" && echo a >"$HP_R/src/api/a.rs" && echo d >"$HP_R/src/db/d.rs"
(cd "$HP_R" && "${HP_ENV[@]}" git init -q -b main) || { printf 'PLANT SETUP FAILED: repository\n' >&2; exit 9; }
hp_war init --vibe --done-test true >/dev/null
hp_war plan lane new api --paths 'src/api/**' >/dev/null
HP_A1=$(hp_id "$(hp_war create "Add the api route" --lane api --item "route" --item "handler" --test "cargo test api")")
HP_A2=$(hp_id "$(hp_war create "Validate api input" --lane api --item "schema")")
HP_B=$(hp_id "$(hp_war create "Document the route" --depends-on "$HP_A1" --item "docs")")
HP_C=$(hp_id "$(hp_war create "Fix db pool" --path 'src/db/**' --item "pool" --test "cargo test db" --item "metrics")")
HP_D=$(hp_id "$(hp_war create "Rename config key" --path 'conf/**' --item "rename")")
for t in "Tidy web assets" "Trim the changelog" "Pin the toolchain"; do
    d=$(hp_id "$(hp_war create "$t" --item "do it")")
    hp_war done "$d" --note "done early" >/dev/null
done
for t in "Rotate the log" "Add a smoke test" "Bump the lockfile"; do hp_war create "$t" --path 'src/web/**' --item "do it" >/dev/null; done
sed -i 's/^done_test = .*/done_test = "cargo test --quiet"/' "$HP_R/openwarrant.toml"
(cd "$HP_R" && "${HP_ENV[@]}" git add -A && "${HP_ENV[@]}" git commit -qm seed) >/dev/null 2>&1
HP_O="$HP_T/other"
(cd "$HP_R" && "${HP_ENV[@]}" git worktree add -q "$HP_O" -b other) >/dev/null 2>&1
hp_in "$HP_O" env OPENWARRANT_ACTOR=other "$HP_WAR" start "$HP_D" >/dev/null
for v in HP_A1 HP_A2 HP_B HP_C HP_D; do
    [[ "${!v}" == [tw]-* ]] || { printf 'PLANT SETUP FAILED: %s\n' "$v" >&2; exit 9; }
done
grep -q 'done_test = "cargo test --quiet"' "$HP_R/openwarrant.toml" || { printf 'PLANT SETUP FAILED: done_test\n' >&2; exit 9; }
HP_LOCK="$(cd "$HP_R" && git rev-parse --git-common-dir)/openwarrant"

# ---- what can I start now -----------------------------------------------------
# Truth: the api lane's first ticket and the unclaimed ones; not the one waiting
# on the lane's first, not the one the other workspace holds.
HP_GREP=("grep -rnE '^(alias|depends_on):|^  - |^- \\[' $HP_TD; ls \"\$(git rev-parse --git-common-dir)/openwarrant/claims\"")
HP_GREQ=('depends_on:' "$HP_D\\.lock" "$HP_A1")
HP_WARC=("\"$HP_WAR\" view ready")
HP_WREQ=("war start $HP_A1" "war start $HP_C")
hp_question "what can I start now"
# The war answer must also hold back the ticket that waits and the one held elsewhere.
if ! grep -q "war start $HP_B" <<<"$HP_OUT" && ! grep -q "war start $HP_D" <<<"$HP_OUT"; then
    hp_ok "what can I start now: held back" "not $HP_B (waits on $HP_A1), not $HP_D (held elsewhere)"
else
    hp_fail "what can I start now: held back" "$(head -c 300 <<<"$HP_OUT" | tr '\n' '|')"
fi

# ---- who holds this ticket, may I take it --------------------------------------
HP_GREP=("grep -rhoE '\"(actor_ref|workspace|lease_until|type)\":\"[^\"]*\"' \"\$(git rev-parse --git-common-dir)/openwarrant/events/$HP_D/\"")
HP_GREQ=('"actor_ref":"other"' '"lease_until":"' '"type":"work.claimed"')
HP_WARC=("\"$HP_WAR\" start $HP_D")
HP_WREQ=("claimed by other" "free in")
hp_question "who holds it, may I take it"

# ---- what must this ticket pass before done -----------------------------------
HP_GREP=("grep -rnE 'done_test|^run:|^on:' openwarrant.toml $HP_TD/$HP_C*")
HP_GREQ=('done_test = "cargo test --quiet"' 'run: cargo test db')
HP_WARC=("\"$HP_WAR\" done $HP_C --dry-run")
HP_WREQ=('at close: cargo test --quiet' 'cargo test db')
hp_question "what must it pass before done"

# ---- #476/#477: what rule governs a path now; what changed since I started ----------
# A ticket that implements an ADR whose `## Current rule` is a paragraph, as one is,
# worked in an agent session (OPENWARRANT_SESSION_ID names it for `war`).
# What governs: grep reads the ADR for the path, then the in-force section; war's
# first `start` points at the section's line, with its first line.
# What changed: grep reads the status, the diff and the ticket again; war's repeat
# `start` in the same session prints what changed and `unchanged` for the rest.
HP_SE=hp-371
mkdir -p "$HP_R/docs/adr/atoms" "$HP_R/docs/work/t-0371" "$HP_R/src/rules"
echo r >"$HP_R/src/rules/limit.rs"
printf -- '---\nschema: oh.war/atom/v1\nadr_uuid: 01a239b1-960f-79c5-bec4-5b100977ad71\nlocal_alias: CT-ADR-0071\nrole: adr\njurisdiction: bound\norder: 30\nclassification: internal\nstatus: accepted\n---\n\n# ADR CT-0071: Request limits\n\n## Status\n\nAccepted 2026-10-01. Applies to src/rules/**.\n\n## Decision\n\nRequests are limited per client.\n\n## Current rule\nbuilt_from am-1\n\nA client MUST NOT exceed 100 requests a minute on any route under src/rules.\nThe limit is counted per client key, not per address, over a sliding window of\nsixty seconds. A request over the limit MUST be refused with status 429 and a\nRetry-After header naming the seconds until the window admits it. A batch counts\nas one request per member. Health checks, and requests carrying the operator\ncredential, are not counted. A limit change MUST ship with a test that\nexercises both sides of the new limit, and MUST NOT lower the limit for an\nexisting client without the notice period the contract names.\n\n## Amendment 1 (accepted 2026-11-01) — batch counting\nstatus: accepted\ndate: 2026-11-01\n\nBatches count per member.\n' >"$HP_R/docs/adr/atoms/CT-ADR-0071-limits.md"
printf -- '---\nformat: openwarrant/1.0\nprofile: ticket\nalias: t-0371\nuuid: 01a0e1c2-0b7d-7c11-8f2e-5d6c7b8a9e71\nsummary: Enforce the request limit.\nimplements: CT-ADR-0071\npaths: src/rules/**\n---\n# Enforce the request limit\n\n## Intent\nRefuse the 101st request in a minute.\n\n## Checklist\n- [ ] Count per client key (i-7101)\n- [ ] Refuse with 429 (i-7102)\n' >"$HP_R/docs/work/t-0371/t-0371-limit.md"
(cd "$HP_R" && "${HP_ENV[@]}" git add -A && "${HP_ENV[@]}" git commit -qm limits) >/dev/null 2>&1
[[ -f "$HP_R/docs/work/t-0371/t-0371-limit.md" ]] || { printf 'PLANT SETUP FAILED: t-0371\n' >&2; exit 9; }

HP_GREP=("grep -rn 'src/rules' docs/adr" "sed -n '/^## Current rule/,/^## Amendment/p' docs/adr/atoms/CT-ADR-0071-limits.md")
HP_GREQ=('CT-ADR-0071-limits.md:[0-9]+:' 'MUST NOT exceed 100 requests a minute' 'Retry-After')
HP_WARC=("OPENWARRANT_SESSION_ID=$HP_SE \"$HP_WAR\" start t-0371")
HP_WREQ=('CT-ADR-0071-limits.md:[0-9]+ — current rule: A client MUST NOT exceed 100 requests a minute')
hp_question "what rule governs src/rules/limit.rs"

# A change since it started: a teammate adds an item to the ticket file.
sed -i 's/^- \[ \] Refuse with 429 (i-7102)$/&\n- [ ] Log each refusal (i-7103)/' "$HP_R/docs/work/t-0371/t-0371-limit.md"
HP_GREP=("git status --short; git diff --stat; cat docs/work/t-0371/t-0371-limit.md")
HP_GREQ=('t-0371-limit.md' 'Log each refusal')
HP_WARC=("OPENWARRANT_SESSION_ID=$HP_SE \"$HP_WAR\" start t-0371")
HP_WREQ=('^\+ - \[ \] Log each refusal' 'close: unchanged \([0-9a-f]{8}\)')
hp_question "what changed since I started"

# ---- may I edit this file ------------------------------------------------------
# A file a RESOLVED Warrant pins. Grep path: the shortest search over the
# deliverables plus the file that says whether the Warrant is resolved. War path:
# the line the post-tool hook adds to the Read the agent made anyway (#478), so
# it costs no call of its own: scored as 0 calls, its bytes carried from the Read.
HP_PIN="src/pinned.rs"
mkdir -p "$HP_R/docs/warrants" && cp -r "$REPO_ROOT/docs/warrants/OW-WAR-0033" "$HP_R/docs/warrants/OW-WAR-0033" \
    && sed -i "s#^target_ref = \"crates/openwarrant-cli/src/show.rs\"#target_ref = \"$HP_PIN\"#" "$HP_R/docs/warrants/OW-WAR-0033/deliverables.toml" \
    && echo p >"$HP_R/$HP_PIN" || { printf 'PLANT SETUP FAILED: a pinned file\n' >&2; exit 9; }
HP_GREP=("grep -l '$HP_PIN' docs/warrants/*/deliverables.toml; ls docs/warrants/*/resolution.toml")
HP_GREQ=("OW-WAR-0033/deliverables.toml" "OW-WAR-0033/resolution.toml")
HP_WARC=("\"$HP_WAR\" admin annotate $HP_PIN")
HP_WREQ=("pinned by OW-WAR-0033; edits need a signed correction")
hp_score "${HP_GREP[@]}"; gc=$HP_CALLS; gk=$HP_CARRY; gout=$HP_OUT
hp_score "${HP_WARC[@]}"; wk=$((${#HP_OUT} * (HP_H - 1))); wout=$HP_OUT
HP_TABLE+=("$(printf '%-34s grep %d call(s) %7d   war %d call(s) %7d' "may I edit this file" "$gc" "$gk" 0 "$wk")")
if ! hp_has "$gout" "${HP_GREQ[@]}"; then
    hp_fail "may I edit this file" "grep path does not reach the answer (no /$MISSING/)"
elif ! hp_has "$wout" "${HP_WREQ[@]}"; then
    hp_fail "may I edit this file" "war path does not reach the answer (no /$MISSING/): $(head -c 200 <<<"$wout" | tr '\n' '|')"
elif hp_loses 0 "$wk" "$gc" "$gk"; then
    hp_fail "may I edit this file" "war loses: war 0 calls / $wk carried, grep $gc calls / $gk carried"
else
    hp_ok "may I edit this file" "war 0 calls / $wk carried, grep $gc calls / $gk carried"
fi
# Refused: a file no resolved Warrant pins gets no line, so the grep path is not
# beaten by an annotation that says something about every file.
hp_score "\"$HP_WAR\" admin annotate src/api/a.rs"
[[ -z "${HP_OUT//[[:space:]]/}" ]] && hp_ok "an unpinned file gets no line" "silent" || hp_fail "an unpinned file gets no line" "$HP_OUT"

printf '%s\n' "${HP_TABLE[@]}"

# Refusal: a war path that reprints bodies loses on carried bytes.
big=$(head -c 20000 /dev/zero | tr '\0' x)
hp_score "printf '%s' \"$big\""
if hp_loses 1 "$HP_CARRY" 1 4000; then
    hp_ok "a path that reprints bodies loses" "20 KB in one call: $HP_CARRY carried against 4000"
else
    hp_fail "a path that reprints bodies loses" "hp_loses did not flag $HP_CARRY against 4000"
fi
