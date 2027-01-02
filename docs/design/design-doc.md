# Legatum — Design Doc

Started 2026-09-26. Moved here from the former Claude Doc on 2026-12-15 (issue 1907); this file and `decisions/` are the design source of truth. When sources disagree, the principles charters come first, then the newest decision in `decisions/`, then this file and the skills. The rules reference (`.claude/skills/legatum-rules/`) describes what the game does today, not what it should do. Private details (names, family, machines, spending) were removed on import.

## Vision and pillars

A historical 4X on a hex map with real peoples (no sci-fi or fantasy, decided 2026-10-10), built to feel familiar to Civ 6 players, with configurable seats and optional permanent teams, where the late game is as fun as the opening.

Every design decision is tested against these pillars:

1. **Question every requirement.** A mechanic stays only if it serves the core loop: explore → expand → build → compete. Civ VI got better with features turned off; we start with them off.
2. **Familiar to Civ 6 players.** Hex tiles, cities, yields and controls work the way a Civ 6 player expects, unless we are deliberately fixing a known Civ problem.
3. **Turns stay the same size.** What you control shifts gradually from units and cities to regions to national direction. Delegation grows like a CEO's job, never as a jarring phase change.
4. **The race is always visible.** A live public victory-point track. Nobody wins by surprise.
5. **No hidden math.** Every number has a breakdown. Every choice shows its forecast effect.
6. **Opponents play well.** Harder AI means better decisions, never resource cheats.
7. **Factions are truly different.** TI4-style asymmetry with compensating drawbacks: each faction leans hard into its own play style, and a weakness elsewhere pays for its signature strength, pushing it further into that style (TI4, StarCraft). Balance adds or deepens drawbacks and makes weak identities pay off, never sanding factions toward sameness (the Eclipse trap). The measure: the best faction wins at most 1.5x as often as the worst.
8. **Nobody waits.** All players submit orders at once, then everything resolves together, like Diplomacy.
9. **Strategic diversity, no dominant strategy.** Every viable strategy (rush, wide, defensive expand, economic, diplomatic) has a real counter, rock-paper-scissors style, so the best plan depends on your faction, the map, your neighbours and what opponents are doing, and players adapt instead of repeating one recipe. Expansion is the core loop: staying small ("tall") is deliberately not a viable strategy. The measure: in the simulations, winning strategies stay varied (winner-archetype entropy) and no archetype beats every other in the matchup matrix. AI tuning must not converge on one meta.

**Platform and seats:** Web (static web app; the desktop app wraps the same build and plays offline; see [ARCHITECTURE.md](../../ARCHITECTURE.md)). The design target is two humans on a permanent team plus 6 AI empires, played in 3–6 hours; solo (defaulting to five AI opponents on a Standard map) and other seat counts (2–8) are supported. Personal project, built so a commercial release stays possible.

## Principles charters

Maintainer-owned, enduring philosophy for each major vertical lives here. When the game contradicts a principle, fix the game.

| Charter | Read it when changing |
| --- | --- |
| [Principles of AI Empires](principles-of-ai-empires.md) | AI empire behaviour, difficulty, learning from AI play |
| [Principles of Design](principles-of-design.md) | Art, map readability, screens, forecasts, rules text |
| [Principles of Diplomacy](principles-of-diplomacy.md) | Treaties, alliances, coalitions, reputation, starting or ending wars |
| [Principles of Economy](principles-of-economy.md) | Resources, production, industry chains, trade, growth |
| [Principles of Empire Management](principles-of-empire-management.md) | Turn size, scaling decisions, automation, delegation, advice |
| [Principles of Factions](principles-of-factions.md) | A people's broken rules, drawbacks, asymmetry, balance |
| [Principles of Online Play](principles-of-online-play.md) | Joining, hosting, turn timers, pausing, leaving and returning |
| [Principles of the Map](principles-of-the-map.md) | Map generation, asymmetric resources, start placement, fog of war |
| [Principles of Victory](principles-of-victory.md) | Missions, scoring, victory conditions, pacing |
| [Principles of Warfare](principles-of-warfare.md) | One-on-one combat, unit counters, terrain, defences, occupation |

### The arc of history

[The arc of history](arc-of-history.md) is the view of history the game plays: which inventions changed the most, when they arrived, what things are made from, and the departures we chose. Read it before changing a technology, material, building, unit or date.

### What makes the next era worth playing?

