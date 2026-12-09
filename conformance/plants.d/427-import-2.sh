# shellcheck shell=bash
# Format 2.0 importers (#523): Beads, OpenSpec and Spec Kit work as documents.
#
# Each claim beside its refusal:
# - `[[import]]` in openwarrant.toml reads a source in place: its open work
#   shows in `war ls` (a closed issue, an archived change, an epic with
#   nothing to do do not). Refused: an `[[import]]` of an unknown kind, and
#   one with no path, name their rule and `war ls` shows nothing.
# - `take` and `done` on an imported item write OpenWarrant's own refs/ow
#   record and leave every foreign file byte-identical, and the work tree
#   clean. Refused: an item nobody took has no record.
# - A Beads `blocks` becomes `after`: the blocked item cannot be taken until
#   its blocker is done, then it can. A `blocks` on a closed issue blocks nothing.
# - A task that says run `cmd` is a `cmd` claim, any other task an `agent`
#   claim: `done` runs the one and, here, hands the other to a fake verifier.
# - `war upgrade --from <kind> --dry-run` writes nothing; without it, the
#   open work becomes work/*.md in one commit, once (a second run says so),
#   and the foreign files are untouched. Refused: no source for the kind.
# - Every 1.x refusal carried over names its rule and writes nothing, over
#   convert-once and read in place: a custom status, an unmapped type, label
#   or dependency, an unknown field with a value, a dangling `blocks`, a
#   malformed task list, a folder that is neither format, an unknown kind.

echo "== Format 2.0 importers: Beads, OpenSpec, Spec Kit (#523) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L427
FIX="$REPO_ROOT/conformance/fixtures/interop"
R="$L427/repo"
mkdir -p "$R"
f2_repo "$R"
mkdir -p "$R/pm"
/usr/bin/cp -r "$FIX/beads" "$FIX/openspec" "$FIX/speckit" "$R/pm/"
# Two more open issues: a command to run, and one that waits on it. And one
# that waits on a closed issue, which blocks nothing.
python3 - "$R/pm/beads/issues.jsonl" <<'PY'
import json, sys
def issue(id, title, deps=()):
    return {"_type": "issue", "id": id, "title": title, "status": "open", "priority": 2,
            "issue_type": "task", "created_at": "2026-09-05T08:00:00Z", "created_by": "dan",
            "dependencies": [{"issue_id": id, "depends_on_id": d, "type": "blocks"} for d in deps]}
with open(sys.argv[1], "a") as f:
    for i in (issue("bd-r1r1", "Smoke check: run `true`"),
              issue("bd-b10c", "Second step after the smoke check", ["bd-r1r1"]),
              issue("bd-fr33", "Follow-up to a closed issue", ["bd-c3d4"])):
        f.write(json.dumps(i) + "\n")
PY
cat >>"$R/openwarrant.toml" <<'TOML'

[[import]]
kind = "beads"
path = "pm/beads/issues.jsonl"

[[import]]
kind = "openspec"
path = "pm/openspec"

[[import]]
kind = "speckit"
path = "pm/speckit"
TOML
f2_git "$R" add -A && f2_git "$R" commit -qm "pm sources, imports" >/dev/null
f2_verify "$R" "$L427/ctl"
pm_sum() { (cd "$1" && find pm -type f -print0 | LC_ALL=C sort -z | xargs -0 sha256sum); }
refs_of() { f2_git "$1" for-each-ref --format='%(refname)' refs/ow/ | LC_ALL=C sort; }
PM0=$(pm_sum "$R")

# ── 1. read in place: the open work is listed, the rest is not ─────────────
f2 "$R" s1 ls
LS="$F2_OUT"
SHOWN=0
for t in "Login crashes on an empty password" "Smoke check" "Second step after" "Follow-up to a closed" \
         "Reset email template" "add 2fa" "audit log" "Photo Albums"; do
    grep -qi "$t" <<<"$LS" && SHOWN=$((SHOWN + 1))
done
HIDDEN=0
for t in "Reset endpoint" "Password reset" "add-login"; do
    grep -qi "$t" <<<"$LS" || HIDDEN=$((HIDDEN + 1))
done
if [[ $F2_RC == 0 && $SHOWN == 8 && $HIDDEN == 3 ]]; then
    f2_ok "imports read in place" "Beads, OpenSpec and Spec Kit items in war ls; the closed issue, the epic and the archived change are not"
else
    f2_fail "imports read in place" "rc $F2_RC shown $SHOWN/8 hidden $HIDDEN/3: $(head -c 700 <<<"$LS")"
fi

