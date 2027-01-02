# Game setup and start

Part of the Legatum rules reference (index: `index.md`). Answers: How are factions, AI levels, seats and the calendar set up, and what does an empire start with on turn 1?
Moved verbatim from `game-rules.md` on 2026-11-22, in the original order; the original section headings are kept inside.

## New-game faction setup

In the app lobby, explicit faction choices are kept and every Random seat is resolved in player
seat order from factions no seat has chosen or already received. The seeded draw is deterministic;
once all factions are in use, a repeated draw is limited to the least-used factions
(`app/src/lobby.ts::resolveFactions`, `app/src/gameSetup.ts::factionChoiceIndex`). Without an account (#4646, `app/src/access.ts`; only in builds with an accounts service, so source builds and tests have everything open) a player's own seat can take only the six starter factions, its Random draws only from those, and `problems` blocks a start with more than 6 empires or a Large map. AI seats may be given any faction by hand (Random excludes Beta factions for every seat; no faction is in Beta now). The lock is lobby-only and never checked in a turn or a loaded game. A signed-in host's room is open to every guest; a room whose host has no account sends `human_factions` (the starters), which limits guests who have no account either and the Random draw of human seats. Online rooms make the same draw in Rust (`crates/wasm/src/host/staging.rs`, sharing `faction_choice_index` and `BETA` with `crates/client/src/lobby.rs`), with that list. Core
`GameSetup::all_ai` seats eight distinct factions from the original nine-faction pool, rotating the omitted faction with the seed; Egypt is selected explicitly in the app or test setups so established seeded tapes do not change
(`crates/core/src/state.rs::GameSetup::all_ai`).

New app lobbies select **Athens** for your own seat, solo and hosted (2026-12-30, #4173; `crates/client/src/lobby.rs::DEFAULT_PEOPLE`); the peoples' order, which the seeded draws use, is unchanged. New app lobbies default every AI seat to **Normal**. The single game-wide AI level is stored under the release-independent `legatum.lobby.difficulty` key; Easy and Very Easy are explicit choices. The game view
exposes each seat's recorded difficulty and Search (Training) flag, shown in Diplomacy and the victory race
and score ledger (`app/src/lobby.ts::newLobby,rememberDifficulty,buildSetup`,
`crates/core/src/view.rs::public_view`, `app/src/map/EmpireDiplomacy.tsx`, `app/src/ui/VpTrack.tsx`,
`app/src/ui/ScoreLedger.tsx`).

**AI levels (2026-11-21; 3-layer search stack promoted to the default level 2026-12-06, #1018; Asymmetric Compute Budget Fast/Live split 2026-12-26, RFC #3236):**
players are offered **Very Easy, Easy and Normal** (`VeryEasy`, `Easy` and `Normal` in the Rust code; saves, tapes, online rooms and uploaded games store the old names `"Easy"`, `"Normal"` and `"Hard"`; the app maps them in `app/src/lobby.ts::LEVEL_LABEL`; this reference uses the names on screen), and all three plan only from the seat's own
`PlayerView`. Normal is the default. **Since 2026-12-30 (#4324) every level plays the same AI**; Very Easy and Easy
only handicap the AI empire (`crates/core/src/handicap.rs::Handicap::of` holds the numbers): a cut from
each city's Production, Gold and Science (`economy.rs::apply_yields_item_modifiers`, not Food, interest,
tribute or other income) and from every unit's base strength (`combat.rs::Fighter::add_handicap`; city strength and city shots are not weaker, but an Air Defence's interceptor is). Army points count the weaker strength (`army.rs::effective_strength`). Each shows in the breakdown under the level's name on screen, "Very Easy level (−N%)" or "Easy level (−N%)" (`handicap.rs::label`). Normal AI
and human empires (a stand-in for an absent player included) have none. Barbarian units take the strength cut of the hardest AI empire in the game, eliminated ones included (#4481), shown by that level's name too; with no AI empire they take none. For human-facing live
games (browser WASM `Session`, online `Host`), `make_brain` wraps every non-Training AI seat in `SearchBrain` with
`SearchConfig::live_normal()` (win plan, deeper `jtd=3,jta` air-aware LiveTactical joint army tactics, and the fitted position
value, `crates/ai/src/search/`). Headless batch simulations (`legatum-sim`), CI tape pins, and
training sweeps explicitly construct `SearchConfig::fast_normal()` (`experimental_full()`, `jtd=0`, `jta=false`)
to keep batch throughput high while human-facing play uses the deeper Live AI profile. A browser
that remembers the retired `HardExperimental` preference opens on Normal. `PlayerSetup::experimental`
stays as a retired `serde(default, skip_serializing_if)` compatibility field (omitted on new setups,
ignored by `make_brain`): historical Rules 106 tapes (`"Hard"` alone or `"experimental": true`) preserve
their `initial_hash` and replay their recorded orders bit-identically, while continuing a loaded old
save adopts the current Live AI opponent policy for subsequent turns.

**Training is a research tool, not a level a player can choose:**
its battle study reads the true state, including units the seat cannot see, so no production build
lists it in any picker (solo lobby and online staging). A development build (`npm run dev`)
offers it with `?training=1` in the URL (remembered under `localStorage['legatum.dev.training']`;
`?training=0` forgets it; `app/src/lobby.ts::trainingSwitch,offeredLevels`), and there its
description says it uses the true positions of nearby units. With the switch off, a stored lobby
preference of `Training` or the older `HardSearch`, and a lobby or online room whose seats carry the
`search` flag, read as Normal and start a game without the flag (`levelOf`, `levelFields`,
`readDifficultyPreference`, `app/src/staging.ts`). Nothing changed in the core, the save shape or
the hashes: a save or tape recorded with Training still loads, is labelled Training in Diplomacy
and the race, and keeps running its battle study. The online host relays the `search` flag unchanged
(`crates/wasm/src/host/staging.rs`); it offers no picker of its own.

**Training (2026-11-07):** replaced "Hard + Search" and is saved as the same `PlayerSetup::search`
flag on a Normal AI seat (no rules change, no save-shape change). A Training seat
plays the ordinary AI (`crates/wasm/src/session.rs::make_brain`), except in its battles: each turn its
orders are computed at the start of the turn (`Session::pending_ai_orders`), and every battle in
scope (an enemy city with its army within 2, its own city with an enemy army within 2, or armies
within 2 of each other; at most 3 per seat, every own unit within 3 of the centre searched) is cut
into an arena from the **true state** (the teacher may see everything) and searched by coordinate
descent over every legal per-unit order (hold, rest or heal, every move tile in reach, every
ranged and melee target; melee under 10% to win and moves away from the fight other than one
retreat tile are pruned, except that a melee charge on an enemy city is never pruned: the shots may
zero the city first, then the charge walks in, `training.rs` `SUICIDE` and `city_at`, 2026-11-08), restarted from the AI's orders and the lab's storm, focus and wait,
scored by rollouts of up to 20 turns (the AI continues for the seat; the enemy alternates the AI and a
sortie policy; common dice for every candidate), `crates/ai/src/training.rs`. The searched orders
replace the AI's only for the battle's units; nothing else changes, and the human seat is never
searched live (his battle positions are logged with his orders instead). The search runs while
the human plans (in WASM slices in the browser) and is capped at 15 s a turn
(`localStorage['legatum.training.capMs']`); at the cap the best orders found so far are played.
The UI: a top-bar chip while it runs, a progress card if End Turn has to wait, and a turn-report
line on what changed (`app/src/training.ts`, `app/src/ui/Training.tsx`). Every searched battle,
every human battle position and each one's realised outcome become JSON log lines (schema 1, with
the arena embedded so any line can be searched again: `legatum-sim --retrain LOG`), kept in memory
for the session as `globalThis.legatumTrainingLog` (the latest 5,000, `app/src/training.ts`); a Training game's archive is marked `mode: training`
(`crates/wasm/src/history.rs::Metadata`). Headless: `legatum-sim --training DIR` (every Normal seat),
`combat_lab --training-compare OUT`; summarise with
`tools/sim/training-report.py`.

A new lobby starts free-for-all, every seat on its own team, solo and Host Game alike (Host Game keeps two human seats; #849). There is no preset control: teams are set with each seat's Team picker. In solo every seat after yours is an AI with no seat-type choice (remove it with ×); Host Game seats can be Human, AI or Closed (`app/src/lobby.ts::slotKinds`). Standard starts six empires (solo: you and five AI seats); Small starts four and Large eight (`app/src/lobby.ts::MAP_SIZES,newLobby`). Changing map size resets the count to that size's default while every AI seat still has a default name and Random faction. Once any AI seat has a custom name or chosen faction, an in-range count stays as chosen; an out-of-range count is adjusted without removing that customised seat (`app/src/lobby.ts::setMapSize`).

**Setup has no turn limit, barbarians or AI alliances setting (2026-11-26).** Every new game the app builds sends `turn_limit: null` (the game ends at turn 500, `data::DEFAULT_TURN_LIMIT`, most VP wins) and `barbarians: true`, and never sets `ai_alliances`: the teams chosen in the lobby are the only starting partnerships (put AI seats on one team to have them stand together). The lobby's Game settings keep map size, turn timer (host only) and AI level; Live game feedback (approved accounts only, #5307, playing solo or hosting online, never observers or guests; superseded Coach questions in #1888) and the map seed sit in a collapsed **Advanced settings** section with the Optional rules (Colonies (Beta) and New rules for peoples (Beta), both off by default) (`app/src/screens/lobby/Settings.tsx`), shown only to a viewer who can change settings (a guest in a hosted room does not see it), opened by itself when the typed seed is invalid and never closed by itself while the seed is typed; while the seed needs fixing a click on its summary cannot close it (`Settings.tsx`). The core fields stay for saves, tapes, the hosted room format and the sim (`--turn-limit`, `--barbarians`, Proxy benchmarks stay barbarian-free): a game saved with a custom last turn, barbarians off or AI alliances keeps them when loaded, and the Diplomacy note still explains old AI alliances. Tests: `app/src/screens/gameSettings.test.ts`, `app/src/screens/lobby/Advanced.test.tsx`, `app/src/screens/lobby/AiAlliances.test.tsx`.

**New rules for peoples (Beta, #5298, #5296, #5308, #5295; `RuleExperiments::peoples_test`; simulator `--rules-experiment peoples-test`).** One switch for a test of new rules for some peoples. It is off by default and not approved as the standard. Off, every game, save and tape is unchanged. Byzantium: `cities-and-production.md`, "Byzantium feeds its capital". Russia: land soldiers cost 25% of the listed price and fight at −20%, the Conscript replaces the Musketman and comes two at a time (#5308), and there is no Cossack (`factions.md`). The Celts hire their soldiers at barbarian camps (`barbarians.md`). Faction sheets, the opening screen, the first-contact screen and the Guide show the rules of the game or lobby they belong to (`app/src/factionSheets.ts::sheetPairs`).

**Industry (rules 171, #3333; reworked rules 183, #3691; `crates/core/src/industry.rs`).** New solo, AI spectator and online games always enable Industry (#3930). The simulator defaults to Industry and accepts `--no-industry` for comparisons. Recorded games retain their own `GameSetup::industry` and `RuleExperiments::industry` flags (Rules 171 also shares a list-order unit disband/upgrade validation projection across all modes; see `history.md`). When enabled: (0) the technology tree is Industry's own (rules 184, #3784; `research-and-eras.md`); (1) new maps use the same late resource fields as the comparison ruleset (see `economy-and-purchases.md`), (2) works make Steel, Munitions, Machines and Microchips, and units cost those goods instead of raw resources; raw resources pay for building the works and `FertilizerWorks`, feed the works every turn (`industry::recipe`), and 10 Oil goes into each tank and aircraft; (3) `SteamPower` adds 1 a turn to each improved Iron and Coal deposit and `Electricity` 1 to every improved deposit (twice that for Germany), and Machine Age `TechId::Steel` displays as **Indirect Fire** (`data::tech_name_in`); (4) `Mining` (Ancient) reveals Iron, Iron Working reveals Coal and Semiconductors reveals Silicon, earlier than without Industry; (5) Egypt (`EgyptNile`) may build stripped 0-Production `Workshop`, `Forge`, `MunitionsWorks`, `Factory` (and `HighlandParkFordPlant`) and does not skip `BronzeWorking` or `AssemblyLine`; (6) contestable road corridors (`roads::connected_unblocked` for resolution; fog-safe `roads::connected_unblocked_visible` for `PlayerView` and turn forecasts) let idle or project-running working `Factory` cities project local Production along unblocked roads to connected friendly cities building `Workshop`, `Forge`, or `Factory` (1-to-1, single post-combat snapshot, never Walls/Wonders, unused stays local; donor projects convert only retained non-exported Production; at-War military units on a road tile interdict and reroute or block); exposed on `PlayerView::industry`. Income, works and what everything costs: `economy-and-purchases.md`.

**Co-op AI alliances (2026-11-22, review finding; no rules bump; no longer set by the app since 2026-11-26, above).** `GameSetup::ai_alliances` (default off, omitted from setups, saves, tapes and hashes when off) starts the teams with no human seat in Alliances of two: `GameSetup::ai_alliance_pairs` puts those teams in a seeded order (`rng::seeded_order`, purpose `AI_ALLIANCES`; the same seed gives the same pairs whatever the seat order) and takes them two at a time, an odd team out staying alone, never the human team; `blank_game` signs each pair with `DiplomacyState::start_alliance` (met, a normal Alliance dated turn 1, the usual 10-turn protected window, no coalition target). From then on they are ordinary Alliances (upkeep, calls to arms, leaving or breaking them, no shared VP). `GameSetup::standard` and `all_ai` leave it off, so every pin and tape is unchanged. Until 2026-11-26 the app's **Co-op preset** turned it on and the lobby had an **AI alliances** toggle; both are gone, but `staging.rs::StagingConfig` still carries `ai_alliances` so an old room loads as it was. The view carries a public setup fact, `PlayerView.ai_alliances` (true when `ai_alliance_pairs()` is non-empty, omitted when false; `crates/core/src/view.rs`), so a loaded game can say it too: the Diplomacy Relations note reads it, and the Start button no longer says it. Tests: `crates/core/tests/ai_alliances.rs`.

## Calendar (display only, designer 2026-11-14)

The UI shows a calendar year beside the turn number (in the top bar as "1130 AD · Turn 81", the year larger and the turn smaller, or "1130 AD T81" where a tablet's bar is most crowded; also in the turn report header and the Resume and Continue buttons), never in place of it. The year is a pure function of the turn number: no game state, no save shape, no RULES_VERSION bump, and no rule reads it. The anchors (turn to year, BC negative, no year 0, linear interpolation in integer maths, one year per turn after turn 300) are in `crates/core/src/calendar.json`; `crates/core/src/calendar.rs` interpolates (`calendar_year`, `calendar_label`) and the app reads the labels exported to `app/src/rules.generated.json` (`calendarLabels`, refreshed with `UPDATE_UI_RULES=1 cargo test -p legatum-ai --test ui_rules`), so there is one implementation. Every era gets 30 turns on it (Classical starts on turn 30, Future on turn 240; `every_era_gets_thirty_turns`), the pace target in `docs/design/arc-of-history.md`. The target is a game ending between turn 250 and 300 (the last calendar anchor is turn 300, 2076 AD, and the default turn limit is 500, `data::DEFAULT_TURN_LIMIT`). The sim report's "Tech pace against the calendar" table sets the median year each tech is learned beside `calendar::tech_real_year` (Flight 1903, Armoured Warfare 1916) as a pacing gauge for the designers.

## 2. Game start

Every empire starts with a population-1 capital founded on its balanced start hex, its centre and first ring claimed, and no production selected. **Russia's starting capital starts at population 2** (rules 159, #2080; `game::starts_at_population_2`, ablation `FactionRule::RussiaStartPopulation`): `try_new_game` raises it to 2 and calls `settle_territory`, so its one grown tile is claimed exactly as growth would claim it (`grown_tiles`, `tiles_claimed`; Food box empty). Mass Conscription needs population 2 for any land military unit, so this gives Russia a Spearman, Archer or Horseman on turn 1 (and, like any population-2 city, a Settler). Cities Russia founds later start at 1. A Scout and Spearman (or a Scout and Horseman for the Mongols, rules 124 / #1204, ablation `FactionRule::MongolsStartHorseman`; or a Scout and Warak'aq (`UnitKind::Archer`) for the Inca, rules 157 / #2000, ablation `FactionRule::IncaStartWarakaq`; `game::starting_units`) stand on the first two passable neighbors in hex order; no faction, including Rome, starts with a Settler (`crates/core/src/game.rs::try_new_game`, `rules/cities.rs::found_city_at`). The capital gets the ordinary founding name, capital and original-capital flags, Palace yield, and a turn-1 `Chronicle::Founded` entry. It does not train a Settler or raise its price. Extra `rule_experiments.start_settlers` Settlers are placed around the capital. `blank_game` remains empty for tests. Mapgen balances the sites with `balance_founding_sites`. **Every Gold-using empire starts with a treasury of `data::START_GOLD` = 60 Gold** (no-Gold empires — the Inca under `data::no_gold_rules` — start with 0 Gold and `ScienceConversion::Production` instead of `Gold`; `game.rs::try_new_game`; `blank_game`, used by tests, still starts at 0; `rules.generated.json` `startGold`). It is below Swiss interest's first step (100 Gold) and far under the 5,000-Gold hoard goal.

**Turn-1 legality**: an item needs its tech prereq met (`economy.rs::production_blocker`). At turn 1 no techs are
known, so the already-founded capital can choose Scout, Spearman, Archer, Horseman or the Granary (+2 Food, 50 Production); a
**Settler needs population 2** (below). A "Workshop turn 1" opening is impossible — Workshop
needs Bronze Working.
