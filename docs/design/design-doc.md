# Legatum — Design Doc

Started 2026-09-26. Moved here from the former Claude Doc on 2026-12-15 (issue 1907); this file and `decisions/` are now the design source of truth. Some body sections predate later decisions (for example the Mac-first platform line and the Resources and eras section): where they conflict, the newer decision in `decisions/` and the `legatum-*` skills win. Private details (names, family, machines, spending) were removed on import.

## Vision and pillars

A historical 4X on a hex map with real peoples (no sci-fi or fantasy, decided 2026-10-10), built to feel familiar to Civ 6 players, for two humans on a permanent team plus 6 AI empires, played in one long sitting (3–6 hours), where the late game is as fun as the opening.

Every design decision is tested against these pillars:

1. **Question every requirement.** A mechanic stays only if it serves the core loop: explore → expand → build → compete. Civ VI got better with features turned off; we start with them off.
2. **Familiar to Civ 6 players.** Hex tiles, cities, yields and controls work the way a Civ 6 player expects, unless we are deliberately fixing a known Civ problem.
3. **Turns stay the same size.** What you control shifts gradually from units and cities to regions to national direction. Delegation grows like a CEO's job, never as a jarring phase change.
4. **The race is always visible.** A live public victory-point track. Nobody wins by surprise.
5. **No hidden math.** Every number has a breakdown. Every choice shows its forecast effect.
6. **Opponents play well.** Harder AI means better decisions, never resource cheats.
7. **Factions are truly different.** TI4-style asymmetry with compensating drawbacks: each faction leans hard into its own play style, and a weakness elsewhere pays for its signature strength, pushing it further into that style (TI4, StarCraft). Balance adds or deepens drawbacks and makes weak identities pay off, never sanding factions toward sameness (the Eclipse trap). The measure: the best faction wins at most 1.5x as often as the worst.
8. **Nobody waits.** All players submit orders at once, then everything resolves together, like Diplomacy.
9. **Strategic diversity, no dominant strategy.** Every strategy (rush, wide, tall, turtle, economic, diplomatic) has a real counter, rock-paper-scissors style, so the best plan depends on your faction, the map, your neighbours and what opponents are doing, and players adapt instead of repeating one recipe. The measure: in the simulations, winning strategies stay varied (winner-archetype entropy) and no archetype beats every other in the matchup matrix. AI tuning must not converge on one meta.

Target: 8 empires per game (2 humans + 6 AIs), Mac first, Windows and Linux from the same build (since superseded: the game is a web app). Personal project, built so a commercial release stays possible.

### What makes the next era worth playing?

Let the outputs of one era become the inputs to the next. Give players a reason to imagine what they could do with what they just built. Victory should feel like the culmination of that work. A good ambition is worth pursuing in its own right and inconvenient enough to change the player’s plan. See [the Russia playtest and two questions for evaluating a goal](decisions/2026-12/27-investment-and-victory.md).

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
| Loyalty | Overlaps with internal pressure (see Victory) | Agreed |
| Shared ally planning UI | Teammates sit side by side | Agreed |
| Worker / builder units | Moving workers to improve tiles is pure chores | Proposed |
| Hand-routed trade units | Replaced by automatic trade between connected systems | Proposed |
| Hand-moving every late-game warship | Replaced by fleets on fronts (see War) | Proposed |

## Setting and factions

We write our own setting, which keeps a commercial release open. Warhammer 40k and non-commercial Creative Commons settings (Eclipse Phase, etc.) are excluded.

**Premise:** Legatum is a colony world of the Astrarchy, an interstellar empire that has just collapsed. The relays to the stars went dark and no one is coming back. The factions left behind race to become the Astrarchy's rightful heir on the world it left them. Ruins of its technology dot the map, which gives exploration its hook.

**Who the factions are:** mostly human lineages that diverged over centuries of isolation, plus one or two truly alien peoples. Like Dune or Sid Meier's Alpha Centauri, they are recognizable but play completely differently. Their strangeness comes from technology, not magic: neural linking, machine uploads, gene sculpting.

**How factions are designed:** mechanics first, then lore that makes them feel inevitable. Each faction gets:

- One rule it bends that nobody else can
- One unique ship or structure
- One mission tree from its own history (see Victory)
- One real weakness

**Faction count:** 3 for the prototype, to prove asymmetry works. 8 for the full game, one per seat. Until then, AIs may share factions.

**Balance target:** in AI-vs-AI simulation tournaments, no faction wins more than about 20% or less than about 6% of its seats (fair is 12.5%). Inside that band, distinctiveness beats evenness.

**Draft prototype factions** (placeholders to test the idea):

