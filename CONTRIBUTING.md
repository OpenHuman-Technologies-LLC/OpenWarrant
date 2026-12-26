# Contributing to OpenWarrant

## Read this first: the licensing constraint

OpenWarrant ships **Apache-2.0** (relicensed 2026-09-12, OW-ADR-0017); before that date it shipped AGPL-3.0-or-later and was relicensed
**Apache-2.0** when it goes public. That is not an administrative detail you can
ignore — it constrains what you may contribute.

**Every dependency must be MIT and/or Apache-2.0.** A GPL, AGPL, LGPL, or
weak-copyleft crate adopted now could not be relicensed later, and the deeper it
sits in the graph the more code has to be rewritten when that is discovered.
`cargo deny check licenses` enforces this inside the gate, so a pull request
adding a copyleft dependency fails automatically rather than in review.

**Contributions are accepted under the terms in [`RELICENSING.md`](RELICENSING.md).**
By opening a pull request you agree that your contribution may be distributed
under Apache-2.0 as well as AGPL-3.0-or-later. Without that, a single
contribution from a person who later becomes unreachable makes the relicense
impossible for everyone.

## Checks before merging and releasing

The PR tier runs locally, under CI's conditions, with one command:

```bash
cargo install cargo-nextest --locked   # once; the tests step needs it
bash conformance/ci-local.sh           # HEAD merged onto origin/main, in a throwaway clone
```

This repository is on Format 2.0, so every `war` command run in it is a 2.0
command. The 1.x code still serves 1.x repositories, and its checks (the
workspace tests that read this repository's corpus, `corpus`, `attest`, the
plants) use this repository's 1.x corpus as their fixture. They run in a
disposable checkout after `python3 conformance/as-1x.py view`, which restores
the corpus as it stood before `war upgrade`, as a local commit that is never
pushed. With `--pins target/debug/war` it also puts each file a resolved 1.x
Warrant pins back at its pinned bytes, since 2.0 work edits that source; the
corpus check and the plants need that, and a build must not see it.
`ci-local.sh`, `plant-isolated.sh` and `plant-layouts.sh` do all this for you;
`conformance/plant.sh` refuses to run in a 2.0 checkout.

Fast CI runs, each on its own runner:
- `cargo xtask-fast --only <id>[,<id>...]` for `build`, `format`, `clippy`,
  `doc-tests`, `licenses`, `skills` and `schemas`, on the tree as it is;
- `war check --no-refs`, the 2.0 record: every work document validates and no
  id repeats;
- `python3 conformance/as-1x.py frozen --base HEAD^1`, which refuses a change
  to 1.x history (`docs/warrants/`, `docs/tickets/`, `docs/work/`);
- `tests` on the 1.x view, and `corpus` (1.x record and view integrity, views
  compiled fresh) and the plants on the 1.x view with pins.

`--list` prints the `xtask-fast` steps without executing them. This tier does
not run the full violation battery or establish independent qualification.

Fast CI also runs the plants a change touches. `conformance/plant-select.py
affected` reads the diff and `conformance/plant-map.toml`, then four legs run the
selection under a cap of five minutes each. Every doubt runs more: a path no rule
names selects every plant and warns on the pull request, and a plant no rule names
always runs. The cap names each plant it leaves out as NOT RUN, which is unknown,
not a pass; the full gate runs it. To try a selection locally:

```bash
python3 conformance/plant-select.py affected --base origin/main --shard 1/1 --cap 1200
```

The complete checkpoint gate remains:

```bash
cargo xtask gate
```

Its steps include build, formatting, linting, tests, licenses, schemas,
corpus drift, attestations and the full planted-violation battery. Each has an
id that `cargo xtask gate --only <id>[,<id>...]` selects (`spdx`, `workflows`,
`skill`, `build`, `format`, `clippy`, `tests`, `doc-tests`, `licenses`,
`corpus`, `attest`, `plants`, `schemas`); CI runs the battery as four shards
with `OW_PLANT_SHARD=i/4` (locally, `conformance/plant.sh --shard i/4`, each in its
own clone after `as-1x.py view --pins`, since the plants mutate the tree). `plants-total` then requires every
plant file exactly once across what the shards report and prints the one total,
and `full-gate` passes only when every job did. It reports
every failing step rather than the first. Run it before tags, releases or
downstream pins, nightly and on demand. A fast-tier pass is not a full-gate pass.

`fast-gate` is the required PR status. The full gate runs nightly and on demand
in Checkpoint and Bonsai, and before packaging in Release, which calls that same
workflow. Its steps remain unchanged. Source-bound
projections must be regenerated when build/profile inputs change; a stale
projection is corrected, never ignored to obtain a green check.

Workspace crates use development opt-level 1 to reduce repeated parser/compiler
work in the full battery. Debug assertions and overflow checks retain their
defaults. Release settings are unchanged.

## Rules that are not style preferences

