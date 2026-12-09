#!/usr/bin/env python3
# SPDX-License-Identifier: Apache-2.0
"""Checks behind plant 422 (the Format 2.0 interop surface, issue 534).

Every subcommand prints one line per check, tab separated:
    ok<TAB>label<TAB>detail
    FAIL<TAB>label<TAB>detail
and exits 1 when any line is FAIL, 2 when it cannot run.

    interop.py headers  ROOT WAR SCRATCH   header.json against the conformance cases and the reader
    interop.py reports  ROOT WAR SCRATCH   each verb's real --json against its schema
    interop.py live     ROOT WAR REPO OUT  the pinned surface, as it is now, into OUT
    interop.py compat   BASELINE LIVE      breaking changes from BASELINE to LIVE
    interop.py baseline INTEROP OUT        the snapshot a change is held to (see baseline())
    interop.py planted  LIVE BASELINE SCRATCH   planted changes: breaks are refused, additions pass
    interop.py versioning LIVE INTEROP SCRATCH  the VERSION rule, in a scratch git repository
    interop.py events   ROOT REPO          every event in REPO's record fits the grammar
    interop.py examples ROOT WAR SCRATCH   the runnable examples of docs/format/INTEROP.md

It needs python3 with jsonschema 4.26 and referencing, like plant 182, and
uses no other dependency.
"""

import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

try:
    from jsonschema import Draft202012Validator
    from referencing import Registry, Resource
except ImportError as err:  # pragma: no cover - environment
    print(f"UNKNOWN\tcannot import jsonschema/referencing\t{err}", file=sys.stderr)
    sys.exit(2)

FAILED = 0


def ok(label, detail=""):
    print(f"ok\t{label}\t{detail}")


def fail(label, detail=""):
    global FAILED
    FAILED += 1
    print(f"FAIL\t{label}\t{detail}")


def check(cond, label, detail_ok="", detail_bad=""):
    (ok if cond else fail)(label, detail_ok if cond else detail_bad)
    return cond


# ---------------------------------------------------------------- schemas

VERBS = ["new", "take", "done", "ls", "log", "drop", "check", "questions",
         "answer", "ask", "init", "upgrade"]


def schemas(root):
    """(registry, {name: Draft202012Validator}) for schemas/format/2/."""
    base = Path(root) / "schemas/format/2"
    contents = {}
    for p in sorted(base.rglob("*.json")):
        s = json.loads(p.read_text())
        contents[p.relative_to(base).as_posix()] = s
    registry = Registry().with_resources(
        [(s["$id"], Resource.from_contents(s)) for s in contents.values()])
    out = {}
    for name, s in contents.items():
        Draft202012Validator.check_schema(s)
        out[name] = Draft202012Validator(s, registry=registry)
    return out


def errors(validator, instance):
    return sorted(e.message[:160] for e in validator.iter_errors(instance))


def plain(x):
    """A parsed TOML value as JSON would carry it: datetimes are RFC 3339 strings."""
    if isinstance(x, dict):
        return {k: plain(v) for k, v in x.items()}
    if isinstance(x, list):
        return [plain(v) for v in x]
    if isinstance(x, (datetime.datetime, datetime.date, datetime.time)):
        return x.isoformat()
    return x


def header_of(text):
    """The TOML header of a document, as a JSON-ready dict (FORMAT-2.0 section 3.1)."""
    lines = text.split("\n")
    if lines[0].rstrip("\r") != "+++":
        raise ValueError("the first line must read exactly +++")
    for i in range(1, len(lines)):
        if lines[i].rstrip("\r") == "+++":
            return plain(tomllib.loads("\n".join(lines[1:i])))
    raise ValueError("no closing +++ line")


# ---------------------------------------------------------------- the war runner

def war(binary, cwd, *args, timeout=60):
    p = subprocess.run([binary, *args], cwd=cwd, capture_output=True, text=True,
                       timeout=timeout, stdin=subprocess.DEVNULL)
    return p.returncode, p.stdout, p.stderr


