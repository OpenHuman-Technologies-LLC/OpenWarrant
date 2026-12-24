# shellcheck shell=bash
# The docs module's marker blocks and examples (#519; FORMAT-2.0 §12.2 items
# 2, 5 and 6; docs/format/DOCS-MODULE.md).
#
# Each claim beside its refusal:
# - `war docs --check` names a stale block by path and line, exits 1 and
#   writes no file; `war docs` refreshes it, and the check passes.
# - Text outside the markers, CRLF lines and a fenced marker among it, is
#   byte-identical after a refresh.
# - An include follows its section. Refused: an include of an include, and
#   of a heading that is gone.
# - An example passes; refused when its output changes. A command that exits
#   nonzero fails with its last lines; one that runs too long is UNKNOWN
#   (exit 2).
# - A block with no end marker is refused, and its file is left as it is.

echo "== war docs keeps generated blocks true (#519) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L423
R="$L423/repo"
mkdir -p "$R"
f2_repo "$R"
mkdir -p "$R/docs"
echo one >"$R/src/word"
cat >"$R/docs/api.md" <<'MD'
# API

<!-- ow:gen run="cat src/word" -->
<!-- /ow:gen -->

Trailing spaces stay:   

```markdown
<!-- ow:gen run="touch fenced-ran" -->
```
<!-- ow:gen include="docs/parts.md#Tokens" -->
old
<!-- /ow:gen -->
The last line, no newline
MD
truncate -s -1 "$R/docs/api.md"
printf '# CRLF\r\n<!-- ow:gen run="echo a; echo b" -->\r\nold\r\n<!-- /ow:gen -->\r\nend\r\n' >"$R/docs/crlf.md"
printf '# Parts\n\n## Tokens\n\nA token is a word.\n\n## Other\n\nno\n' >"$R/docs/parts.md"
f2_git "$R" add -A && f2_git "$R" commit -qm docs

l423_out() { sed '/^<!-- ow:gen/,/^<!-- \/ow:gen/{/^<!--/!d}' "$1" | sha256sum; }
L423_A=$(l423_out "$R/docs/api.md"); L423_C=$(l423_out "$R/docs/crlf.md"); L423_T=$(f2_treehash "$R")
f2 "$R" "" docs --check; L423_CK=$F2_OUT; L423_CK_RC=$F2_RC
L423_SAME=no; [[ $(f2_treehash "$R") == "$L423_T" ]] && L423_SAME=yes
f2 "$R" "" docs; L423_DO=$F2_OUT; L423_DO_RC=$F2_RC
f2 "$R" "" docs --check; L423_OK=$F2_OUT
if [[ $L423_CK_RC == 1 && $L423_SAME == yes && "$L423_CK" == "docs.stale: 3 problem(s) in 2 file(s), of 3 blocks, 0 examples; full list: .git/ow/reports/docs.txt"* \
    && "$L423_CK" == *$'\n  docs/api.md:3 run="cat src/word": stale'* && "$L423_CK" == *$'\n  docs/api.md:11 include='* \
    && "$L423_CK" == *$'\n  docs/crlf.md:2 run='* && $L423_DO_RC == 0 \
    && "$L423_DO" == "refreshed 3 of 3 blocks: docs/api.md:3, docs/api.md:11, docs/crlf.md:2" && "$L423_OK" == "ok: 3 blocks, 0 examples" ]]; then
    f2_ok "drift is named, then refreshed" "exit 1, nothing written; '$L423_DO'; '$L423_OK'"
else
    f2_fail "drift is named, then refreshed" "check $L423_CK_RC same=$L423_SAME '$L423_CK'; docs $L423_DO_RC '$L423_DO'; '$L423_OK'"
fi
printf '# CRLF\r\n<!-- ow:gen run="echo a; echo b" -->\r\na\r\nb\r\n<!-- /ow:gen -->\r\nend\r\n' >"$L423/crlf"
sed 's/no newline/changed/' "$R/docs/api.md" >"$L423/planted.md"
if [[ $(l423_out "$R/docs/api.md") == "$L423_A" && $(l423_out "$R/docs/crlf.md") == "$L423_C" && $(l423_out "$L423/planted.md") != "$L423_A" ]] \
    && cmp -s "$L423/crlf" "$R/docs/crlf.md" && [[ ! -e "$R/fenced-ran" ]] && grep -qx one "$R/docs/api.md"; then
    f2_ok "text outside markers is untouched" "both files byte-identical outside; CRLF kept; a fenced marker is text; a planted edit seen"
else
    f2_fail "text outside markers is untouched" "$(head -c 400 "$R/docs/api.md")"
fi

