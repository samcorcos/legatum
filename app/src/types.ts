// Mirrors the JSON the Rust core produces (crates/core/src/{types,view,orders,events,forecast,
// economy,state}.rs). serde conventions: snake_case fields, unit-like enums as strings, Order and
// Event tagged by "type", ProductionItem and Defender tagged by "kind", ids as plain numbers,
// tuples as 2-element arrays, 64-bit seeds and hashes as decimal strings.

export type PlayerId = number;
export type TeamId = number;
export type UnitId = number;
export type CityId = number;

export interface Hex {
  q: number;
  r: number;
}

export type Terrain =
  | 'Ocean'
  | 'Coast'
  | 'Grassland'
  | 'Plains'
  | 'Forest'
  | 'Hills'
  | 'Desert'
  | 'Tundra'
  | 'Mountains';

export type Faction = 'Switzerland' | 'India' | 'Byzantium' | 'Germany' | 'Celts' | 'Mongols' | 'Sparta' | 'Athens' | 'Aztecs' | 'Egypt' | 'Rome' | 'Russia' | 'Inca' | 'Mali';
export type UnitKind =
  | 'Scout' | 'Settler' | 'Spearman' | 'Archer' | 'Pikeman' | 'Crossbowman' | 'Musketman'
  | 'Horseman' | 'Knight' | 'Cavalry' | 'Tank' | 'AutonomousArmour'
  | 'Rifleman' | 'Infantry' | 'HunterKiller' | 'StealthFighter' | 'StealthBomber'
  | 'FieldCannon' | 'Artillery' | 'CombatDrone'
  | 'Fighter' | 'Bomber'
  | 'Phalangite' | 'CompositeArcher' | 'Cataphract' | 'Arquebusier' | 'Cuirassier'
  | 'TrenchInfantry' | 'Howitzer' | 'EarlyTank' | 'Biplane'
  | 'MechanisedInfantry' | 'MainBattleTank' | 'RocketArtillery' | 'JetFighter' | 'JetBomber';
/** A military unit's class (core `UnitClass`): melee beats mounted, ranged beats melee, mounted beats ranged. */
export type UnitClass = 'Melee' | 'Ranged' | 'Mounted' | 'Air';
/** A unit's battle record (core `state::BattleRecord`); zero counts are omitted. */
export interface BattleRecord { battles?: number; kills?: number; cities?: number; site?: Hex | null; city_site?: Hex | null }
/** The deed an earned name honours (core `battle_record::NameDeed`). */
export type NameDeed = 'TookCity' | 'Destroyed' | 'HeldGround';
export type VeteranPerk =
  | 'Bulwark' | 'Shock' | 'HoldTheLine' | 'Breacher' | 'Stalwart' | 'Vanguard'
  | 'Volley' | 'Siegecraft' | 'Overwatch' | 'Deadeye' | 'FieldBattery' | 'Bombardment'
  | 'Charge' | 'Raider' | 'HeavyArmour' | 'Breakthrough' | 'Pursuit' | 'Outflank'
  | 'Dogfighter' | 'DiveBomber' | 'PrecisionBombing' | 'GroundCrew' | 'Ace' | 'Pathfinder';

export interface PendingPromotion {
  unit: UnitId;
  perk: VeteranPerk;
}
export type AttackMode = 'Melee' | 'Ranged';
/** Core `forecast::AlongsideAttack`: another of your units already ordered to attack the same tile this turn. */
export interface AlongsideAttack { unit: number; mode: AttackMode }
export interface AssaultMovement {
  routes: { unit: number; path: Hex[] }[];
  departing: number[];
}
/** Core `forecast::AssaultGarrison`: the garrison's share of the combined assault. */
interface AssaultGarrison {
  unit: number;
  owner: number;
  kind: UnitKind;
  hp: number;
  /** Expected HP left after this turn's attacks. */
  hp_after: number;
  /** 0-100: chance the garrison is destroyed. */
  destroyed_chance: number;
  /** Expected HP the garrison loses to the carried part of the hit that empties the city's HP (core `combat::carried_share`). */
  carried?: number;
}
/**
 * Core `forecast::CityAssaultForecast`: the whole fight at an enemy city, the city and its garrison
 * together, with every attack you have queued on it this turn (damage pooled by stage, excess reaching
 * the garrison). Numbers come from core; the card only words them.
 */
export interface CityAssaultForecast {
  liberated_to?: PlayerId;
  garrison_at_risk?: boolean;
  /** Gold if melee takes the city after ranged fire. Older hosts omit this. */
  sack_gold?: number;
  /** Attacks pooled, this one included. */
  attacks: number;
  city_hp: number;
  city_hp_after: number;
  /** The Walls bar before and expected after, and the 0-100 chance the attacks break it (breakable Walls). */
  walls_hp?: number;
  walls_hp_after?: number;
  walls_break_chance?: number;
  garrison?: AssaultGarrison | null;
  /** Core `forecast::AssaultSupporter`: units of the city's owner assumed to be ordered into it (supported defence); empty unless named. */
  supporters?: { unit: number; kind: UnitKind; hp: number; hp_after: number; destroyed_chance: number }[];
  /** Expected damage this attacker takes from the pooled counterattack of every defender. */
  reply?: number;
  reply_attackers?: number;
  /** 0-100: chance the city is captured this turn; 0 when no melee attack is queued. */
  capture_chance: number;
  /** A melee attack is among the pooled ones. */
  can_capture: boolean;
  /** Core `forecast::AssaultShare`: each pooled attack's part, this one first (#2106). */
  shares?: AssaultShare[];
}
/** One attack's part in a city assault: what it takes off the Walls, the city's health and the defenders behind them. */
export interface AssaultShare {
  unit: number;
  kind: UnitKind;
  /** An air strike from a hangar. */
  air?: boolean;
  ranged: boolean;
  walls: number;
  city_hp: number;
  defenders?: number;
  /** This hit counted toward the garrison kill. */
  garrison_kill?: boolean;
  /** Population killed by this hit. Omitted at zero or on older hosts. */
  population?: number;
  /** The city's Air Defence stops this strike: it deals nothing. */
  intercepted?: boolean;
}
export type CombinedAttackKind = 'Air' | 'Ranged' | 'Melee';
export interface CombinedAttackInput {
  unit: number;
  kind: CombinedAttackKind;
  /** Confirmed movement waypoints for a queued MoveUnitPath melee order. */
  path?: Hex[];
}
export interface CombinedAttacker {
  unit: number;
  kind: UnitKind;
  attack_kind: CombinedAttackKind;
  hp: number;
  damage_to_defender: number;
  damage_to_attacker: number;
  damage_before_contact?: number;
  /** Duel at melee contact, before sharing the reply. Absent for older hosts and units that do not fight. */
  contact?: {
    attacker_strength: Breakdown;
    defender_strength: Breakdown;
    defender_hp: number;
    win_chance: number;
    full_reply: number;
  };
  killed_before_contact?: boolean;
  skipped_after_lethal_volley?: boolean;
}
export interface CombinedCityFire {
  city: number;
  city_name: string;
  damage: number;
}
/** Wave-based combined forecast against a visible hostile field unit (core `forecast_combined_attack`). */
export interface CombinedUnitForecast {
  defender: number;
  defender_owner: number;
  defender_kind: UnitKind;
  defender_hp: number;
  hp_after_ranged: number;
  hp_after: number;
  ranged_damage: number;
  city_fire_damage: number;
  melee_damage: number;
  killed_in_ranged: boolean;
  killed: boolean;
  total_reply: number;
  attacks: CombinedAttacker[];
  city_fire?: CombinedCityFire[];
}
export type BuildingKind =
  | 'RiceStorehouse'
  | 'Granary'
  | 'Workshop'
  | 'Market'
  | 'Library'
  | 'Walls'
  | 'Mill'
  | 'Forge'
  | 'Agoge'
  | 'University'
  | 'Bank'
  | 'Factory'
  | 'UpgradeWalls'
  | 'GreatLibrary'
  | 'MaribDam'
  | 'GrandCanal'
  | 'HighlandParkFordPlant'
  | 'Fab18'
  | 'SuezCanal'
  | 'VenetianArsenal'
  | 'ResearchLab'
  | 'YamRelayStation'
  | 'ImperialDiwan'
  | 'Roadworks'
  | 'StockExchange'
  | 'Supermarket'
  | 'AirDefence'
  | 'WallsOfConstantinople'
  | 'BletchleyPark'
  | 'KennedySpaceCenter'
  | 'FertilizerWorks'
  | 'HaberBoschPlant'
  | 'MunitionsWorks'
  | 'ChipFab';

/** One manufactured strategic material in Industry (Beta). */
export type ManufacturedGood = 'Steel' | 'Munitions' | 'Machines' | 'Microchips';

/** A material a build, purchase, upgrade or Siege can cost: a strategic resource or a good made from them. */
export type SupplyKind = Resource | ManufacturedGood;
/** Declaration order is research order: five or six per era, nine eras (core `eras::TECHS`). `Cannonry` is the
 * Industrial-era "Ballistics". */
export type TechId =
  | 'Irrigation'
  | 'BronzeWorking'
  | 'Masonry'
  | 'Sailing'
  | 'Currency'
  | 'Writing'
  | 'Mathematics'
  | 'Engineering'
  | 'Mining'
  | 'IronWorking'
  | 'Horsemanship'
  | 'CodeOfLaws'
  | 'Philosophy'
  | 'Feudalism'
  | 'Machinery'
  | 'Guilds'
  | 'Chivalry'
  | 'Education'
  | 'CropRotation'
  | 'Gunpowder'
  | 'PikeAndShot'
  | 'Metallurgy'
  | 'MilitaryEngineering'
  | 'Banking'
  | 'PrintingPress'
  | 'ScientificMethod'
  | 'Rifling'
  | 'MilitaryScience'
  | 'Cannonry'
  | 'Industrialization'
  | 'SteamPower'
  | 'Railways'
  | 'ReplaceableParts'
  | 'Combustion'
  | 'Automobile'
  | 'Steel'
  | 'AssemblyLine'
  | 'Flight'
  | 'Electricity'
  | 'MassMobilisation'
  | 'Penicillin'
  | 'Rocketry'
  | 'ArmouredWarfare'
  | 'AirPower'
  | 'Electronics'
  | 'Refrigeration'
  | 'MechanisedWarfare'
  | 'CompositeArmour'
  | 'Semiconductors'
  | 'GuidedMissiles'
  | 'JetEngines'
  | 'GreenRevolution'
  | 'AutonomousSystems'
  | 'Robotics'
  | 'FusionPower'
  | 'StealthTechnology'
  | 'RecursiveAi';
export type CityFocus = 'Balanced' | 'Growth' | 'Production';

export type ProductionItem =
  | { kind: 'Unit'; unit: UnitKind }
  | { kind: 'Building'; building: BuildingKind }
  | { kind: 'Wonder'; building: BuildingKind; tile: Hex }
  | { kind: 'Project'; project: 'Gold' | 'Science' | 'Food' | 'Grow' }
  /** Improve one owned, worked tile (core `improvements`). */
  | { kind: 'Improvement'; improvement: ImprovementKind; tile: Hex };

/** A tile improvement (core `ImprovementKind`); it upgrades by itself with technology. */
export type ImprovementKind = 'Farm' | 'Pasture' | 'Quarry' | 'Mine' | 'LumberMill' | 'Aquaculture' | 'FishingBoats' | 'SaltpetreWorks' | 'OilWell' | 'QuartzMine';

export interface Yields {
  food: number;
  production: number;
  gold: number;
  science: number;
}

/** A number with the parts that make it up. `parts` are [label, amount] pairs. */
export interface Breakdown {
  total: number;
  parts: [string, number][];
}

export interface YieldSource {
  label: string;
  yields: Yields;
  /** What the city's Science is converted into. */
  conversion?: boolean;
}

export interface CityYields {
  total: Yields;
  sources: YieldSource[];
  worked: Hex[];
  /** Read-only priorities derived from the build and population. */
  focus: CityFocus;
  focus_reason: string;
}

// ---- view.rs ----

export type Wonder = 'MountFuji' | 'VictoriaFalls' | 'GrandCanyon' | 'GiantsCauseway' |
  'Uluru' | 'HaLongBay' | 'IguazuFalls' | 'GreatBarrierReef';

export interface TileView {
  explored: boolean;
  visible: boolean;
  terrain: Terrain | null;
  ruin: boolean;
  wonder?: Wonder | null;
  /** Public built world wonder or capturable goal building on this exact tile. */
  landmark?: { building: BuildingKind; city: CityId; of: PlayerId } | null;
  /** The wonder's one-time discovery reward has been paid, to some empire. Absent = still open. */
  wonder_found?: boolean;
  owner: PlayerId | null;
  /** A resource the viewer knows (G11): bonus ones on explored tiles, strategic ones once revealed. */
  resource?: Resource | null;
  /** What is left of a strategic resource here: public and current on explored tiles. */
  ground?: Ground | null;
  /** A strategic resource the viewer knows ran out here. */
  emptied?: Resource | null;
  /** A built improvement on the tile's resource, last seen. */
  improvement?: TileImprovement | null;
  /** The tile's road links (core `Tile::road`): bit d links to the neighbour in direction d, 64 marks a road tile. Public and always current on explored tiles. Absent = no road. */
  road?: number;
  /** River edges along this tile's hex borders (core `Tile::river`): bit d marks a river along the edge shared with neighbour d. Public on explored tiles. Absent = no river. */
  river?: number;
  /** Own non-city-centre tile occupied by an enemy military unit or barbarian camp: yields and strategic resources from this tile are 0 while occupied. */
  blocked?: boolean;
}

/** A built improvement as the viewer sees it; the upgraded form shows only on the viewer's own tiles. */
interface TileImprovement {
  fertilizer_food?: number;
  kind: ImprovementKind;
  upgraded?: boolean;
  railways?: boolean;
  pillaged?: boolean;
}

/** What pillaging the tile this unit stands on would yield right now (own units only, when legal). */
export interface PillagePreview {
  improvement: ImprovementKind;
  heal?: number;
  gold?: number;
  /** An empire with no Gold (the Inca): the payout as Food in this city. */
  food?: FoodReward | null;
}

/** A one-off Gold reward paid as Food to an empire that uses no Gold (the Inca). */
export interface FoodReward {
  /** Absent for a rival's reward when the city is out of sight. */
  city?: CityId | null;
  food: number;
}

/** What building an improvement does, shown with its production option. */
export interface ImprovementPreview {
  tile: Hex;
  resource?: Resource | null;
  /** What the tile gains when built (or repaired), at the owner's current technology. */
  gain: Yields;
  /** True when this item repairs a pillaged improvement (half Production/Gold cost). */
  repair?: boolean;
  /** The automatic upgrade the owner doesn't have yet. */
  upgrade?: { tech: TechId; name: string; gain: Yields } | null;
}
export interface WonderPreview { tile: Hex; lost: Yields }

// ---- resources.rs (G11) ----

export type Resource = 'Wheat' | 'Cattle' | 'Stone' | 'Copper' | 'Fish' | 'Iron' | 'Niter' | 'Coal' | 'Oil' | 'Silicon';
export type ResourceClass = 'Bonus' | 'Strategic';

