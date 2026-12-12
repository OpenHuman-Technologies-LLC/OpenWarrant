# shellcheck shell=bash
# OW-ADR-0038: the done gate per ticket, and claims kept local. Each claim
# beside its refusal or negative case:
#   an item tick with no test of its own runs nothing and ticks as claimed;
#   the close runs [tickets] done_test, and a failing one refuses the close;
#   an item's own test runs on a plain `war done` and decides it;
#   the close says how many items done_test alone stands for, and says
#   nothing when every item has a test;
#   a pass is kept by (command, tree): an unchanged tree does not run it
#   again, a changed one does;
#   `war start` and a release leave no tracked diff and no absolute path,
#   the claim is in the clone's local events, and a second claimer is still
#   refused by the holder's name;
#   a ticket closed on a branch is not claimable elsewhere while the branch
#   exists, and is once the branch is gone.

echo "== the done gate per ticket, claims local (OW-ADR-0038) =="
for v in OPENWARRANT_SESSION_ID KATANA_SESSION_ID OPENCODE_SESSION_ID OPENCODE CODEX_THREAD_ID CODEX_SESSION_ID \
         CLAUDE_CODE_SESSION_ID OPENWARRANT_ACTOR; do unset "$v"; done
DG_T=$(mktemp -d)
dg_ok() { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
dg_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
DG_WAR="$REPO_ROOT/${WAR#./}"
DG_R="$DG_T/repo"
dgw() { env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u OPENWARRANT_VERBOSE OPENWARRANT_NO_PROJECTS=1 \
    OPENWARRANT_ACTOR="${DG_AS:-plant-agent}" "$DG_WAR" --root "${DG_AT:-$DG_R}" "$@" </dev/null; }
dg_id() { python3 -c 'import json,sys; v=json.load(sys.stdin)["result"]; print(v["id"], *[i["id"] for i in v.get("items", [])])'; }
dg_runs() { if [[ -f "$DG_T/count" ]]; then wc -l < "$DG_T/count" | tr -d ' '; else echo 0; fi; }
dg_git() { git -C "$DG_R" -c user.name=plant -c user.email=plant@invalid -c commit.gpgsign=false "$@"; }

mkdir -p "$DG_R"; git -C "$DG_R" init -q -b main .
printf 'echo run >> "%s"\ntest -f ok\n' "$DG_T/count" > "$DG_R/check.sh"
: > "$DG_R/ok"; printf 'one\n' > "$DG_R/src.txt"
dgw init --format 1 --namespace DG >/dev/null 2>&1
dgw init --done-test "sh check.sh" >/dev/null 2>&1
dg_git add -A; dg_git commit -qm init

# ---- an item tick runs nothing; the close runs it, and a fail refuses it ---------
read -r DG_ID DG_A DG_B <<<"$(dgw --json create "Two steps" -i a -i b | dg_id)"
dgw start "$DG_ID" >/dev/null 2>&1
DG_N=$(dg_runs)
DG_OUT=$(dgw done "$DG_ID/$DG_A" 2>&1); DG_S=$?
if [[ $DG_S -eq 0 && $(dg_runs) == "$DG_N" ]] && grep -qF 'ticked as claimed: nothing was checked' <<<"$DG_OUT"; then
    dg_ok "an item tick runs nothing" "claimed, done_test not run"
else
    dg_fail "an item tick runs nothing" "exit $DG_S, runs $DG_N -> $(dg_runs): $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-200)"
fi
command rm -f "$DG_R/ok"
DG_OUT=$(dgw done "$DG_ID/$DG_B" 2>&1); DG_S=$?
DG_DOC=$(cat "$(tk "$DG_R/docs/tickets/$DG_ID.md")")
if [[ $DG_S -eq 2 && $(dg_runs) == $((DG_N + 1)) ]] && grep -qF 'ticket.check-failed' <<<"$DG_OUT" \
    && grep -q "^- \[ \] b" <<<"$DG_DOC"; then
    dg_ok "a failing close is refused" "the last item: done_test ran, failed, nothing ticked"
else
    dg_fail "a failing close is refused" "exit $DG_S, runs $(dg_runs): $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-200)"
fi
: > "$DG_R/ok"
DG_OUT=$(dgw done "$DG_ID/$DG_B" 2>&1); DG_S=$?
if [[ $DG_S -eq 0 ]] && grep -qF 'ticked at observed: default passed' <<<"$DG_OUT" \
    && grep -qxF '2 of 2 items have no test of their own; done_test is the only evidence' <<<"$DG_OUT"; then
    dg_ok "the close runs it, and says so" "observed; 2 of 2 items have no test of their own"
else
    dg_fail "the close runs it, and says so" "exit $DG_S: $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-300)"
fi

# ---- an item's own test runs on a plain done; every item tested: no line ----------
read -r DG_ID DG_A DG_B <<<"$(dgw --json create "Tested steps" -i a -i b | dg_id)"
dgw plan add "$DG_ID/$DG_A" --test "test -f a.flag" >/dev/null 2>&1
dgw plan add "$DG_ID/$DG_B" --test "test -f b.flag" >/dev/null 2>&1
dgw start "$DG_ID" >/dev/null 2>&1
DG_N=$(dg_runs)
DG_OUT=$(dgw done "$DG_ID/$DG_A" 2>&1); DG_S=$?
: > "$DG_R/a.flag"
DG_OUT2=$(dgw done "$DG_ID/$DG_A" 2>&1); DG_S2=$?
if [[ $DG_S -eq 2 && $DG_S2 -eq 0 && $(dg_runs) == "$DG_N" ]] && grep -qF 'check.failed' <<<"$DG_OUT" \
    && grep -qF 'ticked at observed:' <<<"$DG_OUT2" && ! grep -q 'default' <<<"$DG_OUT2"; then
    dg_ok "an item's own test decides it" "failing: refused; passing: observed; done_test not run"
else
    dg_fail "an item's own test decides it" "exit $DG_S/$DG_S2, runs $DG_N -> $(dg_runs): $(tr '\n' '|' <<<"$DG_OUT$DG_OUT2" | cut -c1-300)"
fi
: > "$DG_R/b.flag"
DG_OUT=$(dgw done "$DG_ID/$DG_B" 2>&1); DG_S=$?
if [[ $DG_S -eq 0 ]] && grep -qF 'default passed' <<<"$DG_OUT" && ! grep -q 'no test of their own' <<<"$DG_OUT"; then
    dg_ok "every item tested: no warning" "the close ran done_test beside b's test, and named no untested item"
else
    dg_fail "every item tested: no warning" "exit $DG_S: $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-300)"
fi

# ---- a pass is kept by (command, tree) ----------------------------------------------
read -r DG_X _ <<<"$(dgw --json create "First close" | dg_id)"
read -r DG_Y _ <<<"$(dgw --json create "Second close" | dg_id)"
read -r DG_Z _ <<<"$(dgw --json create "Third close" | dg_id)"
for t in "$DG_X" "$DG_Y" "$DG_Z"; do dgw start "$t" >/dev/null 2>&1; done
dgw done "$DG_X" >/dev/null 2>&1
DG_N=$(dg_runs)
DG_OUT=$(dgw done "$DG_Y" 2>&1); DG_S=$?
printf 'two\n' >> "$DG_R/src.txt"
DG_OUT2=$(dgw done "$DG_Z" 2>&1); DG_S2=$?
DG_CACHE=$(ls "$DG_R/.git/openwarrant/done-test/" 2>/dev/null | wc -l)
if [[ $DG_S -eq 0 && $DG_S2 -eq 0 && $DG_CACHE -ge 1 ]] && grep -qE 'default passed at [0-9a-f-]+, tree unchanged' <<<"$DG_OUT" \
    && [[ $(dg_runs) == $((DG_N + 1)) ]] && ! grep -q 'tree unchanged' <<<"$DG_OUT2"; then
    dg_ok "a pass is kept by tree" "unchanged: not run, said in one line; one changed file: run again"
else
    dg_fail "a pass is kept by tree" "exit $DG_S/$DG_S2, runs $DG_N -> $(dg_runs), cache $DG_CACHE: $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-200)"
fi

# ---- war start leaves no tracked diff; the claim race still names its holder ---------
dg_git add -A; dg_git commit -qm work
read -r DG_ID _ <<<"$(dgw --json create "Claimed" | dg_id)"
dg_git add -A; dg_git commit -qm ticket
DG_AS=alice dgw start "$DG_ID" >/dev/null 2>&1; DG_S=$?
DG_DIFF=$(dg_git status --porcelain)
DG_ERR=$(DG_AS=bob dgw start "$DG_ID" 2>&1); DG_S2=$?
DG_AS=alice dgw admin release "$DG_ID" >/dev/null 2>&1; DG_S3=$?
DG_DIFF2=$(dg_git status --porcelain)
# check.sh names the plant's own counter; every other tracked file is the tool's.
DG_LEAK=$(dg_git ls-files -z -- ':!check.sh' | (cd "$DG_R" && xargs -0 grep -l -F "$DG_T" 2>/dev/null) | head -3)
if [[ $DG_S -eq 0 && -z "$DG_DIFF" && $DG_S3 -eq 0 && -z "$DG_DIFF2" && -z "$DG_LEAK" ]] \
    && grep -q '"work.claimed"' "$(ev "$DG_R" "$DG_ID")" && grep -q '"work.released"' "$(ev "$DG_R" "$DG_ID")" \
    && [[ $DG_S2 -eq 2 ]] && grep -qF 'work.claimed-by-other' <<<"$DG_ERR" && grep -qF 'alice' <<<"$DG_ERR"; then
    dg_ok "war start leaves no tracked diff" "claim and release local; bob refused naming alice; no absolute path tracked"
else
    dg_fail "war start leaves no tracked diff" "start $DG_S, bob $DG_S2, release $DG_S3; diff '$DG_DIFF' '$DG_DIFF2'; leak '$DG_LEAK': $DG_ERR"
fi

# ---- done on a branch: held until it merges ------------------------------------------
read -r DG_ID _ <<<"$(dgw --json create "On a branch" | dg_id)"
dg_git add -A; dg_git commit -qm branch-ticket
dg_git worktree add -q "$DG_T/wt" -b feat >/dev/null 2>&1
DG_AT="$DG_T/wt" dgw start "$DG_ID" >/dev/null 2>&1
DG_AT="$DG_T/wt" dgw done "$DG_ID" >/dev/null 2>&1; DG_S=$?
DG_ERR=$(DG_AS=bob dgw start "$DG_ID" 2>&1); DG_S2=$?
DG_READY=$(dgw --json view ready 2>/dev/null)
dg_git worktree remove --force "$DG_T/wt" >/dev/null 2>&1
dg_git branch -q -D feat >/dev/null 2>&1
DG_OUT=$(DG_AS=bob dgw start "$DG_ID" 2>&1); DG_S3=$?
if [[ $DG_S -eq 0 && $DG_S2 -eq 2 && $DG_S3 -eq 0 ]] \
    && grep -qF "$DG_ID is done on branch feat, waiting for its merge" <<<"$DG_ERR" && ! grep -qF "\"$DG_ID\"" <<<"$DG_READY"; then
    dg_ok "done on a branch holds the work" "not ready and refused naming feat; feat deleted unmerged: claimable again"
else
    dg_fail "done on a branch holds the work" "done $DG_S, bob $DG_S2 then $DG_S3: $(tr '\n' '|' <<<"$DG_ERR$DG_OUT" | cut -c1-300)"
fi

# ---- done --dry-run lists what done runs, and changes nothing ----------------------
# Claim: it names each item's test and the close's done_test, and says "cached"
# only while the work tree is the one a pass was kept for. Refusals: it runs
# nothing and leaves the events, the done-test cache and the ticket file
# byte-identical; touching a file drops "cached"; a ticket another agent holds
# is refused as `war done` refuses it.
dg_hash() { { find "$DG_R/.git/openwarrant/events" "$DG_R/.git/openwarrant/done-test" -type f 2>/dev/null | sort | xargs -r sha256sum; sha256sum "$1"; } | sha256sum; }
read -r DG_WARM _ <<<"$(dgw --json create "Warm the cache" | dg_id)"
dgw start "$DG_WARM" >/dev/null 2>&1; dgw done "$DG_WARM" >/dev/null 2>&1
read -r DG_ID DG_A DG_B <<<"$(dgw --json create "Peek" -i a -i b | dg_id)"
dgw plan add "$DG_ID/$DG_A" --test "test -f a.flag" >/dev/null 2>&1
dgw start "$DG_ID" >/dev/null 2>&1
DG_DOC=$(tk "$DG_R/docs/tickets/$DG_ID.md")
DG_N=$(dg_runs); DG_BEFORE=$(dg_hash "$DG_DOC")
DG_OUT=$(dgw done "$DG_ID" --dry-run 2>&1); DG_S=$?
DG_AFTER=$(dg_hash "$DG_DOC")
if [[ $DG_S -eq 0 && "$DG_BEFORE" == "$DG_AFTER" && $(dg_runs) == "$DG_N" ]] \
    && grep -qxF "item $DG_A: test -f a.flag" <<<"$DG_OUT" && grep -qxF "item $DG_B: no test" <<<"$DG_OUT" \
    && grep -qxF 'at close: sh check.sh (passed on this tree, cached)' <<<"$DG_OUT"; then
    dg_ok "done --dry-run lists, runs nothing" "each item's test, the close's done_test, cached; events, cache and ticket byte-identical"
else
    dg_fail "done --dry-run lists, runs nothing" "exit $DG_S, runs $DG_N -> $(dg_runs), hash same: $([[ "$DG_BEFORE" == "$DG_AFTER" ]] && echo yes || echo no): $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-300)"
fi
echo changed > "$DG_R/touched.txt"
DG_BEFORE=$(dg_hash "$DG_DOC")
DG_OUT=$(dgw done "$DG_ID" --dry-run 2>&1); DG_S=$?
if [[ $DG_S -eq 0 && "$DG_BEFORE" == "$(dg_hash "$DG_DOC")" ]] && grep -qxF 'at close: sh check.sh' <<<"$DG_OUT" \
    && ! grep -qF cached <<<"$DG_OUT"; then
    dg_ok "a touched tree is not cached" "one file added: the cached note is gone, the line still names done_test"
else
    dg_fail "a touched tree is not cached" "exit $DG_S: $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-300)"
fi
command rm -f "$DG_R/touched.txt"
DG_ERR=$(DG_AS=bob dgw done "$DG_ID" --dry-run 2>&1); DG_S=$?
DG_ERR2=$(DG_AS=bob dgw done "$DG_ID" 2>&1); DG_S2=$?
if [[ $DG_S -eq 2 && $DG_S2 -eq 2 ]] && grep -qF 'work.claimed-by-other' <<<"$DG_ERR" && grep -qF 'work.claimed-by-other' <<<"$DG_ERR2" \
    && grep -qF 'plant-agent' <<<"$DG_ERR" && grep -qF 'plant-agent' <<<"$DG_ERR2"; then
    dg_ok "done --dry-run is refused as done is" "bob: work.claimed-by-other from both"
else
    dg_fail "done --dry-run is refused as done is" "dry $DG_S: $(tr '\n' '|' <<<"$DG_ERR" | cut -c1-200); done $DG_S2: $(tr '\n' '|' <<<"$DG_ERR2" | cut -c1-200)"
fi

# ---- the dry run names the lane refusal done would hit, and writes nothing --------
# Claim: for a lane item with 12 files changed outside its paths (more than a
# list shows, so `war done` would write a full-list report), the dry run prints
# `would refuse: lane.outside-paths (12 files; first: ...)` and every byte
# under .git/openwarrant and the ticket is unchanged (no report file).
# Refusals: with the files removed the line is gone; and `war done` itself
# refuses with the same rule, so the line names what really happens.
dg_all() { { find "$DG_R/.git/openwarrant" -type f 2>/dev/null | sort | xargs -r sha256sum; sha256sum "$1"; } | sha256sum; }
mkdir -p "$DG_R/src/api" && : > "$DG_R/src/api/a.rs"
dgw plan lane new api --paths 'src/api/**' >/dev/null 2>&1
read -r DG_LID _ <<<"$(dgw --json create "Lane one" --lane api -i x --test true | dg_id)"
dg_git add -A; dg_git commit -qm lane
dgw start --lane api >/dev/null 2>&1
mkdir -p "$DG_R/outside/deep"; for i in 1 2 3 4 5 6 7 8 9 10 11 12; do echo "$i" > "$DG_R/outside/deep/f$i"; done
DG_LDOC=$(tk "$DG_R/docs/tickets/$DG_LID.md")
DG_BEFORE=$(dg_all "$DG_LDOC")
DG_OUT=$(dgw done "$DG_LID" --dry-run 2>&1); DG_S=$?
DG_AFTER=$(dg_all "$DG_LDOC")
if [[ $DG_S -eq 0 && "$DG_BEFORE" == "$DG_AFTER" ]] \
    && grep -qxF 'would refuse: lane.outside-paths (12 files; first: outside/deep/…)' <<<"$DG_OUT" \
    && [[ ! -d "$DG_R/.git/openwarrant/reports" ]]; then
    dg_ok "dry run names the lane refusal" "12 outside files: one line, no report file, bytes unchanged"
else
    dg_fail "dry run names the lane refusal" "exit $DG_S, hash same: $([[ "$DG_BEFORE" == "$DG_AFTER" ]] && echo yes || echo no): $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-300)"
fi
DG_REAL=$(dgw done "$DG_LID" 2>&1); DG_S=$?
command rm -rf "$DG_R/outside"
DG_OUT=$(dgw done "$DG_LID" --dry-run 2>&1); DG_S2=$?
if [[ $DG_S -eq 2 ]] && grep -qF 'lane.outside-paths' <<<"$DG_REAL" \
    && [[ $DG_S2 -eq 0 ]] && ! grep -qF 'would refuse' <<<"$DG_OUT"; then
    dg_ok "the named refusal is the real one" "done refused lane.outside-paths; clean tree: no would-refuse line"
else
    dg_fail "the named refusal is the real one" "done $DG_S: $(tr '\n' '|' <<<"$DG_REAL" | cut -c1-160); dry $DG_S2: $(tr '\n' '|' <<<"$DG_OUT" | cut -c1-160)"
fi

command rm -rf "$DG_T"
unset DG_T DG_WAR DG_R DG_AS DG_AT DG_ID DG_A DG_B DG_X DG_Y DG_Z DG_N DG_S DG_S2 DG_S3 DG_OUT DG_OUT2 DG_ERR \
    DG_DOC DG_LID DG_LDOC DG_REAL DG_WARM DG_BEFORE DG_AFTER DG_ERR2 DG_CACHE DG_DIFF DG_DIFF2 DG_LEAK DG_READY
unset -f dg_ok dg_fail dgw dg_id dg_runs dg_git dg_all
