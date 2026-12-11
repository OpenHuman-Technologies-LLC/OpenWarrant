# shellcheck shell=bash
# Per-module line budgets for the 2.0 core (replaces the flat 3,000-line target).
#
# conformance/budgets/core-lines.toml gives every .rs file under
# crates/openwarrant-doc/src/ and crates/openwarrant-docs/src/ a `budget`, and
# some a `target`. A file's count is every line before the first column-0
# `#[cfg(test)]`, less blank lines and `//` lines (doc comments included).
#
# Each claim beside its refusal:
# - Every module is within its budget, every .rs module has an entry, and
#   every entry has its module. One line gives the total against the sum of
#   budgets, and the modules above their `target` (reported, never enforced).
#   Refused: 60 counted lines added to one module fail the check, which names
#   that module, its count and its budget.
# - Refused: a new .rs module with no entry fails, and names the module.
# - Refused: lines after `#[cfg(test)]`, and comment lines, do not count:
#   200 of each added to a module near its budget change nothing.

echo "== core line budgets: per module, counted (#517) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L428
L428_TABLE="conformance/budgets/core-lines.toml"
L428_DIRS=(crates/openwarrant-doc/src crates/openwarrant-docs/src)

# l428_count FILE: the counted lines of one file.
l428_count() {
    awk '/^#\[cfg\(test\)\]/ { exit } /^[[:space:]]*$/ { next } /^[[:space:]]*\/\// { next } { n++ } END { print n + 0 }' "$1"
}