def git(cwd, *args):
    p = subprocess.run(["git", "-c", "commit.gpgsign=false", *args], cwd=cwd,
                       capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if p.returncode:
        raise RuntimeError(f"git {' '.join(args)}: {p.stderr.strip()}")
    return p.stdout


def new_repo(binary, where):
    """A 2.0 repository at WHERE, one commit past `war init --format 2`."""
    where = Path(where)
    where.mkdir(parents=True)
    (where / "README.md").write_text("# Demo\n")
    git(where, "init", "-q", "-b", "main")
    git(where, "add", "-A")
    git(where, "commit", "-qm", "seed")
    rc, out, err = war(binary, where, "init", "--format", "2")
    if rc:
        raise RuntimeError(f"war init --format 2: {out}{err}")
    git(where, "add", "-A")
    git(where, "commit", "-qm", "init")
    return where


# ---------------------------------------------------------------- headers

BASE = 'id = "OW-AAAA"\ntitle = "T"\n[done]\nrun = ["true"]\n'
NO_ID = BASE.split("\n", 1)[1]
NO_DONE = 'id = "OW-AAAA"\ntitle = "T"\n'

# (reader refusal code, header text, does the schema express it)
# The reader refuses each of these (checked by running `war check`); the schema
# must refuse every one it can express, and the table says which it cannot.
REFUSALS = [
    ("header.format", 'format = "openwarrant/3"\n' + BASE, True),
    ("header.id-missing", NO_ID, True),
    ("header.id-syntax", 'id = "ow-aaaa"\ntitle = "T"\n[done]\nrun = ["true"]\n', True),
    ("header.id-syntax", 'after = ["not-an-id"]\n' + BASE, True),
    ("header.title-missing", 'id = "OW-AAAA"\ntitle = "   "\n[done]\nrun = ["true"]\n', True),
    ("header.title-multiline", 'id = "OW-AAAA"\ntitle = "a\\nb"\n[done]\nrun = ["true"]\n', True),
    ("header.type", 'owns = "src/**"\n' + BASE, True),
    ("header.type", 'kind = 5\n' + BASE, True),
    ("header.type", 'supersedes = 5\n' + BASE, True),
    ("header.type", 'limits = 5\n' + BASE, True),
    ("header.budget", BASE + "[budget]\ntokens = -1\n", True),
    ("header.budget", BASE + '[budget]\nhard = "yes"\n', True),
    ("header.done-missing", NO_DONE, True),
    ("header.done-empty", 'id = "OW-AAAA"\ntitle = "T"\n[done]\ntimeout = "5m"\n', True),
    ("header.done-empty", 'id = "OW-AAAA"\ntitle = "T"\n[done]\n', True),
    ("condition.type", 'id = "OW-AAAA"\ntitle = "T"\n[done]\nrun = "true"\n', True),
    ("pin.in-start", BASE + '[start]\npin = ["a.txt"]\n', True),
    ("condition.timeout", BASE.replace("[done]\n", '[done]\ntimeout = "forever"\n'), True),
    ("condition.timeout", BASE.replace("[done]\n", "[done]\ntimeout = 0\n"), True),
    ("condition.timeout", BASE.replace("[done]\n", "[done]\ntimeout = true\n"), True),
    ("prove.type", 'id = "OW-AAAA"\ntitle = "T"\n[done]\nprove = ["x"]\n', True),
    ("prove.type", 'id = "OW-AAAA"\ntitle = "T"\n[[done.prove]]\nclaim = "c"\ncmd = 1\n', True),
    ("prove.claim-missing", 'id = "OW-AAAA"\ntitle = "T"\n[[done.prove]]\ncmd = "true"\n', True),
    ("prove.claim-missing", 'id = "OW-AAAA"\ntitle = "T"\n[[done.prove]]\nclaim = " "\ncmd = "true"\n', True),
    ("prove.cmd-and-agent", 'id = "OW-AAAA"\ntitle = "T"\n[[done.prove]]\nclaim = "c"\ncmd = "true"\nagent = "look"\n', True),
    ("prove.cmd-or-agent-missing", 'id = "OW-AAAA"\ntitle = "T"\n[[done.prove]]\nclaim = "c"\n', True),
    ("review.by", 'id = "OW-AAAA"\ntitle = "T"\n[done.review]\nby = "robot"\n', True),
    ("bench.invalid", 'id = "OW-AAAA"\ntitle = "T"\n[[done.bench]]\ncmd = "true"\nmetric = "m"\ntarget = 1\ndirection = "~"\n', True),
    ("bench.invalid", 'id = "OW-AAAA"\ntitle = "T"\n[[done.bench]]\ncmd = "true"\nmetric = "m"\ntarget = "x"\ndirection = "<="\n', True),
    # Not expressible: the reader refuses them and the schema, which sees only
    # a parsed header, has no instance to refuse (header.toml, doc.no-header)
    # or admits what needs arithmetic (a timeout string of 0s or over 7d).
    ("condition.timeout", BASE.replace("[done]\n", '[done]\ntimeout = "0s"\n'), False),
    ("condition.timeout", BASE.replace("[done]\n", '[done]\ntimeout = "8d"\n'), False),
]

NOT_A_HEADER = [
    ("header.toml", '+++\nid = "OW-AAAA"\ntitle = \n+++\nbody\n'),
    ("doc.no-header", "no header here\n"),
    ("doc.no-header", '+++\nid = "OW-AAAA"\n'),
]


def cases(root):
    base = Path(root) / "conformance/format-2"
    for d in sorted(p for p in base.iterdir() if p.is_dir() and p.name[0].isdigit()):
        yield d, json.loads((d / "expected.json").read_text())


def run_headers(root, binary, scratch):
    v = schemas(root)["header.json"]
    # 1. every header the reader accepts validates.
    seen = 0
    for d, exp in cases(root):
        if exp.get("valid") is False:
            continue
        for p in sorted(d.glob("work/*.md")) + sorted(d.glob("new.md")):
            h = header_of(p.read_text())
            if p.name == "new.md" and "id" not in h:
                h["id"] = "OW-ZZZZ"  # offered to `war new`: the id comes with the tool
            errs = errors(v, h)
            seen += 1
            check(not errs, f"header.json accepts {d.name}/{p.relative_to(d)}", "", "; ".join(errs[:3]))
    check(seen >= 15, "header.json was run against the conformance cases", f"{seen} headers", f"only {seen}")
    # 2. the conformance cases whose header the reader refuses are refused here.
    for d, exp in cases(root):
        if exp.get("valid") is not False:
            continue
        for p in sorted(d.glob("work/*.md")):
            errs = errors(v, header_of(p.read_text()))
            check(errs, f"header.json refuses {d.name} ({exp.get('refusal')})",
                  errs[0] if errs else "", "the schema accepted it")
    # 3. each refusal, against the reader and the schema.
    repo = new_repo(binary, Path(scratch) / "headers")
    target = repo / "work" / "x.md"
    target.parent.mkdir(exist_ok=True)
    gaps = []
    for code, text, expressible in REFUSALS:
        target.write_text(f"+++\n{text}+++\nbody\n")
        rc, out, _ = war(binary, repo, "check", "--no-refs")
        reader = rc == 1 and f"work/x.md: {code}:" in out
        if not check(reader, f"the reader refuses ({code})", "", f"exit {rc}: {out.strip()[:200]}"):
            continue
        errs = errors(v, header_of(f"+++\n{text}+++\n"))
        if expressible:
            check(errs, f"header.json refuses it too ({code})", errs[0] if errs else "", f"the schema accepted: {text!r}")
        else:
            gaps.append(code)
            check(not errs, f"header.json cannot express it ({code}, admitted on purpose)",
                  "named in header.json's $comment", f"expected the schema to admit {text!r}")
    for code, text in NOT_A_HEADER:
        target.write_text(text)
        rc, out, _ = war(binary, repo, "check", "--no-refs")
        check(rc == 1 and f"work/x.md: {code}:" in out, f"the reader refuses ({code}); no header to validate", "", out.strip()[:200])
    target.unlink()
    comment = json.loads((Path(root) / "schemas/format/2/header.json").read_text())["$comment"]
    for code in sorted({c for c, _, e in REFUSALS if not e} | {c for c, _ in NOT_A_HEADER}):
        check(code in comment, f"header.json's $comment names {code} as inexpressible", "", "not named")
    # 4. unknown keys are allowed, and a planted bad value is not.
    h = header_of('+++\n' + BASE + 'shiny = { a = 1 }\n[ext.example]\nx = "y"\n[done.ext.example]\nq = 1\n+++\n')
    h["done"]["quorum"] = 3
    check(not errors(v, h), "unknown keys are allowed (top level, [ext], [done])")
    h["done"]["run"] = "true"
    check(errors(v, h), "the same header with run = \"true\" is refused")
    # 5. every key the spec's section 3.3 table names is in the schema.
    spec = (Path(root) / "docs/format/FORMAT-2.0.md").read_text()
    table = spec.split("### 3.3 Header keys (core)")[1].split("Module keys")[0]
    keys = re.findall(r"^\| `([a-z_]+)` \|", table, re.M)
    props = json.loads((Path(root) / "schemas/format/2/header.json").read_text())["properties"]
    missing = [k for k in keys if k not in props and k != "satisfies"]
    check(keys and not missing, "every key of FORMAT-2.0 section 3.3 is in the schema", f"{len(keys)} keys", f"missing {missing}")
    return FAILED


# ---------------------------------------------------------------- reports

def run_reports(root, binary, scratch):
    vs = schemas(root)
    seen = {}

    def cli(cwd, verb, *args, accept=None):
        """Run `war VERB ARGS --json`: the envelope must satisfy VERB's schema
        and say what the exit status says."""
        rc, out, err = war(binary, cwd, verb, *args, "--json")
        label = f"war {verb} {' '.join(args)}".strip()[:60]
        try:
            env = json.loads(out)
        except ValueError:
            fail(f"{label}: one JSON envelope", out[:160] + err[:160])
            return None, rc
        errs = errors(vs[f"report/{verb}.json"], env)
        good = not errs and env["exit_code"] == rc
        check(good, f"{label} (exit {rc}) fits report/{verb}.json", "", "; ".join(errs[:3]) or f"exit_code {env['exit_code']} != {rc}")
        if good:
            seen.setdefault(verb, set()).add("ok" if rc == 0 else "refusal")
            if rc:
                check(not errors(vs["report/refusal.json"], env), f"{label} fits report/refusal.json")
        return env, rc

    repo = new_repo(binary, Path(scratch) / "reports")
    env, _ = cli(repo, "init", "--format", "2")  # already set up: still an envelope
    env, _ = cli(repo, "ls")
    env, _ = cli(repo, "new", "Write the thing", "--owns", "src/**", "--done", "true", "--open")
    first = env["result"]["id"] if env else "OW-0000"
    cli(repo, "new", "Write the thing", "--owns", "src/**", "--done", "true", "--open")  # refused: similar
    cli(repo, "take", first)
    cli(repo, "take", "OW-NOPE")
    cli(repo, "ls", "--full")
    cli(repo, "done")
    cli(repo, "log")
    cli(repo, "log", first)
    env, _ = cli(repo, "new", "Plan for failure", "--done", "false")
    cli(repo, "done")  # done.fail
    second = env["result"]["id"] if env else "OW-0000"
    cli(repo, "drop", second, "not needed")
    cli(repo, "drop", "OW-NOPE", "never existed")
    cli(repo, "check")
    (repo / "work" / "broken.md").write_text("+++\nid = \"OW-BBBB\"\ntitle = \"x\"\n+++\n")
    cli(repo, "check", "--no-refs")  # refused: no [done]
    (repo / "work" / "broken.md").unlink()
    cli(repo, "questions")
    rc, out, _ = war(binary, repo, "ask", "Which one?", "--option", "a", "--option", "b", "--wait", "1")
    qid = (re.findall(r"q-[A-Z0-9]+", out) or ["q-NOPE"])[0]
    cli(repo, "ask", "--resume", qid, "--wait", "1")  # UNKNOWN: exit 2
    cli(repo, "answer", qid, "a")
    cli(repo, "ask", "--resume", qid, "--wait", "1")  # the answer
    cli(repo, "ask", "Which?", "--for", "bogus")  # ask.for
    cli(repo, "answer", "q-NOPE", "a")
    cli(repo, "init", "--format", "3")  # init.format
    # upgrade: a 1.x fixture, dry run then real, and in the 2.0 repository.
    fx = Path(root) / "conformance/fixtures/upgrade/alpha11"
    old = Path(scratch) / "one-x"
    for f in sorted(p for p in fx.rglob("*") if p.is_file()):
        t = old / re.sub(r"\.in$", "", re.sub(r"(^|/)dot-", r"\1.", f.relative_to(fx).as_posix()))
        t.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(f, t)
    git(old, "init", "-q", "-b", "main")
    git(old, "add", "-A")
    git(old, "commit", "-qm", "fixture")
    cli(old, "upgrade", "--dry-run")
    cli(old, "upgrade")
    cli(repo, "upgrade")
    for verb in VERBS:
        check("ok" in seen.get(verb, ()), f"report/{verb}.json was seen accepting a real success", "", "no success was validated")
    for verb in ["new", "take", "done", "drop", "answer", "ask", "check", "init"]:
        check("refusal" in seen.get(verb, ()), f"report/{verb}.json was seen accepting a real refusal", "", "no refusal was validated")
    # Refusals of the schema: each planted change to a real reply.
    env = json.loads(war(binary, repo, "ls", "--full", "--json")[1])
    fit = lambda e, v: not errors(vs[f"report/{v}.json"], e)
    bad = {
        "another verb's reply": (lambda e: e.update(command="take"), "ls"),
        "no result": (lambda e: e.pop("result"), "ls"),
        "a text that is not a string": (lambda e: e["result"].update(text=5), "ls"),
        "exit 0 with a diagnostic": (lambda e: e["diagnostics"].append({"severity": "error", "rule": "x", "file": None, "message": "m", "remedy": None}), "ls"),
        "a wrong schema id": (lambda e: e.update(schema="oh.war/report/v2"), "ls"),
    }
    assert fit(env, "ls")
    for label, (edit, verb) in bad.items():
        e = json.loads(json.dumps(env))
        edit(e)
        check(not fit(e, verb), f"report/{verb}.json refuses a planted change: {label}", "", "the schema accepted it")
    e = json.loads(war(binary, repo, "take", "OW-NOPE", "--json")[1])
    check(fit(e, "take") and not errors(vs["report/refusal.json"], e), "the refusal shape accepts a real refusal")
    e["diagnostics"] = []
    check(not fit(e, "take") and errors(vs["report/refusal.json"], e), "refusal.json refuses a failing exit with no diagnostic")
    e = json.loads(war(binary, repo, "new", "Another thing", "--done", "true", "--open", "--json")[1])
    del e["result"]["id"]
    check(not fit(e, "new"), "report/new.json refuses a success with no id")
    return FAILED


# ---------------------------------------------------------------- the pinned surface

IGNORED = {"description", "title", "$comment", "examples", "$schema"}
OPEN_MAPS = ("properties", "$defs", "patternProperties")


def breaks(old, new, path=""):
    """Why NEW is not purely an addition to OLD (a list of strings).

    Allowed: a new member of a `properties` or `$defs` map, a new tool, a new
    key on a tool, a value appended to an `enum` or to the event `types`, and
    any change to a description, title or comment. Everything else is a
    break: a removed key, a removed or changed value (a type change, a
    tightened or a loosened constraint) and a new constraint such as a newly
    required field (a changed `required` list)."""
    out = []
    here = path.rsplit("/", 1)[-1]
    if isinstance(old, dict) and isinstance(new, dict):
        for k, v in old.items():
            if k in IGNORED and here not in OPEN_MAPS:
                continue
            if k not in new:
                out.append(f"{path}/{k}: removed")
            else:
                out += breaks(v, new[k], f"{path}/{k}")
        for k in new.keys() - old.keys():
            if k in IGNORED and here not in OPEN_MAPS:
                continue
            if here in OPEN_MAPS or here == "tools" or re.fullmatch(r"/tools/[^/]+", path):
                continue
            out.append(f"{path}/{k}: added, and it is a new constraint, not a new member")
    elif isinstance(old, list) and isinstance(new, list):
        if here in ("enum", "types"):
            gone = [x for x in old if x not in new]
            if gone:
                out.append(f"{path}: {gone} removed")
        elif old != new:
            if len(old) == len(new) and all(isinstance(x, (dict, list)) for x in old + new):
                for i, (a, b) in enumerate(zip(old, new)):
                    out += breaks(a, b, f"{path}/{i}")
            else:
                out.append(f"{path}: changed from {json.dumps(old)[:80]} to {json.dumps(new)[:80]}")
    elif old != new:
        out.append(f"{path}: changed from {json.dumps(old)[:60]} to {json.dumps(new)[:60]}")
    return out


def tools_by_name(listing):
    return {"tools": {t["name"]: t for t in listing["tools"]}}


def mcp_tools(binary, repo, *args):
    p = subprocess.Popen([binary, *args], cwd=repo, stdin=subprocess.PIPE,
                         stdout=subprocess.PIPE, text=True)

    def call(i, method, params=None):
        msg = {"jsonrpc": "2.0", "id": i, "method": method}
        if params is not None:
            msg["params"] = params
        p.stdin.write(json.dumps(msg) + "\n")
        p.stdin.flush()
        return json.loads(p.stdout.readline())["result"]

    call(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {},
                            "clientInfo": {"name": "interop", "version": "0"}})
    p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
    tools = call(2, "tools/list")
    p.stdin.close()
    p.wait(timeout=10)
    return tools


