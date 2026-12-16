# One rule names what Next opens (2026-12-16, issue 2052)

- The rule for "what does Next open" had three copies: the turn bar (`ui/SeatBar.tsx`), the phone shell (`mobile/sheets/turnRows.ts`) and the desktop console (`desktop/Console.tsx`). When the queue became nearest-first, the console's copy kept the old rule (no `view`, wrap by `kind`), so its turn block could name one unit and open another.
- The rule now lives once in `turnFlow.ts::nextStep(decisions, selection, view)`, beside `nextDecision` and `topDecision` that the store calls. A new surface that names the next decision calls it; it never rebuilds the rule. The desktop and phone layers may not import each other (`desktop/boundary.test.ts`), so a helper both need belongs in a shared module from the start.
- Not covered here: `ui/turnLead.ts::ctaDecision` still spells the same rule out for the unit card's step-back check.
- Still open (issue 2076): the Return key calls `nextDecision()` with no wrap (`screens/gameKeyHandler.ts`), so when the label wraps back to the most urgent class the key opens something else than the block names. The click and the label agree; the key is a separate decision.
