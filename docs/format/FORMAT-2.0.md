# OpenWarrant Format 2.0 (draft)

`format = "openwarrant/2"` · status: **draft**, direction accepted 2026-12-05 (OW-ADR-0042) · 2.0.0-draft.1

One document standard for work. A document says what the work is and what it takes to be done. Its TOML header is the only machine surface besides the tool's commands. Strictness is data in the header: a document that asks for no human signature never involves a human. Git is the record.

The key words MUST, MUST NOT, SHOULD and MAY are used as in RFC 2119. Sections marked *(module)* are optional: a conforming core implementation may omit them, but MUST NOT give their keys another meaning.

---

## 1. Goals

1. **Fast.** Starting and finishing work take one command each. Output on success is one line.
2. **Cheap in context.** Nothing an agent did not ask for is placed in its context. Finished work is out of the working tree.
3. **Never stale.** No state that can drift is stored. Every state is derived from git and from live sessions.
4. **No duplicate work.** A second document for the same work is refused when it is written.
5. **Strict only where asked.** Each document declares its own completion conditions, from an agent's test command up to a human signature.
6. **Extensible and interoperable.** Other tools can read and write the documents and the record, and extend the header without asking.

## 2. Terms

- **Document:** one unit of work, one file.
- **Header:** the TOML table at the top of a document.
- **Condition:** one requirement under `[start]` or `[done]`.
- **Record:** the git refs under `refs/ow/` (§8).
- **Session:** one live agent or human harness session (Claude Code, opencode, Codex, Antigravity, Gemini CLI, a shell).
- **Orchestrator:** the session that answers queued questions (§10).
- **Signer:** a named key listed in the repository's `[signers]` table (§9).

## 3. The document

### 3.1 Location and form

- A document is a UTF-8 file `work/<slug>.md` under the repository root. A repository MAY configure another directory (`[project] work_dir`).
- `<slug>` is lowercase ASCII letters, digits and `-`. It names the file for humans, and MAY change.
- The file starts with a header between two lines that read exactly `+++`. The header is TOML (1.0, or a later version the reader supports). Everything after the closing `+++` is the **body**: free markdown.
- A document is open while its file exists on the default branch, or on a work branch (§7). Finished documents are removed from the tree (§7.3). Their content stays in git history and in the record.

### 3.2 Minimal document

```toml
+++
title = "Refresh expired tokens"
owns  = ["src/auth/**"]
[done]
run = ["cargo test -p auth"]
+++
Why, decisions, notes.
```

### 3.3 Header keys (core)

| key | type | required | meaning |
|---|---|---|---|
| `format` | string | no | `"openwarrant/2"`. When absent, a document in `work/` is read as 2.0. |
| `id` | string | yes, written by the tool | stable id, §5.1 |
| `title` | string | yes | one line |
| `owns` | array of globs | no | paths this work may change (§6.2, §11.1) |
| `after` | array of ids | no | documents that must be done before this one may be taken |
| `context` | array of strings | no | pointers an agent reads first: `path`, `path:line`, `path#heading`, or an id |
| `kind` | string | no | a label for views (`decision`, `release`, `requirement`, …). It changes no rule, except `handoff` (§3.4). |
| `supersedes` | id | no | this document replaces another, which becomes `superseded` |
| `reopens` | id | no | this document continues a finished one |
| `amends` | id | no | this document changes files pinned by another (§4.6) |
| `distinct` | string | no | why this is not a duplicate of a similar document (§6.3) |
| `limits` | table | no | autonomy limits (§11.1) |
| `start` | table | no | conditions to take the work (§4) |
| `done` | table | yes, at least one condition; optional in a handoff (§3.4) | conditions to finish the work (§4) |
| `ext` | table | no | extensions, `[ext.<name>]` (§13) |

Module keys: `satisfies` (§12.1) and `budget` (§12.4).

A reader MUST keep unknown keys when it rewrites a header, and SHOULD keep comments and key order. It MUST NOT reject a document only because of an unknown key outside `[start]` and `[done]`.

### 3.4 Handoffs

A handoff (`kind = "handoff"`) is the one file a writer leaves for an implementer. Its body holds the objective and what the writer learned, then numbered items, each finished separately. It is built to be read with standard tools: every item is reachable by one `grep` or `sed`, and nothing requires the reference tool.

- **Items** are level-2 headings `## <n>. <title>`, numbered 1, 2, … in the order they are to be done. An item runs from its heading to the next `#` or `##` heading. Headings inside code fences are not items.
- **Checks** are lines inside an item that read `check: <command>` (a leading `- ` is allowed). Each is a `run` command (§4.2), evaluated in the repository's root. An item MUST have at least one, and none may be empty.
- **Done** is a list line inside an item whose text starts with the word `done` (`- done`, `- done at <commit>: …`), written in the item's last commit. An item without one is not finished.
- **`[done]`** is optional in a handoff: its items carry its checks. A `[done] run` in the header, and the repository's (§11), apply to the whole handoff and are evaluated before the items' checks.
- The body SHOULD start with one line saying how to read it (list the items, print one), and SHOULD link spec sections (`spec/<area>.md#<heading>`) instead of copying them.

