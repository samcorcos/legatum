# Cities, borders and production

Part of the Legatum rules reference (index: `index.md`). Answers: How do cities grow, work tiles, claim borders, bank production, automate, and build improvements; Settler rules?
Moved verbatim from `game-rules.md` on 2026-11-22, in the original order; the original section headings are kept inside.

**City/Settler rules**: production floors at 3 before buildings/penalties. Growth needs
`30 + 16×(pop-1)` Food (`data::GROWTH_BASE`, `GROWTH_PER_POP`); **the first
growth (pop 1 → 2) costs `FIRST_GROWTH` = 65 Food** (retuned 2026-10-05 for
population is territory: ring one is worked from founding, about +10 Food a turn, so a new city
reaches population 2 and its first claimed tile around turn 7; it was 10 Food when a pop-1 city
worked one tile; `data.rs::growth_threshold`,
`economy.rs::growth_threshold`, breakdown line "First growth").

**Food sharing (rules 176, #3370).** After feeding its citizens, each city contributes half its positive surplus rounded down to the cities of its empire on the same commercial road network (`roads.rs::CommercialSight::components`, `food.rs::adjustments`). Stored Food stays local. A city's Food breakdown lists both halves, "Sent by road" and "Received by road" (bonus and bought Food included; `food.rs::Flow`), then what its people eat and what is left over (#3675). Sharing is automatic and independent of Industry and the Deals option. An isolated city keeps its harvest unless it sells Food abroad.

The network gets a bonus on the shared portion only. Sharing 10 delivers 11 by road, 12 with Railways or 13 with Refrigeration. The rates replace each other. Fractional tenths rotate over ten turns so small, steady pools earn their full bonus. Cover the largest deficits first, then split the rest evenly for growth, including the contributors. Ties and leftover points rotate by turn. A cut road can leave a town dependent on its own reserves, then trigger ordinary starvation and loss of territory. See `diplomacy.md` for transit and sales.

Resistance, razing and active Egyptian legacy building conversion exclude that city. Tribute in Food and Tomb work exclude the empire. The Nile uses local surplus for construction before sharing, so imports cannot buy construction progress (`food.rs::Plan::new`, `rules/cities.rs::egypt_building`).

**A Settler needs city pop ≥2 to be chosen, queued, continued or bought** (as in Civ 6; user
decision 2026-10-03, `economy.rs::production_blocker`, `buy_blocker`), and consumes 1 pop on
completion. A pop-1 city sees it greyed out with the reason (`view.rs::CityDetail.unavailable`).
A queued Settler that can't start is dropped from the queue with the reason; an active Settler
whose city falls to pop 1 is banked (§3, Production progress) and the city asks for a new
choice. Cost starts at 70 Production and increases by 50 for each additional city or live Settler currently owned (`economy.rs::settler_scale_count`: `(owned_cities + owned_live_settlers).saturating_sub(1)`), so losing cities or Settlers lowers the cost again; every Sparta Settler, the first included, pays the +50% non-military premium after escalation and before the opening ramp (`economy.rs::sparta_nonmilitary_premium`); **an empire's first Settler costs `data::FIRST_SETTLER_PERCENT` of that price: 100% since 2026-10-05** (it was 65% to hold the opening near turn 18; population is territory made the opening faster, so the discount went; the constant and its zero-valued quote line stay; `economy.rs::production_cost`).
**City names (rules 56, Sam 2026-11-22).** A new city takes the first name on its faction's list (`rules/city_names.rs`) that no city in the game uses, so the capital is the historic capital (Rome, Athens, Sparta, Memphis, Karakorum, Tenochtitlan, Constantinople, Berlin, Bern, Agra, Alesia) unless a same-faction rival already holds it. Each list has 60 to 75 real historic cities of that people, roughly by importance, with no name shared between factions; after the list come "New <name>" and only then "<Faction> Colony N" (`rules/cities.rs::next_city_name`). Before rules 56 each empire started at a seeded random place in a 6 to 20 name list.

New cities must be **more than 3 hexes** from every existing city, including allies'; India may found cities **3 hexes apart** (`data::min_city_gap`, `rules/cities.rs::check_found_city`).
The Settle lens, settler preview, Found City blocker and AI site scoring use the same city-spacing result as founding resolution even when a city center is unexplored. `view.rs::player_view_cached` exposes only explored, otherwise-foundable tiles inside the real city gap as `PlayerView.city_gap_blocked`; it does not reveal a hidden city's center, owner or name. `settlement.rs::known_legal_site`, `site_blocker` and `SiteBasics::known_legal_site` consume that mask. A hidden-city blocker says "Too close to another city to found one here"; terrain, borders, units and site quality remain fog-limited. A refused Found City order (`cities.rs::check_found_city`, reported by `validate_orders` and the turn's `OrderFailed` event) names the nearest city and its distance only when that city is in the founder's view; when only hidden cities are inside the gap it says "Too close to another city: cities must be at least N tiles apart". The gap is 2 hexes for India and 3 for every other faction (`data::min_city_gap`).

