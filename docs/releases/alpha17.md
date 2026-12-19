# OpenWarrant 1.0.0-alpha.17: a repeat that says how to see it again

This unverified alpha fixes the tool cause of war's loss on the cheap tier of Argos 0.8 trial 4.
- The agent cut its first `war take` short with `| head -5`.
- Every `take`, `ls` and `log` after that answered only `unchanged (<digest>)`. It looped for 3h37m without reading its document, and the arm was stopped.

What is new for a user:

- **A repeat names the way back.** A `war take`, `ls` or `log` whose answer this session already has says `unchanged (<digest>): given to this session already; ask again or --full reprints`.
- **Asking again is the way back.** A session that asks again right after an `unchanged` is given the whole text. The ask after that is `unchanged` again, so a repeat still costs one line.

Compatibility:
- Format 2.0 and the interop schemas are unchanged. The new behaviour is tool behaviour (FORMAT-2.0 §11, informative).
- 1.x repositories keep working.

This is an unverified alpha preview, not Stable 1.0. No deployment permission is granted.
