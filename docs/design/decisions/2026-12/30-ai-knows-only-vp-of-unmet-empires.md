# The AI knows only the VP of an empire it has not met (2026-12-30)

**Decision:** An AI empire plans from what a player in its seat could see on screen. For an empire it has not met, that is its seat, whether it is alive and its VP. This holds at every difficulty.

- One filter does it, where a planning brain receives its view: `crates/core/src/view/unmet.rs::hide_unmet`. It covers AI seats, search rollouts, deal quotes, stand-ins for absent players and the in-game advisor. It uses the same contact rule as the screens (`app/src/empires.ts::unmetTeam`).
- It hides the empire's people, Gold, army, economy, Science, era, number of cities, missions, great deeds and AI level, and its wars and treaties with others (the Relations table hides those until you have met both sides).
- Each hidden number becomes the average of the empires the seat knows, its own included. A blank army would read as "defenceless". The guess uses only facts the seat may see. The AI level, which now sets the handicap ([easier levels](30-easier-ai-handicaps.md)), is taken to be the strongest among the AI empires the seat knows, so in a game with one level for all it is right.
- A treaty forecast or a coalition's member list that would bring in an empire the seat has not met says only that there is one, as the screens do ("an unknown empire"). The view names one of the living unmet empires, the one with the fewest VP first, whichever it really is. The same goes for the founder or former owner of someone else's city, and for the first empire into an era.
- The map does not tell it which unmet empire owns a city, unit or tile, as the screens draw them all in one grey. Each owner in sight is given one of the unmet seats, in order of the position of their cities, so the VP of a seat is not tied to its land. One empire's land stays together. The holder of a captured landmark is shown the same way. Contact shows the real owner. The AI remembers nothing about a rival until it has met it, so what it saw under a stand-in never passes to the wrong empire.
- Out of sight, the strength and Walls bar of an unmet empire's city are worked out for an ordinary empire of the guessed era, from the Walls level every screen shows. In sight they are the numbers on screen.
- Byzantium is quoted no price for a city of an unmet empire, as the Buy city button does not appear there. A quote names the owner and counts guards out of sight.
- It may not offer a treaty to an unmet empire or declare War on one, as the Diplomacy panel lists none. The exception is the coalition's target, which the screens offer War on. A refusal for one seat only would show that it is an ally's ally.
- Hard still prepares for an early rush. It guards its capital when the chance that an unmet empire plays a rush-capable people reaches `rush_prior_percent`. A player can work out the same chance.
- Search draws the peoples of unmet empires at random for each sampled world.
- Easy and Normal change too. Their recorded results move once, because the rule is about fairness, not strength.
- Hard is slightly weaker for now, and the human gate failed. The maintainer accepted that loss for this change only (2026-12-30: "sure that seems fine to me"). [Numbers and the question he answered](../../../status/ai-landings/2026-12/30-only-vp-of-unmet-empires.md).

**Why:** Principle 2 of the AI empires charter: the AI "may use only what a player in its seat could see on screen, including about empires it has not met". Before this, Hard knew from turn 1 whether Sparta was in the game.

**Kept on purpose:** cities, units, wars and treaties keep their real numbers (`CityId`, `UnitId`, `war_id`). Orders and the AI's memory need them to name the same thing from turn to turn. A new game gives them out in order, so a program that studied them could guess a seat. No planner does: they only test whether two are equal, break ties and seed random draws. Nothing in the filter is ordered by them where a seat is at stake.

**Not covered:** the view sent to an online guest's browser still holds these facts, although the screens hide them (#4185).

Issue: #4157.
