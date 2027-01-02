# Changelog

Notable changes to OpenWarrant. Format loosely follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/), with the caveat below.

## [Unreleased]

## [1.0.0-alpha.25] — 2027-01-01

alpha.25 makes a handoff a contract, not a procedure (`docs/releases/alpha25.md`). Argos 0.8 trial 10 tied in both
pairs: every handoff was a 10–34-item procedure ending in a gate ritual copied from earlier releases, and the
handoff arms took 126–205 steps against solo's 70–113. Three pilots on trial 10's frozen source shaped the template;
the third kept a step cut and failed no scope check.

### Changed (Argos 0.8 trials 9 and 10, `audit/WASTE.md`)

- **`war new --handoff` writes a contract, not a procedure.** The template asks for the checks, the exact regions
  to read, the costly decisions, the traps, and the scope's acceptance checks that no `check:` can run on the
  machine, with the path each takes through the running program and the working code to copy at each step. It asks for nothing the scope does not: no branches, worktrees,
  reports or re-runs, because the release tag runs every check. It gives no numbered steps, uses one item when the
  work fits one session, and splits bigger work into one handoff per fresh session. Every handoff in the trials was
  a 10–34-item procedure with a gate ritual copied from earlier releases. That ritual cost the implementer 12–14M
  tokens at peak context, and solo, with no handoff, used 19M in all.
- **The reading line says how to work:** read only the line ranges the handoff names, not the files around them,
  and each reference under Not checked here before writing that path; write each unit whole, then run the checks
  together. In the second alpha.25 pilot the implementer read every named file whole. Those reads were half its
  cost, because each later step re-reads them.
- **`war new --handoff` says it committed the template and where.** A writer that saw only `WAR-9YBT open`
  spent six steps checking whether `work/` was git-ignored.

### Added

- **`war check --baseline`** runs every check of the open handoffs once on the untouched tree. A check that should
  stay green and fails there is a trap to name in the handoff. Each result is kept under `.git/ow/baseline/`, and at
  the release tag a FAIL says how the same command ended before the work. A baseline is never reused as a PASS. In
  trial 10 round 1, the base's live-window test failed under the desktop's display, and the implementer spent 12
  steps proving the failure was not its own.

### Fixed

- **An open handoff may name the files its work will create.** `war check` no longer calls them stale
  (`no such file`); the same path named outside a handoff still is. The trial 10 writer wrote two probe files to
  learn how to mention new files.

## [1.0.0-alpha.24] — 2026-12-27

alpha.24 fixes what Argos 0.8 trial 9 measured on alpha.23 (`docs/releases/alpha24.md`). The war handoff tied a
plain handoff (66.2M tokens against 68.7M, with checks within one per run), and both of its costliest detours came
from war itself: its help text named a ticket's done line, and a link message left out how links resolve. The
blind verifier also becomes opt-in.

### Changed

- **The blind verifier is opt-in.** Plain `war init` and `war upgrade` no longer write a `[verify]` table when a
  harness CLI is on PATH: the default verifier is an agent that runs commands unprompted (for Claude Code, Bash with
  `--permission-mode dontAsk`). `war init --verify` writes it, into a new or an existing configuration, and refuses
  with `init.no-harness`, writing nothing, when no harness is on PATH. Unconfigured, an agent claim stays UNKNOWN with
  `no verifier: set [verify] argv in openwarrant.toml`, as before.

### Fixed (Argos 0.8 trial 9)

- **`war --help` names a handoff's done line.** `war done`'s summary said "every item whose last `## Progress` line
  says done", which is a ticket's form. A writer and an implementer both followed it, and the implementer spent
  36 steps (10.4M tokens) finding out why its `- done` did not count. It now names the handoff's `- done` line
  first.
- **A `## Progress` under a handoff's item stays in the item.** It used to end the item, so a `- done` under it
  counted for none. Every other `## ` heading still ends an item.
- **A link written from the root says so.** A markdown link is read from its document's directory, so
  `[s](docs/s.md)` in `work/` is `work/docs/s.md`. When the path is there from the root, `war check` now says
  that and how to write it, not only "no such file". The writer that met the bare message spent a third of its
  run probing the checker.
- **A pass after a FAIL on the same tree says so.** The release hook keeps a FAIL by command and tree
  (`.git/ow/fail/`). A later PASS of that command on that tree prints `(FAILed on this tree before)`, and its pass
  file records it. The tag is still made, because judging a flaky check is not the hook's job, but "every check
  passed" now shows when the result rested on more than the tree. In trial 9 round 2, a check failed on a tree and
  then passed on the same tree under `env -u WAYLAND_DISPLAY`.

## [1.0.0-alpha.23] — 2026-12-27

alpha.23 takes war out of the implementer's loop (the lean cut; `docs/design/lean-cut.md`, `docs/releases/alpha23.md`).
Argos 0.8 trial 8 measured why war lost to a plain handoff: every agent step re-sends the whole session, and war's
own steps, run by the implementer, cost 13–17M tokens a round. A handoff is now one file, and the release tag is its gate.

### Added

- **The handoff** (Format 2.0 §3.4): `war new --handoff` writes one file of numbered items, each with `check:` lines and finished by a `- done` line in its last commit. It reads with `grep` and `sed`; `war check` lints it.
- **The release gate**: `war init` installs git's `reference-transaction` hook. While a handoff is open, a tag matching `[release] tags` (default `v*`) is refused unless it names HEAD over a clean tree, every item is done, and every check passes. A pass is reused per tree.
- **`war brief`**, and `/war` in the Claude Code plugin: the current item of each open handoff, for re-orienting a drifting agent.
- **`war init --agents`**: the AGENTS.md block, `work/next` and each harness's question capture and `.mcp.json`, now opt-in.

### Changed

- `war init` writes `openwarrant.toml` and the hooks only. The plugin starts no MCP server.

### Fixed

- **A killed acceptance observation no longer stops every one after it** (Argos 0.8 trial 8). A newer `war accept` stops a running observation with SIGKILL; caught mid-checkout, it left git's `index.lock` in the shared checkout, so every later observation failed while `war accept` went on printing "observing". An observation now holds a lock the kernel releases when its process dies (`<common dir>/ow/accept/lock`), so one runs at a time and a git lock it finds in the checkout is a dead one's, removed before the checkout.
- **A failed observation is reported, never left as "observing"** (Law 15). `war accept` and `war ls` lead with `acceptance: UNKNOWN, the last observation failed: …` and the last line the job wrote, and start it again. A verifier, command or release job that ended without a result names that line too.

## [1.0.0-alpha.22] — 2026-12-24

alpha.22 makes the work document the handoff: a strong model writes it once, a cheaper one implements from it, and
neither needs war installed to read it (owner decisions, 2026-12-24). `war next` and the committed `work/next` print
one arrival view; a skeleton, objectives and finishing by a claim of done complete it.

### Added