# ── 2. take and done: refs/ow written, foreign files untouched ─────────────
idof() { f2_id "$(grep -i "$1" <<<"$LS" | head -1)"; }
SMOKE=$(idof "open: Smoke check"); BLOCKED=$(idof "Second step after"); FREE=$(idof "Follow-up to a closed")
BEFORE_REFS=$(refs_of "$R")
f2 "$R" s1 take "$BLOCKED"
T_BLOCKED_RC=$F2_RC; T_BLOCKED=$F2_OUT
REFS_BLOCKED=$(refs_of "$R")
f2 "$R" s1 take "$SMOKE"
T_RC=$F2_RC; T_OUT=$F2_OUT
TAKEN_REFS=$(refs_of "$R")
f2 "$R" s1 done "$SMOKE"
D_RC=$F2_RC; D_OUT=$F2_OUT
AFTER_REFS=$(refs_of "$R")
ARCHIVED=$(f2_git "$R" log refs/ow/archive --format=%B)
PM1=$(pm_sum "$R")
STATUS=$(f2_git "$R" status --porcelain)
if [[ -n "$SMOKE" && "$T_RC" == 0 && "$D_RC" == 0 && "$D_OUT" == *"done"* && "$PM0" == "$PM1" && -z "$STATUS" ]] \
    && [[ -z "$BEFORE_REFS" && "$TAKEN_REFS" == *"refs/ow/$SMOKE"* && "$AFTER_REFS" == *"refs/ow/archive"* ]] \
    && [[ "$ARCHIVED" == *"$SMOKE"* ]]; then
    f2_ok "take and done leave the source alone" "$SMOKE taken (refs/ow/$SMOKE) and done (archived): $(wc -l <<<"$PM0") foreign files byte-identical, tree clean"
else
    f2_fail "take and done leave the source alone" "ids '$SMOKE' take $T_RC '$T_OUT' done $D_RC '$D_OUT' sums same: $([[ "$PM0" == "$PM1" ]] && echo y || echo n) status '$STATUS' refs '$AFTER_REFS'"
fi
# Refused: an item nobody took has no record.
if [[ "$TAKEN_REFS" != *"refs/ow/$FREE"* && "$TAKEN_REFS" != *"refs/ow/$BLOCKED"* && "$(wc -l <<<"$TAKEN_REFS")" == 1 ]]; then
    f2_ok "an untouched item has no record" "refs/ow names only what was taken"
else
    f2_fail "an untouched item has no record" "$AFTER_REFS"
fi

# ── 3. after: a blocker holds its dependent until it is done ───────────────
# Order: the dependent was taken first, above, while its blocker was open.
if [[ "$T_BLOCKED_RC" != 0 && "$T_BLOCKED" == *"take.blocked"* && "$REFS_BLOCKED" == "$BEFORE_REFS" ]]; then
    f2_ok "an open blocker blocks take" "$BLOCKED: take.blocked, no record written"
else
    f2_fail "an open blocker blocks take" "rc $T_BLOCKED_RC: $T_BLOCKED; refs '$REFS_BLOCKED'"
fi
f2 "$R" s1 take "$BLOCKED"
TB_RC=$F2_RC
f2 "$R" s1 take "$FREE"
TF_RC=$F2_RC
if [[ "$TB_RC" == 0 && "$TF_RC" == 0 ]]; then
    f2_ok "done unblocks; a closed blocker never blocked" "$BLOCKED taken once $SMOKE was done; $FREE (blocks on a closed issue) taken at once"
else
    f2_fail "done unblocks; a closed blocker never blocked" "take after done $TB_RC, take of $FREE $TF_RC: $F2_OUT"
fi

# ── 4. claims: an agent claim goes to the verifier, a cmd runs ─────────────
f2 "$R" s1 done "$BLOCKED"
if [[ $F2_RC == 0 && -s "$L427/ctl/calls" ]]; then
    f2_ok "an agent claim is judged, not run" "$BLOCKED closed through the verifier ($(cat "$L427/ctl/calls") call)"
else
    f2_fail "an agent claim is judged, not run" "rc $F2_RC calls '$(cat "$L427/ctl/calls" 2>/dev/null)': $F2_OUT"
fi
PM2=$(pm_sum "$R")
[[ "$PM0" == "$PM2" ]] || f2_fail "source untouched to the end" "a foreign file changed"