/** How much a deposit held at first and holds now (core `resources::Ground`). */
export interface Ground { size: DepositSize; left: number }
export type DepositSize = 'Small' | 'Medium' | 'Large' | 'Vast';

/** One deposit inside your borders (core `resources::DepositView`). */
export interface DepositView {
  hex: Hex;
  city: CityId | null;
  mined: boolean;
  pillaged?: boolean;
  blocked?: boolean;
  unguarded_outpost?: boolean;
  /** What it pays each turn. */
  supply: number;
  /** What it pays for all that is left in it. */
  to_come: number;
  ground: Ground;
  /** Turns until it is empty at this turn's rate. Absent while nothing is dug. */
  turns_left?: number | null;
}

/** An amount of one material, paid once (core `industry::Cost`). */
export interface Cost {
  kind: SupplyKind;
  amount: number;
}

/** One stockpile as its owner sees it (core `stockpile::StockpileView`): a strategic resource, or in Industry a good made from them. */
export interface StockpileView {
  kind: SupplyKind;
  /** The technology that reveals a resource; omitted for goods. */
  revealed_by?: TechId | null;
  revealed: boolean;
  held: number;
  /** What the builds in progress have set aside out of `held`. Omitted when 0. */
  set_aside?: number;
  /** The builds that hold it. Omitted when there are none. */
  set_aside_by?: { city: CityId; item: ProductionItem }[];
  /** What a Peace needs from stock this turn, beyond what the deposits bring in: not free to spend. Omitted when 0. */
  peace_reserve?: number;
  /** Never from the core: what the app took off `held` because other orders pay with it later this turn (`pendingSpend`'s `available`). */
  promised?: number;
  /** Never from the core: the part of what is left that open offers promise, where `promised` has not counted it. An order may still use it; the offer then lapses. */
  in_offers?: number;
  /** What it gains or loses at the end of this turn, one line per source ("Iron near Lugano, with a Mine": 3). */
  income: Breakdown;
  /** How much more than now can be spent after each of the next 60 turns, once the works have used theirs: add it to `freeStock`, never to `held`. */
  coming: number[];
  /** How much works will have used by the end of each of those turns. Omitted when they use none. */
  used?: number[];
  /** What the next build in each city's queue costs of it: works leave it alone. Omitted when 0. */
  saved?: number;
  /** The works that make it: how many have this turn's materials, and what the others wait for. Omitted without any. */
  works?: { standing: number; running: number; waits_for?: SupplyKind };
  /** How to earn it when nothing comes in, or the technology that reveals it. */
  hint: string;
  /** The deposits as data, so the tooltip can show each on the map. Omitted when empty. */
  deposits?: DepositView[];
}

/** What the stockpile forecasts come from (core `stockpile::StockPlan`). The app changes it by this turn's orders and asks the engine again. */
export interface StockPlan {
  faction: Faction;
  loose: Partial<Record<SupplyKind, number>>;
  saved: Partial<Record<SupplyKind, number>>;
  arriving: Partial<Record<SupplyKind, number>>;
  rows: Partial<Record<SupplyKind, Breakdown>>;
  mines: unknown[];
  payments: unknown[];
  cities: PlanCity[];
  trades: { kind: SupplyKind; q: number; by_hand: number; above: number | null; buy: BuyRule | null; promised: number }[];
  gold?: GoldPlan | null;
}
/** What standing purchases can spend (core `market::GoldPlan`). The app writes this turn's orders into it. */
export interface GoldPlan {
  /** The treasury once the turn's purchases are paid. */
  start: number;
  /** What gifts and offers take from it or may take: once, and each turn. */
  promised: { gold: number; a_turn: number };
  /** What the rules leave for upkeep and payments (core `market::upkeep_reserve`). */
  reserve: number;
  income: number;
  /** Whether the empire earns interest on its treasury. */
  interest: boolean;
}
/** A city in a forecast (core `stockpile::WorksCity`). `next`: it finishes its build this turn, or has none, and starts the first of these that it can. */
export interface PlanCity { id: number; buildings: BuildingKind[]; converting?: boolean; next?: QueuedBuild[]; returns?: readonly Cost[] }
/** Core `stockpile::QueuedBuild`. `then`: the queue once it is done, if a city that starts it finishes it the same turn. */
export interface QueuedBuild { costs: readonly Cost[]; start: 'Ready' | 'Waits' | 'Never'; makes?: BuildingKind | null; then?: readonly QueuedBuild[] | null }
/** One material's forecast (core `stockpile::StockForecast`). */
export type StockForecast = Pick<StockpileView, 'income' | 'coming'> & { used: number[]; saved: number; works: StockpileView['works'] | null; hint: string | null };

/** A "sell everything above" rule as it stands (core `market::StandingSale`). */
export interface StandingSale {
  above: number;
  offered: number;
  /** What sells: less than `offered` when more would pay under 1 Gold a unit. */
  sold: number;
  gold: number;
}
/** "Keep at least `keep`, for up to `price` Gold each" (core `market::BuyRule`). */
export interface BuyRule { keep: number; price: number }
/** One turn's trades of a material (core `market::MarketNews`): the price before and after, in hundredths of Gold, and who bought how much, or sold when negative. An empire you have not met is null. */
export interface MarketNews { turn: number; from: number; to: number; trades: [PlayerId | null, number][] }
/** One material at the world market (core `market::MarketView`). Prices are in hundredths of Gold. */
export interface MarketView {
  kind: SupplyKind;
  /** Why the viewer can't trade it. */
  blocked?: string | null;
  /** Net units everyone has bought so far: with `kind`, it gives every price. */
  q: number;
  buy_price: number;
  sell_price: number;
  can_sell: number;
  standing?: StandingSale | null;
  standing_buy?: BuyRule | null;
  /** The turns it was traded in, newest first. */
  news?: MarketNews[];
}

export type Automation = 'Explore';
export type StandingOrder = 'Sleep' | 'Heal' | 'AutoFire';
export type ExploreStopReason = 'Complete' | 'Threatened' | 'Damaged' | 'Blocked';

/** Core `PursuitOutcome`: how an attack order on a unit ended this turn (it lasts one turn, G18). */
/** The rule that settled two empires buying one tile on the same turn: closer city, larger, older, higher price, then a draw. */
export type TileContestRule = 'Closer' | 'Larger' | 'Older' | 'PaidMore' | 'Draw';
export type PursuitOutcome = 'Followed' | 'Attacked' | 'LostSight' | 'AwaitingWar' | 'OutOfReach' | 'ChasedOutOfSight';

export interface UnitView {
  id: UnitId;
  owner: PlayerId;
  kind: UnitKind;
  pos: Hex;
  hp: number;
  moves_left: number;
  max_moves: number;
  /** Only for this player's own units. */
  goto: Hex | null;
  path?: Hex[];
  /** Owner only. This turn's walk out of closed land, empty if blocked. */
  exit_path?: Hex[];
  path_stop_on_block?: boolean;
  automation?: Automation | null;
  standing_order?: StandingOrder | null;
  /** Owner-only request for a new decision, even while fortified. */
  needs_orders?: boolean;
  /** Owner-only: the enemy unit this unit's attack order pursues (core `attack_target`). */
  attack_target?: UnitId;
  fortify: number;
  strength: number;
  ranged: number;
  range: number;
  military: boolean;
  /** Percent off its base strength on an easier level, for AI empires and barbarians (core `handicap`). */
  handicap?: number;
  /** Promotion level (0..5, or 6 for Sparta), public and shown as enlisted insignia. */
  level?: number;
  /** Own military units only: cumulative combat experience. */
  xp?: number | null;
  /** Own military units only: cumulative XP for the next level; absent at the maximum level. */
  xp_next?: number | null;
  /** Chosen A/B veteran specializations (public, like `level`). */
  promotions?: VeteranPerk[];
  /** Deterministic or player-chosen veteran name (visible only where the unit is visible). */
  name?: string | null;
  /** Own units only: battles fought, enemy units destroyed, cities taken (core `Unit::record`). */
  record?: BattleRecord | null;
  /** Own ground combat units only: binary A/B specializations ready to pick via `PromoteUnit`. */
  promotion_choices?: [VeteranPerk, VeteranPerk] | null;
  /** Occupation lock: the civ this unit is locked in its city against, until Peace with it. Filled for every unit
   * in the view, yours or a rival's, except an enemy seen only by its attack, out of sight (2104). */
  occupation_lock?: PlayerId | null;
  /** Gold to upgrade now, if possible. */
  upgrade_cost: number | null;
  upgrade_to?: UnitKind | null;
  upgrade_steps?: UnitKind[];
  upgrade_breakdown?: Breakdown | null;
  /** Own units: the strategic resource the upgrade also costs (Phalangite→Pikeman: Iron). */
  upgrade_need?: Resource | null;
  /** What the upgrade costs in materials: what the new unit costs beyond the old one. */
  upgrade_supply_needs?: Cost[];
  /** Own units: why the upgrade can't be paid for in materials now (the build card's sentence). */
  upgrade_supply_blocker?: string | null;
  /** Own units whose upgrade stops short of the newest researched unit for want of a material (core `UpgradeHeldBack`): that unit, the resource it needs, and why it can't be paid for. */
  upgrade_held_back?: { to: UnitKind; need: Resource; supply_need?: SupplyKind | null; reason: string } | null;
  /** Full researched upgrade path and price quote when `upgrade_to` stopped short at turn start, so material this turn's orders give back can unlock it (`resolveUpgradePlan`). */
  upgrade_full_plan?: { to: UnitKind; steps: UnitKind[]; breakdown: Breakdown } | null;
  /** The unit has bought Siege (core `siege`): its attacks on a city ignore the Walls its owner's technology reaches. Public, like its gear on the map. */
  siege?: boolean;
  /** Own land military units without Siege: its Gold price, and why it cannot be bought now (technology, territory, Gold, Iron). */
  siege_offer?: { price: Breakdown; blocker: string | null } | null;
  sight?: number | null;
  resting_heal?: Breakdown | null;
  /** Own units only: Gold a turn of upkeep that disbanding this unit saves (0 when it pays none). */
  disband_saves?: number;
  /** Own units only: pillage preview when this unit can legally pillage the tile it stands on. */
  pillage?: PillagePreview | null;
}

/** Military upkeep effect of building one more of this unit (legatum-ui: every build card shows
 * its ongoing cost). Absent for civilian units, buildings and projects, which have no upkeep. */
export interface UpkeepPreview {
  /** True while the empire still has a free military slot for this unit. */
  free: boolean;
  /** Free military slots left before this unit (0 once all are used). */
  free_slots_left: number;
  /** Gold/turn this unit costs once paid (1, or 3 for the Switzerland). */
  rate: number;
  /** The empire's net Gold/turn after building this unit. */
  gold_per_turn_after: number;
}

/** Core `economy::BuyBlock`, serialized snake_case. */
export type BuyBlock = 'already_bought' | 'resistance' | 'settler_population' | 'not_buyable' | 'walls_need_production' | 'no_spawn_tile' | 'resource' | 'not_enough_gold' | 'egypt_buildings_need_food' | 'under_threat';

/** Core `economy::BuildingGain`: what a building or improvement changes in its city, with nothing being built and before Food is shared by road. */
export interface BuildingGain {
  total: Yields;
  /** The part of `total` that is corruption no longer taken; negative where corruption takes a share of what it makes. */
  won_back?: Yields;
  /** The city's yields with the building, where a technology's city forecast (`yields_after`) doesn't say the same. */
  after?: CityYields;
  /** The city shares Food by road, or would with this building. */
  shares_food?: boolean;
  /** Gold in `total` from the Silk Road its roads open. */
  silk_road?: number;
  /** Food a turn that sharing over the roads it lays adds across the empire at today's harvest, on average, rounded down. */
  road_food?: number;
  /** What new Walls give in the owner's era, and the city strength standard Walls would add then. */
  new_walls?: { strength: number; health: number; standard: number };
  /** What Upgrade Walls adds to the full Walls bar, and the bar with every upgrade. */
  walls?: { added: number; most: number };
}
/** Core `economy::CityCorruption`: what corruption takes from an Indian city each turn. */
export interface CityCorruption {
  distance: number;
  lost: Yields;
  /** How much less each later bonus gives, already included in lost. */
  reduced?: YieldSource[];
  /** The 3 Production minimum gives some of it back. */
  at_minimum: boolean;
  /** Farther than the distance at which the loss reaches 100%. */
  at_limit: boolean;
  /** The city pools Food by road with others of its empire, after these numbers. */
  shares_food: boolean;
}

export interface ProductionOption {
  /** Strategic Industry forecasts supplied by the engine for these two buildings only. */
  fertilizer_food?: number;
  fertilizer_farms?: Hex[];
  item: ProductionItem;
  cost: number;
  /** Progress this item would have if selected now: its own progress when active, else its
   * banked progress plus any unassigned Production (overflow, idle banking). */
  production_stored: number;
  /** Progress banked for this item from an earlier switch (0 for the active build). */
  production_banked: number;
  buy_cost: number | null;
  buy_blocker?: string | null;
  /** Why buying is blocked, as data (core `economy::BuyBlock`); absent when it isn't blocked. */
  buy_block?: BuyBlock;
  buy_quote?: { production: Breakdown; gold_percent: number; discount_percent?: number; additional_settler_production: number } | null;
  yields: CityYields;
  /** What a building or improvement changes once finished. Absent where the engine can't promise it: the listed yields stand. */
  gain?: BuildingGain;
  turns: number;
  /** The strategic resource the item costs. */
  supply_need?: Resource | null;
  /** What the item costs in materials, paid once. */
  supply_needs?: Cost[];
  /** Why it can't start now for want of a material, and when it can. It can still be queued. */
  resource_blocker?: string | null;
  /** A unit with nowhere to stand (an aircraft: no hangar slot) now, so it waits in the queue. Unlike `buy_block`, no other reason hides it. */
  no_room?: boolean;
  /** Military upkeep effect of building this now; absent for civilians, buildings and projects. */
  upkeep?: UpkeepPreview | null;
  /** For an Improvement item: its tile and what it adds. */
  improvement?: ImprovementPreview | null;
  /** The current tile income this wonder replaces on completion. */
  wonder?: WonderPreview | null;
  /** True when completing or buying this item consumes city population, 1 for each of its `units` (Settlers, and Russian land military under Mass Conscription). */
  consumes_population?: boolean;
  /** The units one build or purchase gives, when more than 1: 2 Conscripts. */
  units?: number;
}

/** Progress a city put into an item it switched away from; it waits for that item only. */
interface BankedProduction {
  item: ProductionItem;
  progress: number;
}

/** A researched item the city can't choose or queue right now, and why (shown greyed out). */
export interface UnavailableOption {
  item: ProductionItem;
  cost: number;
  reason: string;
  /** Missing in-city building predecessor, provided by core when this is an upgrade path. */
  prerequisite_building?: BuildingKind | null;
  queue_blocker?: { item: ProductionItem; reason: string } | null;
  /** As on `ProductionOption`. */
  gain?: BuildingGain;
  production_banked: number;
}

/** What a province's governor puts first (core `provinces::ProvinceFocus`). */
export type ProvinceFocus = 'Balanced' | 'Food' | 'Industry' | 'Gold' | 'Science';

