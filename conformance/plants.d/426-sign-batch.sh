# shellcheck shell=bash
# `war sign`: one sitting, one confirmation, one signature (FORMAT-2.0 §9.2,
# §9.3). A throwaway key and the plant's own ssh-agent; the inherited agent
# socket is dropped before anything starts, so nothing reaches a real key.
#
# Each claim beside its refusal:
# - `war sign --list` shows everything waiting on the signer (two `[start]
#   sign`, one `[done] sign` whose work waits) and signs nothing. Refused:
#   without --yes and with no terminal, `war sign` signs nothing.
# - `war sign --yes` makes exactly one signed commit, the batch, listing all
#   three; each chain gets an unsigned `signed` event with the batch as a
#   parent. Before it, the start-signed documents are blocked and the
#   done-signed one waits; after it, they are open and it closes.
# - A signature covers bytes: editing a signed document afterwards turns its
#   start sign FAIL (covers-other) while the other stays open.
# - Refused: an agent holding no key listed in [signers] (also with --as),
#   no agent at all, and a batch signed by an unlisted key (FAIL, not PASS).

echo "== war sign: one batch per signer (§9.2) =="
source "$REPO_ROOT/conformance/format-2/lib.sh"
f2_scratch L426
R="$L426/repo"
mkdir -p "$R"
f2_repo "$R"
K="$L426/keys"
mkdir -p "$K"
for L426_K in owner stranger; do
    env -u SSH_AUTH_SOCK -u SSH_AGENT_PID ssh-keygen -q -t ed25519 -N '' -C "$L426_K" -f "$K/$L426_K" \
        || { printf 'PLANT SETUP FAILED: ssh-keygen\n' >&2; exit 9; }
done

# The plant's own agent, at a socket in its scratch dir. Fails closed: no
# agent of its own, no plant; it never falls back to an inherited socket.
L426_SOCK="$L426/agent.sock"
L426_APID=$(env -u SSH_AUTH_SOCK -u SSH_AGENT_PID ssh-agent -a "$L426_SOCK" -s 2>/dev/null \
    | sed -n 's/^SSH_AGENT_PID=\([0-9]*\);.*/\1/p')
if [[ -z "$L426_APID" || ! -S "$L426_SOCK" ]]; then
    printf 'PLANT SETUP FAILED: no throwaway ssh-agent\n' >&2; exit 9
fi
l426_add() { env -u SSH_AGENT_PID SSH_AUTH_SOCK="$L426_SOCK" ssh-add -q "$@" 2>/dev/null; }
# l426_sign ARGS...: war sign with the plant's agent and nothing else.
l426_sign() { f2run "$R" "" env SSH_AUTH_SOCK="$L426_SOCK" "$F2_WAR" sign "$@"; }
l426_refs() { f2_git "$R" for-each-ref --format='%(refname) %(objectname)' refs/ow/; }
# l426_signed: commits reachable from any ref that carry a signature.
l426_signed() {
    local n=0 c
    for c in $(f2_git "$R" rev-list --all); do
        local raw; raw=$(f2_git "$R" cat-file commit "$c"); raw=${raw%%$'\n\n'*}
        [[ $raw == *$'\n'"gpgsig "* ]] && { n=$((n + 1)); echo "$c" >"$L426/batch"; }
    done
    echo "$n"
}

