# Rules for AI agents working on Coucou Player

## Only change what was asked (Coucou, 2026-12-04)

Coucou noticed changes he never asked for, and was not happy with them. To prevent that:

1. **Change only what the request names.** No extra "improvements", restyling, refactors, renames, re-alignments,
   colour/spacing tweaks, new design rules or doc edits beyond what was asked.
2. **Side effects need permission first.** If doing the request properly seems to require touching something else
   (e.g. moving another element so it does not overlap), stop and ask before changing it, explaining why in plain words.
3. **Unclear request → ask.** When a request can be read more than one way, ask which one is meant instead of guessing.
4. **Report every change.** At the end, list each change made, file by file, so nothing slips by unnoticed. Flag
   anything that goes beyond the literal request.
5. **Keep the diff small.** Before finishing, review `git diff` and undo any line that is not needed for the request.
6. **Never commit or push** unless Coucou explicitly asks.