Let the outputs of one era become the inputs to the next. Give players a reason to imagine what they could do with what they just built. Victory principles live in [Principles of Victory](principles-of-victory.md); see [the Russia playtest and two questions for evaluating a goal](decisions/2026-12/27-investment-and-victory.md).

### A world that feels alive

Quiet, constant movement is part of how the game should feel: surf on a beach, wind in the crops, a mine at work. It must be something that would move there anyway, never call for attention, never say something false, and never make the player wait. The surf on the 3D map is the standard. See [the rules, and what was tried and dropped](decisions/2026-12/28-small-movements.md).

## Cut list

These are out by default. A feature comes back only if playtests show the game feels hollow without it.

| Feature | Why it's cut | Status |
| --- | --- | --- |
| Religion | A parallel game bolted onto the main one | Agreed |
| Great people | Luck-driven bonuses that add bookkeeping | Agreed |
| Policy cards | Hidden-math optimization puzzle | Agreed |
| Spies / espionage | Micromanagement with little strategic payoff | Agreed |
| District placement puzzles | Spreadsheet-style adjacency optimization | Agreed |
| Amenities | A second happiness system on top of the first | Agreed |
| Loyalty | Adds city-flipping bookkeeping instead of direct conquest and occupation | Agreed |
| Shared ally planning UI | Teammates coordinate directly (with optional map pings) | Agreed |
| Worker / builder units | Moving workers to improve tiles is pure chores; cities build improvements directly | Agreed |
| Hand-routed trade units | Replaced by automatic Food sharing over connected roads and diplomatic deals | Agreed |
| Separate naval fleets | Land units embark across Coast once Sailing is researched (and across Ocean in the Colonies beta with Sailing and Banking) instead of adding a parallel naval layer | Agreed |

## Setting and factions

**Setting:** real historical peoples grounded in history across nine eras from the Ancient Age to the Future Age (decided 2026-10-10; no sci-fi or fantasy).

**Roster (13 historical peoples):** Switzerland, India, Byzantium, Germany, Celts, Mongols, Sparta, Athens, Aztecs, Egypt, Rome, Russia, and Inca. Full faction designs, histories and validation checklists live in [`.claude/skills/legatum-factions/SKILL.md`](../../.claude/skills/legatum-factions/SKILL.md) and [`.claude/skills/legatum-rules/references/factions.md`](../../.claude/skills/legatum-rules/references/factions.md).

**How factions are designed:** enduring asymmetry and balance philosophy lives in [Principles of Factions](principles-of-factions.md). Every people gets a special unit, for most peoples a special building (a unique building for every people remains a long-term goal), and a 16-mission historical tree (for most peoples including a signature great deed; see Victory).

**Balance target:** in AI-vs-AI simulations, the best faction wins at most 1.5× as often as the worst (pillar 7). Inside that band, distinctiveness beats evenness.

## Map and core loop

Enduring philosophy for map generation, starting placement, and fog of war lives in [Principles of the Map](principles-of-the-map.md). The map is a historical world on a hex grid: plains, forest, hills, mountains, desert, tundra, coast and ocean, plus rivers, natural wonders, ancient ruins and barbarian camps.

**Presentation:** the **3D map** is the default on supported desktop and tablet browsers ([2026-12-28 decision](decisions/2026-12/28-3d-is-the-default-map.md)) and in the desktop app ([2026-12-31 decision](decisions/2026-12/31-desktop-app-3d-map.md)). The **2D map** stays permanently as the game's Strategy View and fallback for browsers and computers without WebGPU, or players who prefer the plainer view ([2026-12-27 decision](decisions/2026-12/27-2d-map-stays-as-the-strategy-view.md)).

**Familiar from Civ 6:** hex tiles, cities that claim nearby tiles and push their borders out, tile yields, a tech tree, fog of war. **Deliberately different:** no builder units, no district puzzles, and cities visibly grow on their own across eras.

The core loop, which every mechanic must serve:

1. **Explore:** scouts and land military units reveal terrain, ancient ruins, natural wonders and barbarian camps.
2. **Expand:** settlers found cities. Cities claim tiles as they grow.
3. **Build:** cities grow and construct buildings, tile improvements and wonders. Growth shows on the map as empires develop across eras.
4. **Compete:** finish missions, fight wars, make deals, score victory points.

