# shellcheck shell=bash
# The Format 2.0 interop surface (#534): what another tool reads is specified,
# machine-readable and unable to change by accident.
#
# Each claim beside its refusal:
# - schemas/format/2/header.json accepts the header of every conformance case
#   the reader accepts, and refuses every header refusal it can express (each
#   also run through `war check`, so the table is the reader's, not ours).
#   The refusals it cannot express are named in the schema and shown being
#   admitted. Refused: a planted bad value, and a case the reader refuses.
# - Each 2.0 verb's real --json output, success and refusal, fits its schema
#   under schemas/format/2/report/. Refused: a planted wrong command, a missing
#   result, a failing exit with no diagnostic.
# - Every event in a real record fits Appendix A.
# - docs/format/INTEROP.md: every `sh interop` and `python interop` example
#   runs, and its path references resolve (`war check`). Refused: a moved path.
# - The surface is pinned under conformance/format-2/interop/snapshot/: the
#   header schema, the report schemas, the tool lists of `war mcp` and
#   `war mcp --all`, and the event grammar. It passes while no change is
#   purely more than an addition. Refused: a removed key, a removed MCP tool,
#   a removed parameter, a type change, a newly required field, a removed event
#   type; a planted addition passes. A break passes only with VERSION bumped in
#   the same change, and a snapshot rewritten alone does not clear itself.

echo "== format 2.0: the interop surface, pinned (#534) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
if ! python3 -c 'import jsonschema, referencing, tomllib' 2>/dev/null; then
    printf 'PLANT SETUP FAILED: python3 cannot import jsonschema, referencing and tomllib\n' >&2
    exit 9
fi
f2_scratch L422
L422_PY="$REPO_ROOT/conformance/format-2/interop/interop.py"
R="$L422/repo"
mkdir -p "$R"
f2_repo "$R"

# l422_run LABEL SUBCOMMAND ARGS...: interop.py, orphaned like every `war` here.
# Prints each FAIL line; sets L422_OK to the count of ok lines and L422_RAW.
l422_run() {
    local label=$1; shift
    f2run "$L422" plant timeout 300 python3 -I "$L422_PY" "$@"
    L422_RAW=$F2_RAW
    L422_OK=$(grep -c '^ok'$'\t' "$L422_RAW")
    L422_BAD=$(grep -c -v '^ok'$'\t' "$L422_RAW")
    if [[ $F2_RC == 0 && $L422_OK -gt 0 && $L422_BAD == 0 ]]; then
        return 0
    fi
    f2_fail "$label" "exit $F2_RC; $(grep -v '^ok'$'\t' "$L422_RAW" | head -5 | tr '\t\n' '  ' | cut -c1-600)"
    return 1
}

# l422_each: print every line of L422_RAW as its own result.
l422_each() {
    local k label detail
    while IFS=$'\t' read -r k label detail; do
        case $k in
            ok) f2_ok "$label" "$detail" ;;
            *) f2_fail "$label" "$detail" ;;
        esac
    done <"$L422_RAW"
}

# ── the header schema ─────────────────────────────────────────────────────
mkdir -p "$L422/h"
if l422_run "header.json" headers "$REPO_ROOT" "$F2_WAR" "$L422/h"; then
    f2_ok "header.json: accepted and refused" "$L422_OK checks: every conformance header the reader accepts validates; each expressible refusal is refused by the reader and the schema; the inexpressible ones are named and admitted"
fi

# ── the verbs' --json ─────────────────────────────────────────────────────
mkdir -p "$L422/rp"
if l422_run "report schemas" reports "$REPO_ROOT" "$F2_WAR" "$L422/rp"; then
    f2_ok "report schemas: real output fits" "$L422_OK checks over all 12 verbs, successes and refusals; planted changes refused"
fi
L422_REC="$L422/rp/reports"
if l422_run "event grammar" events "$REPO_ROOT" "$L422_REC"; then
    f2_ok "the record fits Appendix A" "$L422_OK events read with plain git"
fi

# ── the integrator page ───────────────────────────────────────────────────
mkdir -p "$L422/ex"
if l422_run "INTEROP.md examples" examples "$REPO_ROOT" "$F2_WAR" "$L422/ex"; then
    f2_ok "INTEROP.md: every example runs" "$L422_OK checks, in order, in a scratch 2.0 repository"
