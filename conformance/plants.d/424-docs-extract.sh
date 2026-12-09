# shellcheck shell=bash
# The docs module's extractors and symbol references (#519; FORMAT-2.0 §12.2
# items 3 and 4).
#
# Each claim beside its refusal:
# - Rust and Python targets, an item and a file each, fill their blocks with
#   the declaration and its doc comment. Refused: once the item is removed,
#   the block fails the check and keeps its text.
# - Without the toolchain, ts, go and python blocks are UNKNOWN (exit 2), it
#   is named, and no byte of the file changes.
# - `war check` reports `krate::item` and `pkg.func` code spans that are gone,
#   in a repository with [docs]. Not reported: the ones that resolve,
#   look-alikes in prose, and any of them without [docs].

echo "== war docs extracts from the code (#519) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L424
R="$L424/repo"
mkdir -p "$R"
f2_repo "$R"
mkdir -p "$R/docs" "$R/pkg"
printf '[package]\nname = "my-lib"\nversion = "0.1.0"\nedition = "2021"\n' >"$R/Cargo.toml"
cat >"$R/src/lib.rs" <<'RS'
mod inner;
pub use inner::Token;
/// Adds two. It wraps.
pub fn add(a: u8, b: u8) -> u8 {
    a.wrapping_add(b)
}
fn private() {}
RS
printf '/// A token.\npub struct Token {\n    pub text: String,\n    secret: u8,\n}\n' >"$R/src/inner.rs"
printf '' >"$R/pkg/__init__.py"
printf 'def go(a: int, b=2) -> str:\n    """Go there."""\n    return str(a)\n\n\nclass Box:\n    def open(self):\n        pass\n\n\ndef _hidden():\n    pass\n' >"$R/pkg/mod.py"
l424_block() { printf '<!-- ow:gen extract="%s" -->\n<!-- /ow:gen -->\n' "$1"; }
for t in rust:my_lib::add rust:my_lib::Token rust:src/lib.rs python:pkg.mod.go python:pkg/mod.py; do l424_block "$t"; done >"$R/docs/api.md"
f2_git "$R" add -A && f2_git "$R" commit -qm code
f2 "$R" "" docs; L424_DO=$F2_OUT; L424_DO_RC=$F2_RC
cat >"$L424/want" <<'MD'
<!-- ow:gen extract="rust:my_lib::add" -->
```rust
pub fn add(a: u8, b: u8) -> u8
```

Adds two. It wraps.
<!-- /ow:gen -->
<!-- ow:gen extract="rust:my_lib::Token" -->
```rust
pub struct Token {
    pub text: String,
    /* private */,
}
```

A token.
<!-- /ow:gen -->
<!-- ow:gen extract="rust:src/lib.rs" -->
- `use inner::Token`
- `fn add`: Adds two.
<!-- /ow:gen -->
<!-- ow:gen extract="python:pkg.mod.go" -->
```python
def go(a: int, b=2) -> str
```

Go there.
<!-- /ow:gen -->
<!-- ow:gen extract="python:pkg/mod.py" -->
- `def go(a: int, b=2) -> str`: Go there.
- `class Box`
<!-- /ow:gen -->
MD
if [[ $L424_DO_RC == 0 ]] && cmp -s "$L424/want" "$R/docs/api.md"; then
    f2_ok "rust and python targets fill" "'$L424_DO'"
else
    f2_fail "rust and python targets fill" "$L424_DO_RC '$L424_DO': $(diff "$L424/want" "$R/docs/api.md" | head -8)"
fi
f2_git "$R" commit -qam fresh
sed -i 's/pub fn add/fn add/' "$R/src/lib.rs"
sed -i 's/def go(/def went(/' "$R/pkg/mod.py"
L424_SUM=$(sha256sum <"$R/docs/api.md")
f2 "$R" "" docs --check; L424_G=$F2_OUT; L424_G_RC=$F2_RC
if [[ $L424_G_RC == 1 && "$L424_G" == *'docs/api.md:1 extract="rust:my_lib::add": no public my_lib::add'* \
    && "$L424_G" == *$'extract="python:pkg.mod.go": nonzero exit\n    no go in pkg/mod.py'* && "$L424_G" != *Token* \
    && $(sha256sum <"$R/docs/api.md") == "$L424_SUM" ]]; then
    f2_ok "a removed symbol fails" "my_lib::add and pkg.mod.go; Token, still there, is not named"
else
    f2_fail "a removed symbol fails" "$L424_G_RC '$L424_G'"
fi
f2_git "$R" checkout -q -- .

# A PATH with git and sh only.
mkdir -p "$L424/bin"
for t in git sh bash env cat; do ln -s "$(command -v $t)" "$L424/bin/$t"; done
echo 'export const a = 1;' >"$R/src/a.ts"
for t in ts:src/a.ts go:./src python:pkg.mod.go; do printf '<!-- ow:gen extract="%s" -->\nkeep\n<!-- /ow:gen -->\n' "$t"; done >"$R/docs/other.md"
f2_git "$R" add -A
L424_SUM=$(sha256sum <"$R/docs/other.md")
f2run "$R" "" env PATH="$L424/bin" "$F2_WAR" docs; L424_U=$F2_OUT; L424_U_RC=$F2_RC
f2run "$R" "" env PATH="$L424/bin" "$F2_WAR" docs --check; L424_UC_RC=$F2_RC
if [[ $L424_U_RC == 2 && $L424_UC_RC == 2 && "$L424_U" == *"docs/other.md:1 UNKNOWN: "*"ts: no node on PATH"* && "$L424_U" == *"docs/other.md:4 UNKNOWN: "*"go: no go on PATH"* \
    && "$L424_U" == *"docs/other.md:7 UNKNOWN: "*"python: no python3 on PATH"* && $(sha256sum <"$R/docs/other.md") == "$L424_SUM" ]]; then
    f2_ok "a missing toolchain is UNKNOWN" "node, go, python3 named; exit 2; other.md unchanged"
else
    f2_fail "a missing toolchain is UNKNOWN" "$L424_U_RC/$L424_UC_RC '$L424_U'"
fi
f2_git "$R" rm -qf docs/other.md

# Symbol references.
cat >"$R/docs/refs.md" <<'MD'
`my_lib::add`, `my_lib::Token::text`, `pkg.mod.go`, `pkg.mod.Box.open()` are there.
`my_lib::gone` and `pkg.mod.lost()` are not.
Prose: `std::fs::read`, `other::gone`, `os.path.gone`, `pkg.py`, `my_lib::{a, b}`, `x.y`, my_lib::bare.
MD
f2_git "$R" add -A
f2 "$R" "" check; L424_OFF=$F2_OUT; L424_OFF_RC=$F2_RC
printf '\n[docs]\n' >>"$R/openwarrant.toml"
f2 "$R" "" check; L424_ON=$F2_OUT; L424_ON_RC=$F2_RC
if [[ $L424_OFF_RC == 0 && $L424_ON_RC == 1 && "$L424_ON" == "check.stale-refs: 2 stale reference(s) in 1 file(s); "* \
    && "$L424_ON" == *"docs/refs.md:2 my_lib::gone (no such symbol)"* && "$L424_ON" == *"docs/refs.md:2 pkg.mod.lost() (no such symbol)"* ]]; then
    f2_ok "stale symbols, with [docs] only" "off: '$L424_OFF'; on: 2, look-alikes not"
else
    f2_fail "stale symbols, with [docs] only" "off $L424_OFF_RC '$L424_OFF'; on $L424_ON_RC '$L424_ON'"
fi
