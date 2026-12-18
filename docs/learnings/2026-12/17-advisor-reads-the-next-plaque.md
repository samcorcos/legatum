# The advisor's decision step reads the Next plaque's words from the DOM

Date: 2026-12-17 (issue 2131)

`ui/Advisor.tsx` builds `turnLabel` at render time from the DOM: the desktop seat bar's `.cta-label`, the old phone
dock, or in the shell the `[data-advisor-target="turn-next"]` plaque's `aria-label` minus "Next decision: ". The
"Answer this first" step then says `Tap ${turnLabel}` (`ui/advisorModel.ts`). So renaming what the plaque shows
(here a faction act's short name, `decisionWords.ts::goalShortName`) renames the advisor's step too, with no change in
the advisor. Check the toast's wording whenever the plaque's words change.

Two things that cost time staging it in an e2e:

- The Advisor does not subscribe to every store field it reads through `useGame.getState()` (for example
  `goalDecisionSeen`). Setting such a field from a test leaves the card stale while the plaque, which does subscribe,
  moves on. Drive the change through the UI (the toast's `Not now`) instead.
- Strategy tips (`advisorTips.ts::strategyTip`) never show before turn 3. A turn-1 fixture that wants a tip must set
  `view.turn` to 3 or later.
