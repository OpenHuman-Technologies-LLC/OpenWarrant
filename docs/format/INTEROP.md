# Reading OpenWarrant from another tool

For someone writing a tool that reads a Format 2.0 repository: an editor
plugin, a dashboard, a CI step, an agent harness. The standard is the document
and the record ([`docs/format/FORMAT-2.0.md`](FORMAT-2.0.md)); this page is how
to read them from outside, and what will not change under you.

Four surfaces, each with a schema or a grammar you can check against:

| you want | read | contract |
|---|---|---|
| what a piece of work says | `work/<slug>.md` | `schemas/format/2/header.json` |
| what is open, and its state | `war ls --json` | `schemas/format/2/report/ls.json` |
| what happened, and who did it | `refs/ow/` with plain git | Appendix A of FORMAT-2.0.md |
| tools to call from a harness | `war mcp`, `war mcp --all` | the MCP tool list |

Every example below runs: plant 422 runs each `sh interop` and `python interop`
block, in order, in a scratch 2.0 repository with `war` on `PATH` and `OW_REPO`
set to a checkout of OpenWarrant (or to a directory holding a copy of its
`schemas/` directory). Python examples need `jsonschema` (4.x); nothing else.

## 1. Reading documents

A document is `work/<slug>.md`: a TOML header between two lines that read
exactly `+++`, then a markdown body (FORMAT-2.0.md §3.1). Open work has a file;
finished work has none, because the closing commit removes it (§7.3).

```sh interop
war new "Refresh expired tokens" --owns "src/auth/**" --done "true" --open
# expect: open
```

Parse the header as TOML and validate the result as JSON against
`schemas/format/2/header.json`. The schema is JSON Schema 2020-12 and it
allows unknown keys everywhere: FORMAT-2.0.md §3.3 says a reader keeps what it
does not understand, so a tool must not reject a header for an extra key
(outside `[start]` and `[done]`, where an unknown condition is UNKNOWN, §4.7,
and still valid).

```python interop
import json, os, pathlib, tomllib
from jsonschema import Draft202012Validator

schema = json.load(open(os.environ["OW_REPO"] + "/schemas/format/2/header.json"))
text = sorted(pathlib.Path("work").glob("*.md"))[0].read_text()
lines = text.splitlines(keepends=True)
assert lines[0].rstrip("\r\n") == "+++"                      # the first line, exactly
end = next(i for i in range(1, len(lines)) if lines[i].rstrip("\r\n") == "+++")
header = tomllib.loads("".join(lines[1:end]))
body = "".join(lines[end + 1:])
header = json.loads(json.dumps(header, default=str))        # a TOML datetime becomes a string
errors = [e.message for e in Draft202012Validator(schema).iter_errors(header)]
print(header["id"], header["title"], "valid" if not errors else errors)
# expect: Refresh expired tokens valid
```

What the schema does not say, because it is not about a parsed header (the
list is in a `$comment` of the schema, and plant 422 runs the reference reader
beside each case): the text is not TOML or has no `+++` lines; the file name is
not a slug; two documents collide (`new.slug-collision`, `new.similar`,
`new.owns-overlap`); who may evaluate a claim. A `timeout` string is checked
for its spelling only, so `"0s"` and `"8d"`, which the reference reader
refuses, validate. When the schema and FORMAT-2.0.md disagree, the prose wins
and the schema is the defect.

A header offered to `war new` has no `id` yet. Add a placeholder before you
validate it, or validate only stored documents.

## 2. Getting state

State is derived, never stored (FORMAT-2.0.md §7.1). `war ls` derives it.

```sh interop
war ls --full --json
# expect: "command":"ls"
```

`--json` prints one `oh.war/report/v1` envelope and nothing else. Its shape
is `schemas/format/2/report/envelope.json`; each verb has its own file beside
it (`schemas/format/2/report/ls.json`, `.../take.json`, and so on) and a
failed reply is `schemas/format/2/report/refusal.json`. The members to use are
`exit_code` (the process's exit status: 0 done, 1 refused or failed, 2
UNKNOWN), `result.text` (exactly what the verb prints without `--json`),
`result.id` (the work item a reply is about, when it is about one) and, on a
failure, one entry in `diagnostics` whose `rule` is a stable code such as
`work.unknown-id` or `done.fail`.

A 2.0 verb gives no structure beyond that: for `ls`, the rows are in
`result.text`, one line per open document:

```
<id> <state>: <title>[ <- <after ids>][; <usage>]
next: war take <id> (<title>)            (or: next: nothing ready)
```

`<state>` is `open`, `blocked`, `taken` or `waiting`; `blocked` may be
followed by ` on <id>` and ` (dropped)`. The title is cut at 60 characters, so
read the header for the whole of it. Done, dropped and superseded work is not
listed: it is in `war log` and in the record.

Pass `--full`. Without it, a session that is handed the same bytes twice is
told `unchanged (<digest>)` the second time, which is right for an agent and
wrong for a tool that polls.

