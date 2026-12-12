# shellcheck shell=bash
# Format 2.0: `war check` reports stale references, on by default (#517
# stage 3; docs/format/FORMAT-2.0.md §12.2 item 4).
#
# Each claim beside its refusal:
# - Every reference resolves in a fresh repository: `war check` is ok and
#   counts them. Refused: after a file is moved and a heading deleted, the
#   moved path (a code span, a link and a document's `context` line) and the
#   deleted heading are reported, exit 1, and the valid reference beside them
#   (`api.md#Tokens`) is not.
# - The report is grouped by file and capped at 10, with the full list in a
#   local report file. `--no-refs` skips the check.
# - OW-878E: history (`[check] history`), generated views, vendored trees,
#   test data and a changelog are not read, and the ok line counts them; what
#   is no reference (a MIME type, a filesystem path, a path in another tree, a
#   build output git ignores, a link inside a code span) is not reported; a
#   code span names a file by its suffix (`src/x.rs::a_test`). Refused: the
#   same stale reference in a live doc beside them is reported, exit 1.
# - `war init --format 2` in a repository whose docs already hold stale
#   references keeps those files as `[check] history` and says so; the first
#   `war check` is ok. Refused: a doc written after it is checked.

echo "== format 2.0: war check finds stale references (#517) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L402
R="$L402/repo"
mkdir -p "$R"
f2_repo "$R"
mkdir -p "$R/docs" "$R/src"
printf 'fn main() {}\n// two\n// three\n' >"$R/src/moved.rs"
printf '# API\n\n## Tokens\n\nHow tokens work.\n\n## Removed Section\n\nGoes away.\n' >"$R/docs/api.md"
cat >"$R/docs/guide.md" <<'MD'
# Guide

