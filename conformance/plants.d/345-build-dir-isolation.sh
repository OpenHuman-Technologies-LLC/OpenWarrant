# shellcheck shell=bash
# One cargo build dir per checkout, dependencies shared (#474, OW-ADR-0037).
#
# Each claim beside its refusal:
# - The old setup, one `{common}/openwarrant/build` for every checkout: a
#   build in the main checkout after one in a worktree runs the worktree's
#   code (the planted failure), and doctor and the `env:` line warn.
#   Refused: with `/{worktree}` neither warns.
# - With `{common}/openwarrant/build/{worktree}`, each checkout runs its own
#   code in either build order, even with sources older than the other's
#   artifacts.
# - `war start --worktree` seeds the new dir from `war admin seed`'s: the
#   third-party crate is there and is not compiled again; the workspace
#   members are refused (absent) and compile in the worktree.
# - `war admin cleanup` lists and removes the build dir of a removed
#   worktree; the main checkout's is kept.
# - Both cargo layouts (old `deps/`, new `build/<package>/<hash>/`) are
#   counted; a layout the seed does not recognise carries nothing over
#   (the seed claim is then UNKNOWN; the isolation claims still hold).
# Without cargo, every claim is UNKNOWN.

echo "== build dirs: one per checkout, dependencies shared (#474) =="
unset OPENWARRANT_SESSION_ID KATANA_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID CLAUDE_CODE_SESSION_ID OPENCODE_SESSION_ID OPENCODE
BI_WAR="$REPO_ROOT/${WAR#./}"
bi_ok()   { printf 'ok    %-34s %s\n' "$1" "$2"; PASSED=$((PASSED + 1)); }
bi_fail() { printf 'FAIL  %-34s %s\n' "$1" "$2"; FAILED=$((FAILED + 1)); }
bi_unknown() { printf 'UNKNOWN %-32s %s\n' "$1" "$2"; }
BI_CLAIMS=("old setup mixes, and is warned of" "no warning per checkout" "each checkout runs its own code"
    "a worktree's dir is seeded" "cleanup drops a gone worktree's dir")

if ! command -v cargo >/dev/null 2>&1; then
    for c in "${BI_CLAIMS[@]}"; do bi_unknown "$c" "cargo is not installed; nothing built"; done
    return 0
fi

BI_T=$(mktemp -d) || { printf 'PLANT SETUP FAILED: mktemp\n' >&2; exit 9; }
SCRATCH_CORPORA+=("$BI_T")
BI_ENV=(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID -u CLAUDECODE -u OPENWARRANT_VERBOSE
    -u CARGO_BUILD_BUILD_DIR -u CARGO_TARGET_DIR -u CARGO_INCREMENTAL CARGO_TERM_COLOR=never OPENWARRANT_ACTOR=runner
    GIT_AUTHOR_NAME=plant GIT_AUTHOR_EMAIL=plant@invalid GIT_COMMITTER_NAME=plant
    GIT_COMMITTER_EMAIL=plant@invalid OPENWARRANT_NO_UPDATE_CHECK=1 OPENWARRANT_NO_PROJECTS=1)