/** Core `provinces::Province`: up to five neighbouring cities one governor develops. */
export interface Province {
  id: number;
  name: string;
  focus: ProvinceFocus;
  cities: CityId[];
}

/** Core `provinces::ProvincesView`: your own hand-run cities and provinces. */
export interface ProvincesView {
  hand_run: CityId[];
  provinces: Province[];
  /** The name the next new province takes; null when the list has run out. */
  next_name: string | null;
  /** Bordering province cities offered by the post-loss card, largest first. Empty when no offer is pending. */
  replacements: CityId[];
  /** Ask about `replacements` now. After a no, any province city can still be taken in its own panel. */
  offer: boolean;
  /** Once you have formed a province: any city you run may join a province, and any province city may fill an empty place. */
  free_choice?: boolean;
}

/** Where a city founded on a tile would go (core `provinces::Joins`). A null name: the province is named after the city. */
export type ProvinceJoins = 'HandRun' | { Province: { id: number; name: string } } | { NewProvince: { name: string | null } };

/** Core `capital_supply::SupplyLine`: what goes between the capital and one other city each turn. */
export interface SupplyLine {
  city: CityId;
  food: number;
  production: number;
  /** Roads join the two, so the Food gets the road bonus. */
  road?: boolean;
}

export interface CityDetail {
  /** Net change from sharing and trade already included in this city's Food yield. */
  shared_food?: number;
  /** Byzantium under `peoples_test` (core `capital_supply`): what this city sends to the capital, or what the capital
   *  receives from each city. The yields already include it. */
  capital_supply?: { to?: SupplyLine; from?: SupplyLine[]; road_food: number };
  /** This city's founder differs from its current owner. */
  captured?: boolean;
  original_capital?: boolean;
  former_owner?: PlayerId;
  /** Core's reason Raze is unavailable; absent when legal. */
  raze_blocker?: string;
  yields: CityYields;
  idle_yields?: CityYields | null;
  /** Absent close to the capital, and for every people but India. */
  corruption?: CityCorruption | null;
  food_stored: number;
  growth_threshold: number;
  growth_breakdown?: Breakdown;
  turns_to_grow: number | null;
  producing: ProductionItem | null;
  production_queue?: ProductionItem[];
  production_stored: number;
  production_cost: number | null;
  turns_to_complete: number | null;
  /** Why an Egyptian building pauses and growth resumes. */
  food_construction_paused?: string | null;
  production_stall: ProductionStall | null;
  idle_production_cap: number;
  /** Progress a building gains here per turn at current yields (core `CityDetail::building_rate`). */
  building_rate?: number;
  /** Lost next turn if this city stays idle. */
  idle_production_waste: number;
  buy_cost: number | null;
  buildings: BuildingKind[];
  options: ProductionOption[];
  /** Researched units and buildings this city can't choose now (Settler at population 1,
   * population gates, missing lower tier), with the reason. world wonders are not listed. */
  unavailable: UnavailableOption[];
  /** Banked progress per item, sorted by item. */
  production_banked: BankedProduction[];
  /** Every tile the city owns, its centre included. Those within the work radius are worked. */
  territory: Hex[];
  /** The tile the city claims when it next grows; null when no unowned tile touches its territory. */
  next_claim: ClaimPreview | null;
  /** The price before the ring surcharge: a tile costs this times `tileRingPercent(ring)`. */
  tile_base_price: number;
  /** Explored unowned tiles touching this city's borders within its work radius, nearest ring first, each with its Gold price. */
  buyable_tiles: BuyableTile[];
  /** Why this city can buy no tile this turn (purchase used, occupation, resistance, no tile in reach), or null. Gold is per tile. */
  buy_tile_blocker?: string | null;
  resistance: number;
  /** Turns until starvation costs a population; absent while fed, resisting or at population 1. */
  turns_to_starve?: number | null;
  /** Turns until the city is back to full HP if nothing damages it, at 20 HP per turn; absent at full HP. */
  turns_to_heal?: number | null;
  /** An at-war military unit is adjacent, so the city regains no HP at the end of this turn; absent otherwise. */
  heal_blocked?: boolean;
  /** The city took battle damage on the turn that just resolved and was already held by its owner then (own cities only); absent otherwise. Survives save and load, unlike the turn report. */
  attacked_last_turn?: boolean;
  /** Upgrades and the Walls of Constantinople must wait: the city is under attack (core `rules::cities::walls_work_blocked`). */
  walls_blocked?: boolean;
  wall_work?: number | null;
  /** Quiet turns remaining before passive Walls repair starts (`0` when repairing at end of this turn, unless `walls_repair_blocked`). */
  walls_repair_in?: number | null;
  /** An at-war military unit stands next to a city with damaged standing regular Walls, pausing passive Walls repair. */
  walls_repair_blocked?: boolean;
  /** Items this city makes only from a population (Settler at 2, upgrade buildings), reached or not. */
  population_unlocks?: PopulationUnlock[];
  /** Held in a limited war, not owned. */
  occupied?: boolean;
  colony?: boolean;
  /** The province this city is in; absent in a city run by hand. */
  province?: number;
  /** The governor picked the current build, so it gets +10% Production. */
  governed?: boolean;
  /** That build without the governor's bonus, for when you or a mission take it over. */
  normal_speed?: { yields: CityYields; turns: number | null };
  /** What the governor builds next if nobody orders anything. */
  governor_next?: ProductionItem;
  /** The governor asks whether to build a Forge here. */
  asks_forge?: boolean;
}

/** The tile a city's next growth claims, with what it adds. */
/** A tile a city can buy, with its ring (distance from the city) and Gold price. */
export interface BuyableTile {
  tile: Hex;
  ring: number;
  price: number;
  /** What the natural wonder on it would add to this city each turn, as the city is today with nothing being built. Absent when it isn't known. */
  wonder_gain?: Yields;
}

interface ClaimPreview {
  tile: Hex;
  yields: Yields;
  /** Within the work radius: worked as soon as it is claimed. Otherwise it only blocks rivals. */
  worked: boolean;
}

interface PopulationUnlock {
  population: number;
  item: ProductionItem;
}

export interface CityView {
  id: CityId;
  owner: PlayerId;
  /** The empire this city belongs to while `owner`'s army occupies it. */
  occupied_from?: PlayerId | null;
  /** The only city its empire owns by law: destroying it ends that empire. */
  last_city?: boolean;
  /** The friend this city goes back to if you take it (core `occupation::freed_for`). */
  freed_for?: PlayerId | null;
  name: string;
  pos: Hex;
  population: number;
  hp: number;
  max_hp: number;
  strength: number;
  is_capital: boolean;
  original_capital?: boolean;
  original_capital_of?: PlayerId | null;
  founder?: PlayerId;
  capture_bounty?: number | null;
  greece_captive_tech?: boolean;
  greece_captive_at_risk?: boolean;
  walls: boolean;
  /** Viewer's team breached this city's Walls during the ongoing war (last observed). */
  walls_breached?: boolean;
  walls_level?: number;
  walls_upgrades?: number;
  /** Last observed Walls bar and its full size at this level (core `combat::walls_hp`). Hits land on it before the city's HP; it never heals. */
  walls_hp?: number;
  walls_max_hp?: number;
  /** Whether the last visible observation showed a Workshop or its upgrade. */
  has_workshop?: boolean;
  has_forge?: boolean;
  raze_progress?: [number, number];
  /** Whether the last visible observation showed an Air Defence: it intercepts air strikes on this city (core `BuildingKind::AirDefence`). */
  has_air_defence?: boolean;
  /** Occupation lock: the civ a military unit of yours would be locked against by ending a move in this city. */
  occupation_lock?: PlayerId | null;
  /** Completed world wonders are public in every explored city, including through fog. */
  great_works: BuildingKind[];
  /** Public chosen wonder tile and current construction stage, including through fog. */
  construction?: { building: BuildingKind; tile: Hex; stage: number; progress: number } | null;
  /** The city is building Walls: public, including through fog, like a wonder site. */
  walls_building?: boolean;
  /** The Walls of Constantinople stand here (public, like a wonder): a bigger Walls bar that recovers on its own. */
  constantinople_walls?: boolean;
  /** The Walls of Constantinople under construction here (public through fog): 1 footings, 2 half built, 3 nearly done. */
  constantinople_walls_stage?: number;
  /** Voluntary raze toggle is active on this city (last observed; cleared on ownership transfer). */
  razing?: boolean;
  visible: boolean;
  /** True when `population` is current (either in sight, or Printing Press + met empire). */
  population_known?: boolean;
  detail: CityDetail | null;
}

/** One way a player scored: the core's `types::VpSource`. */
export type VpSource = { kind: 'Mission'; chapter: number; route: number } | { kind: 'CapitalTaken'; capital: CityId };

export interface PlayerPublic {
  id: PlayerId;
  name: string;
  faction: Faction;
  /** The host has not told this guest who the empire is: the name is empty, and the people and most numbers are placeholders (core `view::guest`). */
  unmet?: boolean;
  /** Sent only to a guest who has not met everyone: whose colour a met empire wears (`colorsOf`). */
  wears?: Faction;
  /** Public game setup; an omitted difficulty means the stored 'Normal' (Easy on screen) in older views. */
  difficulty?: AiDifficulty;
  search?: boolean;
  team: TeamId;
  is_human: boolean;
  alive: boolean;
  vp: number;
  /** What the VP are made of, by id: missions and captured capitals. */
  vp_sources: [VpSource, number][];
  capitals_taken?: [CityId, string][];
  /** Its original capital still stands in its own team's hands (public; core `scoring::capital_stands`). Absent in older views: standing. */
  capital_stands?: boolean;
  cities: number;
  faction_goal_done: boolean;
  /** Egypt is building its Royal Tomb (public): none of its cities builds or grows while it does. Absent when not. */
  tomb_work?: boolean;
  /** Turn ends of work this empire has put toward its Royal Tomb (public; kept across a pause, absent at 0). */
  tomb_turns?: number;
  /** Consecutive turns completed on Mali's Great Hajj (public; absent at 0). */
  hajj_turns?: number;
  /** The empire's current era, 1-based (1 Ancient .. 9 Future; core `eras::era_of`): it rises the turn the previous era's last technology lands. Public. */
  era: number;
  /** Its current Gold, public to every player (0 once dead). */
  gold?: number;
  /** Public economy value: Gold plus Production across its cities (0 once dead). */
  economy?: number;
  /** Public army strength: combat value of its units and aircraft (0 once dead). */
  army?: number;
  /** Public technological progress: furthest era entered (times 1000) plus technologies known (0 once dead). */
  advancement?: number;
  /** Public Science per turn, the same total the owner sees in its top bar (0 once dead). */
  science?: number;
  /** The trailing average of this empire's total yields (Food + Production + Gold + Science). */
  power?: number;
  /** Its Power over the mean living empire's, in percent (negative below it). */
  lead_percent?: number;
}

interface EconomyView {
  military_purchases?: number;
  gold: number;
  gold_per_turn: Breakdown;
  /** Opaque inputs for the engine's Gold forecast after production orders. */
  gold_forecast?: object | null;
  science_per_turn: Breakdown;
  upkeep: number;
  upkeep_breakdown?: Breakdown;
  /** Turns until the treasury can't pay upkeep and a unit deserts (1 = this turn's end). Only within 5 turns. */
  bankruptcy: BankruptcyForecast | null;
}

export type ProductionStall =
  | { kind: 'Population'; required: number; available: number }
  | { kind: 'SpawnBlocked' };

export interface BankruptcyForecast {
  /** Treasury plus income minus upkeep, before resetting a negative treasury to zero. */
  gold: Breakdown;
  disband: { unit: UnitId | null; kind: UnitKind; pos: Hex; city: CityId | null } | null;
}

export interface TechEffects {
  upgrades: { unit: UnitId; from: UnitKind; to: UnitKind; before: number; after: Breakdown; eligible: boolean }[];
}
export interface TechOption {
  effects?: TechEffects;
  tech: TechId;
  cost: Breakdown;
  turns: number | null;
  /** 0-based era the technology belongs to. */
  era: number;
  /** Unknown and all direct prerequisites and older-era foundations (`era - 2` and earlier) are met. */
  researchable: boolean;
  /** Direct prerequisite technologies required before researching this technology. */
  prerequisites?: TechId[];
  /** Direct prerequisites not yet known by this empire. */
  missing_prerequisites?: TechId[];
  /** 0-based foundation era (`era - 2`) that must be complete (along with earlier eras), or null for Ancient/Classical. */
  foundation_era?: number | null;
  /** Unknown technologies in `foundation_era` and earlier that still block this technology. */
  missing_foundations?: TechId[];
  /** What each city would gain now from a technology that changes yields by itself, after every other rule. */
  income_change?: YieldSource[];
  /** How many other living empires know it. Public, wherever they are: not the discount (`cheaper_from`). */
  known_by: number;
  /** Players that know it and are joined to you by an open trade road: each makes it cheaper. Missing when none. */
  cheaper_from?: number[];
}

export interface TechUnlock {
  tech: TechId;
  item: ProductionItem;
  name: string;
  cost: number;
  buy_cost: number | null;
  yields: Yields;
  city_strength: number;
  unit_strength: number;
  upgrade_cost: number | null;
  cost_breakdown?: Breakdown;
  unit_ranged?: number;
  unit_range?: number;
  unit_moves?: number;
  siege_bonus?: number;
  upgrade_from?: UnitKind | null;
  predecessor?: BuildingKind | null;
  min_population?: number;
  /** The units one build gives, when more than 1. */
  units?: number;
  cities?: { city: CityId; blocker: string | null; build_turns: number | null; yields_after: CityYields; food_surplus_after: number; turns_to_six_after?: number | null; turns_to_eight_after?: number | null }[];
}

/** One queued technology's arrival forecast, in queue order. */
export interface ScheduleSlot {
  tech: TechId;
  cost: number;
  /** Turns from now until it completes (after earlier queued items); null with no Science income. */
  turns: number | null;
  arrival_turn: number | null;
}
/** Researching Recursive AI again once every technology is known (core `recursive_ai::AgainView`). */
export interface RecursiveAiAgain {
  /** The empire's whole bonus now, in percent. */
  percent: number;
  cost: number;
  microchips: number;
  under_way: boolean;
  /** Why a step can't start now. */
  blocker?: string;
  /** Production a turn one more step adds with today's cities and builds. Egypt: progress a turn. */
  gain: number;
  /** Turns until the step is finished; null without Science. */
  turns: number | null;
}

export interface ResearchView {
  again?: RecursiveAiAgain;
  ocean_tech?: TechId;
  ocean_open?: boolean;
  science_conversion?: 'Gold' | 'Food' | 'Production';
  /** The empire's current era (first era with an unknown technology), 0 (Ancient) to 8 (Future). */
  era: number;
  era_name: string;
  era_total: number;
  era_known: number;
  /** The first empire into each era, public: [era, empire]. */
  era_firsts: [number, PlayerId][];
  schedule: ScheduleSlot[];
  current: TechId | null;
  /** Ordered plan, including current. Optional for older views. */
  queue?: TechId[];
  progress: number;
  cost: number | null;
  turns_left: number | null;
  known: TechId[];
  /** Techs this faction skips: known from the start because they give it nothing. Research screens leave them out; `era_total` and `era_known` exclude them. */
  skipped?: TechId[];
  /** The tech tree's goal: a later technology the engine researches toward whenever the queue runs out. */
  goal?: TechId | null;
  available: TechOption[];
  catalog: TechOption[];
  unlocks: TechUnlock[];
}

