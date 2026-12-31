# Limited wars (Beta): armies occupy, treaties annex

**Update, 29 December 2026:** these are now the rules of every game, with no setting ([decision](29-limited-wars-standard.md)).

User, 29 December 2026: “every war is a war of extermination” in Civ, and here too. “You could occupy the whole country and then give back almost all of it.” “Conquest snowballing should really trigger a violent response from neighbors, because they know with near certainty that they're going to be next.” He asked for a beta he can switch on to feel it, designed by three model families until they agreed (issue 4041: gpt-6.3-astra, gemini-4-neon and Claude each wrote a proposal, then agreed on the third round).

**Principle.** Almost every war in history was a limited war: fought for something, ended by a treaty, and most of what was taken was given back. A war here should be able to end the same way. Extermination stays possible, and it should be slow, tiring and dangerous.

**Changed 30 December 2026:** the words “can't be razed” below no longer apply. An army can raze a city it occupies, one population a turn (user, issue 4196; `docs/design/decisions/2026-12/30-raze-occupied-cities.md`).

**Changed 31 December 2026:** a Peace that hands cities back can now ask their owner for Gold and one strategic resource, and conquests are weighed by the conqueror's position ([decision](31-payments-for-peace.md)). A city now brings 4 conquest points and the line is 12.

**Decided for the beta** (`RuleExperiments::limited_wars`, off by default):

- **Occupied is not owned.** A captured city keeps its legal owner. It pays nobody and can't be razed. An empire lives while it owns a city, held or not.
- **Peace names the cities.** Either side offers a Peace that says who keeps what. An unnamed occupied city goes home. A side may also ask for a city it never took, except a capital; the other side must agree, and it counts double.
- **Greed unites the neighbours.** Each city annexed or destroyed is a conquest for 20 turns (2 for an original capital, one more if the army never took it). At 3, the team becomes the coalition's target and AI empires that can reach it and have met it join. The peace table says so before anyone signs.
- **Tired wars end.** *(Replaced 31 December 2026: weariness costs Gold and never ends a war, [decision](31-weariness-never-ends-a-war.md).)* Weariness is 3 a turn, 4 a unit lost and 15 a city lost. It costs up to half of city Gold. At 100, or with every city occupied, Peace comes two turns later and each side keeps what it holds.

**Considered and left out:** a war score that buys cities (hidden arithmetic), Gold in a settlement, client states, peace between more than two teams, a combat penalty for tired armies (it punishes the losing side twice). A third of a rival still falls in one war, so this slows conquest; it does not forbid it (pillar 10).

**What would change it:** fewer than half of three-conquest treaties draw a second front within five turns, wars still last more than 30 turns, or most of them end by the clock and not by a signature.