```python interop
import glob, json, os, re, subprocess
from jsonschema import Draft202012Validator
from referencing import Registry, Resource

# The report schemas $ref one another by $id: load the directory, not one file.
store = [json.load(open(f)) for f in glob.glob(os.environ["OW_REPO"] + "/schemas/format/2/report/*.json")]
registry = Registry().with_resources([(s["$id"], Resource.from_contents(s)) for s in store])
ls = next(s for s in store if s["$id"].endswith("/report/ls.json"))

env = json.loads(subprocess.run(["war", "ls", "--full", "--json"], capture_output=True, text=True).stdout)
assert not list(Draft202012Validator(ls, registry=registry).iter_errors(env))
rows = []
for line in env["result"]["text"].splitlines():
    m = re.match(r"(\S+) ([^:]+): (.*)$", line)
    if m and not line.startswith("next: "):
        rows.append({"id": m[1], "state": m[2], "title": m[3]})
print(env["exit_code"], rows)
# expect: 'state': 'open'
```

## 3. Reading the record with plain git

The record is `refs/ow/<id>` while work is open, and `refs/ow/archive` once it
is done, dropped or superseded (FORMAT-2.0.md §8). It is a chain of empty-tree
commits; the event is the commit message. You need git and nothing else.

```sh interop
ID=$(sed -n 's/^id = "\(.*\)"/\1/p' work/*.md | head -1)
war take "$ID"
git for-each-ref --format='%(refname)' refs/ow/
git log --format='%B' "refs/ow/$ID"
# expect: ow-event: created
```

`git log refs/ow/<id>` lists the events newest first. The first line of a
message is `ow-event: <type>`; every other line is `<key>: <value>`, split at
the first `: `. The types are `created`, `edited`, `started`, `result`,
`review`, `signed`, `question-decision`, `done`, `dropped`, `superseded` and
`reopened`. Common keys are `id`, `by`, `at` (UTC, RFC 3339), `tree` (the git
tree the event applies to) and, on a `result`, `key` and a `run:`, `prove:` or
`bench:` line. Keep lines you do not know (Appendix A, §8.2): another tool may
have written `ext.<name>.<field>:` lines.

When the work closes, the chain moves into the archive: a merge commit whose
subject is `ow-archive: <id>` and whose second parent is the chain's last
event.

```sh interop
ID=$(sed -n 's/^id = "\(.*\)"/\1/p' work/*.md | head -1)
war done
git for-each-ref --format='%(refname)' refs/ow/
M=$(git log --grep="^ow-archive: $ID\$" --format=%H -1 refs/ow/archive)
git log --format='%h %s' --no-walk "$M"
git log --format='%B' "$M^2" | grep -E '^(ow-event|at|by): '
# expect: ow-event: done
```

A clone that has not fetched the record has no `refs/ow/`, and a tool must say
"record not fetched", never "no history" (§8.5). The reference tool sets the
fetch refspec; a tool that clones does it itself:

```sh interop
git config --get-all remote.origin.fetch || echo "no remote here: git fetch origin 'refs/ow/*:refs/ow/*' fetches the record"
# expect: refs/ow
```

## 4. MCP

`war mcp` serves the two tools a model cannot replace with the CLI:
`war_ask` (ask the orchestrator a question and wait) and `war_prompt` (Claude
Code's permission prompt tool). `war mcp --all`, for a harness with no shell,
adds `war_new`, `war_take`, `war_done`, `war_ls`, `war_log`, `war_drop`,
`war_questions` and `war_answer`. Each of those answers with the bytes the CLI
prints, or, with `"json": true`, with the same envelope as `--json`. No tool
signs (FORMAT-2.0.md §9.2); `war admin mcp` is the same server under the
spelling 1.x configs use.

It speaks JSON-RPC over stdio, one message a line.

```python interop
import json, subprocess

p = subprocess.Popen(["war", "mcp", "--all"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
def call(i, method, params=None):
    msg = {"jsonrpc": "2.0", "id": i, "method": method}
    if params is not None:
        msg["params"] = params
    p.stdin.write(json.dumps(msg) + "\n"); p.stdin.flush()
    return json.loads(p.stdout.readline())["result"]

call(1, "initialize", {"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "demo", "version": "0"}})
p.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
tools = call(2, "tools/list")["tools"]
print(sorted(t["name"] for t in tools))
reply = call(3, "tools/call", {"name": "war_ls", "arguments": {"full": True, "json": True}})
env = json.loads(reply["content"][0]["text"])
print(env["schema"], env["command"], env["exit_code"])
p.stdin.close(); p.wait(timeout=10)
# expect: oh.war/report/v1 ls 0
```

A tool's `inputSchema` lists its parameters and what is required. The server
refuses an unknown parameter when it is called, though the listed schema does
not say so.

## 5. What will not change under you

Plant 422 snapshots each surface above under `conformance/format-2/interop/`:
the header schema, the report schemas, the tool lists of `war mcp` and
`war mcp --all` as a client receives them, and the event grammar. It fails
when any of them changes in a way that is not purely an addition: a removed
key, tool, parameter, report schema or event type; a type change; a newly
required field or parameter; any tightened constraint. A new optional header
key, a new report member, a new tool, a new optional parameter, a new event
type and any rewording of a description pass.

A deliberate break is made in one change: bump `conformance/format-2/interop/VERSION`
and refresh the snapshot in the same commit. The plant takes the baseline from
the snapshot as committed with the last change to `VERSION`, so rewriting the
snapshot without the bump does not clear the check. A tool that reads
OpenWarrant can read that number and the snapshot to know what it was written
against.

Additions are allowed, so a reader must ignore what it does not know: unknown
header keys, unknown envelope members, unknown event lines, unknown event
types in a record written by a later tool.