While a handoff is open, a release tag (§11, `[release]`) is refused unless it names the checked-out commit over a clean tree, and while the handoff has an item without `done`, or while any of its checks, or `[done] run`, does not PASS on the tagged tree. The reference tool enforces this in git's `reference-transaction` hook, in the `prepared` phase, so the refusal is the output of the command that made the tag. A PASS is reused per tree (§8.4).

## 4. Conditions

`[start]` and `[done]` take the same condition keys. Work may be taken only when every `[start]` condition holds, and is done only when every `[done]` condition holds.

### 4.1 Results

Each condition evaluates to **PASS**, **FAIL** or **UNKNOWN**.
- UNKNOWN means the condition could not be evaluated: the command could not run, the key is unknown to this reader, a signer key is not configured, or there is no CI here.
- UNKNOWN never satisfies a condition and is never reported as FAIL.
- A document with any UNKNOWN condition is not done.

### 4.2 `run`: commands

```toml
[done]
run = ["cargo test -p auth", "cargo clippy -- -D warnings"]
```
- Each command runs from the repository root of the work's tree, through `sh -c`.
- Exit status 0 is PASS, any other status is FAIL, and a command that cannot start is UNKNOWN.
- A PASS MAY be reused for the identical command over the identical tree (§8.4).

### 4.3 `prove`: bounded claims

```toml
[[done.prove]]
claim = "duplicate ordinals are refused, over the fixtures in conformance/"
cmd   = "cargo test -p core duplicate_ordinal"

[[done.prove]]
claim = "the refusal names the duplicate and its line"
agent = "Run `war check` on fixture 111; confirm the message names ordinal 3 and line 14."
```
- `claim` is free text stating what is proven and over what scope. It is REQUIRED.
- Exactly one of `cmd` (deterministic, as in §4.2) or `agent` (an instruction an agent carries out and judges) MUST be present. A header with a claim that has both or neither is refused when it is read; it never reaches evaluation.
- An `agent` claim is evaluated by a session other than the one that holds the work. The performer MUST NOT evaluate its own `agent` claims.
  - The reference tool evaluates it with the blind verifier of §4.4: `war done` spawns it, so finishing stays one call and the performer never supplies the verdict.
- A `prove` entry MAY set `refuses = true`, meaning it shows the control rejecting bad input. A tool SHOULD warn when a document's `prove` entries include no refusal.

### 4.4 `review`: independent judgement

```toml
[done.review]
by = "agent"        # or "human"
focus = "Does the change match the title and claims? Look for untested paths."
```
- `by = "agent"`: a blind verifier. It is a fresh session that receives the document, the diff and the condition results, never the performer's transcript or reasoning. It returns PASS or FAIL with reasons, and the verdict is recorded (§8).
- `by = "human"`: a person's verdict, recorded as a signed event (§9).
- The performer can never satisfy `review`.

### 4.4.1 The blind verifier

`agent` claims (§4.3) and `review` with `by = "agent"` are judged by the verifier configured in `openwarrant.toml` `[verify]` (§11).
- **When.** The tool that evaluates `[done]` spawns it, after the deterministic conditions, and only when every `run`, `bench` and `cmd` claim is PASS. One run covers all of a document's `agent` claims and its review.
- **Where.** In a throwaway checkout of the tree under evaluation, removed afterwards, whatever happened. Its environment carries no harness session variables and no signing agent (`SSH_AUTH_SOCK`, `SSH_AGENT_PID`), so it is a fresh session and cannot sign.
- **What it gets,** on stdin, and nothing else:
  - the document, header and body;
  - the diff from the take's base to the tree, capped, with a note when capped;
  - the results of the deterministic conditions;
  - the claims to judge, each with an index.
- **What it returns** is one JSON object: `{"claims":[{"index":0,"verdict":"PASS","reason":"…"}]}`. `verdict` is `PASS`, `FAIL` or `UNKNOWN`, the last for a claim it could not establish either way.
- **No verdict is UNKNOWN.** Output that is not that object, a nonzero exit, no exit within its timeout (§4.8), or a claim with no entry (or with disagreeing entries) is UNKNOWN for that claim, never PASS and never FAIL (§4.1).
- **Unconfigured.** With no `[verify]`, each such condition is UNKNOWN, with the one line `no verifier: set [verify] argv in openwarrant.toml`. A `review` with `by = "agent"` is then not `waiting` (§7.1): nobody else will act on it.
- **Read-only.** Inside the verifier the verbs that change work (`new`, `take`, `done`, `drop`) refuse.
- No verb, tool or flag lets a performer supply a verdict.

### 4.5 `bench`: metrics

```toml
[[done.bench]]
cmd       = "cargo bench -p core parse -- --json"
metric    = "p95_ms"
target    = 40
direction = "<="
```
- `cmd` MUST print the metric as JSON (`{"p95_ms": 37.2}`) or as a final line `p95_ms=37.2`.
- The comparison is PASS or FAIL. Missing output is UNKNOWN.
- The measured value is recorded with the result.

