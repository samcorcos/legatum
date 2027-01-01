## 2027-01-01: sites, natural wonders and two technologies show real amounts (#4879)

- **Why:** the maintainer (2026-12-31) on "50% corruption" in a city 12 tiles away: "is that one gold? Is that 20 gold? Does
  that mean food? … Like, what is the effect of that?" This continues
  [the decision of the day before](../2026-12/31-show-what-an-effect-is-worth.md) in places where a choice showed only a
  percentage or a score. The details below are the agent's choices.
- **What players see now:**
  1. India, choosing a city site: what corruption would take, and what cities within 5 tiles would add, on the city's first
     turn. "Corruption 13 tiles from the capital: −11 Food, −6 Production, −1 Gold or more."
  2. A natural wonder the new city would own at once: "Victoria Falls 1 tile away: +25% Food (+1 Food or more)".
  3. A natural wonder one of your cities could buy or grow over: "Agra would get +4 Food each turn."
  4. Scientific Method and Recursive AI: "+6 Science a turn with today's cities". The advisor says it for Scientific Method too.
- **Where the numbers come from:** the engine's city yields, worked out with and without the effect, from what the player can
  see (`crates/client/src/founding.rs`, `economy.rs::wonder_gain`, `TechOption.income_change`). The app repeats no formula. The AI
  never computes them.
- **Checked by playing:** `crates/wasm/tests/real_amounts.rs` makes each choice in saved games, plays the turn and compares.
- **The percentage stays, with no amount, when an amount could be wrong or reveal something:**
  - a tile that decides the number is unexplored, or a visible enemy stands on one;
  - a wonder near the site that the city would not own when founded;
  - Mongol cities, because the Silk Road bonus is known only once the city stands;
  - Roman veterans and overseas colonies, which start larger.
- **Provinces:** a city that would join a province starts on its governor's pick, so its amounts include the governor's 10% Production.
- **What the numbers leave out:**
  - A new city is counted at 1 population on its first turn. It earns more, and loses more, as it grows, so the card says "or more".
  - An enemy or a neighbour who takes a tile that same turn changes the result.
  - Food is counted before cities on the same roads share it.
  - The 5% that India's existing cities gain from a new neighbour is not shown.
  - Finishing the very last technology also starts turning Science into Gold, Food or Production. That is not in Recursive
    AI's number.
- **Left out: which city would win back the most from a Revenue Office.** The list of places to build covers only expensive
  buildings, and the Office costs too little to be in it, so this needs a new list. The technology's city forecasts already show
  each city's change with the Office.
- **No rule changed.**