**Yields (4):** Food, Production, Gold and Science (borders expand through population and tile purchases, and diplomacy uses Gold and treaties). Strategic deposits (Iron, Niter, Coal, Oil, Silicon) and Industry manufacturing chains (Steel, Munitions, Machines, Microchips) gate military and industrial power.

**Map sizes and pace:** Small (40 × 26, 2–4 empires, default 4), Standard (48 × 32, 5–8 empires, default 6), and Large (60 × 40, 8 empires). Games play until victory with a 500-turn fallback limit (`DEFAULT_TURN_LIMIT`). There are no Quick or Marathon speeds.

## Core tradeoffs

Every system exists to force one of these choices. A mechanic that doesn't sharpen a tradeoff gets cut.

| Tradeoff | The pull | The cost |
| --- | --- | --- |
| War vs peace | Land, cities, strategic leverage | Lost trade, broken promises, army upkeep, war weariness, occupied cities that yield nothing and lock a garrison, coalitions against the leader; with sticky alliances, *when* to break is itself the decision |
| Where production goes | Growth, economy, science, military or wonders | Every turn, each city picks one |
| Now vs later | Buy now, research the quick payoff, pursue a mission early | Saving compounds; deeper techs open better options; leading early makes you a target |
| Security vs greed | Garrisons and walls keep what you have | Every defender is growth not built; simultaneous turns force guessing |
| Cooperation vs competition | Teammates specialize; allies trade | Allies outside your team are still rivals for victory |

Factions tilt these tradeoffs (for example, Switzerland and Byzantium make Gold and peace pay differently, while Sparta, the Mongols and Rome tilt heavily toward early war), so the same choices look different from each seat. Every choice shows its cost through forecasts and breakdowns.

**Tech tree:** see [`.claude/skills/legatum-rules/references/research-and-eras.md`](../../.claude/skills/legatum-rules/references/research-and-eras.md) for the live nine-era tree and [Principles of Economy](principles-of-economy.md) for the enduring economic philosophy.

## Simultaneous turns

