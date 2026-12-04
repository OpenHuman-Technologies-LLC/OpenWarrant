# shellcheck shell=bash
# #497: `war done --dry-run` evaluates the enforce gate read-only.
#
# One scratch program on `main`; a Warrant started on a worktree of its own, then
# a change to the file it follows lands on main.
# Claim: above Ticket level the dry run prints `would refuse: done.unseen
# (docs/plan.md)` and writes nothing (every byte under .git/openwarrant and the
# item's files is as it was, and no notice was posted); `war done` is then refused
# with the same rule; once the claim has seen the change the line names the next
# refusal (`done.behind`), and once the workspace holds it the line is gone.
# Refusals: an item nothing reaches shows no `would refuse`, and a Ticket (which
# only warns) shows none either, with the change unseen.

echo "== war done --dry-run, the enforce gate read-only (#497) =="
DD_ROOT=$(scratch_corpus DD)
[[ -d "${DD_ROOT:-}/.git" ]] || { printf 'PLANT SETUP FAILED: no scratch corpus (run through conformance/plant.sh)\n' >&2; exit 9; }
DD_WAR="$REPO_ROOT/${WAR#./}"
DD_T=$(mktemp -d)
dd_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
dd_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
dd_g() { git -C "$DD_ROOT" -c user.email=plant@invalid -c user.name=plant "$@"; }
dd_as() {
    local actor="$1" at="$2"; shift 2
    env -u SSH_AUTH_SOCK -u SSH_AGENT_PID OPENWARRANT_ACTOR="$actor" OPENWARRANT_SESSION_ID=plant-375 \
        "$DD_WAR" --root "$at" "$@" >"$DD_T/out" 2>"$DD_T/err" </dev/null
}
dd_field() { python3 -c 'import json,sys; v=json.load(open(sys.argv[1]))
for k in sys.argv[2].split("."): v=v[int(k)] if k.isdigit() else v[k]
print(v)' "$DD_T/out" "$1"; }
dd_create() { dd_as owner "$DD_ROOT" --json create "$@" && dd_field result.id; }
dd_commit() { dd_g add -A; dd_g commit -qm "$1"; }
dd_start() { dd_as "$1" "$DD_ROOT" --json start --worktree --print "$2" && dd_field result.worktree; }
dd_merge() { git -C "$1" -c user.email=p@i -c user.name=p merge -q --no-edit main >/dev/null 2>&1; }
# Every byte under .git/openwarrant, the working files of the item, and git's own status.
dd_state() {
    {
        find "$DD_ROOT/.git/openwarrant" -type f 2>/dev/null | sort | xargs -r sha256sum
        (cd "$1" && git status --porcelain; cat docs/tickets/*.md docs/work/*/*.md docs/tickets/*/journal.jsonl docs/work/*/journal.jsonl 2>/dev/null)
    } | sha256sum
}
dd_says() { grep -qF -- "$1" "$DD_T/err"; }
dd_out_has() { grep -qxF -- "$1" "$DD_T/out"; }

dd_g branch -M main
mkdir -p "$DD_ROOT/docs"
printf '# Plan\n\nOLD\n' >"$DD_ROOT/docs/plan.md"
DD_TICKET=$(dd_create "A ticket from the plan" --body "Follow docs/plan.md.")
DD_WARRANT=$(dd_create "A Warrant from the plan" --body "Follow docs/plan.md." --test 'grep -q NEW docs/plan.md')
DD_ALONE=$(dd_create "Nothing reaches this Warrant" --test true)
dd_commit 'the items and the plan'
DD_WT=$(dd_start tess "$DD_TICKET")
DD_W1=$(dd_start wes "$DD_WARRANT")
DD_W2=$(dd_start nia "$DD_ALONE")
for d in "$DD_WT" "$DD_W1" "$DD_W2"; do
    [[ -d "${d:-}" ]] || { printf 'PLANT SETUP FAILED: no worktree: %s\n' "$(head -c 300 "$DD_T/err")" >&2; exit 9; }
done
sed -i 's/^OLD$/NEW/' "$DD_ROOT/docs/plan.md"
dd_commit 'amend the plan'

# ---- the dry run names done.unseen and writes nothing; done refuses the same -------
DD_BEFORE=$(dd_state "$DD_W1")
dd_as wes "$DD_W1" done "$DD_WARRANT" --dry-run; DD_RC=$?
DD_AFTER=$(dd_state "$DD_W1")
if [[ $DD_RC == 0 ]] && dd_out_has 'would refuse: done.unseen (docs/plan.md)' && [[ "$DD_BEFORE" == "$DD_AFTER" ]] \
    && ! dd_says 'notice'; then
    dd_ok "dry run names the enforce refusal" "would refuse: done.unseen (docs/plan.md); events, notices and files byte-identical"
else
    dd_fail "dry run names the enforce refusal" "exit $DD_RC, bytes same: $([[ "$DD_BEFORE" == "$DD_AFTER" ]] && echo yes || echo no): $(head -3 "$DD_T/out" "$DD_T/err" | tr '\n' '|' | cut -c1-300)"
fi
dd_as wes "$DD_W1" --json done "$DD_WARRANT" --dry-run
if python3 -c 'import json,sys; v=json.load(open(sys.argv[1]))["result"]; sys.exit(0 if v["would_refuse"]==["would refuse: done.unseen (docs/plan.md)"] else 1)' "$DD_T/out" 2>/dev/null; then
    dd_ok "would_refuse carries it in JSON" "one entry, the same line"
else
    dd_fail "would_refuse carries it in JSON" "$(head -c 300 "$DD_T/out")"
fi
DD_BEFORE=$(dd_state "$DD_W1")
dd_as wes "$DD_W1" done "$DD_WARRANT" --note done; DD_RC=$?
DD_AFTER=$(dd_state "$DD_W1")
# The hash can tell: the real done posts the notice the dry run held back.
if [[ $DD_RC == 2 ]] && dd_says 'refused (done.unseen):' && [[ "$DD_BEFORE" != "$DD_AFTER" ]]; then
    dd_ok "the named refusal is the real one" "war done refused done.unseen, and posted what the dry run did not"
else
    dd_fail "the named refusal is the real one" "exit $DD_RC: $(head -3 "$DD_T/err" | tr '\n' '|')"
fi

# ---- seen, not held: the next refusal; then held: the line is gone ------------------
dd_as wes "$DD_W1" start "$DD_WARRANT"
DD_BEFORE=$(dd_state "$DD_W1")
dd_as wes "$DD_W1" done "$DD_WARRANT" --dry-run; DD_RC=$?
DD_AFTER=$(dd_state "$DD_W1")
if [[ $DD_RC == 0 ]] && grep -q '^would refuse: done.behind (' "$DD_T/out" && ! dd_out_has 'would refuse: done.unseen (docs/plan.md)' \
    && [[ "$DD_BEFORE" == "$DD_AFTER" ]]; then
    dd_ok "once seen, the next refusal" "would refuse: done.behind; bytes unchanged"
else
    dd_fail "once seen, the next refusal" "exit $DD_RC: $(head -3 "$DD_T/out" | tr '\n' '|' | cut -c1-300)"
fi
dd_merge "$DD_W1"
dd_as wes "$DD_W1" done "$DD_WARRANT" --dry-run; DD_RC=$?
if [[ $DD_RC == 0 ]] && ! grep -q 'would refuse' "$DD_T/out"; then
    dd_ok "fixed: the line disappears" "workspace holds the change; no would refuse"
else
    dd_fail "fixed: the line disappears" "exit $DD_RC: $(head -3 "$DD_T/out" | tr '\n' '|' | cut -c1-300)"
fi
dd_as wes "$DD_W1" done "$DD_WARRANT" --note done; DD_RC=$?
if [[ $DD_RC == 0 ]]; then
    dd_ok "and the real done passes" "exit 0"
else
    dd_fail "and the real done passes" "exit $DD_RC: $(head -3 "$DD_T/err" | tr '\n' '|')"
fi

# ---- where enforce passes, or only warns: nothing is named --------------------------
dd_as nia "$DD_W2" done "$DD_ALONE" --dry-run; DD_RC=$?
DD_OUT1=$(cat "$DD_T/out")
dd_as tess "$DD_WT" done "$DD_TICKET" --dry-run; DD_RC2=$?
DD_OUT2=$(cat "$DD_T/out")
if [[ $DD_RC == 0 && $DD_RC2 == 0 ]] && ! grep -q 'would refuse' <<<"$DD_OUT1$DD_OUT2"; then
    dd_ok "no refusal, no line" "an unaffected Warrant and an unseen-change Ticket (warns, closes): none"
else
    dd_fail "no refusal, no line" "exit $DD_RC/$DD_RC2: $(tr '\n' '|' <<<"$DD_OUT1$DD_OUT2" | cut -c1-300)"
fi

command rm -rf "$DD_T"
unset DD_ROOT DD_WAR DD_T DD_TICKET DD_WARRANT DD_ALONE DD_WT DD_W1 DD_W2 DD_BEFORE DD_AFTER DD_RC DD_RC2 DD_OUT1 DD_OUT2
unset -f dd_ok dd_fail dd_g dd_as dd_field dd_create dd_commit dd_start dd_merge dd_state dd_says dd_out_has
