# OpenWarrant 1.0.0-alpha.15: the verifier no longer holds the agent

This unverified alpha fixes how war lost Argos 0.8 trial 2 to plain git on the strong tier. Checks were tied (18/18 scope, 7/8 hold-out in both), and war used 150.9M tokens against plain's 68.6M.

The blind verifier takes minutes, and a harness ends a shell call after about two. So the agent ran `war done` in the background and guessed how long to sleep before checking. It slept 217 minutes, against about 65 minutes of actual runs. The fix is in the tool, so it costs a strong model nothing.

What is new for a user:

- **`war done` waits only as long as its caller may.** That is about 110 s from a shell, the MCP limit over MCP, or `OPENWARRANT_CALL_LIMIT`.
  - Then the verifier carries on detached, and `war done` says `done.verifying` (exit 2), recording nothing.
  - Your next war command says once when the verifier has answered. `war done` again records the verdict at once, without a second run.
  - Meanwhile you can take the next document.
  - The plan review works the same way: a bare `war done` records it.
  - A verifier that dies without a verdict is UNKNOWN, never FAIL.
- **A FAIL prints the verifier's whole reason,** up to 600 characters. Before, it was cut short, and agents dug through `.git/ow` for the rest.
- **The default `[verify] timeout` is 600 s** (was 300), now that a slow verifier holds nobody up.

Compatibility:
- Format 2.0 and the interop schemas are unchanged. The new behaviour is tool behaviour (FORMAT-2.0 §11, informative).
- 1.x repositories keep working.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