**The toolchain tracks `stable`.** `rust-toolchain.toml` names the channel
(owner decision 2026-12-26: one compiler across the owner's projects).
A newer clippy is not a superset of an older one — lints are added, removed, and
renamed in both directions — so state the toolchain in any claim about a gate
result, or do not make the claim.

**A test that cannot fail is not a test.** Every control must have a case that
plants a violation and asserts the specific refusal. `conformance/plant.sh` does
this for the shipped binary; unit tests do it for functions. If you add a
validator, add its plant. A test asserting `things.len() == 4` proves nothing
about what the four things are.

**Never fix a document to satisfy a tool.** If the parser and the corpus
disagree about format, establish which is wrong before changing either. Making a
valid document invalid to make a linter green falsifies the record, which is the
one thing this project exists to prevent.

**Unknown is not failure and not pass.** A check that cannot run reports
`UNKNOWN`. Do not degrade it to `ERROR` (which makes a sound Warrant look
defective) or to `PASS` (which makes an unasked question look answered).

**No placeholder canonicalization, ever.** Anything that changes the bytes a
digest is computed over is a wire-format change and needs an ADR first. A digest
minted under a stand-in is indistinguishable from a real one after the fact.

## Ids that parallel branches mint

Many agents work on branches at once without coordinating, so nothing a
branch creates may take the "next number" from a shared sequence — two
branches both take it, and the merge renumbers one by hand. Tickets and items
are hash ids (`t-xxxx`, `i-xxxx`). Two other names were sequential and
collided; both are now safe to create on any branch:

- **Amendments** (`docs/warrants/<alias>/amendments/`, §31). Start one with
  `war sign amend <alias>`: it writes `AM-<n>-<hash>.yaml`, where `<n>` is one more
  than the highest ordinal on your branch (the number people cite) and
  `<hash>` is 4-16 lowercase hex digits minted fresh, and leaves the fields
  only a person can state empty — `war check` refuses the record
  (`amendment.invalid`) until they are written. Two branches that both write
  amendment 4 get `AM-004-1f3a` and `AM-004-c07e`: two files, no conflict.
  `war sign sas repin` mints the same way. **Order** is by ordinal, then the
  record's `effective_time`, then file name, so same-numbered amendments from
  two branches sort by when they take effect. Records named `AM-<n>` before
  this scheme keep their names and bytes — signed contracts cite them — and
  sort by their number, exactly as before. A file whose name is not
  `AM-<n>` or `AM-<n>-<hash>`, or whose `id:` is not its file name, is
  refused by name (`amendment.id`). Never rename an existing amendment.
- **Plant files** (`conformance/plants.d/NN-<name>.sh`). `NN` is a grouping,
  not an id: two files may share it, and several do. The runner sources the
  files in byte order of their names (`LC_ALL=C`), starts each from the
  restored tree, and fails by name a file that leaves a change `restore`
  cannot undo, so no file's result depends on which files ran before it. Pick
  the group a new plant belongs to; do not hunt for a free number.
  `conformance/plants.d/99-plant-order.sh` and `31-amendment-ids.sh` are the
  plants for both rules.
- **Both ticket layouts.** `war create` writes `docs/tickets/<t-id>.md` or a
  master in `docs/work/<w-id>/` (`[tickets] layout`), and a plant holds in
  both. `bash conformance/plant-layouts.sh [PLANT.sh ...]` runs the battery,
  or the named files, once per layout, each in its own clone of HEAD, and
  reports per layout; `conformance/plant.sh --layout tickets|work` is one of
  them. A plant never names `docs/tickets/` or a `t-` id as where new work
  is: it asks `tk`, `tk_ids`, `tk_docs` or `tk_journals` (`conformance/lib.sh`)
  and matches `[tw]-`. A plant that is about one layout says
  `plant_layout <layout> "<reason>"`; `plant-layouts.sh --pins` lists those.
  For the Rust tests: `OPENWARRANT_TICKET_LAYOUT=work cargo test -p
  openwarrant-cli --test all`, with `tests/support/work_paths.rs` for a path.

## Changing the standard

The standard is [docs/format/FORMAT-1.0.md](docs/format/FORMAT-1.0.md); how it
changes is [docs/format/GOVERNANCE.md](docs/format/GOVERNANCE.md). A change to
what a conforming reader must do is a spec change first: amend the text, the
schemas under `schemas/format/` and a case under `conformance/format/` together,
then the code. A case's expected output comes from the spec, never from what
`war` happens to print. The spec text is CC-BY-4.0; the schemas and corpus are
Apache-2.0.

## Making a change

1. **Write a work document.** `war new "<title>" --owns <glob> --done "<test>"`
   writes `work/<slug>.md` and takes it ([Format 2.0](docs/format/FORMAT-2.0.md));
   its header says what finishing needs. `war ls` lists open work.
2. **Write the decision down if it is one.** A normative decision is a
   first-class ADR under `docs/adr/atoms/` (SAS §19). A choice the work
   document already settles is an execution choice, not a new decision.
3. **Build and gate.** `cargo build --workspace && bash conformance/ci-local.sh`.
4. **Leave 1.x history alone.** `docs/warrants/`, `docs/tickets/` and
   `docs/work/` are what `war upgrade` kept as 1.x history; fast CI refuses a
   change there (`as-1x.py frozen`). Their views (the paths in
   `conformance/views.toml`) are no longer written on main: the Views workflow
   is retired, and CI compiles them fresh in the 1.x view to check them.
5. **Open a pull request.** Describe the diff you are actually submitting, not
   the state of the tree.

## The speed budget

The verbs an agent runs all day stay fast on a large program: `war view
ready`, `war next` and `war claim` (the top-level spellings of `war status
--next` and `war admin claim`, which the budget file times) at most 100, 150 and 50 ms median, for a release
build, on 10,000 Warrants (9,800 tickets and 200 directory Warrants, nothing
signed). `tools/scale/budget-10k.toml` holds the numbers; changing one is the
owner's decision, never the way to turn the check green.

```bash
cargo scale-budget                     # build, make the corpus, time it
cargo scale-budget --keep              # ... and say where the corpus is
cargo scale-budget --corpus <kept-dir> # time a copy of a corpus made before
```

It exits 0 only when every row is within its limit, and 1 naming each row
that is over or unknown. Building the corpus takes minutes, so this is not a
step of `cargo xtask gate`: run it before a release, and with any change to
what those three commands read. The battery exercises the same tooling at a
small size, refusals included, in `conformance/plants.d/174-scale-budget.sh`.
Time on a quiet machine: the numbers are wall clock, and a loaded one (or an
output file on a busy disk) measures the machine.

The three verbs (and `war view tickets`, `war status`) answer unchanged
tickets from a local cache under git's common directory
(`<common>/openwarrant/cache/`, `crates/openwarrant-cli/src/ticket/cache.rs`):
an entry is used only when every file it came from stats exactly as it did,
and anything else is read from the files. `OPENWARRANT_NO_CACHE=1` turns it
off, `OPENWARRANT_CACHE_TRACE=1` says what each run took from it, and `war
admin doctor` says where it is. A file changed less than two seconds ago is
never cached, so a corpus just copied (`--corpus`, `cp -a`) is read from its
files until it settles; the plant is `conformance/plants.d/180-ticket-cache.sh`. The signed path at scale is
the separate 1,000-Warrant budget in `docs/RETENTION.md`.

`war next`, `war status` and the overview and board views also keep each
signature `ssh-keygen -Y verify` accepted, keyed by every byte it read, in
`<common>/openwarrant/cache/ssh-verdicts/`
(`crates/openwarrant-cli/src/ssh_verdicts.rs`; never read by a command that
judges, gates or signs). It is bounded: the first use in a run prunes every
entry unused for 90 days, then the least recently used until at most 4,096
remain. It holds only passes, so a pruned entry costs one `ssh-keygen` run
and never changes a verdict. `OPENWARRANT_NO_CACHE=1` turns it off too; the
plant is `conformance/plants.d/181-ssh-verdict-cache.sh`.

## Commit messages

Say what changed and why it is correct. Where a review or a test found a real
defect, record what the defect was — the commit log is the only place that
survives. Where a review finding was a false positive, say that too, and say why
it did not reproduce.

Do not describe the tree; describe the diff. A message claiming "5 manifests" when
the diff contains 4 makes the log unusable as evidence.

## Releasing: what moves with the version

The Claude Code plugin's version moves **every release**: `.claude-plugin/plugin.json`
carries the `war` release it ships with as its `version`, equal to
`crates/openwarrant-cli/Cargo.toml`'s. A unit test
(`skew::tests::the_shipped_plugin_tracks_this_release`) fails a version bump
that leaves the plugin behind. The same bump regenerates
`docs/agents/legacy-warrant-workflow.md` (`war admin agents-md --stdout >
docs/agents/legacy-warrant-workflow.md`), because the AGENTS.md template ends
with the version that wrote it.

Both stamps are how `war admin doctor` and `war view prime` warn about version skew
(`install.version-skew`): an AGENTS.md or plugin newer than the running `war`
describes commands the binary may not have, and an agent would read the old
binary's refusal as a rule of the repository. An equal or older stamp, or none,
says nothing. `crates/openwarrant-cli/src/skew.rs` is the mechanism.

## Signing, and what it does not defend

`war sign --ssh-sign` is only as strong as the ssh agent behind it: the key
must be loaded with `ssh-add -c`, so every signature asks the human through
the agent's confirmation dialog. `war` cannot verify that; it is the one
thing the operator must get right. The full list — ten threats, each with
its control, its residual, and the test or plant that exercises it — is
[`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md). A change to a control changes
that file in the same commit.

## Reporting bugs

Open an issue with the exact command, the full output, and the toolchain version.
For anything security-relevant, read [`SECURITY.md`](SECURITY.md) first and do
not open a public issue.
