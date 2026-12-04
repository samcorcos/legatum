## 2026-12-03: Gold forecasts follow the order core pays in

- Core (`rules/mod.rs::resolve_turn`) pays unit and Siege upgrades and city purchases first, then reserves Buy a city, then moves gifts in list order, each capped at the Gold left (`gifts::apply_gifts`); aircraft upgrades are paid later, in the ranged phase.
- `freeGold` (Give Gold, offer forecasts and refusals, quick trade, Buy a city) took only promised Gold off the treasury, so with 200 Gold and a 100-Gold upgrade queued it allowed a 150 gift that arrived as 100. It now starts from `goldAfterPurchases` (`productionPurchases.ts`), and a queued gift line says what will arrive.
- An offer replaces the one queued to the same team, so its forecasts leave that order out (`diplomacy.withoutOrdersTo`), as quick trade already did.
