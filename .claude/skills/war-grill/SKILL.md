---
name: war-grill
description: "Grill the user about a piece of work until you hold their whole intent, then write it as an OpenWarrant work doc. Use when the user says grill, or before a work doc is written."
---

# war-grill

The aim is that you hold the user's full intended vision, in their words and
with their reasons, rather than a summary of a planning document. Adapted
from Matt Pocock's grilling method (mattpocock/skills at `3cca18b`, MIT:
[LICENSE.mattpocock](LICENSE.mattpocock)).

1. Read first. Inspect the code, the open work (`war ls`), finished work on
   the same subject (`war log <words>`) and anything the user points at. A
   question the repository can answer is yours to answer.
2. Grill. Ask one question at a time, each with your recommended answer and
   what it trades off. Walk every branch of the design until it is settled:
   the outcome, who it is for, what is out of scope, the edge cases, what
   done looks like and how it would be shown. Press on vague answers. Use the
   harness's question tool where there is one.
3. Keep going until you can state the intent back and the user agrees with
   it, with nothing left you would have to guess. Routine choices inside that
   intent are yours; the user's time is for what only they know.
4. Write it down. `war new "<title>" --owns "<glob>" --done "<test command>"`
   writes `work/<slug>.md` and takes it; add `--open` when another session
   will do the work. If it names a similar document, read that one: extend
   it, or say why yours differs with `--distinct "<why>"`. Then edit the file:
   - the body: the problem, the outcome, each decision with the user's
     reason, what is out of scope, and any question still open;
   - `[[done.prove]]`: one bounded `claim` per acceptance point, each with a
     `cmd` or an `agent` instruction, and at least one with `refuses = true`
     that shows the control turning bad input away;
   - `after` for work that finishes first, `context` for what to read first.
5. Run `war check`, show the user the document, and fix what they correct.