# The include.
f2_git "$R" commit -qam fresh
sed -i 's/A token is a word./A token is a number./' "$R/docs/parts.md"
f2 "$R" "" docs --check; L423_I1=$F2_OUT
f2 "$R" "" docs; L423_GOT=$(grep -c 'A token is a number' "$R/docs/api.md")
printf '## Nest\n\n<!-- ow:gen include="docs/parts.md#Tokens" -->\n<!-- /ow:gen -->\n' >>"$R/docs/parts.md"
printf '<!-- ow:gen include="docs/parts.md#Nest" -->\nkeep\n<!-- /ow:gen -->\n<!-- ow:gen include="docs/parts.md#Gone" -->\nkeep\n<!-- /ow:gen -->\n' >"$R/docs/nest.md"
f2_git "$R" add -A
f2 "$R" "" docs; L423_N=$F2_OUT; L423_N_RC=$F2_RC
if [[ "$L423_I1" == *'docs/api.md:12 include="docs/parts.md#Tokens": stale' && $L423_GOT == 1 && $L423_N_RC == 1 \
    && "$L423_N" == *'docs/nest.md:1 include="docs/parts.md#Nest": its text holds a marker line'* \
    && "$L423_N" == *'docs/nest.md:4 include="docs/parts.md#Gone": no heading Gone in docs/parts.md'* && $(grep -cx keep "$R/docs/nest.md") == 2 ]]; then
    f2_ok "an include follows its section" "stale, then refreshed; an include of an include and a gone heading refused"
else
    f2_fail "an include follows its section" "'$L423_I1'; got $L423_GOT; $L423_N_RC '$L423_N'"
fi
f2_git "$R" rm -qf docs/nest.md

# Examples, failing and hung commands.
printf 'x\n```sh ow:example\ncat src/word\n```\n\n```text\none\n```\n' >"$R/docs/ex.md"
f2_git "$R" add -A
f2 "$R" "" docs; f2 "$R" "" docs --check; L423_E0=$F2_OUT
echo two >"$R/src/word"
L423_EX=$(sha256sum <"$R/docs/ex.md")
f2 "$R" "" docs; f2 "$R" "" docs --check; L423_E1=$F2_OUT; L423_E1_RC=$F2_RC
if [[ "$L423_E0" == "ok: "*" 1 examples" && $L423_E1_RC == 1 && "$L423_E1" == *$'docs/ex.md:2 example: output changed; it prints\n    two' \
    && $(sha256sum <"$R/docs/ex.md") == "$L423_EX" ]]; then
    f2_ok "a changed example fails" "'$L423_E0'; then output 'two' refused, the file untouched"
else
    f2_fail "a changed example fails" "'$L423_E0'; $L423_E1_RC '$L423_E1'"
fi
f2_git "$R" rm -qf docs/ex.md
printf '<!-- ow:gen run="echo partial; echo boom >&2; exit 3" -->\nkeep\n<!-- /ow:gen -->\n' >"$R/docs/bad.md"
f2_git "$R" add -A
f2 "$R" "" docs; L423_F=$F2_OUT; L423_F_RC=$F2_RC
printf '<!-- ow:gen run="sleep 5" -->\nkeep\n<!-- /ow:gen -->\n' >"$R/docs/bad.md"
printf '\n[docs]\ntimeout = "1s"\n' >>"$R/openwarrant.toml"
f2 "$R" "" docs; L423_H=$F2_OUT; L423_H_RC=$F2_RC
if [[ $L423_F_RC == 1 && "$L423_F" == *$'nonzero exit\n    partial\n    boom' && $L423_H_RC == 2 \
    && "$L423_H" == *'docs/bad.md:1 UNKNOWN: run="sleep 5": no exit status within 1s: its budget, [docs] timeout in openwarrant.toml' && $(grep -cx keep "$R/docs/bad.md") == 1 ]]; then
    f2_ok "a failed command fails, a hung one UNKNOWN" "exit 1 with its last lines; exit 2 after [docs] timeout; the block kept"
else
    f2_fail "a failed command fails, a hung one UNKNOWN" "$L423_F_RC '$L423_F'; $L423_H_RC '$L423_H'"
fi

printf '<!-- ow:gen run="touch no-end-ran" -->\nprecious\n' >"$R/docs/bad.md"
f2 "$R" "" docs; L423_M=$F2_OUT; L423_M_RC=$F2_RC
L423_KEPT=$(cat "$R/docs/bad.md")
printf '<!-- /ow:gen -->\n' >>"$R/docs/bad.md"
f2 "$R" "" docs; L423_M2_RC=$F2_RC
if [[ $L423_M_RC == 1 && "$L423_M" == *"docs/bad.md:1 refused: no end marker" && "$L423_KEPT" == *$'\nprecious' && $L423_M2_RC == 0 && -e "$R/no-end-ran" ]]; then
    f2_ok "a missing end marker is refused" "the file kept; with its end marker it refreshes"
else
    f2_fail "a missing end marker is refused" "$L423_M_RC '$L423_M'; kept '$L423_KEPT'; then $L423_M2_RC"
fi

# The cap.
for i in $(seq 1 12); do printf '<!-- ow:gen run="echo %s" -->\n<!-- /ow:gen -->\n' "$i"; done >"$R/docs/bad.md"
f2 "$R" "" docs --check
if [[ $(grep -c '^  docs/' <<<"$F2_OUT") == 10 && "$F2_OUT" == *"  … 2 more" && $(wc -l <"$R/.git/ow/reports/docs.txt") == 12 ]]; then
    f2_ok "the check names ten and reports all" "12 stale: 10 shown, 12 in the report"
else
    f2_fail "the check names ten and reports all" "$F2_OUT"
fi
