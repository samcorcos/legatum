# A building's `yields` leave out Germany's Food cost

2026-12-23. `TechUnlock.yields` comes from the building's own stats. Germany's 1 Food for each production building is added per city in `economy.rs` ("Industry: -N Food"), so a test on `yields.food` says a German Workshop or Forge doesn't change Food. UI that shows or hides something by a building's Food must also check `faction === 'Germany' && isProductionBuilding(building)`, as the city panel and the technology detail do. Both the docs and UI reviews of #2837 caught this.