/** A team that has reached its VP target wins once it has held it this many consecutive turns (10 turns); dropping below resets the count. Public. */
interface VictoryHold {
  /** Consecutive turn ends at or above the target, counting the turn it was reached (1 then). */
  turns_held: number;
  turns_needed: number;
}

export interface TeamStanding {
  team: TeamId;
  members: PlayerId[];
  vp: number;
  target: number;
  /** Present while the team holds its VP target; it wins when `turns_held` reaches `turns_needed`. */
  victory_hold?: VictoryHold | null;
  /** The team has fought a rival; until it has, it cannot win (core `scoring::has_fought`). Public for every team. */
  fought?: boolean;
}

export interface Relation {
  a: TeamId;
  b: TeamId;
  state: 'Peace' | 'War' | 'Alliance';
  security?: SecurityTreaty | null;
  effective_turn: number;
  guarantee_until: number;
  version: number;
  war_id: number | null;
  declarers: TeamId[];
  /** Only in a battle preview (`diplomacy.ts::withQueuedWars`): this War is an order you can still cancel, so it is no contact (`unmetTeam`). */
  queued?: true;
}
/** `OpenBorders` exists only with deals on (core `GameSetup::deals`, rules 61). */
export type TreatyKind = 'Peace' | 'Alliance' | 'OpenBorders' | 'Trade';

export interface DealSuggestion {
  acceptable: boolean;
  /** Signed Gold on the offer: positive = proposer pays AI, negative = AI pays proposer, 0 = no Gold. */
  gold: number;
  /** True when the proposer's treasury covers `gold` (always true for `gold <= 0`). */
  affordable: boolean;
  /** True when the seeded inattention of the stored 'Easy' level (Very Easy on screen) would drop the AI's response order this turn. */
  no_answer?: boolean;
  /** True when this AI policy does not support live deal quoting. */
  unavailable?: boolean;
  /** Plain-language explanation when the AI refuses the deal for a public/mutual reason. */
  reason?: string;
}
/** What `BreakTreaty` ends: `Security` an Alliance, `OpenBorders` Open Borders (deals). */
export type Agreement = 'Security' | 'OpenBorders';
/** The terms of an active Alliance. Leaving before `protected_until` costs Gold and is a betrayal. */
interface SecurityTreaty { id: number; started_turn: number; protected_until: number }
/** `by` left an Alliance with `against` inside its protected window, or declared war on it while allied. */
export interface Betrayal { by: TeamId; against: TeamId; turn: number; until: number }
interface DecisionExplanation { score: number | null; reasons: string[] }
export interface PeaceProposal {
  explanation?: DecisionExplanation;
  kind?: TreatyKind;
  id: number;
  from: TeamId;
  to: TeamId;
  proposer: PlayerId;
  created_turn: number;
  respond_by: number;
  relation_version: number;
  /** Deals: Gold that changes hands when the treaty takes effect. Positive: the proposer pays it; negative: the accepting empire pays its absolute value. Omitted when 0. */
  gold?: number;
  /** Deals: Gold per turn paid for 30 turns after the treaty takes effect. Same sign convention as `gold`. Omitted when 0. */
  gold_per_turn?: number;
  food_per_turn?: number;
  /** Deals: strategic resources that change hands once, when the deal takes effect. Positive: the proposer sends them; negative: the recipient does. Omitted when empty. */
  resources?: ResourceTerm[];
  /** Peace only: the teams that have agreed so far, the proposer first. A Peace binds only its two named teams. */
  consents?: TeamId[];
  /** Peace only: which cities change owner. */
  settlement?: Settlement;
  /** Views only: the teams whose answer is still awaited (never the proposer). */
  needs?: TeamId[];
  /** Views and Peace events only: the core's two named teams, including one that already agreed. */
  required_teams?: TeamId[];
}
/** One city a settlement covers (core `limited_wars::Claim`). */
export interface SettlementClaim { city: CityId; legal: PlayerId; holder: PlayerId }
/** The city terms of a Peace offer: `cities` change owner, every other claimed city goes home (core `limited_wars::Settlement`). */
export interface Settlement { cities: CityId[]; claims: SettlementClaim[]; /** The proposer imposed it: nobody signed for the other side. */ imposed?: boolean; /** What the empire that gets cities back pays for them. */ concession?: Concession | null }
/** The payment in a Peace that returns cities (core `concessions::Concession`): Gold and one strategic resource, each paid at
 *  once or each turn for 30 turns. In an imposed Peace, what is paid at once is the most that can be taken. */
export interface Concession { payer: PlayerId; recipient: PlayerId; /** At once. */ gold?: number; /** Each turn, in place of Gold at once. */ gold_per_turn?: number; /** A strategic resource, never a good. */ resource?: { resource: Resource; amount: number } | null; at_once?: boolean }
/** The resource part of a payment, as "What else can I get?" reads and fills it (AI `payment::Goods`). */
export interface Goods { resource: Resource; amount: number; at_once?: boolean }
/** The parts of a payment the player settled; the rest may be filled in (AI `payment::Locks`). */
export interface PaymentLocks { gold?: { amount: number; each_turn?: boolean } | null; resource?: 'none' | { term: Goods } | null }
export interface SettlementFillRequest { cities: readonly CityId[]; payer: PlayerId; recipient: PlayerId; impose?: boolean; locks?: PaymentLocks }
/** `cities_refused`: no payment makes the payer sign these cities. `too_much`: what is locked is more than it can or will pay. */
export type SettlementFill = { kind: 'filled'; concession: Concession | null; /** More would have taken you over the coalition's line. */ below_line?: boolean } | { kind: 'cities_refused' } | { kind: 'too_much' };
/** One such payment as it is carried out (core `concessions::Record`). */
export interface ConcessionRecord extends Concession {
  proposal: number; war?: number | null; signed_turn: number;
  /** The payer's cities the recipient handed back. */
  returned: CityId[]; imposed?: boolean;
  gold_paid?: number;
  /** What arrived at each collection so far. */
  paid?: number[];
  /** The Gold that arrived at each collection so far. The first is a turn after the Peace. */
  gold_each?: number[];
  /** The turn it was paid out or cancelled. */
  ended?: number | null;
}
/** What limits a payment each turn, city by city (core `concessions::PaymentView`): the output both can see. */
export interface PaymentView {
  payer: PlayerId; recipient: PlayerId;
  cities?: [CityId, Partial<Record<Resource, number>>][];
  elsewhere?: Partial<Record<Resource, number>>;
  owed?: Partial<Record<Resource, number>>;
  /** The most Gold a turn you can offer from your income. Told to the payer alone. */
  gold_free?: number;
}
/** What one living empire shows of its strength, and each measure beside the average team (core `position`). */
export interface Standing { player: PlayerId; team: TeamId; power: number; army: number; cities: number }
export interface Position { power: number; army: number; cities: number; average: number; weight: number }
/** What one turn's cities and payments brought a team, in hundredths of a point (core `limited_wars::Conquest`). */
export interface Conquest { team: TeamId; turn: number; points: number; cities: number; payments?: number; weight: number }
/** One side's weariness of a War, by cause; `total` is capped at 150 (core `limited_wars::Weariness`). */
export interface Weariness { total: number; turns: number; units: number; cities: number }
export interface ClaimView extends SettlementClaim {
  name: string;
  /** The usual conquest points, in hundredths, for the empire that gets it, before its position weighs them. */
  points: number;
}
/** One War of the viewer's (core `limited_wars::WarFront`). */
export interface WarFront {
  enemy: TeamId; mine: Weariness; theirs: Weariness;
  /** Occupied cities, then those the viewer may ask for. */
  cities?: ClaimView[];
  /** Teams that could unite against the viewer, and against the enemy. */
  joiners?: TeamId[]; enemy_joiners?: TeamId[];
  /** The viewer may impose Peace now, and the enemy may on the viewer, as far as the viewer can tell. */
  impose?: boolean; imposed_on?: boolean;
  /** Enemy empires whose every city is in `cities`: taking them all puts that empire out of the game. */
  last_cities?: PlayerId[];
  /** What limits a payment for a city handed back, for each pair of empires that could agree one. Empty with deals off. */
  payments?: PaymentView[];
}
/** Occupations, conquests and weariness: core `limited_wars::LimitedWarsView`. */
export interface LimitedWarsView {
  /** The living empires you have met and your own: what your conquests are weighed against. */
  standings?: Standing[];
  /** Conquest points now, and those still remembered when a Peace signed, or offered, this turn takes effect, in hundredths. */
  conquests?: { team: TeamId; points: number; at_signing: number; at_answer: number; /** Yours only. */ earned?: Conquest[] }[];
  /** Points at which the neighbours may unite, and the turns a conquest is remembered. */
  target: number; memory: number;
  /** The team near victory: its neighbours turn on it before any conqueror. */
  first_target?: TeamId | null;
  wars?: WarFront[];
  /** Percent of the viewer's city Gold lost to weariness. */
  gold_percent: number;
}
/** One city a settlement moved or returned (core `limited_wars::SettledCity`). */
export interface SettledCity extends SettlementClaim { name: string; to: PlayerId }
/** An amount of one strategic resource, or a good made from them, in a diplomatic offer (core `diplomacy::ResourceTerm`). */
export interface ResourceTerm {
  resource: SupplyKind;
  amount: number;
}
/** An active 30-turn Gold-per-turn transfer from a signed diplomatic deal (core `diplomacy::ActiveGptDeal`). */
export interface ActiveGptDeal {
  from: PlayerId;
  to: PlayerId;
  gold_per_turn: number;
  turns_left: number;
}
/** A war that begins for `team` against `enemy` because Alliances make each side one. */
export interface NewWar { team: TeamId; enemy: TeamId }
interface SupersededOrder {
  team: TeamId;
  player: PlayerId;
  order: Order;
  winner: PlayerId;
  winner_order: Order;
  reported_turn: number;
}
export interface DiplomaticAction {
  order: Order;
  effective_turn: number;
  /** One-off Gold from the ordering empire: leaving an Alliance early, or a deal's Gold it would pay. */
  cost: number;
  /** Gold per turn each empire on both teams pays while a signed Alliance lasts. */
  upkeep?: number;
  /** This action records a betrayal against each team in betrayed_teams. */
  betrayal?: boolean;
  betrayed_teams?: TeamId[];
  /** The wars this action starts besides the one it names: for an Alliance, the wars either partner already defends (the other joins at once); for a declaration, the allies of the target who defend it. */
  new_wars?: NewWar[];
  /** The calls to arms this action raises: for a declaration, the allies asked to join; for an Alliance, the wars either partner started, asked of the other. */
  calls?: NewWar[];
  /** Peace: the other teams whose agreement the whole Peace still needs. */
  also_agree?: TeamId[];
  blocked_reason: string | null;
}
/** A call to arms (core `diplomacy::WarCall`): `ally` declared war on `target` and `team`, its ally, may join or decline. Answered with `RespondToProposal` and the call's `id`. */
export interface WarCall {
  id: number;
  team: TeamId;
  ally: TeamId;
  target: TeamId;
  created_turn: number;
  respond_by: number;
  alliance_version: number;
  war_version: number;
}
/** Why a coalition launched (core `diplomacy::pact::LaunchReason`). */
export type LaunchReason = 'Strength' | 'Hold' | 'Attacked';
export type PactChange = { kind: 'Joined' } | { kind: 'Left' } | { kind: 'Launched'; reason: LaunchReason } | { kind: 'Dissolved' };
/** The coalition against the race panel's coalition target (core `diplomacy::pact::PactView`, rules 97): standing, or open to start. */
export interface PactView {
  betrayal_through?: number;
  target: TeamId;
  members: TeamId[];
  /** The turn it launched: every member declared War on the target together. */
  launched?: number;
  /** The members' armies that can reach the target (full within 8 tiles of one of its cities, none from 16). */
  strength: number;
  target_strength: number;
  /** The coalition launches when `strength` reaches this percent of `target_strength` (two members or more). */
  launch_percent: number;
  /** The conquest points that made this team the target. */
  conquest?: number;
  /** Why your team can't join; omitted when it may, or already belongs. */
  join_blocked?: string;
  /** One row per member before a launch: its army, tiles from its nearest city to one of the target's, and the points it adds to `strength`. */
  parts?: PactPart[];
}
export interface PactPart {
  team: TeamId;
  army: number;
  /** Tiles to the target's nearest city, sent only between 9 and 15 tiles, where `reach` already implies it. */
  distance?: number;
  /** Percent of `army` that reaches the target (0 when not `counted`). */
  reach: number;
  /** The side with no city to measure from: the member, else the target. */
  no_city?: TeamId;
  /** False when the member can't declare War on the target now: its army doesn't count. */
  counted: boolean;
  points: number;
}
export interface DiplomacyView {
  /** The coalition against the race leader (rules 97). Omitted when there is none and nobody leads by enough. */
  pact?: PactView;
  /** Omitted only in a game without treaties. */
  limited?: LimitedWarsView;
  /** Calls to arms waiting for this team's answer. */
  calls?: WarCall[];
  /** Public: every betrayal still refusing Alliances. */
  betrayals?: Betrayal[];
  /** [partner, winner]: an Alliance with `partner` costs no upkeep this turn, because one of you is at War with `winner`, a team close to winning (null: one you have not met). Omitted when none. */
  upkeep_waivers?: [TeamId, TeamId | null][];
  exploration?: { native_land: number; borrowed_current: number };
  replies?: { proposal: PeaceProposal; accepted: boolean; effective_turn: number }[];
  queued: { player: PlayerId; order: Order }[];
  legacy: boolean;
  relations: Relation[];
  /** Every Alliance side of two or more teams (public). */
  alliances?: TeamId[][];
  proposals: PeaceProposal[];
  /** Orders your team can't give until these units, yours and your teammates', leave the land they are in (core `UnitsInside`). Omitted when none. */
  units_inside?: { order: Order; units: UnitId[] }[];
  superseded: SupersededOrder[];
  peace_cooldowns: { from: TeamId; to: TeamId; retry_turn: number; kind?: TreatyKind }[];
  /** Other teams this team has met (core `DiplomacyView::met`): an Alliance needs contact. */
  met?: TeamId[];
  /** Public: every team pair (lower id first) with Open Borders. Omitted when none. */
  open_borders?: [TeamId, TeamId][];
  /** Active Gold-per-turn obligations involving this team. Omitted when none. */
  gpt_deals?: ActiveGptDeal[];
  /** What was agreed for cities handed back, by or for your team (core `DiplomacyView::concessions`). Omitted when none. */
  concessions?: ConcessionRecord[];
  food_deals?: { from: PlayerId; to: PlayerId; food_per_turn: number; turns_left: number }[];
  commercial_partners?: PlayerId[];
  /** Partners in a running deal of yours whom no open road reaches now (core `DiplomacyView::blocked_partners`). Omitted when none. */
  blocked_partners?: PlayerId[];
  /** Buyers whose Food from you is fixed at `effective_food_transfers` this turn (core `DiplomacyView::food_sent_fixed`). Omitted when none. */
  food_sent_fixed?: PlayerId[];
  /** The most Gold a turn that the check on an offer lets you promise (core `DiplomacyView::offer_gpt_cap`): it can be under your income. Omitted when you have no Gold deal running. */
  offer_gpt_cap?: number;
  exportable_food?: [PlayerId, number][];
  effective_food_transfers?: [PlayerId, number][];
  /** What each met living empire could sell now, for resources both have revealed (the viewer's own entry too). Omitted when empty. */
  spare_supply?: Record<number, Partial<Record<SupplyKind, number>>>;
  /** Deals are on in this game (core `GameSetup::deals`). Omitted when off. */
  deals?: boolean;
  actions: DiplomaticAction[];
}