Every player, human or AI, plans at the same time. When everyone locks in (or the host's optional planning timer expires), the turn resolves all at once, like Diplomacy. Nobody waits for anyone else's turn.

**Resolution order (`crates/core/src/rules/mod.rs::resolve_turn`):**

1. Due coalition pacts launch and surprise declarations of war at plain Peace take effect.
2. Barbarian planning, unit orders, city orders (including mission starts and moves), and one-time empire actions.
3. Ranged attacks, including aircraft strikes and city-strike bombardment.
4. Movement rounds with melee combat (looping until nobody advances; moving onto a hostile unit or city is the attack, and meeting engagements resolve simultaneously), followed by barbarian camp clearing.
5. Pillaging and city founding.
6. Elimination (an empire with no cities is eliminated and its remaining army turns barbarian rebel), disbanded units leaving, Gold gifts, resting heal and fortification, and Heal-order wake-ups.
7. City production, growth, Gold income and upkeep, research, borders and roads.
8. The diplomacy boundary (treaties, calls to arms and Peace), city settlements, stockpiles (deposits pay in, works make goods), scoring and victory checks, coalition pact upkeep, and turn advance.

Full order vocabulary and phase details live in [`.claude/skills/legatum-rules/references/turn-and-orders.md`](../../.claude/skills/legatum-rules/references/turn-and-orders.md).

**Resolution playback and reports:** after each turn, movement, fight playback, map effects and a structured turn report show what happened, in order, and why. Results should never feel arbitrary.

**Setup options:** an optional multiplayer planning timer, pause/resume in online games, and permanent teams (teammates share vision, cannot declare war on each other, and share a victory).

## Delegation curve

Enduring philosophy for scaling decisions, automation, and advice lives in [Principles of Empire Management](principles-of-empire-management.md). The late game should feel like a growing company's CEO handing off routine work one piece at a time, so the job scales without turning into a jarring phase change.

- **Auto-explore (`Automation::Explore`):** Scouts and land military units can explore automatically, routing around visible or remembered armies and barbarian camps and resting to heal when hurt.
- **Provinces:** in every game you run your first five cities and governors develop the rest, in provinces of up to five cities (`crates/core/src/provinces.rs`, `governor.rs`). Governors build economic improvements, buildings, and base Walls on border cities (within 4 tiles of a non-allied empire's known land), taking a Production booster first when it finishes the target no later; they never train units, upgrade or reinforce finished Walls, build wonders, or spend Gold, and you can order anything in their cities. Once you have a province you may give those five to provinces too, and take cities back ([02-first-five-join-once-a-province-exists.md](decisions/2027-01/02-first-five-join-once-a-province-exists.md)). Decisions: [29-provinces-after-five-cities.md](decisions/2026-12/29-provinces-after-five-cities.md), [31-provinces-standard.md](decisions/2026-12/31-provinces-standard.md), [02-provinces-build-walls.md](decisions/2027-01/02-provinces-build-walls.md).
- **Player Campaigns removed (2026-12-28):** the previous player-campaign iteration was removed because it did not work in play ([decision](decisions/2026-12/28-player-campaigns-removed.md)), though military delegation remains open in principle under [Principles of Empire Management](principles-of-empire-management.md) ([decision](decisions/2026-12/29-principles-of-empire-management.md)). A second attempt, Campaigns (Beta), was [removed on 2027-01-01](decisions/2027-01/01-campaigns-removed.md). A similar idea will probably return later inside the Empire view.

**Success measure:** in playtests, the number of actions a human takes per turn at turn 150 is at most 1.5× the number at turn 20.

## War

Enduring combat and campaign philosophy lives in [Principles of Warfare](principles-of-warfare.md). War is fought directly on the hex map under simultaneous turns, where positioning, terrain, unit counters, occupation, and diplomacy decide campaigns (the previous Player Campaigns iteration was removed on 2026-12-28; see [decision](decisions/2026-12/28-player-campaigns-removed.md) and [Principles of Empire Management](principles-of-empire-management.md)).

- **Terrain and fortifications matter:** Hills, Forest, Rivers, Mountains, Walls and Siege equipment shape choke points and assaults.
- **Combined arms across eras:** melee, ranged, mounted, Siege, and late-game air power (Fighters, Bombers and Air Defence) counter one another.
- **Strategic stockpiles:** resources pile up each turn and are spent once, on units and buildings ([decision](decisions/2026-12/31-resources-cost-once.md)). Industry works (Steel, Munitions, Machines, Microchips) and contestable resource tiles tie military capacity to territory and roads.
- **Battle forecasts before committing:** exact damage, losses and city capture outcomes are computed by the core engine before you submit orders (see Legibility).
- **Diplomacy and coalitions:** armies occupy cities and a Peace decides who keeps them, war weariness makes long Wars costlier until Peace, and neighbours unite against a conqueror ([Principles of Diplomacy](principles-of-diplomacy.md)).

## Victory and anti-snowball

A team wins immediately by being the **last team standing** or the **sole team still holding an original capital of its own** (every rival's original capital has fallen), or by reaching its **victory-point target** (10 VP for each member) and holding it for ten turns (`crates/core/src/scoring.rs`). If nobody wins before the turn limit (500 turns by default), the highest VP wins. None of these ways is open to a team that has never fought a rival (`decisions/2026-12/30-every-win-needs-a-fight.md`). Points count live on a public track, so everyone always knows the race.

| Point source | How it works |
| --- | --- |
| Missions | Every people has a tree of 16, drawn from its own history: two for each Age from the Classical to the Future, 1 VP each. Finishing either one opens the next Age's pair, and an Age later it opens to everyone. At least 7 of the 16 need a fight with a rival empire, so nobody can win in peace, and missions to take a city name real ones on this map (#4022). Missions up to the Renaissance are kept for good. From the Industrial Age on they score only while their city is held, so rivals always have somewhere to march |
| Captured capitals | 1 VP for each rival original capital a Peace gave you, while it is yours |

Missions have been the standard way to score since 2026-12-28 ([decision](decisions/2026-12/28-missions-are-the-standard-game.md)). They replaced contested titles, Age cards, standalone faction goals and VP for world wonders. How trees are written: [missions/README.md](missions/README.md).

Enduring scoring philosophy lives in [Principles of Victory](principles-of-victory.md).

**Anti-snowball mechanics:**

- **Alliances and coalitions.** Rivals unite against a runaway ([Principles of Diplomacy](principles-of-diplomacy.md), [decision](decisions/2026-12/16-alliances-balance-of-power.md)).
- **Tech diffusion.** A technology is cheaper when empires joined to you by an open trade road already know it.

**No surprise endings.** The race is public and winning claims stand on the map where rivals can march on them ([Principles of Victory](principles-of-victory.md)).

**Setup options:** map size, permanent teams, AI level, one optional rule beta (Colonies).

A 40-turn mode, Blitz, was removed for now ([2026-12-29 decision](decisions/2026-12/29-remove-blitz.md)).

## AI plan

Enduring philosophy for computer-controlled empires lives in [Principles of AI Empires](principles-of-ai-empires.md). The AI operates strictly on each seat's fogged `PlayerView` with no bonuses at any level. Full AI architecture lives in [ARCHITECTURE.md](../../ARCHITECTURE.md#ai-layers):

- **Deterministic scripted brains (`crates/ai`):** every level plays the same AI. Easy and Very Easy empires are handicapped instead: less Production, Gold and Science and weaker units (`crates/core/src/handicap.rs`, [decision](decisions/2026-12/30-easier-ai-handicaps.md)). Barbarian units are weaker too ([decision](decisions/2026-12/31-easier-levels-weaken-barbarians.md)).
- **Seeded tactical search:** human-facing AI seats wrap the scripted brain in `SearchBrain` (`SearchConfig::live_normal()`), keeping every game deterministically replayable.
- **Simulation tuning and benchmarks:** `legatum-sim` runs thousands of headless AI-vs-AI games to measure faction balance, strategy diversity and regressions against human-proxy and benchmark suites.
- **Offline RL research:** `crates/rl` exposes a fog-isolated C ABI environment for self-play research separate from the shipping brains.

## Legibility

Enduring visual, readability, forecast, and UI philosophy lives in [Principles of Design](principles-of-design.md). How the game is presented outside itself is in the [brand guide](brand-guide.md). A new player should never make an obviously bad decision because the game hid the consequences. The fix for Civ VI's plugin problem is built in.

- **Every number breaks down on hover.** "+11 Science = 2 Capital + 2 Citizens + 3 Library + 4 University."
- **Every choice shows its forecast,** computed by running the real simulation, not by a hand-written estimate.
- **Battle forecasts** before you commit an attack: exact damage, losses and city capture outcomes.
- **An optional advisor** flags clearly bad moves and teaches optional controls in one line without issuing orders.
- **Turn reports** explain what happened and why (see Simultaneous turns).

## Technical architecture

The heart of the game is a deterministic Rust simulation core (`crates/core`, integer math only, no I/O): game state + everyone's orders + a random seed produce the next state identically on every platform. Everything else is a thin host around it; see [ARCHITECTURE.md](../../ARCHITECTURE.md) for the full crate graph and data flow.

| Component | Built with | What it does |
| --- | --- | --- |
| Simulation core (`crates/core`) | Rust, integer math only | All game rules, views, forecasts and scoring. Deterministic across native and WASM |
| Web app & desktop wrapper (`app/`, `desktop/`, `crates/wasm`, `crates/map-web`, `crates/render`) | TypeScript/React UI, WebGPU 3D map (default on desktop/tablet), permanent 2D Strategy View canvas, WASM engine | Runs in the browser as a static web app; the Electron desktop app packs the same build for offline play |
| Headless runner & analysis (`crates/sim`, `crates/archive`, `crates/analysis`) | Rust CLI and libraries | Runs parallel AI-vs-AI simulations, determinism pin checks, recordings and diagnostics |
| Offline RL environment (`crates/rl`) | Rust (`rlib` + `cdylib` C ABI) | Fog-isolated tensor environment for self-play research |
| Online multiplayer (`crates/wasm/src/host`, `infra/relay`) | Browser-hosted authoritative `Session` over Cloudflare Worker WebSocket relay | Players send orders to the host's tab and receive per-seat fogged views; the relay parses no game state |

**Determinism test:** the same seed and orders must produce an identical state fingerprint on every platform, verified automatically across native and WASM tapes on every change.

## Open design tracks

Live design decisions are recorded under `decisions/`, and active experimental work (such as the opt-in Colonies beta, faction balance toward the 1.5× target, and mission-tree polish) is tracked on GitHub issues rather than a static checklist here.

## Economy, resources and eras

Enduring economic philosophy lives in [Principles of Economy](principles-of-economy.md). Live resource, stockpile, manufacturing, and technology rules live in [`.claude/skills/legatum-rules/references/economy-and-purchases.md`](../../.claude/skills/legatum-rules/references/economy-and-purchases.md) and [`.claude/skills/legatum-rules/references/research-and-eras.md`](../../.claude/skills/legatum-rules/references/research-and-eras.md).