bi_in()  { local d=$1; shift; (cd "$d" && "${BI_ENV[@]}" "$@" </dev/null 2>&1); }
bi_id() { sed -n 's/^\([a-z][a-z]*-[0-9a-f][0-9a-f]*\)  .*/\1/p' <<<"$1" | head -n 1; }
# The third-party crate: a vendored registry outside every checkout.
mkdir -p "$BI_T/vendor/dep/src"
printf '[package]\nname = "dep"\nversion = "0.1.0"\nedition = "2021"\n' > "$BI_T/vendor/dep/Cargo.toml"
echo 'pub fn d() -> u32 { 40 }' > "$BI_T/vendor/dep/src/lib.rs"
echo '{"files":{},"package":null}' > "$BI_T/vendor/dep/.cargo-checksum.json"
touch -d '2001-01-01' "$BI_T/vendor/dep/src/lib.rs" "$BI_T/vendor/dep/Cargo.toml"
# bi_repo DIR BUILD_DIR_VALUE: a two-member workspace (core, cli) under war.
bi_repo() {
    local r=$1
    mkdir -p "$r/core/src" "$r/cli/src" "$r/.cargo"
    printf '[workspace]\nmembers = ["core", "cli"]\nresolver = "2"\n' > "$r/Cargo.toml"
    printf '[package]\nname = "core"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\ndep = "0.1"\n' > "$r/core/Cargo.toml"
    printf '[package]\nname = "cli"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\ncore = { path = "../core" }\n' > "$r/cli/Cargo.toml"
    printf '[source.crates-io]\nreplace-with = "vendored"\n[source.vendored]\ndirectory = "%s"\n' "$BI_T/vendor" > "$r/.cargo/config.toml"
    echo 'pub fn base() -> u32 { dep::d() + 1 }' > "$r/core/src/lib.rs"
    echo 'fn main() { println!("{}", core::base()); }' > "$r/cli/src/main.rs"
    printf '/target\n' > "$r/.gitignore"
    bi_in "$r" git init -q -b main >/dev/null && bi_in "$r" "$BI_WAR" init --format 1 >/dev/null || return 1
    printf '\n[resources]\nseed = "cargo build --offline -q"\n[resources.env]\nCARGO_BUILD_BUILD_DIR = "%s"\n' "$2" >> "$r/openwarrant.toml"
    bi_in "$r" cargo generate-lockfile --offline >/dev/null || return 1
    BI_ITEM=$(bi_id "$(bi_in "$r" "$BI_WAR" create "work in a worktree")")
    bi_in "$r" git add -A >/dev/null && bi_in "$r" git commit -qm init >/dev/null && [[ -n "$BI_ITEM" ]]
}
# bi_branch W: the worktree's own code, sources dated before any artifact.
bi_branch() {
    echo 'pub fn base() -> u32 { dep::d() + 2 } pub fn only_b() -> u32 { 7 }' > "$1/core/src/lib.rs"
    echo 'fn main() { println!("{} {}", core::base(), core::only_b()); }' > "$1/cli/src/main.rs"
    touch -d '2001-01-01' "$1/core/src/lib.rs" "$1/cli/src/main.rs"
}
bi_build() { bi_in "$1" "$BI_WAR" evidence run build -- cargo build --offline; }
bi_run() { "$1/target/debug/cli" 2>&1; }

# ---- the old setup: one dir for every checkout -------------------------------
BI_OLD="$BI_T/old"
if ! bi_repo "$BI_OLD" "{common}/openwarrant/build"; then
    for c in "${BI_CLAIMS[@]}"; do bi_unknown "$c" "the cargo workspace could not be set up"; done
    return 0
fi
old_start=$(bi_in "$BI_OLD" "$BI_WAR" start --worktree "$BI_ITEM" --print)
BI_OW="$BI_OLD/.openwarrant/worktrees/$BI_ITEM"
bi_branch "$BI_OW"
bi_build "$BI_OW" >/dev/null; bi_build "$BI_OLD" >/dev/null
old_main=$(bi_run "$BI_OLD")
old_doc=$(bi_in "$BI_OLD" "$BI_WAR" admin doctor)
if [[ "$old_main" == "42 7" && "$old_doc" == *"resources.shared-build-dir"* \
    && "$old_start" == *"env: CARGO_BUILD_BUILD_DIR"*"warning: CARGO_BUILD_BUILD_DIR is one dir for 2 checkouts"* ]]; then
    bi_ok "old setup mixes, and is warned of" "main ran the worktree's code ($old_main); doctor and env: warn"
elif [[ "$old_main" == "41" && "$old_doc" == *"resources.shared-build-dir"* ]]; then
    bi_unknown "old setup mixes, and is warned of" "this cargo kept them apart (41); the warning stands"
else
    bi_fail "old setup mixes, and is warned of" "main '$old_main'; $(grep -c shared-build-dir <<<"$old_doc") doctor warning(s); start: $(grep '^env:' <<<"$old_start")"
fi