### 4.6 `ci`, `sign` and `pin`

- `ci = ["fast-gate"]`: each named check MUST be green on the merge of the work's tree.
  - Where CI cannot be queried, a repository MAY map a name to a local command in `openwarrant.toml` `[ci]`.
  - An unmapped name is UNKNOWN.
- `sign = ["owner"]`: each named signer MUST have signed (§9).
  - `"a|b"` means either one.
  - In `[start]`, the signature covers the document's bytes.
  - In `[done]`, it covers the finished tree.
- `pin = ["src/parser/**"]` (in `[done]` only): after the work is done, a later document whose changes touch these paths MUST set `amends` to this id, and MUST have a `[start] sign` condition naming one of the signers of this document's `[done] sign`. A tool refuses the change otherwise.

### 4.7 Unknown condition keys

A condition key this reader does not know evaluates to UNKNOWN. Extensions add conditions under `[done.ext.<name>]` (§13).

### 4.8 `timeout`

```toml
[done]
timeout = "20m"
run = ["cargo test --workspace"]
```
- `timeout` in `[start]` or `[done]` is how long each `run`, `bench` and `prove.cmd` command of that phase, and the blind verifier's run (§4.4.1), may take. It is a duration (`"90s"`, `"20m"`, `"2h"`) or whole seconds, at most 7 days; anything else is refused when the header is read.
- Past it, the command or verifier is stopped, and its conditions are UNKNOWN (§4.1).
- It is not a condition: a `[done]` holding only `timeout` has none (§3.3).
- Absent, the tool's defaults hold: the reference tool has none, so a command runs until it ends, and the verifier until `[verify] timeout` (§11), if set, stops it.

## 5. Identity

### 5.1 `id`

- Format: `<NS>-<code>`. `<NS>` is the repository namespace (`[project] namespace`). `<code>` is 4 characters of Crockford base32 (`0-9`, `A-Z` without `I L O U`), derived from a hash of the title, the time and the creating session.
- On a collision with any id in the tree or in the record, the tool appends characters until the id is unique.
- The id is written once and never changes. References use the id; humans may say just the code (`7K3Q`).

### 5.2 Slug

The slug defaults to a shortened title. Renaming the file keeps the id, so every reference survives.

## 6. Creation and duplicates

### 6.1 Writing a document

A tool writes a document with `war new` (§14). It MUST evaluate §6.2 and §6.3 against every open and taken document before it writes.

### 6.2 Exact collisions (MUST refuse)

1. An identical id, or slug, among open documents.
2. `owns` overlapping any path glob of an open or taken document. The refusal names the other document's id.

### 6.3 Similar intent (MUST refuse unless overridden)

- The tool compares the new title and body with every open, taken and recently finished document, using a **deterministic** similarity measure that it documents (for example, word overlap over normalized tokens). It refuses above a documented threshold and names the closest document with its score.
- `distinct = "<why>"` in the new header overrides the refusal. The reason is kept in the document.
- No model or network call takes part in this check.

## 7. State (derived, never written)

### 7.1 States

| state | holds when |
|---|---|
| `open` | the document exists and is not taken |
| `blocked` | an `after` id is not done, or a `[start]` condition is not met |
| `taken` | a live session holds its lease (§10.1) |
| `waiting` | the work is complete but a `[done]` condition waits on someone else: a `sign`, a `review`, or `ci` |
| `done` | every `[done]` condition held and the closing event is in the record |
| `dropped` | closed with a reason, not done |
| `superseded` | another document's `supersedes` names it |

A tool MUST derive these states from the tree, the record (§8) and live leases. It MUST NOT store a state field anywhere. The states are tested in this order: a closing event (`done` or `dropped`), `superseded`, `waiting`, `taken`, `blocked`, `open`.

An `after` dependency that was superseded follows the superseding document. One that was dropped keeps its dependents `blocked`, and `war ls` names the dropped id, so someone decides whether to edit `after` or drop the dependents.

A signature that is present but invalid (an unlisted key, or a covered hash that no longer matches) is FAIL, not `waiting`.

### 7.2 Work branches

Taking a document creates the local branch `work/<id>`. Git makes creating a ref atomic, so two sessions cannot take one document. Re-taking work whose lease has ended moves an existing ref, so takes of one id are serialized by a local lock that the operating system releases when its holder dies. Pushing the branch is OPTIONAL and shares the work across machines.

### 7.3 Finishing

When a document becomes `done` or `dropped`, the tool:
1. removes the file in the closing commit;
2. appends the closing event (§8.2);
3. folds the document's chain into the archive (§8.3).

The content stays reachable through `war log` and git.

## 8. The record

### 8.1 Shape

- **While a document is open**, its record is the ref `refs/ow/<id>`. The ref points at a chain of **event commits**. Each event commit:
  - has the empty tree;
  - has the previous event as its parent;
  - carries the event in its message (§8.2).