printf '\n[signers]\nowner = ["%s"]\n' "$(cat "$K/owner.pub")" >>"$R/openwarrant.toml"
f2_git "$R" add -A && f2_git "$R" commit -qm "signers: owner" >/dev/null
# l426_new TITLE WHERE: an open document; WHERE start puts `[start] sign`,
# done adds `sign` to its [done].
l426_new() {
    f2 "$R" "" new "$1" --open --done true
    local id f; id=$(f2_id "$F2_OUT"); f=$(grep -l "\"$id\"" "$R"/work/*.md)
    if [[ $2 == start ]]; then
        awk '/^\[done\]$/{print "[start]"; print "sign = [\"owner\"]"; print ""} {print}' "$f" >"$f.tmp"
    else
        awk 'BEGIN{n=0} /^\+\+\+$/{n++; if(n==2) print "sign = [\"owner\"]"} {print}' "$f" >"$f.tmp"
    fi
    /usr/bin/mv -f "$f.tmp" "$f"
    f2_git "$R" add -A && f2_git "$R" commit -qm "$id: sign" >/dev/null
    printf '%s' "$id"
}
L426_A=$(l426_new "Alpha release notes" start)
L426_B=$(l426_new "Bravo schema change" start)
L426_C=$(l426_new "Charlie deploy" done)
f2 "$R" s1 take "$L426_C"; L426_TAKE=$F2_OUT
f2 "$R" s1 done "$L426_C"; L426_WAIT=$F2_OUT; L426_WAIT_RC=$F2_RC
f2 "$R" s1 ls; L426_LS0=$F2_OUT

# ── refused: no listed key in the agent, or no agent ───────────────────────
l426_add "$K/stranger"
L426_R0=$(l426_refs)
l426_sign --yes; L426_NOKEY=$F2_OUT; L426_NOKEY_RC=$F2_RC
l426_sign --yes --as owner; L426_NOKEY2=$F2_OUT; L426_NOKEY2_RC=$F2_RC
f2 "$R" "" sign --yes; L426_NOAG=$F2_OUT; L426_NOAG_RC=$F2_RC
if [[ $L426_NOKEY_RC == 1 && "$L426_NOKEY" == sign.no-key:* && $L426_NOKEY2_RC == 1 \
    && "$L426_NOKEY2" == sign.no-key:* && $L426_NOAG_RC == 1 && "$L426_NOAG" == sign.no-agent:* \
    && "$(l426_refs)" == "$L426_R0" && $(l426_signed) == 0 ]]; then
    f2_ok "an unlisted key or no agent signs nothing" "'$L426_NOKEY'; --as owner '$L426_NOKEY2'; '$L426_NOAG'"
else
    f2_fail "an unlisted key or no agent signs nothing" "$L426_NOKEY_RC '$L426_NOKEY'; $L426_NOKEY2_RC '$L426_NOKEY2'; $L426_NOAG_RC '$L426_NOAG'; signed $(l426_signed)"
fi

# ── --list shows the batch and signs nothing; no terminal, no --yes refused ─
l426_add "$K/owner"
l426_sign --list; L426_LIST=$F2_OUT; L426_LIST_RC=$F2_RC
l426_sign; L426_TTY=$F2_OUT; L426_TTY_RC=$F2_RC
L426_LINES=$(grep -cE "^  ($L426_A  start|$L426_B  start|$L426_C  done) " <<<"$L426_LIST")
if [[ $L426_LIST_RC == 0 && "$L426_LIST" == "3 waiting on owner:"* && $L426_LINES == 3 \
    && "$L426_LIST" == *"signed nothing (--list)" && $L426_TTY_RC == 1 && "$L426_TTY" == sign.not-a-terminal:* \
    && "$(l426_refs)" == "$L426_R0" && $(l426_signed) == 0 ]]; then
    f2_ok "--list shows all three, signs nothing" "${L426_LIST//$'\n'/ | }; no terminal: '$L426_TTY'"
else
    f2_fail "--list shows all three, signs nothing" "$L426_LIST_RC '$L426_LIST'; $L426_TTY_RC '$L426_TTY'; signed $(l426_signed)"
fi

# ── --yes: one signed commit; every condition PASS ─────────────────────────
l426_sign --yes; L426_YES=$F2_OUT; L426_YES_RC=$F2_RC
L426_N=$(l426_signed); L426_BATCH=$(cat "$L426/batch" 2>/dev/null)
L426_MSG=$(f2_git "$R" log -1 --format=%B "$L426_BATCH" 2>/dev/null)
L426_ITEMS=$(grep -c '^item: ' <<<"$L426_MSG")
L426_LINKED=0
for L426_I in "$L426_A" "$L426_B" "$L426_C"; do
    L426_HEAD=$(f2_git "$R" rev-parse "refs/ow/$L426_I")
    L426_EVMSG=$(f2_git "$R" log -1 --format=%B "$L426_HEAD")
    [[ $(f2_git "$R" rev-parse "$L426_HEAD^2" 2>/dev/null) == "$L426_BATCH" \
        && $'\n'"$L426_EVMSG"$'\n' == *$'\n'"batch: $L426_BATCH"$'\n'* ]] \
        && L426_LINKED=$((L426_LINKED + 1))
done
f2 "$R" s1 ls; L426_LS1=$F2_OUT
f2 "$R" s1 done "$L426_C"; L426_DONE=$F2_HEAD; L426_DONE_RC=$F2_RC
l426_sign --list; L426_AFTER=$F2_OUT
if [[ $L426_YES_RC == 0 && "$L426_YES" == "owner signed 3 in one batch "* && $L426_N == 1 && $L426_ITEMS == 3 \
    && "$L426_MSG" == "ow-batch: signed"$'\n'"by: owner"* && $L426_LINKED == 3 \
    && "$L426_LS0" == *"$L426_A blocked"* && "$L426_LS0" == *"$L426_B blocked"* \
    && $L426_WAIT_RC == 0 && "$L426_WAIT" == "$L426_C waiting on sign owner" \
    && "$L426_LS1" != *"$L426_A blocked"* && "$L426_LS1" != *"$L426_B blocked"* \
    && "$L426_LS1" == *"$L426_A"* && "$L426_LS1" == *"$L426_B"* \
    && $L426_DONE_RC == 0 && "$L426_DONE" == "$L426_C done" && "$L426_AFTER" == "nothing waits on owner" ]]; then
    f2_ok "one signed commit, three PASS" "'$L426_YES'; 1 signed commit, 3 items, 3 events take it as parent; before: blocked and '$L426_WAIT'; after: open and '$L426_DONE'"
else
    f2_fail "one signed commit, three PASS" "$L426_YES_RC '$L426_YES'; signed $L426_N items $L426_ITEMS linked $L426_LINKED; ls0 '$L426_LS0'; wait '$L426_WAIT'; ls1 '$L426_LS1'; done $L426_DONE_RC '$L426_DONE'; after '$L426_AFTER'; take '$L426_TAKE'"
fi

# ── a signature covers bytes ───────────────────────────────────────────────
L426_FA=$(grep -l "\"$L426_A\"" "$R"/work/*.md)
printf 'One more line.\n' >>"$L426_FA"
f2 "$R" s2 take "$L426_A"; L426_MOVED=$F2_OUT; L426_MOVED_RC=$F2_RC
f2 "$R" s3 take "$L426_B"; L426_STILL=$F2_OUT; L426_STILL_RC=$F2_RC
l426_sign --list; L426_AGAIN=$F2_OUT
if [[ $L426_MOVED_RC == 1 && "$L426_MOVED" == "take.start: $L426_A start.sign[0] FAIL: owner signed "*", not the current "* \
    && $L426_STILL_RC == 0 && "$L426_STILL" == "$L426_B taken"* \
    && "$L426_AGAIN" == "1 waiting on owner:"$'\n'"  $L426_A  start "* ]]; then
    f2_ok "an edit after signing is FAIL" "'$L426_MOVED'; the other: '${L426_STILL%%$'\n'*}'; it waits again"
else
    f2_fail "an edit after signing is FAIL" "$L426_MOVED_RC '$L426_MOVED'; $L426_STILL_RC '$L426_STILL'; list '$L426_AGAIN'"
fi

# ── refused: a batch signed by a key not in [signers] ──────────────────────
L426_D=$(l426_new "Delta forged" start)
L426_FD=$(grep -l "\"$L426_D\"" "$R"/work/*.md)
L426_DBLOB=$(f2_git "$R" hash-object -- "$L426_FD")
L426_EMPTY=$(f2_git "$R" mktree </dev/null)
L426_FORGED=$(printf 'ow-batch: signed\nby: owner\nat: 2026-12-09T00:00:00Z\nitem: %s | start | %s\n' "$L426_D" "$L426_DBLOB" \
    | f2_git "$R" -c gpg.format=ssh -c gpg.ssh.program=ssh-keygen -c user.signingkey="$K/stranger" commit-tree -S "$L426_EMPTY")
L426_DOLD=$(f2_git "$R" rev-parse "refs/ow/$L426_D")
L426_EV=$(printf 'ow-event: signed\nid: %s\nphase: start\ncovers: %s\nby: owner\nbatch: %s\n' "$L426_D" "$L426_DBLOB" "$L426_FORGED" \
    | f2_git "$R" commit-tree "$L426_EMPTY" -p "$L426_DOLD" -p "$L426_FORGED")
f2_git "$R" update-ref "refs/ow/$L426_D" "$L426_EV" "$L426_DOLD"
f2 "$R" s4 take "$L426_D"; L426_FORGE=$F2_OUT; L426_FORGE_RC=$F2_RC
if [[ -n "$L426_FORGED" && $L426_FORGE_RC == 1 \
    && "$L426_FORGE" == "take.start: $L426_D start.sign[0] FAIL: batch "*" is not signed by a listed key of owner" ]]; then
    f2_ok "a batch by an unlisted key is FAIL" "'$L426_FORGE'"
else
    f2_fail "a batch by an unlisted key is FAIL" "forged '$L426_FORGED'; $L426_FORGE_RC '$L426_FORGE'"
fi

kill "$L426_APID" 2>/dev/null