# ── 5. convert once ────────────────────────────────────────────────────────
f2_scratch L427B
C="$L427B/repo"; mkdir -p "$C"
f2_repo "$C"
mkdir -p "$C/pm" && /usr/bin/cp -r "$FIX/beads" "$FIX/openspec" "$FIX/speckit" "$C/pm/"
f2_git "$C" add -A && f2_git "$C" commit -qm "pm sources" >/dev/null
CM0=$(pm_sum "$C"); TREE0=$(f2_treehash "$C"); HEAD0=$(f2_git "$C" rev-parse HEAD)
f2 "$C" "" upgrade --from beads --path pm/beads/issues.jsonl --dry-run
DRY_RC=$F2_RC; DRY_OUT=$F2_OUT
TREE1=$(f2_treehash "$C")
f2 "$C" "" upgrade --from beads --path pm/beads/issues.jsonl
RC1=$F2_RC; OUT1=$F2_OUT
f2 "$C" "" upgrade --from openspec --path pm/openspec
RC2=$F2_RC
f2 "$C" "" upgrade --from speckit --path pm/speckit
RC3=$F2_RC
N=$(find "$C/work" -name '*.md' 2>/dev/null | wc -l)
f2 "$C" "" upgrade --from beads --path pm/beads/issues.jsonl
AGAIN_RC=$F2_RC; AGAIN=$F2_OUT
f2 "$C" "" check --no-refs
CHK_RC=$F2_RC; CHK=$F2_OUT
f2 "$C" s1 ls
CLS="$F2_OUT"
if [[ $DRY_RC == 0 && "$DRY_OUT" == *"write work/"* && "$DRY_OUT" == *"dry run"* && "$TREE0" == "$TREE1" ]] \
    && [[ $RC1 == 0 && $RC2 == 0 && $RC3 == 0 && $N == 5 && "$CM0" == "$(pm_sum "$C")" ]] \
    && [[ $CHK_RC == 0 && "$CLS" == *"Photo Albums"* && "$CLS" == *"Login crashes"* ]]; then
    f2_ok "convert once writes documents" "dry run wrote nothing; then $N work/*.md in 3 commits, war check ok, war ls lists them, sources untouched"
else
    f2_fail "convert once writes documents" "dry $DRY_RC same-tree $([[ "$TREE0" == "$TREE1" ]] && echo y || echo n) '$DRY_OUT'; rc $RC1/$RC2/$RC3 files $N check $CHK_RC '$CHK'"
fi
if [[ $AGAIN_RC == 0 && "$AGAIN" == *"already here"* && "$AGAIN" == *"nothing to convert"* ]]; then
    f2_ok "convert is once" "a second run keeps every document it wrote and writes nothing"
else
    f2_fail "convert is once" "rc $AGAIN_RC: $AGAIN"
fi
f2 "$C" "" upgrade --from beads
NS_RC=$F2_RC; NS=$F2_OUT
if [[ $NS_RC != 0 && "$NS" == *"import.no-source"* ]]; then
    f2_ok "no source, no conversion" "--from beads with no [[import]] and no --path: import.no-source"
else
    f2_fail "no source, no conversion" "rc $NS_RC: $NS"
fi

# ── 6. refusals, each by rule, each writing nothing ────────────────────────
f2_scratch L427C
Z="$L427C/repo"; mkdir -p "$Z"
f2_repo "$Z"
f2_git "$Z" add -A && f2_git "$Z" commit -qm base >/dev/null 2>&1
BAD=""
# refuse RULE KIND EDIT: a bad copy of KIND's fixture, converted by `war
# upgrade --from`: refused by RULE (exit 2), the tree and refs unchanged.
refuse() {
    local rule=$1 kind=$2 edit=$3 d="$L427C/bad" before after
    /usr/bin/rm -rf "$d"; mkdir -p "$d"
    /usr/bin/cp -r "$FIX/$kind" "$d/"
    case $edit in
    py:*) python3 - "$d/beads/issues.jsonl" "${edit#py:}" <<'PY'
