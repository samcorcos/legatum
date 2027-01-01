# The governor's Forge question is a stop in the turn's queue (2026-12-31)

**What the maintainer said:** in a two-player game on 30 December 2026 he liked that the governor asks first, but "the UI for that was a little weird". He expected it to feel like the normal choose-production step, answered by pressing Return.

**Decision (Claude's design, from the idea on #4859):**

- Each asking city is a stop in the Return queue, with the cities that need a build. It opens on its build list, where the Forge's own row is the governor's question, with Buy still on it. It has no second row in the list below.
- Return builds it and goes on to the next decision. "No Forge here" also goes on, and the governor never asks again in that city.
- Return counts only when the question has been on screen for 0.6 seconds since it opened and since the last press of Return. Tapping or holding Return, on the map or on the question's own buttons, never spends Iron. If the player has scrolled the question out of view, Return brings it back before it can answer. A click on any of the question's buttons in the first 0.6 seconds does nothing either, because the next city's buttons land under the pointer. Z takes back an answer.
- A city whose question has been shown no longer holds the turn, this turn or later. The question stays on its build list until it is answered. This follows "It asks once for each city that is ready" (`29-provinces-shape-names-and-prompts.md`). The game remembers it until it is reloaded.
- A city is a stop only while there is Iron for its Forge after this turn's other orders.
- The card over the map keeps only the offer of a city to run yourself.

**Why:** one way to answer every production question, and a bigger empire doesn't get a longer turn: one press of Return for each question.

Issue/PR: #4859.
