## 2027-01-01: Check city fire with the same orders on every card

- In #5007 the route warning counted a War declared this turn, but the attack and unit cards still assumed Peace. A Spearman could see both a fatal shot and a promise to reach the city.
- Use the player's view with immediate Wars and promotions for the engine's city fire forecast. Reuse that view for the same teams so each card can share the cached shots. A city out of sight can have grown since the player saw it. Tell the player when the forecast uses old information.
