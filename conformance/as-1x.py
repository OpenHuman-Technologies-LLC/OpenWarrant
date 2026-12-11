#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""This repository's 1.x corpus, for the 1.x checks, in a disposable checkout.

    python3 conformance/as-1x.py view [--pins WAR]   # the 1.x corpus back, as local commits
    python3 conformance/as-1x.py frozen --base REV   # refuse a change to 1.x history since REV

This repository moved to Format 2.0 in one commit made by `war upgrade`
(subject `war upgrade: <name> 1.x to format 2`). Once `openwarrant.toml` says
`format = 2`, every `war` command here runs as 2.0. The 1.x code still serves
every 1.x repository, and its tests, its plants and the 1.x corpus checks use
this repository's 1.x corpus as their fixture. So they run on a view of it:

`view` restores every path the upgrade commit changed or deleted to its
parent's bytes, removes every path it added and everything under `work/`, and
commits the result locally. It refuses unless CI=true or OW_DISPOSABLE=1,
because that commit undoes the upgrade: it belongs in a CI checkout or a
throwaway clone (conformance/ci-local.sh, plant-isolated.sh,
plant-layouts.sh), never on a branch anyone pushes. In a 1.x checkout the
corpus is already there.

`--pins WAR` also puts back each file a resolved 1.x Warrant pins, where the
file has moved since: 2.0 work edits source those Warrants delivered, and the
1.x check (rightly) calls that drift. WAR's 1.x check names each drifted pin
and the digest it binds; the newest blob in history with that digest is
written back, and committed locally. Use it where the tree is data for a
binary already built (the corpus check, the plants), never before a build:
it puts old source back.

`frozen` keeps the view honest. The view takes the upgraded items from before
the upgrade, so an edit to 1.x history after it would go untested. Once the
upgrade is in REV, a change under docs/warrants/, docs/tickets/ or docs/work/
between REV and HEAD is refused.
"""

import hashlib
import json
import os
import re
import subprocess
import sys
import tomllib

SUBJECT = r"^war upgrade: .* 1\.x to format 2$"
HISTORY = ["docs/warrants", "docs/tickets", "docs/work"]
FORMAT2 = re.compile(r"^\s*format\s*=\s*(2|\"2\")\s*(#.*)?$", re.M)
# The 1.x check's two rules for a pinned file that moved (crates/openwarrant-cli/src/check.rs).
DRIFT = ("deliverable.digest-drift", "correction.new-digest-mismatch")
NAMED = re.compile(r"^(\S+): (D-\d+)\b")
BINDS = re.compile(r"\brecords (sha256:[0-9a-f]{64})\b")
SHOWN = 10
USAGE = (
    "usage: python3 conformance/as-1x.py view [--pins WAR]\n"
    "       python3 conformance/as-1x.py frozen --base REV"
)
COMMIT = ["-c", "user.name=as-1x", "-c", "user.email=as-1x@invalid", "-c", "commit.gpgsign=false"]


def git_bytes(*args, stdin=None) -> bytes:
    r = subprocess.run(["git", *args], input=stdin, capture_output=True, check=False)
    if r.returncode != 0:
        sys.exit(f"as-1x: git {' '.join(args[:3])}: {r.stderr.decode().strip()}")
    return r.stdout


def git(*args, stdin=None) -> str:
    return git_bytes(*args, stdin=stdin).decode()


def upgrade_commit():
    """The most recent upgrade commit in HEAD's history, or None."""
    out = git("log", "-1", "--format=%H", "-E", f"--grep={SUBJECT}", "HEAD")
    return out.strip() or None


def on_format2():
    try:
        with open("openwarrant.toml", encoding="utf-8") as f:
            return bool(FORMAT2.search(f.read()))
    except FileNotFoundError:
        return False


def corpus():
    """The upgrade undone, path by path, as a local commit. 0, or an exit status."""
    if git("status", "--porcelain", "--untracked-files=no").strip():
        print("as-1x.dirty: commit or discard the tracked changes first", file=sys.stderr)
        return 2
    up = upgrade_commit()
    if up is None:
        print(
            "as-1x.no-upgrade: HEAD's history has no `war upgrade` commit "
            "(a shallow clone? fetch the full history)",
            file=sys.stderr,
        )
        return 2
    fields = git("diff", "-z", "--no-renames", "--name-status", f"{up}^", up).split("\0")
    pairs = list(zip(fields[0::2], fields[1::2]))
    restore = [p for s, p in pairs if s in ("M", "D", "T")]
    added = [p for s, p in pairs if s == "A"]
    tracked = set(git("ls-files", "-z").split("\0"))
    remove = sorted(
        {p for p in added if p in tracked} | {p for p in tracked if p.startswith("work/")}
    )
    if remove:
        git(
            "rm", "-q", "--cached", "--pathspec-from-file=-", "--pathspec-file-nul",
            stdin="\0".join(remove).encode(),
        )
        for p in remove:
            if os.path.lexists(p):
                os.remove(p)
    if restore:
        git(
            "checkout", f"{up}^", "--pathspec-from-file=-", "--pathspec-file-nul",
            stdin="\0".join(restore).encode(),
        )
    if on_format2():
        print("as-1x.still-2: openwarrant.toml still says format = 2", file=sys.stderr)
        return 1
    git(
        *COMMIT, "commit", "-q", "--no-verify", "--allow-empty",
        "-m", "as-1x: this repository's 1.x corpus, for the 1.x checks (local; never pushed)",
    )
    print(
        f"as-1x: {len(restore)} path(s) restored from {up[:9]}^, "
        f"{len(remove)} removed; committed {git('rev-parse', '--short', 'HEAD').strip()}"
    )
    return 0


