# The Keshig's forecast is one ordinary card, not two stacked forecasts

A unit with two ways to hit the same target (the Mongol Keshig: shoot or charge) had its own hover card that stacked a full Shoot forecast and a full Charge forecast as prose. It lost the visual matchup every other attack shows (portraits, health bars, strength tables), ran to about 18 lines and spilled over the minimap.

What works: the ordinary `ForecastCard` for the right-click order (the charge), with the other order as one strip under the head (its key, the two strengths, its verdict and trade). The player still sees both options and nothing is picked silently, and the card reads like every other attack card. Pressing R switches to the shot's own ordinary card.

Lesson: when one unit gains a second way to act, add the second option as a short line to the shared card rather than forking a parallel card; a fork drifts from the shared card's later improvements (the health-in-words and matchup redesigns never reached it).