interface BarbarianCampView {
  pos: Hex;
  /** Currently in sight (otherwise city identity and owner are current, private facts remembered). */
  visible: boolean;
}

/** Egypt's Royal Tomb (core `rules::actions::TombView`; own view only). */
export interface TombView {
  /** The work is on: no city builds or grows. */
  working: boolean;
  /** Turn ends counted toward the tomb (kept across a pause). */
  turns: number;
  /** Turn ends the tomb needs. */
  target: number;
  /** The city the tomb would stand in if the work finished now (the capital, else the largest city). */
  site: CityId | null;
  /** The tomb's city, once it stands (in anyone's hands). */
  tomb: CityId | null;
  /** Why the next move (starting, or pausing while it is on) can't be ordered now. */
  blocker: string | null;
}
/** Rome's Colonia Victrix while none stands (core `rules::actions::ColoniaFoundersView`; own view only). */
export interface ColoniaFoundersView {
  /** The promotion level the founder needs. */
  level: number;
  /** The highest level among the empire's melee units. */
  best: number;
  /** Melee veterans of that level, in id order: each founds the Colonia on a site that counts. */
  founders: UnitId[];
}
interface BroadcastView { techs_each: number; blocker: string | null; receivers: PlayerId[] }
/** Free technologies the viewer has to choose (a rival's broadcast). */
export interface FreeTechsView {
  pending: number;
  from: PlayerId | null;
  /** Athens' Greece Captive: the captured city that granted them; null for a broadcast. */
  captured?: CityId | null;
  /** Technologies pickable now (prerequisites known); a pick can unlock more. */
  choices: TechId[];
}
/** A veteran the Sparta could retire (core `rules::actions::RetireVeteranView`). */
export interface RetireVeteranView {
  unit: UnitId;
  level: number;
  /** Why he can't retire where he stands; the action is offered only when null. */
  blocker: string | null;
}
/** The Sparta's Honour the Fallen (core `rules::actions::RetireView`). */
interface RetireView {
  retired: number;
  /** Veterans to retire. */
  target: number;
  /** The promotion level a veteran needs. */
  level: number;
  /** Own cities with an Agoge: where veterans retire. */
  shrines: CityId[];
  /** Every unit of the required level, in id order. */
  veterans: RetireVeteranView[];
}
/** One city's wild camp as Call the warbands would raise it now (core `WildSiteView`). */
interface WildSiteView { city: CityId; at: Hex }
/** The Celts's Call the warbands (core `rules::actions::WildView`). */
interface WildView {
  blocker: string | null;
  /** The camps the call would raise now, one per city with room. */
  sites: WildSiteView[];
  /** Cities with a camp in their territory now, and cities owned. */
  with_camp: number;
  cities: number;
  /** Turn of the last call; omitted before the first. */
  called_turn?: number;
}

/** The viewer's one-time actions (core `rules::actions::ActionsView`). */
export interface ActionsView {
  /** Egypt: the Royal Tomb (absent for every other empire). */
  tomb?: TombView | null;
  /** Rome: present while its goal is open (no Colonia Victrix stands). */
  colonia?: ColoniaFoundersView | null;
  broadcast?: BroadcastView | null;
  free_techs?: FreeTechsView | null;
  retire?: RetireView | null;
  wild?: WildView | null;
}

/** Core-calculated own-unit contributions to the army strength. */
export interface ArmyContribution {
  unit: UnitId;
  kind: UnitKind;
  strength: number;
  ranged: number;
  level: number;
  promotion_bonus: number;
  /** Lost to an easier AI's cut (zero or negative); omitted when zero. */
  handicap?: number;
  combat_strength: number;
  full_health: number;
  hp: number;
  value: number;
}


/** One active or interdicted Factory-to-Factory road corridor (`core::industry::CorridorView`). */
export interface CorridorView {
  from: CityId;
  to: CityId;
  production: number;
  path?: Hex[];
  blocked_at?: Hex | null;
}

/** Viewer's own working Industry (Beta) buildings and corridors (`core::industry::IndustryView`). */
export interface IndustryView {
  forge_cities?: CityId[];
  munitions_cities?: CityId[];
  factory_cities?: CityId[];
  chip_fab_cities?: CityId[];
  active_corridors?: CorridorView[];
}

/** What a mission hands over (core `missions::Prize`). */
/** `Food`: what the Inca, who use no Gold, get in its place. */
export type MissionPrize = { kind: 'Gold' | 'Food'; amount: number } | { kind: 'Units'; unit: UnitKind; count: number } | { kind: 'Building'; building: BuildingKind };
/** Where a mission stands for its empire (core `missions::Status`). `lost`: done once, but its city is held no longer. */
export type MissionStatus = 'locked' | 'available' | 'active' | 'scored' | 'lost';

/** One deed's progress (core `missions::DeedProgress`), in the order of the mission's `deeds` in the catalog. */
export interface DeedProgress {
  have: number;
  need: number;
  done: boolean;
  /** A Garrison: the units standing there this turn, and how many it asks for. */
  now?: [number, number];
  /** A saving of Gold, once some was spent: the Gold saved now, below 0 with less than at the start. `have` keeps the best. */
  saved?: number;
  /** What you can count yourself, now and to finish, where `have` and `need` are not it: a growing city's population, the great deed's own count, or the hold turns / steps of a Take or Concession deed. */
  total?: [number, number];
}

/** A way for your army to a city: moves it costs, how many steps of it are on water, and whose land it crosses (core `missions::reach::Way`). */
export interface MissionWay { cost: number; water?: number; through?: PlayerId[] }
/** Why a mission no longer names a city (core `Retarget`). */
export type MissionDrop = 'gone' | 'changed' | 'yours' | 'allied' | 'missed' | 'victor' | 'fallen' | 'barren';

/** The payment a mission asks a rival for in a Peace (core `missions::demand::DemandView`). */
export interface MissionDemand {
  payer: PlayerId;
  /** The resource it has to pay each turn. */
  resource?: NonNullable<Concession['resource']>;
  /** Or this much Gold at once. */
  gold?: number;
  /** Or this much Gold each turn; beside `gold`, either will do. */
  gold_per_turn?: number;
  /** Before it begins: what you lack of the resource for one use, and what the payer's known deposits bring a turn. */
  lacks?: number;
  output?: number;
  /** The payer's nearest city your army can get to, and the way. Your own missions only. */
  city?: CityId;
  way?: MissionWay;
  /** Every known city of the payer's your army can get to. */
  reach?: CityId[];
  /** Your army has fought the payer in this War. */
  fought?: boolean;
  /** Its cities your army took in this War and still holds. */
  taken?: CityId[];
  /** Cities you hold that a mission you began earlier waits to give back: a Peace that returns one counts for that mission. */
  claimed?: CityId[];
  done?: boolean;
}

/** A rival city a mission names (core `missions::TargetView`). Its name is public; how far it is, only your team's. */
export interface MissionTarget {
  city: CityId;
  name: string;
  /** Whom it has to be taken from. */
  owner: PlayerId;
  /** Your own city, held by that empire's army. */
  own?: boolean;
  /** No city of the kind the mission asks for is known, so this is the nearest of any. */
  stand_in?: boolean;
  /** How your army gets there now, on your own missions only. None when no known way is open. */
  way?: MissionWay;
  /** The turn your army took it, while the mission still waits for more. */
  taken?: number;
  /** The unit to bring home. */
  captor?: UnitId;
  /** Your army closed the ring the mission asks for around it. */
  ringed?: boolean;
  done?: boolean;
}

/** One of your own cities as a place for a mission: legal and nearest to done first, the rest with the reason. */
export interface MissionCity {
  wonders?: MissionWonderOption[];
  city: CityId;
  blocker?: string;
  /** Where each deed would stand on the first turn. With a blocker too, only another mission of yours stands in the way. */
  deeds?: DeedProgress[];
  /** What the city would make first for it, by itself. */
  next?: ProductionItem;
  /** The rival cities the mission would name if it began now. The same for every city of yours. */
  targets?: MissionTarget[];
}

/** Core `missions::DeedPreview`: the actions and landmark builds that come with the great deed's mission, in any city of yours. */
export interface DeedPreview {
  chapter: number;
  route: number;
  actions: ActionsView;
  builds?: { city: CityId; options?: MissionWonderOption[]; unavailable?: UnavailableOption | null }[];
}
/** Core `missions::MissionWonder`: one forecast and the other sites that share it. */
export interface MissionWonderOption { option: ProductionOption; other_sites: WonderPreview[] }

/**
 * A mission as the view shows it: all 16 of your own; for another empire only what is begun or done. Its words (name,
 * history, rules) are the engine's static catalog, `missions/catalog.ts`.
 */
export interface MissionView {
  muster?: [number, string];
  player: PlayerId;
  /** 1 to 8: one for each World Age from the Classical. */
  chapter: number;
  /** Which of that Age's two missions, 1 or 2. */
  route: number;
  status: MissionStatus;
  /** Why it is locked, or why it can't begin in any city: too few rival cities to name. */
  blocker?: string;
  /** Its city: always for your team, for a rival only where you have explored its tile. */
  city?: CityId;
  city_name?: string;
  /** The turn it began, or for a finished one the turn it was first done. */
  since?: number;
  /** Done once already: its prize comes only the first time, so doing it again gives only VP. */
  prize_given?: boolean;
  /** A later use for the building in this city, only on the first completion turn. */
  prize_use?: string;
  /** The rival cities it names, while under way. A rival's only where you know the city and its owner. */
  targets?: MissionTarget[];
  /** The payment it asks for: what it would ask for now, until it begins. */
  demand?: MissionDemand;
  /** Your units on its journey, with the cities each has been to. */
  travellers?: [UnitId, CityId[]][];
  /** Your team's missions under way. */
  deeds?: DeedProgress[];
  /** What its city makes next for it, by itself; your own missions under way only. */
  next?: ProductionItem;
  /** The city that counts as your capital while you have none, on your own missions whose rules speak of the capital. */
  stand_in?: CityId;
  /** Your own cities, for a mission you can begin or move. */
  cities?: MissionCity[];
}

export interface PlayerView {
  /** Watched, not played (AI against AI, or a spectator's whole-map view): omitted when false. */
  observer?: boolean;
  /** Printing Press passive map expansion reach and turns until the next +1 hex ring. */
  map_expansion?: { radius: number; turns_to_next_ring: number } | null;
  /** Missions (#3430): absent or empty in a game saved before they were the standard. */
  missions?: MissionView[];
  /** Newest open chapter you have yet to start. */
  mission_choice?: number;
  /** Your hand-run cities and provinces. */
  provinces?: ProvincesView;
  army_breakdown?: ArmyContribution[];
  rule_experiments?: RuleSwitches;
  /** The game started with the AI-only teams allied in pairs. Omitted when off. */
  ai_alliances?: boolean;
  diplomacy: DiplomacyView;
  turn: number;
  turn_limit: number | null;
  me: PlayerId;
  team: TeamId;
  width: number;
  height: number;
  /** Row-major (odd-r offset), index = row * width + col. */
  tiles: TileView[];
  units: UnitView[];
  cities: CityView[];
  failed_city_sites?: Hex[];
  /** Explored, otherwise-foundable tiles inside the real founding gap of a city; no city identity or center. */
  city_gap_blocked?: Hex[];
  /** Barbarian camps this team sees (`visible`) or remembers. Absent with barbarians off. */
  barbarian_camps?: BarbarianCampView[];
  players: PlayerPublic[];
  economy: EconomyView;
  /** Every stockpile: the strategic resources, revealed or not, then in Industry the goods. */
  stockpiles?: StockpileView[];
  /** Omitted for an observer's view. */
  stock_plan?: StockPlan | null;
  /** The world market, every material the game has (core `market::views`). */
  market?: MarketView[];
  /** Industry (Beta) works and road corridors (`core::industry::IndustryView`); omitted in standard games. */
  industry?: IndustryView | null;
  research: ResearchView;
  /** The newest World Age, 1-based (public; core `GameState::world_age`): it opens a chapter of missions for everyone. */
  world_age: number;
  development?: DevelopmentForecast | null;
  /** Your own faction goal's progress, for every faction: none once a Permanent goal is done, always there for a Live or Held one. Rivals' progress is private. */
  faction_goal?: FactionGoalView | null;
  /** The viewer's one-time actions and pending free technologies. */
  actions?: ActionsView;
  /** What beginning the great deed's mission this turn would open, while a city of yours can begin it. `missionsLaid` lays it over the view. */
  deed_preview?: DeedPreview | null;
  /** Every standing Yam Relay Station (public): whose it is, who holds it now (the owner of its city) and where. */
  courier_halls?: CourierHallView[];
  imperial_diwans?: ImperialDiwanView[];
  /** Every standing Colonia Victrix (public, through fog and on unexplored land): whose goal it is, who holds it, its city, place and name. */
  colonias?: GoalCityView[];
  /** Every standing Royal Tomb (public, as `colonias`). */
  royal_tombs?: GoalCityView[];
  /** Where each Royal Tomb under construction will stand (core `goals::tomb_site`), one per empire whose work is on (public). `holder` is the city's owner. */
  tomb_sites?: GoalCityView[];
  /** 3D road traffic in travel order. Own deliveries have the full known path and load. Other traffic has only visible stretches and a coarse rate. The sender’s era is 0-based. */
  caravans?: { path: number[]; load: number; era: number }[];
  /** The stretches in sight of the roads by which each empire that makes the current research cheaper sends its scholar, in travel order. `percent` is what they take off together. */
  scholars?: { from: PlayerId; path: number[]; era: number; percent: number }[];
  /** Your team's aircraft, each in one city's hangar (never on the map). */
  aircraft?: AircraftView[];
  /** Rival aircraft currently visible in a city's hangar; no private health. */
  air_sightings?: AirSightingView[];
  /** Aircraft previously seen in hangars or reported in a battle; the base may be unknown. */
  air_contacts?: AirContactView[];
  great_works?: GreatWorkView[];
  /** Byzantium's Buy a city (core `buy_city::buy_views`): a Byzantine viewer gets every known rival city with its own refusal; any other viewer gets the cities a met Byzantium could buy now, and its own cities that touch Byzantine land. Absent with the rule off. */
  city_buys?: CityBuyView[];
  cities_bought?: number;
  /** Where the Celts can hire soldiers, and whom (core `hire::view`). Absent for a people that trains its own. */
  hire?: HireView;
  /** Each living Byzantium's capital, public (core `buy_city::capital_views`). Absent with the fall of Constantinople off. */
  byzantine_capitals?: CapitalFallView[];
  standings: TeamStanding[];
  winner: TeamId | null;
  finished: boolean;
  /** True once a won game has been resumed after victory ("One more turn"). */
  continued_after_victory?: boolean;
  /** True once the players ended the game themselves ("End game"). */
  ended_early?: boolean;
  /**
   * The game's record (core `history::GameHistory`): complete once the game is finished. During play it is for the
   * charts, with only the VP of an empire you have not met and no places (`GameHistory::during_play`).
   */
  history?: GameHistory | null;
  /** Full map terrain in row-major tile order for the post-game map replay (present only when finished). */
  replay_terrain?: Terrain[];
}