def event_grammar(spec_text):
    """The Appendix A grammar of FORMAT-2.0.md, as data."""
    block = spec_text.split("## Appendix A. Event message grammar")[1].split("```")[1]
    types = re.search(r"^type\s*=(.*?)(?=^key)", block, re.M | re.S).group(1)
    return {
        "header-line": re.search(r'header-line = "([^"]+)"', block).group(1),
        "separator": re.search(r'field-line\s*=\s*key "([^"]+)"', block).group(1),
        "types": re.findall(r'"([a-z-]+)"', types),
        "key": re.search(r"^key\s*=\s*(.*)$", block, re.M).group(1).strip(),
        "value": re.search(r"^value\s*=\s*(.*)$", block, re.M).group(1).strip(),
    }


def run_live(root, binary, repo, out):
    out = Path(out)
    (out / "report").mkdir(parents=True, exist_ok=True)
    src = Path(root) / "schemas/format/2"
    shutil.copyfile(src / "header.json", out / "header.json")
    for p in sorted((src / "report").glob("*.json")):
        shutil.copyfile(p, out / "report" / p.name)
    for name, args in (("mcp.json", ["mcp"]), ("mcp-all.json", ["mcp", "--all"])):
        (out / name).write_text(json.dumps(mcp_tools(binary, repo, *args), indent=2, sort_keys=True) + "\n")
    spec = (Path(root) / "docs/format/FORMAT-2.0.md").read_text()
    (out / "events.json").write_text(json.dumps(event_grammar(spec), indent=2) + "\n")


