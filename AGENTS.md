# Working on OpenWarrant

OpenWarrant is a document standard for agent work, and `war`, the tool that
reads it and keeps its record in git. This repository runs on
[Format 2.0](docs/format/FORMAT-2.0.md).

<!-- openwarrant:begin -->
Work items are `work/*.md` (OpenWarrant 2.0), handled by the `war` CLI: `ls`, `take <id>`,
`new "<title>" --owns <glob> --done "<test>"`, `done`, `drop <id> "<why>"`.
`war done` runs the checks; it refuses changes outside `owns`, and a worker's own verdict.
Tests pass piece by piece; a rule of the whole (every path, the running app) goes on the item that ends the work as `--prove "<rule>"`, with `--review`: a blind verifier judges them.
<!-- openwarrant:end -->

## Read what the task needs

- **Changing this repository:** [CONTRIBUTING.md](CONTRIBUTING.md), for the
  gate, the toolchain pin and the plants. Use the built `target/debug/war`
  when PATH has an older one.
- **The standard:** [Format 2.0](docs/format/FORMAT-2.0.md). 1.x repositories
  are still read as [Format 1.0](docs/format/FORMAT-1.0.md); see
  [format status](docs/format/README.md#status).
- **Domain:** [domain guidance](docs/agents/domain.md), [CONTEXT.md](CONTEXT.md)
  and the ADRs it names. **Issues:** [GitHub intake](docs/agents/issue-tracker.md);
  **triage:** [label mappings](docs/agents/triage-labels.md).
- **Skills and harness integration:** [docs/SKILLS.md](docs/SKILLS.md).

## 1.x history

`war upgrade` moved this repository to 2.0. Resolved Warrants and finished
tickets stay where they were, under `docs/warrants/`, `docs/tickets/` and
`docs/work/`, with their views in `docs/generated/`. They are history: read
them only when a task needs them. CI refuses an edit under the first three.
Keep the [archive](archive/legacy-20260914/README.md) out of default context
and search.

The 1.x code still serves 1.x repositories. Its tests and plants use this
repository's 1.x corpus as their fixture, so they run in a disposable checkout
after `python3 conformance/as-1x.py view` (add `--pins target/debug/war` for
the plants). `conformance/ci-local.sh`, `plant-isolated.sh` and
`plant-layouts.sh` do this for you. Never run it in a checkout you push from.

## Truthful records

- Your own verdict never closes work. Run checks and report their results; an
  independent reviewer owns the verdict.
- Record actual acts and identities. Never write a result you did not receive.
- An unavailable observation is `UNKNOWN`, distinct from `PASS` and `FAIL`.
  Stop the action that needs it, and continue with independent work.
- Establish whether the checker or the source is wrong before fixing either.
  Never change a document to make a tool happy.
