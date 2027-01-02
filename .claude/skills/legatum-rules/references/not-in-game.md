# Systems that do not exist

Part of the Legatum rules reference (index: `index.md`). Answers: Which Civ 6 systems are absent from Legatum? (read before proposing anything)
Moved verbatim from `game-rules.md` on 2026-11-22, in the original order; the original section headings are kept inside.

## 9. Systems that do NOT exist (verified absent by code search, re-verified 2026-11-02)

| Civ-6-style system | Status |
|---|---|
| Manually routed caravans | **Absent** — automatic road connections carry Food and trade (rules 176, `diplomacy.md`). The caravans on the 3D map only picture it (`caravans.rs`) |
| Districts | **Absent** |
| Builders / worker units | **Absent** — improvements are built by cities as production items (§3, Tile improvements) |
| Religion | **Absent** |
| Culture / tourism | **Absent** |
| Great People | **Absent** (world wonders exist, unrelated) |
| Espionage / spies | **Absent** |
| Naval units | **Absent** — Guide: "There is no navy yet" |
| Aircraft on the map / airbases as tiles | **Absent** — aircraft live in a city's hangar (Eras and technologies, "The air layer"); no airfields, carriers, air movement or air superiority over open ground |
| Mounted/ranged/melee class bonus beyond the triangle | **Absent** — only +40% of base strength (`combat::CLASS_BONUS_PERCENT`) melee line vs mounted (pre-Electronic Age only, `combat::TRIANGLE_END_ERA_TIER` 6, `combat::triangle_applies`) and mounted/armour vs ranged in every era (in melee only: none when shot at, designer 2026-11-10), plus the horse −33% charging a city and armour −25% attacking a city, Hills or Forest (#5321); no ranged-vs-melee bonus (the cavalry experiment's +27 backfired). A Keshig's shot fights as ranged (`combat::fight_class`), so it gets no ranged-vs-melee bonus either |
| Loyalty | **Absent** |
| Road-laying units / tile-by-tile road building | **Absent** — roads come only from the Yam Relay Station (§8) and the Roadworks / Inca Tambos building (`roads::extend_roadworks`) |
| Military Engineer, Forts | **Removed 2026-10-22** — Siege is equipment (0 Gold; 10 Steel, or 10 Iron with `--no-industry`) for a pre-Industrial land military unit (§4); units laying roads or building Forts are roadmap only |
| City-states | **Absent** |
| Tech trading | **Absent** — only passive diffusion (−20% per empire that knows it and is joined to you by an open trade road, max −50%) |
| Tech boosts (Eurekas) | **Removed 2026-10-17** — a technology's price depends only on the table and diffusion |
| Endless / repeatable technologies | **Absent** — after all technologies are known, Science converts to Gold, Food or Production at 50% (Eras and technologies) |
| Relocating/moving a city | **Absent** |
| Influence (or any culture-like currency) | **Removed 2026-10-03** — borders grow per city (§3); treaties cost Gold (§5) |
| Pacts, notice periods, hidden trust, call commitments | **Removed 2026-10-03** — Peace, Alliance or War; betrayal is one visible record (§5) |
| Alliance signing fee, free shared wars | **Removed** — Alliances cost Gold per turn only (2026-10-31); allies defend at once and answer an ally's offensive war by choice (calls to arms, 2026-10-23, §5) |
| Bought peace / tribute | **Removed 2026-10-22** — Mercenary Companies replaced it, and were retired 2026-11-26 for Buy a city |
| Game speeds (Quick) and the opening price ramp | **Removed** (2026-10-10 and 2026-10-22) — one pace, listed prices (§3 Default pacing). |
| Blitz (a 40-turn game won on score) and the empire score | **Removed for now** (rules 202, 2026-12-29, #4223): the standard game's mechanics come first. It will likely return: what it was, why it was not fun and the commit to restore it from are in `docs/design/decisions/2026-12/29-remove-blitz.md`. Don't mention it to players or plan for it |
| Celtic homeland damage and hidden hunters | **Removed 2026-10-23** — every unit on a seen tile is seen (§7) |
| Multi-step/attack-then-move orders | **Absent** — one order/unit/turn; a move onto an enemy fuses into one attack and ends the turn. The Keshig picks a shot or a charge each turn; no shoot-and-move, no hit-and-run |
| Deep promotion trees | **Absent** — the automatic level bonus plus one A/B veteran perk at levels 1 to 3 (land units rules 122, aircraft rules 146; `combat.md` Promotions, `air.md`); no further branches, no re-picking |
| Upgrade choices | **One only** (2026-11-14): a Biplane upgrades to a Fighter or a Bomber, the player's choice; every other unit has one upgrade line |
| Unit-specific Fortify bonuses | **Absent** — every military unit fortifies alike: +`FORTIFY_PER_TURN` 3 defence per full turn a military unit does not act, up to `FORTIFY_MAX` 6 (reset to 0 when it moves, attacks or stands where passage is closed to it, `GameState::unit_in_open_land`), a flat breakdown line "Fortified" not scaled by era (`rules/units.rs::heal_and_fortify`, `combat::unit_defense_strength_for_rules`). Trench Infantry has no bonus of its own (designer, 2026-11-14, final) |
| Sight from an aircraft away from its base | **Absent** — every aircraft sees 4 tiles around its city (`add_air_sight`) and a Recon, or a valid strike on its target, shows 2 tiles around a tile for one turn (`add_recon_sight`, `air::record_reveal`), but there is no sight along a flight, no patrol and no automatic reconnaissance |
| Manual tile-worker assignment | **Absent** — a city works every tile it owns within 3 hexes (§3) |
| Luxury resources / amenities | **Absent** — luxuries are planned as flavour tiles only, like natural wonders (user 2026-10-22); no empire-wide rule |
| Gifts of anything but Gold; Gold to a non-teammate in a game without deals | **Absent** — `Order::GiveGold` goes to a living teammate, or, with `GameSetup::deals` on (rules 61), to any living empire your team has met and is not at War with (`turn-and-orders.md` "Co-op Gold gifts", `diplomacy.md` "Deals", `rules/gifts.rs::gift_blocker`) |
| Trading cities, technologies or units in offers | **Absent** (except cities in a Peace, `diplomacy.md` "Limited wars") — deals (rules 61, 107, 176) put Gold, Gold per turn, Food per turn and lumps of strategic resources and goods in offers (`diplomacy.md` "Deals") |
| Upkeep in strategic resources | **Absent** since #4200 — materials pile up and are spent once (`economy-and-purchases.md`, `stockpile.rs`); no unit or yield goes idle or fights weaker for want of a resource, and there are no per-turn resource leases. Works do use materials every turn and wait when short (#4768) |
| A conquest requirement for winning by VP | **Absent**: no rule demands a captured city for the ten-turn VP hold (§6). The team must have fought a rival at least once, by any ending (#4191). A separate win by capitals exists: the only team still holding an original capital of its own wins (rules 37, §6) |
| A game that never ends | **Absent for deciding a winner since rules 62**: with no configured turn limit the game ends at turn 500 (`data::DEFAULT_TURN_LIMIT`), most VP wins, a tie draws (§6). **Exception (rules 76, #649):** after a local single-player victory, the living winner may choose **One more turn** (online since #855: the host chooses for everyone when a living human's team won) to continue playing past victory and the turn limit while preserving the original result |
| A tax on the leader (decadence, overreach) | **Absent** — deleted (#4754); no yield, growth or income is cut for being ahead |
| A playable Japan | **Absent** — `Japan` is only a save alias of India (§8) |