- **Appending** is a compare-and-swap ref update (`git update-ref refs/ow/<id> <new> <old>`). A writer whose swap fails re-reads the chain and retries.
- **Nothing else is the record.** There are no journals in the tree, no event files, no ledger and no committed generated views.

### 8.2 Event message

```
ow-event: done
id: OW-7K3Q
tree: 3f1c…          # the work tree the event applies to (git tree hash)
by: <session or signer name>
at: 2026-12-05T18:22:04Z
run: cargo test -p auth | PASS | 4.2s | sha256:9a0e…
bench: p95_ms | 37.2 | <= 40 | PASS
usage: tokens=812345 cost_usd=1.92 minutes=14
```
- **Event types:** `created`, `edited`, `started`, `result` (one condition), `review`, `signed`, `question-decision`, `done`, `dropped`, `superseded`, `reopened`.
- A verifier's verdict (§4.4.1) is a `result` event with `by: verifier`, `verifier:` naming the argv's program, the condition (`prove: <claim> | FAIL`), and `why:` the reason's first line, capped. The first verdict of a run MAY carry `usage:` when the verifier reports it.
- The `tree:` line binds an event to content, not to a commit, so squash merges and clean rebases do not break the record.
- Results keep a digest and at most 20 lines of output tail, one `tail:` line each, with control characters replaced. Full logs are never recorded.
- A `signed` event carries `phase:` (`start` or `done`), `covers:` (the blob or tree hash) and `by:` (the signer's name). When it was signed in a batch (§9.2) it also carries `batch:`, the batch commit's hash, and its commit has the batch as its second parent (its only parent, when it starts the chain). Readers walk a chain by first parents, and a batch commit is never an event.
- A `superseded` event carries `superseded-by:` naming the document that replaced it.
- Lines not defined here MUST be kept by readers. Extensions use `ext.<name>.<field>:`.

### 8.3 Archive

On `done`, `dropped` or `superseded`, the tool:
1. creates the archive with a root commit (`ow-archive: root`) if it doesn't exist yet;
2. writes a merge commit (message `ow-archive: <id>`) onto `refs/ow/archive` whose parents are the archive head and the document's chain head;
3. swaps `refs/ow/archive` to it;
4. deletes `refs/ow/<id>`, only if it has not moved since the merge was written.

The archive is append-only and MUST NOT be rewritten. The number of refs stays at open documents plus one.

### 8.4 Pass reuse

A tool MAY keep a local cache of PASS results keyed by (command, tree). The tree excludes files git ignores, so a change to an ignored file does not invalidate a cached PASS. It MAY report a cached PASS instead of rerunning; the recorded event says so (`run: … | PASS | cached`).

A verifier's PASS is reused the same way, keyed by (claim text, or review focus, and tree): the same claim on the same tree never runs the verifier again, and a changed tree does. FAIL and UNKNOWN are never reused.

### 8.5 Remotes

- With a remote, the tool pushes `refs/ow/*` beside the work branch and sets the fetch refspec once (at `init` or `upgrade`).
- A clone without the record MUST report "record not fetched", never an empty history. Locally, any id with neither a chain nor an archive entry is reported that way.

## 9. Signatures

### 9.1 Signers

```toml
# openwarrant.toml
[signers]
owner = ["ssh-ed25519 AAAA… desktop", "ssh-ed25519 AAAA… laptop"]
```
- A signer is a name with one or more public SSH keys.
- Only keys listed here count. Account-based signals (a PR approval, a comment, a label) never count as signatures, because agents may act with a human's account.

### 9.2 Signing

- A signature is an event commit (`ow-event: signed`) signed with a listed key, using git's SSH signing.
- It names the phase (`start` or `done`) and what it covers:
  - for `start`, the document's blob hash;
  - for `done`, the finished tree hash.
- A tool SHOULD gather everything waiting on one signer into one sitting: one screen, one confirmation, one signature per batch.
  - The batch is one signed commit with the empty tree and no parent. Its message:
    ```
    ow-batch: signed
    by: owner
    at: 2026-12-09T18:22:04Z
    item: OW-7K3Q | start | 9a0e…
    item: OW-2M4D | done | 3f1c…
    ```
    One `item: <id> | <phase> | <covers>` line per covered document and phase.
  - Each covered document's chain gets an unsigned `signed` event with the same `phase:`, `covers:` and `by:`, and `batch: <the batch's hash>`. Its commit takes the batch as its second parent, so the batch stays reachable from the chain, and from the archive once the chain is folded, and survives `git gc`.
- A tool MUST NOT read, hold or use private keys itself. It asks the signer's own agent, which SHOULD require a confirmation (`ssh-add -c`).
- A tool MAY deliver a signing request through the question queue (§10.2). Answering that question signs nothing; only the key does.

### 9.3 Verification

A reader verifies a `sign` condition by checking that:
1. the signed event's signature is valid for a key listed for that signer; or, when the event has `batch:`:
   - the batch is a parent of the event's commit;
   - the batch's signature is valid for a key listed for that signer;
   - the batch's `by:` equals the event's `by:`;
   - the batch lists exactly `item: <the event's id> | <its phase> | <its covers>`;
2. the covered hash equals the document's current blob (for `start`) or the finished tree (for `done`).

Any check that fails is FAIL, naming why: `sign.unsigned`, `sign.unlisted-key`, `sign.batch-mismatch` or `sign.covers-other`. A check that cannot run (no `ssh-keygen`, an object not fetched) is UNKNOWN.

## 10. Coordination (outside the record)

### 10.1 Leases

- A taken document's lease records the harness, session id, process id and process start time of the session that took it. It is local to one machine, under git's common directory.
- **A lease is live exactly while that session is live.**
  - The session process exists with the recorded start time.
  - Where the harness runs tools under a shared daemon (opencode's server, Antigravity's language server), liveness is read from the harness's session API instead.
- A session with no harness identity (a plain shell) gets a timed lease that each `war` call renews.
- When the work's worktree is removed, its lease ends.
- A lease is coordination: no rule reads it after the work is closed, and it is never pushed.

### 10.2 Questions

- **Capture.** A worker's question to its user (a harness's native question tool, or `war_ask`) is queued locally with:
  - the document id and session;
  - the question, its options, the recommended option and whether free text is allowed;
  - `for = "any"` or `"human"`.
