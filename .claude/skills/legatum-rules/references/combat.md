# Combat and capture

Part of the Legatum rules reference (index: `index.md`). Answers: How are battles resolved (damage, melee, ranged, pursuit, walls, siege, city strike), and how do capture, the sack, raze, the occupation lock, healing and promotions work?
Moved verbatim from `game-rules.md` on 2026-11-22, in the original order; the original section headings are kept inside.

**Mountain attacks (#3353).** A military unit can attack a hostile military unit on an adjacent Mountain. The attack costs a Hills step. A unit that cannot enter stays where it attacked, even on a kill. It cannot claim the tile or capture a sheltered Settler. If ranged fire clears the escort first, the attack ends. Swiss attackers advance and capture normally. Ranged sight and damage are unchanged (`rules/movement.rs::peak_attack`).

**Freeing a city (#4135).** `occupation::freed_for` is the one test, asked by the resolver, view, forecast, client and AI. It names the empire a city returns to: the living empire in `City::occupied_from`, still at War with the holder, when its teammate or ally takes the city. A captor merely at Peace with that empire captures the city, and `limited_wars::settle` returns it at the end of the turn. Before rules 199 that was also the rule for an ally. Barbarians never free a city. `battle::capture_one` asks before any capture effect, then `occupation::give_back` hands the city over through the same path as a fallen garrison (`limited_wars::send_home`, `buy_city::hand_over`). The city keeps its population, with no resistance, razing, lock or sack, and an eligible capital is the capital again. Nobody gets a capture reward, a `CityCaptured` event or mission credit. `Event::CityLiberated::by` and `Chronicle::Liberated::freed_by` name the liberator, hidden from empires that do not know it. An empire retaking its own city still captures it by the ordinary rules. Combat comes before Peace, so freeing a city on the turn an offer naming it is accepted sends the city home and the offer lapses (`limited_wars::WAR_MOVED_ON`). If the owner is dead or at Peace with the holder, or the captor is not its teammate or ally, it is an ordinary capture.

**The guard.** The soldier that freed an ally's city may stay in it, hold, heal and fight. Once it leaves it can't stop there again, and no other unit of its empire can take its place (`movement.md`, allied cities are transit-only). Teammates come and go freely. The guard fights as the city's garrison: damage past the city's health reaches it, and it counterattacks and falls like the owner's own soldier (`battle.rs` counts any soldier in the city). While passage stays open, a guard forced to leave immediately is reported to both empires with the reason (`Event::GuardLeft`, which names the city and never where the guard went):

- **Relieved.** A soldier of the city's team that can step in from the next tile changes places with it (`occupation::make_way`, each movement round). The guard must be able to stand on that tile by terrain and borders, and nobody of another team may be there. Otherwise the relief stays where it is and is told why (`occupation::relief_blocker`; terrain and borders are refused when the order is given).
- **Attacked by an empire it can't fight.** When an empire at Peace with the guard's (or barbarians, for a Celtic guard) actually shoots at or storms the city, the guard steps to the nearest free tile it may stand on (`buy_city::nearest_outside`) before that shot or that round. It may use any tile it could be ordered to: Coast with Sailing, Mountains for the Swiss. Land comes before water at the same distance. If no such tile exists on the map, it disbands, so the city can always fall. An enemy that only stands nearby moves nobody.
- **The Alliance is over.** If passage closes, the guard stays until movement resumes and must walk out with its own moves. If you sign Open Borders while the guard is still there, it moves to the nearest free tile outside a city that it can enter, preferring land at equal distance (`occupation::leave_foreign_cities`).
- **War begins with the city's owner.** If the guard is still boxed in, it moves out immediately under the same rule. If no legal tile exists, it disbands. The report says War began.

The map never asks for War on the guard's empire when a soldier is sent into the city (#4590): only the city's owner counts (`diplomacy.ts::peacefulAt`, `guardGivesWay`). The route, the reach and the cards treat the guard as giving way.

A Settler taken with the city always steps out at the end of the turn.

**Occupation lock (the rule in every game since rules 31, designer 2026-11-13; proposed 2026-11-09, built 2026-11-11 as an experiment; no shooting while locked 2026-11-29):** there is no switch any more, and no lobby or simulator option. `battle::capture_city` records the civ it took the city from in `City::occupied_from` (none for a city its captor's team is retaking, none for barbarians). `rules::occupation::lock`: a military unit (aircraft excluded) inside a city its owner holds with a record cannot leave or shoot out while its owner's team is at war with that civ and that civ is alive; Peace or its elimination releases it, and clears the record for good (`occupation::clear_released`, run every turn boundary after diplomacy resolves and before `hold_locked_units`, so a Peace is always seen before a later declaration): a later war with that civ neither locks the city's units nor freezes it (user, 2026-11-11, Almaliq); otherwise the record stays until the city changes hands. The lock is the city's, so a replacement unit that moves in is locked too. Locked units can only fortify, heal, and defend themselves; `MoveUnit`/`MoveUnitPath`/`SetAutomation` and `DisbandUnit` are refused at validation ("<Unit> is garrisoning <city> and cannot leave until Peace with <people>") and again at resolution; `RangedAttack` and `SetAutoFire { enabled: true }` are refused at validation (`rules/units.rs::occupation_refusal`, `rules/battle.rs::ranged_target`) and resolution ("<Unit> is garrisoning <city>: no shooting until Peace with <people>"); a standing route is dropped each movement round, so a melee sortie cannot start either. Upgrades happen in place and stay allowed. The player views carry `CityView::occupation_lock` (the civ a unit of yours would be locked against by ending a move there, including by capturing a hostile city) and `UnitView::occupation_lock`; the tile card warns before entry or capture, the attack forecast repeats that warning whenever the city can be captured this turn (`forecastModel.lockWarning`, shown while the capture chance is above 0), and a locked unit is the city's garrison, held automatically: at the end of every turn `occupation::hold_locked_units` gives every locked unit (including ranged units) `Sleep` (fortify), downgrades any existing `AutoFire` to `Sleep`, clears any route or attack target it carried, and clears `needs_orders`, so it is never in the Return/needs-orders cycle or a pending decision and end-turn never asks about it (Heal is kept until healed, then it is held again). Locked units never wake for approaching enemies. **Losing the garrison.** If the occupier loses a military unit on the tile, including to a ranged shot or air strike, another of its military units must be there when movement ends. Otherwise the surviving city returns to the living empire recorded in `occupied_from` while they remain at war (`occupation::return_unrelieved`, rules 198). A Scout or Archer can hold it. Teammates, civilians and based aircraft cannot. Empty cities and upkeep disbands alone do not trigger a return. The city keeps its remaining population, health and Walls, subject to the recipient’s Walls rules. The lock, resistance, razing and breach marker clear. Eligible capitals are restored. There is no sack or capture reward. The turn report and history record the return separately from capture. The forecast uses the visible unit’s lock to name the recipient and warns when visible shooters can kill a new garrison. Its map token wears a padlock badge (`mark-lock`, top-left, both zooms); its tile card says "Garrison of <city> · held here until Peace with <people>". On the map and in Army, own occupation-locked units are non-selectable: clicking one does not enter unit-order selection and instead shows a toast notice (`forecastWarnings.ts::occupationSelectionNotice`) saying "<Unit> is garrisoning <city>: it cannot leave or shoot until Peace with <people>." Promotion is the exception: it is a free action and stays allowed, so the turn button and This Turn open a held unit's perk choice, and it is let go once the perk is chosen or put off (`commands.ts::releaseHeldUnit`). The Advisor shows a one-time `garrisonLock` lesson the first time a player has a locked garrison. After Peace the unit stays fortified in the core, but the app asks for it once (designer, 2026-11-15; app only, no rules change): the turn the lock lifts on a unit of yours (locked in the view before the turn, not in the view now: `app/src/releasedGarrison.ts`), it is a pending decision in the Return queue labelled "<City> is secure, needs orders", with one turn-report line ("<Unit>: <City> is secure. Needs orders."); Fortify, Skip this turn or any other order answers it, and a unit still under the lock, one fortified by choice or a teammate's is never asked. A game loaded on the release turn has no earlier view, so it shows no prompt. A right-click or hotkey move/shot is refused at the click (`commands.ts::lockedRefusal`, `lockedRangedRefusal`) and never queued. A frozen city is never a pending decision (`idleCitiesNeedingProduction` excludes it), its map banner shows "Occupied" with the Fortify icon and no progress bar instead of the red "Build" (a city being razed shows its Raze countdown; `map/render.ts::bannerMeters`, `OCCUPIED_METER`), its tile card says "Builds and buys nothing until Peace with <people>" (`ui/forecastWarnings.ts::cityOccupiedLine`), and its city panel shows the occupied card in place of the build controls: "Occupied. It belongs to <owner> until Peace settles it, and pays nobody." (`limitedWars.ts::occupiedLine`). **City freeze (designer decision 2026-11-11, same switch):** while `occupied_from` is set, its owner's team is at War with that civ and that civ is alive (`occupation::city_freeze`, the unit lock's condition), the city makes no Production (`process_cities` skips `produce`, so nothing is banked) and refuses every purchase ("Occupied: <city> builds and buys nothing until Peace with <people>", through `economy::buy_check` and `rules/cities.rs::buy_tile_slot_check`, so validation and resolution agree; the freeze is checked before resistance, so a city that is both gives the Occupied reason, the one that outlasts resistance). An occupied city also makes no Food, Gold or Science and does not grow; its yield breakdown shows "Occupied: it pays nobody until Peace settles who owns it" (`diplomacy.md` "Limited wars"). Queue changes are still allowed. Capture resistance (`City::resistance`, `CAPTURE_RESISTANCE_TURNS`) is independent: it also zeroes every yield, stops growth and border growth, blocks buys ("is resisting occupation") and ticks down; the freeze starts counting only from the same capture and lasts until Peace or elimination, so the two overlap for the first turns and the freeze outlasts resistance. `CityView::occupation_lock` on an own city is exactly the freeze, and the city panel says so. A loser that refuses to sign can't keep them in place for ever: an imposed Peace or the War's deadline ends the War without a signature (`diplomacy.md`). Once Peace is made the record is gone: the former owner cannot re-freeze the city by declaring war again. AI: `drop_leaving_orders_of_locked_units` and `drop_purchases_in_frozen_cities` remove refused orders; `route_around_own_locked_cities` (`crates/ai/src/lib.rs`, run in both order pipelines before the allied-city filters, traced as `locked-route`) keeps a military unit bound elsewhere out of its own locked cities, because the engine's route ignores the lock and a strike stopped inside one by fire is held there for the rest of the war (#2104): a `MoveUnit`/`MoveUnitPath` whose route crosses one becomes a `MoveUnitPath` around them with `stop_on_block`, or a `SkipUnit` when no such route exists; a move ending in the city (a garrison) is kept; the AI sends relief against visible lethal fire and avoids exposed captures without relief (`normal_defense::protect_occupations`).

## 4. Combat

**Formula**: `base_damage = round(30·e^((own_str−other_str)/25))` from the table `combat::DAMAGE_TABLE` (the strength gap is clamped to ±50, so base damage runs from 4 to 222), with no roll: combat is deterministic (rules 103; through rules 102 each side rolled
80–120%, a Civ 6 carry-over from the first engine commit that no decision ever chose), so the same fight always deals the same damage and the forecast is exact (chances are 0 or 100). Strength = base + promotion + terrain defense (defender only) +
fortify (defender only) − wounded penalty (missing-HP/10 units, /20 cities, unless faction
`ignores_wounds`). `UNIT_HP=100`, `CITY_HP=200`.

**Melee**: stepping onto a hostile tile is the attack; both sides can take damage. **River crossing (rules 112, #1013):** melee attacks launched across a river edge (`Map::has_river_between`) lose `combat::RIVER_CROSSING_PENALTY_PERCENT` (20%) of base attack strength, rounded down (`combat::add_river_crossing_penalty_rules`, in `combat::Fighter::attack`); ranged attacks shoot across rivers without penalty. **Armour in close terrain (#5321):** mechanised armour (`data::is_armour`: Early Tank through Autonomous Armour) launching a melee attack into a city (whether hitting city HP or a garrison in a 0-HP city), Hills, or Forest loses `combat::ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT` (25%) of base attack strength, rounded down, once per attack (`combat::ARMOUR_CLOSE_TERRAIN_LABEL`, `combat::add_armour_close_terrain_penalty_rules` in `combat::Fighter::attack`); never applied when defending, in meeting engagements, or to ranged shots. **Meeting**
engagements (both sides moving into the same tile) get no terrain/fortify bonus to either side. A
unit that fought ends its turn — no further move or re-attack.

**Pursuit, catching a retreat, and advancing on a kill** (verified 2026-10-11 against the p881 horseman report). A melee order onto a visible hostile unit's tile is an attack on that *unit* (`rules/units.rs::explicit_attack_target`, `Unit::attack_target`): normally each movement round the pursuer's goto is re-aimed at where the target stands now (`rules/movement.rs`, `struct Pursuit`). **A target that dies before movement** (ranged fire in phase 2) passes the attack to the next visible hostile unit still on its tile, military before civilian, then the lowest id (`movement.rs::next_target_on`, 2026-11-21, RULES_VERSION 47: a Keshig's Horseman target fell to another Keshig's shot and the Settler on the same tile walked away); with nothing hostile left there the attack becomes a plain move onto that tile (rules 94, 2026-12-05: a winner takes the tile, so a Musketman sent at a camp's guard that a shot killed first still clears the camp; it pays the step as an ordinary move and keeps going next turn if the tile is beyond this turn's reach; rules 47 to 93 ended the order with `MoveBlocked` "its target was destroyed before it could attack", and before rules 47 it ended silently). Only a target that stood at turn start counts: a pursuit kept over a turn (waiting for War) whose target was already gone at turn start ends with needs orders, and the move never goes onto a foreign city's tile (a charge on a unit never becomes an attack on a city). A target destroyed during movement (a teammate's melee kill) still ends the order and the unit needs orders. Outrider is the exception: distant melee stays aimed at a pre-Modern horse's turn-start tile and stops if the horse rides away (`rules/movement.rs::aim_pursuits`, `finish_pursuits`). For all pursuers, a target killed out of sight by another empire leaves the same report and the same attacker order state as a surviving target (#4687, #4693). The attacker stops as before. If the team cannot see where the target fell, a stopped pursuer keeps its destination until movement ends so friends behind it wait as they would if the target survived (`movement.rs::aim_pursuits`). The extra order prompt for a destroyed target depends on whether the team fought in its last battle (`movement.rs::finish_pursuits`). **Harrying (#459):** pre-Modern mounted units (`data::is_horse_mounted`: Horseman, Cataphract, Knight/Keshig, Cuirassier, Cavalry) beginning a melee charge (`attack_target`, never ordinary travel or Keshig ranged shots) against a visible enemy unit they can reach at turn start (`movement.rs::can_reach_at_turn_start`) continue pursuing past their normal move allowance if that target retreats (`movement.rs::is_harrying_active`), overtaking and striking it until hitting a natural stop condition (target enters a city, path blocked/impassable/closed borders, target destroyed by its own team, or cycle guard via `harrying_visited`). **A horse chases out of sight (#4642, 2026-12-31):** a horse-mounted pursuer keeps after a target that leaves its team's sight, whether it is Harrying or on its ordinary moves; any other pursuer still stops there (`PursuitOutcome::LostSight`). It attacks if it catches the target and otherwise ends as near as its moves take it (`ChasedOutOfSight`, with no target tile). If the target is out of sight at the end, no event names its tile. This also applies to a blocked foot unit or tank (#4670). It reports `LostSight` even if another empire destroyed the target unseen. If the target comes back into view elsewhere, the report omits the hidden intermediate tile (`movement.rs::finish_pursuits`, `event_visibility.rs::visible_events`). A target destroyed by another empire doesn't stop the horse, which may continue toward its last position. The player's report names the target as it looked at turn start, so an upgrade or capture stays hidden; if the player sees the target fall, that is reported instead, and a target seen when the turn ends (its own shot reveals it) is reported as not reached (`movement.rs::fell_to_team`, `event_visibility.rs::visible_events`). Every unit takes one step per round, whatever its moves, so a fast unit outruns a slow pursuer only once the pursuer has run out of moves in an ordinary pursuit. A unit attacked in melee while stepping away takes the hit where it stands without fortification (terrain counts) and completes its step if it survives (G21, the movement.rs module doc); the class bonus still applies. A melee winner advances into the defender's tile when it kills the defender, or when the defender survives the parting hit and completes its step away (rules 91, 2026-12-04: the departing enemy is a dependency in module doc step 5, so if its step is blocked it holds the tile and the attacker stays), Civ 6 style; there is no "attack without moving in" for melee or mounted units, so a kill can leave the attacker next to the target's screen and within two tiles of a walled city. The core forecast (`forecast.rs::forecast_attack_mode`) describes only the fight and this turn's city shot from where the attacker starts, so when the drawn route reaches the target only on a later turn (the last `planTurns` step's turn, for example a detour round a friend that stays), the hover card and touch summary say "No attack this turn". A move onto a foreign city continues next turn. Pursuing a unit ends this turn and the attacker needs a new order. The War confirmation and notice use the same route with the declaration queued, including allies who defend the target. For War on an ally, only an adjacent attack is forecast for next turn (#1551, #4994, `movePreview.ts::plannedRoute`, `declarationArrival`). The route counts a movement perk queued this turn, which core applies before movement (`movePreview.ts::turnMaxMoves`, shared with `reachesThisTurn`), and a unit that can also shoot the target (the Keshig) keeps its "Or shoot instead" line under the heading "No melee attack this turn"; the app's forecast card adds the **"after the attack" line** for a melee attack that can win against a unit (no rule change, view-only, `app/src/aftermath.ts::attackAftermath`, shown by `ui/ForecastCard.tsx`): at the defender's tile, unfortified, with the winner's HP after the fight, it lists every known enemy walled city within two tiles, regardless of terrain blocking the shot (`forecast_city_strike` mirrored: the city's public `strength` against the winner's defense) and every visible enemy military unit that can shoot it from where it stands or reach it in one turn (, known reach; fogged units are never counted), with its exact damage (combat has no roll since rules 103) including the class bonus, applied in turn order (city, ranged, melee) so each wound weakens the next defense. The risk word is Safe (nothing can reach it), Exposed (it survives the expected total) or Likely lost (the expected total is at least its HP); Likely lost, or Exposed with half its HP gone, goes in the card's headline. The kill chance assumes a fortified defender stays fortified, and the card says so ("The odds assume the Archer stays fortified (+6 strength).", `app/src/ui/ForecastCard.tsx::FortifyLine`): a ranged defender that fires first loses the bonus (`rules/battle.rs`: an attacker's fortify is cleared), so the card also gives the kill chance without it. The p881 T30 example of a Spearman chasing and striking a retreating Horseman from beyond turn-start adjacency described the former rule; under Outrider that horse escapes.

**Split counterattack** (user decision 2026-10-04; `rules/battle.rs::split_counterattacks`): a
defender (a unit, or a city's melee defense) fights back once per turn. In the first movement
stage in which it is attacked in melee, its counterattack is computed once from the snapshot (its
retaliation against the strongest melee attacker: highest attack strength, then lowest unit id)
and split evenly by integer division among every melee attacker that hits it in that stage; the
strongest also takes the remainder (21 among three: 7 each; 22: 8, 7, 7). Later stages that turn
take no counterattack from it. A city and its garrison are one defending side: a garrison whose
city was assaulted in an earlier stage does not fight back, and overflow never adds a second
counterattack, except that each supporter of an assaulted city adds its own reply to the
pool (supported defence, §4). Every attacker still deals its full hit; overkill on a unit is wasted. Unchanged:
ranged attacks (no retaliation), the wall strike (once per turn), meeting engagements (each pair
still fights once, and they do not spend the counterattack). The result is the same whatever
order the orders were submitted in.

**Shooting from the map (app only, 2026-12-12):** with a unit that fights only at range selected (`ranged > 0` and not `attacksInMelee`: an Archer, not a Keshig), a right-click or a confirmed touch tap on an enemy it can shoot now (at War, in range, clear line: `rangedTargets.ts::shootsOnTap`) queues `RangedAttack`, as in Civ 6, and the preview shows the shot; before, it queued a `MoveUnit` that marched the archer in to melee. Out of range, or with nothing to shoot, it is still a move. R selects Ranged Attack. An empty barbarian camp is also a move (2026-12-27): the unit walks in and earns the camp's Gold, and only the Ranged Attack order shoots it. In Move mode a pure ranged unit also shoots an enemy military unit outside a city if the shot is legal. Cities keep the move order there, preserving the choice to avoid bombardment. Core is unchanged: a `MoveUnit` onto an enemy unit is still a melee attack for any unit.

**Ranged**: no retaliation; range 1-2 (range 1-3 for Artillery and Rocket Artillery); the Bomber's +28 vs. cities (`data::siege_city_bonus`, design 23 on the era curve; Jet Bomber +39, Stealth Bomber +34; `air.md` "Bomber strikes on units"). Resolves entirely before
movement/melee. **A shot fights as the ranged class** (`combat::fight_class`, `fight_class_bonus`, used by
`rules/battle.rs::plan_fight_on` and `forecast.rs::forecast_attack_mode`; mirrored in `app/src/combat.ts`): a
mounted unit firing its bow (the Keshig) gets no class bonus for the shot, a melee-line target gets none against it
(arrows are not a charge), and a mounted target gets no "Mounted against ranged" against any shot, an Archer's included (designer, 2026-11-10; the bonus is for charging). Charging
and defending, the Keshig is mounted. Every other unit fights as its own class, so nothing else changed. **Egypt's Chariot Archer (rules 59)** adds +40% of its ranged strength to its own shot at a melee-line unit while the triangle applies (`combat::fight_chariot_volley_for_rules`, its own breakdown line); never when it is the target. At range 2, ground ranged units, including those with the Siege upgrade, need a clear line of sight (`los::ranged_clear_with_tech`), except a unit standing in its own walled city (any wall tier) or one with indirect fire. Aircraft ignore terrain blockers. Adjacent shots always work. The shooter-side checks (not in closed foreign land, not on Coast unless Air, range, line of sight) live in `forecast::ranged_shot_clear`, which `forecast_attack_mode` and the AI search's `Arena::shot_ok` (`crates/ai/src/search/joint_tactics.rs`) both call (2026-12-15). Walled city strikes also ignore terrain blockers (§4 City strike), while team visibility still limits every target. On a hostile city's tile the city absorbs the shot while it has HP (below). A shot at a city hits the city while it has HP (`rules/battle.rs::ranged_target`).

**Breakable Walls (rules 62, 2026-11-25; auto-scaling & stackable fortification in rules 108, #1010; `combat::walls_max_hp_upgraded`, `combat::city_hit`, `state::City::walls_upgrades`, `state::City::walls_damage`, `rules::cities::scale_walls_to_era`, `rules::cities::walls_work_blocked`).**
- Walls (Masonry, 100 Production) establish a city's **Walls bar** at the owner's current era level (Ancient I through Future IX, `rules::cities::era_walls_level`): `WALLS_BASE_HP` (100) + `WALLS_HP_PER_LEVEL` (50) × (level − 1) (I 100, III 200, V 300, IX 500), plus +10 city strength (+15 for Switzerland), the city strike and a garrison's line-of-sight exception. Standing Walls **auto-scale** to the owner's current era at turn-end (`scale_walls_to_era`): a full bar stays full, while a damaged bar keeps its current remaining HP (the added max HP arrives as damage) so an era advance never heals damaged walls mid-siege.
- **Upgrade Walls** adds a stackable **+10%** bonus (`data::WALL_UPGRADE_BONUS_PERCENT`) to the city's era-scaled Walls HP bar (`City::walls_upgrades`, up to `data::MAX_WALL_UPGRADES = 5`, i.e. +50%) and repairs damaged Walls immediately. Cost for upgrade `k` (0-indexed): `80 × (k + 3)` Production (240, 320, 400, 480, 560). No upkeep. A production queue may hold several Upgrade Walls (behind Walls, when they are not built yet): the `SetProductionQueue` check in `rules/cities.rs` counts each queued copy toward the cap in its projected city, so the plan holds at most the stacks left, and each copy starts, at its own price, when the one before completes. Buying Upgrade Walls removes only the bought copy from the plan (rules 133). The city panel lets a copy be queued per stack left and names each queued copy by the stack it adds. Each queued row is timed from its own stack's price (`app/src/data.ts::upgradeWallsCost`, mirroring `data::upgrade_walls_cost`) over `CityDetail::building_rate` (`view.rs::city_detail`: the city's Production, or Egypt's surplus Food conversion), because an unwalled city has no option to quote the later copies. `CityView::walls_level`, `walls_upgrades`, `walls_hp`, `walls_max_hp` are public; `walls_building` marks work in progress.
- The state stores `City::walls_damage` (missing bar), so old saves load at full Walls; `City::walls_hp()` = max − damage.
- **Hits land on the bar first** (`combat::city_hit(walls_hp, hp, full_damage, wall_percent)`, per hit in fight order, `rules/battle.rs::carried_damage`/`apply_fights`): the bar takes `wall_damage_percent` of the hit (50% without Siege, 75% with partial Siege cover, 100% with full cover); the unused share of a hit that empties the bar carries on into city HP at full rate, then past HP to the garrison as before. `Fight::damage_to_defender` for a city is the full-rate damage and `Fight::wall_percent` the Walls rate. A Battle event's `damage_to_defender` on a city is walls + HP + carried. Air strikes are not halved.
- **Breach:** a bar at 0 destroys the Walls (`battle::destroy_walls`: the whole Walls line, level 0, upgrades 0, damage 0): no city strike, no +10, every later hit at full rate. Public event `Event::WallsBreached { city, owner, by }` after the Battle events ("<Rome> broke <Carthage>'s Walls" / "<Carthage>'s Walls fell"). Capture needs 0 HP, so a captured city never has Walls (Mongol capture uses the same function).
- **Construction and reinforcement (#5213, 2027-01-01).** A partial bar takes hits like completed Walls of its level. The city gets the fraction of the strength bonus that remains, rounded down (`combat::WallDefense`). Only the completed building grants the city shot, full strength until breach, garrison sight over obstacles, passive repair, upgrades and mission credit. Switching builds leaves the bar exposed. Its health is the progress, so switching back cannot undo damage. The map and city panel stripe an unfinished bar. Construction is public on explored land. The damage to completed Walls stays as last seen.
- **After combat**, cities can build or reinforce even under attack. See `cities-and-production.md`. A breach removes the building, upgrades and bar. Committed work starts over if the city survives. A capture cancels production. Upgrade Walls and the Walls of Constantinople still wait while under attack.
- **Passive repair** (`rules/cities.rs::repair_walls`). Completed ordinary Walls regain 20 health a turn after five quiet turns with no adjacent enemy military unit. Unfinished and broken Walls do not. Byzantium’s wonder has its own rules.
- `combat::city_defense_covered_rules` drops the Walls +10 when Siege covers level I.
- Equipped Siege covers levels I, II or III as Mathematics, Machinery or Metallurgy is learned (`data::siege_tier`). Since rules 75 (#639, 2026-11-30), Siege costs 0 Gold (`data::SIEGE_BASE_GOLD = 0`, no Military Engineering Siege Gold discount) and **10 Steel** once, or 10 Iron with `--no-industry` (`industry::siege_supply_kind`, `stockpile::pay_siege`). It needs Mathematics, own territory, and the unit's turn (`rules/siege.rs`). Since 2027-01-02 (#5384), only pre-Industrial melee and ranged units can equip Siege (`data::can_have_siege`): horse-mounted units (`data::is_horse_mounted`: Horseman through Cavalry, including Keshig, War Elephant, and Cossack) cannot equip Siege and do not receive built-in Siege. Since rules 180 (#3692, 2026-12-28), `Order::RemoveSiege` takes it off again: own territory (not an occupied city), the unit's turn, no Gold (`siege::check_remove`, `Event::SiegeRemoved`, shown to the owner's team like `SiegeBought`). It gives back the 10 Steel (or Iron) it cost (`stockpile::return_siege`), and the unit can equip Siege again on a later turn for the full cost. Upgrading a Siege unit into an Industrial unit returns nothing. The AI never removes Siege. Industrial and later melee and ranged units and mechanised armour from Early Tank onward have Siege built in, covering levels up to their own 0-based unit era tier: Industrial IV through Future VIII (`data::built_in_siege`, `data::siege_cover`). They cannot equip Siege; the refusal reads "<Unit> needs no Siege: it already does full damage to Walls up to level N." (`rules/siege.rs`). An upgrade into one clears the bought Siege flag. `BattleForecast::walls` reports the city's level, the attacker's coverage and the damage percent; `ui/forecastWarnings.ts::wallsLine` shows the same numbers and, for equipped Siege short of the city's level, names the next tech that reaches one more level (Machinery for II, Metallurgy for III), unless this hit breaks the Walls. Full cover reads "Level N Walls: Siege does full damage to <City>'s Walls."; partial cover reads "Level N Walls: Siege does full damage only up to level M, so 75% damage to <City>'s Walls." A faction's own name replaces "Walls" (Alpine Redoubt). `BattleForecast::walls` also carries the bar (`hp`, `max_hp`, `expected_damage`, `break_chance`) and the city-assault forecast `walls_hp`, `walls_hp_after`, `walls_break_chance`. Reports and cards name the level reached ("Agra raised its Walls to III", `format.ts::completedText`, `celebrate/moments.ts::wallsTitle`).

- **The Military Engineer retired** (user, 2026-10-22): the unit, its build card, art, upkeep, stacked cover and capture rule are gone, with the AI's Engineer planning.
- **Mongols never have Walls** (rules 57, Sam 2026-11-22: "no walls ever... more thematic"; before, from the Medieval era, user 2026-10-19). No Walls or Upgrade Walls in any era: `data::never_walls(off, faction)` with `data::is_walls_line` (every building whose `building_family` is Walls), read by `available_to_faction_rules`, `faction_excluded_building_at_rules` and `faction_unavailable_reason`, so the Masonry card and the build list do not list Walls for them. A walled city the Mongols capture loses its whole Walls line and its stored level becomes 0 on capture (`rules/battle.rs::capture_city`; Sam chose this on 2026-11-22: "tear them down on capture"); the ablation switch `FactionRule::MongolsNoWalls` (`mongols_no_walls`) turns both off. Greyed reason: `MONGOL_WALLS_REASON` ("The Mongols never build Walls"). Since rules 71 (#456), the Mongols have normal Siege access once Mathematics is known (`rules/siege.rs`; the earlier Medieval Siege gate was removed). Their old half damage to city HP was removed earlier. A rules-54 state upgraded for simulation (`wasm::json::upgrade_from_49`) keeps any Walls a Mongol city already had.
- Roadmap, not built: units laying roads (Engineering) and building Forts (Feudalism).

**Cities shield their garrisons** (Civ 6; user decision 2026-10-03, after playtest 6). One shared
function decides what an attack on a hostile city's tile damages:
`combat::city_tile_defender(city_hp, garrisoned)` (`crates/core/src/combat.rs::city_tile_defender`).
- **City HP > 0:** every attack on the tile (ranged or melee) is aimed at the city: its Walls bar first (halved unless the attacker has Siege), then its HP at full rate.
  Melee retaliation uses the city's own strength:
  `combat::city_defense_for_rules` = 10 + 2 × population + Walls (10; Swiss Alpine Redoubt
  15; none once breached or when Siege covers level I), each line scaled to its owner's era by `data::era_scaled` (approximately x1.00 Ancient, 0.92 Classical,
  0.91 Medieval, 0.92 Renaissance, 0.93 Industrial, 1.02 Machine Age, 1.20 Electronic Age, 1.44 Modern, 1.54 Future (`MELEE_LINE` over `DESIGN_MELEE_LINE`); the argument is the owner's 0-based era,
  public in the view), − (200 − HP)/20, plus the opt-in `frontier-cities`/`wall-masonry` levers. **There
  is no garrison bonus:** the garrison adds nothing to city strength; it is a second layer. A stage
  that takes the city to 0 HP captures only if its overflow also kills the garrison (below).
- **City HP = 0:** ranged fire hits the visible garrison (unit defense: terrain of the city tile,
  fortify, promotion, wounds); a melee attack fights the garrison, and if the garrison dies the
  attacker advances and captures. With no garrison, a melee unit entering captures as before;
  ranged fire at an empty fallen city is held for whoever comes in (next bullet).
- **Bombardment kills population (rules 141, 2026-12-11; `rules/bombard.rs`).** A ranged hit
  (ground shot, held shot released after movement, or air strike) on a hostile city whose
  health is already 0 in the running stage, with no military unit the attacker is at War with on the
  tile (`bombard::garrisoned`), kills `POPULATION_PER_HIT` = 1 population per hit
  (`battle.rs::apply_stage` collects the hits, `bombard::apply` runs after `grant_xp`), but never
  its last (`POPULATION_FLOOR`, #4380, 2026-12-30). The floor holds for every weapon, for all the hits of
  a turn together, for overkill, for capitals and for occupied cities. Destroying a city needs a
  melee unit to capture it and raze it; an original capital can't be razed. The event is
  `Event::CityBombarded { population_lost, population_left }` (`population_lost` is 0 when a shot
  found only the last population), then `cities::settle_territory`. No Gold, no loot, no capture.
  A shot that kills nobody doesn't stop the city's healing or its Walls work (`last_attacked_turn` stays).
  At the floor (`bombard::at_floor`: 0 health, 1 population, nobody inside) an air strike is
  refused with its reason (`air::validate_strike`), because it lands before anyone moves and could
  do nothing. A ground shot stays legal: it waits for a unit that slips in ("Held shots" below). One that finds
  nobody does nothing at all, even to Walls that recovered while the city stayed at 0 HP. No experience (`promotion::city_attack_xp` already gives none
  at 0 HP), so a 0-HP city is no longer free XP or a free target. A melee unit walking in the
  same turn still captures the city whole: held shots only land after movement, and a city
  captured by then takes nothing. A unit inside takes the hits instead (but see "Overkill carries over" below for air strikes). Garrison auto-fire
  (`Automation`) never bombards. Forecast: `BattleForecast::bombard` (`BombardForecast {
  population, population_lost, camp }`). UI: the city banner shows the population
  left as separate ochre pips on the empty health track (`map/siegeMark.ts::drawPopulationNotches`),
  the city card says the city is undefended (`app/src/bombard.ts`; not with another empire's military
  unit inside, which may defend it), the forecast card says
  "Kills 1 population" / "Adds nothing at X" / "Can't hurt X" / "Destroys the camp" (core
  forecasts one hit alone; the app first takes off what your other shots and strikes ordered on that
  city will kill, `bombard.ts::afterOrderedHits`. When your other attacks kill the garrison first,
  `map/warForecast.ts` forecasts the strike on an empty city), and the map cue after the turn
  says "−1 population" (`map/cues.ts`). A city at the floor is left out of the aircraft's target
  list and doesn't count as a shot a unit could take (`bombard.ts::cityAtFloor`). AI: `tactics::bombard_shot_value`
  for ground shooters (not auto-fire), worth nothing at the floor, counting shots already ordered.
  `ai/air.rs` bombs when no own melee can take the city this turn (`captor_near`), never at the
  floor. `production.rs::captor_missing` asks for a unit that can capture when a siege has only
  ranged units, and `ai/cover_fallen.rs` moves a free unit into its own exposed
  0-HP city when an enemy shooter or aircraft can reach it. Timing: a ground shot is held until
  after movement, so an own melee walk-in the same turn captures first; an air strike lands in
  the ranged phase, before movement, so it costs the city population before your unit walks in.
- **Overkill carries over (rules 147, 2026-12-12; `rules/bombard.rs`, `battle.rs::Carry::spill`).**
  An air strike (aircraft only, never a ground shot) on a hostile city at 0 health that kills
  the last defender on the tile with damage to spare, or lands after every defender there is
  already dead this stage, kills 1 population as if the city stood empty, down to the same floor of 1. The city must be at 0 health before the stage: the strike that
  empties its health bar never reaches its people, even with damage left over. The Walls bar
  must also be empty when the strike lands. Recovered Walls leave the garrison exposed but
  stop overkill from reaching the population. `carried_damage` marks the spilling strikes in fight order (cities
  whose garrison is struck directly are walked in a spill-only mode that changes no damage);
  `bombard::apply` counts them only if no military unit hostile to the striker is left on the
  tile once the stage's dead are removed. Cap: 1 population per strike, as for an empty city;
  capitals not spared. The killing strike keeps its XP. `Event::CityBombarded::overkill` is the
  part of `population_lost` that came this way. Forecast: `BattleForecast::spill`
  (`forecast_air_strike`; exact, combat has no roll; counts the strike alone). UI: the strike
  list says "Destroys the garrison · −1 population"
  (`forecastModel.ts::strikeOutcome`), the forecast card adds a "This strike kills the garrison and…" line
  (`forecastWarnings.ts::spillLine`), the turn report says "…to your air strikes spilling past
  its garrison". AI: `ai/air.rs` values a spilling strike like a bombard (40), also for strikes after planned ones kill the garrison or leave damage to spare with them (`spill_population` requires an empty Walls bar and excludes exact kills and the last population); Fighters guard a fallen own city at
  double population weight (`air/coverage.rs::guard_value`) and Air Defence scores
  `FALLEN_AIR_DEFENCE_BONUS` + 20/pop there (`production.rs`). Why: a volley of six Jet Bombers
  on a fallen one-population city spent 1,084 damage on a 32-HP Tank and nothing reached it.
- **Held shots at a fallen city** (Sam, 2026-11-21, RULES_VERSION 47, from his turn-67 Geneva
  siege: five Keshig volleys hit the empty 0-HP city and did nothing, then a Swiss Spearman
  slipped in as garrison and only met the charge; his rule: "1) slip into garrison (with
  support) 2) ranged attack 3) melee attack"; `rules/battle.rs::HeldShot`, `held_city`,
  `release_held_shots`, `rules/movement.rs::movement_round`, `reserves`). A ground unit's shot
  at a hostile city that is at 0 HP with no garrison in the ranged-phase snapshot is not fired
  then: the unit spends its turn as usual and the shot waits. In the first movement round in
  which a military unit of the city's side stands on the tile (a unit slipping in under
  "Reinforcing your own city goes first", or one that arrived in an earlier round), every
  held shot on that city strikes it as a ranged hit at the head of that round's stage, before
  the round's melee hits: aimed at the garrison, shared with supporters as in "Supported
  defence", no retaliation. A held shot is itself an attack on the tile, so a unit stepping in
  under it is a reserve (garrison first, then supporters) even when no melee attacker comes.
  The melee of that round then fights what is left; the volley's and the melee's damage land
  together (the stage is one snapshot), so a garrison the volley kills still gives that
  round's melee its counterattack. If nobody comes in all turn, the held shots land on the
  empty city after movement and bombard it (rules 141, "Bombardment kills population" above):
  each kills 1 population, but never the last; a city
  captured or no longer hostile by then takes nothing. A city razed during movement (a Celtic capture) leaves its held shots with no city: they besiege nothing (`movement.rs::reserves` reads the city with `cities.get`, `held_shot_tests::a_held_shot_whose_city_was_razed_does_not_stop_a_later_relief`) and are dropped. A held shooter counts toward its side's
  force in a rival assault. Aircraft never hold (they return to their hangars after the ranged
  phase). Replaying his tape at rules 47, the five volleys kill the Spearman (29 + 32 + 27 + 27
  + 28) and his Keshig takes Geneva. Since rules 141 the forecast card (`BattleForecast::bombard`) describes the bombardment and notes that a unit moving in first takes the shot.
  Tests: `rules/held_shot_tests.rs`.
- **Overflow on a city tile is per hit** (user decision 2026-10-04, made per hit by the designer
  2026-11-11, RULES_VERSION 27; `rules/battle.rs::carried_damage`, `combat::carried_share`): the
  hits of one stage (the ranged phase, or one movement round) go one by one in resolution order.
  Each is judged against what it hits: against the city's HP it is the hit's damage to the city
  (Walls and Siege included); a hit that kills the city's HP with damage to spare carries on to the
  garrison only its unused share, `floor(direct × leftover / hit_damage)`, where `direct` is what
  the same attacker deals to the garrison itself (its defence, fortification,
  class bonuses such as Melee line against mounted; no Walls), all from the stage snapshot (integer
  math). The old rule pooled the stage's damage and converted the excess by `city_defense /
  garrison_defense`; for a city without supporters that changes the garrison's wound only when the
  hits differ in class or the defences differ from the city's. Later hits in the stage strike
  whatever layer is current (the garrison once the city is at 0 HP), computed against it directly.
  Excess past the garrison's HP is wasted; with supporters, what gets past the city is shared (supported defence, below). A garrison
  stepping out of the city that round is not reached. The garrison's defence takes the same
  terrain, fortification, promotion, wound, and phalanx modifiers as direct
  combat (`combat::Fighter`); a Pikeman on Plains with no modifiers defends at 32.
  **Reporting garrison overflow (#5155).** `Event::Battle::garrison_loss` (omitted when 0 or when
  the garrison is the direct target) records the health each hit on a city took from the garrison
  behind it in `carried_damage`, counting only health the garrison still had in hit order (never
  including supporter damage or separate direct hits such as a city's own shot). In
  `event_visibility::visible_events`, `garrison_loss` is stripped unless the viewer's team owns
  the city or saw its tile, and no garrison id or type is sent. The turn report (`app/src/format.ts`)
  uses one shared city-hit wording across single attacks, combined assaults, capture details and
  ranged volleys ("Your Eagle Warrior dealt 30 to city health and 11 to its garrison, and took 8."),
  replacing "(N carried past 0 health)" when present; when starting city health is unknown or stale
  (`past === 0`), it keeps the plain total and adds "The garrison lost N health." instead. Events
  without the field keep their prior text.
- **The forecast shows the whole fight** (user, 2026-10-19, T187 Lugano; `forecast/assault.rs::forecast_city_assault_with_movement`, `CityAssaultForecast`, surfaced through `GameClient.assault` and the wasm/online `assault` call, never TS rules): one card with the city's HP before and after (once, in the city's own column; health that does not change is one figure, such as "Health 200" when the Walls take the whole hit, on the card and the touch summary; Why? shows your unit's the same way and leaves out the city's row when the Walls take the whole hit (#2696); when Air Defence stops this strike and your other attacks land, the column shows what they leave of the city, its Walls and its garrison, and the headline says “Air Defence stops this strike” and what your other attacks take, #5029; at a city already on 0 HP that column is its garrison, with every pooled attack in its figure and no row in the block, #2682), the garrison's HP after the overflow, in its own bar under the city's, "no damage" when nothing reaches it (`forecastModel.ts::garrisonHealth`, #5029; `AssaultGarrison::carried` is the expected HP lost to the carried part of the hit that empties the city; the garrison is "Spearman garrison" in the headline, the row and the capture line alike, #2180), the chance the city is captured this turn, and your unit's HP, **pooling your attacks that reach the same city this turn, including saved routes** (`AlongsideAttack`). It runs the stages as resolution does (ranged stage, then melee rounds with hits one by one on the city HP, the hit that empties it carrying its unused share to the garrison (`CarriedShare`), a fallen city's garrison taking hits directly), with every attack at its exact damage (rules 103; earlier the primary attacker's and defender's rolls varied over 80-120%). A melee attacker the city's own shot would destroy is left out of that roll. A shot alone never captures (`can_capture` false). Bombardment stops at 1 population (`bombard::population_lost`, #4380), so ranged hits never remove a city from the forecast. Each `AssaultShare.population` counts only the population killed by that hit, even when the city survives. Intercepted strikes get none, and neither do hits that find only the last population. Ground shots held at an already empty 0 HP city count only if melee does not take it first. The forecast uses visible Air Defence and the visible garrison. Hidden Fighters and orders can change the outcome.

  **Melee after a volley (#3889, #3905).** All shots use the same starting strengths. Before each melee round, the forecast recalculates strengths using the remaining city health, population, Walls, visible defenders and attackers wounded by city fire. Even a lone melee unit uses this round's reply when shots are pooled. Enemy XP is hidden. A garrison that gains a level from the volley can heal 20 health and fight more strongly than forecast.
  At the start of each stage, a garrison in a city at 0 health takes hits directly even if the Walls of Constantinople have recovered (`combat::city_tile_defender`). The first defender entering an empty fallen city takes that role for melee. Standing Walls prevent excess air strike damage to a garrison from reaching the population. Against empty ruins, held shots use the population left after air strikes. Melee hits land in ascending unit ID order. The card still lists the selected attack first.
  Attack strength uses the same city modifiers as resolution, including the mounted charge penalty. The first melee round splits one counterattack among its attackers. Capture requires at least one melee attacker to survive it (`combat::Fighter`, `forecast/assault.rs::run`).
  **Air strikes are pooled too (#2106):** an `Order::AirStrike` on the city is passed as an `AlongsideAttack` (the plane's id, mode Ranged; `battlePreview.ts::assaultAlongside`; `strikePlan` adds the charges' routes to an aircraft's own card, so a charge that is blocked or arrives a round later counts as it will resolve, #5091) and fights in the ranged stage from its hangar city (`forecast::aircraft_strike_unit`), at the plane's own share of damage to both the Walls bar and city HP (`city_damage_percent`: half for a Biplane, which now applies to every pooled hit); Walls cut it no further (`wall_damage_percent(.., air)`). A city with an Air Defence stops the lowest-id strike that is not a Stealth Bomber, as `rules::air` does; it is left out of the damage and listed as stopped. `CityAssaultForecast::shares` (`AssaultShare`: unit, kind, `air`, `ranged`, `walls`, `city_hp`, `defenders`, `population`, `intercepted`) gives each pooled attack's expected part, this attack first; the card's assault block lists them after a bold "Each attack —", always shown (a hover card cannot be clicked), in resolution order: air and ranged before melee ("Bomber from Kyoto: −40 Walls", "This Tank: −25 city health", "Archer: −1 population", "Bomber from Kyoto: stopped by Air Defence"; `forecastWarnings.ts::assaultShareLines`, `ForecastCard.tsx::shareLabel`). When the assault captures the city, only a sole melee share says "takes the city". With several melee attacks, the damage shares do not identify the captor. If any melee unit dealt no damage, it may still walk in, so the card says "One of your 3 melee units takes the city" with the actual count. Unused shots and air strikes share a "Not needed" line. If the city holds, melee attacks that deal no damage join it. The list runs as one paragraph at 12 px; on a window 760 px tall or less its "Each attack" heading, the defender's "−N health" and the strength totals (`.bd-total`) give way, while the "N attacks this turn" heading and the "Not needed" item stay, so the largest case (seven attacks with a capture) fits at 1000x600 and 1000x701 (`e2e/city-assault-forecast.spec.ts`, long city name and Alpine Redoubt included; on a window 760 px tall or less, the capture line under an "Each attack" list is hidden when the headline already says "You will capture <city>", `ForecastCard.tsx::repeatsHead`, #2539). The occupation warning names the selected unit only if it is the sole melee attacker or an older host omitted the shares. Otherwise it says "One unit stays as Berea's garrison until Peace." The tile card still names the unit entering the city (`forecastWarnings.ts::occupationLockWarning`). Your column's split under its health line ("−27 city fire, −13 attack"; `forecastModel.ts::healthSplit`) uses your share of a shared counterattack and always sums to the health change shown; when the attack part is 0 the split line is not shown (the health line already says it). Core picks the strongest surviving attacker when the assault breaks the city and the healthiest entrant when the city has already fallen. With pooled attacks the headline speaks for the whole assault ("Your attacks take 100 health from the Walls and 12 from the city."; your unit's loss is in its column), and a shared counterattack that leaves this unit nothing shows no counterattack line. The forecast skips refused orders in `errors[seat]` (`battlePreview.ts::forecastOrders`). An aircraft targeting a locked garrison includes other queued attacks when forecasting a return or destruction. Air Defence stops one eligible strike (`air.md`, "Two strikes on one Air Defence").
- **Phase order:** ranged fire resolves before movement. Its overflow can damage or kill the
  garrison but never captures; a later melee stage can then fight the exposed garrison or walk
  into the emptied city. In a movement round, a combined melee assault can break the city, kill
  the garrison through overflow and capture immediately: the strongest surviving melee attacker
  that fought on that tile this round advances (highest attack strength, then lowest unit id;
  `rules/movement.rs`, "If this very stage broke the city"). Otherwise, when one team's units
  walk into a fallen, empty city together, the eligible melee unit with the most HP takes it;
  among equally healthy units the strongest (`movement.rs::contest_strength`, meeting strength
  with promotions), then the lowest unit id (rules 103; rules 102 and before drew it by seed,
  `purpose::CITY_CAPTURE`, now retired). A round that starts with the city at 0 HP hits its
  garrison directly.
- **Reinforcing your own city goes first** (user decision 2026-10-04, from a turn-107 bounce;
  `rules/movement.rs::reserves`): inside a movement
  round, after steps are declared and classified and before any fight is planned, a plain move
  by a military unit (a ranged one too, since 2026-12-31) into its **owner's** city resolves first when the tile holds no
  military unit and an enemy attack targets that tile this round (a shot held for the fallen
  city counts, "Held shots at a fallen city" above). Per city tile the one that can
  soak the most goes first (`battle::soak`, next bullet; ties to the lowest unit id); the others
  are its supporters (next bullet). The unit moves, pays its
  step, emits `UnitMoved` then `CityReinforced`, and is the garrison for the rest of the round:
  enemy attacks on that tile are reclassified against it. The city's HP still absorbs first and
  overflow reaches the new garrison (it can die, and then the assault captures); at 0 HP the
  attack fights the new garrison as a unit (a melee, not a meeting engagement). Too late if the
  city was captured in an earlier round (the move then fails as before). Owner only: an ally's
  unit gets no priority (the old contest rules apply). No priority for a unit
  an enemy attacks where it stands this round, or when nobody attacks the city (an ordinary
  move). Order-independent: intents are keyed by unit id. UI: the report line "Your Legionary
  reached Keystone Wreck first and held it" (or "...fought as its garrison, but the city fell"),
  `app/src/format.ts`; a tile-card note on your own threatened, ungarrisoned city when a unit is
  selected (`app/src/ui/forecastWarnings.ts::reinforcementNote`); the garrison promise shows only
  when the planned route arrives this turn (hovering your own city draws no route, so
  `map/MapCards.tsx::useMapPreview` (`routeTurnsTo`) plans one for the note), otherwise the note gives the arrival in
  the warning style, tilecard-warn with an alert icon ("Your <Unit> reaches <City> in N turns. Until
  then the city has no garrison."), and the advisor's Support tip skips a unit
  the city fire destroys before it moves (#1647). Tests:
  `rules/reinforcement_tests.rs`, parity in `app/src/test/cityStrike.wasm.test.ts`.
- **Supported defence: the garrison and its supporters share the damage and all fight back; a
  city falls only when all of them are dead** (designer, 2026-11-15, replacing "relief chains in"
  of 2026-11-11, RULES_VERSION 37; `rules/movement.rs::reserves`,
  `rules/battle.rs::carried_damage`, `split_counterattacks`, `soak`). His words: the walls absorb
  first, then the damage is spread among the units supporting the city; "it's basically the same
  result as if you put all the attacking units on one hex and all the defending units on one hex".
  - **Who supports.** All of the owner's military units stepping into their own city, ranged ones
    included since 2026-12-31. A unit can help from the round it can take the final step. If its
    own garrison still holds the tile, it waits beside the city and supports it against later
    assaults that turn (#5126). Arriving later cannot change an earlier hit. A unit an enemy
    attacks where it stands that round gives no support (cut support: pin it), and doesn't keep out
    the enemy that takes the city that round, garrisoned or not (#4604, #4787, `movement.rs::cut_supporters`; `MoveBlocked`
    "an enemy attack kept it out of the city"). If nobody attacks
    the city, it is an ordinary move. Supporters are never claimants of the tile: an enemy's claim
    never bounces them, and they never bounce the enemy's.
  - **Shared damage.** The city's Walls bar (halved unless Siege or an aircraft) and then its HP absorb first, as above. What
    gets past it in a stage is shared among the living defenders: the garrison and every
    supporter. Per hit, in resolution order: a hit of damage B with P of it past the city (all of
    it for a hit on the garrison or on a city already emptied that stage) gives each of the n
    living defenders P / n by integer division, the remainder to the garrison (without one, the
    lowest unit id). Each takes that share of what the same attacker deals
    to it directly, `floor(direct × share / B)` (its defence on the city's terrain, class bonuses;
    a supporter is never fortified), so damage is still judged against the unit type it hits.
    Overkill on one defender is wasted; later hits are shared among those still alive. A garrison
    stepping out of a city with HP is not reached; one leaving a fallen city takes its parting hit
    first (G21) and what gets past it is shared among the supporters. With no supporters this is
    the per-hit overflow above, unchanged.
  - **A unit bought this turn supports its city without an order (rules 95).** A unit bought
    with `BuyItem` appears in step 1, before ranged fire and movement. When the garrison holds the
    city tile it appears on an adjacent tile (`rules/cities.rs::spawn_tile`, one military unit per
    tile) and has no order that turn. If it is a melee-capable land military unit
    (`data::attacks_in_melee`), it is the city's standby for that turn (`rules::bought_standby`):
    in each movement round it gets a free plain step into its city
    (`movement::resolve_movement_with_standby`), and `reserves` keeps that step only if an enemy
    attacks the city tile that round and does not attack the new unit itself. So it shares damage
    like any supporter, backfills a dead garrison, and enters first when ranged fire emptied the
    city before movement. If nobody attacks, the step is dropped: no move, no `MoveBlocked`. A
    supporter that stays beside a living garrison gets no `MoveBlocked` either. Trained units
    appear after combat (phase 6) and units bought on earlier turns are not covered: they support
    a city only when ordered in. Found in a recorded game where a bought Early Tank stood next to
    a city whose wounded garrison an Artillery shot killed, and a melee unit then walked in. Tests:
    `rules/standby_tests.rs`.
  - **Supporters stay where they are.** They take their share on their own tiles and stay there,
    wounded, with `MoveBlocked` "another of your units holds the city" while the garrison lives.
  - **Backfill.** If the garrison dies (or leaves, by a plain step or by attacking out and winning), the supporter left alive that can soak the
    most enters as the new garrison (`UnitMoved`, `CityReinforced`; enemy claimants get
    `MoveBlocked` "the city was reinforced"). Soak (`battle::soak`, designer 2026-11-15: "a
    warrior in the late game might have the most HP, but they can't absorb it") is the unit's HP
    over the damage the worst of the round's attackers deals it (exact since rules 103), on the city's
    terrain, unfortified; ties to the lowest unit id. A full-HP Spearman loses to a 45-HP Rifleman
    against Riflemen. The same ranking picks which unit enters an empty attacked city first
    (the "goes first" bullet above).
  - **Pooled reply.** Every living defender fights back: the city's melee defence while the city
    has HP (the garrison only once the city is at 0 HP, as before), plus each supporter's own
    counterattack against the same strongest melee attacker (its
    defence on the city's terrain, unfortified, class bonuses). The replies are added and split
    among the melee attackers as in "Split counterattack" (even, remainder to the strongest).
    A surviving supporter still shares later hits. Once it has replied, it cannot reply again
    that turn, even if attacked directly or now the garrison. This includes bought supporters.
    A held shot or meeting alone spends no reply. Supporters fight no Battle of their own: their replies show in the attackers'
    `damage_to_attacker`.
  - **Reporting supported defence (#5148).** `Event::Battle` carries two optional fields (omitted
    when 0): `support_shared` (how many supporters took part of that hit in `carried_damage`) and
    `support_reply` (how much of `damage_to_attacker` came from supporters in `split_counterattacks`,
    split the same way across attackers so it never exceeds an attacker's loss). Neither sends a
    supporter's id, type, tile, health or order; anyone who can see the battle receives both numbers.
    In the expanded turn report (`app/src/format.ts`), single attacks, combined assaults, capture
    details and supported ranged volleys add one detail line showing each non-zero part (e.g.
    "1 supporting unit shared the damage. Support dealt 34 of the 69 damage taken."), keeping the
    headline and the defender's "supported <city> from beside it" line unchanged.
  - **Capture.** The city is captured that round only when every supporter is dead, the garrison is
    dead or has left, and a melee attacker took part (the usual captor choice). A supporter killed this way
    counts as a kill for Flower Wars by everyone who hit its city's tile that round.
  - **Historical worked example, before the flat 20% era curve** (`rules/reinforcement_tests.rs::rifleman_worked_example_prints_turn_by_turn`,
    average rolls; these turn counts are not current-curve predictions): a walled size-5 Industrial city with a Rifleman garrison, three enemy
    Riflemen assaulting it. Alone, the garrison falls on turn 2. With three Riflemen supporting
    it every turn, the city holds and the three attackers are dead by turn 3 (under the old rule
    the supporters went in one at a time and the city fell on turn 5). With three more enemy
    Riflemen pinning the supporters, it falls on turn 3.
  - **Forecast.** `forecast/assault.rs::forecast_city_assault_supported` runs the same fight with
    the supporters the caller names (`CityAssaultForecast::supporters`, each `AssaultSupporter`'s
    expected HP and death chance, and `reply`, the attacker's expected share of the pooled
    reply). The attacker cannot see the defender's orders, so the app's card still calls
    `forecast_city_assault_with_movement` without supporters.
  - **UI and advisor (2026-12-02, updated 2027-01-01).** There is no Support button: support is a plain move
    (right-click; on touch, Move or attack, or Move for a ranged unit, then tap) into your own held city. With a military unit
    selected beside your own garrisoned city and an enemy within 3 tiles, the tile card says what
    support does (`forecastWarnings.ts::reinforcementNote`). For a longer march, the note says
    support depends on reaching the last step in time, and only appears if the route can reach
    the city this turn. The report says "supported <city> from beside it" (`CITY_HELD`)
    or "stayed beside <city> and gave no support". A regular order stops after two turns in a row
    without support (#5126). The second report ends with "Needs orders" (`MOVE_BLOCKED_STOP_TURNS`
    in `rules/movement.rs`). Giving support resets the count. Ranged fire alone against a garrisoned city
    and a turn when attacks on the helper cut off all its support both count as turns without support.
    A confirmed route set to stop on a block still asks for orders straight away.
    The advisor suggests support when the AI plans to move a military unit
    from one tile away into its own garrisoned city and an enemy military unit is within 2 tiles
    of the city. The tip skips an order already running or queued. It skips a unit that
    city fire will destroy before it moves (#1647). The defender tip fires when only the garrison holds a city with 2+ enemies within 3 tiles and the
    AI plan builds a melee unit there (`app/src/ui/advisorTips.ts::supportTip,defenderTip`). The
    Guide's combat section has "Supporting a city".
  Tests: `rules/reinforcement_tests.rs` (`supporters_share_*`, `shared_damage_splits_*`,
  `the_backfill_is_*`, `every_supporter_adds_*`, `a_supporter_attacked_*`, `bukhara_t67_*`),
  `forecast.rs::a_supported_assault_shares_the_damage_and_pools_the_reply_as_resolution_does`.
- **Rival assaults on one city: the stronger side walks in** (designer, 2026-11-11, Lucerne: his
  city at 0/200, two empires at war with each other both ordering units in and bouncing every
  turn; `rules/movement.rs::settle_by_force`, `rules/battle.rs::city_force`). When military
  claimants of a city tile all belong to players hostile to its owner and are not all one
  permanent team (**at war with each other or not**: since 2026-11-14, Tara, India and Sparta
  both at war with the Celts but at Peace with each other bounced off an empty city for three
  turns, because the rule had only run for claimants at war with each other), each unit's **force** is the damage its attack would deal to the city's HP at an
  exact damage (no roll), not limited by the HP left (the city may be at 0 HP with no garrison):
  every unit that moved onto the tile this round (melee strength, including a shooter that
  stepped on) and every unit of those players that shot at the tile this turn (ranged
  strength, aircraft included), with the city's current defence, Walls and Siege as in
  resolution. A side is one permanent team (`GameState::same_team`): Alliance partners of other teams and attackers at Peace with each other are separate sides and do not add together, and the stronger walks in. Only a side
  with a melee claimant that can advance (alive, not pinned) can win; a ranged-only side's force
  counts but never captures. It runs after the round's damage, shared with any supporters: it decides
  only who enters once the city is at 0 HP and every defender is dead (or the garrison stepped
  out). The winning side's captor is chosen as for one team; the others stay where they stood
  with `MoveBlocked` "<winner> took the city with force W against your L" (shown even for units
  that fought the garrison). The two attacking sides never fight each other over the city tile
  (the old meeting engagement at an empty 0-HP city between two of its enemies is gone; a unit
  on the owner's side still meets an attacker there as before). An exact tie in force between
  the strongest sides is drawn by seed, turn and tile (rules 51, Sam 2026-11-22: "in that case,
  random"; it used to bounce everyone; `rng::purpose::UNIT_CONTEST`, as for peaceful contests on
  open ground, movement.md): the losers read "<winner> brought equal force (N each) and won the
  draw for the city". The assault forecast does not show rival force yet. Tests:
  `rules/rival_assault_tests.rs`.
- **Garrison moving out the same turn:** during the ranged phase it is still shielded. In a
  movement round where it steps out while an attacker steps in, a city with HP takes the hit and
  the garrison leaves unharmed (no overflow reaches it); at 0 HP it takes a parting hit without fortification (G21).
  A garrison also leaves when it attacks out and wins, because it advances (`movement.rs::may_leave`, #4807).
  Either way, if the city is at 0 HP after the round's fights, a living supporter takes over, and without one an
  enemy melee unit ordered in captures the city that round. If the garrison's step or attack
  fails, it still holds the city. If the garrison and the enemy coming in attack each other and the
  garrison dies, the same applies. They fight that fight alone: its
  damage is never shared with supporters. Barbarians loot a fallen capital only when no garrison is left in it.
- **Civilians in the city** are never targets; on capture they are captured as before.
- **Visibility:** at 0 HP a shot hits
  the empty-looking city instead (`rules/battle.rs::ranged_target`). Melee in movement uses the
  real state.
- **Non-hostile city:** a hostile unit standing in a city the attacker is not at war with gets no
  shield (it is hit as a field unit).
- **City HP regeneration** (changed 2026-10-06, playtest 8.2: "too slowly") ignores the garrison:
  a city below 200 HP regains `data::CITY_HEAL` = **+20 HP** at the end of a turn (10 turns from
  empty to full), unless it took battle damage that turn (`City.last_attacked_turn == state.turn`,
  set in `rules/battle.rs::apply_stage` when a stage deals it damage; battles resolve before
  healing, so a hit on turn T blocks T's heal and T+1 heals again) or an at-war military unit is
  adjacent (`rules/cities.rs::heal_blocked_by_adjacent_enemy`, `heal_cities`; a barbarian never counts against a Celtic city, `rules::is_threat`). It was +5 with
  only the adjacency test. A 0-HP city is not "damaged" by attacks on its garrison, so it heals
  (+20) unless an enemy is adjacent. A fallen city that regains HP shields its garrison again.
  The `city-heal` rules experiment is gone (this is the default). The city card shows "Heals +20 a
  turn · full in N turns" or "Not healing: an enemy military unit is adjacent"
  (`CityDetail.turns_to_heal`, `heal_blocked`), the health tooltip and Guide state the rule, and the attack forecast on a city
  with HP says damaging it stops its heal. The proxies' campaign forecasts (`proxy_playbook/
  campaign.rs::needs_rotation`) project a struck city with no heal and an unstruck one with +20.
- **City-under-attack alerts** (2026-10-08, UI only; no rule changed): `CityDetail.attacked_last_turn`
  (owner-only, absent when false; core `view.rs`) is true when `City.last_attacked_turn
  + 1 == state.turn` and the chronicle does not show the current owner capturing it that turn
  (`view.rs::taken_on`; the captor's own hits are not an attack, #1645), i.e. the city took battle
  damage in the turn that just resolved while its owner already held it, and survives a
  save, unlike the turn report. The app's alerts (`app/src/siege.ts`) also read visible at-war military
  units (scouts excluded): beside the city, or ranged within their range, they can strike it next turn.
  The capture forecast uses the same damage table and strengths as combat with no roll (exact since rules 103); it
  models "0 HP then the garrison then captured", so only a melee unit takes a city.
- **Pursuit:** a unit pursuing a quarry that enters its own city with HP stops beside it, since
  it could only hit the city (`rules/movement.rs::movement_round`). A horse-mounted pursuer stops
  beside the city at 0 HP too, and the report says the target "took shelter in a city" (#4642).
- **Pursuit into an escort (rules 102, #939):** a melee pursuit of a hostile civilian that steps
  onto a tile held by a hostile military unit (its escort, a Scout included) outside a city fights
  that escort under the ordinary combat rules instead of stopping beside it. The civilian is taken
  only if the pursuer wins and also moves in (a contested advance can leave the tile empty); a
  surviving escort keeps it, and the order ends after that one attack (G18; whether or not the
  escort fell, the battle report explains the stop, with no "couldn't reach it" line:
  `Pursuit::fought_escort`). A pursued military unit that joins another stack and a neutral escort
  (a team at Peace) still stop the pursuer. A civilian that steps into a hostile city (escorted or
  not) is sheltered: the pursuer stops beside it, and instead of "couldn't reach it" a `MoveBlocked`
  says "The Swiss Settler took shelter in a city before your Spearman reached it."
  (`Pursuit::sheltered`, `finish_pursuits`; tests in `rules/pursuit_tests.rs`).
Used by `rules/battle.rs::ranged_target`, the melee step classification in
`rules/movement.rs::movement_round`, and `forecast.rs::forecast_attack_mode`. `BattleForecast.garrison`
(`forecast.rs::GarrisonForecast`, omitted when absent) reports the visible garrison and
`shielded`; `forecast::city_attack_target(view, hex)` answers "what does an
attack on this city tile damage" for AI scoring. Client display uses `app/src/combat.ts::cityTileDefender`; WASM behavior checks in `app/src/test/cityStrike.wasm.test.ts`. UI: the forecast note says the short rule, "<City> takes damage first, then its <Unit> garrison." (a melee attacker's card adds "A melee attacker captures if the garrison falls."; the Guide holds how a hit carries over) (`app/src/ui/forecastWarnings.ts::garrisonHeadline`),
the win line says what a win does (`forecastWinLabel`), and the Guide's combat entry explains it.
Split counterattack and overflow in the UI (`app/src/forecastModel.ts::forecastModel`): with
other friendly melee orders on the same defender this turn, the forecast says "2 other units also
attack, so you share the counterattack: 7 health, not 21." (or ": N health." when the pooled share is not smaller) and counts the share in HP, loss and risk.
The city and field forecasts include your military units still following a route from a previous turn
(`battlePreview.ts::forecastOrders`, #5010). A new unit action replaces the route. Cancelling that action
restores the route. A promotion or rename leaves it in place. A refused move, upgrade, Pillage, Siege or Heal
also leaves it in place. Even a refused shot clears it (`rules/units.rs::apply_unit_orders`).
A partner shares the counterattack and counts in the whole fight only if it reaches the target
this turn using its refreshed movement budget (`max_moves`, including applicable road/Railways or Coast
start-of-turn bonuses and queued movement promotions, matching `rules::units::reset_turn`, rather than stale
last-turn `moves_left`). The forecast follows saved steps even beside the target, or plans a path if none is saved
(`battlePreview.ts::reachesThisTurn`, `crates/core/src/view.rs::next_turn_moves`). An exact route
can cross a friendly unit that stays put only if it can land before attacking (`path.ts::crossingFaults`).
The selected attack replaces a march elsewhere. Against a field unit, a route blocked by a friend
attacking from the next tile waits, whether it was an ordinary order or a Shift order. A friend
whose confirmed route steps aside first can leave the tile free. At a city, an adjacent attacker
counts as staying put when another unit plans its route. A blocked Shift route stops. An ordinary
route tries another way around the friend. Only the owner sees which kind of route was saved.
If two attackers need the same first tile, the lower unit ID claims it first, regardless of
which order you gave first. If that unit stays on the tile, a Shift route stops. An ordinary
order tries another route in the same round and counts only if it can still attack this turn.
The city forecast uses the routes and departures to group attacks by movement round. Only the
first melee round draws a counterattack. Later attacks hit the city and garrison as the earlier
round left them.
Against a field unit, only the selected unit's melee row in `CombinedUnitForecast.attacks` establishes its
share. Without that row, including while a reply is pending, the card shows the full cost of attacking alone.
If a visible enemy city fires at the selected melee unit before it fights, the card includes that shot
even when the unit attacks alone. The row's `contact` gives both strengths and the kill chance after
the shot, plus the full counterattack against this unit before sharing. Only two or more sources
attacking the defender get a combined summary. Older hosts that omit `contact` still supply the health
changes. The card omits the strengths and the comparison with the full reply in that case.
When both units deal melee damage to the same field defender or city, the card no longer
says the selected unit waits behind its friend. If the friend holds the first tile, the card
explains that the selected unit takes another route.
At a city the loss is the assault reply (`CityAssaultForecast.reply`) plus this unit's own city fire. Until that
arrives the card says it shows the lone fight ("Until your share is known, this card shows this attack alone."), never a guessed
split. An air strike Air Defence stops shows no Walls line, and the target picker lists a walled city's Walls
apart from its health ("−40 Walls · −20 city health"; a certain result reads "Drops it to 0 health",
`forecastModel.ts::strikeOutcome`). The
city assault card shows the pooled hits, and the garrison's loss in its own bar. The turn report
(`app/src/format.ts::formatEvents`) gives one line per combined assault, named by place, and only
that line says destroyed: "… was destroyed at Tessitura in a combined assault by your 3
Spartan Hoplites. The attackers shared its counterattack: −7 each"; a city taken with its garrison in that round
reads "Tessitura fell to a combined assault by …; its garrison was destroyed and the city
captured." The headline counts only attackers who took damage, omits the counterattack when
none did and leaves each unit's damage in the expanded report.

**City strike** (default on; **walls only** since 2026-10-03, user decision, as in Civ 6): only a
city with Walls fires. Any level counts: Walls, its repeatable upgrades, and the Swiss Alpine
Redoubt (their Walls, `data::wall_tier`). An unwalled city never
fires; its garrison and 200 HP are its only defence, so early rushes can take fresh cities. A
walled city with HP left auto-fires once per ranged phase at the lowest-(HP, id) hostile
military unit within 2 hexes that its team can see (`rules::is_threat`: a **Celtic city never fires at a barbarian**, 2026-11-03; there is no manual city strike, so only the ranged units inside it can shoot one, by order). Forest, Hills and Mountains do not block
the strike; terrain still affects team visibility (fog). It deals no damage to the city and grants
no XP to either side; a city whose Walls are breached (or at 0 HP) stops firing.
One shared function decides it: `combat::city_can_fire(walls, hp)`
(`crates/core/src/combat.rs::city_can_fire`), used by resolution (`rules/battle.rs::resolve_ranged`)
and through `forecast::city_fires` by
`forecast_city_strike` (so `BattleForecast.city_strike` is absent for unwalled cities) and
`city_strike_target`. Unit ranged fire uses `crates/core/src/los.rs::ranged_clear_with_tech`. A ranged unit standing in its own city with any wall tier (`data::wall_tier > 0`) ignores terrain LOS blockers, as the city strike does; it still needs range and team visibility. An unwalled city's garrison and units outside cities use ordinary LOS. City strikes use range and team visibility, with no terrain LOS check. Walls are public in `CityView.walls`. The client uses `app/src/combat.ts::cityCanFire` and `app/src/los.ts::shotBlockReason`.
UI: the 2D map draws a stone ring with towers round a walled city's disc, a little thicker for each Walls level (`app/src/map/plainMap.ts`, 2026-12-31). The city banner ends in the wall level (public through fog since 2026-12-11, `data.ts::wallTierOf`): the Walls icon, followed by Roman numerals II through IX for higher levels (`cityArt.ts::wallTierOf`, `sprites.ts::WALL_TIER_LABEL`; 2026-11-22). Once a city has an Upgrade Walls, the banner adds five small squares after the level, one filled per upgrade built (`sprites.ts::wallPipLayout`, `BannerSpec.wallUpgrades`; own and rival cities, public through fog like the level; none at 0 upgrades; #2103, 2026-12-16); the tile card's Walls row reads "Walls II · 130 of 180 · 2 of 5 upgrades" in the owner's own name for its Walls (Rome's "Castrum II ·…") and drops the count once all 5 are built (the banner's squares say it; #2148), directly above its fire line, and the city panel's Walls bar tip opens with the bar, level and upgrades ("Walls 130 of 180 (level II, 2 of 5 upgrades).") then the repair status or the rule (`format.ts::wallsBarLine`, `wallsBarRule`). Walls under construction are public to every viewer, through fog too (`CityView.walls_building`, like a wonder site), and draw on the 2D map as a dashed ring round the city's disc, outside any Walls that already stand (`map/plainMap.ts`). The Ancient ring's painted footings (`assets/construction/<era>-walls-stage1`) remain only for a town on the 3D map that has no model yet. The city panel and tile card say "Walls: fires at units within 2 tiles" or "No Walls: can't fire" (the Alpine Redoubt for Switzerland; "Can't fire: the Mongols never build Walls"; "0 health: can't fire"; `app/src/format.ts::cityFireStatus`);
the attack forecast notes when the target cannot fire back.
**AI and the city shield** (2026-10-03): projections of committed fire and melee use
`analysis::damage_tile_defender` (`crates/ai/src/analysis.rs`: the stage's damage hits the city
first, then each hit's unused share carries to its garrison, estimated by the defense ratio) in `military.rs::melee_forecast`,
`city_assault.rs::city_assault_succeeds` and proxy v6 `after_volley`. Ganging up is cheaper:
`military.rs::queued_split_forecast` divides a melee forecast's counterattack (and recomputes the
loss chance) by the number of this turn's queued friendly melee orders on the same tile, and
`city_assault_succeeds` splits the defending side's counterattack once among the first round's
attackers, with none in later rounds. `military.rs::best_shot`
(used by `ranged_fire` and `fire_from_holds`) shoots garrisoned cities with HP (it no longer skips
them), scores shots at a shielded tile as capture progress against the city's remaining HP
(`tactics.rs::city_shot_value`, see "Ranged fire" in section 8), and past 0 HP shoots only a fallen empty city it can't take this turn, valued by `tactics::bombard_shot_value` (rules 141; nothing at 1 population; garrison auto-fire never does). `tactics.rs::city_shield` (Full /
MeleeOnly / None) makes a garrison of a city that cannot be broken this turn safe in
`can_defend_at`, `garrison_doomed` and `unit_exposure_key`; when it can be broken, only melee
reaches the garrison. `purchase_defense.rs::city_risk_with` applies hits to the city first and
models a ranged garrison's own shot; `production.rs::buy_emergency_defender` can buy Archers
or Crossbowmen and prefers a shooter while the city has over half its HP, a melee garrison below.
Threatened cities with over half HP prefer a ranged garrison (`military.rs::prefers_ranged_garrison`, used by `defend_cities` and `garrison_cities`). `targets()` keeps its force heuristic (garrison + city/4). Active proxies
(v6/v7/v8 in `proxy_playbook/`) are rule-aware (exposure, volley scoring, capture finishing,
rotation); v2–v5 are retired.

**AI**: all city-fire exposure maths go through `city_fires` (`crates/ai/src/tactics.rs`,
`analysis.rs`, `exploration.rs`, `victory/goals.rs`, `proxy_playbook/`). Walls are valued more when a
rival with a city within 8 hexes is at war with us, has declared any war, or masses 2+ military
within 6 hexes (`development.rs::aggressive_neighbour`, used in `production.rs` Walls score,
`infrastructure_bonus`, and Masonry research), and for the AI when a watched or top
threat (§10, `threat.rs`) can reach the city. Scripted brains without plan routing (no game seat since 2026-12-30) prefer
unwalled cities: a walled city counts 6 hexes farther (`campaign.rs::wartime_campaign_city`,
`WALLED_DETOUR`), and scripted campaigns weight walled targets 1.5x
(`military.rs::campaign_target_for`). AI exposure estimates also use the shared LOS function for
city and ranged-unit fire lanes (`crates/ai/src/tactics.rs::exposure_key,enemy_exposure_key`).
Confirmed scripted routes stop before a newly visible hostile unit or city instead of submitting
an invalid path through it (`crates/ai/src/scripted.rs::unit_order`,
`crates/core/src/rules/units.rs::check_known_path`).

**Capture**: a melee unit dropping an ungarrisoned city to 0 HP captures it, as does a melee unit
that destroys the garrison of a city already at 0 HP (above); ranged alone cannot. A Scout attacks
in melee (`data::attacks_in_melee`) and can capture an empty city at 0 health, or one its attack
brings to 0. Capture halves
the city's population, rounded down (min 1; rules 31, designer 2026-11-13; a city coming home to its founder keeps it all; a melee attack's forecast on a city you founded says "If you take it, X keeps its full population (you founded it)." in gilt, or folds it into the capture line ("X is captured this turn, with its full population.") when the pooled assault takes it this turn; the report reads "You retook X from Y with its full population" and the moment card "Retaken from Y", `forecastWarnings.ts::homecomingLine`, `format.ts` `CityCaptured`, #2105), clears production, loses capital status, starts 6 turns of zero
output (`battle.rs::capture_city` sets `resistance = CAPTURE_RESISTANCE_TURNS` on every capture, a city coming home to its founder included), and gives the captor the city's tiles and their improvements at once, so a retaken city's territory returns the same turn and its yields when resistance ends (the Guide and the city-lost card say so). Celts is the exception: capture sacks and burns the city (**unless it is an original capital — rules 160, #2044 — or the Celtic captor founded it: a city you founded comes home intact when you retake it, and any original capital is kept through the ordinary capture path with no sack Gold, no camp and no `CityRazed`; designer, 2026-11-14, Celts game turn 156: "if i take back my own city it shouldn't be razed". Any other city founded by someone else, a teammate included, is still sacked.** `battle.rs::capture_city` checks `!c.original_capital && c.founder != captor`; `forecast.rs` shows no `sack_gold` for either; `CityView::founder` is public and the AI's `sack_gold_value`/`Planner::sacks_city` value such captures as kept cities), releases its owned tiles, and transfers
**60 Gold per population of the city, nothing else** to the Celts (`economy::SACK_GOLD_PER_POPULATION`,
`economy::celts_sack_gold(population)`; the victim's treasury is not touched; designer, 2026-11-03: "simplify the gold
capture... that explanation in the rules is too complicated"), and raises a warband camp: one rite camp
(§7, wild camps) on a free tile within 3 of the ruins, first in the territory of a Celtic city with no camp yet, then
nearest (`barbarians::raise_sack_camp`). A sack takes no technology (the 2026-10-23 steal was removed 2026-11-03: it
fired in 0 of 2 sacks in the designer's 8.9.25 game and 12% of AI Celtic sacks). The 60 Gold value doubles the previous fixed sack payout (designer review, 2026-11-06).
`CityRazed` carries public `sack_gold` and `camp`. A single melee attack has `BattleForecast::sack_gold`.
With a melee attempt, `CityAssaultForecast::sack_gold` uses the population left after queued ground shots
and aircraft strikes in ID order, accounting for held shots, interception, garrison shielding and air overkill.
The pool replaces the single amount for every land selection. A city destroyed first or a ranged-only pool has
no amount. The card states the reward conditionally unless capture is certain. With `CeltsSack` off it burns
for zero and shows no reward. With `CeltsNoKeep` off the city is kept. The advisor and lone-shot explanation
use the same burn conditions. A burnt city needs no occupation warning or upkeep.
`event_visibility.rs` no longer strips `sack_gold` (the
ordered Raze's 10 per population is public math too); there is no optional sack order. Capture through a garrison uses the same path, so the sack, Swiss bounty and resistance all apply unchanged. A
Sparta capture fully heals its melee units (`UnitClass::Melee`) within two hexes (`crates/core/src/rules/battle.rs::capture_city`).

**Greece Captive (Athens, 2026-11-06; updated rules 87, #731):** when an empire captures a city Athens owns at that instant, the captor gains one free technology to choose **only if Athens knows at least one researchable technology the captor does not yet know** (`battle::greece_captive_techs`, `greece_captive_available`). The pick is restricted to technologies Athens knew at capture (`Player::free_techs_pool`; cleared if an unrestricted broadcast arrives or when spent/pruned by natural research via `actions::prune_free_techs`). The free-tech prompt names the captured city as its source (`Player::free_techs_captured`, `FreeTechsView::captured`; a broadcast clears it). No Lyceum is required and even a Celtic capture that immediately sacks the city earns it. The captor can earn this once for that city; `City::greece_captive_paid` records paid empires across later changes of hands. Athens and its teammates gain nothing for taking it. The grant uses `Player::free_techs_pending += 1` (capped by remaining pool size) and `free_techs_from = Athens`; `Action::ChooseFreeTechs` spends it under the same prerequisite gate and persistent prompt as Share the Learning (`rules/actions.rs::free_tech_choices`, `eras::learn`). `AthensCityCaptured` is public and the report names the city and free technology. `CityView::greece_captive_tech` tells a rival whether its capture still pays; Athens sees the risk on its own city card. `FactionRule::AthensGreeceCaptive` turns the reward off for ablation. The AI's `greece_captive_attack` and `greece_captive_defend` genes value the research gain in city targeting, campaigns, and Athens’s hold decision (`ai/victory.rs`, `plan.rs`, `army_commit.rs`).

**Original-capital VP is held (Sam, 2026-11-22, via the Fable review; rules 50; updated rules 160, #2044):** an empire scores `scoring::CAPITAL_VP` (1) for each rival original capital it **holds now**: a city with `City::original_capital` whose founder is on another team (`scoring::capitals_held`, read by `scoring::vp` as `VpSource::CapitalTaken { capital }`; the variant keeps its old name). The point moves with the city: whoever owns the city that turn has it unless it is occupied, a recapture by anyone (a third empire, the founder or a teammate of the founder) takes it away the same turn. Ranged fire can't destroy a capital (#4380). Taking it again scores it again. The founder and its teammates never score their own capital. Capturing does not score in `rules/battle.rs::capture_city` any more: end-of-turn scoring compares the holders at the start of the turn (`scoring::capital_holders`; barbarians never hold one) with the holders now and reports `Event::CapitalLost { player, capital, name }` for the old holder, then `Event::CapitalTaken { captor, capital, name }` for the new one (`scoring::check_capitals`, before `check_victory`), both public. Because team VP is counted live, losing the point can break a victory hold the same turn (`update_vp_holds`). **Original capitals cannot be razed by any empire, including the Celts (rules 160, #2044):** `Order::Raze { razing: true }` is refused on any `City::original_capital`, and `rules/battle.rs::capture_city`'s Celtic auto-sack applies only to non-capital cities (`!original_capital`)—the Celts keep a captured rival original capital via normal capture (no sack Gold, no warband camp) and must hold it for its 1 VP like every other empire. Permanent `CapitalSacked` VP / `Player::capitals_sacked` are removed. `PlayerPublic::capitals_taken` is the list of capitals held now (names included), so the ledger and the map star (hollow while you hold it) read it directly. The capitals victory (`holds_own_capital`) is unchanged. The AI: `victory.rs::capital_capture_vp` reads the held point.

**Raze toggle (2026-10-25 playtest 8.9.11; 2026-10-31 rule; updated to gradual 1-pop/turn toggle in rules 151, #1708):** any empire may toggle `Order::Raze { city, razing }` on a city it holds but did not found (an occupied one needs a garrison and War with its legal owner, see below) (`orders.rs::Raze`, `rules/cities.rs::check_order,apply_order`). Turning Raze on sets `City::razing = true` (exposed publicly on `CityView::razing` and remembered in `CityMemory::razing` so any empire with sight sees the countdown); turning it off clears `City::razing` and stops further loss without restoring lost population. While `razing` is active, the city's growth/starvation phase is paused (`rules/cities.rs::process_cities`), while Production still runs on surviving turns. Each turn's gradual raze tick (`rules/cities.rs::process_razing`) resolves **after** combat, captures and Byzantine city purchases and **before** diplomacy (`rules/mod.rs::resolve_turn`). A city retaken, freed or bought that turn clears `razing` with no population loss or reward. Peace also clears it, whether the city goes home or is kept, but only after that turn's population loss and reward. Otherwise, each active city loses 1 population and pays `data::RAZE_GOLD_PER_POP` (10 Gold per population removed; the Inca receive 10 Food in the nearest unoccupied city they are not razing), emitting public `Event::CityRazeTick` while population remains. When population reaches 0, the city is destroyed (`Event::CityRazed { ordered: true }`), releasing all its tiles, clearing their improvements and landmarks (destroying world wonders and great-deed buildings), freeing occupation locks, and destroying any remaining based aircraft (tile units follow normal movement rules; aircraft may rebase out before the final tick). Original capitals cannot be razed by any empire, including the Celts (rules 160, #2044; supersedes the 2026-11-01 ruling). The owner's `raze_blocker` refuses founded cities, original capitals (`"{name} is an original capital and cannot be razed"`), and first-turn captures (turning Raze off is always allowed while `razing` is on). An ordered raze does not count as another capture in the postgame taken count. The AI (`production::plan_raze`, `raze::raze_by_value`, `raze::held_vp_at_city`) evaluates gradual 1-pop/turn razing, recapture-before-payout risk, and toggle-off recovery by value (§10, "Raze and buys"). Only a city on its final raze turn is skipped by the Choose production queue (`app/src/ui/forecastWarnings.ts::idleCitiesNeedingProduction`, `app/src/razeLosses.ts::isRazingFinalTurn`). The Celts keep their automatic capture sack of population × 60 Gold and a warband camp on captured non-capital cities.

**Capture is occupation** (`diplomacy.md` "Limited wars"): a captured city is occupied, not owned. Only its first capture in a War halves the population, no disposition is chosen, and the lock ends at Peace. Its occupier can raze it (#4196; user, 2026-12-30): from the turn after capture, 1 population and 10 Gold a turn (for the Inca, 10 Food in their nearest city that is neither occupied nor being razed). Razing needs a military garrison in the city and War with the legal owner (`limited_wars::raze_refusal`); original capitals and cities you founded stay refused. The tick keeps its place after combat, so a city freed, retaken, returned by `occupation::return_unrelieved` or left without a garrison that turn doesn't burn. Peace clears `razing` whether the city is ceded or goes home; the turn's tick comes before diplomacy, so the turn Peace is signed still costs 1 population, and a city that burns down that turn makes an open offer lapse. At 0 population `process_razing` records the conquest (`note_destroyed`), and the garrison that held the city is awake and free (`occupation::release_garrison`). `Event::CityRazed { occupied: true, from }` names the legal owner, who is also told of every `CityRazeTick`.

**Capture ends the orders aimed at the city (2026-10-07, playtest 8.4 turn 31).** When a city
changes hands (not sacked), every unit of the captor's team or an ally whose goto or confirmed route
targets that city tile, other than units standing on it, loses goto, route, `path_stop_on_block`,
`blocked_turns` and `attack_target`, and gets `needs_orders`, so it returns to the order cycle with no
"move into this city" arrow. This happens at the moment of capture, so a unit still marching in a
later round of the same turn stops too. Rivals at War with the captor keep their orders (the city
is still hostile to them). A pursuer also gets `needs_orders` when its team captures the target or
fights in the battle that destroys it (`movement.rs::void_pursuit`). See Pursuit for other losses.
An attack on a Peace unit still just becomes an ordinary move (it is reported, not voided). Code:
`rules/battle.rs::end_orders_into_city` .

**Fortify/heal**: +3 fortify/turn to +6 max, cleared by any move/attack. Heal: 20 HP/turn in own
territory, 10 in the field (rules 120: Replaceable Parts adds 5 in the field and Mass Mobilisation 10 in own territory, each its own breakdown line; in Industry Penicillin gives both and those two give neither, rules 184); barbarians heal 10 a turn only when they do not act and stand within 1 of a camp, or by pillaging a Farm or Pasture (`barbarians::resting_heal`, `RETREAT_HP`; `barbarians.md`). Spartan units rest-heal at these normal rates too (`rules/units.rs::resting_heal`; designer, 2026-11-06); Spartan melee units no longer heal from unit kills (rules 165, #2303), keeping only the full heal within two hexes on city capture above. Closed foreign land heals 0.

**Promotions**: automatic rank levels (`rules/promotion.rs`) plus **3-tier A/B veteran specializations** for ground combat units (rules 122, #1014, #1171). Ordinarily 5 levels, each +10% of base melee/ranged strength; XP from fights (ratio-based, capped at 8; Ballistics adds 1 for each shot a non-aircraft ranged unit fires at a unit, rules 120, `promotion::unit_fight_xp_with`) and city attacks (3, or 10 for the kill). Crossing a level threshold in `promotion::grant_xp` automatically restores up to `PROMOTION_HEAL_HP` (+20 HP per level gained, capped at 100) during turn resolution before the next turn starts, and emits `Event::UnitPromoted { .., healed }` (rules 122, #1171). All Sparta military spawn at level 1, gain XP 50% faster (rounded up after the ordinary XP calculation), and alone may reach level 6, Spartan Veteran, at 318 XP (`promotion::IRON_GUARD_XP`). This applies to Spartan Hoplites once, not as a second strength bonus (`game.rs::spawn_unit`, `rules/promotion.rs::threshold_for,combat_xp,level_for`). Combat units (`Melee`, `Ranged`, `Mounted`, and since rules 146 `Air`; excluding Scouts and civilians) also unlock a binary A/B specialization at each of their first 3 levels (`MAX_VETERAN_TIERS = 3`, `promotion::tier_choices`):
- **Melee:** Tier 1 *Bulwark* (+15% defense) vs *Shock* (+15% attack vs units); Tier 2 *Hold the Line* (+15% defense in Hills, Forest, or cities) vs *Breacher* (+20% attack vs cities); Tier 3 *Stalwart* (+10 rest healing per turn) vs *Vanguard* (+1 movement).
- **Ranged:** Tier 1 *Volley* (+15% ranged attack vs units) vs *Siegecraft* (+20% ranged attack vs cities); Tier 2 *Overwatch* (+15% defense) vs *Deadeye* (+15% ranged attack vs wounded units); Tier 3 *Field Battery* (+1 movement) vs *Bombardment* (+15% ranged attack).
- **Mounted:** Tier 1 *Charge* (+15% attack vs units) vs *Raider* (+1 movement); Tier 2 *Heavy Armour* (+15% defense) vs *Breakthrough* (+20% attack vs cities); Tier 3 *Pursuit* (+25% attack vs wounded units, rules 168) vs *Outflank* (+15% attack).
- **Air (rules 146, one ladder for every aircraft, so a Biplane's perks serve the Fighter or Bomber it becomes):** Tier 1 *Dogfighter* (+15% in interceptions) vs *Dive Bomber* (+15% strike vs units); Tier 2 *Precision Bombing* (+20% strike vs cities) vs *Ground Crew* (+10 healing per turn in its hangar, `GROUND_CREW_HEAL`, a line in `air::resting_heal`); Tier 3 *Ace* (+15% in interceptions) vs *Pathfinder* (+15% strike). An air duel is an aircraft's melee fight (an interception by a Fighter or an Air Defence), so the duel perks add to its attack as the striker and to its defence as the interceptor; a strike is a shot. Details in `air.md`.

Choosing a specialization via `Order::PromoteUnit { unit, perk }` is a free action (does not consume the unit's turn and can be queued alongside a normal unit action), immediately adds +1 movement if the perk grants movement (`Vanguard`, `FieldBattery`, `Raider`), emits `Event::UnitSpecialized`, and persists across unit upgrades (`Unit::promotions`). Perk combat modifiers apply in `rules/battle.rs` and `forecast.rs`/`forecast/assault.rs` as explicit breakdown lines. **Battle record and earned names (rules 142, #1543, `rules/battle_record.rs`).** Every land and sea unit (`GameState::units`; since rules 146 aircraft keep the same record in `Aircraft::record`, see `air.md`) keeps `Unit::record` (`BattleRecord`: `battles`, `kills`, `cities`, `site`, `city_site`), filled from the turn's own events at the end of `resolve_turn` and the tactical resolver (`battle_record::record`): each `Event::Battle` counts one battle for an attacking unit and for a defending unit (a city attacker or defender counts nothing) and sets `site` to the battle tile; the attacker gains a kill when the defending unit ends at 0 health, the defender when a unit attacker does (a shot at a city, bombardment included, counts one battle and no kill; `CityBombarded` is never read, so a bombarded city is not a city taken); each `Event::CityCaptured` credits every military unit of the captor standing in the city (`cities`, `city_site`). Owners see it as `UnitView::record`. When a ground combat unit chooses its 3rd specialization and has no name yet, it earns a name from that record (`battle_record::earned_name`, zero RNG): its people's epithet for its best-known deed (`NameDeed`: took a city > destroyed `SLAYER_KILLS` (3) or more enemy units > held its ground; e.g. Rome Eagles / Thunderbolts / Ironsides, `battle_record::epithets`) plus " of " and the city nearest the city it last took, else its last battle, else where it stands (ties to the lower city id), chosen only among cities the owner knows: its own team's cities under their current names, any other city only through the owner's tile memory under its remembered name (`battle_record::nearest_city`), so a name never reveals a city in fog the owner has not seen; with none known the place is "the Frontier"; a name over 32 characters drops the place; a second unit of the same empire earning an identical name gets II, III and so on. `Event::UnitNamed {unit, owner, unit_kind, name, deed, place, at}` (owner's team only) announces it; the earlier numbered stock titles (rules 118) are gone, and names already given keep. Owners may rename any level 3+ ground combat unit or based aircraft via `Order::RenameUnit { unit, name }` as a free action (max 32 Unicode scalar values, trimmed, control and invisible/bidi formatting characters rejected); names persist across upgrades, appear only where the unit is visible (`UnitView::name`, or team-visible `AircraftView::name`, though only the owner may rename it), and are recorded on `Event::UnitDestroyed` (`unit_name`) when a named veteran falls. In the app, the promotion popup's third-perk step says "This promotion names the unit after its battles." (no field: `ui/PromotionModal.tsx`); the next turn a held naming ceremony card (`celebrate/naming.ts`, `celebrate/NamingCeremony.tsx`, played in the moment lane like the unit intro, with the major sting) shows the unit's miniature, the name on a vellum ribbon that unfurls (still with reduced motion or animations off), the deed sentence (`battleRecord.ts::deedStory`), the record as tally marks (`ui/TallyMarks.tsx`: a sword per battle, a snapped spear per enemy destroyed, a tower per city taken; three rows capped at 12 marks then "+N", "None yet" for an empty row, stamping in one by one unless motion is reduced), Rename (queues `RenameUnit`) and Continue (Return; selects the unit on the map); a rename queued this turn shows at once on the unit card and on its map ribbon (`map/MapCanvas.tsx` draws the queued name for own units); the unit card shows the record under the perks as tally marks, each kind with its count in words beside it, at most 6 marks per kind (`ui/UnitPanel.tsx`, `ui/TallyMarks.tsx::RecordTally`; `battleRecord.ts::tallyLabel` supplies the words, and `recordLine` is the text-only form), and the turn report says "earned its name"; at close zoom a named veteran wears its name on a vellum ribbon under its base (`map/sprites.ts::drawVeteranName`; a name new since the last view unfurls once when first drawn, `map/ribbonUnfurl.ts`), any owner's, wherever the unit is visible and neither a city banner nor another unit would be covered by it (the selected or hovered veteran shows its name even over a neighbouring unit; a city banner still hides it). The advisor's `renameVeteran` lesson (`ui/advisorDiscovery.ts`) covers only a level 3+ veteran with no name and no `PromoteUnit` queued for it this turn.

**Zone of control**: no named mechanic; pathing avoids hostiles when routing.

The Inca take a Swiss capture bounty as Food in their nearest unoccupied city after transfer. Switzerland loses the same amount of Gold.
