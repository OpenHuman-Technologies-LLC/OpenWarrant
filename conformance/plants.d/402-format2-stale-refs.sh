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
for i in $(seq -w 1 12); do printf 'See `gone/f%s.rs`.\n' "$i"; done >"$R/docs/many.md"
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