# l428_check ROOT: check ROOT's modules against ROOT's table. One line per
# problem ("OVER", "NO ENTRY", "NO MODULE"), then the "TOTAL" line, then a
# "TARGET" line for each module above its target. Returns 1 on any problem.
l428_check() {
    local root=$1 f d rel n b t total=0 sum=0 mods=0 bad=0 key line
    local -A budget=() target=() seen=()
    while IFS=$'\t' read -r key b t; do
        budget[$key]=$b
        target[$key]=$t
    done < <(awk '
        /^\["/ { if (k != "") print k "\t" b "\t" t; k = $0; sub(/^\["/, "", k); sub(/"\].*$/, "", k); b = ""; t = ""; next }
        /^budget[[:space:]]*=/ { b = $0; sub(/^[^=]*=[[:space:]]*/, "", b); sub(/[[:space:]#].*$/, "", b) }
        /^target[[:space:]]*=/ { t = $0; sub(/^[^=]*=[[:space:]]*/, "", t); sub(/[[:space:]#].*$/, "", t) }
        END { if (k != "") print k "\t" b "\t" t }
    ' "$root/$L428_TABLE")
    local over=()
    for d in "${L428_DIRS[@]}"; do
        while IFS= read -r f; do
            rel=${f#"$root"/}
            n=$(l428_count "$f")
            total=$((total + n)); mods=$((mods + 1)); seen[$rel]=1
            if [[ -z ${budget[$rel]:-} ]]; then
                echo "NO ENTRY $rel: $n counted lines, not in $L428_TABLE"; bad=1; continue
            fi
            if (( n > budget[$rel] )); then
                echo "OVER $rel: $n counted lines, budget ${budget[$rel]}"; bad=1
            fi
            if [[ -n ${target[$rel]:-} ]] && (( n > target[$rel] )); then
                over+=("$rel $n>${target[$rel]}")
            fi
        done < <(LC_ALL=C find "$root/$d" -name '*.rs' -type f | LC_ALL=C sort)
    done
    for key in "${!budget[@]}"; do
        sum=$((sum + budget[$key]))
        [[ -n ${seen[$key]:-} ]] || { echo "NO MODULE $key: entry in $L428_TABLE, no such file"; bad=1; }
    done
    echo "TOTAL $total of $sum budgeted lines, $mods modules"
    for line in "${over[@]}"; do echo "TARGET $line"; done
    return $bad
}

# l428_scratch NAME: a scratch tree with the table and the source of both
# crates, as the repo has them. Sets L428_S.
l428_scratch() {
    L428_S="$L428/$1"
    mkdir -p "$L428_S/conformance/budgets"
    /usr/bin/cp "$REPO_ROOT/$L428_TABLE" "$L428_S/$L428_TABLE"
    local d
    for d in "${L428_DIRS[@]}"; do
        mkdir -p "$L428_S/$d"
        /usr/bin/cp -r "$REPO_ROOT/$d/." "$L428_S/$d/"
    done
}

# l428_rep N TEXT: TEXT on N lines.
l428_rep() { local i; for ((i = 0; i < $1; i++)); do printf '%s\n' "$2"; done; }

# --- the repo is within its budgets --------------------------------------
L428_OUT=$(l428_check "$REPO_ROOT") && L428_RC=0 || L428_RC=$?
L428_TOTAL=$(grep '^TOTAL ' <<<"$L428_OUT")
L428_TGT=$(grep '^TARGET ' <<<"$L428_OUT" | sed 's/^TARGET //' | paste -sd, - | sed 's/,/, /g')
if [[ $L428_RC == 0 && -n $L428_TOTAL ]]; then
    f2_ok "every module within its budget" "${L428_TOTAL#TOTAL }; above target: ${L428_TGT:-none}"
else
    f2_fail "every module within its budget" "rc $L428_RC: $L428_OUT"
fi

# --- refusal 1: 60 counted lines past a budget fail, naming the module -----
l428_scratch r1
L428_M=crates/openwarrant-doc/src/id.rs
L428_BEFORE=$(l428_count "$L428_S/$L428_M")
{ l428_rep 60 'const PLANTED: u32 = 1;'; cat "$L428_S/$L428_M"; } >"$L428_S/m.new"
/usr/bin/mv "$L428_S/m.new" "$L428_S/$L428_M"
L428_OUT=$(l428_check "$L428_S") && L428_RC=0 || L428_RC=$?
L428_WANT="OVER $L428_M: $((L428_BEFORE + 60)) counted lines, budget 100"
if [[ $L428_RC != 0 && $(grep -c '^OVER ' <<<"$L428_OUT") == 1 && $(grep -c '^NO ' <<<"$L428_OUT") == 0 ]] \
    && grep -qxF "$L428_WANT" <<<"$L428_OUT"; then
    f2_ok "60 counted lines over budget fail" "names only $L428_M: $((L428_BEFORE + 60)) counted, budget 100"
else
    f2_fail "60 counted lines over budget fail" "rc $L428_RC, wanted '$L428_WANT': $L428_OUT"
fi

# --- refusal 2: a module with no entry fails, naming it --------------------
l428_scratch r2
L428_NEW=crates/openwarrant-docs/src/planted.rs
printf 'pub fn planted() {}\n' >"$L428_S/$L428_NEW"
printf 'not rust\n' >"$L428_S/crates/openwarrant-docs/src/notes.txt"
L428_OUT=$(l428_check "$L428_S") && L428_RC=0 || L428_RC=$?
if [[ $L428_RC != 0 && $(grep -c '^NO ENTRY ' <<<"$L428_OUT") == 1 && $(grep -c '^OVER ' <<<"$L428_OUT") == 0 ]] \
    && grep -q "^NO ENTRY $L428_NEW: 1 counted" <<<"$L428_OUT"; then
    f2_ok "a module with no entry fails" "names $L428_NEW; the .txt beside it is ignored"
else
    f2_fail "a module with no entry fails" "rc $L428_RC: $L428_OUT"
fi

# --- refusal 3: test lines and comment lines do not count ------------------
l428_scratch r3
L428_M=crates/openwarrant-doc/src/verbs.rs
L428_BEFORE=$(l428_count "$L428_S/$L428_M")
{
    l428_rep 100 '// a comment line'
    l428_rep 50 '/// a doc comment line'
    l428_rep 50 '        //! an indented comment line'
    cat "$L428_S/$L428_M"
    printf '\n#[cfg(test)]\nmod planted_tests {\n'
    l428_rep 200 '    fn planted_test_line() {}'
    printf '}\n'
} >"$L428_S/m.new"
/usr/bin/mv "$L428_S/m.new" "$L428_S/$L428_M"
L428_AFTER=$(l428_count "$L428_S/$L428_M")
L428_OUT=$(l428_check "$L428_S") && L428_RC=0 || L428_RC=$?
if [[ $L428_RC == 0 && $L428_AFTER == "$L428_BEFORE" ]]; then
    f2_ok "test and comment lines do not count" "$L428_M stays at $L428_AFTER with 200 test lines and 200 comment lines added"
else
    f2_fail "test and comment lines do not count" "rc $L428_RC, count $L428_BEFORE -> $L428_AFTER: $L428_OUT"
fi