fi
S="$L422/refs"
mkdir -p "$S/docs/format" "$S/schemas/format/2/report"
f2_repo "$S"
cp "$REPO_ROOT/docs/format/INTEROP.md" "$REPO_ROOT/docs/format/FORMAT-2.0.md" "$S/docs/format/"
cp "$REPO_ROOT/schemas/format/2/header.json" "$S/schemas/format/2/"
cp "$REPO_ROOT"/schemas/format/2/report/*.json "$S/schemas/format/2/report/"
f2_git "$S" add -A && f2_git "$S" commit -qm page
f2 "$S" "" check
L422_REFS=$F2_OUT; L422_REFS_RC=$F2_RC
f2_git "$S" mv schemas/format/2/header.json schemas/format/2/header.moved.json
f2 "$S" "" check
L422_STALE=$F2_OUT; L422_STALE_RC=$F2_RC
if [[ $L422_REFS_RC == 0 && $L422_REFS =~ ok:.*\ ([0-9]+)\ references ]] && (( BASH_REMATCH[1] >= 8 )) \
    && [[ $L422_STALE_RC == 1 && $L422_STALE == *"docs/format/INTEROP.md"*"schemas/format/2/header.json"* ]]; then
    f2_ok "INTEROP.md: its paths resolve" "war check: '$L422_REFS'; a moved header.json is reported stale"
else
    f2_fail "INTEROP.md: its paths resolve" "exit $L422_REFS_RC '$L422_REFS'; moved: exit $L422_STALE_RC '$L422_STALE'"
fi

# ── the pinned surface ────────────────────────────────────────────────────
INTEROP_DIR="$REPO_ROOT/conformance/format-2/interop"
mkdir -p "$L422/live" "$L422/pl" "$L422/vr"
f2run "$R" plant timeout 120 python3 -I "$L422_PY" live "$REPO_ROOT" "$F2_WAR" "$R" "$L422/live"
if [[ $F2_RC != 0 || ! -s "$L422/live/mcp-all.json" ]]; then
    f2_fail "the live surface was read" "exit $F2_RC: $F2_OUT"
fi
f2run "$L422" plant timeout 60 python3 -I "$L422_PY" baseline "$INTEROP_DIR" "$L422/base"
L422_HOW=$F2_OUT
f2run "$L422" plant timeout 60 python3 -I "$L422_PY" compat "$L422/base" "$L422/live"
if [[ $F2_RC == 0 && $(cut -f1 <<<"$F2_OUT") == clean ]]; then
    f2_ok "the surface is not a breaking change" "$(find "$L422/base" -type f | wc -l) pinned files; baseline: $L422_HOW; VERSION $(cat "$INTEROP_DIR/VERSION")"
else
    f2_fail "the surface is not a breaking change" "VERSION $(cat "$INTEROP_DIR/VERSION"), baseline: $L422_HOW; bump VERSION and refresh the snapshot in this change, or keep the change to additions: $(head -8 <<<"$F2_OUT" | tr '\t\n' '  ' | cut -c1-700)"
fi
L422_MIN=$(find "$INTEROP_DIR/snapshot" -type f | wc -l)
if [[ $L422_MIN -ge 18 ]]; then
    f2_ok "the snapshot holds every surface" "$L422_MIN files: header, 14 report schemas, 2 tool lists, the event grammar"
else
    f2_fail "the snapshot holds every surface" "only $L422_MIN files"
fi

# The planted changes: each break refused, each addition passes. Every line
# is a result of its own, so the refusals show.
f2run "$L422" plant timeout 300 python3 -I "$L422_PY" planted "$L422/live" "$L422/base" "$L422/pl"
L422_RAW=$F2_RAW
[[ $F2_RC == 0 ]] || f2_fail "planted changes" "exit $F2_RC"
l422_each
# The VERSION rule, in a scratch git repository.
f2run "$L422" plant timeout 300 python3 -I "$L422_PY" versioning "$L422/live" "$INTEROP_DIR" "$L422/vr"
L422_RAW=$F2_RAW
[[ $F2_RC == 0 ]] || f2_fail "the VERSION rule" "exit $F2_RC"
l422_each
