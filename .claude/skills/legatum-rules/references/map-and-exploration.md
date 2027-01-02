# Map, exploration and vision

Part of the Legatum rules reference (index: `index.md`). Answers: How are maps and founding sites generated, how do ruins and sight work?
Moved verbatim from `game-rules.md` on 2026-11-22, in the original order; the original section headings are kept inside.

## 7. Map and exploration

**Balanced founding sites (designer, 2026-11-07; RULES_VERSION 24).** Every empire's founding territory, the start tile plus ring 1 (the seven tiles a new city owns and works), totals exactly **8 Food and 8 Production** (`mapgen.rs::START_FOOD`, `START_PRODUCTION`, counted as terrain yields before the city center's own bonus). After the starts are picked (and India's seat chosen), `balance_founding_sites` sculpts ring 1: water never changes, land becomes Grassland, Plains, Forest or Hills (a Mountains, Desert or Tundra tile in ring 1 is replaced too; no mountain is ever added), and the start tile itself only flips between Grassland and Plains. Among the exact solutions it picks the one that changes the fewest tiles, ties broken by a seeded draw (`LAYER_BALANCE` 8). Bonus resources stay out of ring 1: the two guaranteed Food/Production bonuses go exactly two hexes out (`resources/placement.rs`), the guaranteed Copper is two out, Iron three to five, and every other deposit is beyond three, so the ring's count never changes when a resource is revealed. A start with more than two water tiles in ring 1 is not a candidate (`START_MAX_RING_WATER`; with three the target is unreachable because water yields no Production). `validate` rejects a map where any start's ring differs from the target or holds a resource. Everything beyond ring 1 stays as generated, including strategic deposits and radius-2 production (the 2-unit floor above still applies to radius 2). The search's `site_quality` treats the founding territory as its fixed totals, so quality bands and spread are judged on what lies beyond it.

**Rival humans (rules 191, #3994).** With humans on two or more teams, `mapgen.rs::pick_starts` favors the greatest minimum hex distance between human opponents. It compares feasible quality bands at the same early production floor, taking the higher band on ties. Within a band, `improve_starts` favors that distance before quality spread. In a free-for-all, `spread_humans` then checks every subset of the chosen sites of the right size. Team games retain their connected groups. This bounded search can still leave AI neighbors close. Solo, AI-only and single-human-team games take the first feasible band as before.

After selection, `assign_faction_starts` (`crates/core/src/mapgen.rs::pick_starts,assign_faction_starts`, generalized from `assign_india_starts` in rules 163, #2212) swaps already-picked starts in fixed priority order (India, Rome, Mongols; deterministic seat tie-break) so each receives its highest-scoring site while preserving the quality spread, team spacing and minimum distance between rival humans:
- **India:** most passable land within radius 8 (clustered city network).
- **Rome:** most passable land tiles in the `6..=10` ring strictly closer to that start than any other (open barbarian frontier space).
- **Mongols:** most flatland (`Grassland`/`Plains`) tiles within radius 5 (cavalry maneuverability).
No other faction has a start preference; picked starts are only swapped, never regenerated, so map generation cannot fail due to the pass. An earlier broad terrain lean across all factions was measured and left out (`docs/sim-results/start-lean-2026-11-02.md`); rules 163 adds only Rome's frontier and Mongols' flatland swaps alongside India's existing land swap (see `docs/design/decisions/2026-12/18-faction-start-biases.md`).

**Rivers (rules 112, #1013).** Deterministic hex-edge rivers are traced downhill from highlands (hills/mountains) to coastal vertices during map generation (`crates/core/src/rivers.rs::generate`, `LAYER_RIVERS = 9`, called in `mapgen.rs::try_generate` after Coast placement). Tributaries merge cleanly into existing rivers without loops or inland dead-end stubs (`rivers::validate`). Stored symmetrically as a 6-bit mask on `Tile::river` and exposed publicly on explored tiles via `TileView::river`.

**Ruins**: trigger on landing for empires, never barbarians (`crates/core/src/rules/units.rs::explore_ruin`).
The 24 equally likely roll slots pay Gold (9 slots, 40), Science (9 slots, 25), +1 population
(2 slots, if a city exists), or a free Scout (4 slots, if a spawn tile exists); unavailable
population or Scout rewards fall back to Gold — or to 25 stored Science (`RUIN_SCIENCE`) for a no-Gold empire such as the Inca (`data::no_gold_rules`), which also takes the 9 Gold slots as Science (`crates/core/src/rules/units.rs::explore_ruin`).
Since rules 103 each ruin's slot is fixed when the map is made: it is drawn from the game seed and
the ruin's tile alone (`rules/units.rs::ruin_roll`, `rng::purpose::RUINS`), never the turn, the
continuation dice stream or which unit enters, so a seed always hides the same rewards. Players
and the AI still cannot see a ruin's reward before it is found (the AI values every ruin with the
same `ruin_bonus`). The fallbacks still depend on the finder (a city to grow, a free tile for the
Scout).
Athens receive the same reward as everyone else, plus 20 stored Science on every ruin
(`crates/core/src/rules/units.rs::explore_ruin`).
The scripted AI sends a nearby idle military unit to a known safe ruin when its `ruin_bonus`
outweighs travel, lost fortification, injury and the value of its current city post; emergency
defence and attacks take priority. Scouts still rank ruins with frontier exploration. A Settler
with no worthwhile founding site may take a nearby own-border ruin on a short, safe route; a
threatened city garrison retains its high defensive value (`crates/ai/src/military.rs::collect_ruins`,
`crates/ai/src/civilians.rs::idle_settler_ruin`, `crates/ai/src/civilians.rs::choose_frontier`).

**Vision**: unit sight is 2 by default, city sight 3 (4 with Flight); Hills give either source +1 sight, and a Mountain gives a unit +2 (`data::sight_bonus`; only Swiss units stand there, rules 179). The Mongol
Scout no longer sees further (the Mongol Outrider and its sight 3 were removed with the Keshig, 2026-10-17):
every unit sees `data::UNIT_SIGHT` (2). No technology extends sight (Salvage Protocols was removed).
Each team always sees every tile owned by any of its members and every tile within one hex of that
land, regardless of terrain, line of sight or distance (`visibility.rs::native_visible_tiles`,
`add_territory_sight`). This applies to AI views and shared team sight too. Outside that territory
visibility, a tile within the radius is visible only when its hex line is unblocked. The blocking
tile itself remains visible, and every
tile adjacent to the sight source is always visible. This governs fog, including which targets a walled city may strike; a visible target within two tiles needs no separate line of sight for the city shot (§4 City strike). Mountains block everyone; Forest and Hills
block beyond themselves from low ground; a viewer on Hills or a Mountain sees over Forest and Hills (`los.rs::sees`).
A shot from a Mountain does not gain this: Forest and Hills still block it (`los.rs::blocker`). Edge-aligned
lines are blocked only when both edge tiles block. The line uses integer cube-coordinate
interpolation and opposite fixed tie-break nudges (`crates/core/src/los.rs::blocker,rounded_step`,
`visibility.rs::native_visible_tiles`, `data.rs::UNIT_SIGHT`, `CITY_SIGHT` (one more for an empire that knows Flight, rules 120, `visibility::city_sight`), `view.rs::unit_view`). On every explored
tile, `view.rs::player_view_detail` shows current territory ownership and current city existence,
owner and name: founding appears, capture changes the banner and razing removes it even under fog.
`CityView.great_works` also lists the city's completed world wonders on visible and explored city tiles,
current through fog; `CityView.detail.buildings` remains private to the owner. The map draws each
painted landmark on its chosen, stored wonder tile within the city's three-hex work radius. A built
landmark and that tile's owner are public even if the tile is unexplored (`view.rs::player_view_detail`,
`app/src/map/landmarks.ts::landmarksOf`). Other unexplored tiles disclose neither borders nor cities.
`CityView.construction` publicly names a queued wonder's chosen tile, building and progress stage,
including through fog once its city is explored; the owner's private production detail still carries
the exact cost and stored production (`view.rs::player_view_detail`, `app/src/map/constructionSites.ts`).
`CityView.walls_building` likewise tells every viewer that a city is building Walls, through fog too
(no progress; the map draws the era's Walls footings for the whole build, 2026-11-22).
Walls are public through fog as well (2026-12-11, no `RULES_VERSION` bump: a view change only; hidden Walls led the AI
to march on remembered open cities that had walled since): `view.rs::player_view_detail` overlays the
city's current `walls`, `walls_level`, `walls_upgrades`, Castle, Star Fort and Walls of Constantinople
on the remembered observation, and the map draws the Walls ring on fogged cities (`data.ts::wallTierOf`).
The Walls' damage stays as last seen, but a remembered breach (`walls_breached_by`) ends once the city has no breach now
(rebuilt Walls are public too). `TileMemory` itself is unchanged (state hashes and saves are not
affected). `TileMemory` retains last-seen private facts
(improvements and city population, HP and defenses); a newly public city with no observation
uses a neutral 1-population, full-HP estimate until sighted. Units remain sight-limited. Fogged city
banners and cards omit population, HP and production (the Walls ring still shows) unless `CityView.population_known` is true (`app/src/map/render.ts::cityBanners`,
`app/src/map/empireMap.ts`, `app/src/ui/CityPanel.tsx`, `app/src/ui/TileCard.tsx`).

**Printing Press passive map expansion and fogged details (2027-01-02, #5341; `docs/design/decisions/2027-01/02-printing-press-map-expansion.md`).**
Once any living member of a team knows `Printing Press`, `visibility::apply_printing_press_expansion` runs once per turn in `resolve_turn` after borders are final (after the last `update_explored_and_seen_incremental` and before `barbarians::end_of_turn`):
- **Clock and geometry:** Records the team's start turn in `GameState::printing_press_start` (covering normal research, free techs, captured Athens techs, and pre-rule saves). Reach is `5 + (turn - start) / 5` hexes from any tile currently owned by the team (`PRINTING_PRESS_INITIAL_RADIUS = 5`, `PRINTING_PRESS_RING_INTERVAL = 5`; allies' land does not count; explored land stays explored if borders shrink).
- **Exploration:** Marks only newly explored tiles in reach as explored for every member of the team (`explore_new_tiles_for_team`); already-explored tiles are untouched so remembered ruins, pillage state, and city damage are never refreshed.
- **Contact:** Checks every tile in reach (not only newly explored ones) for owned tiles and city tiles only (never units, aircraft, or barbarian camps; rings are never added to `native_visible_tiles`). Collects contacts across all qualifying teams from the same pre-update snapshot and applies them mutually so seat order cannot matter. Dead teams, barbarians, and `contacts: None` saves are skipped.
- **Live fogged details (met empires only):** In `view.rs::build_player_view`, when the viewer's team knows `Printing Press`, explored fogged cities of empires the team knows (`DiplomacyState::knows`) overlay live `population` before `CityView::observed` (setting `CityView::population_known = true`, so fogged city strength and Empire/2D/3D city displays match), and explored fogged tiles owned by known empires overlay live improvement kind while strictly keeping remembered `pillaged` state. City buildings/Works, units, aircraft, barbarian camps, city HP, and Walls damage stay hidden. Unmet empires receive no live overlay in human, AI, or guest views.
- **View and AI search:** `PlayerView::map_expansion` exposes `{ radius, turns_to_next_ring }` for the viewer's team, and `crates/ai/src/search/determinize.rs` restores `printing_press_start` from it so search rollouts never restart the clock.

`visibility.rs::contact_pairs` still uses native sight only: public changes under fog outside Printing Press reach (and Recursive AI's reveal) never create contact. The AI reads this same `PlayerView`, except that for an empire it has not met it is given only the seat, whether it is alive
and its VP, as the screens show (`view/unmet.rs::hide_unmet`, #4157). The other numbers are the average of the
empires it knows and `PlayerPublic::unmet` is set. Its AI level, which sets the handicap (`setup.md`), is taken to be the strongest among the AI empires it knows. It is assumed to hold its original capital, unless no
known empire holds one and no original capital appears on the map (an old save can record none). A treaty forecast or coalition member it has not met is replaced by one of the
living unmet empires, whichever it really is (`Unnamed`); so is a city's founder or former owner and the first empire into an era.
Owners on the map are stand-in seats too, handed out by what is in sight (`Seats`), so a city is not tied to a VP total.
Its fogged cities have the strength and Walls bar of an ordinary empire of the guessed era.
Byzantium gets no `city_buys` quote for an unmet empire's city. An AI may declare War on an unmet empire only when it is the coalition's
target. The map draws the land and cities of an empire you haven't met in grey, with a
dashed border and a "?" for its emblem (`app/src/empires.ts::unmetSeats`).
An online guest's browser is not sent what those screens hide (`view/guest.rs::hide_unmet_for_guest`, #4185): `PlayerPublic::unmet` is set, the name
is empty, the people is a placeholder and hidden numbers are 0. It is sent only what a screen shows: the seat, whether a
person plays it, whether it is alive, its VP by source, and its era while a city, unit or tile of it is on the guest's map.
A War queued on it adds its own landmarks, and the missions and Royal Tomb its cities' cards show, until cancelled. Such a card gives the mission's name, so the people is then the real one.
Public news about it carries another unmet empire's seat (`hide_unmet_in_events`). The browser of the
host, or of a solo player, runs the whole game and holds everything.

**Shared sight API:**
`los::sees(from: Hex, to: Hex, terrain: impl FnMut(Hex) -> Option<Terrain>) -> bool`
is the line of sight: a viewer on Hills or a Mountain looks over Forest and Hills. `los::visible`
(same arguments) is the line of fire: only Hills look over them. Both check geometry only, never range, team or fog. Unknown terrain
is opaque. Callers still check range and target visibility. `visibility::native_visible_tiles(&GameState,
TeamId) -> BitSet` unions the team's own sight sources with their radii and terrain bonuses (`data::sight_bonus`: Hills 1, Mountain 2).
`visibility::visible_tiles(&GameState, TeamId) -> BitSet` also includes active allies' native
sight, without forwarding borrowed sight. Native sight includes owned territory and its adjacent
ring. Bits are indexed by `state.map.index(hex)`.
Target selection requires the current tile bit; explored memory alone never reveals a unit. Every
unit on a tile a team sees is seen by that team; no unit is hidden.

**A seen unit shows its occupation lock (view only, 2026-12-16, #2104).** `UnitView::occupation_lock`
(`rules::occupation::lock`, see `combat.md`) is filled for every unit in the view, not only the
viewer's own: the lock follows from public facts, the city's previous owner and the war. On the map a rival's held unit wears the same padlock as yours, and
its tile card says "Garrison of <city> · held here until Peace with <people>" ("you" when the lock
is against the viewer; `forecastWarnings.ts::occupationTileLine`). No rule change, no
`RULES_VERSION` change.


**An attack reveals the attacker's tile** (#4204): the attacked team sees the tile the attacker
ended the turn on, and so everyone on it, for its next turn, whatever hides it (`Unit::attack_revealed_at`,
`visibility.rs::settle_attack_reveals`, `add_attack_sight`). It is ordinary native sight: active allies share it
and the attacker can be shot back at if the shot is otherwise legal (range and line of sight still
apply: a forest in between blocks an Archer, not a Howitzer whose owner knows Steel). The AI's search worlds get the same sight
(`determinize.rs::grant_known_sight`). It shows no tile beyond that one, and not where the unit goes next. Their battle report retains the attacker position when that unit
is revealed (`event_visibility.rs::visible_events`).

### Colonies (Beta, #4035)

Optional in Advanced settings for Standard games. The selected map is the home continent with its original starts. Twenty extra columns to the east hold deep water and a smaller continent rich in existing deposits. Usual reveal and income rules apply. When barbarians are on, the first camp wave places up to one extra camp per five rows overseas, independently of the home cap. Cleared overseas camps do not replenish.