def load_surface(d):
    d = Path(d)
    out = {}
    for p in sorted(d.rglob("*.json")):
        v = json.loads(p.read_text())
        if p.name.startswith("mcp"):
            v = tools_by_name(v)
        out[p.relative_to(d).as_posix()] = v
    return out


def compat(baseline, live):
    """Every break from BASELINE to LIVE, by file."""
    old, new = load_surface(baseline), load_surface(live)
    found = {}
    for name, o in old.items():
        if name not in new:
            found[name] = [f"the file is gone"]
            continue
        b = breaks(o, new[name])
        if b:
            found[name] = b
    return found


def baseline(interop, out):
    """The snapshot a change is held to: the one committed with the last change
    to VERSION. A change that rewrites the snapshot without bumping VERSION is
    still compared with the old one, so the rewrite does not clear itself. With
    no history (an unversioned tree, or VERSION changed and not yet committed)
    it is the snapshot as it stands."""
    interop = Path(interop)
    snap = interop / "snapshot"
    out = Path(out)

    def asis(why):
        shutil.copytree(snap, out)
        return why

    try:
        top = Path(git(interop, "rev-parse", "--show-toplevel").strip())
        rel = (interop / "VERSION").resolve().relative_to(top.resolve()).as_posix()
        if git(top, "status", "--porcelain", "--", rel).strip():
            return asis("VERSION is changed here and not committed: the snapshot as it stands")
        commit = git(top, "log", "-1", "--format=%H", "--", rel).strip()
        if not commit:
            return asis("VERSION has no history: the snapshot as it stands")
    except (RuntimeError, ValueError, OSError):
        return asis("no git history: the snapshot as it stands")
    prefix = (snap.resolve().relative_to(top.resolve())).as_posix()
    names = git(top, "ls-tree", "-r", "--name-only", commit, "--", prefix).split()
    for n in names:
        t = out / Path(n).relative_to(prefix)
        t.parent.mkdir(parents=True, exist_ok=True)
        t.write_text(git(top, "show", f"{commit}:{n}"))
    return f"the snapshot of {commit[:10]}, the last change to VERSION"