| Faction | Rule it bends | Victory goal | Weakness |
| --- | --- | --- | --- |
| The Tollkeepers (merchant guild) | Own the Astrarchy's old transit network and earn income when anyone uses it | Size of trade network | Weak armies; relies on buying protection |
| The Choir (hive mind) | No unrest from empire size | Cities linked into the Signal | Cities beyond relay-tower range go dormant |
| The Remnant (the Astrarchy's garrison descendants) | Can reactivate ancient ruins for tech jumps | Reclaim the Astrarchy's old capitals | Few starting cities; everyone's natural target |

## Map and core loop

The map is one alien planet on a hex grid, as in Civ 6: plains, forest, hills, mountains, desert, tundra, coast and ocean, plus rivers and Astrarchy ruins. Art is strategy-map style: flat hexes, simple icons, no 3D.

**Familiar from Civ 6:** hex tiles, cities that claim nearby tiles and push their borders out, tile yields, a tech tree, fog of war. **Deliberately different:** no builder units, no district puzzles, and cities visibly grow on their own.

The core loop, which every mechanic must serve:

1. **Explore:** scouts reveal land, ruins and anomalies. This is the part of Civ and Stellaris that already feels great, so we protect it.
2. **Expand:** settlers found cities. Cities claim tiles as they grow.
3. **Build:** cities grow and get buildings. Growth shows on the map, so empires visibly develop (the SimCity feeling).
4. **Compete:** finish missions, fight wars, make deals, score victory points.

**Proposed yields (5), kept close to Civ 6:** Food, Production, Gold and Science as in Civ, plus Influence, which replaces both Culture and Faith and pays for borders and diplomacy. Each must earn its place in playtests.

**Proposed scale:** 48 × 32 hexes on one connected continent for 8 empires, with game speeds that set the average pace, from Quick (about 150 turns) to Marathon (about 900); Standard averages about 300 turns, like Civ 6. There is no turn limit unless the host sets one (tuned by simulation). With simultaneous turns, Quick fits a 3–6 hour session; Standard is a longer campaign. The victory-point target sets the actual length.

## Core tradeoffs

Every system exists to force one of these choices. A mechanic that doesn't sharpen a tradeoff gets cut.

| Tradeoff | The pull | The cost |
| --- | --- | --- |
| War vs peace | Land, cities, Strongest Army | Lost trade, broken trust, upkeep, 3 turns of resistance, coalitions against the leader; with sticky alliances, *when* to break is itself the decision |
| Where production goes | Growth, economy, science, military or wonders | Every turn, each city picks one |
| Wide vs tall | More cities, land and titles | Rising settler costs, upkeep, distance penalties, harder to defend |
| Now vs later | Buy now, research the quick payoff, rush the megaproject | Saving compounds; long techs open better options; rushing invites sabotage |
| Which race to run | Titles pull in opposite directions | You can't hold them all; choose 2–3, pivot as rivals move |
| Security vs greed | Garrisons and walls keep what you have | Every defender is growth not built; simultaneous turns force guessing |
| Cooperation vs competition | Teammates specialize; allies trade | Allies are still rivals for victory |

Factions tilt these tradeoffs (Tollkeepers make peace pay more, Oathbound make war cheaper), so the same choices look different from each seat. Every choice shows its cost through forecasts and breakdowns.

**Tech tree:** the current 9-tech stub becomes a branching tree of about 30–40 techs designed around these tradeoffs, with a few big, mutually exclusive choices per era in place of Civ's policy cards.

## Simultaneous turns

Every player, human or AI, plans at the same time. When everyone locks in, the turn resolves all at once, like Diplomacy. Nobody waits for anyone else's turn.

**Resolution order (fixed, so results are predictable):**

1. Movement
2. Combat
3. Colonization and claims
4. Production and growth
5. Research
6. Victory-point scoring

**Collision rules**, based on Diplomacy:

- Enemy fleets entering the same hex fight there.
- Two enemy fleets trying to swap hexes meet in the middle and fight.
- Two players colonizing the same system on the same turn: the stronger claim (Influence spent) wins, and the loser gets a refund.

**Resolution replay:** after each turn, a short replay and a written report show what happened, in order, and why. Results should never feel arbitrary.

**Setup options:** an optional turn timer. Permanent teams: allies share vision, can't declare war on each other, and share a victory.

## Delegation curve

The late game should feel like a growing company's CEO handing off work, one piece at a time, so the job changes without ever feeling like a new job.

- **Autopilot everywhere, from turn 1, off by default.** Every planet, region and fleet can be delegated with a focus: growth, industry, science or defense.
- **The game suggests delegation as things pile up.** For example: "You have 6 mining colonies. Hand them to a governor with an industry focus?" New and minor items get suggested first.
- **Governors explain themselves.** "Built a shipyard at Vesta because your fleet is below the region's threat level." You can override anything.
- **An inbox, not chores.** Governors escalate only decisions above a threshold you set: war, big spending, choices between focuses.
- **One brain.** Governors use the same AI as opponents, so better opponent AI also means better automation.

**Success measure:** in playtests, the number of actions a human takes per turn at turn 150 is at most 1.5× the number at turn 20.

## War

War is about strategy, not moving pieces around. The model combines Stellaris (army composition decides fights) with Hearts of Iron (fronts and objectives), which works well on land because terrain creates real front lines.

- **Army templates:** you design army compositions (which unit types, in what mix) and build to them. Quality comes from tech, experience and the general.
- **Fronts and objectives:** assign armies to a front or target city with a posture: hold, advance or all-out assault. The army plans its own moves.
- **Auto-resolved battles:** composition vs composition, adjusted for terrain (rivers, mountains, forests, fortifications), supply, general and tech. Every battle gets a report explaining why it went the way it did.
- **Supply is the strategy layer:** armies far from friendly territory lose strength each turn. Mountain passes, river crossings and encirclement actually matter.
- **Battle forecast before committing:** win chance and expected losses (see Legibility).

In the early game you still move scouts and individual units by hand, just like Civ 6, which is part of the exploration fun. Fronts take over as armies multiply, following the delegation curve.

**Open:** how much direct control to keep in the late game. We'll learn that in playtests.

## Victory and anti-snowball

A team wins by reaching its victory-point target (10 VP for each member) and holding it for ten turns. Points count live on a public track, so everyone always knows the race.

| Point source | How it works |
| --- | --- |
| Missions | Every people has a tree of 16, drawn from its own history: two for each Age from the Classical to the Future, 1 VP each. Finishing either one opens the next Age's pair. Missions up to the Renaissance are kept for good. From the Industrial Age on they score only while their city is held, so rivals always have somewhere to march |
| Captured capitals | 1 VP for each rival original capital while it is held |

Missions have been the standard way to score since 2026-12-28 ([decision](decisions/2026-12/28-missions-are-the-standard-game.md)). They replaced contested titles, Age cards, faction goals and VP for world wonders. How trees are written: [missions/README.md](missions/README.md).

Points should never feel contrived: each one grows out of a people's own history and is inconvenient enough to change the player's plan.

**Anti-snowball mechanics:**

- **Internal pressure grows with size.** Large empires face unrest, factions and possible secession. This also gives the late game real problems to solve instead of chores.
- **Coalitions.** AI empires gang up on whoever leads the track.
- **Tech diffusion.** Research is cheaper for tech your neighbors already have.

**No surprise endings.** Megaprojects that give milestone points announce themselves to everyone when started, take several turns and can be sabotaged.

**Setup options:** map size, permanent teams, AI level and Blitz (a 40-turn game decided on score).

## AI plan

The AI is split into two parts: code that lists every legal option and forecasts each one, and a swappable brain that picks. We start simple and escalate only when simulations show we need to.

**The rules layer (always code):** generates legal orders and computes facts for each, such as a battle's win chance, the yield change or the threat nearby. It is the same forecasting that humans see in the interface.

**Brains, in order of escalation:**

1. **Scripted rules with knobs.** How much to value economy vs military, how cautious to be, when a war is winnable. Fast to build and easy to debug.
2. **Knobs tuned by simulation.** Thousands of AI-vs-AI games automatically search for the knob settings that win most often.
3. **A learned model, only if step 2 stalls or proves exploitable.** Either Laya (open, runs locally on a Mac, can be fine-tuned on our game) or a small custom network trained on self-play. Whichever wins in tournaments ships.

**Hunting exploits:** adversarial AIs whose only goal is finding cheap tricks against the main AI. When they find one, we fix it before a player does.

**Difficulty:** each brain gets a chess-style Elo rating from tournaments. Easier levels make noisier decisions and look ahead less. No level gets hidden resource bonuses.

**Diplomacy personality** (explaining grievances, negotiating in words) could use a language model later. It is not needed for the first versions.

## Legibility

A new player should never make an obviously bad decision because the game hid the consequences. The fix for Civ VI's plugin problem is built in.

- **Every number breaks down on hover.** "+14 Science = 8 base + 4 lab + 2 from the Choir trade deal."
- **Every choice shows its forecast,** both now and several turns out, computed by running the real simulation, not by a hand-written estimate.
- **Battle forecasts** before you commit a fleet: win chance and expected losses.
- **An optional advisor** flags clearly bad moves and says why, in one line.
- **Turn reports** explain what happened and why (see Simultaneous turns).

## Technical architecture

The heart of the game is a Rust simulation core: game state + everyone's orders + a random seed produce the next state, identically on every machine. It has no graphics code. Everything else is built around it.

| Component | Built with | What it does |
| --- | --- | --- |
| Simulation core | Rust, integer math only | All game rules. Deterministic, so every machine computes the same turn |
| Web app | TypeScript UI, 2D hex renderer, the engine as WASM | Screens, tooltips and the strategy map, in the browser. The iPhone app (Capacitor) and the desktop app for Windows, macOS and Linux (Electron, for Steam and other stores) wrap the same build today and play offline; the iPhone app also runs the engine as native code, and apps may hold more native code where a platform needs it (2026-12-20) |
| Headless simulation runner | Rust command-line tool | Runs thousands of AI-vs-AI games in parallel across all CPU cores and logs results |
| Training bridge | Python bindings (PyO3) | Lets Python training code (PyTorch, Laya) drive the game directly, if we reach AI step 3 |
| Multiplayer | Lockstep order exchange | Only orders cross the network. One machine hosts on the LAN; later a small relay server for internet play, with no redesign |

**Determinism test:** the same seed and orders must produce an identical state fingerprint on every platform. It runs automatically on every change, because a mismatch would break multiplayer.

## Open questions



- [ ] Final title (working title: Legatum)
- [ ] Final yield set (5 proposed)
- [x] Map size and turn count (Civ 6 Standard and about 200 turns proposed)
- [ ] Navies and oceans: how much do they matter?
- [ ] Points per title, and whether all titles are worth the same
- [ ] How much direct war control remains in the late game

## Resources and eras

After the relays went dark, the Astrarchy machines on Legatum stopped working. The colonists rebuild human industry in fast-forward from what the planet gives them, and each era is named for its defining material. The last era is when an industrial society can make sense of Astrarchy technology again. Ruins are shortcuts: exploring one grants a Eureka.

| Era | Signature material | Typical first entry (Quick; Standard ×2) | What the era is about |
| --- | --- | --- | --- |
| 1 Age of Muscle | Horses (Iron revealed late) | Turn 1 | Farming, herding, stone and bronze, first riders |
| 2 Iron Age | Iron | Turns 25–35 | Troopers, administration, trade law |
| 3 Steam Age | Coal, Relay Cores | Turns 55–70 | Factories, artillery, restarting Astrarchy power |
| 4 Oil Age | Oil | Turns 85–100 | Tanks, assembly lines, federated markets |
| 5 Age of Inheritance | Aluminum, Relay Cores | Turns 115–130 | Computation, powered armor, Legacy Integration |

**Resources (16).**

- **Bonus, visible from the start:** Wheat, Cattle, Fish, Deer, Stone and Copper. The three root techs each add +1 to two of them, doing the builder's job by research.
- **Luxury, visible from the start:** Wine, Silk, Spices and Crystals. Each distinct luxury gives +1 Influence in up to 4 cities; duplicates are for trade.
- **Strategic, hidden until their tech reveals them:** Horses, Iron, Coal, Oil, Aluminum and Relay Cores.

**Exploitation is automatic.** A resource is in use once it is inside your borders and you know its revealing tech. Its tile yield applies when the tile is worked. The map draws the mine, pasture or derrick, and the turn report announces it.

**Strategic model (Gathering Storm).**

- Each source adds +2 per turn to a stockpile capped at 30.
- Key units cost some up front (e.g. Trooper 10 Iron, Siege Engine 10 Coal), and Oil units burn 1 Oil per turn.
- Costs and caps scale with speed; income doesn't.
- Every start is guaranteed a Horses and an Iron 3–5 hexes out.
- Coal, Oil and Aluminum are scarce and sit in the borderlands between rivals. Relay Cores sit in the map centre.

**Counters (pillar 10):** claim a deposit first, blockade it with a unit on the tile, capture the owning city, or use substitutes.

**Tech tree:** 38 techs (the current 32 plus Animal Husbandry, Mining, Horseback Riding, Refining, Combustion and Electronics).

- 4 roots; the longest chain is 8.
- Costs rise about 1.6× per era.
- Civ 6 Eurekas are worth 40% of a tech and are mostly tied to resources.
- The top bar shows your era.

**Delivery**, each increment a playtest build:

1. Iron on the map: 6 resources, Iron and Coal gating Troopers and Siege Engines, stockpiles, icons, a resources lens.
2. The tree tells the story: eras, chained prerequisites, Eurekas.
3. Competition over resources: the full set, luxuries, Riders and Tanks, blockades, resource diplomacy.
4. AI that fights over resources, then balance.

The full proposal, with Civ research and sources, was kept in private notes.
