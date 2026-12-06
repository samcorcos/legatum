---
name: legatum-design
description: This skill should be used whenever proposing or evaluating Legatum game design (factions, openings, rules, victory, balance, AI strategy) or responding to the user's design ideas. It records the user's design philosophy, what was decided, and which ideas were rejected and why, so settled questions are not reopened.
---

# Legatum design: how we think

For anything about factions, also load `legatum-factions` (the faction method, current designs and lessons).

The source of truth for decisions is the design doc's decisions log (see CLAUDE.md). This skill holds the *reasoning style* and the rejected ideas. Load `legatum-rules` too: every idea must work in this game's actual rules.

Current principles and decisions, one line each with date and who. The user's full words, superseded decisions and the dated decision log are in `references/` (index at the bottom). Search them before proposing anything that sounds familiar.

## Principles the user holds

- **Factions are TI4, not Eclipse or Civ:** each breaks one core rule and pays for it with a constraint that follows from its story; no arbitrary number tweaks (user, 2026-10). Full method in `legatum-factions`.
- **Every mechanic must matter in this game** and serve explore, expand, build, compete; if a rule needs explaining, simplify it (user, 2026-10-17). Every rule fits one plain sentence.
- **Bonuses scale across eras:** percentages or existing progression, never flat numbers that fade.
- **Expansion is the core loop;** staying small is not a strategy (user, 2026-10-01).
- **Civ 6 familiarity is the default** (city strike only with Walls, Palace +2 Production, +1 sight on hills, own land plus one ring always visible) unless we deliberately fix a Civ problem (pillar 2; user, 2026-10-17).
- **Every tech a faction researches gives it something** (user, 2026-11-22). Researching is never a trade-off against yourself (user, 2026-11-01).
- **Rock-paper-scissors:** rush beats greedy expansion, Walls and archers beat rush, greedy expansion out-scales turtles. Early rushes may be final; the counter is scouting, then Walls and archers (user, 2026-10-17).
- **Walls are strong but beatable** and cost 100 Production (user, 2026-10-07, 2026-11-06). Bombers are meant to be very strong; Fighters and air superiority are the counter; never nerf Bombers or move Flight as a pacing fix (user, 2026-11-10, 2026-11-13).
- **Walls may be upgraded through the owner's era number** (Sam, 2026-11-22): each new level costs Production or Gold and adds era-scaled city strength; Siege covers only the levels its tier reaches. This is the explicit Walls exception to the general preference against arbitrary caps.
- **The unit triangle ends at the Modern era** (user, 2026-10-20). One unit per class per era with small jumps (user, 2026-10-10); the strength curve uses a flat 20% step in every era (maintainer, 2026-12-04, #819), superseding the 2026-10-18/19 decision to grow the jumps in later eras.
- **Each era is defined by its resource,** revealed by a tech of the era it is used in; deposits are deliberately not placed fairly; resources are a reason for war (user, 2026-10-22, 2026-11-07).
- **Conquest is the fastest economy and winning is zero-sum** (user, 2026-10-07/08). A leader may run away if the others can respond; rubber bands keep it close (pillar 11).
- **No exceptions for edge cases** (user, 2026-10-20); a faction exception the player cannot see is a bug.
- **No arbitrary caps, no tech boosts, no hard era cutovers** (user, 2026-10-17, 2026-10-09).
- **Every VP is a trade-off, and an Age card is a price that leaves the payer exposed** (2026-10-20; restated 2026-12-05, superseding the 2026-11-13 "never bought with Gold or Production alone" rule). The test for a card is the engine-builder choice: invest in the engine, or run it for points. A card must never be met by accident (holding totals, ordinary fighting), must be paid by an explicit order, and must cost enough to put the payer in a compromising position: not certain defeat, but real risk of being conquered if too many are paid. Scale costs with the Age. A production-only monument card is rejected: a world wonder already is that card.
- **Game length:** the target is about 250 turns, with a calendar year beside the turn reaching about 2026 at turn 250; a win near turn 120 is a pacing failure; before adding a VP source show what it does to the end turn (user, 2026-11-11, 2026-11-14).
- **Mid-late game must not be boring;** research is its core (user, 2026-10-09).

## AI principles

- Favorable geography and rivals occupied elsewhere can legitimately allow a quiet economic victory (maintainer, 2026-11-28). Diagnose concrete missed information or opportunities before changing AI aggression; a stronger rival need not always attack.
- Assess long-term economic danger, observed aggression, and an army's ability to strike now separately. Consider ways to slow an emerging economic leader when the acting empire can afford them and benefit (maintainer, 2026-11-29, [#599](https://github.com/samcorcos/legatum/issues/599)).
- Distrust based on early aggressive wars and conquest is desirable and serves as the foundation of a reputation system; fix bookkeeping bugs (such as alliance war joins manufacturing phantom declarations) without erasing justified distrust or assuming every peace offer should be accepted (maintainer, 2026-11-29, [#592](https://github.com/samcorcos/legatum/issues/592)).
- AI gets harder by deciding better, never by cheating (pillar 6); public treasuries are public to everyone (user, 2026-11-13).
- AI behaviour emerges from value scoring and search, not hard-coded rules the search cannot reach (user, 2026-10-22). AI strategy is search, not imitation (user, 2026-10-06).
- Fix weak AI play in the AI, not by bending rules (user, 2026-10-07; again for Rome, 2026-11-21).
- Information has strategic value: the AI is paranoid and values map visibility (user, 2026-10-24).
- Coalitions must be real (commit, strike together); stop-the-leader is instinct (user, 2026-10-17, 2026-10-24). Each AI's wariness stays hidden, but since 2026-12-05 the coalition itself is a visible pact (#891, rules 97), reversing the 2026-11-08 "no visible meter" call: members are listed, AIs join by a seeded draw on wariness (no line to game), and every member declares War together once their army points near the leader match its own, it starts a hold, or it attacks a member. Separate Peace is allowed; the pact ends when the lead does. It answers the first-mover problem: attacking a runaway alone is suicide, together it is viable.
- The race panel offers **Join the coalition** against a rival that leads the next team by 3 VP or is near winning (2026-12-04): a War declaration plus Alliance offers when others already fight it, and otherwise a pledge to the coalition pact. Players rarely ally against a runaway themselves; 3 VP is where a lead starts to decide the game (418 web games).
- Army size follows intent, no middle ground (user, 2026-10-30).
- His games always train the AI (user, 2026-11-07, correcting an invented rule). No expensive cloud training batches (user, 2026-11-07).
- Measure how Hard feels against a human (the designer-seat score), not only AI against AI.

## Current decisions worth knowing before proposing

- Hot seat removed (user, 2026-11-23): multiplayer is online lobby only.
- The online host is trusted (2026-12-02): the host's tab runs the authoritative engine, so whoever controls it can see and change anything. Accepted for a free co-op game and stated in the Guide; a neutral referee server and post-game tamper checks were considered and not chosen. Guests' orders still can't touch other empires (`rules/foreign_orders_tests.rs`).

- City upkeep (2026-11-26, rules 63, PR 316; India fixed in rules 65, 2026-11-26, `docs/learnings/2026-11/26-india-office-upkeep.md`; capped in rules 72, #570): the catch-up lever against a runaway conqueror is Gold upkeep rather than a research surcharge. Current rule (#570): up to six cities are free; above six, each liable city pays `min(cities - 6, 4)` Gold, so from ten cities onward the rate caps at 4 Gold per liable city, with Indian Revenue Office exemptions preserved (a Revenue Office waives its city's upkeep and remits full Gold). Historical rules-63 experiment (before the #570 cap, when every city paid uncapped `cities - 6` Gold, total `cities x (cities - 6)`, and before the rules-65 India fix dropped India from 5% to 1% win rate): chosen over the full-rate `(cities - 2)` version, half and quarter rates because it kept the runaway catchable (Rome from two recorded T80 positions won 20 of 32 instead of 32) while costing small empires nothing; a research cost per city did nothing, and declaring more wars at T80 changed nothing because the map was already full and rivals were already at war (`docs/learnings/2026-11/26-city-upkeep-catch-up.md`).

- Victory: hold the VP target for 10 turns, or take every capital (user, 2026-10-06, 2026-11-15). Every faction goal is worth exactly 2 VP. Crowns and decadence are deleted (user, 2026-11-11).
- Game length (Sam, 2026-11-23): his games end T141 to T168 by conquest, in the World War era; the tech pace is steady. Offered every tech 20% cheaper plus a VP target of 12 (`docs/sim-results/game-length/README.md`); he chose no change yet: fix the Hard AI and Walls levels first, then re-measure his games. A 10th era was not added (he sees no historical gap, and his games never reach the end of the tree).
- Breakable Walls (2026-11-25): Walls work like Civ's outer defence. A one-time Walls bar (100, +50 per level, capped by era) sits in front of the city's regenerating health; it never regrows, is repaired or rebuilt only with Production, and not while the city is under attack; once broken the Walls are gone and must be built again. Upgrades cost more than a unit. Flat +50 per level chosen over a percentage ("use your judgment"): damage depends on the strength difference, so a flat bar already scales with eras. Without Siege, hits do half damage to the bar.
- Iron-only Siege (2026-11-30, rules 75, #639): Siege upgrade (`Order::UpgradeSiege`) costs 0 Gold and is gated solely by 1 Iron supply (plus Mathematics, own territory, and the unit's turn), turning Siege into a clean mid-game Iron allocation choice rather than a double Gold + Iron tax. Industrial built-in Siege (`BUILT_IN_SIEGE_ERA = 4`) remains unchanged for now.
- Turn-500 backstop (2026-11-25): a game with no configured turn limit ends at turn 500 and the team with the most VP wins (tie draws), like Civ's score victory. Chosen over patching the AI seed by seed or letting a test accept stalls: duels where neither side can win stalled about 2% of the time on master too.
- Setup simplified (2026-11-26): every game ends at turn 500 (no custom last turn), always has barbarians, and starts with no automatic AI alliances. Players decide who starts as permanent partners by assigning teams in setup, in any combination. Rejected: a setting that pairs AI empires into Alliances. *(Post-victory exception, Sam 2026-11-30, #649: after a local single-player victory, the living winner may choose **One more turn** to continue playing past victory and the turn limit while preserving the original victory result; headless sims still end normally; online, #855 2026-12-04: the host can choose it for everyone when a living human's team won.)*
- (The card pool described in this entry is superseded 2026-12-05, rules 100: see the next entry.) Era scoring is World Ages only (owner, 2026-11-22, rules 50): the three-objective era arm and its switch are deleted; iterate on World Ages itself (cards, counts, pacing). Each Age's pool has three peaceful cards every faction can reach; one card is drawn per Age. Peaceful (holding) cards count current totals and war cards count what you do after the reveal; scoring one Age no longer resets another (rules 79, 2026-12-01; supersedes the 2026-10-20 "progress counts from the last era score" rule). A card that almost no empire can reach is a dead option: Ages 8-9 Patrons ask for Universities, not Research Labs (2026-12-01).
- Age cards are prices paid by an explicit Pay order (decided 2026-12-05, issue 915; supersedes the holding cards and the rules-79 totals above): one card per Age, the card never expires but costs the price of the Age in which it is paid; Classical to Industrial cards are worth 1 VP, Machine Age to Future cards 2 VP and much harder (as in TI4). Cards: Tribute, Treatise, Triumph, Levy (30 turns, the length of a war), Emigration, Breach, Humble the mighty. Prosperity, Frontier, Patrons, Dominion and Veterans are cut; don't re-propose a card that counts what an empire holds. Every VP a player gains gets a full-screen moment that says how it was earned, and the advisor leads with the next point available: a point must never be a surprise.
- At Peace, strength settles a contested tile (Sam, 2026-11-22, rules 51): units of empires not at War stepping onto one tile never both bounce; the team with the most combined strength among its claimants moves in (as force decides a fallen city), nobody fights, ties are a seeded draw; an exact force tie at a fallen city is a seeded draw too. Nobody is pushed off a tile they already stand on.
- Fable review batch (Sam, 2026-11-22, rules 50): a rival's original capital is 1 VP only while held (the Celtic sack keeps its point for good); Alliance upkeep is waived while at War with a near-winner; same-turn ties between empires are drawn by seed; co-op Gold gifts to a teammate exist; `no_purchase_under_threat` is an off-by-default experiment. First pass the owner may veto: wonder prices on one era curve, Star Fort at Machinery. Details: `references/decided-2026-10-31-onward.md`.
- Humble the mighty works for the leader (owner, 2026-11-22, rules 53, "Leader's card counts top rival"): when no rival team is ahead of yours, a capture from the rival with the most VP counts (ties included). Rejected with it: a default 300-turn limit, a per-empire redraw, leaving it.
- Diplomacy: Peace, Alliance or War; Alliances cost Gold per turn, no signing fee; defenders join at once and an ally's offensive war raises a call to arms (user, 2026-10-03, 2026-10-23, 2026-11-01). Folding calls into plain war was decided on 2026-11-11, but `WarCall` is still in `crates/core` on 2026-11-22: check the code before relying on either. Peace starts a 10-turn truce (user, 2026-10-25).
- Trade & strategic resource leases (maintainer, 2026-12-06, #1006, rules 107): both Gold-per-turn deals and strategic resource supply leases last **30 turns** (roughly one era; raised from 10 turns for GPT); met empires' spare strategic supply is public (mutually revealed resources, like treasuries); standalone `Trade` deals support Gold, GPT (including Gold ↔ GPT loans), and strategic resource leases; declaring War while owing active net GPT cancels deals and records a visible 20-turn betrayal. UI follows Civ 6 Quick Deals mod concepts (Buy/Sell/Treaties, sorted offers, 1-click propose); AI sells surplus to non-threats, gives cheap/free supply to warring allies, and buys when short.
- Captures: a captured city loses half its population; the occupation lock is the rule in every game; any empire can raze a captured city (user, 2026-11-13, 2026-10-25/31).
- Start: every empire starts with its capital founded on a balanced site of 8 Food and 8 Production (user, 2026-11-07, 2026-11-17).
- Eras: nine (Machine Age added 2026-11-14; Modern between World War and Future). Standard is the only pace; Quick is removed (user, 2026-10-10).
- Buying tiles with Gold is back as a trial (user, 2026-11-20). City automation is the first delegation feature (user, 2026-10-31).
- Every city can run a Gold or Science project when nothing is worth building, at a much lower rate than Germany's (25% / 10% against 50% / 25%; Egypt converts its Food-funded progress), and since rules 55 a Food project (25% of Production as Food, the same for Germany; Nile Egypt uses Grow instead).
- World wonders are chosen for what they let a civilization accomplish, not landmark fame: one per era (rules 83, the roster approved in #499: Marib Dam, Library of Alexandria, Grand Canal, Venetian Arsenal, Suez Canal, Highland Park Ford Plant, Bletchley Park, Kennedy Space Center, Fab 18). Reserves (Dujiangyan, Nalanda, Adams Power Station, Panama Canal, Los Alamos, Bell Labs, IRRI, the LHC) live in #499 for substitutions or future eras. Canals stay symbolic single-tile sites (no waterways or trade routes), and each empire still completes at most one wonder. Do not reopen landmark-fame picks such as the Eiffel Tower.
- City automation is one Automate toggle (Sam, 2026-11-27), replacing the old five-focus menu. It prioritizes Gold, then Science, then useful Production and growth; considers tile improvements as investments; and uses Gold when further investment will not pay back. Queued manual choices go first. Units, expansion and World Wonder placement remain player decisions.
- Terrain improvements auto-select their tile in one click (2026-11-29 [#526] and 2026-12-01 [#709]): Farm, Mine, Lumber Mill, and Aquaculture never open a Wonder-style map picker. The city panel groups eligible tiles by improvement kind, automatically picks the nearest unclaimed eligible tile (ring 1 before ring 2), highlights that tile on hover, and lets repeated Build/Queue/Buy clicks fill successive tiles without manual map picking. Only World Wonders (plus Buy a tile) use map placement.
- A melee attack targets the unit, not the tile (G2), and is exactly one attack per order (G18). A pursuit whose civilian target steps under a hostile escort outside a city fights the escort, and the order ends after that one fight (2026-12-05, rules 102, #939).
- Resolution order when a defender slips into a besieged city: slip in, then ranged, then melee (user, 2026-11-21).
- Saves from other rules versions are refused; no migrations (user, 2026-10-31). The hosted site opens an old game in the build that made it.
- Going back a turn is allowed in local games (Sam, 2026-11-22): save-scumming is acceptable, because training should learn only from moves the player meant. Menu → Load an earlier turn opens any of the last 10 autosaved turns; the uploaded record keeps only the line played on and lists each rewind (`rewinds`). Online games cannot go back (the host would rewind everyone).
- Byzantium: Buy a city (simplified in rules 85, user 2026-12-01, #712): instant end-of-turn purchase of a bordering rival's non-capital city while at Peace/Alliance for its public Gold price (scales with population, buildings, Walls, defenders, goal VP, and `+50%` per prior city bought to prevent spamming); the Gold goes straight to the seller. Overbid tiers, 3-turn escrow countdown, price-raising cancellation, and the fail fee are deleted. Paid for by the fall of Constantinople (take the capital, take every city; the Heir refuge was retired in rules 81).
- Barbarian camps keep pace with the world through the Modern era (rules 80): each melee and ranged unit appears once half the living empires know its technology (Civ 6's threshold); Phalangite, Composite Archer and Future units stay out, and barbarians never keep a city (rules 99, 2026-12-05: raiders attack cities whose Walls can't fire and burn them, or loot a capital; see `legatum-rules` `barbarians.md`). Open question: late camps cut broken VP holds (28.8% to 22.1% in 1,000 paired games); measure late-camp persistence before any compensating limit, and prefer Hard clearing camps better (pillar 6) over weaker barbarians.
- India has no remittance drawback (rules 96, #896): non-capital cities send their Gold before a Revenue Office. The rule needed a card line, a forecast and AI valuation. India's price is now corruption beyond radius 4. The 2026-11 ablation measured remittance as India's largest drawback (+8.0 win-share points off), so India's win rate needs re-measuring against the 1.5x bound; if it is too high, deepen corruption or the clustering cost rather than weakening the Office.
- Rules freeze: lifted 2026-11-11 (user). Talk before building tech-tree changes (user, 2026-11-01).

## How to propose

Use a short template: broken rule, flavour-linked constraint, path to 10 VP, visible counter. State the feasibility check result from `legatum-rules`. Offer a recommendation, not a menu. When the user pushes back, update this skill (one line here, detail in a reference) in the same turn.

- A building's effect must fit its identity; no dead buildings (a building that gives a faction nothing is not offered) (user and lead, 2026-10-05).
- Never propose dropping a resource requirement because the AI misuses it (user, 2026-11-01: "a flaw in ai gameplay").
- Every missing Civ 6 system has a recorded reason in the rules reference (`not-in-game.md`) (user, 2026-10-18).

## Rejected ideas (don't re-propose without new evidence)
- Guaranteeing every start its own later-era resources (Niter, Coal, Oil, Silicon) or sharing supply between teammates (2026-11-26, issue #196). Uneven deposits are deliberate: a people without Oil must trade, ally or fight for it, so it cannot turtle; real geography is uneven too. If anything, deposits could be more concentrated in a few regions, not spread more evenly.
- **Player-facing Scenario Lab (Sam, 2026-11-22):** removed from the game because it had not proven useful to him. Keep the existing positions for AI measurement; do not add a title-screen list, briefing, result or feedback workflow.
- For Humble the mighty's dead card for the leader (owner, 2026-11-22): a default 300-turn limit (no turn limit by default stayed the design until the turn-500 backstop of 2026-11-25, above), a per-empire redraw of a card it cannot score (breaks the one shared card per Age), and leaving it as it was.
- A fungible production pool that carries over to any item (too exploitable; the user rejected it).
- The map-reveal ruin reward ("cartographer's cache"): it felt useless, so it was removed on 2026-10-03. Ruin rewards should be things you feel.
- Removing tech diffusion: it's a rubber band that keeps games competitive (pillar 11). Keep it, and make it visible in research forecasts.
- A fixed number of turns for a hunter's reveal (not flavourful).
- Making Walls available earlier to counter rushes (2026-10-03). The counter to a rush is units: a ranged garrison or two puts up a serious fight. Walls are what end the rush era. Instead: the city absorbs damage before its garrison (Civ 6).
- Traffic tolls; moving cities; Mongols contracts; hit-and-run (needs two-step orders; impossible with simultaneous turns and one order per unit).
- Starting with 3 Settlers (breaks balance; the user chose one).
- The National Academy to rescue Tall (Tall is dropped instead).
- A "+50% unit cost until Steam era" Germany drawback; a flat +30 unit cost.
- Skip-resistance as the Sparta bonus ("weak, flavourless").
- Hard v2 full-game openings as the app's Hard (easier and stalls); the hand-off version is opt-in only.

- Suggesting VP routes to the player ("fastest route", "buy 2 Soldiers to win", near-victory prompts). User, 2026-10-06: "I don't need the suggested way to get more VPs, I should be able to figure that out myself." Show the sources, their rules and their ownership; the player plans.

- Hard era cutovers like Civ 7's Ages (user, 2026-10-09: "I don't want hard era cutovers like civ 7... I do not want that"). No global age transition that resets or converts empires, swaps civs, or ends an era for everyone at once. Eras are per empire and continuous, Civ 6 style: you enter the next era through your own research. Era-staged VP and overreach costs key off each empire's own era or the world's progress, without a reset.

- Fantasy and alien factions (vault goblins, the insectoid Waxen Synod, elves): rejected 2026-10-10 by the designer and a target player. Use real historical peoples.

- A central contested landmark worth VP ("World Seat", Mecatol Rex clone): rejected 2026-10-10. It's too on the nose and favours central starts.


More rejected ideas with dates (Strategic supply needing its improvement, S15 supply priority, the S16 truce-shield change, a bigger Trench Infantry Fortify, the Recursive AI leak, Civ-style deposit guarantees, LLM or Laya imitation) are in the reference files below.

## References (open only when needed)

| File | Open it when |
| --- | --- |
| `references/principles.md` | You need the user's exact words behind a principle, or a principle's history (walls, air, triangle, resources, coalitions, freeze) |
| `references/decided-short-form.md` | Checking a decision from 2026-09-30 to 2026-11-14 (factions' first designs, diplomacy, production, AI direction, review-plan D1-D11, training mode, balanced starts, game length, simplification round 2) |
| `references/how-to-propose.md` | Checking a decision logged from 2026-10-05 to 2026-10-31 (AI as search, goals, overreach and decadence history, tech boosts, Alliances, Outrider and mounted units, wonders, truces, raze, city automation, era objectives) |
| `references/decided-2026-10-31-onward.md` | Checking a decision from 2026-10-31 to 2026-11-21 (world wonders, era objectives model and its replacement by World Ages, the Fable review batch, coalitions, public treasuries, half-population captures, the Machine Age, the calendar, capitals victory) |