- **The arrival read** (owner decisions 2026-12-24): `war next` prints, from the files each time, the objectives, a one-line index of `spec/`, the open work, then the item to work on with the spec sections it links to, whole and last. Of `## Progress` it shows only the newest entry and how many came before. `war init` commits `work/next`, a POSIX script (sh, git, awk) that prints the same with no install. It cannot see who has taken what, and says so. It offers to install war at a terminal (pinned to its release's `install.sh` checksum) and prints the install line otherwise. `war next` and `war take` run the same script, so the views never disagree, and `war take` right after `war next` says so in one line instead of printing the document again. `[next] full = true` prints the whole spec instead. `war init` also adds a `next` recipe to an existing justfile.
- **`war new` writes a skeleton**: two onboarding lines, `## Where`, `## Done when`, `## Out of scope`, `## Progress`. It is a template, never a gate. The duplicate check leaves its words out. `--objective` writes `kind = "objective"`: shown first, never offered as the item to work on.
- **Finishing without war**: a document never taken whose newest `## Progress` entry claims done (`- done at <commit>`) is checked and closed by `war done <id>`. The change is measured from the commit that added the file, and git names who claimed it (`ext.claim.by`, `ext.claim.commit` on the closing event). `war ls` marks claimed and objective documents.
- **The agent block** in `AGENTS.md` now says where the work is, the one command that prints it, and how to finish with or without war (367 bytes).
- **Several acceptance ledgers, one per spec area.** `openwarrant.toml` takes an array `[[accept]]` beside today's
  `[accept]` table (unchanged): each entry is its own ledger, with its own `from`, `prefix` and `branch`, its own id
  derived from its `from`, its own chain and its own requirements `<prefix>-<n>`. Two entries reading the same list,
  or numbering with the same prefix (`AC` when none is named), are refused by name (`accept.from-twice`,
  `accept.prefix-twice`). `war ls` gives one line per ledger, in the order configured. `war accept` lists every
  ledger, and `war accept OB-2 …` acts on the ledger whose prefix the id carries; an unknown prefix is refused,
  naming the known ones. One observation job covers every ledger, one after another in the one checkout, each result
  recorded on its own ledger's chain, and a ledger already observed at its head is not run again. `[done.ext.accept]`
  holds only when every requirement of every ledger is observed PASS on the release tree, and names the source of each
  one that is not. A weakening's review is its own job, so another check's verdict, or another ledger's, is never
  read as its own. FORMAT-2.0 §11's informative `[accept]` row says so.

### Changed

- **The skills moved to the optional `openwarrant-skills` plugin.** The core plugin ships none. Matt Pocock's
  grilling, grill-me and code-review are vendored unchanged at `688f28b` (`VENDORED.md` pins each file's sha256;
  `cargo xtask skills` refuses an edit). `/war-grill` and `/war-review` are user-only wrappers over them. The `war`
  skill is gone: the document onboards itself, and `war --help` covers the CLI. The old `war-grill` fork is removed.

## [1.0.0-alpha.21] — 2026-12-24

alpha.21 strengthens what stays true of agentic work whatever the model, instead of steps a harness will automate.
The owner's acceptance list becomes a ledger war observes on the integrated branch. Checks grow freely and weaken
only past the verifier. No time limit is a number the tool picked (owner decisions, 2026-12-24). The only bounds are
the user's: a document's own `timeout` (FORMAT-2.0 §4.8), `[verify] timeout`, `[run] timeout` and `[docs] timeout`
when the user writes them, and a document's `budget` (§12.4).

### Changed

- **The tool's own time limits are gone.** The `[run]` 3600 s, `[verify]` 600 s and 30-minute command defaults, and the
  fallbacks behind them, are removed; so is the 60 s limit on `war docs`'s Python helper. Unset, a command, a verifier
  or a run is never stopped. A limit the user set stops it as before: UNKNOWN, with a reply naming the setting that
  set it (`[done] timeout` in the document, `[verify] timeout in openwarrant.toml`, ...). FORMAT-2.0 §4.8's example
  and §11's informative rows for `[verify]` and `[run]` now say there is no default; §4.8's rule ("Absent, the
  tool's defaults hold") is unchanged. `war init` and `war upgrade` never
  wrote a timeout; they still write none, and a value the user wrote is left alone.
- **A run's lease lasts as long as its job is alive** (it was its timeout plus 600 s). A run whose job is gone ends
  with the shell lease's own expiry, as before. Replies about a running job with no limit say so instead of "at most".

### Added

- **The acceptance ledger.** `[accept] from = "docs/scope.md#Acceptance checks"` names the owner's numbered list.
  War reads it in place as one requirement document (FORMAT-2.0 §12.1), with an id derived from its source as an
  import's is (§13.1). Each item is a requirement (`AC-1`…). Its record is that id's ordinary chain, of the format's
  own event types, with the ledger's lines as `ext.accept.*`. The first reading's text stays in force; a later edit of
  the source is named, not applied. `war accept` lists them, and `war ls` leads with one line:
  `acceptance: 12 of 18 PASS; 2 FAIL, 4 no check on main@1a2b3c4`.
  - **Checks are living.** `war accept AC-3 --cmd "<command>" [--file <path>]` or `--agent "<instruction>"` adds one,
    free: a requirement passes only when all its checks do, so adding can only make it stricter. `--drop N` removes
    one, and `--confirm N` keeps one whose `--file` changed. Both are weakenings: they take effect on the blind
    verifier's PASS, and wait or refuse otherwise.
  - **Observed on the integrated branch, by war.** Every live command check runs on the integrated branch's head in
    war's own checkout, detached, when `war ls`, `war done` or `war accept` sees the head or the checks move. A work
    branch never moves the ledger. Output is kept by digest as evidence. A check that reports zero tests run is
    UNKNOWN, never PASS.
- **`war new --release`** writes `kind = "release"` and `[done.ext.accept]`. The document closes only when every
  requirement is observed PASS on the tree being closed. With the verifier on, the blind verifier also judges each
  requirement's text and agent checks against that tree.
- **`[verify] enabled = false`** turns the blind verifier off (FORMAT-2.0 §11, informative). Agent claims are
  UNKNOWN, no plan review runs, and a weakening is recorded and named "without review" instead of judged. On
  by default.
- **The verifier's tokens are counted apart.** The meter says `usage: 182k tokens (verifier 40k)`, and the closing
  event carries `ext.usage.verifier:`, so its cost is measured, not assumed.
- **A finished command takes its leftovers with it.** When a `[done]` or ledger command exits, war ends what it left
  running in its process group. A backgrounded child no longer holds `war done` open on its pipe. Output a process
  outside the group still holds is read for 2 s after the exit; the result is the exit status.
- **A moved bound is recorded and named.** If `[run]`, `[verify]` or `[limits]` of `openwarrant.toml` differs
  between a take's base and the tree `war done` closes, the closing event carries `ext.config.changed` and the reply
  has one line, `config changed: [run] timeout unset → 7200; [limits] deny −"Cargo.lock"`, capped at 200 characters.
  It needs no signature and changes no result.

## [1.0.0-alpha.20] — 2026-12-23

The fixes for Argos 0.8 trial 6. The cheap war arm used 421M tokens against plain's 157M. One session took 1,009
steps, and its context grew to 624K. That session asked `war done` 127 times and never used `war run`. Six of 15
verifier jobs gave no verdict, and one claim FAILed five times in a row, each in a new verifier session. A fresh
session per document, measured on the same run, would have used about 69M tokens in the worker. No bound in this
release is a number the tool picked. Each comes from the document, the evidence, or a budget the user set.

### Added

- **`[run] fresh = true`** (FORMAT-2.0 §11, informative): one document per agent session, never one it wrote. An
  agent's `war new` leaves the document open and names `war run`. Its `war take` of a document it wrote, or of a
  second one, is refused (`take.fresh`) with the same lever. A run takes only its own document. It binds only where a
  run can start, and never a person's shell. Off by default. Plant 441.
- **Reproducers.** A blind verifier's FAIL may carry `"reproduce"`, a shell script that exits non-zero while the
  failure holds. The FAIL reply names it for the worker to run. The script is kept as `ext.reproduce` lines of the
  verifier's `result` event; the Format is unchanged. Before asking a verifier again, `war done` runs the last FAILs'
  scripts. If one still fails, that claim FAILs again and no verifier is called. A script never passes a claim, and a
  FAIL without one goes to the verifier as before. Plant 442.

### Changed

- **`war done --wait <secs>`.** The verifying reply gives how long the job has run, the most it may run, and the
  command that waits for the rest. The caller sets its own wait. Plant 430.
- **A job over a tree the worker has since changed is stopped** when the next `war done` starts one. Its verifier's
  process tree and throwaway checkouts go with it, and the reply says so. Asking again over the same tree joins the
  same job. Plant 430.
- **`war run` waits for its run** (`--wait`; the caller's limit by default). Asking again joins a run still going. A
  caller that waits gets the run in its own checkout when no work is taken there, so there is nothing to merge;
  `--wait 0` runs it side by side in its own worktree. The reply gives how the run ended, the document's state, and
  the run's last paragraph. A run that leaves its document open exits 1 (`run.open`). Everything the run still holds
  is released when it ends. Plant 440.
- **Timeouts name their setting** as the user's budget: `[verify] timeout`, `[run] timeout`, or the document's own
  `timeout`. Plants 420, 440.
- **The plan review's findings are all claims.** The six-finding cap is gone: the findings are the verifier's, and
  the tool does not cut them to a number of its own.

## [1.0.0-alpha.19] — 2026-12-22

The fixes for Argos 0.8 trial 5. The cheap war arm used 707M tokens against plain's 157M and failed 11 checks against
5. The token audit (`keep/argos-pair/v0.8/audit/AUDIT.md`) traced the loss to loops war either drove or failed to bound.

### Changed

- **Outside `owns` is recorded, not refused** (FORMAT-2.0 §11.1). `war done` closes, the reply lists the paths, and the
  closing event holds them as `ext.limits.outside`. `limits.deny` is still refused (`limits.denied`). In trial 5, 14
  `limits.outside-owns` refusals became 14 drops, and the dropped work went unreviewed. Plants 400, 434.
- **The plan review reads dropped documents, and a drop can end the plan.** Dropping the last open document runs the
  review, as closing it does. Each dropped document is named in the packet with the reason given for the drop. A
  plan with no document closed `done` is not reviewed. In trial 5 the CLI wiring was dropped 4 minutes in as
  "implemented", and the last review read 2 of 13 documents. Plant 429.
- **A failed plan review becomes claims, not an open review.** Each finding (at most six) is a `--prove` claim of the
  follow-up, so its verifier judges those findings and nothing new. In trial 5 the open `[done.review]` follow-up
  FAILed 12 times over 3h24m, each time on a new edge case: 177M tokens, a quarter of the run. Plant 429.
- **The verifier judges the claims and nothing else.** A problem outside them goes in its reason as a note, not a
  FAIL. What only exists after the close (its commit, a merge, a tag) is not required: four gate documents had
  FAILed for not naming their own merge commit.
- `war take` names the verifier of a judged document, what it is given and what it judges. In trial 5 the agent ran
  `strings` on the binary to find out.
- The closing `war done` gives the session's context size beside `war run <id>`, read from the harness's own record
  (opencode, Claude Code). Trial 5's one session reached 800K tokens of context, and `war run` went unused.
- `war run`, `take`, `log` and `drop`, and help, outside any repository are 2.0's: `war init` makes a 2.0 repository.
  In trial 5 `war run --help` in `/var/tmp` printed the 1.x `run`.
- `war new` takes `--prove` or `--review` alone as the document's `[done]` (§3.3 asks for one condition of any kind).
- The agent block and the once-per-session `war done` note say that changes outside `owns` are recorded, and that the
  verifier judges only the claims.

## [1.0.0-alpha.18] — 2026-12-19

### Added

- `war run <id>`: one document worked by a fresh agent session, in its own worktree, under its own session id. It
  returns at once; the run's own `war done` closes the document, its report goes to `.git/ow/reports/<id>-run.txt`,
  and the caller's next war command says once that it ended. A run that leaves the document open gives the claim
  back. `[run] argv`/`timeout` configure it; without them the `[verify]` harness and model are used. Refused:
  `run.nested` (a run starting a run), `run.none` (no harness). In Argos 0.8 trial 4 one session did all the work, and
  every step re-read all of it: about 100K tokens a step at the start, 600K at the end. Plant 440.

### Changed

- The agent block names `take --worktree` and `war run`, and says what `war done` compares (the change since the
  take): the facts trial 4's agent spent 14 steps and 2.7M tokens finding out in a throwaway clone. Plant 419's block
  cap is 410 bytes.

### Fixed

- `war done` judges `owns` against this document's own change. A path that, since the take, only commits merged in from
  another lane and named for another document (`<ID>: …`, as `war new`, `war done` and work commits are named) changed, and that this work's own
  commits and uncommitted changes left alone, is that document's: merging another lane in no longer counts against
  this one. A path this work changed outside `owns` is still refused, and named alone. `war take` records the commit it
  took the work at (`ext.take.head:` on `started`); work taken before this falls back to the whole change. In Argos 0.8
  trial 4 the gate document was refused `limits.outside-owns` on a fix document's merged files, and the agent dropped
  and recreated it twice (about 13M tokens). A commit on this work's own line counts as its own, whatever document it names. Plant 434.
- `war check` no longer calls a missing path stale while a document not yet closed owns it (exactly or by glob); once
  that document closes without writing it, the reference is stale again. In trial 4 the plan named the gate's report
  before the gate document wrote it, and the refusal cost a plan rewrite. Plant 436.
- Refusals about who holds or closed the work name the sessions, as the record names them (`<harness>:<id>`):
  `done.which` names the asking session and who holds each document here, `take.held` adds the asking session,
  `work.closed` names who closed it and who is asking, and `done.not-taken` names the asking session. In trial 4 the
  cheap agent, unable to tell who held what, decided its identity was wrong and wrapped war in identity-override
  scripts. Plant 437.

### Changed

- A `war done` that closes its document ends with where things stand: the rows and the `next:` line `war ls` prints,
  at most 8 rows and then how many more. A `done` that does not close prints none. In trial 4 the strong agent called
  `war ls` 20 times, mostly right after `war done` or `war take`. Plant 435.

## [1.0.0-alpha.17] — 2026-12-19

### Fixed

- A repeat `war take`, `ls` or `log` that would say `unchanged (<digest>)` now says how to see it again
  (`ask again or --full reprints`), and a session that asks again right after `unchanged` is given the whole text.
  In Argos 0.8 trial 4 an agent cut its first `war take` short with `| head -5`; every take, ls and log after that was
  `unchanged`, and it looped for 3h37m without reading its document. Plant 433.

## [1.0.0-alpha.16] — 2026-12-19

### Changed

- `war done`'s `[done] run` commands no longer hold the caller past its limit either. They carry on detached like the
  verifier, under the same `done.verifying` reply ("its `run` commands have run Ns"), and the next war command says
  once when they finished. A command whose tree changed while it ran (one that writes a tracked file, or an edit made
  meanwhile) is UNKNOWN, never PASS. In Argos 0.8 trial 3, two `war done` calls blocked 528 s and 600 s on a whole CI
  gate run inline. Plant 431.
- The blind verifier's packet, for a document and for the plan review, lists the assertions and `#[test]` lines the
  change deletes and does not put back in the same file. In trial 3 an agent turned a failing `assert!` into an
  `eprintln!` five minutes before tagging. It is a fact for the verifier to judge, not a rule. Plant 432.

## [1.0.0-alpha.15] — 2026-12-18

### Changed

- `war done` no longer holds its caller past the caller's limit while the blind verifier runs. It waits only as long as
  the call may: about 110 s from a shell, the MCP tool limit over MCP, or `OPENWARRANT_CALL_LIMIT`. Then the verifier
  carries on detached (`war hook verify`), and `war done` exits 2 with `done.verifying`, recording nothing. The next war
  command says once when the verifier has answered, and `war done <id>` again records the verdict without a second run.
  A plan review that outlives its call works the same way: `war done` with nothing held records it. A verifier that
  dies without a verdict is UNKNOWN, never FAIL. In Argos 0.8 trial 2, the strong war arm slept 217 minutes guessing
  how long a backgrounded `war done` would take, against about 65 minutes of actual runs. Plant 430.
- A verifier FAIL prints the verifier's whole reason, up to 600 characters (was cut at 120 in the reply and 200 in the
  record). The trial's agent dug through `.git/ow/verify` to read the rest.
- The default `[verify] timeout` is 600 s (was 300). A release-gate review hit 300 s in the trial; a longer limit no
  longer holds anyone up.

## [1.0.0-alpha.14] — 2026-12-14

### Added

- `war new --prove "<claim>"` (repeat) and `--review` write an `agent` claim and `[done.review] by = "agent"` (FORMAT-2.0 §4.3, §4.4), which the blind verifier judges on the finished tree. Until now only hand-edited headers had them. MCP `war_new` takes `prove` and `review`.
- A session's first `war take` in a checkout prints one line on what `war done` does (runs `[done]` on the change since the take, refuses paths outside `owns`, sends agent claims to the blind verifier). Argos 0.8 trial 1's agent spent 13 minutes on probe documents learning this.
- The plan review: when `war done` closes the last open document, war runs one blind review of everything the plan
  changed, on the finished tree, with the configured `[verify]`. PASS is one line; FAIL exits 1 (`plan.review-fail`),
  lists the findings and opens a taken "Plan review: …" document with `[done.review]`; UNKNOWN is one line and opens
  nothing. `[plan] review = false` in `openwarrant.toml` turns it off (FORMAT-2.0 §11, informative). Plant 429.
- A new worktree of a Cargo repository on 2.0 starts with a warm build dir. `war take/new --worktree` seeds its build
  dir from the main checkout's (third-party units only, hard-linked; members never carried over; an unrecognised
  layout seeds nothing), within 120 seconds (`OPENWARRANT_SEED_LIMIT` seconds to change it), and a failure is one line that never fails the take. `war init` and
  `war upgrade` install a git `post-checkout` hook that runs the hidden `war hook seed` after a plain
  `git worktree add`: silent on success, always exit 0, an existing hook kept and run first
  (`post-checkout.openwarrant-chained`), a `core.hooksPath` outside `.git` named rather than written.
  `openwarrant.toml [worktree] seed = false` turns both off. On a warm Argos 0.8 clone, a new worktree's first
  `cargo test -p argos-host --no-run` compiled 18 units in 482 s seeded against 370 units in 958 s cold.
- A seed hard-links the old layout's build-script executables too (1.x `war admin seed` gains it): they were copied, and were
  most of a seed's bytes (281 MB of 321 MB on that tree). What a build script's run writes is still copied.

## [1.0.0-alpha.13] — 2026-12-12

### Changed

- Plain `war init` in a directory with no `openwarrant.toml` sets up Format 2.0. `war init --format 1`, or any 1.x-only
  option (`--program`, `--ci`, `--vibe`, `-I`, ...), sets up 1.x as before. The TUI's new-repository action keeps 1.x,
  which its readers show; `war evidence eval ordinary` gets the default, as an adopter would.
- `war check` reads stale references in live docs only (OW-878E). It leaves out history (`[check] history` in
  `openwarrant.toml`), generated views, vendored trees, test data and changelogs, and says how many files it left out.
  `war upgrade` names the folders whose finished 1.x records stayed; `war init --format 2` in a repository whose docs
  already hold stale references names those files, so the first `war check` speaks of new work only. A MIME type, a
  filesystem path, a path in another tree, a build output git ignores and a link inside a code span are no longer
  references, and a code span may name a file by its suffix (`tests/x.rs` from its crate's notes). On this repository
  4,075 stale references became 0, and CI checks references again; on a fresh Argos, 97 became 0.
- A git call fed on stdin no longer deadlocks when git fills its output first (`check-attr` over a large tree).
||||||| parent of e817bdb43 (init: the TUI's new repository stays 1.x; changelog)
- This repository runs on Format 2.0. `war upgrade` turned its 136 open 1.x items into `work/*.md` documents and
  kept 29 resolved Warrants and 138 finished tickets in place as history. The 1.x code's tests, corpus checks and plants
  use the 1.x corpus as their fixture, so they run in a disposable checkout after `conformance/as-1x.py view`, which
  restores it as a local commit; with `--pins WAR` it also puts each file a resolved 1.x Warrant pins back at its pinned
  bytes (2.0 work edits that source), for the corpus check and the plants, never for a build. `ci-local.sh`,
  `plant-isolated.sh`, `plant-layouts.sh` and every workflow that needs it do this, and `conformance/plant.sh` refuses
  to run in a 2.0 checkout. `as-1x.py frozen` refuses a change to 1.x
  history, which the view would otherwise mask. Fast and full CI check the 2.0 record with `war check --no-refs`
  (references stay off until 1.x history is out of their scope, OW-878E). The 1.x candidate-acceptance step and the
  Views workflow are retired.
- Per-module line budgets for the 2.0 core replace the flat 3,000-line target (#517). `conformance/budgets/core-lines.toml`
  gives every module of `openwarrant-doc` and `openwarrant-docs` a budget (and `verbs.rs` and `ask.rs` a trim target);
  plant 428 refuses a module over its budget, and a module with no entry.
- The Claude Code plugin is Format 2.0's (OW-ADR-0042, #532 lean surface). It ships the `war mcp` server, one hook and
  two optional skills, and nothing per prompt, per tool call or at the end of a turn:
  - **The context loader** (`.claude/hooks/load-context.sh`, SessionStart on `startup|resume|clear|compact`) puts the
    work document the session holds in front of the agent with no call: id, title, path, `context` pointers and body,
    at most 2048 bytes, a longer one cut at a line naming the file. It runs the new hidden verb `war hook context
    <harness>`, which reads the hook's payload (`session_id`, `cwd`, `source`); after a compaction it also forgets what
    the session was already given, so the next `war take` or `war ls` prints in full. It prints nothing when nothing
    is held, for another session's work, in a 1.x repository, outside any repository, and without `war` on PATH.
  - **Skills**, loaded on demand: `war` (what a work doc is; `new`, `take`, `done`, `drop`, `ls`, `log`, `check`; your
    own verdict and an UNKNOWN never close work) and `war-grill` (grill the user until you hold their whole intent,
    then write it with `war new` and the doc's header and body). Their frontmatter, loaded every turn, is 391 bytes
    together, held to 256 bytes each and 512 together by plant 73 and `cargo xtask skills`.
  - `.mcp.json` runs `war mcp`, the same entry `war upgrade` writes into a repository, so a harness that matches
    servers by command can connect once.
  - Retired: the `openwarrant` skill and its references, `war-spec` (folded into `war-grill`), `war-tickets` (`after`
    orders work; `war ls` says what is next), `war-map`, `war-migrate` (`war upgrade` replaces it) and `war-review`
    (2.0's review is `[done.review]`, judged by the blind verifier `war done` starts); the 1.x hooks (edit guard, stop
    check, prompt brief, task bridge, read annotation, compaction reset); and the repository's copy of the opencode
    annotate plugin (1.x `war init` still installs it from its template). opencode gets no loader yet.
- `tools/upgrade-manifest.py` reads plugin history only up to the last commit whose plugin files are 1.x's, and a unit
  test (`no_file_this_repository_ships_is_a_file_1x_shipped`) fails when a file this repository ships under
  `.claude/skills`, `.claude/hooks` or `.opencode/plugins` is in `crates/openwarrant-cli/src/upgrade/manifest.txt`, so
  `war upgrade` never removes the 2.0 plugin's source. Plants 98, 110, 144, 165, 190, 333, 352, 372 and 374 test the 1.x commands the retired hooks
  called (`war pins`, `war bridge claude-tasks`, `war next`, the `war start` session marker, `war view prime --prompt`,
  `war lane held`, `war admin cleanup --line`, `war admin annotate`, `war admin seen --reset`) directly.

### Fixed

- `war upgrade --dry-run` wrote `.git/index`: its `git status` refreshed the index's stat data as a side effect, so a
  dry run rewrote the index (same entries, new stat data) and touched the git directory. Every git read in `war upgrade`
  now runs with optional locks off (`GIT_OPTIONAL_LOCKS=0`). Plant 405 saw the write only when a minute turned between
  its two listings, through the `..` line of `ls -la .git/hooks`, which is how the full gate's tickets shard caught
  it and the fast gate did not. It now compares every path under `.git` (type, mode, size, mtime) and refuses a
  planted mtime-only change to `.git/index`.

## [1.0.0-alpha.12] — 2026-12-09

### Added

- Format 2.0 importers (#523): Beads, OpenSpec and Spec Kit work as documents. `[[import]] kind = "beads"|"openspec"|"speckit"`
  `path = "..."` in `openwarrant.toml` reads a source in place: its open items show in `war ls`, `take` and `done` work on
  them (a task becomes a `[[done.prove]]` `agent` claim, or a `cmd` where it says ``run `cmd` ``; a Beads `blocks` becomes
  `after`), the duplicate and `owns` checks cover them, and only `refs/ow` is written, never the foreign files.
  `war upgrade --from <kind> [--path P] [--dry-run]` converts once, writing `work/*.md` in one commit. Ids are derived
  from the source ids, so the record stays attached. The 1.x refusals carry over, each naming its rule and writing
  nothing: a custom Beads status, an unmapped type, label or dependency, an unknown field with a value, a dangling
  `blocks`, a malformed task list, a folder that is neither format, an unknown kind. Plant 427.

- `war sign` for Format 2.0 repositories (FORMAT-2.0 §9.2, §9.3): one sitting, one confirmation, one signature. It
  gathers every open document whose `[start] sign` (over its bytes) or `[done] sign` (over the finished tree, once
  nothing else is left) names the signer, shows them on one screen, asks once, and makes one batch commit signed by
  the signer's own ssh-agent through git (`key::<public key>`; the tool never reads a private key). Each document's
  chain gets an unsigned `signed` event with `batch:` and the batch as a parent, so the batch survives the archive
  fold. `--list` signs nothing; with no terminal it refuses unless `--yes`; `--as` picks the signer, otherwise the one
  whose listed key the agent holds. A reader accepts a batch only when it is a parent, is signed by a listed key of
  `by`, and lists exactly that id, phase and hash (`sign.batch-mismatch`). Human only: MCP serves no signing tool.
  Plant 426.

- The docs module (#519, FORMAT-2.0 §12.2, `docs/format/DOCS-MODULE.md`), in the new crate
  `crates/openwarrant-docs`, which the core never depends on. `war docs` refreshes `<!-- ow:gen … -->` blocks in
  tracked markdown: `run=` a command's stdout, `extract=` a declaration and its doc comment (Rust, Python, TypeScript,
  Go), `include=` a section of another file. `war docs --check` writes nothing and fails on a stale block or a changed
  `ow:example`; a missing toolchain or a timeout is UNKNOWN. `war docs --views <dir>` writes a board, a dependency
  graph and a changelog. These commands run only under `war docs`: `war check` and every other verb run none. With
  `[docs]` in `openwarrant.toml`, `war check` also reports `krate::item` and `pkg.func` references that are gone.
  Plants 423-425.

- Outward interop for Format 2.0 (#534): other tools can read OpenWarrant, and what they read cannot change by
  accident. `schemas/format/2/header.json` is the JSON Schema of a document's header (unknown keys allowed; the
  refusals it cannot express are named in its `$comment`), and `schemas/format/2/report/` holds the
  `oh.war/report/v1` envelope, the refusal shape and one schema per verb (`new`, `take`, `done`, `ls`, `log`, `drop`,
  `check`, `questions`, `answer`, `ask`, `init`, `upgrade`), all registered in `schemas/format/registry.json`.
  `docs/format/INTEROP.md` is the page for an integrator: documents, state, the record with plain git, and MCP, with
  examples that run. Plant 422 validates every conformance header, each verb's real `--json` and every event in a real
  record, runs the page's examples, and pins the header schema, the report schemas, the tool lists of `war mcp` and
  `war mcp --all` and the event grammar under `conformance/format-2/interop/`: it fails on a removed key, tool,
  parameter or event type, a type change or a newly required field, unless `conformance/format-2/interop/VERSION` is
  bumped in the same change.

- The lean surface (#532), for Format 2.0 repositories. What a model is given on every turn is capped by plant 419:
  `war mcp` serves `war_ask` and `war_prompt` in 842 bytes of tool list (was ten tools in 5,890) and one line of
  instructions; `war mcp --all` adds the verbs for a harness with no shell; the agent block is 310 bytes and points at
  the CLI. Lines that told the model how to work are gone from the block, the MCP text, help, refusals and
  `war questions`. No forced polling: `war ask --wait <duration>` and `war_ask`'s `wait` block as long as asked, up to
  the harness's limit on one call (`OPENWARRANT_CALL_LIMIT` sets another), by default close to it; a reply that limit
  forced says how much is left; `--resume <qid>` (`resume`) replaces `--wait <qid>`, and `--timeout` and
  `timeout_secs` are gone. `[start]` and `[done]` take `timeout = "20m"` (FORMAT-2.0 §4.8) for their commands and the
  verifier. The meter: `war done` prints `usage: 182k tokens, $0.41, 14m (budget 2M tokens)`, and
  `war ls --usage` the same per taken document, from Claude Code's, Codex's or opencode's own record and the
  verifier's reply, never an estimate; only `budget.hard = true` refuses (`budget.over`; UNKNOWN when unread). Plants
  419-421.

- Question routing (#515): every question a worker session would ask goes to one orchestrator, and the answer
  comes back. `war_ask` (MCP) and `war ask` store a question (text, options with descriptions, the recommended
  option, `for = "any"|"human"`, the asking session and its work) under the common git dir and wait for the
  answer, saying "no answer yet" before a harness's timeout (`--wait <id>` resumes). `war questions` (and
  `war_questions`) lists the pending questions of every live worker, the mode on its first line and one block
  per question within 200 bytes of overhead; `war answer <id> <number|label|text>` answers. `openwarrant.toml
  [questions]`: `answered_by = "owner"|"orchestrator"` (an agent answers `for = "human"` only with `--owner`),
  `auto_after` (off by default; the recommended option, recorded as automatic, never for `human`), and
  `capture = false`. A dead asker's questions are dropped. Answers on a work item are appended to its document
  under `Decisions:` at the next `war done`, in one commit; nothing else enters the record or the tree. Native
  capture, installed into the repository by `war init --format 2` and `war upgrade` (which also removes it):
  Claude Code's `AskUserQuestion` hook answers natively (`updatedInput.answers`; `war_prompt` serves
  `claude -p --permission-prompt-tool`), opencode's plugin replaces the `question` tool, and Codex's
  `request_user_input`, Gemini's `ask_user` and Antigravity's `ask_question` hooks return the answer in the deny
  reason (Antigravity within its 30 s default, else "asked; the answer will arrive"). Capture routes only while
  an orchestrator is alive, never the orchestrator's own questions, and never touches user-level configuration.
  Daemon liveness: opencode's server is asked over loopback (`/api/session/active`, `/api/session/<id>`) on the
  ports its own process listens on; Antigravity's language server when its address and token are in the
  environment; elsewhere UNKNOWN still holds. Plants 415-418.

- The blind verifier (FORMAT-2.0 §4.4.1): `war done` spawns the command in `openwarrant.toml [verify] argv`
  (`timeout` in seconds, default 300) for a document's `agent` claims and `[done.review] by = "agent"`, once per
  `done`, after every command passes. It runs in a throwaway worktree under the git common directory, removed
  after, with harness session variables, `SSH_AUTH_SOCK` and `SSH_AGENT_PID` removed, and gets only a packet on
  stdin: the document, the capped diff from the take's base, the deterministic results and the indexed claims.
  Its JSON verdict is recorded as `result` events `by: verifier`; malformed output, a nonzero exit, a timeout or
  a missing claim is UNKNOWN. A PASS is reused by (claim, tree). Unconfigured, such a condition is UNKNOWN with
  one line, `no verifier: set [verify] argv in openwarrant.toml`, and an agent review no longer reads as
  `waiting`. Inside the verifier `war new`, `take`, `done` and `drop` refuse (`verify.read-only`).
  `war init --format 2` and `war upgrade` write a default `[verify]` when `claude`, `codex`, `opencode` or
  `gemini` is on PATH (`OPENWARRANT_VERIFY_DETECT=off` skips it). Plants 409-412.
- `war upgrade [--dry-run] [--keep-signing]` (#512; also `war admin upgrade` in a 1.x repository): one commit
  from any 1.x repository (the 2026-09 scaffold, alpha.7, alpha.10/11) to Format 2.0, asking nobody anything.
  `openwarrant.toml` becomes `[project]` (name, namespace, `format = 2`) plus `[signers]` from
  `docs/authority/allowed_signers`, every dropped table named; the agent block becomes the 2.0 block, owner text
  outside the markers kept and a 1.x `AGENTS.md` template recognized by digest; open tickets and unresolved
  Warrants become `work/*.md` (tests and gate argv as commands, other items and obligations as `agent` claims,
  lanes as `owns`, dependencies as `after`, similar titles with `distinct`), never with `sign` unless
  `--keep-signing` and keys; finished records stay as history; hook, skill and plugin files are removed only
  when their bytes are a version 1.x shipped (`tools/upgrade-manifest.py`). The commit is the user's, hooks
  run, never signed; a dirty tree is refused except an interrupted upgrade's own changes; a second run says
  `already on format 2`. Plants 404-408, on synthetic fixtures under `conformance/fixtures/upgrade/`.
- In a 2.0 repository `war --help` no longer lists the unbuilt `sign` verb.

- `crates/openwarrant-doc`, the Format 2.0 reader (#517, stage 1 of the 2.0 core): parses and validates a
  `+++` TOML document, keeping unknown keys on a rewrite; evaluates `[start]` and `[done]` conditions to PASS,
  FAIL or UNKNOWN (`ci`, `sign` and `review` are UNKNOWN until the record exists, and a performer evaluating its
  own `agent` claim is refused with `prove.self-evaluation`); mints Crockford ids; refuses id, slug and `owns`
  collisions and similar intent (Jaccard over normalized tokens, above 0.6) unless `distinct` is set. The nine
  cases in `conformance/format-2/` now run in the workspace tests.
- The record, leases and derived state (#517, stage 2): `refs/ow/<id>` event chains of empty-tree commits,
  appended by compare-and-swap with retry and folded into `refs/ow/archive` on close (every event kept
  byte for byte; unknown lines kept); results keep a digest and at most 20 tail lines; PASS reuse keyed by
  (command, tree) under the common git dir; `work/<id>` taken atomically, under a lease keyed by harness and
  session and held by the nearest harness process found in `/proc` (Claude Code, opencode, Codex, Gemini CLI,
  Antigravity; daemon-hosted sessions are UNKNOWN and hold until #515; a plain shell gets a timed lease; a
  removed worktree ends one); `sign` conditions verified with `git verify-commit` against `[signers]` and the
  covered blob or tree; the seven §7.1 states derived in the documented order, never stored. An `after`
  dependency that was superseded follows its successor (`superseded-by:`); a dropped one keeps its dependents
  blocked, and the derived state names it (`blocked on OW-BBBB (dropped)`). Git is driven by subprocess. Seven new
  conformance cases derive states from a record.
- The verbs an agent uses (#517, stage 3). A repository is on 2.0 when `openwarrant.toml` says
  `[project] format = 2`; `war init --format 2` writes that and a 6-line agent block in `AGENTS.md`. There,
  `war --help` lists only `new take done ls log drop check init sign upgrade` (`sign` and `upgrade` are a later
  stage). `war new` refuses duplicates and overlapping `owns`, writes `work/<slug>.md` through `toml_edit`,
  commits it and takes it in one call (`OW-XXXX taken`); `war done` checks `owns` and `limits.deny` against the
  tree as it was when the work was taken (grouped, at most 10 names, the full list in a report), runs `[done]`
  with PASS reuse, records a `result` event per condition and closes in one call (`OW-XXXX done`), or names
  the failing condition with its last 10 lines, the UNKNOWN one (exit 2), or what it waits on; a performer is
  refused on its own `agent` claim. `war ls` derives states and ends with one `next:` line; `war log` reads the
  archive; `war drop` closes with a reason; `war take` prints the document's body and `context`. A repeat
  `take`, `ls` or `log` in one session prints `unchanged (<digest>)` (`--full` reprints). `war check` validates
  every document and reports stale `path`, `path:line` and `path#heading` references, on by default. `war mcp`
  serves `war_new`, `war_take`, `war_done`, `war_ls`, `war_log` and `war_drop` with the CLI's bytes, and no
  signing tool. A 1.x repository is unchanged: `war take`, `log` and `drop`, and `new` or `ls` with a 2.0-only
  flag, refuse there naming `war upgrade`. Plants 400 to 403.

### Changed

- `crates/openwarrant-doc` reads each open document's record once per verb (`war ls` and `war take` read
  it twice before), parses `war new`'s header once, and shares one `+++` header split between the reader and the
  header rewrite. An `after` id with no record here blocks by its own name, also when it is the successor of
  a superseded id. Replies and exit statuses are unchanged; an unwritable report is `report.io`.

## [1.0.0-alpha.11] — 2026-12-05

### Changed

- `war init` writes only what differs from the defaults (#496): `schema` and `[project]`. No `[preset]`, `[roles]`
  or `[perform]` (and no UNKNOWN-spend comment) unless asked for: `--vibe`, `--team`, `--regulated` or
  `war admin preset`. No `[preset]` table now means the built-in `vibe` preset for every repository, old ones
  included: `war done` claims an unclaimed item itself, and `war check --pr` and `war sign release` use vibe's
  values (they used the team's). Repositories that want the stricter rules choose `war admin preset team`. A new
  repository needs `[perform] allow_unmetered = true` before `war perform` runs. Configs that carry the tables
  load and behave as before. `war admin preset none` removes `[preset]` (back to vibe); `--no-preset` is a no-op.
- `war init` finds opencode beyond the repository's files (#496): `$XDG_CONFIG_HOME/opencode` (default
  `~/.config/opencode`), an `opencode` executable on `PATH`, or `OPENCODE` / `OPENCODE_SESSION_ID`.
- Byte-stable output (#493): the same corpus state prints the same bytes, so a reprint after compaction matches and the
  cached prefix holds. Claim ages and times left are bucketed and never seconds (`claimed by runner (<15m ago)`,
  `free in 30m`, `2h`, `3d`; ages round down, times left round up); `view prime --json` and the ticket rows no
  longer list a claim's `lease_until` (every command of its holder renews it; `--verbose` keeps it). Plant 380 runs
  every everyday command and four MCP tools on one scratch corpus with the clock moved and another `TMPDIR`, and
  requires identical bytes.
- Closing a ticket runs every check that evaluates the ticket itself (#500). A Format 1.0 ticket's `CHK-` record with
  `evaluates <the ticket's alias>` was skipped by `war done <ticket>` and by the tick that closes the last item, and a
  failing one let the ticket close. Now a failing or UNKNOWN one refuses, with nothing ticked; a pass over an unchanged
  work tree is kept and not run again (OW-ADR-0038's cache); `war done --dry-run` lists the check.
- `war done --dry-run` evaluates the enforce gate read-only (#497) and prints `would refuse: <rule> (<file>)`
  (or `(UNKNOWN)`), with `would_refuse` in JSON, in place of `enforce: not evaluated in a dry run`. The
  comparison that finds an unseen change runs in memory: no notice, tip, manifest or stamp is written, and
  the post-command look for changes is skipped for any `--dry-run`. A change another clone pushed through a
  claims remote is not fetched by a dry run, so it is not judged. `war done` itself is unchanged.
- The cached prompt prefix stays put (#494). Of the files a harness caches behind every request (`AGENTS.md`,
  `CLAUDE.md`, `.claude/`, `.mcp.json`, `.opencode/`, the MCP tool list), only `war init` and `war admin agents-md`
  write; no ordinary command does (plant 377 hashes them through a scripted session). `war mcp --describe` no longer
  prints a tool count; the server instructions and the default tools' descriptions are shorter (`tools/list` 5,828 to
  5,664 bytes, initialize 1,348 to 1,195), with both held to a budget in plant 370. `war view prime` keeps its stable
  text free of corpus state: the lane recipe a lane's mere existence adds now comes after the state line. A resumed
  `war start --worktree` no longer rewrites `.claude/settings.local.json` when its bytes are unchanged.

### Added

- `war init --dry-run` (and `--json`) lists every file it would create or modify, with the `openwarrant.toml`
  text, and writes nothing; a refusal a real run would raise is `would refuse: <rule>` (#496).
- A long `[tickets] done_test` goes on in the background (#492). `war done` waits for it at most
  `done_test_background` seconds (default 90, under Claude Code's 120 s Bash timeout; `0` turns it off), then answers `running (<id>), war done <target>
  again for the result` (`ticket.check-running`, nothing ticked); when the command's last run took longer, at once.
  The run is detached (`war __done-test-run`), holds the `build` slot, renews the leases of the claims its caller held on the ticket while it runs, outlives the call and writes its result
  whole. The next `war done` (or MCP `war_done`) reports it: a pass ticks, a fail refuses with its last lines, still
  running is the same line. A run whose process is gone without a result is UNKNOWN (`ticket.check-lost`). Two
  calls at once start one run; a result counts only for the tree it started on; a cached pass stays instant.
  `war done --dry-run` says whether it would run in the background. `war evidence run <slot>` inside a process
  holding that slot runs at once (`OPENWARRANT_SLOT_HELD`). Plant 381; plant 370 holds both answers to 120 bytes.
- FORMAT-1.0 revision 5, accepted 2026-12-04 (OW-ADR-0041, #498): claims are coordination outside the record. §11.2 moves
  `work.claimed`, `work.claim_reclaimed`, `work.claim_stolen` and `work.released` to the local event store beside
  the claim store (§11.3, never committed); only the close (`work.item_done`) and the rest of the record are
  journalled. A reader still reads claim events in existing journals, forever. Conformance cases 464 to 469; the reference tracker writes claim events to the local event store.
  `war` already behaves this way since alpha.10.
- A plan format for agents (OW-ADR-0040, #495): one Format 1.0 document per release, `docs/plans/<name>.md`
  (`profile: plan`), with `## L-<name> · lane` records (paths, `depends_on`, items) and `## CHK-<n> · check`
  records (`run:` the test, `evaluates` the items). `war plan lane apply <plan>` makes every lane, one ticket per lane
  with the plan's items and each check as that item's test, in one call (`--dry-run` writes nothing; applying again
  adds only what is missing). `war check` and `war plan lane apply` refuse a check with no test, an item no check
  evaluates, overlapping lanes and dangling ids (`plan.*`); `war check` warns `plan.drift`. `war plan lane show <plan>
  [--lane <name>] [--json]` prints `oh.war/plan/v1` (schemas/format/records/plan.v1.json). `war start --lane` adds
  one pointer, `plan: <path>:<line> (L-<name>)`. The lane recipe in the agents-md block and `war view prime` is now
  the plan workflow.

## [1.0.0-alpha.10] — 2026-12-03

### Added

- `war admin seen --reset` drops this session's seen record (#484). Claude Code's `SessionStart` hook (matcher
  `compact`) and opencode's war-annotate plugin (`session.compaction.ended`) run it, so the first call after a
  compaction is full, not `unchanged`. `war admin cleanup` prunes records untouched for over 7 days.
- MCP `war_context` takes `history`, as `war context --history` does.
- `war done --dry-run` prints `would refuse: lane.outside-paths (N files; first: <dir>/…)` for a lane item with changes outside its paths, from the same read-only judgement and with no report file, and `enforce: not evaluated in a dry run` where the enforce gate could refuse.
- `war admin annotate <path>...` and a post-tool hook for Claude Code (`PostToolUse` on
  `Read|Grep|Glob`) and opencode (`.opencode/plugins/war-annotate/server.js`, written by `war init` where
  opencode is configured): one line added to the agent's own read or grep of a governed file (an
  ADR's rule in force, a resolved pin, a path outside the lane, a path another workspace claims),
  nothing for any other file (#478).
- ADR amendments as records (OW-ADR-0039, #451), in the ADR's own file: record lines under an
  `## Amendment N` heading (`status:`, `date:`, `supersedes am-2`, `partly_supersedes am-7`)
  and a `## Current rule` with `built_from am-…`. Without record lines, the heading's words
  are read ("accepted 2026-11-07", "supersedes amendment 2").
  - `war context <ADR>` gives the current rule, then the accepted amendments in force newest
    first, then proposed ones marked; superseded, rejected and withdrawn amendments (and base
    text an amendment replaced) are `[S]` stubs named in the Cut. `--history` gives all in
    date order; `<ADR>#am-N` gives one amendment and what it supersedes.
  - `war check`: `adr.amendment-status-inconsistent` and `adr.current-rule-stale` (errors),
    `adr.oversize` (warning, in-force text over 16 KB). Silent on ADRs without amendments.
  - `war admin migrate adr-amendments [<ADR>] [--apply]` drafts the record lines and a
    `## Current rule` stub from the headings; a dry run by default.
  - The agents-md block says to read an ADR with `war context <alias>`.
  - Measured on HPR-ADR-0015 (2,489 lines, 165,633 bytes, 18 amendments, unannotated): the
    alias went from 427 bytes (one stub, nothing in full) to 15,594 (newest in-force
    amendment that fits, am-16, in full; am-2 named as superseded by am-15); the path went from
    15,320 bytes of base text (heading "Decision (proposed)") and am-1–7 stubs to 15,643 of the
    same in-force view. Its newest amendments (17 and 43 KB) exceed the budget alone, so its
    `## Current rule` is what makes the default view whole; `adr.oversize` says so.

### Fixed

- One cargo build dir per checkout (#474). A `CARGO_BUILD_BUILD_DIR` shared by
  worktrees let a build link another worktree's crates (cargo names a workspace
  member's artifacts by its path in the workspace and trusts mtimes): a stale link
  or a spurious `cannot find function`. `{worktree}` in `[resources.env]` is now the
  checkout's own name; use `"{common}/openwarrant/build/{worktree}"`. `war admin
  seed` records the workspace members; `war start --worktree` seeds a new
  worktree's dir with the third-party dependencies only, hard-linked. `war admin
  doctor` (`resources.shared-build-dir`) and the `env:` line of `war start` warn
  of a dir two live checkouts share; `war admin cleanup` removes the dirs of gone
  worktrees. The seed reads cargo's new build-dir layout too, and carries nothing
  over from a layout it does not recognise (cargo 1.100+ carried members over).

### Changed

- `war status --verbose` in a repository with tickets and no Warrant, requirement or objective: 971 B, was about 3.3 KB. The Official block is one line each, the score is one line (`war admin score` has the table and next steps), and the line pointing at `--verbose` is gone.
- `war init` writes a 24-line `openwarrant.toml` (one-line comments, no per-key prose) and prints 4 lines (430 B, was 901 B): what was created, the one way to start tracking work, the name and namespace, and the preset.
- `war start` hands over pointers, not record bodies (#476): a block of at most about ten lines
  after the ticket, `path:line — id: what it says` for each rule that governs it (what the ticket
  implements, what constrains that, an ADR's `## Current rule`; the same records `war context
  <id>` selects), `item <id>: <test>` or `no test` for each open item (the rows of `war done
  --dry-run`), and the lane's or ticket's owned paths. It replaces the `## Records` section,
  which pasted each record whole up to 6,144 bytes.
- A repeat `war start`, `war context` or `war status` by the same agent session in the same
  checkout prints `unchanged (<digest8>)` for each part it already gave, and for a part that
  changed only the lines that went (`- `) and came (`+ `); `--full` reprints (#477). The record is
  kept by harness session id (`CLAUDE_CODE_SESSION_ID`, `OPENCODE_SESSION_ID`, `CODEX_THREAD_ID`,
  `OPENWARRANT_SESSION_ID` and the others `war` reads for usage) under
  `<git common dir>/openwarrant/seen/`, never tracked. With no session id nothing is ever elided.
- Stable text first, state last (#477): `war start` prints the ticket, pointers and closing line
  (no timestamp, absolute path or per-checkout id), then the claim line and `work in <path>`;
  `war view prime` drops its time and puts the counts and the open list (claims, ages) after the
  stable text; `war status` puts what the records say before who asks. The `work in` line is now
  the last line of `war start`, not the first.
- `war start --json` is compact, and drops what the answer says twice: the brief's markdown, the
  packet's citation list, the empty packet fields, a manifest digest that repeats
  the revision, and the items' and checks' own records in `context.projection.markdown` (`items` and
  `pointers` name them). 6,185 bytes became 2,401 in plant 370's session, under the issue's 4,096. In
  `oh.war/task-context/v1` the dropped fields are optional (`records`, `diagnostics`,
  `applicability`, `payload_sha256`, `coverage`, `supplemental_sources`,
  `qualification_established`, the last still sent); `war_start` over MCP is unchanged.
- `war done [<id>] --dry-run` lists what `war done` would run and nothing else (`item <id>: <test>`, `at close: <done_test>`, with `(passed on this tree, cached)` when the clone holds a pass for the tree as it is). It runs, claims, ticks and writes nothing, and is refused where `war done` is refused before it runs anything. The lane recipe in `war view prime` and AGENTS.md says so.
- A refused claim is one line (`war start` on a held ticket): `claimed by <holder> (<workspace directory>), free in <time>; then war admin claim <id>`, 270 bytes before and about 105 after. The `(formerly <old rule id>)` suffix is gone from every message (the rule id stays in `--json`), and `since <time> (<ago>)` is gone from holder names.
- `war view show` ends its `## Checks` with `at close: <done_test>`, so each item's test and the test that runs at close are one block; under the `vibe` preset it no longer prints the `## Official` block for an unofficial ticket (the `official` field stays in `--json`).
- Two plants hold the context cost (#467, #479): `370-context-budget` fails when an everyday command prints more than its byte budget (`start --json` is held to its 4,096 target and a repeat `war start` to 400), and `371-grep-head-to-head` scores a fixed grep path against a war path on calls and carried bytes (bytes printed times turns remaining, over 100 turns). Today war wins all three of its questions.

Agent context cost (Argos v0.7.0 pair round; bytes printed, a throwaway repository with
tickets and two lanes, `1.0.0-alpha.9` before, this branch after):

| output | before | after |
|---|---:|---:|
| `war plan --help` | 8,426 | 3,211 |
| `war create` (lane item) | 162 | 35 |
| `war start --lane` | 434 | 433 |
| `war start --json` | 10,050 | 6,187 |
| `war status` | 449 | 449 |
| `war status --verbose` | 6,501 | 4,264 |
| `war view prime` | 1,094 | 1,608 (the lane recipe, +514) |
| lane-outside refusal, 500 planted files | 13,077 | 390 |

- One output cap for lists in messages (#460): grouped by directory (`vendor/ladybird/** — 850
  files`), at most 10 names then `… and N more`, the full list in
  `.git/openwarrant/reports/<run>.txt` named in the same line. First used by
  `lane.outside-paths`, which also names the likely fix (`git checkout -- <dir>` when the files
  are only reformatted, or `war plan lane widen`), and by the merge-conflict file lists of `war go`.
- `war view prime` and `war admin agents-md --block` carry a six-line lane recipe when a lane
  exists or `openwarrant.toml` has `[lanes]` (#461). A block keeps it on rewrite.
- `war status --verbose` prints the corpus tables only when Warrants, requirements or objectives
  exist; a repository with only tickets and lanes gets the brief (#463).
- `war create` prints `<id>  <title>  (lane <x>, <n> items)`; the rest only with `--verbose` (#466).
- Short help: one plain line per subcommand, no design-document references; the global options
  are described once, in the footer of `war --help`; `war plan` lists the everyday commands
  first (#456).
- `war start --json`: host instruction files (`AGENTS.md`, `CLAUDE.md`) are named by path and
  digest, not inlined in `result.context`, and checklist-only section records are dropped (#455,
  this part only).
- The done gate runs per ticket (OW-ADR-0038, #459). An item tick runs only that item's own
  test, and with none ticks at `claimed`; the tick that closes the ticket (its last item, or
  `war done <ticket>`) runs `[tickets] done_test` once, beside the items' own checks, and a
  failure refuses the close. An item whose least tick is `observed` still runs it.
- A `done_test` pass is kept under the git common dir by command and work tree
  (`openwarrant/done-test/`), shared by every worktree; an unchanged tree says
  `default passed at <run>, tree unchanged` and does not run it.
- The close names what `done_test` alone stands for: `N of M items have no test of their own;
  done_test is the only evidence` (#462).
- Claim, release, steal and usage events go to `openwarrant/events/<id>/journal.jsonl` under
  the git common dir, never the tracked journal (#453, #454): `war start` leaves no diff, and
  no absolute path or session id reaches a tracked file. Estimates and usage read both;
  claim lines already committed stay and are read.
- Done rides in the work's branch: closing a ticket on a branch other than the default one
  keeps it out of `ready` elsewhere, and refuses a claim naming the branch, until the branch
  is gone (#453).
  Within its lane it counts as done: the lane's next item is ready and `war start --lane
  <x> --worktree` resumes it in the lane's worktree, on top of that branch. A ticket outside
  the lane (`--depends-on`, a lane `--after`) still waits for the merge: its worktree is cut
  from the default branch, which does not have the work yet.
- `[lanes] cleanup` defaults to false. With `cleanup = true`, `war lane new` ensures one `cleanup`
  ticket (not a lane) after every work lane, with a 3-line checklist (OW-ADR-0037 amendment, #465).
- `war init` names the project from the git remote, then Cargo.toml, package.json or
  pyproject.toml, then the directory, and says which; the namespace comes from that name. It writes
  only the keys that differ from the defaults. `war admin config --effective` prints the full
  configuration; existing full files load unchanged (#464).
- `war plan frontier` lists the ready tickets. `war check` reports ticket records the loader set
  aside (`ticket.alias-mismatch`, duplicates) and no longer warns `corpus.empty` for a repository
  that has tickets, nor names a missing `docs/warrants` (#452).
- `war admin doctor` names tickets still in `docs/tickets/` (for example from `war admin import
  table`); `war admin migrate` moves them to `docs/work/`. The agents-md block names `docs/work/`
  (#455).

- `war start` settles usage only for the claim its own worktree holds (a cursor per session
  and workspace), so parallel agents sharing a session id no longer write into each other's
  tickets (#457).
- `war start` on work it did not claim is refused, naming the holder, the lease and the
  workspace. An expired claim, or one whose workspace is no longer a worktree of the clone,
  is taken by `war start` (journalled `claim_reclaimed`), and `war view tickets` shows it as
  `(expired 26m ago)` or `(workspace gone)` (#458).

## [1.0.0-alpha.9] — 2026-11-21

### Added

- Lanes (OW-ADR-0036): `war lane new <name> --paths <glob>… [--for <who>] [--after <lane>]`,
  `war create … --lane <name>` (last in the lane), `war start --lane <name>` (its next ready
  item, claimed with the lane's paths), `war lane widen <lane> <glob>` (journals
  `lane.widened`). A lane is a work item marked `war.lane: true`, listed in `requires`.
  `war check` refuses lanes that overlap while running at the same time (`lane.overlap`);
  `war done` on a lane item refuses a file changed outside the lane's paths since the claim
  began (`lane.outside-paths`), naming each, before any write. A lane whose items are all
  done is done; an item that `depends_on` a lane waits for all of it.
- `war.for` on any item, and `war status --ready --for <who>` / `war view ready --for`.
- `war plan frontier` and `war status` list each lane, its next item, and the joins.
- MCP: `war_start` takes `lane`; `war_status` and `war_ready` take `for`; `war_create` takes
  `lane` and `for`.
- The plugin's edit guard denies an edit outside the paths of the lane whose item you hold.
- FORMAT-1.0 Appendix D registers the `war` prefix (proposed with OW-ADR-0036).
- Resources (OW-ADR-0037), in `openwarrant.toml` `[resources]`: `[resources.env]` (`{common}`
  is the git common dir) goes into every `war`-made worktree's Claude settings and
  `.openwarrant/env`, named in the brief; `war admin seed` builds once in the main checkout
  and records the revision, and `war start` says when it is stale; `war run <slot> -- CMD…`
  holds a build slot (`[resources.slots]`, default 1), names the holder while it waits,
  takes over a dead one, exits with CMD's code, and is UNKNOWN on an unreadable slot;
  `max_worktrees` refuses one more (`resources.worktree-limit`), naming the idle ones.
- A lane's items share one worktree (`war start --lane <l> --worktree`, or `--worktree
  <item>`).
- `war cleanup` (`war admin cleanup`): dry run by default; `--apply` removes finished managed
  worktrees and merged, unclaimed `war-go/*` branches. `war done` on a lane's last item and
  the plugin's Stop hook say at most one line about leftovers.
- `[lanes] cleanup = true` (default): `war lane new` ensures one `cleanup` lane after every
  work lane, with docs, architecture and resource passes; `war lane new --reuse <path>…`
  writes `war.reuse` (not critical), named in the lane brief.
- `work.usage` reads opencode: `OPENCODE_SESSION_ID`'s session and its subagent sessions,
  summed from opencode's SQLite database through a read-only `sqlite3`, with a per-session
  `seq` cursor. Unreadable is `"unknown"` with the reason; opencode's `cost` is recorded
  as the provider's unverified figure. Shown by `war status --usage` like Claude Code and Codex.

### Fixed

- A parent whose `part_of` child is done, but not all of them, now reads `in_progress` in
  `war view warrants`, `view prime`, `view show`, the web UI and the model, not `open`
  (FORMAT-1.0 11.1; plant 340, conformance case 446).
- `war context <item>` of a ticket with no Intent section now includes the ticket's REQ's
  constraints within the preset's depth 2; `--depth` and the budget still bound it (plant 341).
- `war admin cleanup --apply` removes worktrees on a host that hides same-user processes. Where the
  process probe is UNKNOWN, a clean, merged, unclaimed managed worktree nothing in which
  (`.git` aside) changed for `[resources] idle_after` (`Nh`/`Nd`, default `24h`; `0` turns it
  off) is idle, and the row says so (`activity unknown; idle 3d, past 24h`); one with a
  newer file is kept, naming it (plant 352).
- `war claim` and `war start` no longer panic inside a pid namespace whose session leader is
  outside it: the claim's session is `local-session:UNKNOWN`, which matches only by worktree.

### Changed

- FORMAT-1.0 revision 4 (OW-ADR-0035: masters, the ladder, `w-` and `d-` ids) is accepted,
  after its 7-day review. alpha.8 shipped it as proposed.

## [1.0.0-alpha.8] — 2026-11-14

### Changed

- `war context <work item>` gives by default the work, the records it links (requirements,
  constraints, decisions, obligations) and its parent's intent: the `agent.min` preset,
  now depth 2 with the step `parent-intent` and a 16000-byte budget. Completed sibling
  phases, rejected options and specification frontmatter are left out. Any other target,
  `--preset agent` and `--full` keep the depth-3 walk. FORMAT-1.0 §10.3 and §10.4 say so
  (revision 4, OW-ADR-0035); conformance cases 311 and 312.
- With no `OPENWARRANT_ACTOR` and no `[project] performer`, the actor is the agent harness
  the environment names (Claude Code, Codex, opencode, Gemini CLI, Cursor), else `claude`.
  `war start` says where the name came from, and `war start` and `war done` agree on it. A
  whole-Warrant claim taken in this checkout under such a name is refused with the remedy
  `war done <id> --as <holder>`.
- Agent text says to close work the first time its test passes, before docs or lint polish
  (the `[tickets] done_test` command when set), instead of "your last test run".
- The speed budget at 10,000 Warrants: `war view ready` 100 ms and `war next` 150 ms
  median (owner decision; 84 and 123 ms were measured at 9,800 tickets). `claim` stays at
  50 ms.

### Fixed

- A remote claim read while another clone moves its ref (a renewal, a reclaim, a release)
  is read as the ref now is, instead of UNKNOWN `work.claim-remote-unreachable` with
  `git cat-file <sha>: bad file`. The read lists the ref, then fetches it by name, which
  brings the ref's commit at fetch time; the commit listed never arrived. The move is
  established by listing the ref again; a ref that moves on each of three reads stays
  UNKNOWN, and nothing is claimed. Plant 102 hit it once under load; plant 321 moves the
  ref through a git shim.

- Plant 52's real-budget check no longer fails on a machine busy with other work. The
  budget is wall-clock time and its limits are unchanged: a row within its limit passes
  at any load, and a row over it fails when the one-minute load average stayed at or
  under one runnable task per CPU while the budget ran. Above that it reads UNKNOWN,
  neither failed nor passed.

- Tickets kept as masters (`[tickets] layout = "work"`), where they differed from
  `docs/tickets/`:
  - A compile after a gate run no longer stales the run's receipt. The views of the
    masters (`docs/ROADMAP.md`, `docs/HISTORY.md`, `docs/pages/`) are projections, and
    the evidence tree rule now skips them wherever the repository has a `docs/work/`.
    A verdict read `unknown` in `war plan impact` for that reason.
  - A file a person keeps beside a master (`docs/work/<id>/design.md`) is bound to a
    receipt, as one in `docs/tickets/<id>/` is. Every top-level `.md` there was taken
    for the ticket's own document.
  - `war add`, `done`, `note`, `start` and `plan promote` on a `w-` id rebuild that
    ticket's lines of `docs/generated/llms.txt` and its parents'. They rebuilt every
    ticket's, because the id was tested as `t-` only.
  - Reading them costs less. Which file of `docs/work/<id>/` is the document, and
    that it is a ticket's, is settled from one listing of the directory and one reading
    of the file, across threads; it was a listing and two readings, one master after
    another. A document the ticket cache holds unchanged is not opened at all. The
    lists of Warrants (`war create`'s duplicate check, `war view next`, `war view
    warrants`) no longer parse a ticket kept as a master to learn it is no Warrant, and
    the duplicate check opens none it has already read. At 9,800 masters, a warm `war
    view ready` opens no document (it opened none before either, after reading each
    twice to find it), and `war create` opens none where it opened each about five
    times. One listing per master directory remains, which `docs/tickets/` does not pay.
  - `war create` in the work layout takes as long as in `docs/tickets/`: at 9,800
    tickets (debug build) about 210 ms in each, where masters took 340 to 440 ms. What
    follows a create (the next line, `.openwarrant/next.md`) now reuses the duplicate
    check's reading for a master too; it read every ticket again. Listing a directory of
    documents sorts by file name once, not by comparing whole paths: about 100 ms of the
    Warrant list's walk of `docs/work/` at 9,800.
  - One master directory with two documents claiming its id is refused by name
    (`format.document-duplicate`) and the other tickets are still listed. It emptied
    the whole list.
- `tools/scale/synth-corpus.sh --tickets` accepts the `w-` id `war create` prints in
  the work layout.

- `war host` is a function of its request again: since `docs/work` became opt-in, every
  `war` asked for the working directory and looked up from it for `openwarrant.toml`
  before it knew its command, which the full gate's purity check refused. That search is
  now made by the first `w-` id a command asks about. A one-second plant
  (`79-host-startup.sh`) runs on every change to the entry point; the full `79-host.sh`
  was selected for those pull requests and cut by the time cap each time.
- `war status --ready` and `war status --next` no longer slow down with the number of
  tickets the way they did. At 9,800 tickets `ready` took 2 to 4 seconds and now takes
  about a tenth of a second; the answers are the same, row for row. What changed: who
  waits on a person and whose scope conflicts are asked only of the tickets that can
  answer other than "ready"; whose claim is whose is read once, not once per ticket; an
  epic is found in a set rather than by scanning every ticket per ticket; each directory
  entry is stat'ed once, not twice; `next` no longer opens every ticket to list the
  Warrants kept elsewhere. `OPENWARRANT_READY_REFERENCE=1` reads the ready set the old
  way, for comparison.
- `war add`, `done`, `note`, `start` and `plan promote` rebuild the acted-on ticket's
  lines of `docs/generated/llms.txt` and its parents', not every ticket's. `war done
  --reopen` now refreshes the index at all: it left a reopened ticket shown as done.
- The duplicate check of `war create` reads only the register entries that are not
  already listed tickets. It read every entry's file, one per ticket ever created here,
  and looked each up by scanning every ticket.
- Commands that build the model (`war start`, `war context`) read HEAD once, and only
  when a document has a check. They ran `git rev-parse HEAD` once per ticket document:
  about 19,600 processes for one `war start` at 9,800 tickets.
- After `create`, `start`, `done` and a release, the line naming what is next,
  `.openwarrant/next.md` and the index refresh share one reading of the tickets instead
  of reading every ticket once each. After a create that reading is the one its
  duplicate check made, plus the new ticket.

### Added

- `war admin migrate` carries a directory ticket's tests, KPIs and milestones
  (`atoms/30-checks.md`) into the master as `CHK-<name>` and `M-<item>` records, as
  `war plan add` writes them into a document. It does so only when the ladder reads
  the same parts from the document as from the atom; otherwise the ticket stays where
  it is (`migrate.parts`), naming the first part that differs. Before, every ticket
  with parts stayed.

- `war create --part-of roadmap/<phase>` puts new work under a phase of the Roadmap
  master (`docs/work/roadmap/roadmap.md`). A phase the Roadmap does not declare, or a
  repository with no Roadmap, is refused (`ticket.part-of-phase`), naming the phases
  there are. `docs/ROADMAP.md` now lists a ticket kept in `docs/tickets/` under its
  phase too; it listed only masters there, and every other ticket as "Unphased".

- `conformance/plant-layouts.sh [PLANT.sh ...]` runs the battery, or the named plant
  files, once per ticket layout (`tickets`, `work`), each in its own clone of HEAD, and
  reports per layout. `conformance/plant.sh --layout <layout>` (`OW_PLANT_LAYOUT`) runs
  one. A plant that is about one layout pins it with `plant_layout <layout> "<reason>"`,
  and `plant-layouts.sh --pins` lists the pins. The plants name a ticket's files through
  `tk`, `tk_ids`, `tk_docs` and `tk_journals`, so each holds in both layouts; plant 297
  covers the runner.

- `war done` checks by default. `[tickets] done_test` names the repository's own
  test; a plain `war done` runs it, once per call, on anything no check of the
  ticket's own applies to. A pass ticks at observed (`ticked at observed: default
  passed`); a failure (`ticket.check-failed`) or a run that could not finish
  (UNKNOWN, `ticket.check-unknown`) ticks nothing. A ticket's own check takes
  precedence, an Order still waits for its signer, and `war evidence go` runs the
  default in the node's worktree before it lands. A pass is reused instead of
  rerun only for the same ticket, command and bytes (HEAD, tracked differences and
  new unignored files). `done_test_timeout` bounds the run in seconds.
- `war init` records the test it detects as `done_test` and says so in one line;
  several build systems are joined with `&&`, and `npm ci`/`npm install` are left
  out. `war init --done-test ["<command>"]` sets or replaces it in a repository
  already set up. Deleting the line turns it off. `--program` and `--no-preset`
  record nothing unless asked.
- **Upgrade note:** an older `war` refuses a repository whose `[tickets]` table has
  `done_test` (`tickets.config`: unknown field). Upgrade every `war` that reads the
  repository before the key is set, or delete the line.
- `war done` that finishes a ticket ends with `next: <id> <title> (`war start
  <id>`)` when something is ready (JSON: `result.next`); MCP `war_done` says the
  same. `war status` names the first two ready tickets under `Ready:`, and
  `war view prime --ready` prints the ready rows alone.
- `.openwarrant/next.md`, an untracked per-worktree file for harnesses that load
  instruction files (opencode `instructions`; docs/INSTALL.md): the brief of the
  work the acting agent holds, else the ready rows, within 6,144 bytes. Rewritten
  on create, start, done and release; removed when nothing is held or ready;
  listed in the clone's `info/exclude` and outside every dirt check.
- Byte budgets under test: `war done` naming the next ticket within 320 bytes and
  bare `war status` with ready work within 640. `tools/measure-tokens.sh` prints
  both, `war view prime --ready` and `next.md`.
- FORMAT-1.0 revision 4, proposed (OW-ADR-0035, `status: proposed`; the editor
  accepts it): new items are masters `docs/work/<id>/<id>-<slug>.md` with `w-`/`d-`
  hash ids, `spec` and `roadmap` are the only fixed ids, human numbers are display
  ordinals, and work orders and documents stand on one four-tier ladder (§4.6).
  `war check` refuses a document `type` that is not its derived tier
  (`format.type-tier`), a `kind` that disagrees with the id
  (`format.kind-mismatch`), a second Roadmap, and the master `spec` beside
  `SPEC.md` (`format.document-duplicate`). Built-in profiles `design` and `guide`.
  `war context` ranks a higher tier first within a distance. Corpus cases 069,
  070 and 174-177.
- `war compile` writes the views of the masters in `docs/work/`: one page per
  document (`docs/pages/<id>.md`), the open work orders by Roadmap phase
  (`docs/ROADMAP.md`) and the closed ones (`docs/HISTORY.md`), numbered from
  `docs/generated/numbers.tsv` or shown by id. Nothing is written for a
  repository without masters. `conformance/views.toml` lists `docs/pages/**`.
- The work layout (now the default; see Changed): with `[tickets] layout = "work"` (or
  `OPENWARRANT_TICKET_LAYOUT=work`), `war create` writes a master,
  `docs/work/<w-id>/<id>-<slug>.md`, with its journal and check output beside
  it, and the daily commands, the shared register, the duplicate check, the
  merge driver, `done_test`, `.openwarrant/next.md` and the ticket cache read
  it as they read a `t-` ticket. An older `war` refuses a repository that
  sets the key. `war create` and
  `war plan new` take their id on one path; `war plan new` now refuses a
  likely duplicate too (`--force`), and a work order another worktree holds is
  listed as elsewhere. A reopened ticket is announced again. Plants 293, 295.
- `war admin migrate` (without `--corpus`) moves tickets kept outside
  `docs/work/` into it as masters: ids kept, `git mv`, `--dry-run` prints the
  plan, and anything with a recorded act, a signed or verified tick, a
  resolved pin or a live claim is named and left in place. Plant 294.
- The generated views (`docs/ROADMAP.md`, `docs/HISTORY.md`, `docs/pages/`)
  are no entries of the document index, so one `war admin compile` is a fixed
  point in a repository with masters.
- Shared work: a new ticket reaches every worktree of the clone at once.
  `war create` (and `war plan new`) registers the id under git's common
  directory, so an id is one ticket's across the clone, and `war status`,
  `prime`, `ready`, `next` and `tickets` list a ticket this checkout has no
  file for, marked `elsewhere`. `war start` on one writes its document here;
  the `war-ticket` merge driver merges one ticket added on two branches item
  by item, and covers `docs/work/`. With `[claims] remote` the ticket is also
  `refs/openwarrant/tickets/<id>`, read by other clones once per `remote_ttl`;
  a remote that cannot be read is UNKNOWN. Two tickets under one id are
  `ticket.id-collision`. Plants 290 and 292.
- `war create` refuses a likely duplicate (`ticket.duplicate`), naming the
  open ticket, its holder and where it lives; `--force` (MCP `force`) creates
  anyway. Two creates of one title at the same instant leave one ticket. A
  done ticket never blocks. Plant 291. Existing scripts that create two open
  tickets with one title need `--force`.
- One work order, one place. A claim records its repository, origin URL, worktree,
  branch and base commit, and `war start` prints them as the brief's first line
  (`work in <wt> (repo <name>, branch <b>, from <commit>)`), once; Mission Control's
  claim detail shows it, and the JSON of `war status <id>` and `war status --next`
  carries it, their text does not. `war start`,
  `war done` and `war note` on work you hold from another worktree are refused
  (`work.other-worktree`) naming it (another actor's claim is still refused by its
  holder's name); claiming for another actor in a checkout where you
  hold live work needs `--here` (`dispatch.here`); `war start hpr:t-...` is refused (`work.other-repo`)
  naming that repository, its pin and where to work. Plant 260.

### Fixed

- The "Native performer controls" workflow (Linux and macOS) compiles the views
  before it runs, as fast CI's plants job does. It had failed on every run since
  views left pull requests (2026-11-07): its positive control is `war check
  --generated`, which reported seven drifted views. All 21 performer controls
  passed throughout. On failure it now prints the end of each log, and its path
  filter includes `conformance/views.py` and `conformance/views.toml`.
- Plant 45's timing probe closes the tickets it makes in this repository
  before removing them. Removing the files alone left their announcements in
  the clone's shared register, so a second run in the same checkout was refused
  `ticket.duplicate`; the full gate saw that as 62-battery-env's unequal totals.
  Fast CI now selects 62-battery-env when 45-tickets.sh, 62-verifier.sh, or the
  ticket, MCP or verifier code changes: a changed plant file can match a rule
  of `plant-map.toml`.
- A read verb no longer rewrites `.git/index`. `git diff <commit>` against the
  working tree refreshes the index when a tracked file's stat data moved, and
  `GIT_OPTIONAL_LOCKS=0` does not stop it. The gate's observations already read
  through a private copy of the index; the source basis of a check (since
  `done_test`), the journal's and `war check --changed`'s diffs, the ledger's
  and the live notice's did not. They now read through the same private copy,
  so the answer is unchanged and the index keeps its bytes; `git status` reads
  take no optional lock. The control behind plant 69 touches a tracked file
  first, so the write happens every time instead of on a timing, and shows
  that unguarded git does rewrite the index.
- From the first field report on alpha.7 (a project with a roadmap, a spec and
  one single-file delivery Warrant):
  - `war check run <alias>`, `<alias>/<CHK-id>` and `<CHK-id>` run the checks of a
    Format 1.0 Warrant the ticket loop does not hold (`docs/warrants/<alias>.md`
    or a master in `docs/work/`); they were refused with `check.nothing`. Runs
    are kept in the Warrant's own state directory. No item is ticked and no
    disposition is set.
  - A Format 1.0 Warrant `part_of: <PREFIX>-PHASE-<N>` is a member of that phase
    in `war plan roadmap` and `war status --verbose`, and `roadmap.unassigned`
    names its document instead of a `manifest.toml` it does not have. The
    relation is now in such a Warrant's contract digest, as a legacy
    `[[roadmap]]` ref is: one authorized on an unreleased build with that line
    in its frontmatter needs a new authorization. No released version could
    authorize a single-file Warrant.
  - `check.source-stale` no longer follows a passing run with no edit. A check's
    source basis leaves out records about other work: another document's
    journal and check output, and other Format 1.0 work documents. A tick, a
    receipt or a new ticket is not a source change; an edit to any other file
    still is.
  - `war start` prints the records its task packet selects (what the work
    implements, what constrains it, the obligations that evaluate it) under
    `## Records`, whole while the brief stays within 6,144 bytes; one that does
    not fit is a line, and the cut is said. Nothing the packet does not select
    is added, and the instruction files are not repeated.
  - Work `part_of` a roadmap phase waits on the phases that phase depends on,
    directly or through another, while they hold open tickets: it is out of
    `war view next`, `war view ready` and `war start`, reads `waits on
    PP-PHASE-3`, and `war start <id>` on it is refused (`ticket.blocked`).
    `war view show` prints the phase's title for `part of`.
  - `war start` says once when the actor is the built-in default name, and
    names the harness when the session is another one's (`--as codex`). The
    name itself is unchanged; `--as`, `OPENWARRANT_ACTOR` and `[project]
    performer` add nothing.
  - `war done <ticket>` raises an item ticked earlier at claimed when the
    checks it just ran cover it, without running them again, and otherwise
    says it stays at claimed.
  - `war view show` prints a Format 1.0 ticket's document path, one line per
    check with the items it evaluates, and no `atoms/30-checks.md`.
    `war view prime` says `Also open, not taken by \`war start\``.

- `war create` no longer slows down as tickets pile up. It rebuilt every ticket's block of
  `docs/generated/llms.txt` after each create, reading every ticket; it now adds the new
  ticket's block alone, and `--part-of` reads its parent rather than every ticket. A child
  of a parent the index shows `done` still rebuilds the tickets' blocks, since the parent's
  own line can move. The passes that judge every ticket's state (`war admin compile`,
  `war check --generated`, the index refresh of `add`, `done` and `note`) look children and
  blockers up in maps built once instead of scanning every ticket per ticket.
- `war view ready` reads HEAD and resolves the repository root once, not once per ticket.
  At 9,800 tickets it started `git rev-parse HEAD` about 9,400 times per run.
- New ticket ids lengthen as the store grows, as documented. The count that sizes an id
  saw only directory tickets, so a store of single-file tickets kept four-digit ids at any
  size. Both encodings are counted now, from the directory listing alone.
- `war authority` no longer reports an I/O error for a signature `ssh-keygen` rejects
  before reading its input. The verifier's early exit broke the pipe the proposal was being
  written to; the exit status now decides, and the answer is `authority-signature-invalid`.
- The release workflow's IR parity step no longer fails when main's committed views lag the
  masters. Each host compiles in a scratch worktree, the two hosts' `WAR.json` digests are
  compared with each other, and resolved Warrants' digests with the committed files.

- The managed AGENTS.md block again tells agents to run `war start` before reading
  anything else and not to read `docs/tickets/` directly. The shorter wording from #406
  named the directory as an alternative, and in the adoption study agents on that build
  read ticket files about four times as often, roughly 90k tokens per task.
- `war start --worktree` on a `docs/work/` master looked for a `manifest.toml` and
  refused it as uncommitted; it now checks the master's document, and refuses one
  edited since the base commit, as it does a single-file ticket.
- Two `runtime_capture::protected_executable` tests failed on GitHub's `ubuntu-26.04`
  runners, where `/usr/bin/true` links to a multicall coreutils binary that the
  sealed-descriptor check rightly refuses as linked. The tests now use the real
  file and call it as `true`. The check itself is unchanged.
- MCP `war_start` always delivers its complete required context packet in both
  structured content and a text fallback. `json: false` cannot discard required
  rules. Claim-only replies and other tools keep their terse presentation.
- The war skill and MCP instructions use the Ticket/Warrant/Order model and
  explain failed checks, required context, questions and human-signature handoff.
- CLI and MCP record checks share one route for native work at every level,
  legacy records and work read in place. Native Ticket/Warrant/Order IDs now
  receive their actual record checks over MCP.
- MCP report outcomes mark failed or unavailable checks with the tool error
  flag while retaining their named verdicts and diagnostics.
- `war init` and `war admin agents-md --block` wrote the openwarrant block into a
  `CLAUDE.md` that already imports `AGENTS.md` (`@AGENTS.md`), so Claude Code read it
  twice. Such a `CLAUDE.md` now gets no block, a copy written before is removed, and
  `war admin doctor` warns `doctor.agents-block-duplicate` until it is.

### Changed

- **New work is a master in `docs/work/`.** `war create` writes
  `docs/work/<w-id>/<id>-<slug>.md` with its journal beside it, the layout `war plan
  new` already used. Tickets in `docs/tickets/` stay valid and are worked where they
  are; `war admin migrate --dry-run` shows what moving them would do, and `war admin
  migrate` moves them (ids kept). `[tickets] layout = "tickets"` (or
  `OPENWARRANT_TICKET_LAYOUT=tickets`) keeps writing `docs/tickets/<t-id>.md`. The whole
  plant battery passes in both layouts (`conformance/plant-layouts.sh`).

- Who may answer a question follows the ladder (OW-ADR-0034, superseding OW-WAR-0069's
  human-only rule below an Order): on a Ticket or a Warrant, any actor except the
  asker (`question.own`), recorded with its kind; on an Order, signed text, an
  intake question or `--needs-human`, a person (`question.agent`). With no
  `docs/authority/roles.toml`, a person is whoever is at a terminal with a git
  identity and in no agent session; a register still decides when there is one.
  `war plan answer --as` is optional.
- `war admin mcp` serves seven tools by default (`war_create`, `war_start`,
  `war_done`, `war_status`, `war_check`, `war_context`, `war_note`), with the
  CLI's folds as arguments: `war_status` takes `next`, `ready` and `view`,
  `war_start` takes `claim`, `war_done` takes `release` and `reopen`. The
  default `tools/list` is 4,904 bytes, down from 32,530. `--all` (or `[mcp]
  tools = "all"`) serves all 42 tools. Input schemas are flat and each
  description is one line.
- Other MCP replies use the CLI's terse text: a finding reads `refused (rule):
  ...`, and a nonzero exit ends `exit N, verdict`. `json: true` (or `[mcp]
  structured = true`) returns the `oh.war/report/v1` envelope.
- The AGENTS.md that `war init` writes is 3,157 bytes, down from 9,775. It
  links `docs/agents/legacy-warrant-workflow.md`, which now holds the full
  rules. The managed pointer block is shorter, and so is this repository's
  AGENTS.md.

### Added

- Questions find their answerer (OW-ADR-0034). `war plan note <id> --ask "..."`
  (`--blocking`, `--needs-human`, `--recommend`) asks of the holder of the parent
  work, else the dispatcher, else the creator, else anyone; `war plan note <id>
  --answer Q-001 "..."` answers. The party sees it at the top of `war status`, in
  `war status --next` with the answer command, in `war view prime` and in Mission
  Control; the asker hears the answer once, on its next `war` call or `war start`.
  Both travel as W3 notices, across clones with `[claims] remote`. MCP `war_note`
  takes `ask` and `answer`. Ticket questions live in `docs/questions/<id>/`.
- The formal path reads a single-file Warrant: authorize, evidence record,
  verify, resolve, compile, check, status and pins take `docs/warrants/<alias>.md`,
  with its state in `docs/warrants/<alias>/`. Its contract digest covers the
  document's exact bytes, so an edit after authorization lapses it
  (docs/design/one-format.md).
- `war plan new <title>` writes a master, `docs/work/<id>/<id>-<slug>.md`,
  with a merge-safe hash id (`w-<hex>`). The slug is cosmetic: the item is found
  by id and renaming the file moves no digest. `--format legacy`, `--preset`,
  `--parent` and the old spelling `war new` still write a manifest and atoms;
  `--format 1.0` still writes `docs/warrants/<alias>.md`.
- `war plan expand <id>` moves `docs/warrants/<id>.md` into its directory
  beside its state, byte for byte: the same id and contract, so its signatures
  stand.
- `war done` journals the work session's usage as one `work.usage` event, read from
  the harness's own local record: Claude Code's transcript
  (`CLAUDE_CODE_SESSION_ID`) or Codex's rollout (`CODEX_THREAD_ID`). Only usage
  numbers are read, from what was appended since `war start` marked the session; a
  session with no readable record is journalled `"unknown"` with its reason, never 0.
  `war done --usage <file|->` reports it instead; `[usage] record = false` turns it
  off. Provider data, unverified: it gates nothing.
- `war status --usage` (and `--json`, `oh.war/usage/v1`): recorded tokens by ticket,
  actor, model and day. Mission Control shows each claim's tokens and recent work in
  Watch, and a Usage view in Records. Dollars only from `[usage.prices]` with
  `prices_as_of`, as `~$ est., prices of <date>`, and `STALE` past 90 days; cache
  tokens are priced only with their own rate.
- With `[claims] remote`, every view sees claims held on other machines:
  `war status`, `war view ready`, `next`, `prime`, `tickets` and Mission
  Control show the holder, workspace and lease, marked `elsewhere` (`REMOTE` in
  Mission Control), and ready work never includes them. Read at most once per
  `[claims] remote_ttl` seconds (default 30); a remote that cannot be read is
  `UNKNOWN` (`work.claims-remote-unknown`), never free. No remote, no network.
- `war init --claims-remote <REMOTE>` sets `[claims] remote`, on a new or an
  existing repository. docs/TICKETS.md has a "Two machines" how-to.
- `tools/measure-tokens.sh` measures what war's own words cost an agent.
  Tests and plant 230 fail if the default `tools/list` grows past 6,400 bytes
  or the init AGENTS.md grows past 4,000.

### Fixed

- A change pushed to the default branch from one clone now reaches the claims
  it concerns in another clone, once, on that clone's next `war` call, even
  when the first clone held no claim watching it.

### Changed

- Views are written on main only. Pull requests carry masters; fast CI refuses
  one that adds or edits a view (`views.pr`) or touches a resolved
  Warrant's projection (`views.record`), and checks the views compiled fresh in
  a scratch worktree. The Views workflow compiles and commits them to main
  with a deploy key, appends new ids to an append-only number index, and
  reports `views: not published` until the owner's setup (docs/STORAGE.md) is
  done. Fast CI also runs on `merge_group`. One list: `conformance/views.toml`.

## [1.0.0-alpha.7] — 2026-11-07

### Added

- `war status --json` (`single_file`), `war status --verbose` and `war plan
  frontier` list single-file Warrants and Orders.

- The MCP tool `war_create` takes `sign`, as `war create --sign` does.

- `-I` is the short form of `--interactive` on all six commands. `-i` stays
  `--item` on `create`.

- `--interactive` on `init`, `create`, `start`, `done`, `status` and `check`. A
  caller with no terminal, or under `--json`, is refused by name and never
  prompted.
- `war status --next`, `--ready` and `--view`, `war start --claim`, and `war done
  --release` and `--reopen` are the commands they fold, envelope included. The
  old spellings keep working. A retiring top-level spelling says so on stderr at
  a terminal, or anywhere with `OPENWARRANT_DEPRECATIONS=warn`; a pipe sees
  nothing. `docs/COMMANDS.md` has a parity table, and a test holds it to the
  command tree.
- `war init --ci` writes one opt-in workflow running `war check --changed` and
  the repository's tests on each pull request. `--test` names the tests;
  otherwise they are found from what the repository holds.
- `war create --sign` makes an Order, one document like the other levels.
- `war check`, `war status`, `war view show` take a single-file Warrant's alias,
  and `war view next` lists open single-file and read-in-place work under
  `elsewhere`.
- Work across repositories (`docs/INTERFACES.md`). `[repos.<name>]` names a
  submodule or sibling, and a pin is read from its gitlink, a `pin` field or
  `Cargo.lock`. `war context hpr:CL-step` and `war view prime hpr:t-abc` read from
  the other repository's objects at that commit; what can't be read is UNKNOWN.
  `war create --depends-on` holds an item out of `ready`, and prime says *done
  upstream, not pinned here* until the pin moves. `war done` warns on a Ticket and
  refuses a Warrant or an Order. `war check` counts open clauses and flags late
  ones, `--clauses` runs them, `--record` writes `docs/interfaces.lock`, and
  `war status` shows drift in one line. `--change breaking|compatible --clause`
  makes a change request, and `war plan impact` lists claims on both sides. Notices
  follow the pin, and reach other clones through `refs/openwarrant/notices`.
- `war plan types add interfaces` adds an `interface` document type: numbered
  clauses two sides build against, each saying how it's verified, with an open
  value declared `tbd` or `tbr`. `docs/INTERFACES.md` shows it.
- `war view prime --prompt <text|->` and the plugin's UserPromptSubmit hook put
  the brief of the item a prompt names in context before the first turn. A
  prompt names an item by id, a capital code (`T8`), a double-quoted phrase or
  its whole title, through the lookup `war start` uses. Several matches add one
  line and no brief (on the first prompt only); none adds nothing, nor does a
  Warrant you hold. It reads, claims nothing, stays within 6,144 bytes with any
  cut declared, adds the same brief once a session, respects `[tickets]
  session_start = false`, and a hook failure never holds a prompt.
- `war admin agents-md --block --ready <N>` lists up to five ready Warrants in
  the block of an `AGENTS.md`, for a harness with no prompt hook. Only running
  it refreshes the list: `war` never does so by itself, a plain `--block` keeps
  it, and `CLAUDE.md` gets none. `--ready 0` removes it.

- Live updates to running agents, on one machine (t-3c16c W3): `war start` keeps
  the claim's source manifest beside it, every `war` write and `check --changed`
  compare it with the default branch, and the affected agent's next `war` call
  prints one line, once (`notes` under `--json`). `war start` then prints only
  what changed and records it as seen; `war view prime` keeps the line until
  then. `war plan impact` names the claims a change reaches. See
  [Tickets](docs/TICKETS.md#when-something-changes-under-you).
- `war done` holds a change and a widening to the item's level (t-3c16c W3).
  A Ticket warns and closes. A Warrant is refused until the change is seen and
  held, then runs its trigger on the new state; a widening of its `paths`,
  `x.tools` or `x.commands` since `war start` is flagged and journalled. An
  Order is held the same, and a widening or a change to what was signed is
  refused until a human signs a new revision. What cannot be read answers
  `UNKNOWN` on a Warrant or an Order and warns on a Ticket. An approval's
  statement now binds what the item declares; an item that declares none reads
  as it did, and an approval of one that does goes stale once.

- `war create --test "<command>"`, repeatable, and `tests` on MCP `war_create`:
  a Warrant can be given its test in the command that makes it. It is the same
  `## CHK-…` section `war plan add --test` writes, and `war done` runs it and
  finishes the work only on a pass. A test that cannot be written is refused
  before anything exists. Not with `--legacy` or `--records`.
- Any ticket can declare the tools and commands its work may run, as well as
  its paths: `war create --path 'src/**' --tool Read --command 'cargo test'`.
  `war start` turns them into session permissions. They never change how a
  ticket ends, and none declared means no limit.
- `war context` answers what used to end in a refusal, so an agent no longer
  falls back to reading a whole file (`oh.war/unit-context/v1`). A long
  document gives its units that fit, ranked, with every cut declared. A unit is
  named as `COMBAT.md#friendly-fire`, and `## Heading {#id}` keeps that id when
  the heading is reworded. Words (`war context "friendly fire"`) and code paths
  find the units that match, locally and with no model. `--strict` refuses a
  cut and `--full` gives everything. An explicit `--budget` still refuses as
  Format 1.0 section 10.3 says, until that text changes.
- `war context` keeps its compiled graph under the git common directory: on
  this repository a repeat call takes about 170 ms instead of 6 s or more.
  `OPENWARRANT_NO_CACHE` turns it off.

### Changed

- A notice now reaches a claim that depends on, or cites, an item in another repository
  (`hpr:t-abc`), as it did for a clause. So a Warrant that depends on one now holds at
  `war done` until the change is seen, then until the pin holds it.

- `war plan promote` adds a field in place and writes no document: a sign-off
  item, so the work is an Order, or with `--test` a test, so it is a Warrant.
  The id stays. Drafting a directory Warrant from a ticket, which is what it
  did before, is `war plan new --from <ticket>`.

- `war init` no longer writes `schemas/`: the schemas are in the binary, and an
  archive of a repository with no copy retains the binary's pack.
  `war init --schemas` writes a copy, on a new repository or one already set up.

- Bare `war status` is a few lines of counts: the SAS revision, Warrants,
  open tickets, ready work, acts awaiting a signature and blocking questions.
  On this repository, 37,841 bytes to 180. A figure that cannot be read prints
  `?`, says why on stderr and exits 2. `war status --verbose` is the old
  output, byte for byte; `--json`, `--timeline`, `--pending` and `war status
  <id>` do not change. A script that read the projection from bare `war status`
  needs `--verbose`.
- `war view prime`, `war view tickets` and the terse `war status` read all work
  through one list (`crate::work`, `docs/design/one-view.md`). An item's level,
  Ticket, Warrant or Order, is derived from its fields and never stored. `prime`
  marks a non-default level (` · Warrant`) and adds one line counting open work
  outside the ticket store; `war status` adds `Open by level:`; `--json` rows
  carry `level`. `war view warrants` now lists single-file Warrants, which no
  list showed before.

### Fixed

- `war done <ticket> --check` was refused with `ticket.check-nothing` when the
  ticket's test came from `war plan add <ticket> --test`. As docs/TYPES.md says,
  that test applies to every item, one added later included.

- `war create` printed `created docs/tickets/t-xxxx/` for a document at
  `docs/tickets/t-xxxx.md`. It prints the document's path.

- The AGENTS.md `war init` writes teaches the six commands and the three levels,
  and no longer `war note`, `war add` or `war claim`.

- A finished Order never reached its signer. `war done` on one with a signature
  item was refused and ticked nothing, and no list named it. It now ticks the
  agent's items, runs any test, records the note, leaves the signature open and
  exits 0, saying `t-x waits on a person: \`war sign t-x/i-y --ssh-sign\``.
  `ticket_state` reads `awaiting_signature`. `war sign --list`, `war status`,
  `war view next` and the signing queue name it, and the signature closes it. A
  failing test queues nothing, and an agent still cannot tick the signature.

- `war plan add` on an Order put the new item under the signature milestone,
  which made an agent's work a person's. It now goes with the other items.

- A note from Mission Control on work held in a worktree was written in the app's own
  checkout, on another branch, and the holder never read it, while the form promised
  its next `war` command. It is now written in the holder's workspace, on a ticket or
  any of its items, and the form names the commands that show it. An answer now says
  plainly that it reaches a worktree only once it is merged across.

- Dispatch's detached launcher failed with `[go] allowed_acts = "declared"`, which
  writes no session files and so left no directory for `.openwarrant/start.log`. The log
  is a session file now, so it's no longer committed with the work or counted against a
  worktree. A generic harness given by path no longer makes the path the claim's actor.

- `war view tickets --type change-request` was refused as an unknown type.

- Only ids starting `CL-` were picked out of a ticket's text as clauses to watch across
  repositories. Any `name:id` is now looked up in what the interface declares.

- `war done` could disown its own claim. With no harness session variable set,
  `war start` in one terminal and `war done` in another read as two holders,
  and `war done` answered that nobody held the work. With no named session,
  the worktree now decides. A named session still decides by its name.

- A single-file ticket's own sections, such as `## Design notes`, reached no
  brief: `war start`, `war view prime` and the prompt hook showed only its
  preamble, so an agent never saw them. In the adoption study this failed the
  same two items in both reps, each a false completion. Every section now
  reaches the brief. An approval of a ticket with such a section goes stale
  once, because its statement now covers that text.

- A claim whose `git push` to the claims remote timed out no longer says
  "nothing was claimed": the push may have landed. It stays UNKNOWN
  (`work.claim-remote-unreachable`), says the outcome is unknown, and says how
  a claim that landed clears: a retry from the same session, or its lease
  running out. Timed-out ref deletes and lease renewals say the same.

## [1.0.0-alpha.6] — 2026-11-05

### Added

- **Mission Control preview (`war tui`)**, not a finished workspace. This entry
  first described it as finished; what follows is what shipped.
  - `Pane::Observe` (`o`): Herdr agent lists and transcripts, read over Herdr's
    Unix socket (`~/.config/herdr/herdr.sock`), fleet and worktree counts, and
    the open questions list work. Token and dollar figures are fabricated
    constants, not telemetry. `LEASES: fresh` is a fixed label: lease, scope and
    collision details do not show, and there are no writer heartbeats. "Critical
    path" only means priority 0 or 1. Milestone bars are not progress: a
    phase's Warrant counts as done unless the roadmap lists it as open work.
  - `Pane::Orchestrate` (`O`): batch SSH signing works (`[s]`). Create,
    dispatch and answer do not work from the TUI, and its list of models
    launches nothing. Use `war create`, `war start --worktree` and
    `war plan answer`.
  - The no-Herdr fallback pane does not work.
  - Terminal-only guard (`tui.no-tty`), zero signing key material in UI memory, strictly shelling out to child `war sign --ssh-sign` processes.
- Herdr client (`openwarrant_cli::herdr`): reads agents and transcripts from a
  running Herdr, default session only. Herdr is optional.

### Changed

- An agent finds and closes the work it was asked for without lookups, under
  any harness. The adoption study (2026-10-29) traced Claude Code and opencode
  (DeepSeek V4.1 Flash, GLM 5.3 Flash) sessions spending two to three turns on
  turning "do item T8" into a ticket id, and reading MCP answers twice.
  - `war start`, `war done`, `war view prime`, `war note` and the other ticket
    commands take words of a Warrant's title or labels where they took an id:
    `war start T8`, `war start monthly budget`. Open Warrants are searched
    first; words that fit several are refused `ticket.ambiguous` with each id,
    and words that fit none `ticket.unknown`. MCP: `target` (or `ticket`, `id`).
  - The MCP tools refuse a parameter they do not know (`unknown field`, naming
    the ones they take) instead of ignoring it: an ignored `ticket` made
    `war_start` take the next Warrant instead of the one named.
  - A ticket tool's MCP text is what the CLI prints (a brief in Markdown, `done
    t-x (n/n)` in one line); the `oh.war/report/v1` envelope stays its
    structured content. A `war_start` answer drops from about 5 KB to the 3 KB
    brief, a `war_done` from about 800 bytes to one line.
  - In a linked git worktree the default actor is the performer named for its
    worktree (`claude@w2`): agents side by side in worktrees share the claims,
    and under one name the second resumed the first one's Warrant as its own.
    `--as` and `OPENWARRANT_ACTOR` still name the actor outright.
  - `war_answers` says it is for a Warrant's stages; a light Warrant's answers
    are its notes, which `war_start` already shows.

- The ticket loop an agent runs is two calls, and what it reads is only the
  work it takes. The adoption pilot (2026-10-22) measured alpha.5's loop at 47%
  more tokens than a plain `CLAUDE.md` for the same items: the agent read the
  backlog three times over (`war view prime`, `war next`/`ready`, `war context`)
  and ticked each item with its own call.
  - `war start` takes the next ready Warrant whole and prints its brief: the
    description, the open items, every note, what it depends on, and the
    command that closes it. Holding one already, it prints that one again, so an
    interrupted session resumes. `war start <id>` takes that one. The worktree
    and harness launch (M15) is `war start --worktree <id>`. MCP: `war_start`.
  - `war done <ticket>` ticks every open item in one write, or none: each is
    judged as an item's done is (claim, blockers, checks, least tick), and an
    item that fails refuses the whole. `war done` with no id closes the one
    Warrant you hold (`ticket.nothing-held`, `ticket.several-held` otherwise). A
    note is one note on the Warrant.
  - `war view prime` is one line per open Warrant (progress, who holds it, what
    it waits on) and done work by id; `war view prime <id>` is one in full, now
    with a Format 1.0 ticket's journal notes. On an 11-Warrant repository:
    20,736 bytes to 1,576.
  - `war view ready` and `war next` print one line per ready Warrant with
    `war start <id>`, not every item (4,481 and 7,778 bytes to 282 and 558);
    their JSON keeps a row per item.
  - The managed block, the AGENTS.md template, the plugin's skills, the MCP
    instructions and the docs teach `war start` / `war done`. Plant 186 holds
    prime, ready and start to a byte budget.
  - Fewer turns for the same work: the instructions say to run `war start`
    with the first look at the code and to close with the last test run
    (`<tests> && war done --note "..."`, which closes only when they pass).
    Run alone, both work as before, as do `war claim <item>` and
    `war done <item>`.
  - On by default (`[tickets] session_start = false` turns it off): the
    plugin's SessionStart hook runs `war view prime --session`, which shows
    the agent the Warrant it holds (a resumed session needs no call to find
    it), or the open list and how to take the next. With nothing open it
    prints nothing and the hook adds nothing.

## [1.0.0-alpha.5] — 2026-10-20

### Added

- **OpenWarrant Format 1.0, draft 3 (revision 2)** (`docs/format/FORMAT-1.0.md`):
  checks and KPIs, tick levels, specifications, profile data and ASCII
  headings. The conformance corpus has 206 cases; `war` and the independent
  Python reader pass every one. OW-ADR-0032, Format 1.0 as the standard, is
  accepted; the edition itself is not frozen.
- Working-form Warrants appear in `war view overview`, the JSON snapshot, the
  offline HTML and the local progress app, from the same corpus state as
  `war next`. Tick evidence and milestone minima show beside completion, not
  as it: a checked item whose proof is below a configured minimum stays
  checked and the unmet minimum is shown.
- Checks and triggers under Format 1.0 draft 3 (FORMAT-1.0 §12). A Format
  1.0 ticket's `check` and `kpi` records run through one runner: `war check
  run [<alias>|<alias>/<CHK-id>]` (the `manual` trigger), `war done` (the
  `done` trigger, each check's default: the item is ticked `observed` only
  when its gating checks pass, and a fail or an UNKNOWN run ticks nothing),
  `war check fire <trigger>` (`commit`, `paths:<glob>`, `pr.merged`,
  `ci:<name>`, `schedule:<cron>`; what a hook and a CI step call), `war
  check install-hook` (git's `post-commit`; a hook that is not
  OpenWarrant's is refused, `check.hook-exists`), `war view watch --checks`
  (fires `commit` as HEAD moves and `schedule:<cron>` in UTC) and the
  action's `fire` input. Each firing records `trigger.fired` (the check
  pinned at its revision, with the subject) and `check.run` (verdict, the
  check's revision, each evaluated item's `[id, revision]`, the output's
  sha256, the output kept in the evidence directory); a firing already
  recorded runs nothing. `war check evaluate` applies recorded runs: a
  pass on the check's current revision ticks each open item whose revision
  it names at `observed` (`work.item_done` with `runs` and `episode`) and
  raises a done one below it (`work.tick_raised`); a fail makes the check
  `failing` (provenance `recorded`) and, with `reopen: true`, reopens each
  done item it names (`work.item_reopened` with `episode`); an UNKNOWN run
  is `check.unknown` and ticks nothing. A done's `runs` naming a passing
  `check.run` back `observed`.

- Work tracking under Format 1.0 draft 3 (FORMAT-1.0 §11). A Format 1.0
  ticket (`docs/tickets/<id>.md` or `<id>/ticket.md`) is worked by `war
  claim`, `done`, `add`, `note`, `admin release` and the new `war admin
  reopen <item> --reason` (`work.item_reopened`), its journal written in
  the `v: 2` envelope (`document_uuid`, an object payload, RFC 8785 lines,
  `work.*` types). A directory ticket keeps writing `v: 1` and `ticket.*`;
  a reader reads both, in one journal, and a `ticket.*` type as its
  `work.*` name. `war check` now reads every ticket's journal
  (`work.journal-torn`, `-malformed`, `-rewritten`) and warns of a tick
  level the journal does not back (`work.tick-unbacked`). The kernel state
  set gains `blocked`, `claimed`, `failing` (from a recorded `check.run`)
  and `partially_accepted`, appended to `oh.war/model/v1`'s states.
  `war next --at <RFC 3339>` answers as of a given time. Under draft 3
  revision 1: a Format 1.0 ticket with no items is claimed and done as
  itself (its done a `work.item_done` naming it, no line added); an item
  is `blocked` while its document's `depends_on` is not done; a `part_of`
  child counts as an item of its parent's phase; a journal line lacking a
  member, with a `v` other than 1 or 2, or whose key does not match is
  `work.journal-malformed`, a `v` above 2 UNKNOWN `work.journal-newer`,
  and only a committed line missing, changed or reordered is
  `work.journal-rewritten`; of two conflicting events the later
  `occurred_at` (then the greater `id`) wins. `[claims]
  claim_lease_minutes`/`claim_ttl_minutes` and `[next] prior_secs` are
  read first, the old `[tickets]`/`[go]` keys after. The estimate median
  of an even count is the lower middle value, and a missing `created_at`
  sorts last.

- `war plan states [--at <RFC 3339>]` (FORMAT-1.0 §11.1, draft 3 revision
  1): each state of the work documents by its family (`phase`,
  `checklist`, ...) and provenance (`computed`, `recorded`, `declared`),
  one `checklist` state per item, with the journal findings it was read
  under; every state of a document whose journal holds a line newer than
  v2 is UNKNOWN and left out (`unknown`). `war claim`, `done` and `note`
  take a hidden `--at` for replaying a recorded history (the conformance
  corpus's tracking cases now run against war). A Format 1.0 document's
  claim, done, reopen and release carry `episode` (§11.2).

### Changed

- `war view prime` is a briefing however much a repository has written: a
  description's first paragraph and a note are cut to one line of at most 280
  characters, only each open ticket's latest note is shown (with how many came
  before and `war view prime <ticket>` for them), and of the tickets done
  before the recent window only the ten latest are named, then
  `and N more: war view tickets --state done`. The JSON keeps every id. On
  this repository: 34 KB to 12 KB.
- AGENTS.md sends an agent to `war view prime` first and `war context <id>`
  for a task's records; `docs/generated/CURRENT.md` (1.88 MB) stays the
  whole-corpus reference to search, not the first read. OW-WAR-0113 AM-004
  amends OBL-002 to say so, authorized as revision 5; plant 69 holds the three
  documents for people to CURRENT.md first and AGENTS.md to prime first.
- `war status` and `war next` do about half the work (debug build, this
  repository: `next` 6.1 to 3.6 CPU seconds, `status` 5.9 to 3.3). Schema
  scans skip files that cannot name a newer major, and verification records
  and journals are decoded once per process while the file is unchanged.
  Hosted and recording runs still read their actual inputs.
- The release bundle carries the full committed source as `sdk-source.tar.gz`
  inside a `candidate-bundle/v2` capsule; the installer still reads v1 and
  bounds the source before extracting it.
- FORMAT-1.0 §11 as the conformance corpus reads it: a Format 1.0
  document's `war note` is one `work.note_added` event `{target, note}`
  and no longer edits the document (`war show` lists the journal's notes);
  the same note from the same actor replays, from another it is refused
  `work.idempotency-conflict` at the line that records it. An unterminated
  last journal line is `work.journal-torn` even when it parses. Journal,
  stale-revision and whole-document claim refusals name the faulty line
  or the holder's claim file. `war done --if-rev` on an item nobody holds
  claims it first (compare-and-set keeps two finishers apart); without a
  base an unclaimed done is still refused. An expired claim no longer
  blocks a claim on its document or item. A done suffix's unknown tick
  level (`[claimed]`) is refused `format.item` (§3.8). A profile file in
  7.5's shape without `format` governs nothing and no longer stops the
  legacy registry: its documents read `format.profile-unknown`, with a
  `profile.format-missing` warning. `observed` is backed by a done naming
  passing `check.run`s by `run` id (§11.4).

- `war next`, `war view ready` and `war evidence go` share FORMAT-1.0
  §11.5's order: due (inherited from what waits on an item), then the
  remaining path (critical path first), then priority, `created_at`, id and
  the item's position. A claim past its TTL whose lease is still live no
  longer leaves its item in the ready set: it is live, and `war claim
  --steal` still takes it. `oh.war/ticket-ready/v1` rows carry `due` and
  `remaining_secs`.

- Rule ids renamed under `work.` (FORMAT-1.0 §13.2), each message naming
  the old id for one release (`(formerly ...)`): `work.stale-revision`
  (`warrant.stale-revision`), `work.claimed-by-other`
  (`ticket.claimed-by-other`), `work.claim-remote-unreachable`
  (`ticket.claim-remote-unreachable`, now UNKNOWN rather than an error),
  `work.journal-rewritten` (`journal.rewritten`), `work.journal-malformed`
  (`journal.malformed`), `work.journal-torn` (`journal.torn-tail`),
  `work.idempotency-conflict` (`journal.idempotency-conflict`). The same
  fact in a `v: 1` and a `v: 2` line is one fact: payloads are compared as
  RFC 8785 bytes.

### Fixed

- A repository with no Warrant (`war init` alone, as ordinary work keeps
  one) is checked and compiled for what it does hold. `war check` reads its
  Format 1.0 documents, records, declared documents and type index, where it
  used to stop at `corpus.empty`: a misspelled frontmatter key checked clean.
  `war admin compile` writes the agent index (`docs/generated/llms.txt`,
  FORMAT-1.0 §10.2) and declared documents, and `war check --generated`
  compares the index. Format corpus case 212 (`bare = true`, run where `war
  init` alone ran) fails before this and passes after.
- A replaced Warrant is no longer shown as current in corpus status or
  offered again by `war next`. Default views leave retired records out;
  `war view overview --all` keeps them, with their currency shown.

## [1.0.0-alpha.4] — 2026-10-16

### Added

- **OpenWarrant Format 1.0, draft 2** (`docs/format/FORMAT-1.0.md`, OW-ADR-0032
  proposed): a single-file Warrant with an optional manifest, a model that
  carries content and a `content_digest` over meaning (RFC 8785), dotted
  extension names carried in `ext`, JSON schemas under `schemas/format/1.0/`,
  and a conformance corpus with an independent Python reader
  (`conformance/format/`). Spec text CC-BY-4.0; schemas and corpus Apache-2.0.
- `war context <target>`: a deterministic, budgeted context packet for an
  agent, and `docs/generated/llms.txt`, an index of every record with its
  state that ticket commands keep current incrementally.
- One-line installs: cargo-binstall metadata, a rendered Homebrew formula
  attached to each release, and pinned GitHub Action references.
- Native runtime receipts, verifier packets and acceptance schemas
  (experimental, beside the unchanged v1 schemas).
- `[independence] single_actor = true` (issue #132): a repository where one
  person holds every role declares it once. It is the same as nine `false`
  dimensions and claims nothing: `war check` replaces the per-run
  `independence.insufficient` WARN with one NOT CHECKED note, `war status`
  reports `independence: single actor (declared)` (`"independence"` under
  `--json`), and the compliance score does not move. Beside a dimension set
  `true` it is refused by name, `independence.single-actor-contradicted`,
  and the WARN stays. No preset writes it.

### Changed

- `war init` with no flags writes the `vibe` preset: no signatures, the PR
  gate reported but not required, and `war done` claims an unclaimed item
  itself. `--no-preset` keeps the old bytes; `--program` writes no preset
  unless one is named.
- The release bundle's source archive leaves out the repository's own
  evidence (`archive/`, `artifacts/`, `docs/evidence/`, and Warrants'
  `implementation/`, `gate-runs/` and `verifications/`). Build inputs,
  standard text, skills and conformance fixtures keep their original paths.
  Complete project history remains in Git; historical repository audits need
  a full checkout.
- Verification-history reads avoid repeated compact-record parsing and stop
  scanning source when changed gate evidence already excludes an old review.
  Matching evidence still reaches every existing binding and independence check.
- Shared preparation gates run once across Warrant scheduling rounds.
- `war sign` (issue #132): a refusal that nobody is eligible names the
  register by the path it resolved, says whether it is absent (pointing at
  the `roles.toml.example` beside it) or present with no one eligible for
  the act, and `war sign --all` stops after the first structural refusal
  (no register, no ssh principal, an unreadable trust source) with
  `sign.sweep-stopped` counting the acts not attempted, instead of repeating
  it per act. Under `--ssh-sign` the signer's principal is resolved before
  the sign screen is drawn, so `sign.ssh-principal` refuses before the act
  is shown.

### Fixed

- Git source checks preserve the real index, retain deleted-source paths when
  files move into excluded bookkeeping, and keep hosted and recorded contexts
  from borrowing other contexts' cached observations.
- `war init --guided` no longer loops at "prepare the first Warrant": the
  sign step is reachable, and declining a signature stops the setup instead
  of asking again.
- The SSH verdict cache is bounded (4096 entries, 90 days unused); pruning
  only ever costs a re-check, never a different verdict.
- Simultaneous `war perform` starts are fenced so exactly one writer runs;
  a checkout is not reused while a retained writer may still run.
- Oversized or ambiguous verifier packets and answers are refused before
  any backend call or write.
- rustls updated to 0.23.46 (RUSTSEC-2026-0346 to 0349).

## [1.0.0-alpha.3] — 2026-10-09

### Added

- One compiled model (OW-WAR-0148 M1). `war plan model` emits
  `oh.war/model/v1`, the records, relations, states and diagnostics every
  client reads from one corpus built once per process.
- Typed records and relations (M3): `## <ID> · <type>` record atoms, a
  closed core set of relation kinds, and `war plan impact <record>`, which
  names what a change affects.
- Fixed kernel states, plus declared states that only refine one (M4):
  `war plan state`.
- Tickets on the record kernel (M5): types, labels, epics, filters and
  search; `war create --issue` reads a GitHub issue, and opt-in
  `[intake.writeback]` comments on and closes it when the work is done.
- Projections declared as data (M6): PRD, architecture view, test plan and
  agent packet render from one set of records (`war plan render`).
- From a prompt to typed records (M7): `war plan --records`.
- `war admin host` (M8) speaks `oh.war/liminal-v1`: pure, over in-memory
  files, with conformance fixtures. The host is trusted for the observations
  it supplies; a missing one fails closed.
- Tickets are Warrants (M10): one id space, `war view warrants`, and
  `war admin import|export` for Beads JSONL, OpenSpec and Spec Kit, plus
  read-in-place `[[adapters]]` that write nothing into those folders.
- Concurrency (M11): claims shared across a clone's worktrees, leases with
  `war admin heartbeat`, `--if-rev` compare-and-set
  (`warrant.stale-revision`), cross-machine claims through a git ref,
  `warrant.alias-duplicate`, `war admin renumber`, and a ticket merge driver.
- Optional parts and the tick ladder (M13): `war add <id> --test|--kpi|
  --milestone`; every tick records how it was earned (claimed < observed <
  independent < signed); `war done --check`; `war evidence kpi run`.
- Presets, roles and official Warrants (M14): `war init --vibe|--team|
  --regulated`; `[roles]` mirroring GitHub levels; `war sign approve` and
  batched `war sign release`; `war check --pr`, shipped as the GitHub
  Action `.github/actions/openwarrant-check`, requires an official Warrant
  at the author's level. Under `--vibe`, `war done` claims for you.
- The native graph executor (M15): `war start <id>` runs one node in its own
  worktree with session-only harness settings; `war evidence go` runs the
  frontier until nothing is ready, with a concurrency cap, budgets, retries,
  and estimates learned from the journal. Executors are pluggable (a local
  harness argv, GitHub Agent HQ, Gas Town via the Beads export); every
  result comes back through `war submit`'s refusals.
- CLAUDE.md and AGENTS.md (M16): `war admin agents-md --block` keeps a small
  managed block; their `##` sections become `instruction` records that
  Warrants can cite and `war plan impact` follows.
- Every development document is a type (M18): `roadmap`, `spec` and `adr`
  profiles read today's stores unchanged; ROADMAP.md is a projection;
  `release`, `incident` and exit-report types in the core; `ops` and
  `quality` packs (`war plan types add <pack>`). Development docs no type
  claims appear as `document` records and count against the score's
  document coverage; `war plan type <file> <type>` adopts one in place.

- The compliance score and the file ledger (OW-WAR-0148 M17; docs/SCORE.md,
  docs/LEDGER.md). `war status` ends with a score from 1 to 1000, a
  scorecard of seven dimensions (commits and merged PRs citing a Warrant,
  the file ledger, typed documents, and the tick ladder's tested, verified
  and approved shares), a level, and next steps; `--json` carries it as
  `compliance` (`oh.war/score/v1`). The weights are published and versioned
  (`oh.war/score-weights/v1`, `war admin score --weights`); a dimension
  that cannot be measured reads UNKNOWN and earns 0. `war admin score
  --in-toto` emits an unsigned in-toto Statement v1 (predicate
  `https://openwarrant.dev/attestation/work-score/v1`, subject
  `gitCommit`), and `--verify` checks one. `war check --floor <rev>`, and
  `war check --pr` when the base says `[score] floor = true`, refuse a
  change that lowers the level (`score.floor`). `war admin compile` writes
  the badge, report page, statement and a per-compile trend under the
  self-ignoring `.openwarrant/score/`, never under `generated/`. The file
  ledger: per-file atoms under `docs/ledger/` (`war admin ledger record`,
  three writer modes, folded past `[ledger] keep` or a token budget),
  compiled into the gitignored `.openwarrant/ledger.jsonl` that `war view
  prime` points to; `war check` refuses a committed JSONL
  (`ledger.committed`) and a malformed atom (`ledger.atom`). `war admin
  ledger import/export` read and write Agent Trace v0.1 records and git-ai
  v3 notes (`refs/notes/ai`). The Action scores the checkout into the job
  summary and its `score`, `level` and `score-dir` outputs. Plants 170-173.
- A document's type chooses its capabilities (OW-ADR-0031, OW-WAR-0148 M2).
  `oh.war/profile/v1` gains `capabilities`, from the closed set `structure,
  links, claims, acceptance, evidence, verification, authorization,
  resolution, stages`, with prerequisites checked by name
  (`profile.capability-prerequisite`, `profile.capability-unknown`,
  `profile.capabilities`), and `satisfied_outcome`, `falsifiable_claims` and
  `standing_coverage`, which replace the profile-name matches in `war sign`,
  resolution recording, standing classes and `war promote`. `delivery`
  selects every capability; `decision` every one but `stages`, so §56.1
  requirement 12 reads "not applicable: no `stages` capability" for a
  decision Warrant and OW-WAR-0071 can resolve. A kind lacking a capability
  is refused the act by name (`capability.absent`), offered nothing for it by
  `war next`, and its rule families are named `capability.not-applicable`.
- `oh.war/manifest/v1` gains `profile_digest` (optional, omitted when absent):
  `war new` writes the sha256 of the profile file a Warrant is composed
  against, and `war check` reports `profile.pin-drift` — a warning unsigned,
  an error once authorized. A manifest without it keeps its bytes, digest and
  checks. `ResolutionChecks` gains `not_applicable`, omitted when empty.

### Changed

- A small surface (M12): `war --help` lists 12 daily verbs (`init create
  next start claim done add note edit show status check`) and five groups
  (`plan`, `sign`, `evidence`, `view`, `admin`). Every earlier spelling
  still works, hidden, with byte-identical output; messages and docs use the
  new ones (docs/COMMANDS.md).

- Ordinary work is ordinary (M9, t-51280). Everything an agent reads says
  first that ordinary coding needs no Warrant and no ticket: the AGENTS.md
  template, the skills, the MCP instructions, and `war next` / `war ready`
  with nothing ready ("nothing tracked; work freely"). Rules for a Warrant
  with a sign-off step live in a section scoped to it, as what the tool
  refuses. `war next` lists an agent's acts before the acts a person signs.
  `war init` asks nothing: without `--namespace` it derives one from the
  directory name, writes no signing setup, and `--guided` is the opt-in
  conversation. The plugin's edit guard acts only in an OpenWarrant
  repository's own trees. Every `sign.*` refusal names what is missing,
  carries a remedy and ends "This blocks only the sign-off, not your work";
  `war doctor` probes the signing setup without signing, `war doctor
  --fix-signing` repairs it at a terminal (writing only absent files), and
  `war doctor`/`war prime` warn `install.version-skew` when AGENTS.md or the
  plugin is newer than the binary. Guarded by plant 101-agent-text (a lint
  over all shipped agent text) and the opt-in `war eval ordinary`.
- Verification bundles are bounded (t-9f7e). `oh.war/verification-bundle/v2`
  carries its estimate over the whole JSON against `[verify]
  max_bundle_tokens` (default 48000). A Warrant over it gets one bundle per
  obligation — the deliverables it lists or names, excerpted by numbered
  lines with whole-file digests, and `obligation_evidence` saying what was
  not carried or was cut — and `war verify --run` calls the verifier once
  per bundle. OW-WAR-0112's single 241k-token bundle, which timed the
  verifier out, is now seven of at most 48k.
- A bundle no longer carries a gate receipt's `working_directory` (t-ade4).
  It was the absolute path of the checkout the gate ran in, so a bundle's
  bytes, digest and token estimate depended on where the repository sat:
  `war eval` measured the same fixture at 3043 and 3042 tokens as a scratch
  program's PID and nanosecond digits varied. The receipt in the tree keeps
  the field, and its `receipt_digest` still covers it.

## [1.0.0-alpha.2] — 2026-09-19

### Security

- An authority record is believed because a human signed it, not because the
  file says so. Every authorization, resolution, correction and SAS acceptance
  is read through `authority_check`: a response for that act, over that digest,
  whose `.sig` `ssh-keygen -Y verify` accepts as the principal `roles.toml`
  binds to the actor, who must be `human` there. In 1.0.0-alpha.1 a hand-written
  `authorization.toml` naming anyone as authorizer passed `war check` with zero
  errors and satisfied §56.1 requirement 1.
- §56.1 requirement 1 ("the EXACT authorized Contract Revision") requires that
  signature, so a forged record cannot carry a Warrant to a resolution.
- `war dispatch` refuses a contract no human signed (`dispatch.unauthorized`);
  `--prototype` on `dispatch`, `run` and `perform` compiles anyway and records
  `prototype://unauthorized` as the authority acted under. `war console`,
  `war mcp` and `war perform --all` never pass it — §27.2 leaves an agent no way
  to decide it may work under no authority.
- Eleven planted violations exercise it, including a signature replayed onto
  another Warrant and a principal no key answers for. `docs/THREAT_MODEL.md`
  entry 11 states the residual: an agent can still WRITE a record; the refusal
  is on the read path.

### Added

- `war sign` offers a recorded-but-unsigned act as an ordinary pending row for
  all four act kinds. The act repeats the record — outcome, reason, kind and
  revision number all come from it — so a signature can only say what was
  already said. Reported as `*.signature-supplied` and journalled as
  `*.signature_recorded`, never as a second `*.recorded`.

### Fixed

- `war sign --all` no longer aborts on one act's failure, and an act needing a
  decision the batch cannot make (`--outcome`, `--kind`, `--adr`) is a
  `sign.needs-decision` warning naming the command rather than an error.
- One response filename per act kind. An authorization and a resolution of the
  same Warrant both bind `contract_digest`; sharing `<alias>.response.toml` made
  whichever signed second retire the first.


- Add candidate portable Dispatch transport and offline capability membership
  refusal through `war dispatch-bundle` and the SDK. Exact context bytes travel
  with their commitments; no execution, authority or semantic closure is claimed
  (OW-WAR-0023; `docs/cli/dispatch-bundle.md`).

- Add partial read-only `war preflight <alias>` with all six SAS readiness
  dimensions. Unobserved checks remain UNKNOWN and block readiness; no execution
  permission or recorded state changes (OW-WAR-0011, remaining scope documented
  in `docs/cli/preflight.md`).

- Add read-only `war inbox`: human-waiting Warrants, blocking hotline questions,
  known/unknown transition ages, and a proposed versioned JSON result. Existing
  signing policy, records and schema pack remain unchanged (OW-WAR-0070).

## [1.0.0] — released when the `v1.0.0` tag exists; until then this is the plan's ledger

**The protocol is stable from 1.0.0.** Every `oh.war/*/v1` record shape, every
`DigestDomain` string, the RFC 8785 canonical form and the schema pack
`openwarrant-schema-pack 0.2.0` are frozen: a change is additive with
`#[serde(default)]`, or it is a `v2` with a migration. Digests minted by 1.0.0
are reproducible by every later 1.x. `docs/COMPATIBILITY.md` states the rules;
`docs/roadmap/RELEASE_1_0.md` maps SAS §99's twenty-five criteria to what
proves each. Two acts precede the tag and are the owner's: the relicense to
Apache-2.0 (`RELICENSING.md`) and `war sign 1.0.0 --ssh-sign` accepting the
SAS revision; `release.yml` refuses to publish crates under any other licence.

Delivered under the 1.0 plan (each entry one slice, each slice one commit):

- The correction act (OW-WAR-0064, OW-ADR-0012): a resolved Warrant's pinned
  file moves for a reason through `war correct` + `war sign <alias>/<D-id>`,
  never silently and never by regenerating the record.
- `--json` on every command: one `oh.war/report/v1` envelope, errors included
  (§76.4). `war pins` (what a resolution pins) and `war next` (whose act is
  next; never a signing act for an agent).
- `AGENTS.md` is a template `war init` writes; `war agents-md` rewrites it.
- Draft Proposal v2 (OW-ADR-0013): operations carry payloads; `war plan
  --draft` runs a configured drafter, `--apply` creates the Warrant and records
  request, proposal, drafter run and pipeline under `plan/`.
- An async runtime for the MCP transport only (OW-ADR-0014); `war mcp` serves
  every read, request half and agent-permitted write over stdio with no
  signing or ingesting tool registered.
- A Claude Code plugin: the `openwarrant` skill with references, the MCP
  server, a `PreToolUse` pin guard and a `Stop` check on `war check`.
- Attestations (OW-ADR-0015): every ssh-signed act leaves an in-toto
  Statement in a DSSE envelope beside its record, signed with the same key
  under `oh.war/dsse`; `war attest` verifies signatures and subject digests,
  and `cargo xtask gate` runs `war attest --all`.
- `[project] performer` in `openwarrant.toml` (default `claude`), never a
  flag; `authorize` and `resolve` refuse an `effective_time` that is not RFC
  3339 UTC; `roles.toml.example` shows a second human signer, and two
  eligible signers is a question (`sign.who`), a duplicate principal a refusal.
- `war init --program <name>`: a SAS the tool reads (§6.10, §98, §106), the
  authority examples, the `war check` gate, and a first Warrant with real
  atoms; `war check` on the scaffold exits 0. `QUICKSTART.md` and
  `docs/EXAMPLES/01-code.md`.
- Rules in pinned files, landed as one correction batch: `roadmap.status-claim`
  (a hand-written **resolved** is refused), `roadmap.wrong-namespace` (a
  `roadmap://` ref names this program's §98), `sas.effective-time`; the
  corpus-status fallback namespace comes from `openwarrant.toml`; the Dispatch
  compiler keeps a wrapped bullet whole (dispatch digests move accordingly).
- `war watch`: the pending set once (`--once`, with `--json`) or as a live
  diff of what appears and what is signed away; `--notify-send` raises a
  desktop notification. A poller on the record trees, no new crate.
- `docs/sas/generated/NORMATIVE.{md,json}` (`oh.war/sas-normative/v1`): every
  SHALL / SHALL NOT / MUST / SHOULD / MAY sentence of the SAS with its section
  and the document digest, compiled by `war compile` and drift-checked by
  `war check --generated`; agents read it instead of the document.
- `CORPUS_TIMELINE.json` (`oh.war/corpus-timeline/v1`: every journal event,
  sorted, with a per-day histogram) and `CORPUS_PENDING.json`
  (`oh.war/corpus-pending/v1`: the human acts awaiting a signature, with the
  command for each), compiled, drift-checked, canonical, published by Pages;
  `war status --timeline` / `--pending`.
- The projection contract (`docs/PROJECTION_CONTRACT.md`): `CORPUS_STATUS.json`
  Warrants carry identity, contract revision and digest, obligations with
  dispositions and gates, deliverables with digest state and correction
  chains, gate runs with §44.6 classes, amendments, unknowns and record
  paths; top level carries `repository_url` and `generated_by`. Additive only
  after 1.0; a §84 Knowledge Fabric mapping is documented.
- The progress platform: `CORPUS_STATUS.html` is a single-file, no-framework
  app over the three inlined projections — dashboard, objectives, warrants
  (filters in the URL), warrant drill-down, milestone DAG, requirements,
  timeline, gaps, pending (with the command to copy), evidence; hash router,
  theme, keyboard rows; every count links to its rows, never a ratio. Every
  route renders against the committed data under a node stub DOM in the
  battery.
- `war export --progress <dir>`: the progress bundle (`oh.war/progress-bundle/v1`)
  — the corpus projections, the SAS normative projection and every compiled
  `WAR.json`, copied byte-for-byte with a sha256 manifest and a bundle digest;
  `--verify-progress <dir>` checks one.
- Stage-relevant context (SAS §47.2): a stage declares `context_atoms`,
  `context_sections` (`<atom>#<heading>`), `context_artifacts` and
  `context_external`; the Dispatch's §33 manifest includes the required
  atoms plus what is declared — a declared section narrows its atom as a
  selector — and omits the rest with a true reason. A missing section is
  refused with the headings that exist; `war dispatch --emit-context` writes
  the manifest beside the packet.
- Token accounting (SAS §33.7): every Dispatch carries `tokens` (a bytes/4
  estimate of its selected context, the budget it was compiled under, the
  method id) inside its digest; a stage's `budget_tokens` or `[context]
  default_budget_tokens` (32 000) is the budget, and over budget is
  `dispatch.over-budget` naming the three largest items; each compile is
  journalled as `dispatch.compiled` with its size.
- `war verify --bundle` writes the verification bundle
  (`oh.war/verification-bundle/v1`: request, atoms, deliverable bytes, plants,
  test names, gate runs, prior verifications, token estimate) and `--run`
  hands it to a configured `[verify] verifier_argv`, ingesting the answer
  through the unchanged seam; `docs/RESOLVING.md` describes the hand-off.
- The document work kind: `war document review [alias]` and the gate
  `document.review@1.0.0` — a Markdown deliverable at its digest, citations
  that exist (URLs recorded, not fetched), no placeholder in prose, and an
  `established` verification from someone other than the performer. The
  example is OW-WAR-0065, a research memo on the token approximation;
  `docs/EXAMPLES/02-document.md` walks it.
- The ops / runs work kind: `war run <alias> <stage>` runs a `service` stage's
  gate under the stage's `wall_time_seconds` (or `[run]
  default_wall_time_seconds`), mints a §44.6 receipt whose subject is the
  dispatch digest, and writes a Stage Submission requesting `verify` or
  `block` — never resolution; `war submit` ingests an external submission
  under the same refusals. Gates `ops.echo` and `ops.conformance.plants`;
  the example is OW-WAR-0066, `docs/EXAMPLES/03-run.md`.

## [0.1.0] — 2026-08-24

### Changed — BREAKING for agents that emit Draft Proposals

`DraftProposal` (`oh.war/draft-proposal/v1`) now carries
`#[serde(deny_unknown_fields)]`. A proposal containing any field outside §74.2's
surface is REFUSED at parse rather than silently ignored.

This is deliberate and is §91.8 tests 53 and 54. Previously an agent could send
`enterprise_id` or `authorized_by` and serde dropped them without a word, so an
agent that believed it had allocated an identifier had no way to learn otherwise.
Silently ignoring an attempt to exceed authority is worse than refusing it.

The protocol version is unchanged because the accepted field set is unchanged —
what changed is that fields outside it are now an error. An agent emitting only
§74.2 fields is unaffected.



### Beta opened — 2026-08-21

Alpha closed with all 40 Warrants resolved and OpenWarrant public. Beta is the
act of running it against real systems; nine Warrants (OW-WAR-0041–0049) are
authored against the SAS's own §98 phase-exit criteria, and none is discharged.

Recorded here because it changes how the alpha claim should be read: measured
2026-08-20, of twenty types implementing §40's epistemic classes, §46
independence, §56 resolution and §44.6 receipts, **twenty are referenced by no
code in `war` or the compiler.** They are implemented and unit-tested; no command
calls them. The capability exists — which is what alpha claimed — but `war check`
does not enforce these rules on a corpus, and a reader could reasonably have
inferred it did. OW-WAR-0046 wires them in and is the first beta task.

The README's "Not implemented" section was stale in both directions and is
replaced by three explicit categories: reachable from the binary, implemented but
unreachable, and not implemented at all.

### Added — Phase 1: the file-native compiler

- `war init` — initialize repository configuration and directories (SAS §71.1).
- `war new` — create a draft Warrant, with `O_EXCL` alias allocation so
  concurrent invocations cannot collide (§71.2).
- `war check` — deterministic, agent-free validation with PASS / WARN / UNKNOWN /
  ERROR diagnostics and a readiness verdict (§71.7, RQ-074).
- `war compile` — the full Markdown parent and RFC 8785 canonical JSON, each
  carrying the §17.1 generated header (§71.8).
- `war check --generated` — drift detection against committed projections
  (§17.3, RQ-075).
- Manifest and atom parsing with fail-closed validation for missing required
  atoms, duplicate ordinals, unknown required roles, fabricated enterprise
  identifiers, and composition cycles (§91.2).
- RFC 8785 canonicalization and the fifteen domain-separated digest domains of
  §65, pinned against the official conformance vectors.
- Parent contract-digest verification: a child citing a parent whose contract has
  since changed is reported as resting on a basis it was never authorized
  against (§20.2).
- First-class ADR atoms and a **generated ADR Overview** (§19.6, RQ-021): the
  Appendix A shape with a summary table, lifecycle buckets, and the complete
  decision bodies concatenated as one audit document. Drift-checked like any
  other projection, because §19.7 forbids a manually maintained index.
- `cargo xtask gate` — the aggregate gate of §92: SPDX headers, build, fmt,
  clippy, tests, licenses, and a planted-violation battery that asserts each
  control rejects for its intended reason.

### Decisions

- **OW-ADR-0001** — adopt `serde_jcs` for RFC 8785, chosen by running both
  realistic candidates against the official vectors rather than on reputation.
- **OW-ADR-0002** — parse atom frontmatter with a restricted reader instead of a
  YAML library, because the Rust YAML ecosystem offers only stale or pre-1.0
  options and a six-key header does not justify the attack surface of YAML 1.2.

### Known gaps

Stated rather than left to be discovered:

- Gate execution is not implemented. `war check` validates the record, not the
  work; a Warrant whose acceptance gates are nonsense passes.
- Preflight (§32.7) does not exist, so the verdict says WELL-FORMED rather than
  READY.
- Bound atoms (`ref =`) cannot be resolved offline; federation is Phase 4.
- Two of the nine projections in §17.5 are implemented (`full_warrant`,
  `canonical_json`).
- Contract revisions are not implemented; every compilation is revision 1.
- ADR supersession is not modelled at all — `AdrRecord` has no `supersedes`
  field — so §91.4 test 25 (supersession is acyclic) is not covered. The
  `superseded` status exists as a lifecycle state, but nothing records what
  superseded what.
- Conformance runs on one host, so §91.1 test 1's "two supported hosts" is
  satisfied by two runs rather than two architectures.