**Settlement travel turns, threat reach and first-city travel penalty (`settlement.rs`, #1694).** `settlement.rs::travel_field` estimates travel turns under continuous movement (`0` at `unit.pos`, `i32::MAX` when unreachable or past `max_turns`; without strategic mid-turn stops on roads/Railways) using the same movement rules as turn resolution and the UI route preview: `view.unit_step_cost_from` (unbridged river crossings `+1`, road-bridged rivers `0`, Coast embarkation and shore transitions `1`, and faction/unit tile overrides), `rules::movement::can_step` turn-boundary stepping, `rules::units::reset_turn` start-of-turn bonuses (`+1` on roads, `+2` with Railways for `view.me`, `+1` on embarked Coast — unlike `path::path_turns_by_step`, which only models `+1` road and no Coast bonus), and `view.exit_distances_for` for stranded-unit border egress. `settlement.rs::known_threats` queries 1-turn reach (`max_turns = 1`) for known enemy military units under the same movement rules (plus stationary ranged reach). `settlement.rs::analyze_sites_with_travel` applies the first-city (`own.is_empty()`) travel penalty threshold at `turns > 1` (`rate = 60`, else `25`; subsequent cities use `40`).

**Population-is-territory retune (2026-10-05).** Working every ring-one tile from founding made the opening much faster (a 48-game Hard Standard probe, seed 9100, 60 turns: first Settler median T11, second city T17). Retuned to hit the first-Settler-T18 and second-city-T25 targets: the first Settler costs full price (the 65% discount is gone) and the first growth costs 65 Food. Result (48 Hard games, seed 9100, 60 turns): first Settler T18, second city T24 at Standard. Levers tried, all 48-game Standard probes: capital +0 Production and 65% gave T12/T19; capital +0 and 100% gave T16/T23 at 30 Food, T18/T24 at 45 Food ; capital +2 and 100% gave T14/T20 at 30 Food, T17/T23 at 60, T19/T25 at 75 and T20/T26 at 90 (65 chosen, the capital's +2 kept so a poor start still makes 5). Start Production now spans 5 to 14 (all of ring one is worked), so terrain matters more than before. No balance sims ran (the AI is not yet competent).

**Walls upgrades (2026-11-22; stacks since rules 108, #1010; queued copies 2026-12-11).** `BuildingKind::UpgradeWalls` is a repeatable production choice after Walls. Each completion adds one +10% stack (`City::walls_upgrades`, up to `data::MAX_WALL_UPGRADES` = 5; `combat.md`), and `economy::city_production_cost` quotes upgrade `k` (0-indexed) at `data::upgrade_walls_cost(k)` = 80 × (k + 3) Production (240, 320, 400, 480, 560; a city with no Walls yet is quoted the first, 240, the price it pays once Walls are built), and `economy::buy_quote` permits a Gold purchase. There is no era cap on upgrades: `economy::production_check_at_era` refuses "Build Walls first." without Walls and "Walls are at maximum fortification (+50%)" at the cap with an undamaged bar. `rules/cities.rs::complete_item` sets `walls_level` to at least the owner's era level, adds a stack below the cap and restores the Walls bar to full (`walls_damage = 0`); at the cap with a damaged bar the same item is Repair Walls. A queue may hold one Upgrade Walls per stack left (`SetProductionQueue` validation in `rules/cities.rs::check_order` bumps `walls_upgrades` in its projected city for each queued copy; `combat.md`). `CityDetail::building_rate` is the progress a building gains per turn at current yields; the city panel divides each queued copy's own price by it (`combat.md`). Buying Upgrade Walls removes only the bought copy from the queue, none when it was the active build (rules 133; `rules/cities.rs::apply_order`, `BuyItem`). Walls work does not complete, and cannot be bought, while the city is under attack (`walls_work_blocked`; breakable Walls, rules 62, `combat.md`). A captured city never has Walls (capture needs 0 HP, which needs the Walls broken). `view.rs` drops Upgrade Walls from the city's options at the cap unless the bar is damaged, and does not list it at all before the empire knows the tech that unlocks Walls. The old Castle and Star Fort building choices are no longer offered. The Mongols never build or upgrade Walls in any era.

**Default pacing (2026-10-22).** The capital gets +2 Production (like Civ 6's Palace). There is no opening ramp: until 2026-10-22 every Production price phased in from half the listed price on turn 0 to the full price on turn 100 (`economy::ramp_price`, the old speed surcharge); it was removed with the game-speed layer ("delete any leftover machinery", user 2026-10-21) and the early prices were retuned instead so the opening holds: the Settler costs 70 (+50 per Settler trained) and the early buildings and improvements cost what the ramp made them cost in the first third (Granary and Rice Storehouse 50, Workshop and Market 60, Library 80, Walls 100 (raised 2026-11-06), Farm/Pasture/Quarry 30, Mine 40); units are at their listed prices (a Spearman is 80 from turn 1, 40 before). 8-player Hard, 400 games, seed 5200001: first Settler median T18 and second city T25 before and after (`docs/sim-results/2026-10-22-opening-ramp-removal.md`); the games run about 8% shorter (309 to 285 turns on average) because the cheap early buildings stay cheap. City strike is default, but since 2026-10-03 only walled cities fire (§4). Older notes in this file about T16/T24 or T21/T29 describe earlier tunings; the numbers above are the measured ones. Individual factions can be later than these aggregate medians. See `docs/sim-results/2026-10-04-production-banking-validation.md` for per-faction measurements of the earlier tuning. Verify exact constants in crates/core/src/data.rs and economy.rs.

**City building automation (2026-11-27).** **Automate** (`I`) toggles economic delegation for a city; Cities applies the same toggle to selected cities in bulk. There is no focus dropdown or Shift+I focus cycle. Existing saved non-null focuses are read as active economic automation by the client and WASM planner; their enum values remain readable for older saves (`app/src/automation.ts::cityAutomationFocus`, `wasm/src/lib.rs::city_automation_orders_json`).

At Ready the client supplies its own fogged view. The economic chooser considers buildings and tile improvements, favoring Gold, then Science and Production, with growth where it helps the city develop. It never trains units, places World Wonders or spends Gold. In a missions game it leaves a city alone while the city has work for its mission (`missions.md`). Wonder placement remains a manual strategic choice. The Hard AI's empire planner is separate. A Gold project is the income fallback when further investments are not worthwhile; an empire without one (Inca's Mit'a) falls back to the remaining project worth most under the chooser's weights (Food for Mit'a cities, which value surplus Food), so a delegated city never stalls (`economic_automation::choose`). In a score game (`rule_experiments.score_victory`, Blitz) with a turn limit, it first takes the quickest building that finishes by the end of the last turn (which still counts), since each building scores 50 and a Gold or Science project scores nothing; with none in time, the rules above apply (#2233). The Hard AI's planner does something similar in the last 15 turns of a score game (gene `score_finish`, `score_race::finish_for_score`): a city whose planned or current build will not add a building before the limit starts the quickest building or World Wonder that will. It leaves alone a city in resistance or with an enemy military unit at War within three tiles. Manual build queues take precedence; a new choice queues behind a build finishing this turn. Automation never replaces an unfinished manual build.

`Order::SetCityAutomation` stores the setting and optional chosen item. A pick outside the map is refused. This setting is separate from automatic tile-claim priorities.

If the chooser finds no build for a city that needs a choice, Ready stops before turn resolution
and puts that city in the normal Choose production queue. The city keeps automation on; a manual
production order handles this turn. When WASM is loaded, the city warns before Ready from the
same chooser result. The WASM plan returns `orders` and `unchosen_cities`; a later chooser change
can attach a per-city reason there (`wasm/src/lib.rs::city_automation_orders_json`,
`app/src/automation.ts::cityAutomationPreview`, `app/src/turnFlow.ts::pendingDecisions`).
**Gold, Science and Food projects (Gold and Science for every empire since 2026-11-22, Sam; Germany-only before; Food since rules 55).** `ProductionItem::Project {Gold|Science|Food}` is open to every faction except that Nile Egypt has no Food project ("Egyptian cities use Grow instead") and Inca Mit'a has no Gold project ("The Inca use no Gold."; `data::available_to_faction_rules`). The Food project turns `data::PROJECT_FOOD_PERCENT` 25% of Production into Food for everyone, Germany included (sim arm `project-food=N`). It never completes and banks nothing; each turn it adds `RuleExperiments::project_percent(faction, project)` percent of the city's Production total (after the Nile, before decadence, rounded down) as Gold, Science or Food (`economy.rs::yields_for_item`, label "Gold project (25% of Production)"). The AI's own cities never pick the Food project (`idle_project` picks Gold or Science; RandomBrain skips it). Rates: Germany 50% Gold / 25% Science (`data::GERMANY_*_PROJECT_PERCENT`, its faction strength; with `germany_industry_projects` switched off Germany gets everyone's rate), everyone else `data::PROJECT_GOLD_PERCENT` 25% / `PROJECT_SCIENCE_PERCENT` 10% (sim arms `project-gold=N`, `project-science=N`, 1..100). Egypt has no Production: on a project its surplus Food still becomes build progress (the Nile), and the project converts that progress. The AI runs a project only when no item has positive value and idling would waste Production past the idle cap (`production.rs::choose_item`, `idle_project_when_full`, `idle_project`); its direct Gold-seeking swaps (campaign Gold clock, paused troops, India's Diwan/unfunded-troop fallback) pick a project directly only for Germany (`gold_swap_allows`), while India's `choose_item` fallback after refusing an unfunded troop or reserved Imperial Diwan also falls back to `idle_project_when_full` when no eligible non-unit building or improvement remains and Production would overflow the idle cap (or a project is already running). Egypt still prefers Grow when growth pays back within `egypt_grow_payback`. Gold and Science (2026-11-22) needed no `RULES_VERSION` bump; the Food project and the new focuses are rules 55.
Gold, Science and Food projects never complete, and automation replaces them at Ready. Egypt's Grow project (rules 48) likewise runs indefinitely when its queue is empty; since rules 74 (#568), when at least one item is queued behind Grow, the next natural food-driven +1 population gain completes Grow and advances to the next queued item (see `factions.md`).
Changing or stopping automation keeps the active item and replaces or removes an
unstarted item that automation itself queued; manual queue edits replace that marker
(`City.auto_queued`).
No automation path issues `BuyItem`, changes tile claims or reads `GameState` to plan.
The focus and last automated choice are private city detail; capture clears both
(`core/state.rs::City`, `core/view.rs::city_detail`, `core/rules/battle.rs::capture_city`,
`wasm/src/lib.rs::city_automation_orders_json`, `ai/economic_automation.rs::choose`).

| Yield | Sources |
|---|---|
| Food | City center (2) + Fresh water on a river (+2, `rivers::RIVER_CITY_FOOD`) + terrain + river-adjacent passable land tiles (+1, `rivers::RIVER_TILE_FOOD`) + Wheat/Cattle/Fish/Niter + Granary family + Irrigation (+1/city); grows population; German cities lose 1 per Production building on its own stat line (including retained upgrade tiers and Production wonders: Venetian Arsenal, Highland Park Ford Plant, Fab 18) |
| Production | City center (1) + capital (+2) + terrain + Stone/Iron/Niter/Coal/Oil/Silicon; floor of 3; Workshop family |
| Gold | City center (1) + Coast/Desert/Copper/Oil + Market family; Switzerland +1 per 2 population "tolls" and treasury interest; buys items |
| Science | Every city +floor(pop/2) + capital (+2 base) + Silicon + Library family + Philosophy (+1/city); cuts research cost. Every faction's city Science accrues (the Byzantium's did not before 2026-10-10). |

There are four yields. **Influence no longer exists** (removed 2026-10-03, user decision: fewer
currencies, every trade-off priced in Gold). Saves from another rules version do not load.

**Population is territory** (user decision 2026-10-04): a city works **every** tile it owns within
`CITY_WORK_RADIUS` = 3 hexes (`economy.rs::worked_tiles`), so there is no tile-worker assignment and
no citizen allocation. A new city owns its centre plus ring one (unowned tiles only), all worked from
founding. Population above 1 is territory: see Borders below. Yields don't depend on the build any
more; the active build only steers which tile the *next claim* takes (`economy.rs::auto_focus`); a Nile Egypt city always claims with the
Growth focus (`rules/cities.rs::next_claim_among`).

**Production progress is banked per item** (Civ 6 style; user decision 2026-10-03, branch
claude/production-banking). `City.production_stored` is the active unit's or building's
progress. Switching away banks it in `City.production_banked` (one entry per item); the newly
chosen item starts from its own bank (0 if none), and switching back resumes it. A banked
Settler's progress goes to the next Settler that city builds. A world wonder or Yam Relay Station is a
separate item on each tile (`ProductionItem::Wonder {building, tile}`), so its progress resumes only on the
same tile; the app's one card per building stands for that tile
(`app/src/ui/productionChoices.ts::siteOption`). You can't move progress from one
item to another, with one exception (rules 130): switching the active unit to a newer form of it
along its upgrade line (`data::is_newer_form`, any number of steps over `upgrade_choices`, so
Tank -> Main Battle Tank, Biplane -> Bomber or Jet Fighter) carries the progress over instead of
banking it with the old form (`City::carries_to`). Another line, or an older form, banks as
usual (`state.rs::City::switch_production`, `production_for`; used by
`rules/cities.rs::apply_order`, `advance_queue`, `defer_blocked_head`, `produce`).
- **Unassigned Production** (overflow from a completion, idle banking up to the idle cap,
  Production held while a queue waits) sits in `production_stored` while no unit or building
  is active, and joins whatever starts next, together with that item's own bank. So
  **overflow still carries into the next build** (at most one completion per city per turn).
  Germany projects never hold or bank progress.
- **Buying** never adds progress (purchases are separate full-price copies, since dd1fc7ea; the
  current purchase path does not create a `City.bought` record). Older saves can contain one.
  An upgrade switch forfeits that purchased share, and its forecast excludes the same amount.
  Buying a building that already has progress keeps it like overflow: if it was the active
  build, its progress joins the next queued item; if it was banked, the bank joins the current
  build (`rules/cities.rs::apply_order`, BuyItem).
- **Stale banks are dropped** at the start of the city's production phase: a building already
  standing (or a higher tier of its family), or a world wonder once the empire has completed its
  one (`rules/cities.rs::bank_is_stale`, `prune_stale_banks`). Units never become obsolete
  here (`production_blocker` checks only tech and the Settler's population), so a unit's bank
  never goes stale and remains with that unit.
- **A lost world wonder race** stops the city for a choice (§World wonder race); its queue waits
  one production phase, then resumes.
- **The active build becoming impossible** (a Settler's city fell to pop 1, a world wonder lost
  its support) banks its progress and reports "X can no longer produce Y: reason; its N
  Production stays banked"; the city asks for a new choice (`rules/cities.rs::produce`).
- **Capture clears** the city's banks with its production (`rules/battle.rs::capture_city`).
- **No decay**: banked progress keeps its value indefinitely (Settler escalation still applies
  to the item's remaining cost).
- View: `ProductionOption.production_stored` (progress if selected now),
  `ProductionOption.production_banked`, `CityDetail.production_banked`,
  `CityDetail.unavailable` (`view.rs::city_detail`).

**Faction-useless items are hidden** (user decision 2026-10-03): master's
`data.rs::available_to_faction(faction, item)` is the one shared rule (production choices, the
tech tree, the AI through its options, `app/src/data.ts::availableToFaction`).
`data.rs::faction_unavailable_reason(item, faction)` wraps it for validation and greyed-out
text ("Only Egyptian cities can choose Grow", "Workshops, Forges and Factories do nothing for Egypt, which has no Production", otherwise "Does nothing for the X"),
checked first in `economy.rs::production_blocker`; such items are not listed as unavailable,
just absent. Faction replacements are the same item under the faction's name
(`data.rs::building_name_for`, TS `factionItemName`). Engine text that names an item to its owner (production refusals, "cannot start X", Iron reservation and shortage lines, `resources.rs::shortage_text`, `supply_views`) uses that name too: `rules/cities.rs::item_name_for(faction, item)` gives the Swiss "Reisläufer" for a Pikeman and the Roman "Castrum" for Walls; plain `item_name` is the kind's generic name.

**Borders: population is territory** (user decisions 2026-10-04; `rules/cities.rs`). The old per-city
border timer is gone. Each city holds `grown_tiles` = population − 1 tiles claimed by growth, oldest
first (`City::grown_tiles`; the founding ring is not counted).

- **Claim order, "nearest first, prioritizing quality"** (`next_claim`): the next growth claims a
  tile of the *current ring*, the smallest hex distance from the city among its claim candidates
  (unowned tiles touching its territory, no reach cap). Every claimable tile of a ring goes before
  any tile of the next. Within a ring the best `claim_score` wins: the tile's yields by the city's
  focus (`economy::tile_score` of `economy::owner_tile_potential`, whether or not it will be worked),
  plus 200 for a natural wonder, plus `CLAIM_PULL_WEIGHT` (4) × `resources::border_pull` toward known
  unclaimed strategic deposits (3 on the deposit; 2 on a tile beside one that is within the city's work
  radius). Ties go to the lowest hex (q, then r). Tiles beyond 3 hexes are claimed the same way. They are **unworked** and
  hatched only if no other city of the same empire can work them after the end-of-turn handoff below.
- **Settling** (`settle_territory`, run for every city in city-id order by `process_borders`, and
  at once for a ruin's population gift): claims until `grown_tiles` = population − 1, one tile per
  population, as many per turn as it takes; a city with no free candidate catches up later. Losing
  population (a Settler leaving, starvation, capture) releases tiles one at a time
  (`next_release`): the worst-scoring *unworked* grown tile (beyond 3 hexes; strategic deposits
  score +100 to keep), else the most recent claim. Event
  `TileReleased{city,owner,tile}` beside `TileClaimed`.
- **Same-empire handoff** (`reassign_workable_territory`, at the end of `process_borders`): after every city has settled its claims, a tile beyond its owning city's 3-hex work radius passes to the nearest same-empire city within 3 hexes (lower city id breaks equal-distance ties). A tile already within its city's radius stays put; land never passes between empires this way. The old city's growth-claim record and `tiles_claimed` counter lose a transferred claim; the recipient gets existing land, not another growth claim. `TilesReassigned` groups the transferred tiles by old and new city for the turn report. The map hatches only tiles no own city can work; the claim preview and tile card name a pending recipient where there is one.
- **Founding** (`found_city`): the centre always becomes the new city's (it takes the tile from
  another own city's `grown_tiles` if need be); ring one takes only unowned tiles.
- **What became of the old border-growth sources** (user, 2026-10-05, after seeing the blanket
  "everything becomes Food"): India keeps Food (+1 in every Indian city,
  `data.rs::INDIA_NETWORK_FOOD`); the **Monument and Assembly are cut everywhere**; the Embassy and Academy are removed; **Code of Laws** gives every existing city its best available ring-2 tile when learned (`eras::learn`, `rules/cities.rs::claim_code_of_laws_tile`) and later cities the same on founding. This permanent claim is not one of the grown tiles, so population loss never releases it and it does not raise `tiles_claimed`; **Irrigation** is +1 Food in every city and
  the **Granary** (+2 Food) needs no tech. India Food is an ordinary yield, so its percentages apply.

**Territory sources:** borders grow through population, conquest and a Gold purchase. Population growth claims the next unowned tile touching the city's territory using the claim order above; conquest transfers existing territory with the captured city; a city can also buy a tile (below). The view carries `next_claim: ClaimPreview{tile,yields,worked}`, `territory`, and for the owner `tile_base_price`, `buyable_tiles: [BuyableTile{tile,ring,price}]` and `buy_tile_blocker` (`view.rs::CityDetail`, `buyable_tiles`).

**Tile improvements** (user decision 2026-10-04, playtest 8; `crates/core/src/improvements.rs`). There
are no Builder units: a city *builds an improvement as a production item* that names one tile
(`ProductionItem::Improvement { improvement, tile }`, in the same `SetProduction` / queue / `BuyItem`
orders as any item; the picker names it "Mine, Iron · 2 tiles NE").
- **A resource yields its bonus only once its tile is improved** (`Tile::improved`, `improvements::tile_improvement_yields`;
  a city centre on a resource counts as improved). Before that the tile is plain land, and its bonus
  is not in the city's "Resources" line. The city breakdown names each improved resource with its
  improvement ("Resources: Wheat (Farm), Iron (Mine)"). A terrain improvement standing on a deposit it
  doesn't match (a Farm on newly revealed Oil) is listed under "Improvements" as itself, not as the resource
  (`economy.rs::yields_base`, `improvements::has_resource_improvement`).
- **Ten improvement kinds cover resources and non-resource terrain** (`kind_for`, `terrain_kind`):
  - **Resource tiles:** Farm (Wheat), Pasture (Cattle), Quarry (Stone), Fishing Boats (Fish), Mine (Copper, Iron, Coal), Saltpetre Works (Niter), Oil Well (Oil), Quartz Mine (Silicon). No extra unlock tech beyond knowing the resource.
  - **Non-resource terrain tiles** (#526; nudged rules 87, #731; `terrain_kind`, `terrain_unlock_tech`, `terrain_yields`): bare non-resource terrain improvements give **+1 in all cases** with no auto-upgrade and no Steam Power bonus:
    - **Farm** on Grassland or Plains: `+1 Food`, unlocked by `Irrigation`, flat cost `30` Prod, pillages for `PILLAGE_HEAL`.
    - **Mine** on bare Hills: `+1 Production`, unlocked by `BronzeWorking`, flat cost `40` Prod, pillages for Gold.
    - **Lumber Mill** on Forest: `+1 Production`, unlocked by `Machinery`, flat cost `40` Prod, pillages for Gold.
    - **Aquaculture** on Coast: `+1 Food`, unlocked by `GreenRevolution`, flat cost `40` Prod, un-pillageable (no naval units).
    - Desert, Tundra, Ocean, and Mountains remain un-improvable without a resource.
    - **Hidden-resource reveal & ownership rule** (`Tile::terrain_improvement: Option<ImprovementKind>`, `improvements::has_resource_improvement`, `complete_kind`): when a non-resource terrain improvement is built, `Tile::terrain_improvement` records its kind (resource improvements leave it `None`). If a hidden strategic resource is later revealed beneath it or ownership changes (capture, `buy_city`, or release-then-claim), a matching kind carries over seamlessly (bare-Hill Mine → Iron Mine or Coal Mine), while a mismatched terrain improvement (Grassland/Plains Farm on Oil or Niter, Forest Lumber Mill on Coal, bare-Hill Mine on Silicon) stays active and keeps paying its terrain yield without granting free resource yields or improved supply until the owning city builds the resource improvement over it (which clears `terrain_improvement`).
  - **Flat costs (no anti-spam scaling):** Farm, Pasture, Quarry and Fishing Boats `30` Production; Mine, Lumber Mill, Aquaculture, Saltpetre Works, Oil Well and Quartz Mine `40` Production (`base_cost`); standard Sparta non-military `+50%` and Gold buy ratio (`200%` / `175%`; a tenth less with Banking, `economy::buy_percent`) apply; one purchase per city per turn.
- **Eligibility** (`improvements::blocker`, shared by validation, the picker, the AI and queue upkeep):
  the tile belongs to *this* city and lies within `CITY_WORK_RADIUS` (tiles claimed beyond it only block
  rivals, and the city centre can't be targeted), has no wonder, is not already improved (unless pillaged or holding a mismatched terrain improvement under a newly revealed resource), and either holds a known resource matching the improvement or eligible non-resource terrain with its `terrain_unlock_tech` researched. An item whose tile stops
  qualifying ("can no longer produce…") stops like any impossible build, and its progress stays banked.
- **Upgrades are automatic for resource improvements** (no re-building): the owner's technology decides the form
  (`upgrade_tech`): Crop Rotation turns resource Farms into Irrigated Farms and Pastures into Ranches (+1 Food);
  Masonry turns Quarries into Deep Quarries (+1 Production); Green Revolution turns Fishing Boats into Aquaculture (+1 Food); Iron Working turns resource Mines, Saltpetre Works and Quartz Mines into their Deep forms (`upgrade_tech`); Combustion upgrades the Oil Well (+1 Gold); Steam Power (rules 104; Railways before) adds +1 Production to resource Mines and Quartz Mines, and Horsemanship (rules 120) adds +1 Production to Pastures and Ranches; `improvements::production_bonus_tech` names the technology per resource (`railways_boosts_resource` is the Steam Power test). Non-resource terrain improvements (bare Farm, bare-Hill Mine, Lumber Mill, Aquaculture) stay at +1 with no auto-upgrade (`terrain_upgrade_yields = ZERO`). The tech cards list these as effect lines.
- **Population loss keeps the released tile's improvement** (`rules/cities.rs::settle_territory`; training a Settler can release an improved tile). Razing and founding a city on an improved centre clear it; capture and `buy_city` pass improved land to the new owner intact (with `Tile::terrain_improvement` preserving exact kind across all ownership transfers). **Supply:** owning a known deposit is enough to supply 2; a matching resource improvement (`has_resource_improvement`) on Iron or
  Coal adds +1 supply (+2 for Germany) as well as the tile's yield.
- **Territory interaction:** claim scoring and release keep valuing a known resource at its improved
  worth (`economy::owner_tile_potential`), so claims still lean toward resources (Gold is dropped for the Inca, rules 136, so their claims don't lean toward Gold they can't use; Egypt's claims still score Production); the claim preview
  and the worked yields show only what the tile yields now. Improvements are banked per item like
  buildings (`City::holds_progress`, `switch_production`).
- **Pillaging and repair** (rules 68, #238; `orders::Order::Pillage`, `rules/units.rs::pillage_blocker`, `resolve_pillage`, `improvements::pillage_payout`, `is_repair_kind`): a land military unit (not `Scout`, not occupation-locked) standing on an at-War empire's improved, non-pillaged land tile (city centres, Fishing Boats and Coast Aquaculture excluded) may `Order::Pillage { unit }`. It is the unit's one order for the turn, clears `fortify` immediately, and resolves after ranged fire and movement combat if the unit survives (giving the defender a turn to kill or push off a raider that just moved onto the tile). Payout: Farm or Pasture restores `PILLAGE_HEAL` = 50 health (capped at 100); Quarry, Mine, Lumber Mill, Saltpetre Works, Oil Well or Quartz Mine pays instant Gold `25 * (era + 1)` using the raider's current 0-based era (a no-Gold faction such as the Inca gets it as Food in its city nearest the tile instead, rules 144; the preview matches, `units.rs::raider_pillage_payout`, `pillage_food`). Marks `Tile::pillaged = true` and emits `Event::TilePillaged` (visible to raider's team, owner's team, and anyone with sight of the tile). While pillaged, the tile gives no improvement yield bonus and no improved-deposit strategic supply bonus (+1, or +2 for Germany). Repair reuses `ProductionItem::Improvement` in the owning city's build/buy list at half the normal Production and Gold cost (integer math), and `economic_automation` picks up repairs automatically.
- **View & City UX:** `TileView::improvement` (kind, `upgraded` on the viewer's own tiles only, and `pillaged`; remembered
  for fogged tiles through `TileMemory::improved` and `TileMemory::pillaged`), `TileView::blocked` (own tile denied by an enemy military unit or barbarian camp), `UnitView::pillage` (`PillagePreview` when legal), `ProductionOption::improvement` (tile, optional resource,
  gain, `repair`, and the upgrade still to come) and `CityDetail::options` lists every eligible tile nearest-ring first. In the city build list, resource tiles and pillaged repairs remain individual rows (with dashed rings and map-click highlight while the city is selected), while non-resource terrain improvements show one card per type (`Farm`, `Mine`, `Lumber Mill`, `Aquaculture`) that auto-picks the nearest unclaimed eligible tile (inner ring first; hovering the card rings that target on the map, and Build, + Queue, or Buy acts immediately with no map-picker step). A card with more than one tile left also shows **Queue all N** (2026-12-11, `CityPanel.tsx::appendAll`), which appends every unclaimed tile of that kind, nearest first, up to the 50-item queue; the same link ("Queue N upgrades") on Upgrade Walls appends one copy per stack left, and on unbuilt Walls ("Queue Walls + N upgrades", once Masonry is researched) appends Walls plus every stack. It is UI only: the core validates the queue as usual. (Egypt's city view omits the Production-only improvements, Quarry, bare-Hill Mine and Lumber Mill; see the Egypt Nile entry.)
- **AI** (`crates/ai/src/production.rs::improvement_value`, `crates/ai/src/economic_automation.rs`, `crates/ai/src/military.rs::pillage_heal`, `pillage_standing`, `raid_enemy_resources`): an improvement (resource or non-resource terrain) is valued by the yield it adds
  (Food 4, Production 3, Gold 2, Science 3; the upgrade counts half) over the planning horizon
  against its cost, scaled by `knobs.economy`, and ranked with Settlers and units by the usual
  time-discounted production score; it waits while a city is threatened. Wartime units pillage Farms/Pastures to heal, pillage improved enemy tiles, and raid nearby enemy strategic deposits. WASM behavior checks in `app/src/test/improvements.wasm.test.ts`; core tests in `crates/core/src/improvements/tests.rs` and `crates/core/src/pillage_tests.rs`.
- Not built in standard games: a delegation tech that auto-queues improvements (the opt-in `RuleExperiments::provinces` Beta below introduces Feudalism + Roadworks provincial standing programmes that auto-schedule paid local builds and improvements).

**Provinces, standing programmes, paid Pattern blueprint & opt-in override (rules 173, #3333; behind `RuleExperiments::provinces`, `legatum-sim --provinces`; `crates/core/src/provinces.rs`).** Standard games (`provinces = false`) are completely unchanged.
- **Provincial Seats:** when an empire knows `Feudalism`, completing `Roadworks` (or Inca `Tambos`), or already holding `Roadworks` when learning `Feudalism`, automatically promotes that `Annexed`, non-resisting, non-razing city into a provincial Seat (`City::province_seat = true`, `Event::ProvinceFormed`) if no existing own Seat lies within `PROVINCE_RADIUS` = 6 hexes (`PROVINCE_RADIUS_RAILWAYS` = 10 once `Railways` is known). Players may also explicitly designate or retire Seats via `Order::SetProvinceSeat { city, active }`.
- **Membership:** every `Annexed`, non-razing non-seat city within range of at least one own Seat belongs to the nearest own Seat (ties broken by lowest `CityId`). Cities outside every Seat's range (or cities being razed) remain excluded from provincial coordination. Losing or retiring a Seat reassigns member cities within range of another own Seat to the nearest remaining Seat at turn end; cities keep active builds and leave provincial management only if no Seat remains in range.
- **Paid Pattern Blueprint:** a Seat's `City::province_pattern` is seeded from its existing ordinary buildings (excluding World Wonders, faction unique victory landmarks, repeatable `UpgradeWalls`, retired tiers, and `Roadworks`) and updated whenever the Seat completes a new ordinary building. Higher tiers replace lower tiers of the same family; members automatically walk the prerequisite chain (`building_chain`) using **paid** local Production (never Gold, never free).
- **Standing Programmes (`Order::SetProvinceProgramme { seat, programme }`):** each turn, idle eligible `Annexed` member cities (`resistance == 0`, `!razing`, no `occupation::city_freeze`, `!province_manual_override`, empty queue, and no explicit `SetProduction`/`SetProductionQueue` order—including an explicit empty queue—submitted for that city on the current turn) pick their next paid build via `provinces::choose_city_build`:
  - `Develop` (default): pillaged repairs, missing Pattern buildings (cheapest foundational tiers first), then high-value tile improvements (respecting `improvements::gives_nothing` and enemy tile occupation).
  - `Industrialize`: strategic deposit Mines/Wells, `Workshop → Forge → Factory`, `Roadworks`, productive terrain/resource improvements, then Pattern buildings and remaining improvements.
  - `Fortify`: legal `Walls` / `Repair Walls` (skipping Mongols via `data::never_walls` and skipping while `walls_work_blocked`), pillaged deposit repairs, `AirDefence` / `UpgradeWalls`, then Pattern buildings.
- **Opt-In Manual Override (`Order::SetCityProvinceOverride { city, manual }`):** setting `manual = true` keeps the city under direct player build/queue control; the province never overwrites or schedules on it until `manual = false`.
- **Faction safety:** respects Egypt's Nile / Grow (skips 0-Production improvements and <=0-surplus stalls, never overwrites active `Grow`), Celts' compulsory non-capital sack, Russia's Scorched Earth (destroyed improvements are rebuilt one paid item at a time, never for free), Mongols' no-Walls rule, and Byzantium's `BuyCity` / `WallsOfConstantinople`.
- **View & forecasts:** `PlayerView::provinces` (`ProvinceView`: `seat`, `name`, `programme`, `members`, `pattern`, `remaining_pattern_production`, `estimated_turns`, `manual_overrides`) and `CityDetail` (`disposition`, `province_seat`, `province_of`, `province_manual_override`, `annex_remaining_production`), all omitted when default / `provinces = false`. `remaining_pattern_production` sums all outstanding Pattern work across members, while `estimated_turns` forecasts only automatically coordinated (`!province_manual_override`) members (`None` when all remaining Pattern work sits in manually overridden or zero-rate members).

### Colonies (Beta, #4035)

Any legal founder on the eastern continent establishes a population-two colony. This includes Roman founders. Normal upkeep, growth, Settler prices and supply apply. Location determines status even after conquest. No manual development, spending, razing or province overrides. Send troops to defend it. The engine spends local Production on strategic improvements and development (Granary, Workshop, Market, Library and tile improvements), then a standing Gold project (Food for Mita, Grow for Nile). Projects give way to new work. Resistance and occupation can pause production.
