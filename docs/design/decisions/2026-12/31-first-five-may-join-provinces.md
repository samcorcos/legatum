# How the first five cities join provinces (2026-12-31)

*Changed on 2027-01-01: this unlocks [as soon as you have a province](../2027-01/02-first-five-join-once-a-province-exists.md), instead of waiting for the Industrial Age (#5373).*

**Decided by the maintainer:** from the Industrial Age, the first five cities may join provinces, as the player's choice. ([From tactics to grand strategy](31-from-tactical-to-grand-strategy.md): "sure, that seems fine to me.")

**Chosen by the agent, open to his correction:**

- **One button in the city panel.** "Join Gallia Narbonensis" in a city you run (it names the province), "Run this city yourself" in a province city. Each can be undone until the turn ends.
- **Up to five by hand, any five.** From the Industrial era a free place can go to any province city. The game does not remember which cities were the first five, and the city no longer has to border one you run, because a player who gave all five away has none to border.
- **The advisor mentions it once; nothing pops up over the map.** Issue #4846 asked for one offer when the era begins. A one-time advisor lesson (`joinProvince`) points at a city and its button, and never asks for an answer.
- **A lost city is offered a replacement only if you ran all five.** Anyone who gave a city away has shown they don't want the place filled.
- **AI empires keep the cities they run.** The same rule is open to them, but nothing in their play needs it.
- **A project stops when its city joins.** It would never end, so the governor would never get to choose. Any other build goes on.

Issue: #4846.
