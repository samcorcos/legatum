## 2027-01-01: sites, natural wonders and two technologies show real amounts (#4879)

- **Why:** the maintainer (2026-12-31) on "50% corruption" in a city 12 tiles away: "is that one gold? Is that 20 gold? Does
  that mean food? … Like, what is the effect of that?" This continues
  [the decision of the day before](../2026-12/31-show-what-an-effect-is-worth.md) in places where a choice showed only a
  percentage or a score. The details below are the agent's choices.
- **What every amount means** (the same for a building's line in the build list, #4777): the city's own yields with the effect
  minus its own yields without it, with nothing being built, before roads share or carry anything between cities. It leaves
  out projects, a governor's boost, and Science turned into something else. The Guide says this once, above Natural wonders.
- **Why it promises so little:** the first version also modelled the governor's boost, the running project and the Science
  conversion. A review played the turn and found it wrong in seven cases, such as a city that runs a Gold project on
  Production it has already sent away by road.
- **What players see now:**
  1. India, choosing a city site: what corruption would take, and what cities within 5 tiles would add, on the city's first
     turn. "Corruption 13 tiles from the capital: −11 Food, −6 Production, −1 Gold at first."
  2. A natural wonder the new city would own at once: "Victoria Falls 1 tile away: +25% Food (+1 at first)".
  3. A natural wonder one of your cities could buy or grow over: "Agra would get +4 Food from it each turn." One you own says
     something else, the size of its own bonus: "Held by your city Agra, where that bonus is 3 Food a turn."
  4. Scientific Method and Recursive AI: "+6 Science a turn with today's cities". The advisor says it for Scientific Method too.
- **"At first", not "or more":** a new city is counted at 1 population. A Revenue Office can later make its loss smaller.
- **A known zero is said** ("no extra Science at first") and promises nothing later. It differs from "not known", which shows the
  percentage alone.
- **The percentage stays, with no amount, when an amount could be wrong or reveal something:**
  - a tile that decides the number is unexplored, or a visible enemy stands on one;
  - another city is ordered to be founded this turn, close enough to change the amount. A Settler that only moves does not count;
  - a wonder near the site that the city would not own when founded;
  - Mongol cities, because the Silk Road bonus is known only once the city stands;
  - Roman veterans and overseas colonies, which start larger;
  - Food from a wonder while Egypt builds the Royal Tomb, which takes the city's surplus Food;
  - Recursive AI for Egypt, which speeds up only what a city is building.
- **Egypt's extra Food** is Food, in the build list's words: "+4 Food. Surplus Food builds." Part can feed the city while the
  rest builds, so "Food or build progress" was wrong. It is never called Production. A Production wonder says it adds nothing for Egypt, and a Gold wonder says so for the Inca.
- **Where the numbers come from:** the engine's city yields, worked out with and without the effect, from what the player can
  see (`crates/client/src/founding.rs`, `economy.rs::wonder_gain`, `TechOption.income_change`). The app repeats no formula. The AI
  never computes them.
- **Checked by playing:** `crates/wasm/tests/real_amounts.rs` and `app/src/ui/realAmounts.wasm.test.tsx` make each choice, play the
  turn and compare it with the meaning above. The second also reads the text on the cards.
- **Also not shown:** the 5% that India's existing cities gain from a new neighbour, and a tile that an enemy or a neighbour takes
  that same turn.
- **Left out: which city would win back the most from a Revenue Office.** The list of places to build covers only expensive
  buildings, and the Office costs too little to be in it, so this needs a new list. The technology's city forecasts already show
  each city's change with the Office.
- **A natural wonder's card is up to 380 pixels wide in a short window** (1000x600), so that none of its kinds covers the selected
  Settler's buttons. At 340 the card of a wonder that adds nothing for your people still did.
- **No rule changed.**