# ---------------------------------------------------------------- planted changes

def _edit(live, name, fn):
    d = json.loads((live / name).read_text())
    fn(d)
    return d


def _tool(d, tool):
    return next(t for t in d["tools"] if t["name"] == tool)


# name: (file, edit, is it a break). Each is applied to a copy of the live
# surface in memory-then-disk, and `compat` must say what the third field says.
PLANTED = {
    "a removed header key": ("header.json", lambda d: d["properties"].pop("owns"), True),
    "a removed MCP tool": ("mcp-all.json", lambda d: d["tools"].remove(_tool(d, "war_done")), True),
    "a removed MCP tool from the default list": ("mcp.json", lambda d: d["tools"].remove(_tool(d, "war_ask")), True),
    "a removed MCP parameter": ("mcp-all.json", lambda d: _tool(d, "war_new")["inputSchema"]["properties"].pop("owns"), True),
    "a newly required MCP parameter": ("mcp-all.json", lambda d: _tool(d, "war_ls")["inputSchema"].update(required=["graph"]), True),
    "a type change": ("header.json", lambda d: d["properties"]["kind"].update(type="integer"), True),
    "a newly required header field": ("header.json", lambda d: d["required"].append("kind"), True),
    "a tightened constraint": ("header.json", lambda d: d["properties"]["kind"].update(maxLength=8), True),
    "a removed report field": ("report/envelope.json", lambda d: d["properties"].pop("verdict_line"), True),
    "a newly required report field": ("report/envelope.json", lambda d: d["required"].append("timing"), True),
    "a removed event type": ("events.json", lambda d: d["types"].remove("dropped"), True),
    "a changed event separator": ("events.json", lambda d: d.update(separator="="), True),
    "a removed report schema": ("report/ls.json", None, True),
    "an added optional header key": ("header.json", lambda d: d["properties"].update(priority={"type": "integer"}), False),
    "an added optional report field": ("report/envelope.json", lambda d: d["properties"].update(timing={"type": "number"}), False),
    "an added MCP tool": ("mcp-all.json", lambda d: d["tools"].append({"name": "war_new_thing", "description": "x", "inputSchema": {"type": "object"}}), False),
    "an added optional MCP parameter": ("mcp-all.json", lambda d: _tool(d, "war_ls")["inputSchema"]["properties"].update(verbose={"type": "boolean"}), False),
    "an added event type": ("events.json", lambda d: d["types"].append("paused"), False),
    "a reworded description": ("header.json", lambda d: d.update(description="reworded"), False),
}