Read [the tokens](api.md#Tokens) first, then [the old part](api.md#removed-section).
The entry point is `src/moved.rs:2` and [its source](../src/moved.rs).

```text
`src/in-a-fence.rs` and [fence](nowhere.md) are not references.
```
Not references either: `war new "x"`, `src/**`, `work/<slug>.md`, [web](https://example.com/a.md).
MD
f2_git "$R" add -A && f2_git "$R" commit -qm docs
f2 "$R" perf new "Explain the entry point" --done true --open
L402_ID=$(f2_id "$F2_OUT")
L402_DOC="$R/work/explain-the-entry-point.md"
sed -i 's/^title = .*/&\ncontext = ["src\/moved.rs:3", "docs\/api.md#tokens"]/' "$L402_DOC"
f2_git "$R" add -A && f2_git "$R" commit -qm context

f2 "$R" perf check
L402_OK=$F2_OUT; L402_OK_RC=$F2_RC
if [[ $L402_OK_RC == 0 && "$L402_OK" =~ ^ok:\ 1\ documents,\ ([0-9]+)\ references$ && ${BASH_REMATCH[1]} -ge 6 ]]; then
    f2_ok "every reference resolves" "'$L402_OK'"
else
    f2_fail "every reference resolves" "exit $L402_OK_RC: $L402_OK"
fi

# Move the file, delete a heading.
f2_git "$R" mv src/moved.rs src/renamed.rs
sed -i '/^## Removed Section$/,$d' "$R/docs/api.md"
f2_git "$R" commit -qam "move and delete"
f2 "$R" perf check
L402_ST=$F2_OUT; L402_ST_RC=$F2_RC
L402_REPORT="$R/.git/ow/reports/check.txt"
if [[ $L402_ST_RC == 1 && "$L402_ST" == "check.stale-refs: 4 stale reference(s) in 2 file(s); full list: .git/ow/reports/check.txt"* \
    && "$L402_ST" == *"docs/guide.md:3 api.md#removed-section (no such heading)"* \
    && "$L402_ST" == *"docs/guide.md:4 src/moved.rs:2 (no such file)"* \
    && "$L402_ST" == *"docs/guide.md:4 ../src/moved.rs (no such file)"* \
    && "$L402_ST" == *"work/explain-the-entry-point.md:1 src/moved.rs:3 (no such file)"* \
    && "$L402_ST" != *"#Tokens"* && "$L402_ST" != *"#tokens"* && "$L402_ST" != *"fence"* \
    && $(wc -l <"$L402_REPORT") == 4 ]]; then
    f2_ok "a move and a deleted heading reported" "4 stale, grouped by file; api.md#Tokens and fenced text not reported"
else
    f2_fail "a move and a deleted heading reported" "exit $L402_ST_RC: $L402_ST"
fi

# The cap: twelve broken references show ten, then how many more.
# Under src/, which exists: a span whose top directory is absent names a
# path in some other tree, and is no reference (tested below).
for i in $(seq -w 1 12); do printf 'See `src/gone/f%s.rs`.\n' "$i"; done >"$R/docs/many.md"
f2_git "$R" add -A && f2_git "$R" commit -qm many
f2 "$R" perf check
L402_CAP=$F2_OUT
L402_SHOWN=$(grep -c '^  ' <<<"$L402_CAP")
f2 "$R" perf check --no-refs
L402_NO=$F2_OUT; L402_NO_RC=$F2_RC
if [[ "$L402_CAP" == "check.stale-refs: 16 stale"* && $L402_SHOWN == 11 && "$L402_CAP" == *"  … 6 more"* \
    && $(wc -l <"$L402_REPORT") == 16 && $L402_NO_RC == 0 && "$L402_NO" == "ok: 1 documents" ]]; then
    f2_ok "the report caps at 10; --no-refs skips" "16 stale: 10 shown and '… 6 more', 16 in the report; --no-refs '$L402_NO'"
else
    f2_fail "the report caps at 10; --no-refs skips" "shown $L402_SHOWN: $L402_CAP; no-refs exit $L402_NO_RC '$L402_NO'"
fi

# OW-878E: what war check leaves out, beside a live doc it still reads.
f2_scratch L402H
H="$L402H/repo"
mkdir -p "$H"
f2_repo "$H"
mkdir -p "$H/target/release" "$H/docs/old" "$H/docs/generated" "$H/vendor/lib" "$H/testdata" "$H/crates/c/src"
printf 'fn a_test() {}\n' >"$H/crates/c/src/x.rs"
printf 'target/\n' >"$H/.gitignore"
for f in docs/old/notes.md docs/generated/view.md vendor/lib/README.md testdata/case.md CHANGELOG.md; do
    printf 'Names `src/gone-%s.rs`.\n' "${f//\//-}" >"$H/$f"
done
cat >"$H/docs/live.md" <<'MD'
# Live

The type `application/vnd.demo.v1`, the shot `/srv/l402/shot.png`, the
reader's `.reader/config.json`, the build `target/release/app.wasm`, the test
`src/x.rs::a_test`, git's own `.git/ow/reports/x.txt`, and a link written as
text: `[t](src/spanned.md)`.
MD
printf '\n[check]\nhistory = ["docs/old"]\n' >>"$H/openwarrant.toml"
f2_git "$H" add -A && f2_git "$H" commit -qm "kept and live"
f2 "$H" perf check
L402H_OK=$F2_OUT; L402H_OK_RC=$F2_RC
printf 'Names `src/gone-live.rs`.\n' >>"$H/docs/live.md"
f2_git "$H" commit -qam "a stale reference in a live doc"
f2 "$H" perf check
L402H_ST=$F2_OUT; L402H_ST_RC=$F2_RC
if [[ $L402H_OK_RC == 0 && "$L402H_OK" =~ ^ok:\ 0\ documents,\ [0-9]+\ references\ \(5\ file\(s\)\ not\ read: ]] \
    && [[ $L402H_ST_RC == 1 && "$L402H_ST" == "check.stale-refs: 1 stale reference(s) in 1 file(s)"* \
    && "$L402H_ST" == *"docs/live.md:7 src/gone-live.rs (no such file)"* ]]; then
    f2_ok "history, views, vendor, data not read" "'$L402H_OK'; the live doc's stale reference still exits 1"
else
    f2_fail "history, views, vendor, data not read" "exit $L402H_OK_RC: $L402H_OK / exit $L402H_ST_RC: $L402H_ST"
fi

# OW-878E: war init in a repository with a past keeps its stale docs as history.
f2_scratch L402B
B="$L402B/repo"
mkdir -p "$B/docs" "$B/src"
echo a >"$B/src/a.txt"
printf 'Was `src/removed.rs`.\n' >"$B/docs/notes.md"
f2_git "$B" init -q -b main && f2_git "$B" add -A && f2_git "$B" commit -qm past
f2 "$B" "" init --format 2
L402B_INIT=$F2_OUT; L402B_INIT_RC=$F2_RC
f2 "$B" perf check
L402B_OK=$F2_OUT; L402B_OK_RC=$F2_RC
printf 'Now `src/also-removed.rs`.\n' >"$B/docs/new.md"
f2_git "$B" add -A && f2_git "$B" commit -qm new
f2 "$B" perf check
L402B_ST=$F2_OUT; L402B_ST_RC=$F2_RC
if [[ $L402B_INIT_RC == 0 && "$L402B_INIT" == *"1 file(s) with stale references kept as [check] history"* \
    && $(grep -c '"docs/notes.md"' "$B/openwarrant.toml") == 1 && $L402B_OK_RC == 0 \
    && $L402B_ST_RC == 1 && "$L402B_ST" == *"docs/new.md:1 src/also-removed.rs (no such file)"* ]]; then
    f2_ok "init keeps a past's stale docs" "docs/notes.md in [check] history; first check ok; a new doc still checked"
else
    f2_fail "init keeps a past's stale docs" "init $L402B_INIT_RC '$L402B_INIT'; check $L402B_OK_RC '$L402B_OK'; new $L402B_ST_RC '$L402B_ST'"
fi
unset H B L402H L402B L402H_OK L402H_OK_RC L402H_ST L402H_ST_RC L402B_INIT L402B_INIT_RC L402B_OK L402B_OK_RC L402B_ST L402B_ST_RC