import json, sys
l = [json.loads(x) for x in open(sys.argv[1]) if x.strip()]
exec(sys.argv[2])
open(sys.argv[1], "w").write("".join(json.dumps(i) + "\n" for i in l))
PY
        ;;
    append:*) local f=${edit#append:}
        printf '%s\n' "${f#*:}" >>"$d/$kind/${f%%:*}" ;;
    esac
    local src="$d/$kind"; [[ $kind == beads ]] && src="$d/beads/issues.jsonl"
    before="$(f2_treehash "$Z")/$(refs_of "$Z")"
    f2 "$Z" "" upgrade --from "$kind" --path "$src"
    after="$(f2_treehash "$Z")/$(refs_of "$Z")"
    if [[ $F2_RC != 2 || "$before" != "$after" || "$F2_OUT" != *"$rule"* ]]; then
        BAD="$BAD [$rule: rc $F2_RC wrote $([[ "$before" == "$after" ]] && echo nothing || echo something): $(head -c 160 <<<"$F2_OUT")]"
    fi
}
refuse beads.status-unmapped beads 'py:l[3]["status"] = "review"'
refuse beads.type-unmapped beads 'py:l[3]["issue_type"] = "spike"'
refuse beads.label-unmapped beads 'py:l[3]["labels"] = ["Frontend"]'
refuse beads.dependency-unmapped beads 'py:l[3]["dependencies"] = [{"issue_id": "bd-g7h8", "depends_on_id": "bd-a1b2", "type": "related"}]'
refuse beads.field-unmapped beads 'py:l[3]["await_type"] = "gh:pr"'
refuse import.target-unknown beads 'py:l[3]["dependencies"] = [{"issue_id": "bd-g7h8", "depends_on_id": "bd-zzzz", "type": "blocks"}]'
refuse openspec.tasks-malformed openspec 'append:changes/add-2fa/tasks.md:- [y] 3.1 A bad box'
refuse speckit.tasks-malformed speckit 'append:specs/001-photo-albums/tasks.md:- [ ] Untracked task with no id'
# A folder that is neither format, each way round.
mkdir -p "$L427C/empty"
for pair in "openspec:$L427C/empty:openspec.missing" "speckit:$L427C/empty:speckit.missing" \
            "openspec:$FIX/beads:openspec.missing" "speckit:$FIX/beads:speckit.missing"; do
    IFS=: read -r kind dir rule <<<"$pair"
    before="$(f2_treehash "$Z")/$(refs_of "$Z")"
    f2 "$Z" "" upgrade --from "$kind" --path "$dir"
    after="$(f2_treehash "$Z")/$(refs_of "$Z")"
    if [[ $F2_RC != 2 || "$before" != "$after" || "$F2_OUT" != *"$rule"* ]]; then
        BAD="$BAD [$rule on $dir: rc $F2_RC: $(head -c 160 <<<"$F2_OUT")]"
    fi
done
f2 "$Z" "" upgrade --from jira --path "$FIX/beads/issues.jsonl"
if [[ $F2_RC != 2 || "$F2_OUT" != *"import.kind-unknown"* ]]; then BAD="$BAD [kind jira: rc $F2_RC: $(head -c 160 <<<"$F2_OUT")]"; fi
if [[ -z "$BAD" ]]; then
    f2_ok "convert refusals write nothing" "custom status, type, label, dependency, unknown field, dangling blocks, malformed task lists, a folder of neither format, unknown kind: each by rule, tree and refs unchanged"
else
    f2_fail "convert refusals write nothing" "$BAD"
fi

# The same refusals read in place: `war ls` names the rule, lists nothing.
BAD=""
inplace() {
    local rule=$1 toml=$2 before after
    /usr/bin/cp "$Z/openwarrant.toml" "$L427C/good.toml"
    printf '\n%s\n' "$toml" >>"$Z/openwarrant.toml"
    before=$(refs_of "$Z")
    f2 "$Z" s1 ls
    after=$(refs_of "$Z")
    if [[ $F2_RC != 2 || "$F2_OUT" != *"$rule"* || "$F2_OUT" == *"Photo"* || "$before" != "$after" ]]; then
        BAD="$BAD [$rule: rc $F2_RC: $(head -c 160 <<<"$F2_OUT")]"
    fi
    f2 "$Z" s1 check
    if [[ $F2_RC != 2 || "$F2_OUT" != *"$rule"* ]]; then
        BAD="$BAD [check $rule: rc $F2_RC: $(head -c 160 <<<"$F2_OUT")]"
    fi
    /usr/bin/cp "$L427C/good.toml" "$Z/openwarrant.toml"
}
/usr/bin/rm -rf "$L427C/bad"; mkdir -p "$L427C/bad"; /usr/bin/cp -r "$FIX/speckit" "$FIX/beads" "$L427C/bad/"
printf -- '- [ ] Untracked task with no id\n' >>"$L427C/bad/speckit/specs/001-photo-albums/tasks.md"
sed -i '4s/"status":"open"/"status":"review"/' "$L427C/bad/beads/issues.jsonl"
inplace speckit.tasks-malformed "[[import]]
kind = \"speckit\"
path = \"$L427C/bad/speckit\""
inplace beads.status-unmapped "[[import]]
kind = \"beads\"
path = \"$L427C/bad/beads/issues.jsonl\""
inplace import.kind-unknown '[[import]]
kind = "jira"
path = "pm"'
inplace import.path-missing '[[import]]
kind = "beads"'
inplace openspec.missing "[[import]]
kind = \"openspec\"
path = \"$L427C/empty\""
if [[ -z "$BAD" ]]; then
    f2_ok "in-place refusals write nothing" "a custom status, a malformed task list, an unknown kind, no path, a folder of neither: war ls and war check name the rule, war ls lists nothing"
else
    f2_fail "in-place refusals write nothing" "$BAD"
fi
# A good config afterwards still reads (the refusals left no state).
f2 "$Z" s1 ls
[[ $F2_RC == 0 ]] && f2_ok "refusals leave no state" "war ls reads again once the source is right" \
    || f2_fail "refusals leave no state" "rc $F2_RC: $F2_OUT"