def planted_live(live, scratch, name):
    """A copy of LIVE with the planted change NAME applied; its path."""
    live, out = Path(live), Path(scratch) / re.sub(r"\W+", "-", name)
    shutil.copytree(live, out)
    file, edit, _ = PLANTED[name]
    if edit is None:
        (out / file).unlink()
    else:
        (out / file).write_text(json.dumps(_edit(live, file, edit), indent=2) + "\n")
    return out


def run_planted(live, baseline_dir, scratch):
    clean = compat(baseline_dir, live)
    check(not clean, "the live surface is not a breaking change from the snapshot", "", json.dumps(clean)[:300])
    for name, (_, _, is_break) in PLANTED.items():
        found = compat(baseline_dir, planted_live(live, scratch, name))
        if is_break:
            check(found, f"{name} is refused", "; ".join(next(iter(found.values()), []))[:100], "compat accepted it")
        else:
            check(not found, f"{name} passes", "", json.dumps(found)[:200])
    return FAILED


def run_versioning(live, interop, scratch):
    """The VERSION rule, in a scratch git repository holding a copy of the
    interop directory: a break is refused unless VERSION is bumped in the same
    change, and a snapshot rewritten alone does not clear itself."""
    scratch = Path(scratch)
    repo = scratch / "ver"
    shutil.copytree(interop, repo / "interop", ignore=shutil.ignore_patterns("*.py"))
    git(repo, "init", "-q", "-b", "main")
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", "version 1")
    broken = planted_live(live, scratch, "a removed header key")

    def verdict(label, want_break, live_dir):
        out = scratch / ("base-" + re.sub(r"\W+", "-", label))
        how = baseline(repo / "interop", out)
        found = compat(out, live_dir)
        check(bool(found) == want_break, label, how if not want_break else "; ".join(next(iter(found.values()), []))[:90],
              f"{how}; {json.dumps(found)[:160]}")

    verdict("a break against the committed snapshot is refused", True, broken)
    verdict("an unchanged surface passes", False, Path(live))
    # the snapshot rewritten to match the break, VERSION unchanged: still refused.
    shutil.rmtree(repo / "interop/snapshot")
    shutil.copytree(broken, repo / "interop/snapshot")
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", "rewrite the snapshot, keep the version")
    verdict("a snapshot rewritten without a VERSION bump is refused", True, broken)
    # the same rewrite with VERSION bumped in the same commit: accepted.
    (repo / "interop/VERSION").write_text("2\n")
    git(repo, "add", "-A")
    git(repo, "commit", "-qm", "bump the version")
    verdict("the rewrite with VERSION bumped in the same change passes", False, broken)
    # a bump not yet committed counts too (the change is still being made).
    (repo / "interop/VERSION").write_text("3\n")
    verdict("an uncommitted VERSION bump passes", False, broken)
    (repo / "interop/VERSION").write_text("2\n")
    # after the bump, a further break is refused again.
    gone = planted_live(broken, scratch, "a removed MCP tool")
    verdict("after the bump, another break is refused", True, gone)
    return FAILED