# ---- the fix: {worktree} ---------------------------------------------------
BI_NEW="$BI_T/new"
bi_repo "$BI_NEW" "{common}/openwarrant/build/{worktree}" || { printf 'PLANT SETUP FAILED: new repository\n' >&2; exit 9; }
BI_COMMON=$(realpath "$(bi_in "$BI_NEW" git rev-parse --path-format=absolute --git-common-dir)")
"${BI_ENV[@]}" "$BI_WAR" --root "$BI_NEW" admin seed >/dev/null 2>&1; seed_rc=$?
new_start=$(bi_in "$BI_NEW" "$BI_WAR" start --worktree "$BI_ITEM" --print)
BI_NW="$BI_NEW/.openwarrant/worktrees/$BI_ITEM"
BI_NWD=$(sed -n "s/^CARGO_BUILD_BUILD_DIR=//p" "$BI_NW/.openwarrant/env" 2>/dev/null)
# Old layout: debug/{deps,.fingerprint}/name-hash. New layout (cargo 1.100+, or
# -Z build-dir-new-layout): debug/build/<package>/<hash>/. Count both.
seeded_dep=$(ls -d "$BI_NWD"/debug/.fingerprint/dep-* "$BI_NWD"/debug/build/dep/* 2>/dev/null | wc -l)
seeded_member=$(ls -d "$BI_NWD"/debug/.fingerprint/core-* "$BI_NWD"/debug/deps/libcore-* "$BI_NWD"/debug/build/core/* 2>/dev/null | wc -l)
bi_branch "$BI_NW"
new_wbuild=$(bi_build "$BI_NW")
new_w=$(bi_run "$BI_NW")
touch -d '2001-01-01' "$BI_NEW/core/src/lib.rs" "$BI_NEW/cli/src/main.rs"
bi_build "$BI_NEW" >/dev/null; new_main=$(bi_run "$BI_NEW")
bi_build "$BI_NW" >/dev/null; new_w2=$(bi_run "$BI_NW")
new_doc=$(bi_in "$BI_NEW" "$BI_WAR" admin doctor)

if [[ "$new_doc" != *"resources.shared-build-dir"* && "$new_start" == *"env: CARGO_BUILD_BUILD_DIR (.openwarrant/env)"* \
    && "$new_start" != *"warning: CARGO_BUILD_BUILD_DIR"* ]]; then
    bi_ok "no warning per checkout" "doctor and env: are quiet with /{worktree}"
else
    bi_fail "no warning per checkout" "$(grep -c shared-build-dir <<<"$new_doc") doctor warning(s); start: $(grep '^env:' <<<"$new_start")"
fi
if [[ "$new_w" == "42 7" && "$new_main" == "41" && "$new_w2" == "42 7" && "$BI_NWD" == "$BI_COMMON/openwarrant/build/"* ]]; then
    bi_ok "each checkout runs its own code" "worktree '$new_w', main '$new_main', worktree again '$new_w2'"
else
    bi_fail "each checkout runs its own code" "worktree '$new_w' then '$new_w2', main '$new_main', dir '$BI_NWD'"
fi
if [[ $seed_rc -ne 0 || $seeded_member -ne 0 ]]; then
    bi_fail "a worktree's dir is seeded" "seed rc $seed_rc; member units carried over: $seeded_member; $(grep -E 'dependencies|seed' <<<"$new_start" | head -n 2)"
elif [[ "$new_start" == *"dependencies not seeded: unrecognised cargo build-dir layout"* && $seeded_dep -eq 0 ]]; then
    bi_unknown "a worktree's dir is seeded" "layout not recognised: nothing carried over (no member either); the claim is not tested"
elif [[ "$new_start" == *"dependencies taken from the seed"* && $seeded_dep -ge 1 \
    && "$new_wbuild" == *"Compiling core"* && "$new_wbuild" != *"Compiling dep"* ]]; then
    bi_ok "a worktree's dir is seeded" "dep linked, not compiled again; core and cli refused, compiled here"
else
    bi_fail "a worktree's dir is seeded" "dep $seeded_dep member $seeded_member; $(grep -E 'dependencies|seed' <<<"$new_start" | head -n 2); build: $(grep Compiling <<<"$new_wbuild" | tr '\n' ' ')"
fi

# ---- cleanup -----------------------------------------------------------------
BI_MAIN_DIR="$BI_COMMON/openwarrant/build/$(basename "$(realpath "$BI_NEW")")-"
bi_in "$BI_NEW" git worktree remove --force "$BI_NW" >/dev/null
dry=$(bi_in "$BI_NEW" "$BI_WAR" admin cleanup)
bi_in "$BI_NEW" "$BI_WAR" admin cleanup --apply >/dev/null
main_dirs=$(ls -d "$BI_MAIN_DIR"* 2>/dev/null | wc -l)
if [[ "$dry" == *"remove  build dir $BI_NWD"* && "$dry" != *"build dir $BI_MAIN_DIR"* && ! -e "$BI_NWD" && $main_dirs -eq 1 ]]; then
    bi_ok "cleanup drops a gone worktree's dir" "$(basename "$BI_NWD") removed; the main checkout's kept"
else
    bi_fail "cleanup drops a gone worktree's dir" "dry: $(grep 'build dir' <<<"$dry" | tr '\n' ' '); left: $(ls "$BI_COMMON/openwarrant/build" 2>&1 | tr '\n' ' ')"
fi
