# OpenWarrant 1.0.0-alpha.13: Format 2.0 by default

This unverified alpha makes Format 2.0 the default and makes its first `war check` meaningful on a repository with a past. OpenWarrant's own repository now runs on Format 2.0.

What is new for a user:

- **`war init` sets up Format 2.0.** Plain `war init`, in a directory with no `openwarrant.toml`, writes a 2.0 repository. `war init --format 1`, or any 1.x-only option (`--program`, `--ci`, `--vibe`, `-I`, …), sets up 1.x as before.
- **`war check` reads references in live docs only.** Stale references are still on by default, but `war check` no longer reads files that keep the meaning they were written with:
  - history, named in `openwarrant.toml [check] history` (globs, files or folders);
  - generated views, and vendored trees (`vendor/`, `third_party/`, or `.gitattributes` `linguist-generated` or `linguist-vendored`);
  - test data (`fixtures/`, `testdata/`) and changelogs.

  The ok line says how many files it left out.
- **History is recorded when you adopt.** `war upgrade` names the folders whose finished 1.x records stayed. `war init` in a repository whose docs already hold stale references names those files and says so, so your first `war check` speaks only of new work.
- **Fewer false stale references.** These are no longer references:
  - a MIME type;
  - a filesystem path or a path under `.git/` in a code span;
  - a code span naming a path in another tree (its top folder is not in the repository);
  - a missing path git ignores (a build output);
  - a link written inside a code span.

  A code span may name a file by its suffix (`tests/x.rs` in its crate's notes), and in `file.rs::item` the reference is the file.

  On OpenWarrant's own repository, 4,075 stale references after `war upgrade` became 0. On a fresh Argos repository, 97 became 0.
- **The Claude Code plugin is on Format 2.0.** `.mcp.json` runs `war mcp`. One SessionStart hook loads what the session holds (at most 2,048 bytes, silent when it holds nothing). There are two optional skills, `war` and `war-grill`.
- **Fixes:**
  - a git call fed on stdin no longer deadlocks on a large tree;
  - the plant library runs on macOS again.

Compatibility:
- 1.x repositories keep working. Every 1.x command still runs in a 1.x repository, and `war init --format 1` makes a new one.
- `war upgrade --dry-run` shows everything it would change, now including `[check] history`.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
