# shellcheck shell=bash
# The docs module runs commands from markdown only when asked (#519), and
# its views stay in their directory (FORMAT-2.0 §12.2 item 1).
#
# Each claim beside its refusal:
# - No verb but `war docs` runs a block's or an example's command: after
#   check, ls, log, take and `done`, a planted `run=` has written nothing.
#   Refused otherwise: `war docs --check` does run it, so it was live.
# - Inside a blind verifier, and inside a block's own command, `war docs`
#   refuses.
# - `war docs --views DIR` writes three files into DIR and changes nothing
#   else, not even through a link left there. Refused: a directory holding
#   tracked files.
# - Nothing the module prints says how to work.

echo "== war docs runs commands only when asked (#519) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L425
R="$L425/repo"
mkdir -p "$R"
f2_repo "$R"
mkdir -p "$R/docs"
printf '\n[docs]\n' >>"$R/openwarrant.toml"
printf '<!-- ow:gen run="echo x >>%s/ran; echo x" -->\nold\n<!-- /ow:gen -->\n\n```sh ow:example\necho x >>%s/ran\n```\n```\n```\n' "$L425" "$L425" >"$R/docs/live.md"
f2_git "$R" add -A && f2_git "$R" commit -qm live
f2 "$R" perf new "Build the thing" --done true --open; L425_A=$(f2_id "$F2_OUT")
f2 "$R" perf new "Use the <b>thing</b> | now" --done true --open --after "$L425_A"; L425_B=$(f2_id "$F2_OUT")
f2_git "$R" add -A && f2_git "$R" commit -qm work >/dev/null
f2 "$R" perf check; L425_RCS=$F2_RC
f2 "$R" perf check --no-refs; f2 "$R" perf ls --graph; f2 "$R" perf log
f2 "$R" perf take "$L425_A"; L425_RCS+=$F2_RC
f2 "$R" perf done "$L425_A"; L425_RCS+=$F2_RC
L425_N0=$(cat "$L425/ran" 2>/dev/null | wc -l)
f2run "$R" "" env OPENWARRANT_VERIFIER=1 "$F2_WAR" docs --check; L425_V=$F2_OUT; L425_V_RC=$F2_RC
L425_N1=$(cat "$L425/ran" 2>/dev/null | wc -l)
f2 "$R" "" docs --check
L425_N2=$(cat "$L425/ran" 2>/dev/null | wc -l)
if [[ $L425_RCS == 000 && $L425_N0 == 0 && $L425_N2 == 2 ]]; then
    f2_ok "only war docs runs a block's command" "check, ls, log, take, done: 0 runs; war docs --check: 2"
else
    f2_fail "only war docs runs a block's command" "exits $L425_RCS; runs $L425_N0, then $L425_N2"
fi
printf '<!-- ow:gen run="%s docs --check" -->\n<!-- /ow:gen -->\n' "$F2_WAR" >"$R/docs/nest.md"
f2_git "$R" add docs/nest.md
f2 "$R" "" docs --check; L425_NEST=$F2_OUT
f2_git "$R" rm -qf docs/nest.md
if [[ $L425_V_RC == 1 && "$L425_V" == "docs.nested: "* && $L425_N1 == 0 && "$L425_NEST" == *"docs.nested: "* ]]; then
    f2_ok "refused in a verifier and in itself" "'$L425_V'"
else
    f2_fail "refused in a verifier and in itself" "$L425_V_RC '$L425_V' runs $L425_N1; nested '$L425_NEST'"
fi

# The views.
L425_T=$(f2_treehash "$R"); L425_G=$(f2_git "$R" for-each-ref | sha256sum)
mkdir -p "$L425/site" && echo precious >"$L425/precious" && ln -s "$L425/precious" "$L425/site/board.md"
find "$L425" -path "$R" -prune -o -type f -print | grep -v '/site/' | LC_ALL=C sort >"$L425.before"
f2 "$R" "" docs --views "$L425/site"; L425_W=$F2_OUT; L425_W_RC=$F2_RC
find "$L425" -path "$R" -prune -o -type f -print | grep -v '/site/' | LC_ALL=C sort >"$L425.after"
f2 "$R" "" docs --views docs; L425_D=$F2_OUT; L425_D_RC=$F2_RC
if [[ $L425_W_RC == 0 && $(ls "$L425/site" | tr '\n' ' ') == "board.md changelog.md graph.md " && $(cat "$L425/precious") == precious \
    && $(f2_treehash "$R") == "$L425_T" && $(f2_git "$R" for-each-ref | sha256sum) == "$L425_G" ]] && cmp -s "$L425.before" "$L425.after" \
    && [[ $L425_D_RC == 1 && "$L425_D" == "docs.views: docs holds tracked files"* ]]; then
    f2_ok "views stay in their directory" "three files; tree, refs and a linked file unchanged; docs/ refused"
else
    f2_fail "views stay in their directory" "$L425_W_RC '$L425_W'; $(ls "$L425/site"); $L425_D_RC '$L425_D'; $(cat "$L425/precious")"
fi
/usr/bin/rm -f "$L425.before" "$L425.after"
if grep -qF "| $L425_B | open | Use the &lt;b>thing&lt;/b> \\| now | $L425_A |" "$L425/site/board.md" \
    && grep -qF "$L425_A --> $L425_B" "$L425/site/graph.md" && grep -qF -- "- $L425_A: Build the thing" "$L425/site/changelog.md" \
    && ! grep -q "$L425_A |.*Build" "$L425/site/board.md" && ! grep -q "$L425_B" "$L425/site/changelog.md"; then
    f2_ok "the views show the record" "board: $L425_B open; graph: its edge; changelog: $L425_A, not $L425_B"
else
    f2_fail "the views show the record" "$(cat "$L425/site/"*.md)"
fi
f2 "$R" "" docs --help
printf '%s\n' "$F2_OUT" "$L425_V" "$L425_NEST" "$L425_W" "$L425_D" >"$L425/said"
{ cat "$L425/said"; echo "First run war docs, and ask for a signature."; } >"$L425/said.planted"
l425_how() { grep -oiE '\b(first|then|next,|always|remember|make sure|be sure|please|do not|don.t|before you|try again|run it again)\b|sign|authorize|\brole' "$1" | sort -u | tr '\n' ' '; }
if [[ -z $(l425_how "$L425/said") && -n $(l425_how "$L425/said.planted") ]]; then
    f2_ok "nothing it prints says how to work" "help and replies: none; a planted line found"
else
    f2_fail "nothing it prints says how to work" "$(l425_how "$L425/said")"
fi
