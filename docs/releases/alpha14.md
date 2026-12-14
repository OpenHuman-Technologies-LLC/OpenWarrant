# OpenWarrant 1.0.0-alpha.14: faster lanes, and the whole plan judged

This unverified alpha fixes how war lost Argos 0.8 trial 1 to plain git: 7 failed checks against 5, and 50 minutes slower. The changes are in the tool, not in instructions, so they cost a strong model nothing.

What is new for a user:

- **Every new lane starts with a warm build.** A new worktree of a Cargo repository gets its build dir seeded from the main checkout's. The third-party units are hard-linked; your own crates still build in each checkout.
  - It covers worktrees made by `war take/new --worktree`, and by plain `git worktree add` through a `post-checkout` hook that `war init` and `war upgrade` install.
  - The hook acts only on a new worktree and always exits 0. An existing hook is kept and runs first.
  - On the trial repository, a new lane's first test build took 482 s instead of 958 s.
  - `[worktree] seed = false` turns it off.
- **The whole plan is judged.** When `war done` closes the last open document, the configured `[verify]` reviews everything the plan changed, on the finished tree. That catches the paths between documents, which no single document's tests hold: app wiring, and a rule that must hold on every path.
  - **PASS** is one line.
  - **FAIL** exits 1 and opens a follow-up document with the findings, already taken by your session.
  - **UNKNOWN** says why, and opens nothing.
  - `[plan] review = false` turns it off.
- **`war new --prove "<claim>"` and `--review`** write claims and a review for the blind verifier without hand-editing the header.
- **The first take says what `war done` does, once per session:** it runs `[done]` on the change since the take, refuses paths outside `owns`, and sends agent claims to the blind verifier. The agent no longer has to learn this by probing.

Compatibility:
- Format 2.0 and the interop schemas are unchanged. The new `[plan]` and `[worktree]` keys are tool behaviour (FORMAT-2.0 §11, informative).
- 1.x repositories keep working, and 1.x `war admin seed` also hard-links build-script executables now.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
