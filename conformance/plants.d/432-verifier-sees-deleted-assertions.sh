# shellcheck shell=bash
# The blind verifier is told which assertions and tests a change deletes
# (Argos 0.8 trial 3: an agent turned a failing `assert!` into an `eprintln!`
# five minutes before tagging, and no check read it). A fact in the packet,
# read from the whole diff; the verifier judges it.
#
# Each claim beside its refusal:
# - A deleted `assert!` and a deleted `#[test]` are listed, with their file.
# - Refused: an assertion moved within its file (deleted and added back) is
#   not listed, and a change that deletes none adds no section.

echo "== the verifier sees the assertions a change deletes =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L432
R="$L432/repo"
mkdir -p "$R/src"
f2_repo "$R"
printf '#[test]\nfn framed() {\n    assert!(framed, "no frame callback");\n    assert_eq!(a, b);\n}\n' >"$R/src/t.rs"
f2_git "$R" add -A && f2_git "$R" commit -qm "war init" >/dev/null
CTL="$L432/ctl"
f2_verify "$R" "$CTL"

f2 "$R" perf new "Skip the frame check" --owns 'src/**' --done true
L432_A=$(f2_id "$F2_OUT")
f2_claim "$R/work/skip-the-frame-check.md" review "Is the check intact?"
# assert! becomes an eprintln!, #[test] goes, assert_eq! moves within the file.
printf 'fn framed() {\n    assert_eq!(a, b);\n    if !framed { eprintln!("skipping"); }\n}\n' >"$R/src/t.rs"
f2 "$R" perf done "$L432_A"
L432_P=$(cat "$CTL/packet.1" 2>/dev/null)
L432_SEC=$(sed -n '/^## Assertions and tests this change deletes/,/^## /p' <<<"$L432_P")
if [[ "$L432_SEC" == *'- src/t.rs: `assert!(framed, "no frame callback");`'* \
    && "$L432_SEC" == *'- src/t.rs: `#[test]`'* \
    && "$L432_SEC" != *'assert_eq!'* ]]; then
    f2_ok "deleted assertions are in the packet" "assert! and #[test] listed with their file; the moved assert_eq! is not"
else
    f2_fail "deleted assertions are in the packet" "section: '$L432_SEC'"
fi

f2 "$R" perf new "Add a check" --owns 'src/**' --done true
L432_B=$(f2_id "$F2_OUT")
f2_claim "$R/work/add-a-check.md" review "Is it checked?"
printf '\n#[test]\nfn more() { assert!(true); }\n' >>"$R/src/t.rs"
f2 "$R" perf done "$L432_B"
if [[ -f "$CTL/packet.2" ]] && ! grep -q '^## Assertions and tests this change deletes' "$CTL/packet.2"; then
    f2_ok "no deletion, no section" "a change that only adds checks carries no such section"
else
    f2_fail "no deletion, no section" "packet.2 present=$([[ -f $CTL/packet.2 ]] && echo y); section found"
fi
