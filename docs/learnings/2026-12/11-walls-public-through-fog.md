# Walls are public through the fog

Date: 2026-12-11.

**What changed.** `view.rs::player_view_detail` now overlays a fogged city's current Walls (`walls`, `walls_level`, `walls_upgrades`, Citadel, Star Fort, Walls of Constantinople) on the remembered observation; the map's Walls ring (`data.ts::wallTierOf`) no longer needs the city in sight. A remembered breach also ends once the city's Walls are rebuilt (`walls_breached_by` cleared when the city has none now). `TileMemory` is unchanged, so state hashes and saves are unaffected and all 12 determinism pins stay byte-identical; the AI sees the Walls too, so its decisions change and the runner's mixed-AI tape pins (`crates/sim/tests/pins.json`) were repinned with `tools/sim/repin.sh`. Old-rule tests that asserted hidden fogged Walls (core visibility equivalence, the AI breach test, the app fog snapshot) now assert the public Walls.

**Why.** A traced Hard AI-vs-AI game showed Rome's second-war picker choose India's capital Agra because its memory still showed Agra without Walls; it declared war, saw the Walls the next turn, retargeted, and still lost units on the capital. The AI already had a public hint (`walls_building`) and a stale-intel guess (`aged_city`), but every target filter that reads `city.walls` raw trusted the old picture. Making Walls public fixes every such filter at once, for every faction, and costs a human player almost nothing (the Walls ring is visible on the map anyway once the city is explored and seen).

**Gotcha.** The Walls' damage still comes from memory: Walls first raised out of sight show undamaged, and damage dealt out of sight is not shown until the city is seen again.