// ---- buy_city.rs ----

/** One city's price for one Byzantium (core `buy_city::CityBuyView`). */
export interface CityBuyView {
  city: CityId;
  /** The Byzantium that would buy it. */
  buyer: PlayerId;
  price: number;
  /** Every line of the price; the parts sum to `price`. */
  breakdown: Breakdown;
  /** Why the buyer cannot buy the city now; absent when it can. */
  blocker?: string | null;
  /** The price's first step (base, population, buildings). */
  base_price?: number;
  /** The full Gold price of its buildings (Walls left out). */
  buildings_gold?: number;
  /** It holds a goal's held VP (the price doubles). */
  holds_goal?: boolean;
  /** Armed units of the owner's team in or next to it now. */
  guards?: number;
  /** The buyer's own view: Gold it lacks for the price when only its treasury blocks the purchase. */
  short_of_gold?: number;
}

/** A Byzantium's capital (core `buy_city::CapitalFallView`). */
export interface CapitalFallView {
  player: PlayerId;
  /** Whoever takes it ends the empire. */
  capital: CityId | null;
  /** How many of its other cities, of those you know, the fall would destroy now. Absent for none. */
  towns?: number;
  /** How many more cities it holds that you have not seen: no telling what becomes of them. Absent for none. */
  unseen?: number;
  /** Barbarian camps rise where the cities stood. Absent with barbarians off. */
  camps?: boolean;
  /** The usual conquest points, in hundredths, for your team if it takes the capital now, the cities it occupies included. Absent for none. */
  conquests?: number;
  /** What this turn's end would count against your team, with everything else it knows for certain (core `conquest_charge::Charge`). `points` is `cities` and `payments` once `position` weighs them. Absent with no `conquests`. */
  charge?: { cities: number; payments: number; position: Position; points: number };
  /** The teams you can tell could then unite against you. Absent for none. */
  joiners?: TeamId[];
  /** Others may be in reach too: it depends on cities you have not seen. Absent when not. */
  others?: boolean;
}

// ---- history.rs ----

/** One city's lifecycle change on the map (core `history::CityHistoryEvent`), for the post-game map replay. */
export type CityHistoryEvent =
  | { kind: 'Founded'; turn: number; tile: number; owner: PlayerId; name: string; capital?: boolean }
  | { kind: 'Transferred'; turn: number; tile: number; owner: PlayerId }
  | { kind: 'Removed'; turn: number; tile: number };

/** One record per empire per resolved turn plus the landmark events (core `history`). Entry i of a
 *  series describes the state after turn `first_turn + i`. Shown only after the game ends. */
export interface GameHistory {
  first_turn: number;
  /** Indexed by player id. */
  empires: EmpireHistory[];
  chronicle?: Chronicle[];
  /** Per-turn `[tileIndex, newOwner]` ownership deltas, parallel to `empires[p].vp`. */
  owner_deltas?: [number, PlayerId | null][][];
  /** City foundings, captures/transfers, and razes in turn order. */
  city_events?: CityHistoryEvent[];
}

export interface EmpireHistory {
  vp: number[];
  cities: number[];
  population: number[];
  /** Science produced that turn. */
  science: number[];
  /** Treasury after the turn. */
  gold: number[];
  /** The Strongest Army measure (combat value scaled by health). */
  army: number[];
  techs: number[];
  /** 1-based era; absent for history recovered from an older save's archive. */
  era?: number[];
  /** Production all cities made that turn; absent for a game recorded before it was kept. */
  production?: number[];
  /** Map tiles owned after the turn; absent for a game recorded before it was kept. */
  territory?: number[];
}

export type Chronicle =
  | { kind: 'Founded'; turn: number; player: PlayerId; city: string }
  | { kind: 'Liberated'; turn: number; by: PlayerId; from: PlayerId; city: string; freed_by?: PlayerId }
  | { kind: 'Captured'; turn: number; by: PlayerId; from: PlayerId; city: string }
  | { kind: 'Razed'; turn: number; by: PlayerId; from: PlayerId; city: string; ordered?: boolean; bombed?: boolean }
  | { kind: 'War'; turn: number; a: TeamId; b: TeamId; by?: TeamId | null }
  | { kind: 'Peace'; turn: number; a: TeamId; b: TeamId }
  | { kind: 'Era'; turn: number; player: PlayerId; era: number; first: boolean }
  | { kind: 'GreatWork'; turn: number; player: PlayerId; building: BuildingKind; city: string }
  | { kind: 'Wonder'; turn: number; player: PlayerId; wonder: Wonder }
  | { kind: 'Eliminated'; turn: number; player: PlayerId }
  | { kind: 'HoldStarted'; turn: number; team: TeamId }
  | { kind: 'HoldBroken'; turn: number; team: TeamId }
  | { kind: 'Won'; turn: number; team: TeamId; reason: string }
  | { kind: 'Drawn'; turn: number };

// ---- orders.rs ----

/** What an open air picker is choosing: a strike target, a rebase city or a tile to scout. */
export type AirPick = 'strike' | 'rebase' | 'recon';

export type Order =
  /** Mission trees: begin a mission in a city, move it to another (it starts over), or stop it (`city: null`). Free. */
  /** `undo` is the app's own, and the engine skips it: the orders a stop was given over, which "Keep going" goes back to (`missions/plan.ts`). */
  | { type: 'PursueMission'; target?: CityId; chapter: number; route: number; city: CityId | null }
  | { type: 'DeclareWar'; against: TeamId; breach?: boolean }
  /** Byzantium only, at War with `to`: pay the quoted price and begin an enforced Peace this turn. */
  | { type: 'BreakTreaty'; with: TeamId; agreement: Agreement }
  /** `gold` / `gold_per_turn` / `resources` (deals only): positive, the proposer pays/supplies; negative, the other team is asked to pay/supply. Omitted when 0/empty. */
  | { type: 'ProposeTreaty'; to: TeamId; kind: TreatyKind; gold?: number; gold_per_turn?: number; food_per_turn?: number; resources?: ResourceTerm[] }
  /** Peace naming the cities that change owner. */
  | { type: 'ProposeSettlement'; to: TeamId; cities: CityId[]; impose?: boolean; concession?: Concession | null }
  | { type: 'RespondToProposal'; proposal: number; accept: boolean; explanation?: DecisionExplanation }
  | { type: 'WithdrawProposal'; proposal: number }
  | { type: 'SetAutomation'; unit: UnitId; automation: Automation | null; path?: Hex[]; stop_reason?: ExploreStopReason | null }
  | { type: 'SetAutoFire'; unit: UnitId; enabled: boolean; target?: Hex | null }
  | { type: 'MoveUnit'; unit: UnitId; to: Hex }
  | { type: 'MoveUnitPath'; unit: UnitId; to: Hex; path: Hex[]; stop_on_block?: boolean }
  /** `until_healed`: rest like Sleep, then wake and ask for orders the turn HP is full. */
  | { type: 'SleepUnit'; unit: UnitId; until_healed?: boolean }
  | { type: 'SkipUnit'; unit: UnitId }
  | { type: 'FoundCity'; unit: UnitId }
  | { type: 'DisbandUnit'; unit: UnitId }
  | { type: 'Raze'; city: CityId; razing?: boolean }
  | { type: 'SetProduction'; city: CityId; item: ProductionItem }
  | { type: 'SetProvinceFocus'; province: number; focus: ProvinceFocus }
  | { type: 'JoinProvince'; city: CityId }
  | { type: 'RunByHand'; city: CityId | null }
  | { type: 'DeclineForge'; city: CityId }
  | { type: 'SetProductionQueue'; city: CityId; queue: ProductionItem[] }
  | { type: 'BuyItem'; city: CityId; item: ProductionItem }
  | { type: 'SetResearch'; tech: TechId }
  | { type: 'SetResearchQueue'; techs: TechId[] }
  | { type: 'SetResearchGoal'; tech: TechId | null }
  | { type: 'SetScienceConversion'; to: 'Gold' | 'Food' | 'Production' }
  /** The world market (core `market`): one order by hand per material each turn. Goods arrive next turn. */
  | { type: 'MarketBuy'; kind: SupplyKind; amount: number }
  | { type: 'MarketSell'; kind: SupplyKind; amount: number }
  /** Sell what is free above this every turn; null stops. Persists. */
  | { type: 'SetSellAbove'; kind: SupplyKind; above: number | null }
  | { type: 'SetStandingBuy'; kind: SupplyKind; rule: BuyRule | null }
  | { type: 'RangedAttack'; unit: UnitId; target: Hex }
  /** An aircraft in a city's hangar strikes a tile within its range (core `rules::air`). A striking Fighter does not intercept that turn. */
  | { type: 'AirStrike'; plane: UnitId; target: Hex }
  /** Stand down for one turn so incoming raids cannot interrupt repairs. */
  | { type: 'AirHeal'; plane: UnitId }
  /** An aircraft scouts a tile within its strike range: the tiles within `RULES.reconRadius` of it are visible next turn only, so a strike can be ordered then (core `rules::air`). It uses the aircraft's one order. */
  | { type: 'AirRecon'; plane: UnitId; target: Hex }
  /** An aircraft moves to another own city's hangar. */
  | { type: 'Rebase'; plane: UnitId; to: CityId }
  /** `to`: the line where there is a choice (a Biplane: 'Fighter' or 'Bomber'); omitted for the default line. */
  | { type: 'UpgradeAircraft'; plane: UnitId; to?: UnitKind }
  | { type: 'UpgradeUnit'; unit: UnitId }
  | { type: 'BuyTile'; city: CityId; tile: Hex }
  /** Buy Siege for a land military unit in own territory: its attacks do full damage to enemy Walls up to its owner's Siege level, until it is removed (core `rules::siege`). */
  | { type: 'UpgradeSiege'; unit: UnitId }
  /** Take equipped Siege off a unit in own territory. Its material goes back to the stockpile at once (core `rules::siege`). */
  | { type: 'RemoveSiege'; unit: UnitId }
  /** Choose one of the two A/B veteran specializations for a ground combat unit (core `Order::PromoteUnit`). */
  | { type: 'PromoteUnit'; unit: UnitId; perk: VeteranPerk }
  /** Rename a level 3+ ground combat veteran (core `Order::RenameUnit`). */
  | { type: 'RenameUnit'; unit: UnitId; name: string }
  /** Land military unit pillages an at-War empire's improved resource tile (core `Order::Pillage`). */
  | { type: 'Pillage'; unit: UnitId }
  | { type: 'Action'; action: GameAction }
  /** Give Gold to a living teammate (core `rules::gifts`): it moves after this turn's purchases, capped at the Gold left then. */
  | { type: 'GiveGold'; to: PlayerId; amount: number }
  /** Byzantium only: buy a bordering rival non-capital city at the end of the turn (core `buy_city`). The Gold goes to the seller. */
  | { type: 'BuyCity'; city: CityId }
  /** Celts under the peoples test: hire a soldier at a barbarian camp, or at the capital while no camp can stand (core `hire`). */
  | { type: 'HireUnit'; camp: Hex; kind: UnitKind }
  /** Join (`join`) or leave the coalition against `against`, the race panel's coalition target (core `diplomacy::pact`, rules 97). */
  | { type: 'Coalition'; against: TeamId; join: boolean };

/**
 * A one-time empire action (core `orders::Action`, serde tag "action"). One order carries them
 * all: `{ type: 'Action', action: { action: 'Broadcast' } }`.
 */
export type GameAction =
  /** Egypt, the Royal Tomb: start (or resume) the work (`build: true`) or pause it. */
  | { action: 'Tomb'; build: boolean }
  /** Athens, Share the Learning: every rival outside the team gains free techs of its choice. */
  | { action: 'Broadcast' }
  /** Spend a broadcast's free technologies (1 to the pending count, prerequisites already known). */
  | { action: 'ChooseFreeTechs'; techs: TechId[] }
  /** Sparta, Honour the Fallen: retire a veteran standing in an own Agoge city. */
  | { action: 'RetireVeteran'; unit: UnitId }
  /** Celts, Call the warbands: raise a barbarian camp in the territory of every Celts city. */
  | { action: 'CallTheWild' };


export interface OrderError {
  /** Index into the submitted orders. */
  index: number;
  message: string;
}

// ---- events.rs ----

/** Who fired or struck in a Battle: a unit id, or a city's automatic shot (untagged in core). */
export type BattleAttacker = UnitId | { city: CityId };

/** The attacking unit's id, or null when a city fired. */
export const attackerUnit = (a: BattleAttacker): UnitId | null => (typeof a === 'number' ? a : null);

type Defender =
  | { kind: 'Unit'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind }
  | { kind: 'City'; city: CityId; owner: PlayerId };

interface RuinResearch {
  tech: TechId; cost: number; progress_before: number; income: number;
  turns_saved: number | null; completes: boolean;
}
export type RuinReward =
  | { kind: 'Gold'; amount: number; balance: number; affordable: { city: CityId; item: ProductionItem; cost: number } | null }
  | { kind: 'Science'; amount: number; research: RuinResearch | null }
  | { kind: 'Population'; city: CityId; amount: number; population: number; yields: Yields }
  | { kind: 'FreeScout'; unit: UnitId };

