# shellcheck shell=bash
# Format 2.0 leaves 1.x alone (#517 stage 3).
#
# Each claim beside its refusal:
# - In a 1.x repository, `war create`, `start`, `done` and `ls` behave as
#   before, `war --help` lists the 1.x daily verbs, and `war admin mcp` serves
#   the 1.x tools. Refused there, each in one line naming `war upgrade`, exit
#   2, writing nothing: `war take`, `log`, `drop`, and `new` or `ls` with a
#   2.0-only flag.
# - The converse: in a 2.0 repository a 1.x verb (`war create`) is no command.

echo "== format 2.0 leaves a 1.x repository untouched (#517) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L403
R="$L403/v1"
mkdir -p "$R"
echo a >"$R/a.txt"
f2_git "$R" init -q -b main && f2_git "$R" add -A && f2_git "$R" commit -qm seed
f2 "$R" "" init --done-test true
L403_INIT_RC=$F2_RC
f2_git "$R" add -A && f2_git "$R" commit -qm init
f2 "$R" "" create "Fix the broken thing"
L403_CREATE=$F2_OUT; L403_CREATE_RC=$F2_RC
L403_T=$(grep -oE '^[tw]-[0-9a-z]+' <<<"$L403_CREATE" | head -1)
f2 "$R" "" start "$L403_T"; L403_START_RC=$F2_RC
f2 "$R" "" done "$L403_T"
L403_DONE=$F2_OUT; L403_DONE_RC=$F2_RC
f2 "$R" "" ls; L403_LS=$F2_OUT; L403_LS_RC=$F2_RC
if [[ $L403_INIT_RC == 0 && $L403_CREATE_RC == 0 && -n $L403_T && $L403_START_RC == 0 && $L403_DONE_RC == 0 \
    && "$L403_DONE" == *"$L403_T is done"* && $L403_LS_RC == 0 && "$L403_LS" == *"$L403_T"* && ! -e "$R/work" ]] \
    && ! grep -q 'format = 2' "$R/openwarrant.toml"; then
    f2_ok "1.x create, start, done, ls behave" "$L403_T: created, started, done; ls lists it; no work/ directory"
else
    f2_fail "1.x create, start, done, ls behave" "init $L403_INIT_RC; create $L403_CREATE_RC '$L403_CREATE'; start $L403_START_RC; done $L403_DONE_RC '$L403_DONE'; ls $L403_LS_RC"
fi

f2 "$R" "" --help
L403_HELP=$(awk '$0 == "Commands:" {f=1; next} /^[^ ]/ || /^$/ {f=0} f && /^  [a-z]/ {print $1}' <<<"$F2_OUT" | grep -vx help | tr '\n' ' ' | sed 's/ $//')
f2 "$R" "" admin mcp --describe
L403_MCP=$(awk '$0 == "tools:" {f=1; next} /^[^ ]/ {f=0} f && /^  war_/ {print $1}' <<<"$F2_OUT" | tr '\n' ' ' | sed 's/ $//')
if [[ "$L403_HELP" == "init create start done status check" \
    && "$L403_MCP" == "war_check war_context war_create war_done war_note war_start war_status" ]]; then
    f2_ok "1.x help and MCP tools unchanged" "help: $L403_HELP; mcp: 7 1.x tools, no war_take"
else
    f2_fail "1.x help and MCP tools unchanged" "help '$L403_HELP'; mcp '$L403_MCP'"
fi

L403_BAD=0; L403_SEEN=""
L403_BEFORE=$(f2_git "$R" status --porcelain; f2_git "$R" for-each-ref | wc -l)
for args in "take $L403_T" "log" "drop $L403_T why" "new Another --owns lib/x" "new Another --done true" "ls --graph"; do
    # shellcheck disable=SC2086
    f2 "$R" "" $args
    verb=${args%% *}
    if [[ $F2_RC == 2 && $(wc -l <"$F2_RAW") == 1 && "$F2_OUT" == "format.v1: \`war $verb\` here is a Format 2.0 verb"*"war upgrade"* ]]; then
        L403_SEEN+="$verb "
    else
        L403_BAD=$((L403_BAD + 1)); L403_SEEN+="[$args: exit $F2_RC '$F2_OUT'] "
    fi
done
L403_AFTER=$(f2_git "$R" status --porcelain; f2_git "$R" for-each-ref | wc -l)
if [[ $L403_BAD == 0 && "$L403_BEFORE" == "$L403_AFTER" ]]; then
    f2_ok "2.0 verbs refuse in 1.x" "${L403_SEEN% }: one line each, exit 2, naming war upgrade; nothing written"
else
    f2_fail "2.0 verbs refuse in 1.x" "$L403_BAD bad: $L403_SEEN; tree changed: $([[ "$L403_BEFORE" == "$L403_AFTER" ]] && echo no || echo yes)"
fi

R2="$L403/v2"
mkdir -p "$R2"
f2_repo "$R2"
f2 "$R2" "" create "A 1.x verb"
L403_V2=$F2_OUT; L403_V2_RC=$F2_RC
f2 "$R2" "" ls; L403_V2LS_RC=$F2_RC
if [[ $L403_V2_RC == 2 && "$L403_V2" == *"unrecognized subcommand 'create'"* && $L403_V2LS_RC == 0 ]]; then
    f2_ok "a 1.x verb is no command in 2.0" "war create: unrecognized, exit 2; war ls answers"
else
    f2_fail "a 1.x verb is no command in 2.0" "create exit $L403_V2_RC '$L403_V2'; ls exit $L403_V2LS_RC"
fi
