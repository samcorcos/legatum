# Printing Press passive map expansion and fogged details (2027-01-02)

Issue #5341.

**Decided by the maintainer (2027-01-02):**

- Sam (2027-01-02 03:55 UTC): *"hmm, maybe on the maphacking... in eu4 you don't see their military units but you do get to see other details about them. so yeah, maybe you reveal the whole map and you see more details behind the fog, but not where military units are stationed and stuff... we can play with this. though on this game im not sure exactly what details you woudl want to see beyond what you can already see through the fog (borders, city population, improvements, etc...?). use your judgment and we can iterate. id say if the map extension reached a civ yo uhaven't met, yo ushoudl meet them at that point."*
- Plan presented (2027-01-02 04:01 UTC):
  - Start at 5 hexes beyond owned borders when `Printing Press` is learned (borders/cities already see 1–3 hexes), then +1 hex every 5 turns.
  - Live through fog for met empires only: city population and tile improvement kind — keeping pillage (which leaks raiders), Works/buildings, and units/armies strictly hidden.
  - Diplomatic contact triggers on owned/city tiles in reach (ignoring units, checking previously scouted tiles too).
- Sam (2027-01-02 04:04 UTC): *"great, please kick off all the things we discussed here. do as many in parallel as you can."*

## Rules

- **Unlocking technology:** `Printing Press` (Renaissance; both Industry and non-Industry trees).
- **Geometry and pace:** When any living member of a team knows `Printing Press`, the team's expansion clock starts on that turn (`GameState::printing_press_start`). Reach is `5 + (turn - start) / 5` hexes from any tile currently owned by that team: 5 hexes at start, then +1 hex every 5 turns. Allies' land does not count, and explored tiles stay explored if borders later shrink.
- **Exploration:** Runs once per turn in `resolve_turn` after borders are final and before `barbarians::end_of_turn`. Uses a dedicated helper that marks only newly explored tiles as explored; already-explored tiles are left untouched so remembered ruins, pillage state, and city damage are never refreshed.
- **Automatic contact:** Checks every tile in reach (not only newly explored ones, so empires settled on previously-explored land are met) for owned tiles and city tiles only. Never checks units, aircraft, or barbarian camps, and never adds expansion rings to `native_visible_tiles`. Contacts are collected across all qualifying teams from the same pre-update snapshot and applied mutually so seat order cannot matter. Dead teams, barbarians, and legacy `contacts: None` saves are skipped.
- **Fogged details (met empires only):** Once a team knows `Printing Press`, `view.rs::build_player_view` overlays live city population (before `CityView::observed`, so fogged city strength matches) and live tile improvement kind for empires the team has met (`DiplomacyState::knows`). `CityView::population_known` tells screens explicitly when population is current.
- **What stays hidden:** Pillage damage stays as last seen (so raiders are not leaked), city buildings and Works stay private (`CityView::detail`), and enemy units, aircraft, barbarian camps, city HP, and Walls damage stay hidden outside live sight. Unmet empires receive no live population or improvement overlay in human, AI, or guest views.
- **Forecast and AI parity:** `PlayerView::map_expansion` exposes current radius and turns until the next ring to both the UI and `crates/ai/src/search/determinize.rs`, so search rollouts preserve the exact clock without restarting it.