export type Event =
  | { type: 'WonderDiscovered'; owner: PlayerId; at: Hex; wonder: Wonder; gold: number; science: number }
  | { type: 'WarDeclared' | 'PeaceEstablished'; relation: Relation }
  /** Cities annexed and sent home by a Peace. `fallen`: no Peace, that empire fell. */
  | { type: 'WarSettled'; ceded: SettledCity[]; returned: SettledCity[]; fallen?: PlayerId }
  /** Your team's weariness of its War with `enemy` passed 50, 100 or 150; told to your team alone. */
  | { type: 'WarWearied'; team: TeamId; enemy: TeamId; total: number }
  /** What a Peace promised: `paid` of `due` at once, or a payment each turn: the first, a short one, the first full one after it, or the last (`total` is all that arrived). `gold` came with the first. Without a resource, a payment each turn is Gold. */
  | { type: 'ConcessionDelivered'; proposal: number; from: PlayerId; to: PlayerId; gold?: number; /** What an imposed Peace asked for, when there was less. */ gold_due?: number;
      resource?: Resource | null; due?: number; paid?: number; at_once?: boolean; first?: boolean; /** The turn of the last payment. */ through?: number | null; total?: number | null }
  /** `fallen`: the empire whose fall ended the payments. Omitted when War did. */
  | { type: 'ConcessionCancelled'; proposal: number; from: PlayerId; to: PlayerId; /** Omitted for Gold. */ resource?: Resource | null; left: number; fallen?: PlayerId | null }
  /** The conquest points your team got this turn. */
  | { type: 'ConquestsCounted'; team: TeamId; conquest: Conquest; position: Position; total: number }
  /** An Alliance carried `team` into `ally`'s war: `relation` is `team`'s war with the enemy. */
  | { type: 'WarJoined'; relation: Relation; team: TeamId; ally: TeamId }
  | { type: 'CallToArms'; call: WarCall }
  | { type: 'CallAnswered'; call: WarCall; joined: boolean; effective_turn: number }
  | { type: 'CallLapsed'; call: WarCall; effective_turn: number; reason: string }
  /** Byzantium bought a rival's city: `paid` Gold went to `seller` and `city` transferred to `buyer`. */
  | { type: 'CityBought'; city: CityId; buyer: PlayerId; seller: PlayerId; paid: number }
  /** A Celtic soldier hired at the camp (or capital) on `camp`, now standing at `at` (core `hire`). */
  | { type: 'SoldierHired'; player: PlayerId; unit: UnitId; kind: UnitKind; camp: Hex; at: Hex; gold: number }
  /** The fall of Constantinople: `captor` took Byzantium's capital and ended the empire; every city in `cities` is destroyed (each also has its `CityRazed`), and `camps` says barbarian camps stand there. */
  | { type: 'CapitalFell'; player: PlayerId; captor: PlayerId; capital: CityId; cities: CityId[]; camps?: boolean }
  | { type: 'TreatyActivated'; relation: Relation }
  | { type: 'TreatyEnded'; treaty_id: number; a: TeamId; b: TeamId; effective_turn: number; reason: string }
  | { type: 'BordersOpened'; a: TeamId; b: TeamId; effective_turn: number }
  | { type: 'BordersClosed'; a: TeamId; b: TeamId; effective_turn: number; reason: string }
  | { type: 'TreatyBreached'; treaty_id: number; by: TeamId; with: TeamId; player: PlayerId; cost: number; effective_turn: number }
  | { type: 'TreatyPayment'; player: PlayerId; gold: number; cause: string; treaty_id: number | null; effective_turn: number }
  | { type: 'AllianceBetrayed'; betrayal: Betrayal }
  /** A coalition changed (core `Event::Coalition`): `team` joined or left, or (no team) it launched or dissolved. */
  | { type: 'Coalition'; target: TeamId; team?: TeamId; change: PactChange }
  | { type: 'ProposalCreated'; proposal: PeaceProposal }
  | { type: 'ProposalAccepted' | 'ProposalRejected' | 'ProposalWithdrawn' | 'ProposalExpired'; proposal: PeaceProposal; effective_turn: number }
  | { type: 'ProposalInvalidated'; proposal: PeaceProposal; effective_turn: number; reason: string }
  | { type: 'OrderSuperseded'; decision: SupersededOrder }
  | { type: 'UnitAwakened'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; at: Hex }
  | { type: 'UnitHealed'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; at: Hex }
  | { type: 'HealStopped'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; at: Hex }
  | { type: 'AutomationStopped'; unit: UnitId; owner: PlayerId; at: Hex; reason: ExploreStopReason }
  | { type: 'UnitMoved'; unit: UnitId; owner: PlayerId; from: Hex | null; to: Hex | null }
  | { type: 'MoveBlocked'; unit: UnitId; owner: PlayerId; at: Hex | null; toward: Hex | null; reason: string }
  | { type: 'CityReinforced'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; city: CityId; at: Hex }
  | { type: 'Bounce'; units: UnitId[]; tile: Hex }
  | { type: 'AttackPursuit'; unit: UnitId; owner: PlayerId; at: Hex; target: UnitId; target_owner: PlayerId; target_kind: UnitKind; target_at: Hex | null; outcome: PursuitOutcome }
  | {
      type: 'Battle';
      /** A unit id, or `{ city }` for a city's automatic shot (cities fire back). */
      attacker: BattleAttacker;
      attacker_owner: PlayerId;
      defender: Defender;
      at: Hex;
      /**
       * Where the attacker stood: the shooter's or striking city's tile, or the tile a melee attacker
       * struck from. Absent when the viewer's team saw neither that tile nor the attacker's side.
       */
      attacker_at?: Hex;
      attacker_strength: Breakdown;
      defender_strength: Breakdown;
      damage_to_attacker: number;
      damage_to_defender: number;
      attacker_roll: number;
      defender_roll: number;
      attacker_hp_after: number;
      defender_hp_after: number;
      ranged: boolean;
      /** The report identifies an aircraft attack, but may hide its exact kind. */
      air_strike?: boolean;
      meeting: boolean;
      /** A melee hit on a unit moving away (G21): no fortification; if it survived, it went on. */
      defender_leaving?: boolean;
      /** Supported defence (#5148): how many supporters took part of this hit. Omitted when 0. */
      support_shared?: number;
      /** Supported defence (#5148): how much of `damage_to_attacker` came from supporters. Omitted when 0. */
      support_reply?: number;
      /** City overflow (#5155): health this hit took from the garrison behind the city. Omitted when 0 or when the garrison was the direct target. */
      garrison_loss?: number;
    }
  | { type: 'UnitDestroyed'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; at: Hex; unit_name?: string | null }
  | { type: 'UnitDisbanded'; unit: UnitId; owner: PlayerId; reason: string; }
  | { type: 'SettlerCaptured'; unit: UnitId; from: PlayerId; to: PlayerId; at: Hex }
  | { type: 'CityFounded'; city: CityId; owner: PlayerId; name: string; at: Hex }
  | { type: 'CityGrew'; city: CityId; owner: PlayerId; population: number }
  | { type: 'CityStarved'; city: CityId; owner: PlayerId; population: number }
  | { type: 'CityLiberated'; city: CityId; from: PlayerId; to: PlayerId; at: Hex; by?: PlayerId }
  /** Limited wars: a guard left its ally's freed city without an order. `at`: the city. `lost`: no tile was free, so it was disbanded. */
  | { type: 'GuardLeft'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; city: CityId; city_owner: PlayerId; at: Hex; lost: boolean; why: 'Relieved' | 'Attacked' | 'AllianceEnded' | 'WarBegan' }
  /** `decisive` (also on `CityRazed`): the empires your team's blow ended this turn. Core decides it from the full log. */
  | { type: 'CityCaptured'; food?: number; city: CityId; from: PlayerId; to: PlayerId; bounty?: number; decisive?: PlayerId[] }
  | { type: 'AthensCityCaptured'; city: CityId; from: PlayerId; to: PlayerId }
  | { type: 'WallsBreached'; city: CityId; owner: PlayerId; by?: PlayerId | null }
  | { type: 'CapitalTaken'; captor: PlayerId; capital: CityId; name: string }
  /** Team only: Gold one empire gave a teammate, after this turn's purchases. */
  | { type: 'GoldGiven'; from: PlayerId; to: PlayerId; amount: number }
  | { type: 'CapitalLost'; player: PlayerId; capital: CityId; name: string }
  /** Rules 141: shots or air strikes killed population in a city at 0 health with nobody in it (public). */
  | { type: 'CityBombarded'; city: CityId; owner: PlayerId; by: PlayerId; at: Hex; population_lost: number; population_left: number; /** Of `population_lost`, what air strikes killed after the garrison fell (rules 147). */ overkill?: number }
  | { type: 'CityRazed'; food?: number; city: CityId; from: PlayerId; by: PlayerId; at: Hex; original_capital?: boolean; sack_gold?: number; camp?: Hex; ordered?: boolean; occupied?: boolean; decisive?: PlayerId[] }
  | { type: 'CityRazeTick'; food?: number; city: CityId; owner: PlayerId; from: PlayerId; at: Hex; population_left: number; gold?: number }
  | { type: 'BuildingDismantled'; city: CityId; owner: PlayerId; building: BuildingKind; reason: string }
  /** Your team's purchase at the world market. */
  | { type: 'MarketBought'; player: PlayerId; kind: SupplyKind; amount: number; gold: number; standing?: boolean }
  /** Your team's sale at the world market; `standing`: the part its standing sale sold. */
  | { type: 'MarketSold'; player: PlayerId; kind: SupplyKind; amount: number; standing?: number; gold: number }
  | { type: 'ItemBought'; city: CityId; owner: PlayerId; item: ProductionItem; gold: number }
  | { type: 'ProductionCompleted'; city: CityId; owner: PlayerId; item: ProductionItem }
  | { type: 'MegaprojectStarted'; city: CityId; owner: PlayerId; building: BuildingKind }
  | { type: 'TechResearched'; player: PlayerId; tech: TechId }
  /** An empire entered an era, the turn the previous era's last technology landed (public). `era` is 1-based (2 Classical .. 9 Future); `first`: first empire into it. */
  | { type: 'EraEntered'; player: PlayerId; era: number; first: boolean }
  | { type: 'RecursiveAiAgain'; player: PlayerId; percent: number }
  | { type: 'ResearchQueueAdvanced'; player: PlayerId; next: TechId | null }
  | { type: 'TileClaimed'; city: CityId; owner: PlayerId; tile: Hex }
  | { type: 'TileReleased'; city: CityId; owner: PlayerId; tile: Hex }
  | { type: 'TileBought'; city: CityId; owner: PlayerId; tile: Hex; gold: number }
  /** A same-turn purchase of this tile lost to another empire's city, decided by `rule`; no Gold was spent. */
  | { type: 'TileBuyLost'; city: CityId; owner: PlayerId; tile: Hex; winner: PlayerId; winner_city: CityId; rule: TileContestRule }
  | { type: 'CityLooted'; city: CityId; owner: PlayerId; at: Hex; gold: number; population_lost: number }
  | { type: 'TilePillaged'; raider: PlayerId; unit: UnitId; unit_kind: UnitKind; owner: PlayerId; city: CityId | null; at: Hex; improvement: ImprovementKind; gold: number; healed: number; food?: FoodReward | null }
  | { type: 'TilesReassigned'; from: CityId; to: CityId; owner: PlayerId; tiles: Hex[] }
  | { type: 'AircraftRebased'; plane: UnitId; owner: PlayerId; kind: UnitKind; from: CityId; to: CityId }
  | { type: 'RuinExplored'; unit: UnitId; owner: PlayerId; at: Hex; reward: RuinReward }
  | { type: 'GreatWorkCompleted'; player: PlayerId; of: PlayerId; building: BuildingKind; again: boolean }
  | { type: 'GreatWorkLost'; player: PlayerId; of: PlayerId; building: BuildingKind }
  /** World Ages: an Age began, so its missions are open to every empire. `era` is 1-based; `first` entered it first. Public. */
  | { type: 'AgeBegan'; era: number; first: PlayerId }
  /** Mission trees: work on a mission began in `city`, called `name`. Your own team only. */
  | { type: 'MissionBegun'; player: PlayerId; chapter: number; route: number; city: CityId; name: string; asks?: [PlayerId, Pick<MissionDemand, 'resource' | 'gold' | 'gold_per_turn'>] }
  /** A mission begun names a rival city: told to the mission's team and to the named empire's. Or, without a city, it no longer names `old` and goes on: your own team only. */
  | { type: 'MissionTarget'; player: PlayerId; chapter: number; route: number; city?: CityId; name?: string; owner?: PlayerId; old?: string; why: 'found' | MissionDrop }
  /** A mission ended by itself: too few of the cities it named are left. `lost`: those that went this turn. Your own team only. */
  | { type: 'MissionCancelled'; player: PlayerId; chapter: number; route: number; lost?: [string, MissionDrop][]; payer?: [PlayerId, MissionDrop] }
  /** No known way leads your army to a mission's cities any more. It goes on. Your own team only. */
  | { type: 'MissionCutOff'; player: PlayerId; chapter: number; route: number }
  /** A mission scored. `again`: it was done before and its city is held again. Public. */
  | { type: 'MissionCompleted'; player: PlayerId; chapter: number; route: number; city: CityId; name: string; vp: number; again?: boolean; prize?: MissionPrize }
  /** `name` is the city. `vp` 0: unfinished work ended with its city (your own team only); otherwise a held mission's VP went (public). */
  | { type: 'MissionLost'; player: PlayerId; chapter: number; route: number; name: string; vp: number }
  | { type: 'FlowerWars'; city: CityId; owner: PlayerId; population: number }
  | { type: 'MandekaluLoot'; player: PlayerId; victim: UnitKind; at: Hex; materials: [SupplyKind, number][] }
  /** Egypt started (or resumed) work on its Royal Tomb, with `turns` already counted. Public. */
  | { type: 'TombStarted'; player: PlayerId; turns: number }
  /** Egypt paused work on its Royal Tomb with `turns` counted (the count is kept). Public. */
  | { type: 'TombPaused'; player: PlayerId; turns: number }
  /** The Royal Tomb stands in `city`: 2 VP to whoever holds it. Public. */
  | { type: 'TombRaised'; player: PlayerId; city: CityId; name: string; at: Hex }
  /** Mali began its Great Hajj: 10 consecutive turns of city and deposit Gold split among met Gold-using rivals. Public. */
  | { type: 'HajjStarted'; player: PlayerId }
  /** Mali's Great Hajj ended (completed after 10 consecutive turns, or interrupted early). Public. */
  | { type: 'HajjEnded'; player: PlayerId; completed: boolean }
  | { type: 'SignalBroadcast'; from: PlayerId; receivers: PlayerId[]; techs_each: number }
  | { type: 'RoadsLaid'; owner: PlayerId; city: CityId; at: Hex; linked: number }
  | { type: 'VeteranRetired'; player: PlayerId; unit: UnitId; kind: UnitKind; city: CityId; retired: number; of: number }
  | { type: 'WildCalled'; player: PlayerId; camps: number }
  | { type: 'FreeTechsChosen'; player: PlayerId; from: PlayerId | null; techs: TechId[] }
  | { type: 'UnitUpgraded'; unit: UnitId; owner: PlayerId; to: UnitKind; gold: number }
  /** A unit was given Siege (core `Event::SiegeBought`). */
  | { type: 'SiegeBought'; unit: UnitId; owner: PlayerId; gold: number }
  /** A unit's Siege was removed (core `Event::SiegeRemoved`). */
  | { type: 'SiegeRemoved'; unit: UnitId; owner: PlayerId }
  | { type: 'BarbarianCampSpawned'; camp: number; at: Hex }
  | { type: 'BarbarianCampDiscovered'; camp: number; team: TeamId; at: Hex }
  | { type: 'BarbarianScoutSpotted'; unit: UnitId; city: CityId; owner: PlayerId; at: Hex }
  | { type: 'BarbarianRaidLaunched'; camp: number; city: CityId; owner: PlayerId; direction: string }
  /** `bombed` (rules 141): blown up by a shot or air strike on the empty camp, for no Gold. */
  | { type: 'BarbarianCampCleared'; camp: number; at: Hex; by: PlayerId; unit: UnitId | null; gold: number; bombed?: boolean; food?: FoodReward | null }
  /** A strategic source became usable near `city` (or, with no city, a tech revealed it with none in your borders). */
  | { type: 'ResourcesRevealed'; player: PlayerId; resource: Resource; city: CityId | null; sources: number; supply: number }
  /** A deposit the empire mines runs out in `turns` turns. */
  | { type: 'DepositLow'; player: PlayerId; resource: Resource; city: CityId | null; at: Hex; left: number; turns: number }
  /** A deposit the empire mined ran out this turn. */
  | { type: 'DepositEmpty'; player: PlayerId; resource: Resource; city: CityId | null; at: Hex }
  | { type: 'UnitPromoted'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; level: number; healed: number; at: Hex }
  | { type: 'UnitSpecialized'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; perk: VeteranPerk; at: Hex }
  | { type: 'UnitNamed'; unit: UnitId; owner: PlayerId; unit_kind: UnitKind; name: string; deed: NameDeed; place: string; at: Hex }
  | { type: 'SpartaConquest'; city: CityId; player: PlayerId; units_healed: number }
  | { type: 'OrderFailed'; player: PlayerId; reason: string }
  | { type: 'PlayerEliminated'; player: PlayerId; rebels?: number }
  /** A team reached its VP target and now has to hold it for `turns_needed` turns. Public to every player. */
  | { type: 'VictoryHoldStarted'; team: TeamId; vp: number; target: number; turns_needed: number }
  /** A team that was holding its VP target dropped below it (or was eliminated): its count is back to zero. Public. */
  | { type: 'VictoryHoldBroken'; team: TeamId; turns_held: number; vp: number; target: number }
  | { type: 'GameWon'; team: TeamId; reason: string }
  | { type: 'ProvinceFormed'; owner: PlayerId; city: CityId; name: string; at: Hex }
  | { type: 'GameDrawn'; reason: string };


