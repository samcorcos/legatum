//! Legatum simulation core: all game rules, pure and deterministic.
//!
//! Determinism rules (see plans/first-playable.md): integer math only, one derived RNG,
//! ordered collections only. The same seed and orders must produce the same state hash on
//! every platform, native and WASM.
#![deny(clippy::float_arithmetic)]

pub mod army;
pub mod bitset;
pub mod buy_city;
pub mod calendar;
pub mod campaigns;
pub mod combat;
pub mod data;
pub mod diplomacy;
pub mod economy;
pub mod eras;
pub mod event_visibility;
pub mod events;
pub mod experiments;
pub mod forecast;
pub mod game;
pub mod goals;
pub mod hex;
pub mod history;
pub mod improvements;
pub mod landmarks;
pub mod los;
pub mod mapgen;
pub mod objectives;
pub mod orders;
pub mod path;
pub mod projects;
pub mod research;
pub mod resources;
pub mod rivers;
pub mod rng;
pub mod roads;
pub mod rules;
/// Increment whenever game rules or the serialized save shape changes.
/// 40: World Age Veterans card replaces Demobilise (designer, 2026-11-15): `ClaimObjective` removed.
/// 41: Egypt joins; Food constructs ordinary buildings, with no faction goal.
/// 42: Rome joins; veterans found cities, the Legionary and Castrum replace Phalangite and Walls, with no faction goal.
/// 43: German Production buildings each cost 1 Food; the Ruhr Foundry's own Food cost is removed.
/// 44: Roman veterans found cities without Gold or Settler price escalation.
/// 45: Every empire starts with its capital founded on its start hex, without a starting Settler.
/// 46: Cities can buy a tile with Gold again (`Order::BuyTile`), sharing the city's one purchase a turn.
/// 47: A shot at a fallen, empty hostile city waits for whoever moves in to defend it and hits them before that round's melee; an attack whose target dies before movement goes on against the next enemy on its tile (Sam, 2026-11-21).
/// 48: Egypt's Nile: double Food, no Production, surplus Food builds everything and the Grow project grows.
/// 49: A faction skips every technology that gives it nothing (Egypt: Bronze Working), known from the start; Egypt's cards drop Production-only lines.
/// 50: Fable review batch (Sam, 2026-11-22): a rival's original capital scores 1 VP only while held; Alliance upkeep is waived at War with a team close to winning; experiment `no_purchase_under_threat`; same-turn tile buys, era firsts and exact world-wonder ties between empires are drawn by seed. `Player::capitals_taken` is gone from the save.
/// 51: Units of empires not at War stepping onto one tile in the same round no longer all bounce: the team with the most combined strength among its claimants moves in, the rest stay put, nobody fights; equal totals are drawn by seed, and so is an exact force tie at a fallen city, which used to bounce everyone (Sam, 2026-11-22).
/// 52: No rule changed. Unit, building and improvement identifiers were renamed to the PascalCase of their display names (`Soldier` is `Spearman`, `RelayUplink` is `GreatLibrary`, ...), which changes the serialized state and so every state hash. The old names still load through serde aliases (`types.rs`), for tapes, archived games and fixtures.
/// 53: Humble the mighty: when no rival team is ahead of yours on VP, a capture from the rival team with the most VP counts (owner, 2026-11-22). The save shape is unchanged.
/// 54: Rome and Egypt get faction goals (Sam, 2026-11-22). Rome's Colonia Victrix: a city founded by a level-3 melee veteran within two tiles of a rival's land is held 2 VP. Egypt's royal tomb (`Action::Tomb`): while it is built no Egyptian city builds or grows; after 15 turn ends of work it stands in the capital, held 2 VP. `Player` gains `colonia_city`, `tomb_work`, `tomb_turns` and `tomb_city`.
/// 55: City automation focuses are Military, Economy and a Gold, Science or Food stream; every empire but Nile Egypt gains a Food project (Sam, 2026-11-22).
/// 56: City names follow the faction list in order, so the capital is the historic capital (Rome, Athens, Karakorum, ...); every list holds 60 or more real cities, then "New <name>", before "<Faction> Colony N" (Sam, 2026-11-22). The save shape is unchanged.
/// 57: The Mongols never have Walls (Sam, 2026-11-22: "no walls ever"): no Walls, Castle, Star Fort or later wall level in any era (it opened in the Medieval era before), and a city they capture loses its Walls line. Their Siege still opens in the Medieval era. The save shape is unchanged.
/// 58: Walls levels replace Castle and Star Fort; upgrades are capped by era and Siege covers levels by tier. A rules-57 save is refused like any other; `wasm::json::upgrade_from_49` converts an older state for analysis tooling.
/// 59: Egypt's Chariot Archer replaces its Archer (Sam, 2026-11-25): 3 moves, a shot 40% stronger against the melee line, and Forest or Hills without a road take its whole turn to enter. The Medjay is retired, so Egypt's Spearman is plain (no extra sight). The save shape is unchanged.
/// 60: The tech tree's research goal: `Order::SetResearchGoal` and `Player::research_goal` (fills an empty research queue toward a later technology). No existing order resolves differently.
/// 61: Deals (Sam, 2026-11-25), behind GameSetup::deals: Gold in Peace, Alliance and Open Borders offers either way, Gold gifts to any met empire not at War, and Open Borders as a third treaty. The save shape gains optional fields; off, nothing changes.
/// 63: City upkeep: an empire with up to six cities pays nothing; past that every city it owns (the first six too) costs (cities - 6) Gold a turn, shown as "City upkeep (free up to 6 cities)" in the Gold breakdown. The save shape is unchanged.
/// 64: A unit's upgrade goes to the most advanced researched unit of its line whose strategic supply is spare (`rules::units::supplied_upgrade_plan`), not only the newest researched one: with Iron but no Niter a Phalangite becomes a Pikeman. Save shape unchanged; the view adds `UnitView::upgrade_held_back`.
/// 65: India's Revenue Offices waive their city's upkeep while it still counts toward the empire's city count. A non-capital Office remits all Gold. Save shape unchanged.
/// 66: Byzantium's Buy a city (`Order::BuyCity`, `buy_city`): an offer on a rival's city with the price in escrow, sold after three turns unless War or a price rise stops it; and the fall of Constantinople: taking Byzantium's capital takes every Byzantine city unless its Heir shelters in another. `Player` gains `city_offer`.
/// 67: Research queues may span eras when earlier eras are fully queued first; research itself remains gated to the current era. Save shape unchanged.
/// 68: Pillaging (`Order::Pillage`, `Tile::pillaged`, `Event::TilePillaged`) for improved resource tiles (heal +50 on Farm/Pasture, instant Gold `25 * (era + 1)` on Quarry/Mine/Saltpetre Works/Oil Well/Quartz Mine, half-cost repair via `ProductionItem::Improvement`), and enemy-occupied tile denial (at-War military units and barbarians deny both tile yields and strategic resource supply on non-city-centre tiles).
/// 69: Egypt's Nile Food bonus is +50% (150% of normal), with unchanged Grow and surplus-Food construction.
/// 70: Breach ("capture a walled city") records `walled` on `Event::CityCaptured` before Mongols strip Walls and tracks siege wall breaches (`City::walls_breached_by`, cleared on capture, rebuild, or peace) so breaking Walls and capturing the city during the same war counts as walled.
/// 71: Balance batch (#495, #456, #463, #520): Sparta's kill-heal and city-capture heal apply only to `UnitClass::Melee`; the Mongols have normal Siege access (pre-Medieval restriction removed) and a 33% Production/Gold discount (`cost * 67 / 100`) on pre-Modern horse-mounted units (expiring at Early Tank; upgrades unchanged); Jet Bomber range is 16 and Stealth Bomber range is 20. Save shape is unchanged.
/// 72: Core bug & balance batch (#519, #521, #570, #565, #586, #588, #591): same-turn `Order::Rebase` evacuates aircraft before voluntary `Order::Raze`; diplomatic transitions (`make_peace`, war/alliance/open-borders) mark teams met; city upkeep capped at 4 Gold/city (`CITY_UPKEEP_PER_CITY_CAP`); declined/expired Peace offers incur a 10-turn cooldown (`PEACE_OFFER_COOLDOWN_TURNS`; Open Borders/Alliance stay 5); Stealth Bombers have unlimited strike and recon range (`has_unlimited_air_range`); `Order::RangedAttack` clears `unit.goto`; Settler cost scales from live cities + owned Settlers (including buying and production-start). Save shape is unchanged.
/// 73: Occupation lock (#593): occupation-locked garrison units cannot shoot (`Order::RangedAttack`) or enable `Order::SetAutoFire`; `occupation::hold_locked_units` assigns `StandingOrder::Sleep` (never `AutoFire`) to all locked units and downgrades any existing `AutoFire` to `Sleep`. Save shape is unchanged.
/// 74: Egypt Growth queue advancement (#568): when an Egyptian city running `IndustryProject::Grow` has at least one item queued behind it, the next natural food-driven +1 population gain completes `Grow` and advances to the next queued item (after `produce()`). `Grow` with an empty queue remains indefinite. Save shape is unchanged.
/// 75: Siege upgrade costs 0 Gold (#639): `SIEGE_BASE_GOLD = 0` and Military Engineering no longer applies a Siege Gold discount (still halves unit upgrades); 1 Iron supply, Mathematics, own territory, and the unit's turn remain the requirements. Save shape is unchanged.
/// 76: Single-player "One more turn" post-victory continuation (#649): `GameState::continued_after_victory` (omitted when false) and `GameState::continue_after_victory()` resume a won single-player game with `finished = false` while preserving `winner` and suppressing further victory or turn-limit termination.
/// 77: Harrying (#459): pre-Modern horse-mounted melee charges (`data::is_horse_mounted`) against a visible enemy unit reachable at turn start keep pursuing past normal moves if the target retreats, until overtaking and striking it or hitting a natural stop condition (friendly city with HP, blocked/impassable path, lost sight, target destroyed, or cycle guard). Ordinary travel, Keshig ranged shots, and armour from Early Tank on do not trigger Harrying. Save shape is unchanged.
/// 78: 10-turn Gold per Turn (GPT) in diplomatic deals (#561): `Order::ProposeTreaty` and `PeaceProposal` gain optional `gold_per_turn`, and `DiplomacyState` gains `gpt_deals: Vec<ActiveGptDeal>` (transferred each turn for `GPT_DEAL_TURNS = 10` turns via `economy::effective_gpt_transfers`, capped by available post-upkeep funds so payer and recipient always move the exact same amount, cancelled on War or elimination). New save fields default empty/0; version-77 saves are refused like any other.
/// 79: World Age holding cards (Buildings, Population, Territory, Cities) count current totals held, and Fight cards count deeds since the Age reveal; scoring one Age no longer resets another Age's count. `EraRecord` loses its holdings snapshot (`levels`, `counting_since`).
/// 80: Barbarian camps advance their melee and ranged units through the Modern era once half the living empires know each unit's technology (`rules::barbarians::unit_kinds`); barbarian Howitzers and later guns gain indirect fire at that same Steel threshold (`rules::barbarians::knows_tech`). Save shape unchanged.
/// 81: Byzantium's Walls of Constantinople replace the Heir (#487): `BuildingKind::WallsOfConstantinople` (only in Byzantium's own original capital; Engineering, 600 Production, never bought) keeps the city's Walls at Byzantium's era level with a larger bar set by level (`combat::CONSTANTINOPLE_WALLS_HP`), recovers 10% a turn after two turns without a damaging hit (`City::last_attacked_turn`); an era change carries the damage over (`rules::cities::constantinople_walls_turn`), survives a breach (the Walls fall and rise again) and is destroyed on capture. Byzantium's goal (`GoalRule::Walls`, alias `Heir`) is 2 VP while they stand. The Heir can no longer be trained (`UnitKind::HeirToTheThrone` stays for old records), `Unit::heir_of`, `UnitView::heir_of`, `CapitalFallView::refuge`, `Event::HeirBorn` and `Event::HeirRefuge` are removed, and the fall of Constantinople has no refuge. Save shape gains `CityMemory::constantinople_walls` and `CityView::constantinople_walls`/`constantinople_walls_stage`.
/// 82: Non-resource terrain improvements (#526): `ImprovementKind` gains `LumberMill` and `Aquaculture`, and `Tile` / `TileMemory` gain optional `terrain_improvement: Option<ImprovementKind>` (omitted when `None`). Cities can improve non-resource Grassland/Plains (Farm: Irrigation -> CropRotation, 30 Prod), bare Hills (Mine: BronzeWorking -> IronWorking + Railways +1 Prod, 40 Prod), Forest (LumberMill: Machinery -> Railways, 40 Prod), and Coast (Aquaculture: GreenRevolution, +2 Food, 40 Prod, un-pillageable). On hidden-resource reveal or ownership transfer, matching kinds carry over (bare-Hill Mine -> Iron/Coal Mine), while mismatched terrain improvements keep paying their terrain yield until replaced by building the resource works.
/// 83: The world wonder roster approved in #499, one per era: Marib Dam (Masonry), Library of Alexandria (`GreatLibrary`, Philosophy), Grand Canal (Machinery), Venetian Arsenal (Military Engineering), Suez Canal (Railways, two Banks), Highland Park Ford Plant (Replaceable Parts, needs a Factory), Bletchley Park (Electronics), Kennedy Space Center (Guided Missiles) and Fab 18 (Robotics), each with one era-sized city yield. The Pyramids, Hagia Sophia, Grand Bazaar, Royal Arsenal, Eiffel Tower and ITER are retired; their names load as their era's new wonder (serde aliases), which changes every state hash that holds one. One completed wonder per empire is unchanged.
/// 84: Technology prerequisite branches and rolling two-era foundation (#441): each technology defines direct prerequisites in `eras::TECHS`, and researching an era-`E` technology requires its direct prerequisites plus all technologies from era `E - 2` and earlier (`E - 1` may remain incomplete). `TechOption` exports `prerequisites`, `missing_prerequisites`, `foundation_era`, and `missing_foundations`. Save shape is unchanged.
/// 85: Simplified Byzantium Buy a city (#712): `Order::BuyCity { city }` buys a bordering rival non-capital city at the end of the turn for its public price, paying the seller in full; each prior city Byzantium has bought adds `+50%` (`buy_city::PRIOR_PURCHASE_PERCENT`) to future purchases (`Player::cities_bought`). Overbid tiers, the 3-turn escrow countdown (`Player::city_offer`, `PlayerView::city_offers`), price-raising cancellation, and the 10% fail fee are removed; `Event::CityBought` replaces `CityOfferMade`/`CityOfferEnded`.
/// 86: The game history records two more series per empire for the post-game report: `EmpireHistory::production` (Production the cities made that turn) and `EmpireHistory::territory` (tiles owned after the turn), both omitted when empty. A series added after a game's record began stays empty for that game rather than restarting the record. No rule changes.
/// 87: Balance batch (#731): Germany's live goal requires a Ruhr Foundry in every city with at least 4 cities (`GERMANY_GOAL_CITIES = 4`); capturing an Athenian city grants a free technology only if Athens knows a technology the captor lacks, restricted to that pool (`Player::free_techs_pool`); bare non-resource terrain improvements yield +1 with no auto-upgrade or Railways bonus while bonus resources (Wheat, Cattle, Stone, Copper) yield +2 base and +3 upgraded; city upkeep starts past 5 free cities (`CITY_UPKEEP_FREE = 5`) and caps at 5 Gold/city (`CITY_UPKEEP_RATE_CAP = 5`).
/// 88: The Athenian Lyceum gives +5 Science (was +6); cost (70 Production) and the Library it replaces (+3 Science) are unchanged. Raise the Warbands waits `goals::WILD_COOLDOWN_TURNS` (10) after each call (`Player::wild_called_turn`, optional, omitted when `None`).
/// 89: An attack on a hostile city or unit never walks away from its target to go round the enemies in front of it: when the only way round starts with a step farther from the target while an enemy holds a closer tile, the attacker holds, keeps its order and needs orders (`MoveBlocked` reason `movement::ENEMIES_IN_THE_WAY`). Save shape is unchanged.
/// 90: Only a hostile occupant triggers the attack detour hold. Neutral blockers still affect pathfinding. Save shape is unchanged.
/// 91: A melee winner takes the tile: a defender that survives a parting hit (G21) and completes its step away leaves its tile to the attacker, which moves in (`rules/movement.rs` step 5: the departing enemy is a dependency, like a departing friend). If the defender's step fails it holds the tile. Before 91 the attacker stayed put unless it killed. Save shape is unchanged.
/// 92: Base military strength grows 20% per era (#819). Save shape is unchanged.
/// 93: Air-order claims are per player and aircraft (including same-turn raze evacuations); an order naming another player's aircraft never takes its owner's order slot, and missing, rival and rival-land-unit ids share one refusal.
/// 94: An attack whose target was present at turn start and dies before movement (ranged fire) with nothing hostile left on its tile and no foreign city there becomes a move onto that tile, instead of ending where the attacker stood (`MoveBlocked` reason `its target was destroyed before it could attack` is removed). Save shape is unchanged.
/// 95: A military unit bought this turn that appears beside its city because the garrison holds the tile backs that city up for the turn: in any movement round in which an enemy attacks the city it is relief as if ordered to step in (`rules::bought_standby`, `movement::resolve_movement_with_standby`). Save shape is unchanged.
/// 96: India's non-capital cities send their Gold to the treasury before they build a Revenue Office (the remittance drawback and the `india_remittance` / `india_office_full` ablations are retired; `CityView::revenue_office_remittance_gain` is removed). Save shape is unchanged.
/// 97: The coalition pact (#891, `diplomacy::pact`): `Order::Coalition { against, join }` pledges a team to (or out of) the coalition against the race panel's target (a team close to winning, else the leader by 3 VP on a 10-VP race); `DiplomacyState::pact` (omitted when `None`) and `DiplomacyView::pact`; `Event::Coalition`. The pact launches at the start of a turn's resolution, adding a War declaration for every member at Peace with the target, when two or more members' reach-weighted armies reach the target's, the target holds its victory target, or it declared War on a member; members not at War with it after a launched turn leave, and the pact dissolves when the target is no longer the race panel's target. Hard AI pledges by a seeded draw on its wariness (gene `coalition_pact`).
/// 98: Following a friend that attacks out of its tile (#892): a melee attack on an adjacent enemy unit that kills it even on its lowest roll and cannot lose (`movement::sure_to_clear`) no longer counts as staying put: its tile is planned as a free tile, so a friend behind it routes straight through and steps in as it advances. A confirmed route whose next step is a friend attacking an enemy unit from that tile keeps that step instead of being re-planned round it. A unit whose step waited on a friend's attack that did not clear the tile stays put, drops its order and needs orders. Save shape is unchanged.
/// 99: Barbarians have goals (`rules::barbarians`): raiders pillage improvements for camp plunder (`Camp::plunder`; a Farm or Pasture also heals them), attack a raided city whose Walls can't fire, burn a non-capital they break into or loot a capital (`Event::CityLooted`, `BarbarianState::looted` respite), keep out of firing Walls, fall back to their camp below `RETREAT_HP` and heal beside it, and camps spend plunder on more raiders up to `MAX_ARMY`. `barbarians::raise_uprising` raises camp-less raiders against a city (`BarbarianState::uprisings`). New fields are omitted when empty.
/// 100: World Age cards are prices paid by an order (#915). Seven kinds (`objectives::Objective`), so over the eight Ages only the last can repeat a kind and never the kind of the Age before it: Tribute (Gold), Treatise (Science; research waits, `Player::treatise`), Triumph (retire units with 3 promotions), Levy (all supply of the Age's strategic resource for 30 turns, `Player::levy`), Emigration (the largest cities lose half their people), and the captures Breach and Humble the mighty, which still score by themselves. A paid card scores only through `Action::PayAgeCard { era, units }`, at most one a turn, at the price of the Age in which it is paid (`Objective::price`). Cards of the Machine Age and later are worth 2 VP and ask more (`objectives::card_vp`). The holding cards (Cities, Population, Territory, Buildings, Veterans) are removed. Save shape gains `Player::treatise` and `Player::levy`; `Event::EraObjectiveScored` gains `vp` and `how`; new events `TreatiseBegun`, `LevyEnded`; `ObjectiveView` gains `name`, `vp`, `price`, `next_price`; `ObjectiveProgress` gains `blocker`, `veterans`, `cities`, `units_hit`; `PlayerPublic` gains `levy`, `treatise`.
/// 101: The Celts feed the warbands (#945): an upkeep of Gold per barbarian camp near their cities; save shape unchanged.
/// 102: A melee pursuit of a hostile civilian that steps under a hostile military escort (outside a city) fights the escort under the ordinary combat rules instead of stopping beside it (#939); a win moves in and takes the civilian, a surviving escort ends the order. Save shape is unchanged.
/// 103: Combat is deterministic: no damage roll (was 80-120% per side, a Civ 6 carry-over); every hit deals its base damage, so the forecast is exact (win and loss chances are 0 or 100). Fewer hidden draws: an ancient ruin's reward is fixed by the game seed and its tile (`rules::units::ruin_roll`), not the turn or the unit that enters. Two empires buying one tile the same turn follow a line of succession instead of a draw (`rules::cities::defer_contested_tile_buys`): the closer city, then the larger, the older, the higher price, and a seeded draw only for an exact tie; the loser gets `Event::TileBuyLost` naming the rule (`events::TileContestRule`). When a team's units enter an emptied city together, equally healthy ones are ranked by meeting strength, then lowest unit id, instead of a draw (`rng::purpose::CITY_CAPTURE` retired). Save shape is unchanged.
/// 104: Tech cards hold at most three rows; four new technologies take over existing unlocks (49 in all). Horsemanship (Classical, 58): the Cataphract, from Iron Working. Guilds (Medieval, 130, needs Currency and Feudalism): the Grand Canal and +1 Production per Workshop family, from Machinery. Steam Power (Industrial, 372, needs Industrialization; Railways now needs it): the Suez Canal and Mines on a resource +1 Production, from Railways. Assembly Line (Machine Age, 408, needs Replaceable Parts): the Highland Park Ford Plant and Factories +2 Production, from Replaceable Parts.
/// 105: Passive repair for damaged standing regular Walls (#863): after `combat::WALLS_QUIET_TURNS` (5) turns without a hit (`City::last_attacked_turn`) and with no adjacent at-war military unit, standing regular Walls (`wall_tier() > 0 && walls_damage > 0`) regain `combat::WALLS_REPAIR_PER_TURN` (20) HP per turn (`rules::cities::repair_walls`); breached regular Walls never rebuild passively. `combat::CONSTANTINOPLE_WALLS_QUIET_TURNS` is raised from 2 to 5 turns. `CityDetail` gains `walls_repair_in` and `walls_repair_blocked` (omitted when absent/false). Save shape is unchanged.
/// 106: Coast-only unit embarkation (#967): researching Ancient `Currency` (`data::EMBARK_TECH`) allows land units to enter `Terrain::Coast` starting the following turn at 1 move per step (no road bonus, land tie-break on equal-cost routes, existing `passage_allowed` border rules). Embarked units fight at normal strength with 0% terrain defense and no fortification bonus (idle fortification accrual suppressed on water), and Settlers cannot found cities on `Coast`. Deep `Ocean` remains impassable. Save shape is unchanged.
/// 107: Trade & 30-turn leases (#1008, behind `GameSetup::deals`): `GPT_DEAL_TURNS` is raised from 10 to 30 turns; `Order::ProposeTreaty` and `PeaceProposal` gain optional `resources: Vec<ResourceTerm>` for 30-turn strategic resource supply leases (`RESOURCE_DEAL_TURNS = 30`, stored in `DiplomacyState::resource_deals` and exposed in `DiplomacyView::resource_deals`), usable standalone via `TreatyKind::Trade` or bundled into Peace/Alliance/Open Borders; `DiplomacyView::spare_supply` exposes met living empires' spare supply for mutually revealed strategic resources; declaring War while owing active net GPT records a visible betrayal (`BETRAYAL_TURNS = 20`). New save fields default empty.
/// 108: Post-Industrialization VP pacing and auto-scaling Walls (#1010): (1) World Wonders are worth 1 VP (`scoring::GREAT_WORK_VP`) and score only for their builder while held (capture denies the builder's 1 VP and awards 0 VP to the captor); (2) World Age cards score 1 VP through World War (Ages 2–7) and 2 VP from Modern Era (Ages 8–9, `objectives::TWO_VP_FROM_ERA = 8`, `TRIBUTE_GOLD_TWO = [1900, 2100]`); (3) standing Walls auto-scale their base tier to the owner's current era on completion and at turn-end (preserving damage so era-up never heals mid-siege), while `BuildingKind::UpgradeWalls` adds stackable +10% Walls HP fortification (`City::walls_upgrades`, up to `data::MAX_WALL_UPGRADES = 5`, plus immediate repair; reset on breach/strip). `City`, `CityMemory`, and `CityView` gain `walls_upgrades` (omitted when 0).
/// 109: Post-Game Map Replay (#1015): `GameHistory` gains `owner_deltas` (per-turn `(tile_index, Option<PlayerId>)` tile ownership changes) and `city_events` (`CityHistoryEvent`: city foundings, transfers, and removals with tile index and original-capital flag), both omitted when empty; `PlayerView` gains `replay_terrain` (full terrain array, present only when `finished && full`). No rule changes.
/// 110: Coastal bonus resource Fish (`Resource::Fish` on `Coast`, +2 Food improved, sparse outside start `CLEAR_RADIUS`), turn-one `ImprovementKind::FishingBoats` (30 Production, upgrades to Aquaculture at `GreenRevolution` for +1 Food, un-pillageable like `Aquaculture`), and `settlement::site_potential` counts water yields (`Coast`/`Ocean`) as cities work them (#932).
/// 111: Ancient `Sailing` technology (#1031): adds `TechId::Sailing` (Ancient, 30 Science, no prerequisites, no Classical dependents; 50 technologies in all) and moves Coast-only unit embarkation (`data::EMBARK_TECH`) from `Currency` to `Sailing`. Save shape is unchanged.
/// 112: Rivers (#1013): deterministic hex-edge rivers (`Tile::river`, `TileView::river`, `rivers::generate`). Cities on a river gain +2 Food (`rivers::RIVER_CITY_FOOD`); non-city passable land tiles adjacent to a river gain +1 Food (`rivers::RIVER_TILE_FOOD`). Melee attacks across a river edge lose 20% base strength (`combat::RIVER_CROSSING_PENALTY_PERCENT`, ranged unaffected). Crossing an unbridged river edge costs +1 movement (`rivers::RIVER_CROSSING_MOVE_COST`), waived when roads stand on both tiles.
/// 113: A/B Veteran Unit Promotions (#1014): ground combat units unlock a binary A/B specialization at each of their first 3 levels (`rules::promotion::tier_choices`), chosen via `Order::PromoteUnit { unit, perk }` as a free action (does not consume the unit's turn). Promoting restores up to +20 HP (capped at 100), emits `Event::UnitSpecialized`, and persists across unit upgrades (`Unit::promotions`). Perk modifiers apply in combat, forecasts, movement, and rest healing. `UnitView` gains `promotions` and `promotion_choices`.
/// 114: Modern `Jet Engines` prerequisite (#1035): `TechId::JetEngines` now requires `[Flight, AirPower]` instead of `[Flight, Rocketry]` (Heavy Ordnance), routing jet aircraft through World War `Air Power`. Save shape is unchanged.
/// 115: Embarkation follow-up (#1078): embarked units on `Terrain::Coast` cannot make ranged attacks (`rules::battle::ranged_target`, `forecast::forecast_attack_mode`, `forecast::assault`), and units starting their turn on `Terrain::Coast` gain +1 move (`data::COAST_MOVES`, `rules::units::reset_turn`, `path::route_around_friends_indexed`, `path::crossing_faults_with_bonus`). Save shape is unchanged.
/// 116: Steepen late-game Science cost curve (#1061): maintain a ~1.40x per-tech step from Industrial onward (Machine Age 480–530, World War 680–760, Modern 960–1,060, Future 1,350–1,510; Ancient through Industrial unchanged). Save shape is unchanged.
/// 117: Rome +50% combat strength bonus against Barbarians (#1092): Roman units gain +50% of their base combat strength (or ranged strength when shooting) when attacking or defending against Barbarian units (`data::ROME_BARBARIAN_BONUS_PERCENT`, `combat::add_rome_barbarian_bonus_rules`, ablation switch `FactionRule::RomeBarbarianBonus`). Save shape is unchanged.
/// 118: Level-3 Veteran Unit Naming (#1060): ground combat units receive a deterministic faction-flavored military name when choosing their 3rd veteran specialization (`Unit::name`, `UnitView::name`), can be renamed by their owner at level 3+ via `Order::RenameUnit { unit, name }` as a free action (max 32 Unicode scalar values, sanitized), retain their name across upgrades, and report `unit_name` on `Event::UnitDestroyed` when fallen.
/// 119: Strengthen the Walls of Constantinople to 10× ordinary Walls HP (#1108): `combat::CONSTANTINOPLE_WALLS_HP` raised to `[1000, 1500, 2000, 2500, 3000, 3500, 4000, 4500, 5000]` (levels I to IX). Save shape is unchanged.
/// 120: Nine one-line technology cards gain a second line, each reusing an existing rule (#984). Horsemanship: Pastures and Ranches +1 Production (`improvements::production_bonus_tech`), so the Aztecs no longer skip it. Code of Laws: 1 more city free of city upkeep (`economy::city_upkeep_free`). Education: a technology another living empire knows costs a further 5% of its listed cost less (`data::EDUCATION_DIFFUSION_PERCENT`). Banking: production Gold purchases cost a tenth less (`economy::buy_discount_percent`, carrying the exact multiplier through final Gold rounding: 180%, Swiss 157.5%). Ballistics: a ranged land unit earns 1 more XP per shot at a unit (`data::BALLISTICS_XP_BONUS`). Replaceable Parts: a resting unit heals 5 more outside its own territory. Flight: cities see 1 tile farther (`visibility::city_sight`). Electricity: +1 Science per University family. Mass Mobilisation: a resting unit heals 10 more in its own territory. Save shape is unchanged.
/// 121: Complete G18 one-attack-per-order (#1170): every surviving unit that attacks (including meeting participants and assaults on an ungarrisoned 0-HP city) clears its destination, route, and attack target after movement completes (`rules/movement.rs::movement_round`, `end_engaged_orders`) and returns to the order queue, even if its target died or it could not advance (e.g. killing a city's garrison while the city still has HP, a blocked multi-attacker, a bounced ranged attack on a 0-HP city, or winning a fight along a multi-turn route). Save shape is unchanged.
/// 122: Promotion heal on level-up (#1171): the +20 HP promotion heal (`promotion::PROMOTION_HEAL_HP`, capped at 100) now applies automatically when a unit gains a level in `rules::promotion::grant_xp` during turn resolution (before the next turn starts) rather than when queuing `Order::PromoteUnit`. `Event::UnitPromoted` gains `healed`; `Event::UnitSpecialized` drops `healed`. Save shape is unchanged.
/// 123: Stock Exchange requires 1 Oil (`resources::SUPPLY_TIERS`, keeping Bank's Niter), and Fusion Power waives Stock Exchange's Oil alongside Factory's Coal and Research Lab's Oil (`resources::fusion_waives`, `building_need_for`; #1193). Food buildings (Mill, Supermarket) and Air Defence remain free of strategic supply. Save shape is unchanged.
/// 124: Mongols start with a Horseman and a Scout instead of a Spearman and a Scout (#1204): `game::starting_units` spawns `[UnitKind::Scout, UnitKind::Horseman]` for `Faction::Mongols` unless `FactionRule::MongolsStartHorseman` is ablated. Save shape is unchanged.
/// 125: Russia joins (#1217): Mass Conscription (`FactionRule::RussiaConscription`) halves Production and Gold cost of land military units (Melee, Ranged, Mounted; not Scouts, Settlers, or Aircraft) while requiring city population >= 2 and consuming 1 population on completion/purchase (with `settle_territory` border release and pop-1 pause/bank); Cossack (`FactionRule::RussiaCossack`) replaces Cavalry with +20% combat strength in or adjacent to own territory; Zemstvo (`FactionRule::RussiaZemstvo`) replaces Mill with +4 Food and +1 Production; Scorched Earth (`GoalRule::ScorchedEarth`, `Action::ScorchedEarth`, `FactionRule::RussiaGoal`) destroys all owned tile improvements (requires >= 20 standing improvements) for +2 permanent VP (`Player::scorched_earth_used`, `Event::ScorchedEarth`).
/// 126: Inca joins (#1218): Mit'a moneyless economy (no Gold, free upgrades in own cities, 0 Gold upkeep, -3 Food/turn army upkeep per military unit past 2), Warak'aq (Composite Archer ignoring Hills/Forest move cost, +20% ranged from Hills), Tambos (Roadworks at 70 Prod, 10/14 hex range, +1 Food, +10 HP/turn healing), and Imperial Granaries (Live 2 VP goal: +100 net Food surplus/turn). Save shape is unchanged.
/// 127: Inca Warak'aq replaces Archer (Ancient) instead of Composite Archer (Classical) (#1300): keeps its Hills/Forest 1-move cost and +20% ranged strength from Hills (`data::special_unit`, `data::is_warakaq_rules`, `data::unit_name_for`), upgrading into ordinary Composite Archer at Engineering. Save shape is unchanged.
/// 128: Triumph World Age cards also accept veteran aircraft (#1334). Retiring an aircraft removes it from its hangar and releases its strategic supply. Save shape is unchanged.
/// 129: Aircraft can be disbanded, releasing their hangar slot and strategic supply (#1338). Save shape is unchanged.
/// 130: Switching a city's build from a unit to a newer form of it along its upgrade line carries the progress over instead of banking it with the old form (#1342). Save shape is unchanged.
/// 131: Player campaigns (#1431): `Order::SetCampaign { unit, city }` puts a land military unit in (or takes it out of) a campaign against an enemy city as a free action (`campaigns`). `Player::campaigns` keeps each campaign's record; `Unit::campaign` and `Unit::prepared` (owner-only in `UnitView`, `PlayerView::campaigns`). At the end of each turn a campaign ends when its city is taken, lost or at peace, or its army is gone (`Event::CampaignEnded`), and says when it stalls (`Event::CampaignStalled`, 2 turns with a member near the city and no damage to it). Prepared assault: an army whose members all stood within 3 tiles of the city at the end of a turn gains +25% base strength on its attacks for its first 2 turns of attacking (`campaigns::PREPARED_PERCENT`, breakdown line). Older saves load with no campaigns.
/// 132: A valid air strike also scouts its target like `Order::AirRecon` (#1477): `rules::air::resolve_ranged_phase` records an `AirRecon` reveal of the tiles within `data::RECON_RADIUS` of each valid strike's target for the next turn, landed or intercepted, so a follow-up strike needs no separate Recon. Save shape is unchanged.
/// 133: A production plan can hold one Upgrade Walls per stack left (queued copies count toward the +50% cap when the queue is checked), and buying Upgrade Walls removes only the bought copy from the plan (#1473). Save shape is unchanged.
/// 134: An empire is eliminated as soon as it has no city, even with Settlers left (`rules::units::check_elimination`). Its military units (Scouts excepted) become barbarian rebels where they stand, keeping HP, experience, promotions and name, and raid the nearest city taken from it (`rules::barbarians::raise_rebels`, through `BarbarianState::uprisings`); its Settlers, Scouts and other civilians are removed. `Event::PlayerEliminated` gains `rebels` (omitted at 0). Save shape is unchanged.
/// 135: Based aircraft heal: an aircraft with no order that turn that fought no interception regains `data::HEAL_TERRITORY` health in its hangar (+`data::MASS_MOBILISATION_HOME_HEAL` with Mass Mobilisation) at the end of the ranged phase (`rules::air::resting_heal`); before, aircraft regained health only on a level-up. `AircraftView::resting_heal` shows the rate. Save shape is unchanged.
/// 136: The Inca pay the Tribute Age card in Food (`objectives::Price::Food`, `objectives::price_in_kind`): the Gold price, one Food for one Gold. Paying starts it (`Event::TributeBegun`); each turn every Inca city's surplus Food above what its people eat goes to it instead of growth (`rules::cities::process_cities`) until it is paid, then the card scores (`objectives::finish_food_tribute`). Tile claims and releases ignore Gold for the Inca (`economy::owner_tile_potential`). Save shape gains `Player::food_tribute`; `PlayerPublic` gains `food_tribute`.
/// 138: Mit'a: a building the Inca can build gives its Gold as Food (`data::building_stats_for_rules`); the Grand Canal gives them +2 Food instead of +2 Gold. Save shape is unchanged.
/// 139: A no-Gold empire (the Inca) that first sights a Gold-reward natural wonder gains its Science reward (`wonders::DISCOVERY_SCIENCE`, 50 stored Science) instead of nothing, as a ruin's Gold becomes Science (#1540). Save shape is unchanged.
/// 140: A technology whose unit, supply building tier or Siege tier uses a strategic resource requires the technology that reveals that resource (`eras::TECHS`; `eras_tests::no_unlock_needs_a_resource_before_its_reveal_tech`). Save shape is unchanged.
/// 141: Bombarding what has no defence left (`rules::bombard`): a ranged shot or air strike on a hostile city at 0 HP with no garrison kills one population (`Event::CityBombarded`), and the hit that kills its last population destroys the city (`Event::CityRazed { bombed: true }`; no Gold, not a capture). Held ground shots that find nobody land this way after movement. A shot or strike on a barbarian camp with no unit on it destroys the camp for no Gold (`Event::BarbarianCampCleared { bombed: true }`). Such hits still earn no XP. `BattleForecast::bombard` says what the hit will do. Save shape is unchanged.
/// 142: Battle records and earned names (`rules::battle_record`). Every land and sea unit keeps a record of its battles, the enemy units it destroyed, the cities it took and where (`Unit::record`, read from the turn's events at the end of resolution; own units see it as `UnitView::record`). The name a ground unit earns with its third veteran promotion now comes from that record instead of a numbered stock title: its people's epithet for its best-known deed (took a city, destroyed 3 or more enemy units, or held its ground) and the city nearest where it did it, e.g. "Ironsides of Amyclae" (`battle_record::earned_name`); `Event::UnitNamed` announces it. Save shape gains `Unit::record`.
/// 143: A barbarian camp clears `scout_report` when it has no living scout (`rules::barbarians::prune`), so killing a scout on its way home stops the raid instead of handing it to the next scout (#1667). Save shape is unchanged.
/// 144: An empire that uses no Gold (the Inca) takes a one-off Gold reward for clearing a barbarian camp or pillaging a Gold improvement as the same amount of Food (one Food per Gold) in its city nearest the camp or tile (`rules::gold_as_food_target`; `Event::BarbarianCampCleared::food`, `Event::TilePillaged::food`, `PillagePreview::food`). Its Hard AI pillages a Food-paying improvement as others pillage a Gold one. Save shape: the new `food` fields default to none.
/// 145: An auto-explore route blocked during movement keeps the unit on auto-explore (no `Event::AutomationStopped`); its next turn is planned from where it stopped. Save shape is unchanged.
/// 146: Overkill carries over (`rules::bombard`): an air strike on a hostile city at 0 HP that kills its last defender with damage to spare, or lands after every defender on the tile is dead, kills one population as if the city were empty (`battle::Carry::spill`), and the last population destroys the city. Counted only if no defender stands on the tile once the stage's dead are gone. `Event::CityBombarded` gains `overkill` (omitted at 0); `BattleForecast::spill` says when a strike will do it. Save shape is unchanged.
pub const RULES_VERSION: u32 = 146;
pub mod scenario;
pub mod scoring;
pub mod settlement;
pub mod state;
pub mod types;
pub mod validation;
pub mod view;
pub mod visibility;
pub mod wonders;
pub mod yields_cache;

