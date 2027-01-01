# 2026-12-31: Deposits run out, and nothing is endless

Follows [resources cost once](31-resources-cost-once.md). The first part, deposits that run out, shipped with this file. The second, works that use materials, followed, and then [the trading screen](31-trading-screen.md). The technology dates are agreed and not built yet (#4768).

**Decided by the maintainer:**

- **A deposit holds a limited amount and runs out.** Before, "I just get 4 coal per turn forever. It doesn't feel like selling them costs me anything." If the supply ends, "that changes the way that I think about selling my resources because I have to think about it now for the future". He compared it with StarCraft.
- **Deposits come in different sizes.** A few hold more than an empire can use, and may last the whole game. Smaller pockets elsewhere mean "you're not totally locked out", but they are "still not easy to get to".
- **The game shows it clearly:** which deposits are bigger, how much is left, a warning before one runs out, and the advisor. He approved the mockup: a bigger medallion for a bigger deposit, with a ring that shrinks.
- **It goes into the base game,** not a beta.
- **No goods from nothing.** "steel should not be infinite… none of the resources should be infinite. Things should feel scarce, but they also shouldn't be tedious and annoying to manage."
- **What you make is always a combination,** as in Factorio, in proportions that need not be equal. No one-for-one trades. A Forge costs 40 Iron and 20 Coal, a Munitions Works Niter and Iron, a Fertilizer Works Niter and Coal.
- **Later technologies raise what a mine gives,** and empty the ground faster: Steam Power 1 more from Iron and Coal mines, Electricity 1 more from every mine and well.
- **Never open a building before its materials can be reached.** He suggests a Mining technology that reveals Iron, and Iron Working later for Coal and the Forge.
- **The market is left alone.** "I don't think we should artificially affect the market at all." Prices move because players buy, sell and hoard. An agent's proposal to raise prices as the world's deposits empty is rejected.
- **No clicking every turn.** Buying 10 Coal turn after turn is "super annoying". He suggests a standing order: keep 100 Coal, while Coal costs less than 4 Gold.
- **The number of deposits is not halved** for now. Limited deposits may solve the same problem.
- **Nuclear Fission leaves the game.** It returns in a beta with nuclear weapons, around the 1940s (#4767).
- **In an average game, technologies arrive near their real years.** An average game is how the AIs play. Costs are the lever. Rushing one era ahead stays possible, and skipping far ahead does not.
- **Diplomacy handles most faction balance,** such as rivals joining against Sparta when it gets too far ahead (#3937).
- **The game's view of history gets its own document,** and a historian reviewer reads changes against it.

**The agent's choices, which he left open:**

- Sizes: Small 30, Medium 60, Large 120, Vast 250. Each start's own Iron is Medium.
- What is left in a deposit is public on explored land, even out of sight, like roads. There is no hidden number to guess. So a player who watches a rival's deposit can tell whether it is being mined. We accept that: it makes the end of a rival's supply something to plan for.
- Germany is still paid double, and its ground loses only half of what it is paid, so its strength is not also a faster end.
- An empty deposit's tile becomes ordinary land.
- Fracking is left out. It would arrive around turn 230, and the median game between AIs ends around turn 267.

**Trading should be as much fun as in Offworld Trading Company (maintainer, same day):** "If we can make the trade component of this almost as fun as off-world trading company, this would be incredible." He pointed to its automatic buying, which keeps a supply filled while the price stays under a limit. What its screen does, seen in recorded games of [two](https://www.youtube.com/watch?v=iacuROR4iDc) [players](https://www.youtube.com/watch?v=mmCgAryqNBo):

- Every material has one row beside the map at all times: what comes in or goes out, what you hold, and the price with its recent history drawn behind it.
- A plus and a minus on that row buy or sell a fixed amount at once. There is no form.
- When buying or selling is automatic, the row shows the money it costs or earns in place of the amount held.
- Its players asked for what he describes: automatic selling took materials their own works needed, and buying had no price limit ([one thread](https://www.stardock.com/games/article/483980/price-based-trading-stockpiling-options-ui-features), [another](https://www.stardock.com/games/article/478636/auto-buy-behavior-in-release-build)).

**His answers to the sketch of the trading screen (same day):**

- The sketch "seems fine", but "complicated is the word. There's a lot of numbers." He understood it at once and expects a less experienced player will not. It must stay "simple to use, even though there really is a whole market mechanism underneath it".
- Teaching it is "really important": people must learn how to use it.
- News names who traded, as a public market would: "You can have like a news tab on who's trading what".
- Take the simple core mechanics of the best games, "without overcomplicating them, and bring those together in a way that makes the game really fun". [What makes Offworld fun, and what we take from it](../../research/offworld-trading-2026-12-31.md).

**How the works use materials (the agent's choices, the second part):**

- Each works uses two of its first material and one of its second for three goods: Forge 2 Iron and 1 Coal, Munitions Works 2 Niter and 1 Iron, Factory 2 Steel and 1 Coal, Chip Fab 2 Silicon and 1 Machines. One pattern is easy to remember. A Haber–Bosch Plant turns 2 Coal and 1 Iron into 3 Niter: the process ran on an iron catalyst.
- Every chain now needs Iron: without it, own or bought, an empire can build nothing newer than Classical land units. Every start has an Iron deposit, and the world market and deals sell the rest.
- A works that is short waits. It never takes what a build has set aside or what the next build in a queue costs, so there is no "how much to leave" setting, which he had rejected.
- Mining costs 28 Science in the Ancient era and does one thing: it reveals Iron. Iron Working needs it, and reveals Coal.
- Sending Production by road no longer needs 10 spare Steel for each road. Factories now use Steel every turn, so the rule would have switched road support on and off without the player doing anything.
- Deposits hold more than in the first part: Small 50, Medium 100, Large 200, Vast 400. With the first sizes and works that use materials, the typical AI empire had no Iron left by turn 250 and built fewer than half as many Munitions.