# ---------------------------------------------------------------- the record

def run_events(root, repo):
    g = event_grammar((Path(root) / "docs/format/FORMAT-2.0.md").read_text())
    key = re.compile(r"[A-Za-z0-9.-]+")
    refs = git(repo, "for-each-ref", "--format=%(refname)", "refs/ow/").split()
    n = 0
    for ref in refs:
        if ref.endswith("/archive"):
            shas = git(repo, "log", "--format=%H", "--no-merges", ref).split()
        else:
            shas = git(repo, "log", "--format=%H", ref).split()
        for sha in shas:
            msg = git(repo, "log", "-1", "--format=%B", sha).rstrip("\n")
            first, *rest = msg.split("\n")
            if first.startswith("ow-archive:"):
                continue
            n += 1
            okk = first.startswith(g["header-line"]) and first[len(g["header-line"]):] in g["types"]
            for line in rest:
                k, sep, v = line.partition(g["separator"])
                okk = okk and bool(sep) and key.fullmatch(k) is not None and v.isprintable()
            check(okk, f"{ref} {sha[:8]} fits Appendix A", first, msg[:200])
    check(n >= 3, "the record was read", f"{n} events", f"only {n}")
    return FAILED


# ---------------------------------------------------------------- the integrator page

def run_examples(root, binary, scratch):
    """Run each ```sh interop block of docs/format/INTEROP.md, in order, in one
    scratch 2.0 repository, with `war` on PATH. A block that exits non-zero or
    prints nothing fails; a block's last line `# expect: TEXT` must appear in
    its output."""
    page = (Path(root) / "docs/format/INTEROP.md").read_text()
    blocks = re.findall(r"^```(sh|python) interop\n(.*?)^```", page, re.M | re.S)
    check(len(blocks) >= 8, "docs/format/INTEROP.md has runnable examples", f"{len(blocks)} blocks", f"only {len(blocks)}")
    repo = new_repo(binary, Path(scratch) / "page")
    bin_dir = Path(scratch) / "bin"
    bin_dir.mkdir(exist_ok=True)
    link = bin_dir / "war"
    if link.exists():
        link.unlink()
    link.symlink_to(Path(binary).resolve())
    env = dict(os.environ, PATH=f"{bin_dir}:{os.environ['PATH']}", OW_REPO=str(root))
    for i, (lang, body) in enumerate(blocks, 1):
        cmd = ["bash", "-ec", body] if lang == "sh" else ["python3", "-I", "-c", body]
        p = subprocess.run(cmd, cwd=repo, env=env, capture_output=True, text=True, timeout=120, stdin=subprocess.DEVNULL)
        want = re.findall(r"^# expect: (.*)$", body, re.M)
        missing = [w for w in want if w not in p.stdout]
        label = f"example {i} ({lang}): {body.strip().splitlines()[0][:50]}"
        check(p.returncode == 0 and p.stdout.strip() and not missing, label, p.stdout.strip().splitlines()[0][:80],
              f"exit {p.returncode}; missing {missing}; {p.stdout[-200:]}{p.stderr[-300:]}")
    return FAILED


def main(argv):
    cmd, args = argv[1], argv[2:]
    if cmd == "headers":
        run_headers(*args)
    elif cmd == "reports":
        run_reports(*args)
    elif cmd == "live":
        run_live(*args)
    elif cmd == "compat":
        found = compat(*args)
        for name, bs in sorted(found.items()):
            for b in bs:
                print(f"BREAK\t{name}\t{b}")
        if not found:
            print("clean\tno breaking change\t")
        return 1 if found else 0
    elif cmd == "baseline":
        print(baseline(*args))
        return 0
    elif cmd == "planted":
        run_planted(*args)
    elif cmd == "versioning":
        run_versioning(*args)
    elif cmd == "events":
        run_events(*args)
    elif cmd == "examples":
        run_examples(*args)
    else:
        print(__doc__)
        return 2
    return 1 if FAILED else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