def drifted(war):
    """{path: digest} for every pinned file WAR's 1.x check says has moved."""
    r = subprocess.run(
        [war, "check", "--json"], capture_output=True, check=False,
        env={**os.environ, "OPENWARRANT_NO_UPDATE_CHECK": "1"},
    )
    try:
        diags = json.loads(r.stdout)["diagnostics"]
    except (ValueError, KeyError, TypeError):
        sys.exit(f"as-1x.no-report: `{war} check --json` printed no report (exit {r.returncode})")
    out = {}
    for d in diags:
        if d.get("rule") not in DRIFT:
            continue
        named, binds = NAMED.match(d.get("message", "")), BINDS.search(d.get("message", ""))
        if not (named and binds and d.get("file")):
            sys.exit(f"as-1x.unparsed: {d.get('rule')}: {d.get('message', '')[:200]}")
        with open(d["file"], "rb") as f:
            manifest = tomllib.load(f)
        paths = [x.get("target_ref") for x in manifest.get("deliverable", []) if x.get("id") == named[2]]
        if len(paths) != 1 or not paths[0]:
            sys.exit(f"as-1x.unparsed: {named[1]} {named[2]} names no one file in {d['file']}")
        if out.get(paths[0], binds[1]) != binds[1]:
            sys.exit(f"as-1x.conflict: two pins bind {paths[0]} to different bytes")
        out[paths[0]] = binds[1]
    return out


def blob_with(path, digest):
    """The newest version of `path` in HEAD's history whose sha256 is `digest`."""
    seen = set()
    for commit in git("rev-list", "HEAD", "--", path).split():
        ls = git("ls-tree", commit, "--", path).split()
        if len(ls) < 3 or ls[2] in seen:
            continue
        seen.add(ls[2])
        data = git_bytes("cat-file", "blob", ls[2])
        if "sha256:" + hashlib.sha256(data).hexdigest() == digest:
            return data
    return None


def pins(war):
    if not os.access(war, os.X_OK):
        print(f"as-1x.no-war: {war} is not an executable; build first", file=sys.stderr)
        return 2
    moved = drifted(war)
    if not moved:
        print("as-1x: no pinned file has moved")
        return 0
    for path, digest in sorted(moved.items()):
        data = blob_with(path, digest)
        if data is None:
            print(f"as-1x.pin-not-found: no version of {path} in history is {digest}", file=sys.stderr)
            return 1
        with open(path, "wb") as f:
            f.write(data)
    git("add", "--", *moved)
    git(
        *COMMIT, "commit", "-q", "--no-verify",
        "-m", "as-1x: pinned 1.x deliverables at their pinned bytes (local; never pushed)",
    )
    left = drifted(war)
    if left:
        print(f"as-1x.still-drifted: {', '.join(sorted(left))}", file=sys.stderr)
        return 1
    print(f"as-1x: {len(moved)} pinned file(s) back at their pinned bytes: {', '.join(sorted(moved))}")
    return 0


def view(war):
    if os.environ.get("CI") != "true" and os.environ.get("OW_DISPOSABLE") != "1":
        print(
            "as-1x.not-disposable: the view is a commit that undoes the upgrade; "
            "run it in a CI checkout or a throwaway clone (CI=true or OW_DISPOSABLE=1)",
            file=sys.stderr,
        )
        return 2
    if on_format2():
        status = corpus()
        if status:
            return status
    else:
        print("as-1x: this checkout is on 1.x already")
    return pins(os.path.abspath(war)) if war else 0


def frozen(base):
    up = upgrade_commit()
    if up is None:
        print("as-1x frozen: no `war upgrade` commit in HEAD's history; nothing to hold")
        return 0
    inside = subprocess.run(["git", "merge-base", "--is-ancestor", up, base], check=False).returncode == 0
    if not inside:
        print("as-1x frozen: the base predates the upgrade; nothing to hold")
        return 0
    changed = [p for p in git("diff", "--name-only", "-z", base, "HEAD", "--", *HISTORY).split("\0") if p]
    if not changed:
        print("as-1x frozen: 1.x history unchanged")
        return 0
    print(
        f"history.frozen: {len(changed)} change(s) to 1.x history, which is read-only after war upgrade:",
        file=sys.stderr,
    )
    for p in changed[:SHOWN]:
        print(f"  {p}", file=sys.stderr)
    if len(changed) > SHOWN:
        print(f"  … {len(changed) - SHOWN} more", file=sys.stderr)
    return 1


def main(argv):
    if argv == ["view"]:
        return view(None)
    if len(argv) == 3 and argv[:2] == ["view", "--pins"]:
        return view(argv[2])
    if len(argv) == 3 and argv[:2] == ["frozen", "--base"]:
        return frozen(argv[2])
    print(USAGE, file=sys.stderr)
    return 2


if __name__ == "__main__":
    os.chdir(git("rev-parse", "--show-toplevel").strip())
    sys.exit(main(sys.argv[1:]))
