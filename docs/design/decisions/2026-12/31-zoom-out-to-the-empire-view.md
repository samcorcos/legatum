# Zoom out to run the empire (2026-12-31)

**Problem (maintainer).** Trade, diplomacy and the world market are hidden. A playtester played almost a whole game without knowing they existed.

**Decided by the maintainer:**

- **The Empire view is the far end of the map's zoom.** "We are basically talking about zoom level here. And I mean that in the most literal sense." Close in, you move units. Zoom out and the map stays, but "the heads up display would totally change". He does not love a Map and Empire switch at the top of the screen, which an earlier concept had.
- **The far map uses symbols, not pictures of units.** "More iconography", "things that represent units as opposed to actual pictures of units". It should be attractive, but look like "a tactical view that you would get if you were running an empire", not like rolling hills. He named Supreme Commander, Europa Universalis, Hearts of Iron and Total War.
- **A preset beside the minimap** switches between the two zoom levels.
- **It holds the army** as well as cities, trade, diplomacy and the market.
- **It replaces** the Cities, Army, Diplomacy and World market windows: "yes, definitely".
- **Return goes to the next decision, wherever it is.** "You can basically think of return as like, what is the next decision I need to make."
- **It unlocks later, like missions.** "You've played enough, you've earned that abstraction." Before then it shows a lock, and hovering says when it opens. When it opens, every player is shown it, even one who skips the tutorial. He suggested the third Age, or a technology such as Bureaucracy, and asked for a recommendation. He does not want it tied to a number of cities: "if you're trapped at 4 cities and we'd set it at 5 and you can never trade with other empires, that feels bad."

**Chosen by the agent, open to his correction:**

- **It opens at the start of the Medieval Age** (`world_age >= 3`), for everyone at once, one Age after missions. Not a technology: a player who researched around it would never see trade, which is the problem being fixed.
- **Evidence** (16 games between six AI empires, rules as of 46acefe0b3): the Medieval Age began on turn 57 to 79, median 72, and the first Roadworks was finished on turn 57 to 124, median 73.5. None of 176 trade deals came before the Medieval Age, and 47 of 7,365 market trades did. AI empires had a median of 3 cities founded by then. People may play at a different pace.
- **Only the view is locked, never an action.** Before it opens, a rival's portrait still leads to Peace, deals, offers and War, and a material in the top bar leads to the market. Some Classical missions already need a gift or a treaty, and 14 of the 16 games had a market trade before the Medieval Age.
- **One queue** feeds the turn button, its label and Return: a city under attack, offers, units, then cities and materials. An offer opens on a card while units still wait. Nothing leaves the queue until it is answered. A shortage of materials can wait, and ending the turn anyway stays possible.
- **The camera never rests half way.** Let go between the two views and it settles on the nearer one. Going back returns to the place the player left. The game's own camera moves never open the Empire view.
- **The buttons read Tactical and Empire.**
- **Technologies add things to do in the Empire view and never hide numbers there** (pillar 5). Engineering brings roads and trade routes, each discovery adds a material to the market, and Railways lengthens roads. These links are already in the rules; the view announces them. Rejected: hiding rival prices until Printing Press.

The clickable prototype was played and criticised by ChatGPT and Gemini. No first-time player has tried it.