- **Answering.** The orchestrator lists the queue (`war questions`) and answers through its own native question interface. The answer returns to the asking session.
- **Who answers** is set in `openwarrant.toml`:

  ```toml
  [questions]
  answered_by = "human"   # or "orchestrator": the orchestrator agent answers "any", passes "human" to its human
  auto_after  = "15m"     # optional: take the recommended option after this long (off unless set)
  ```
- **Wait bounds.** A waiting call blocks for as long as its caller asks, and by default until close to its harness's limit on one tool call. Where that limit ends the call first, the reply says the question stays open and how much of the wait is left, so one long wait is one call, or as few as the harness allows.
- **Decisions.** An answer that changes the work is appended to the document's body under `## Decisions`, and recorded as a `question-decision` event. Other answers stay local.
- **Dead sessions.** When the asking session's lease ends, its unanswered questions are dropped.

## 11. Repository configuration

`openwarrant.toml` holds what no single document can say:

| table | meaning |
|---|---|
| `[project]` | `name`, `namespace`, `work_dir` |
| `[signers]` | §9.1 |
| `[ci]` | local commands standing in for named CI checks |
| `[questions]` | §10.2 |
| `[verify]` | the blind verifier (§4.4.1): `argv`, the command, and `timeout` in seconds (no default: absent, the verifier is not stopped; a document's own `timeout`, §4.8, wins). Tool behaviour, informative: the reference tool's `war done` waits for its `run` commands and the verifier only as long as its caller may (a harness ends a shell call after about two minutes); then they carry on detached and `war done` again records their result; `war done --wait` sets how long. A job over a tree the worker has since changed is stopped when the next one starts. A FAIL may leave a script that exits non-zero while the failure holds, kept as `ext.reproduce` lines of its `result` event: the worker is given it, and `war done` runs it before asking a verifier again, a script still failing being that claim's FAIL again. Its packet lists the assertions and tests the change deletes. `war init --verify` writes a default from the first harness CLI on PATH; plain `war init` and `war upgrade` write none, since the verifier is an agent that runs commands unprompted. `enabled = false` turns the verifier off, tool behaviour and informative: agent claims are UNKNOWN as if unconfigured, no plan review runs, and the reference tool counts the verifier's tokens apart (`ext.usage.verifier`, §13) so either setting's cost is measured. |
| `[run]` | `war run <id>`, tool behaviour and informative: `argv`, an agent harness's non-interactive command, given the document's brief on stdin; `timeout` in seconds (no default: absent, a run is not stopped), the user's budget for one run; and `fresh = true`, under which an agent's session never works a document it wrote, nor a second one: `war new` leaves the document open and `war take` refuses (`take.fresh`), each naming `war run`. `fresh` binds only where a run can start, and never a person's shell. Without `argv`, the reference tool uses the `[verify]` harness with its model and its own edit-permitting arguments. `war run` waits for the run as long as its caller may (`--wait`); a caller that waits gets the run in its own checkout when no work is taken there, otherwise, and with `--wait 0`, the run works in the document's worktree. It runs under its own session; nothing about a document changes because a run did the work. |
| `[next]` | the arrival read, tool behaviour and informative: `full = true` prints every `spec/*.md` whole instead of the index and the linked sections. |
| `[release]` | `tags`, glob patterns (`*` only) naming release tags; default `["v*"]`, and `[]` turns the release gate off (§3.4). Tool behaviour, informative: the reference tool's `war init` installs a `reference-transaction` hook that runs the gate, keeping any hook already there, which it runs first. |
| `[done]` | the repository's own checks, tool behaviour and informative: `run`, commands the reference tool's `war done` runs before a document's own `[done]`, named here once instead of in every document. A document's command already among them is not run twice; their results are recorded under `repo.run[<i>]`. To any other reader a document's `[done]` is exactly its header's conditions. |
| `[accept]` | the acceptance ledger, tool behaviour and informative: `from = "<path>#<heading>"` names a numbered list the reference tool reads as requirements, `<prefix>-<n>` (`prefix`, default `AC`), with the text of their first reading in force. The list is one requirement document (§12.1) read in place, its id derived from `from` as an import's is (§13.1); its record is that id's ordinary chain (§8.1), of §8.2's event types with the ledger's own lines as `ext.accept.<field>:`; `branch` names the integrated branch (default: the main worktree's). Checks (`war accept <id> --cmd`/`--agent`) are record events: adding one is free, and dropping one, or keeping one whose named file changed, takes the verifier's PASS, or with the verifier off is recorded and named. The tool runs the live command checks on the integrated branch's head in its own checkout when asked (`war accept`) or at a release's `war done`, never on `war ls`, which reports the last observation; a run that reports no tests is UNKNOWN; `[done.ext.accept]` (§13) is PASS only when every requirement is observed PASS on the tree being closed. The reference tool also reads an array `[[accept]]`, one ledger per entry (one per spec area), each with its own `from`, `prefix` and `branch`, its own id derived from its `from` and its own chain; the prefixes are distinct, as are the lists, and an entry naming no prefix takes `AC`. `war accept <id>` acts on the ledger whose prefix the id carries, and `[done.ext.accept]` is PASS only when every requirement of every ledger is observed PASS. Other readers see that condition as UNKNOWN (§4.1). |
| `[plan]` | `review`: the plan review, tool behaviour and informative (below). Default on whenever `[verify]` is configured; `review = false` turns it off. |
| `[defaults]` | header defaults by path or `kind` (`[defaults."releases/**"] done.sign = ["owner"]`). A document's own header wins. |
| `[standing]` | conditions waived for paths or kinds (`[standing."docs/**"] start = {}`). Changing it requires a signature. |
| `[resources]` | §12.3 |
| `[worktree]` | `seed = false` stops the tool seeding a new worktree's cargo build dir from the main checkout's, which it otherwise does in a repository with a `Cargo.toml` (tool behaviour; no effect on documents). |
| `[[import]]` | `kind` (`beads`, `openspec` or `speckit`) and `path`: another tool's work, read in place as open documents (§13.1). |

A repository with only `[project]` is complete. Every other table is optional and has no effect until written.

**The plan review** *(informative; tool behaviour, not a condition).* When `war done` closes the last open document, or `war drop` drops it, the reference tool runs the blind verifier (§4.4.1) once over the plan: the documents closed since the last plan review, in the order they closed, a dropped one named with its reason (nothing checked it at a close), with the diff from the `base` of the earliest `started` among them to the finished tree, and one claim: does the finished tree, as a running program, do what these documents together say, including the paths between them, the dropped ones' included. Each document's `[done]` is still exactly its header's conditions; the last one has already closed when the review runs. A plan of one document whose own `[done]` the verifier judged is not reviewed again, nor is a plan with no document closed `done`.
- PASS and FAIL are recorded as an empty-tree `ow-event: review` commit on the archive's first-parent line (`key: plan.review`, `review: plan | <verdict>`, `tree:`, `ext.plan.base:`, `ext.plan.docs:`, `ext.plan.followup:`). Readers of §8.3 walk the archive's merges and do not see it; the next plan starts after it.
- FAIL opens and takes, through `war new`, a document "Plan review: …" whose body lists the findings, whose `[done] run` holds every command of the plan, and whose `[[done.prove]]` claims are the findings, every one the verifier gave, so that its verifier judges those and nothing new; the call exits 1 (`plan.review-fail`).
- UNKNOWN is one line: nothing is recorded or opened, and the next plan review covers these documents again.

### 11.1 Limits

```toml
[limits]
deny = ["Cargo.lock", ".github/**", "net"]
```
- `limits.deny` is enforced while the work happens, by the tool's guard hook in each harness, and again at `done`. A change to a denied path is refused with the paths listed, grouped by directory and capped at 10, with the full list written to a local report.
- `owns` is what `war new` keeps exclusive between open documents (§6.2). A change outside it is not refused at `done`: the closing event records the paths (`ext.limits.outside: <count>: <paths>`), and the reply lists them the same way.
- `net` and other non-path names are tool-defined and documented.

## 12. Modules

### 12.1 Requirements *(module)*

- A requirement document is a document with `kind = "requirement"` and one or more requirements:

  ```toml
  [[requirement]]
  id    = "RQ-053"
  level = "SHALL"
  text  = "A performer's report SHALL NOT satisfy an independent gate."
  ```
- Requirement documents are signed to change by default (`[defaults]` may say otherwise). They stay in the tree while any requirement is in force.
- Work documents link to requirements with `satisfies = ["RQ-053"]`.
- **Coverage** (`war ls --requirements`) shows which requirements no done document satisfies.

### 12.2 Docs *(module)*

The docs module keeps documentation true to the code. It reads only the public surfaces: documents, the record and command output. Core never depends on it.

**One source of truth per fact.** Every fact in documentation has exactly one owner, and the module generates only what has a machine source:

| a fact that comes from | is | committed? |
|---|---|---|
| the code (APIs, CLI, config keys, schemas) | extracted or generated (items 2 and 3) | only inside marker blocks, checked |
| the record (status, roadmap, coverage, changelog, usage) | a view (item 1) | never |
| judgement (why, design, how-to) | hand-written prose, in one place | yes, kept honest by items 4 and 5 |

Nothing in the repository is a "generated, do not edit" file. A published site or a combined manual is a build output, rendered by CI from the sources and never committed.

1. **Views from the record.** Boards, the dependency graph, requirement coverage, finished-work changelogs and usage. CI renders them to Pages or a `views` branch. They are never committed to the default branch.
2. **Generated blocks.** A marker block in any committed doc:

   ```markdown
   <!-- ow:gen run="war --help" -->
   …filled by the module…
   <!-- /ow:gen -->
   ```
   `run=` takes any command; its output fills the block. `war docs` refreshes every block, and `war docs --check` fails on any difference, so a document may require it (`run = ["war docs --check"]`).
3. **Language-aware extraction.** `extract="<lang>:<path or symbol>"` fills a block from the code itself:
   - Rust: rustdoc JSON;
   - Python: AST and docstrings;
   - TypeScript: the compiler API;
   - Go: `go doc`.

   Each extractor is versioned and its output is deterministic. A block whose source no longer exists fails the check.
4. **Stale references, on by default.** `war check` resolves every `path`, `path:line` and `path#heading` reference in documents and docs, and reports the ones that no longer exist. With the module installed, symbol references (`crate::module::item`, `pkg.func`) are resolved too. Files that keep the meaning they were written with are not read: history (`openwarrant.toml [check] history`, a list of globs, files or folders, which `war upgrade` and `war init` write), generated views, vendored trees, test data and changelogs.
5. **Executable examples.** A fenced block marked `ow:example`, with an expected-output block after it, is run by `war docs --check`. A changed output fails the check, so examples cannot rot.
6. **Includes.** `<!-- ow:gen include="docs/design/auth.md#Tokens" -->` places one section of another committed file into this one, and keeps it in step. A long manual can be assembled from small hand-written sections this way, and only the build output combines them.

### 12.3 Resources *(module)*

```toml
[resources]
build_cache = "/mnt/4tb/build/{project}"   # one cache per repository, shared by every worktree
slots = { build = 2, bench = 1 }
```
- `war run <slot> -- <cmd>` waits for a free slot.
- The tool removes a work's worktree after it is done.
- There are no per-worktree caches.

### 12.4 Usage *(module)*

- The closing event carries the document's usage totals (`usage:` in §8.2) where the harness exposes them: what the sessions that took it spent from the take on, plus what its verifier reported.
  - Tokens are input, output and cache together. Minutes are since the first take. A cost is shown only when every part reports one.
  - Totals are never estimated. A session whose record cannot be read, or that also holds other work, contributes nothing, and the line says what it leaves out. With no source at all there is no line.
- `war done` prints the totals as one line, `usage: 182k tokens, $0.41, 14m (budget 2M tokens)`. `war ls --usage` prints them per taken document.
- `budget = { tokens = 2e6, cost_usd = 5, minutes = 60 }` in a header, each key optional, is shown beside the totals and changes no result.
- `hard = true` in it refuses `done` for a document over any of its bounds. A bound that cannot be read is UNKNOWN (§4.1): the document is not done.
- `war log --usage` sums usage by document, signer or week.
- Per-call usage stays local and is never recorded.

## 13. Extensions and interop

- A tool adds header keys under `[ext.<name>]`, conditions under `[done.ext.<name>]` and event lines as `ext.<name>.<field>:`. `<name>` is a dotted reverse domain or a registered short prefix (GOVERNANCE.md).
- Readers keep what they do not understand. Unknown conditions are UNKNOWN (§4.7).
- The header has a JSON Schema (`schemas/format/2/header.json`) and the event message a grammar (Appendix A). Conformance cases with pass and refuse examples are in `conformance/format-2/`.
- The reference tool's `--json` replies (`oh.war/report/v1`) have a JSON Schema per verb under `schemas/format/2/report/`. The schemas, the MCP tool lists and the event grammar are pinned: a change that is not purely an addition needs a new version of `conformance/format-2/interop/VERSION`. `docs/format/INTEROP.md` is how a tool reads documents, state and the record.
- An implementation is **core-conforming** when it reads and writes §3–§9 and refuses what §6 and §4 refuse. It is **module-conforming** per module.

### 13.1 Importing Beads, OpenSpec and Spec Kit

`[[import]]` reads one source that stays where it is and is never written. Each Beads issue, OpenSpec change or Spec Kit feature with open work is one document: its `id` is derived from the source's id (the same source gives the same id, so its record stays attached); its title and description are the title and body; each open task is a `[[done.prove]]` `agent` claim, or a `cmd` claim where the task says ``run `cmd` ``; a Beads `blocks` is `after`. A closed issue, a ticked task, an archived change, an open epic nothing blocks and a `blocks` on any of those make nothing. A source that does not read is refused by name, writing nothing: a custom Beads status; a type, label or dependency with no place; an unknown field with a value; a `blocks` on an issue not in the file; a malformed task list; a folder that is neither format; an unknown `kind`.

`war upgrade --from <kind> [--path <source>] [--dry-run]` converts once: the same documents are written as `work/*.md` in one commit, and a document already written or closed is left alone. Without `--path` the kind's `[[import]]` names the source.

## 14. Commands (informative)

These are the reference tool's verbs. Other tools may name them differently; the document and the record are the standard.

| verb | effect |
|---|---|
| `war new "<title>" [--owns] [--done <cmd>] [--after <id>] [--open] [--release \| --objective]` | write a document (§6), its body the reference tool's skeleton (`## Where`, `## Done when`, `## Out of scope`, `## Progress`); take it unless `--open`; `--release` adds `[done.ext.accept]`; `--objective` sets `kind = "objective"` |
| `war next [--full]` | the arrival read: objectives, an index of `spec/`, open work, then the item to work on with the `spec/` sections it links to. `work/next`, which `war init` writes, prints the same with no install |
| `war take <id>` | take open work; prints the document, the `spec/` sections it links to, and its `context` |
| `war done [<id>]` | evaluate `[done]`; record; close or report `waiting`. An untaken document whose newest `## Progress` entry claims done (`- done at <commit>`) is evaluated from the commit that added it |
| `war ls [--graph] [--usage] [--requirements]` | derived states (§7) |
| `war log [words \| <id>] [--usage]` | the record (§8) |
| `war drop <id> "<why>"` | close as dropped |
| `war accept [<id>] [--cmd <cmd> [--file <path>] \| --agent <text>] [--drop <n> \| --confirm <n> --why <why>]` | the acceptance ledger (§11 `[accept]`): what was observed on the integrated branch; add, drop or keep a check |
| `war sign` | one batch per signer (§9.2); human only |
| `war questions`, `war answer` | the orchestrator's queue (§10.2) |
| `war check [--ci]` | validate documents; stale references; CI re-evaluation |
| `war run <slot> -- <cmd>` | resources (§12.3) |
| `war init`, `war upgrade [--dry-run] [--from <kind>]` | set up; migrate any 1.0-era repository (§15); convert a Beads, OpenSpec or Spec Kit source (§13.1) |

The CLI is the interface. MCP serves `war_ask` for workers, and, for a harness with no shell (`war mcp --all`), the same verbs with the same output. It serves no signing tool.

## 15. Migration from 1.0

- Every 1.0 document stays readable forever, with its 1.0 meaning.
- `war upgrade` maps a 1.0-era repository onto 2.0:
  1. open Tickets, Warrants and Orders become documents: items become `[[done.prove]]` entries, `done_test` becomes `run`, required human acts become `sign`;
  2. finished records stay as 1.0 history, readable by `war log`;
  3. `openwarrant.toml` is rewritten to the minimum, dropping `[preset]`, `[roles]`, `[perform]` and every default-valued key;
  4. the agent-instruction block is replaced.
- It migrates nothing in place: the 1.0 files remain in history and are removed from the tree only by the upgrade's own commit.

---

## Appendix A. Event message grammar

```
event    = header-line *field-line
header-line = "ow-event: " type LF
field-line  = key ": " value LF
type     = "created" / "edited" / "started" / "result" / "review" / "signed"
         / "question-decision" / "done" / "dropped" / "superseded" / "reopened"
key      = 1*( ALPHA / DIGIT / "-" / "." )
value    = *( VCHAR / SP )
```

## Appendix B. Mapping from 1.0

| 1.0 | 2.0 |
|---|---|
| Ticket, Warrant, Order levels | one document; strictness in `[start]`/`[done]` |
| items, `CHK-` records, `done_test` | `[[done.prove]]`, `run` |
| obligations (scope, evidence) | `prove.claim` plus `cmd` or `agent` |
| independent verifier | `[done.review] by = "agent"` |
| authorize | `[start] sign` |
| resolve, accept | `[done] sign` |
| `deliverables.toml` pins and corrections | `pin` and `amends` |
| lanes, plans, frontier | `owns`, `after`, `war ls --graph` |
| claims, leases, heartbeats | session leases (§10.1) |
| journals, events, ledger, generated views | `refs/ow/*` (§8), with views in the docs module |
| presets, roles | `[signers]`, `[defaults]`, `[standing]` |
| SAS, NORMATIVE.md | the requirements module (§12.1) |
| `war compile`, `generated/` | the docs module (§12.2) |
