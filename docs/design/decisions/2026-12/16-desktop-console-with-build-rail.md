# Desktop UI: layout D, a console with a build rail

**Date:** 2026-12-16 (issue 2018, pull request 2019)

**Decision:** The desktop UI is rebuilt to layout D of the zero-base review: one console along the foot (minimap left, the selection in the middle, the turn button right, as in Civ), a rail on the right edge only for a city's build list or the turn report, and full pages for Research, the Victory race, Empires, Cities and Army instead of dialogs over a dimmed map. The design is `docs/design/desktop-native/02-spec.md`; the build order is `docs/design/desktop-native/03-plan.md`.

**The maintainer's words:** "That makes sense to me. I say we go for it. Let's go with a D your recommendation."

**What he looked at:** the four layouts (A Civ frame, B console, C floating instruments, D console with a build rail) at 1000×600 in three states (turn, unit selected, city selected), and the 31 screens of D, as pictures rendered from the prototype. He did not see the 1440×900 renders.

**Why D (the agent's recommendation, which he accepted without adding reasons of his own):** it keeps Civ's positions for the core controls, which is the bound he set on 2026-12-15; the selection, the forecast, promotion and the advisor each get a fixed place, so nothing is placed over the map; and a city's 20 or more build choices get a list with room to say what each one does. Clear map in the mock at 1000×600: turn 77%, unit 77%, city 56% (today 56 / 28 / 28).

**Not chosen:**
- A, the Civ frame: familiar, but four separate places to look.
- B, the console alone: build choices as a shelf of cards is cramped for 20 or more items.
- C, floating instruments: the most map, but controls over terrain read poorly and nothing has an edge to sit on.

**What this does not settle:** the decision was made on a static mock, and the clear-map numbers are the mock's, not the running game's. Each of the nine increments in the plan is still its own pull request with its own reviews. Until an increment ships, the current rules in `legatum-ui` govern the shipped desktop UI.
