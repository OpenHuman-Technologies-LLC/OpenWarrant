# OpenWarrant 1.0.0-alpha.16: checks that outlive the call, and deleted assertions in view

This unverified alpha fixes two tool causes of war's loss in Argos 0.8 trial 3.
- On the strong tier, checks tied, and war used 127.4M tokens against plain's 68.6M.
- On the cheap tier, war failed 10 acceptance checks against plain's 5.

What is new for a user:

- **`war done`'s `[done] run` commands no longer hold you past your call's limit.** In trial 3, two `war done` calls blocked 528 s and 600 s on a whole CI gate.
  - The commands now carry on detached, like the verifier since alpha.15. `war done` says `done.verifying` (exit 2) and records nothing.
  - Your next war command says once when they finished, and `war done` again records them without a second run.
  - A command whose tree changed while it ran is UNKNOWN, never PASS.
- **The blind verifier is told which assertions and tests the change deletes.** This covers the assertions and `#[test]` lines that are not put back in the same file, for one document and for the whole plan.
  - In trial 3 an agent turned a failing `assert!` into an `eprintln!` five minutes before tagging, and no check read it.
  - The list is a fact for the verifier to judge, not a rule for you.

Compatibility:
- Format 2.0 and the interop schemas are unchanged. The new behaviour is tool behaviour (FORMAT-2.0 §11, informative).
- 1.x repositories keep working.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