pub use events::Event;
pub use forecast::{
    AlongsideAttack, AssaultGarrison, AttackMode, BattleForecast, BombardForecast,
    CityAssaultForecast, CombinedAttackInput, CombinedAttackKind, CombinedAttacker,
    CombinedCityFire, CombinedUnitForecast, GarrisonForecast, PendingPromotion, city_attack_target,
    city_fires, city_strike_target, forecast_attack, forecast_attack_mode, forecast_city_assault,
    forecast_city_strike, forecast_combined_attack, forecast_combined_attack_with_departing,
    project_promotions_on_view,
};
pub use game::{new_game, try_new_game};
pub use hex::Hex;
pub use orders::{Order, OrderError};
pub use resources::{Resource, ResourceClass, SupplyUser};
pub use rules::{resolve_turn, validate_orders};
pub use state::{AiDifficulty, GameSetup, GameState, PlayerSetup};

#[cfg(test)]
mod bicycle_tests;
#[cfg(test)]
mod campaigns_tests;
#[cfg(test)]
mod chariot_tests;
#[cfg(test)]
mod constantinople_walls_tests;
#[cfg(test)]
mod eras_tests;
#[cfg(test)]
mod faction_rules_tests;
#[cfg(test)]
mod keshig_tests;
#[cfg(test)]
mod modern_era_tests;
#[cfg(test)]
mod pricing_tests;
#[cfg(test)]
mod projects_tests;
#[cfg(test)]
mod recon_tests;
#[cfg(test)]
mod units_tests;
#[cfg(test)]
mod walls_tests;
pub use types::*;
pub use view::{
    PlayerView, PublicView, ViewDetail, player_view, player_view_cached, player_view_detail,
    player_view_with, public_view,
};
pub use yields_cache::ViewCache;

#[cfg(test)]
mod aztecs_tests;
#[cfg(test)]
mod pillage_tests;
#[cfg(test)]
mod rome_tests;