// ---- forecast.rs ----

export interface BattleForecast {
  /** City that gains 1 population if this unit survives and helps kill the defender. */
  flower_wars_city?: CityId;
  /** City forecast including other accepted strikes, attached by warForecast for the air picker. */
  air_assault?: CityAssaultForecast;
  liberated_to?: PlayerId;
  garrison_at_risk?: boolean;
  ranged: boolean;
  attacker_strength: Breakdown;
  defender_strength: Breakdown;
  /** 0-100: chance the defender is destroyed (or a city drops to 0 HP). */
  win_chance: number;
  /** 0-100: chance the attacker is destroyed. */
  loss_chance: number;
  expected_damage_to_attacker: number;
  expected_damage_to_defender: number;
  attacker_hp: number;
  defender_hp: number;
  /** The attacked city fires back this turn: present when the attacker starts within two tiles. */
  city_strike?: CityStrikeForecast;
  /**
   * The attacked city's visible garrison (core `combat::city_tile_defender`). `shielded`: the city
   * has HP, takes this attack, and the garrison takes no damage. Otherwise the garrison is the
   * defender, and a melee win against it captures the city.
   */
  garrison?: GarrisonForecast;
  /** Gold a Celtic attacker takes by capturing this city: 60 per population, nothing else (core `economy::celts_sack_gold`). */
  sack_gold?: number;
  /** What the city's Walls do to this attack (core `WallsForecast`); absent when the target is not a walled city. */
  walls?: WallsForecast;
  /** The attacker's own share of its damage to the city's HP, before Walls, when not all of it (core `data::city_hp_damage_percent`: a Biplane 50). */
  city_hp_percent?: number | null;
  /** An air strike on a city with an Air Defence: the strike is met and does not land (core `forecast::AirDefenceForecast`); absent for a Stealth Bomber, which passes it. */
  air_defence?: AirDefenceForecast;
  /** Set by the app, not the core (map/warForecast.ts `warForecast`): the city's Air Defence meets another strike of yours, so this one passes it. */
  air_defence_spent?: true;
  /** Set by the app beside either of the two above: a teammate's older aircraft in reach could meet the Air Defence first, and the view never shows their orders. */
  air_defence_teammate?: true;
  /** Client-side (`warForecast`): what a strike a teammate's may shield does to a fallen city's people if it lands. */
  landed?: Pick<BattleForecast, 'bombard' | 'spill'>;
  /** Rules 141 (core `forecast::BombardForecast`): a shot or strike on a hostile city at 0 health with nobody in it kills population; on an empty barbarian camp it destroys the camp. */
  bombard?: BombardForecast;
  /** Rules 147: this air strike kills the city's fallen garrison with damage to spare, so it also kills population (core `BattleForecast::spill`). */
  spill?: BombardForecast;
}

/** Core `forecast::BombardForecast`: one population per hit, never its last; an empty camp destroyed outright. No XP, no Gold. */
export interface BombardForecast {
  population: number;
  /** 0: only its last population is left, which ranged attacks can't kill. */
  population_lost: number;
  camp?: boolean;
  /** Population your other attacks ordered on the city already kill (bombard.ts `afterOrderedHits`). The core counts this hit alone. */
  earlier?: number;
}

/** Core `forecast::AirDefenceForecast`: the duel an Air Defence fights in a Fighter's place. The Air Defence takes no damage. */
export interface AirDefenceForecast {
  interceptor_strength: number;
  striker_strength: number;
  /** What each strength is made of. */
  interceptor_parts?: [string, number][];
  striker_parts?: [string, number][];
  expected_damage_to_attacker: number;
  loss_chance: number;
}

/** Core `forecast::WallsForecast`: the city's walls tier (1 through 9 Walls levels), the siege tier of the attacker (0 when it has no Siege) and the percent of its damage the attack deals to the Walls bar (the city's HP behind it takes the hit in full). `built_in`: the attacker is an Industrial or later land unit, whose Siege is built in (core `data::built_in_siege`). */
interface WallsForecast {
  tier: number;
  covered: number;
  percent: number;
  built_in?: boolean;
  /** The Walls bar before the attack and its full size. */
  hp?: number;
  max_hp?: number;
  /** Average damage this attack does to the bar (counted in `expected_damage_to_defender`). */
  expected_damage?: number;
  /** 0-100: chance this attack breaks the Walls. */
  break_chance?: number;
}

interface GarrisonForecast {
  unit: UnitId;
  owner: PlayerId;
  kind: UnitKind;
  hp: number;
  shielded: boolean;
}

/**
 * A city's automatic shot in the ranged phase. Each city fires once per turn at the visible
 * hostile military unit within two tiles with the lowest HP.
 */
export interface CityStrikeForecast {
  city: CityId;
  city_strength: Breakdown;
  /** The attacker's defense where it stands now. */
  attacker_defense: Breakdown;
  damage: number;
}

// ---- state.rs (setup) ----

/**
 * The AI level as the engine, saves, online rooms and uploaded games store it. These are the old names, one step
 * off the screen: 'Hard' is Normal, 'Normal' is Easy and 'Easy' is Very Easy. They never change, so old games still
 * load. Show a level only through `LEVEL_LABEL` (`lobby.ts`).
 */
export type AiDifficulty = 'Easy' | 'Normal' | 'Hard';

export interface PlayerSetup {
  name: string;
  faction: Faction;
  team: TeamId;
  is_human: boolean;
  /** AI players only; omitted means the stored 'Normal' (Easy on screen). */
  difficulty?: AiDifficulty;
  /** Training (AI at the stored 'Hard' only): its battles are searched. Omitted when false. */
  search?: boolean;
}

export interface GameSetup {
  /** u64 as a decimal string. */
  seed: string;
  width: number;
  height: number;
  players: PlayerSetup[];
  turn_limit: number | null;
  /** Legacy all-war start (Proxy benchmark only); omitted when false. */
  legacy_all_war?: boolean;
  /** Civ 6 style barbarian camps. Omitted (off) in setups from before barbarians existed. */
  barbarians?: boolean;
  /** The teams with no human seat start in Alliances of two (core `GameSetup::ai_alliances`). Omitted when off. */
  ai_alliances?: boolean;
  /** Deals (rules 61): Gold in offers, gifts to any met empire not at War, Open Borders. Omitted when off. */
  deals?: boolean;
  /** Industry (Beta) (#3333): uneven Coal/Oil fields, Steel and Machines, and road corridors. Omitted when off. */
  industry?: boolean;
  /** Core rule experiments (only the switches the app reads); omitted when all default. */
  rule_experiments?: RuleSwitches;
}

/** The core rule switches the app reads. */
export interface RuleSwitches {
  faction_rules_off?: string[];
  start_met?: boolean;
  start_settlers?: number;
  tech_cost_percent?: number;
  walls_cost?: number;
  vp_target?: number;
  /** Experiment: a city can't buy a military unit while an enemy unit at War is within 2 tiles. */
  no_purchase_under_threat?: boolean;
  /** Opt-in Industry (Beta) mode (#3333): uneven Coal/Oil fields, Steel & Machines chain, and road corridors. */
  industry?: boolean;
  colonies?: boolean;
  /** New rules for peoples, a playtest (#5298, #5296, #5308, #5295). */
  peoples_test?: boolean;
}

/** Core `hire::HireView`. */
export interface HireView {
  sites: HireSite[];
  /** Every soldier whose technology is known, the oldest first. */
  soldiers: HireOption[];
  /** The turn at whose end a camp may appear in your land, while you know of room for one. */
  next_camp?: number;
  /** What one more soldier of any kind adds to upkeep. */
  upkeep?: UpkeepPreview;
}
export interface HireSite {
  at: Hex;
  /** The capital, hiring while no camp can stand. */
  capital?: boolean;
  /** Where the soldier would appear as things stand. Absent with no free tile. */
  soldier_at?: Hex;
}
export interface HireOption {
  unit: UnitKind;
  gold: number;
  costs?: { kind: SupplyKind; amount: number }[];
  /** Why it can't be hired now, before this turn's orders. */
  blocker?: string;
  /** Only Gold or materials are missing, which this turn's orders may change. */
  short?: boolean;
}

/** What end_turn returns. `turn` is the turn just resolved; `hash` is a u64 as a decimal string. */
export interface TurnResult {
  turn: number;
  events: Event[];
  /** Local clients filter separately for each human player. Online events are already filtered. */
  events_by_player?: Record<PlayerId, Event[]>;
  hash: string;
  finished: boolean;
  winner: TeamId | null;
  /** Training mode: log lines from the resolution (human positions, realised outcomes). */
  training_lines?: string[];
}

export interface DevelopmentForecast {
  cities: number;
  tall_cities: number;
  growth: { city: CityId; population: number; turns_to_six?: number | null; turns_to_eight: number | null }[];
  /** First simultaneous pair at population 8+ if current yield conditions hold; null beyond the game's expected length from now. */
  tall_turns: number | null;
}
/** An aircraft in a city's hangar (core `view::AircraftView`). */
/** Core `view::AircraftUpgradeOption`: a line the aircraft can upgrade along now (`via`, the order's `to`), the form it becomes and the Gold. */
export interface AircraftUpgradeOption { via: UnitKind; to: UnitKind; cost: number }
export interface AircraftView { id: UnitId; owner: PlayerId; kind: UnitKind; city: CityId; hp: number; level?: number; xp?: number | null; xp_next?: number | null;
  /** Chosen air veteran specializations (core `rules::promotion`). */ promotions?: VeteranPerk[];
  /** The two air promotions ready to choose, if any (`Order::PromoteUnit`, a free action). */ promotion_choices?: [VeteranPerk, VeteranPerk] | null;
  /** Its nose-art name, earned with its third air promotion or chosen by its owner. */ name?: string | null;
  /** Strikes and air duels fought, enemy units destroyed. */ record?: BattleRecord;
  upgrade_cost?: number | null; upgrade_options?: AircraftUpgradeOption[]; /** What it regains on a turn it rests in its hangar (no order, no interception). */ resting_heal?: Breakdown }
export interface AirSightingView { owner: PlayerId; kind: UnitKind; city: CityId }
export interface AirContactView { owner: PlayerId; kind?: UnitKind | null; turn: number; city?: CityId | null }

export interface CourierHallView {
  of: PlayerId;
  holder: PlayerId;
  city: CityId;
  tile?: Hex;
}
export interface ImperialDiwanView { of: PlayerId; holder: PlayerId; city: CityId }
/** A city that carries a people's great deed (core `view::GoalCityView`): Rome's Colonia Victrix, Egypt's Royal Tomb. */
export interface GoalCityView { of: PlayerId; holder: PlayerId; city: CityId; at: Hex; name: string }

export interface FactionGoalView {
  value: number;
  target: number;
  /** The measure in plain words, written by the core ("3 of 5 Ruhr Foundries"). */
  label: string;
  /** A Live goal scores only while it holds, and can be lost. */
  live: boolean;
  /** It scores now. */
  done: boolean;
}
export interface GreatWorkView {
  player: PlayerId;
  /** The world wonders this empire built that still stand, whoever holds them now. */
  built: BuildingKind[];
  building: BuildingKind | null;
  city: CityId | null;
  progress: number;
  cost: number;
  production_per_turn: number;
  turns: number | null;
  blocker: string | null;
}

/** Compact map payload. Detailed explanations are requested only for the inspected hex. */
export interface SettlementScore {
  pos: Hex;
  score: number;
  /** The site's absolute value and band (core `SiteBand`): the same for any Settler on any map. */
  quality: number;
  band: SiteBand;
  /** A visible foreign border makes an unseen city within spacing range possible. */
  border_risk: boolean;
  /** Rome only: this founder, founding here, founds the Colonia Victrix (core `goals::known_colonia_site`). Absent when false. */
  colonia?: boolean;
  rank: number | null;
  travel_turns: number | null;
}

export const SITE_BANDS = ['Poor', 'Fair', 'Good', 'Great', 'Exceptional'] as const;
export type SiteBand = typeof SITE_BANDS[number];

/** Why a tile is not a legal city site (core `SiteBlocker`, serde's external tagging). */
export type SiteBlocker =
  | 'Unexplored' | 'FailedBefore' | 'CityTooClose'
  | { Water: Terrain } | { Impassable: Terrain } | { Wonder: Wonder }
  | { Foreign: PlayerId }
  | { TooClose: { city: string; owner: PlayerId; distance: number } };

export interface SettlementSite extends SettlementScore {
  breakdown: { label: string; value: number }[];
  potential_yields: Yields;
  center_yields: Yields;
  /** Ring-one tiles a city founded here would own and work from the start (all of them, in hex order). */
  ring_one: { pos: Hex; terrain: Terrain; yields: Yields }[];
  terrain_bonus: Yields;
  defense_bonus: number;
  nearest_city: number | null;
  foreign_tiles: number;
  own_border_tiles: number;
  unknown_tiles: number;
  threats: number;
  /** Known resources and unowned wonders within the work radius that make up the quality. */
  /** `value`: what a strategic deposit adds to the quality, more for a bigger one. */
  resources: { resource: Resource; distance: number; value: number }[];
  wonders: { wonder: Wonder; distance: number; value: number }[];
  /** What the new city would gain and lose on its first turn. */
  founding?: SiteFounding;
}

/** `count`: linked cities (the network) or tiles from the capital (corruption). `yields`: gained or lost, never signed; all 0 is a known zero, absent is not known. */
export interface FoundingChange { count: number; percent: number; yields?: Yields }
export interface SiteFounding { network?: FoundingChange; corruption?: FoundingChange; wonders?: [Wonder, Yields][] }
