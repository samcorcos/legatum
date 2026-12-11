# Barbarians

Part of the Legatum rules reference (index: `index.md`). Answers: How do barbarian camps, raids and the Celtic exceptions work?
Moved verbatim from `game-rules.md` on 2026-11-22, in the original order; the original section headings are kept inside.

**Barbarians** (always on in new games since 2026-11-26; `GameSetup::barbarians` off survives only in old saves, tests and Proxy benchmarks): camps from turn `FIRST_CAMP_TURN` = 10 (a third of the target at once, then one more every 12 turns; one camp per 120 land tiles), at least 6 hexes from cities and other camps;
each has a guard, a scout, up to `MAX_RAIDERS` = 4 raiders from its own timers. A scout that sees a city and gets home alive triggers a 3-unit raid (melee, ranged, melee, one mustered per 2 turns) on that city for 12 turns, then a 30-turn cooldown.
**Barbarian goals (rules 99, 2026-12-05; `barbarians.rs::raider_plan`, `raid_plan`).** Barbarians want Gold, and they want to live. Each raider, every turn, in order:
1. Ranged: shoot the weakest visible empire military unit in the open. Melee: capture a lone civilian in reach, else attack a unit in the open for a kill or a `RAID_EDGE` (10) damage edge that still leaves it above half `RETREAT_HP`.
2. Below `RETREAT_HP` (40): pillage the Farm or Pasture underfoot if legal (it heals 50). Otherwise return beside its camp or hold there. A raider with no camp roams or holds. A barbarian heals `HEAL_FIELD` (10) a turn only when it does not act and stands within 1 of its own camp (`barbarians::resting_heal`); nowhere else.
3. On a raid, against a city whose Walls can't fire (`combat::city_can_fire`: no Walls, breached, or 0 HP): a ranged raider in range with a clear shot shoots the city while it has HP and barbarians can see it (`raid_plan`'s `city_seen`, the same test as `battle::check_visible`; unseen, it pillages or closes to `RAID_PROWL` and shoots next turn); a melee raider within its moves attacks the city while the city's blow back (`city_odds`, no rolls) leaves it above `RETREAT_HP`, and at 0 HP walks in, or beats a garrison it can beat.
4. On a raid otherwise, if eligible to pillage: pillage the tile underfoot unless a firing walled city reaches it (`under_fire`, `CITY_FIRE_RANGE` = 2; a Farm or Pasture is pillaged anyway since it heals); else walk to the nearest unclaimed intact improvement of the raided city outside any Walls' fire. A raider with no pillage action or target moves to or waits at distance 3 from a walled city (2 from an unwalled one).
5. Otherwise roam near the camp as before (random, `ROAM_CITY_DISTANCE` from cities).
**Pillage** (`Order::Pillage` rules, `units.rs::resolve_pillage`): Barbarian Scouts cannot pillage, including after losing their camp, and do not select improvements as pillage targets. Eligible barbarians may pillage any empire's intact land improvements except the Celts' (`pillage_blocker`, `pillageable`). Every barbarian pillage pays `PILLAGE_GOLD_PER_ERA * (era + 1)` plunder at the tile owner's era, plus the usual Farm/Pasture heal; the plunder goes to the raider's camp (`Camp::plunder`, `add_plunder`; the nearest camp for a homeless unit; lost with no camp).
**Breaking into a city** (`movement.rs` capture pass): a barbarian melee unit that enters a hostile city at 0 HP with no garrison **burns** it (`barbarians::burn_city`, `Event::CityRazed { by: BARBARIAN, sack_gold }`): the city and its improvements are gone as in a Celtic sack, and the camp gains `BURN_GOLD_PER_POP` (30) per population. A capital or an original capital is never burned (`barbarians::burns`): it is **looted** (`loot_city`, `Event::CityLooted`) and the raider stays outside: the owner loses `LOOT_GOLD_PER_POP` (20) Gold per population (no more than it holds) and 1 population (never below 1); the camp gains that Gold; barbarians leave the city alone for `LOOT_RESPITE` (20) turns (`BarbarianState::looted`). Burning or looting ends that camp's raid (raiders go home, 30-turn cooldown). Barbarians never keep a city.
**Plunder buys raiders** (`muster`): at each turn end a camp spends its plunder on raiders at the melee unit's Production cost (80 for a Spearman), melee except one ranged unit in the army, up to `MAX_ARMY` = 6.
**Uprisings** (`barbarians::raise_uprising(state, city, count)`, `BarbarianState::uprisings`): barbarian units raised on free tiles of a city's territory (nearest first; every third ranged) with no camp, raiding that city with the plan above; when the city falls, is looted or is gone they join the nearest camp. No rule calls it yet (the hook for event cards).
Ranged
raiders also require the shared terrain LOS check before ordering a shot
except Howitzers and later guns after half the living empires know Steel; their shots use the
same indirect-fire check in planning and resolution (`crates/core/src/rules/barbarians.rs::raider_plan`,
`crates/core/src/rules/battle.rs::ranged_target`, `crates/core/src/los.rs::ranged_clear_with_tech`). App: the advisor teaches this once, the first time an own military unit is within a known camp's
roam plus a Howitzer's range (or a seen gun's moves plus range) after the threshold, counted from the public
diffusion number `TechOption::known_by` (`app/src/barbarians.ts::campsKnow`, `campGunsInReach`; `barbarianGuns` card). Clearing
a camp pays `CAMP_CLEAR_GOLD` = 50 Gold.
**Units by era** (`barbarians.rs::unit_kinds`, `data.rs::design_stats`): a required technology counts
once at least half the living empires know it. Melee advances Spearman, Pikeman (Feudalism),
Musketman (Gunpowder), Rifleman (Rifling), Trench Infantry (Replaceable Parts), Infantry
(Mass Mobilisation), Mechanised Infantry (Mechanised Warfare). Ranged advances Archer,
Crossbowman (Machinery), Arquebusier (Gunpowder), Field Cannon (Cannonry), Howitzer (Steel),
Artillery (Heavy Ordnance / `Rocketry`), Rocket Artillery (Guided Missiles). Phalangites and Composite Archers
remain skipped as in the prior camp roster; Future units never spawn. Industrial and later
units have built-in Siege through their own era tier (`data.rs::built_in_siege`); barbarians never keep a city
they break into (`battle.rs::capture_city` refuses a barbarian captor; movement calls `burn_city`/`loot_city` instead).
Raid prowl, scout-return and random roam destinations must be free of units; the camp's
stationary guard is not a valid endpoint (`barbarians.rs::beside,random_tile,raider_plan`).
Movement events store axial `Hex { q, r }`; the stopped-move sentence prints odd-row offset
`column,row` from `Hex::to_offset` (`rules/movement.rs::stop_blocked_moves`).
**Wild camps (Celts, Call the Wild)** are ordinary camps with `Camp::rite = Some(raiser)`: each raise
(`barbarians::call_the_wild`, from `Action::CallTheWild`) puts one only in each Celtic city lacking a camp (`barbarians::rite_plan`); after a call the Celts wait `goals::WILD_COOLDOWN_TURNS` (10) turns before the next (`Player::wild_called_turn`, `actions::wild_blocker`, Rules 88; the Celtic player's own `WildView::called_turn` carries it in `PlayerView.actions`, and every viewer reads the turn of the last call in `PlayerPublic::wild_called_turn` (`view.rs::public_view`; the call is the public `Event::WildCalled`), and `search::determinize` copies it back so a search rollout keeps the wait), so a rival who clears a camp keeps the goal's VP off for that long; a sack camp is not a call and ignores the wait
(`tile.city == city`), on the farthest passable free tile (ties: the lowest hex; never the city's own tile, so
`RITE_MIN_CITY_DISTANCE` = 1, which keeps a young city's one ring usable) and `RITE_MIN_CAMP_DISTANCE` = 2 from any camp, with a guard
and a scout like any camp (`rite_plan` previews the exact tiles; a city with no valid tile gets none, and
the call is refused when no city has one). They raid every empire but the Celts (barbarians never attack them, below), and deny the
tiles under them and their units (above). Differences from natural camps: borders never disperse them,
they are outside the natural camp target (`BarbarianState::natural_camps`), and the raiser's team
gets 0 Gold for clearing one. With barbarians off the rite creates the camp state itself and natural
camps stay off (`spawn_camps` needs `setup.barbarians`). **A Celtic sack raises one too (2026-10-23):**
`barbarians::raise_sack_camp` puts one rite camp, with its guard and scout, on a free tile within
`SACK_CAMP_RADIUS` (3) of the ruins (§4, "Capture"); it follows every rule above and counts for Raise the
Warbands when it lands in the territory of a Celtic city that has no camp yet.
**Barbarians never attack the Celts (designer, 2026-11-02; `RULES_VERSION` 11).** "They view them as neutral or allied", all game, for every camp, natural or Celtic-raised. Its price (rules 101): the Celts pay 6 Gold a turn for every camp within 3 tiles of one of their cities (`economy::warband_feed_camps`; `factions.md`).
`rules::barbarians::spares(state, owner)` (the owner is a Celtic empire; `PlayerView::barbarians_spare_me` for the AI) is checked in
every barbarian decision: `raider_plan` ignores Celtic units (no melee target, no ranged shot, no captive), `scout_goto` never reports a
Celtic city (so no raid is launched at one) and clears a report on a city that has become Celtic, and the raid march ignores a Celtic city. At resolution,
`movement.rs::movement_round` blocks a barbarian step into a tile holding a Celtic unit or city ("barbarians don't attack the Celts", the refusal text in `movement.rs`) and drops
a barbarian step onto a tile a Celtic unit also steps onto that round, so no meeting engagement is ever the barbarians' doing. The rule is one-sided:
the Celts can still attack barbarian units and camps, and clear them (a natural camp pays the usual 50 Gold, a rite camp pays the Celts nothing),
a camp's tile still yields nothing to whoever works it, and rivals clear camps as before, which breaks Raise the Warbands. Scope: the Celtic empire
only. A teammate or ally of the Celts gets no protection (an ambiguity of team play, resolved as "the Celts' own empire only"). Barbarians off changes nothing.
**Barbarians are no threat to the Celts either (designer, 2026-11-03, playtest 8.9.25).** The sparing was one-directional at first: a Celtic city shot at a barbarian beside it and Celtic sleepers woke for one, because `hostile`/`at_war` still read barbarians as enemies. One shared predicate now separates *hostile* (attack orders and targets: the Celts may still fight barbarians) from *threat* (everything automatic or advisory): `rules::is_threat(state, observer, other)` and `PlayerView::is_threat(observer, other)` = at war and not (a barbarian toward the Celts). It decides: a walled city's shot (`battle.rs::resolve_ranged`, `forecast::forecast_city_strike`, `city_strike_target`), the Sleep and Heal wake-ups, the garrison auto-fire target, city heal blocking (`heal_blocked_by_adjacent_enemy`), `settlement::known_threats` (Settle advice), and in the AI `Ctx::threat_units` (danger, Settler danger, remembered sightings, scout exploration stops, home-defence and escort checks, `purchase_defense::city_attacks`, modernization foes, hollow march). `Ctx::enemy_units` stays the list of attack targets. In the app, `diplomacy.ts::isThreat` / `barbariansSpareMe` drive route danger and the other advisory checks; the city-under-attack alarms and map rings (`siege.ts::hostileUnits`) count barbarians again since rules 99 (raiders strike cities whose Walls can't fire), except toward the Celts; route danger (`enemyReach.ts`), wounded-near-enemies, reinforcement and aftermath-risk notes, the "rival in sight" hint, turn-feedback warnings and the air-wing decision prompt (`airWing.ts::airState`; the Strike picker still lists barbarians). Attack and targeting code still reads `atWar` (`commands.ts`, `unitEra.ts`, `MapCanvas.tsx`, `path.ts` route blocking). No `RULES_VERSION` change (no save field moved).
**Barbarians deny yields** (Civ 6; user 2026-10-06): a tile holding a barbarian camp or a barbarian unit yields nothing to the city that works it, shown in the city breakdown as "Barbarians hold the tile" (`economy.rs::denied_near`, shared with the Byzantium salvage camp ; `app/src/ui/TileCard.tsx`).
