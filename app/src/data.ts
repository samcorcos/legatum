// UI-side copy of the display data in crates/core/src/data.rs and the first-playable spec.
// Numbers here are only for display fallbacks and the client-side path preview; the core is
// authoritative for every rule.
import type {
  BuildingKind,
  Faction,
  ImprovementKind,
  ManufacturedGood,
  PlayerView,
  ProductionItem,
  Resource,
  RuleSwitches,
  TechId,
  Terrain,
  UnitClass,
  UnitKind,
  Yields,
} from './types';
import { industryBuildingRecipe } from './industry';
// The attribute lets Node's ESM loader (Playwright specs import data.ts) load it, as Vite does.
import coreRules from './rules.generated.json' with { type: 'json' };

/** Offline presentation data exported and checked by crates/ai/tests/ui_rules.rs. */
export const RULES = coreRules;

/** The turn the game ends on: the configured limit, else the default (core `data::DEFAULT_TURN_LIMIT`, rules 62). */
export const effectiveTurnLimit = (limit: number | null | undefined): number => limit ?? RULES.defaultTurnLimit;

/** The turn limit joins the turn label only in the last turns of a long game; before that it lives in the tooltip
 *  (user, 2026-11-15). A short game shows it throughout. */
const FINAL_TURNS = 25;
export function showsTurnLimit(turn: number, lastTurn: number): boolean {
  return turn <= lastTurn && (lastTurn <= 2 * FINAL_TURNS || lastTurn - turn <= FINAL_TURNS);
}
type UnitNumbers = Pick<(typeof UNIT_STATS)[UnitKind], 'cost' | 'moves' | 'strength' | 'ranged' | 'range' | 'military' | 'requires' | 'upgradesTo'>;
type BuildingNumbers = Pick<(typeof BUILDING_STATS)[BuildingKind], 'cost' | 'yields' | 'cityStrength' | 'requires' | 'warBuilding'>;
const factionUnitStats = RULES.factionUnitStats as Record<Faction, Record<UnitKind, UnitNumbers>>;
const standardUnitStats = RULES.standardUnitStats as Record<Faction, Record<UnitKind, UnitNumbers>>;
const factionBuildingStats = RULES.factionBuildingStats as Record<Faction, Record<BuildingKind, BuildingNumbers>>;
const standardBuildingStats = RULES.standardBuildingStats as Record<Faction, Record<BuildingKind, BuildingNumbers>>;
/** What a Fighter on guard does, in the one wording every surface uses (build card, ready card, Air wing, Guide). */
export const interceptRule = (kind: UnitKind = 'Fighter'): string =>
  `intercepts enemy air strikes within ${RULES.unitStats[kind].range} tiles of its city, ${kind === 'StealthFighter' ? 'a Stealth Bomber\u2019s included' : 'except a Stealth Bomber\u2019s'}. Fighters duel first. Each remaining Fighter stops one Bomber without taking damage`;
const CALENDAR_LABELS = RULES.calendarLabels as readonly string[];
/** The display year of a turn, "1040 AD" (core `calendar::calendar_label`, exported with the rules; display only, never a rule). */
export const calendarLabel = (turn: number): string => CALENDAR_LABELS[Math.min(Math.max(0, Math.floor(turn)), CALENDAR_LABELS.length - 1)];
/** The one plain line that explains the year wherever it is shown. */
export const CALENDAR_NOTE = 'The year follows the turn number and changes nothing in the game.';
export const CAPTURE_RESISTANCE_TURNS: number = RULES.captureResistanceTurns;
export const ignoresWounds = (faction: Faction | undefined, kind: UnitKind): boolean =>
  !!faction && (RULES.woundImmunity[faction] as readonly string[]).includes(kind);

/** Every unit kind in core `UnitKind::ALL` order (exported with the rules). */
export const UNIT_KINDS: UnitKind[] = RULES.unitOrder as UnitKind[];
/** The class rule on a unit from the World War era or later (core `combat::triangle_applies`: both units must be from before it). */
export const NO_CLASS_BONUS = 'No class bonuses for or against it.';
/** The class bonus (core `combat::CLASS_BONUS_PERCENT`): the percent of its base strength a unit gains against the class it beats. */
export const CLASS_BONUS_PERCENT: number = RULES.classBonusPercent;
/** Core `combat::MOUNTED_CITY_PENALTY_PERCENT`: the percent of its base strength a pre-World War mounted unit loses charging a city. */
export const MOUNTED_CITY_PENALTY_PERCENT: number = RULES.mountedCityPenaltyPercent;
/** Display names of every unit kind (core `data::unit_name`). An identifier is the PascalCase of its display name. */
export const UNIT_NAME = RULES.unitNames as Record<UnitKind, string>;
/** Moves of every mounted unit (core `data::MOUNTED_MOVES`). */
export const MOUNTED_MOVES: number = RULES.mountedMoves;
/** The Tank's moves (core `data::TANK_MOVES`): one more than the rest of the mounted class; the Autonomous Armour has one more again. */
export const TANK_MOVES: number = RULES.tankMoves;
/** The EarlyTank's moves (core `data::EARLY_TANK_MOVES`): the first armour is slow. */
export const EARLY_TANK_MOVES: number = RULES.earlyTankMoves;
/** Core `data::indirect_fire`: the gun line that fires over terrain once Steel is known (Howitzer, Artillery, Rocket Artillery, Combat Drone). */
export const firesIndirect = (kind: UnitKind): boolean => (RULES.indirectFire as readonly string[]).includes(kind);
export const AUTONOMOUS_ARMOUR_MOVES: number = RULES.autonomousArmourMoves;
export const BUILDING_KINDS: BuildingKind[] = [
  'RiceStorehouse',
  'Granary',
  'Workshop',
  'Market',
  'Library',
  'Walls',
  'GreatLibrary',
  'MaribDam',
  'GrandCanal',
  'HighlandParkFordPlant',
  'Fab18',
  'Mill',
  'Forge',
  'Agoge',
  'University',
  'Bank',
  'Factory',
  'UpgradeWalls',
  'SuezCanal',
  'VenetianArsenal',
  'ResearchLab',
  'YamRelayStation',
  'ImperialDiwan',
  'Roadworks',
  'StockExchange',
  'Supermarket',
  'AirDefence',
  'WallsOfConstantinople',
  'BletchleyPark',
  'KennedySpaceCenter',
  'FertilizerWorks',
  'HaberBoschPlant',
  'MunitionsWorks',
];
const ALL_TECHS = RULES.techOrder as TechId[];
/** Standard's technologies in research order: five or six per era, nine eras (core `eras::TECHS`, exported with the rules). */
export const TECHS: TechId[] = ALL_TECHS.filter((t) => !(RULES.techsLeftOut as string[]).includes(t));
/** This game's technologies in research order: Industry (Beta) has a tree of its own. */
export const treeTechs = (industry: boolean): TechId[] =>
  industry ? ALL_TECHS.filter((t) => !(RULES.industry.techsLeftOut as string[]).includes(t)) : TECHS;
export const FACTIONS: Faction[] = ["Switzerland", "India", "Byzantium", "Germany", "Celts", "Mongols", "Sparta", "Athens", "Aztecs", "Egypt", "Rome", "Russia", "Inca"];
export const GREAT_WORK_ICON = 'milestone-great-library';
export const GREAT_WORK_NAME = 'World wonder';
export const GREAT_WORK_RULE = 'Complete a world wonder';

const UNIT_DATA = RULES.unitStats as unknown as Record<
  UnitKind,
  {
    cost: number;
    moves: number;
    strength: number;
    ranged: number;
    range: number;
    military: boolean;
    requires: TechId | null;
    upgradesTo: UnitKind | null;
    class: UnitClass | null;
    eraTier: number;
    designStrength: number;
    designRanged: number;
    siegeBonus: number;
  }
>;

/**
 * Core `data::era_scaled`: a design strength (the old straight-line number a unit or building was
 * balanced with) on the era curve, so a city or faction edge follows the same percentage per era.
 * Rounds half up, half away from zero for a penalty.
 */
export function eraScaled(design: number, era: number): number {
  const e = Math.min(Math.max(era, 0), RULES.eraCurve.meleeLine.length - 1);
  const num = RULES.eraCurve.meleeLine[e];
  const den = RULES.eraCurve.designMeleeLine[e];
  return Math.sign(design) * Math.floor((2 * Math.abs(design) * num + den) / (2 * den));
}
/** Strength a siege unit or Bomber adds against city HP (core `data::siege_city_bonus`, on the era curve). */
export const siegeBonusOf = (kind: UnitKind): number => UNIT_DATA[kind].siegeBonus;

/** The plural of a unit's display name: "2 Spearmen", "3 Infantry", "4 Combat Drones", "5 Legionaries". */
export function pluralUnit(name: string): string {
  if (/(Infantry|Cavalry|Artillery|Armour)$|^(Reisläufer|Gaesatae)$/.test(name)) return name;
  if (/man$/.test(name)) return `${name.slice(0, -3)}men`;
  if (/[^aeiou]y$/.test(name)) return `${name.slice(0, -1)}ies`;
  return name.endsWith('s') ? name : `${name}s`;
}

/** The class a unit belongs to (core `data::unit_class`); null for Scouts and civilians. */
export const unitClass = (kind: UnitKind): UnitClass | null => UNIT_DATA[kind].class;
/** Whether an aircraft can strike visible enemies and scout anywhere on the map (core `data::has_unlimited_air_range`). Its `range` figure means nothing to a player. */
export const hasUnlimitedAirRange = (kind: UnitKind): boolean => (RULES.unlimitedAirRange as readonly string[]).includes(kind);
/** Core `data::attacks_in_melee`: the melee line, mounted units (the Keshig too, though it can also shoot) and Scouts close in and can take a city; a shooter's charge is a desperate one. */
/** Core `data::KESHIG_KIND`: the unit the Mongol Keshig is (the Classical mounted slot, the Cataphract's). */
export const KESHIG_KIND = RULES.keshig.kind as UnitKind;
export const attacksInMelee = (kind: UnitKind): boolean => UNIT_STATS[kind].ranged === 0 || unitClass(kind) === 'Mounted';
/** The era a unit arrives in (rules `eraTier`, 0 = Ancient). */
export const unitEraTier = (kind: UnitKind): number => UNIT_DATA[kind].eraTier;
export const CLASS_NAME: Record<UnitClass, string> = { Melee: 'Melee line', Ranged: 'Ranged', Mounted: 'Mounted', Air: 'Air' };

/** What each class does, in plain words (the triangle, with the numbers). */
export const CLASS_NOTE: Record<UnitClass, string> = {
  Melee: `Beats mounted: +${CLASS_BONUS_PERCENT}% strength against mounted units, attacking or defending.`,
  Ranged: "Beats the melee line: strikes from range, and the target can't hit back.",
  Mounted: `Beats ranged: +${CLASS_BONUS_PERCENT}% strength charging ranged units. Horses have −${MOUNTED_CITY_PENALTY_PERCENT}% strength charging a city.`,
  Air: 'Based in a city; strikes from the air.',
};

/** Siege's rule, in one wording for the unit card, tech card and Guide. */
/** Indirect fire on a card or tip: the headline (the Guide prints `artilleryRule(industry)` in full). */
export const ARTILLERY_HEADLINE = 'Fires over terrain at targets your team can see, with built-in Siege.';
export const artilleryRule = (industry = false): string =>
  `From ${industry ? 'Indirect Fire' : 'Steel'}, Howitzers, Artillery, Rocket Artillery and Combat Drones fire over terrain at targets your team can see. They have Siege built in: full damage to Walls up to level IV in the Industrial era and one more level in each later era. Cities still fire and defend.`;
/** Siege on a card or tip, at this unit's reach: the short rule (the Guide prints `siegeRule(industry)` in full). */
export const siegeExplained = (reach: number): string =>
  `Without Siege, attacks do half damage to Walls. With Siege, this unit does full damage to Walls up to level ${wallLevelLabel(reach)}.`;
export const siegeRule = (industry = false): string => {
  const mat = industry ? 'Steel' : 'Iron';
  return `A unit with Siege does full damage to Walls up to level I, II or III. Mathematics gives level I, Machinery level II and Metallurgy level III. It is equipped in your own territory using 1 ${mat} supply. The unit keeps it until you remove it in your own territory, which frees the ${mat}. Industrial and later units have it built in. Their Siege reaches level IV in the Industrial era and one more level in each later era.`;
};
/** Core `data::siege_gold`: Gold for Siege on a unit of this kind, the base price scaled by the unit's era. */
export const siegeGold = (kind: UnitKind): number => eraScaled(RULES.siege.baseGold, unitEraTier(kind));
/** Core `data::SIEGE_USES_IRON`: each Siege unit uses 1 Iron supply while it exists. */
export const SIEGE_USES_IRON: boolean = RULES.siege.usesIron;
/** Core `data::BUILT_IN_SIEGE_ERA`: from this era (0-based unit era) land military units have Siege built in: Industrial. */
export const BUILT_IN_SIEGE_ERA: number = RULES.siege.builtInEra;
/** Core `data::BUILT_IN_SIEGE_NOTE`: what built-in Siege does, after the unit's name. */
export const BUILT_IN_SIEGE_NOTE: string = RULES.siege.builtInNote;
/** A land military unit: no Scout, no aircraft. */
export const landMilitary = (kind: UnitKind): boolean => UNIT_STATS[kind].military && kind !== 'Scout' && unitClass(kind) !== 'Air';
/** Core `data::can_auto_explore`: a Scout or any land military unit (designer, 2026-11-14); civilians and aircraft never. */
export const canAutoExplore = (kind: UnitKind): boolean => kind === 'Scout' || landMilitary(kind);
/** Core `data::built_in_siege`: an Industrial or later land military unit ignores every Walls tier without buying Siege (designer, 2026-10-28). */
export const builtInSiege = (kind: UnitKind): boolean => landMilitary(kind) && unitEraTier(kind) >= BUILT_IN_SIEGE_ERA;

/** Harrying on a card or tip: pre-Modern mounted melee charges overtake fleeing enemies. */
export const HARRYING_HEADLINE = 'Harrying: a charge on a reachable enemy overtakes it if it flees.';

const MELEE_NOTE = `+${CLASS_BONUS_PERCENT}% strength against mounted units.`;
/** A horse unit's card line: its era, then the class rule, in two sentences. */
const mountedNote = (era: string) => `Riders of the ${era} era: +${CLASS_BONUS_PERCENT}% strength charging ranged units, −${MOUNTED_CITY_PENALTY_PERCENT}% charging a city. Harrying: charges overtake fleeing enemies.`;
const UNIT_COPY: Record<UnitKind, { summary: string; blurb: string }> = {
  Scout: { summary: 'Explores quickly and finds ruins and rivals', blurb: 'Fast explorer. Finds ruins and rivals.' },
  Settler: { summary: 'Founds a city. Costs 1 population.', blurb: 'Founds a new city. A city needs 2 population to train one, and loses 1 population when it does.' },
  Spearman: { summary: 'Holds ground and takes cities; beats mounted units', blurb: `The spear line of the Ancient era. ${MELEE_NOTE}` },
  Phalangite: { summary: 'Holds ground and takes cities; beats mounted units', blurb: `The pike phalanx of the Classical era. ${MELEE_NOTE}` },
  Pikeman: { summary: 'Holds ground and takes cities; beats mounted units', blurb: `The pike line of the Medieval era. ${MELEE_NOTE}` },
  Musketman: { summary: 'Holds ground and takes cities; beats mounted units', blurb: `The musket line of the Renaissance. ${MELEE_NOTE}` },
  Rifleman: { summary: 'Holds ground and takes cities; beats mounted units', blurb: `The rifle line of the Industrial era. ${MELEE_NOTE}` },
  TrenchInfantry: { summary: 'Holds ground and takes cities; beats mounted units', blurb: `The trench line of the Machine Age. ${MELEE_NOTE}` },
  Infantry: { summary: 'World War infantry; takes cities', blurb: 'Stronger than Trench Infantry.' },
  MechanisedInfantry: { summary: `Infantry with ${RULES.mechanisedInfantryMoves} moves, keeping pace with armour; takes cities`, blurb: 'Modern infantry in armoured carriers.' },
  HunterKiller: { summary: 'Armed autonomous ground robot; takes cities', blurb: 'A four-legged armed autonomous robot.' },
  Archer: { summary: "Strikes from 2 tiles away, and the target can't hit back", blurb: "Strikes from 2 tiles away, and the target can't hit back." },
  CompositeArcher: { summary: "Strikes from 2 tiles away, and the target can't hit back", blurb: "Classical composite bow. Strikes from 2 tiles away, and the target can't hit back." },
  Crossbowman: { summary: "Strikes from 2 tiles away, and the target can't hit back", blurb: "Medieval crossbow line. Strikes from 2 tiles away, and the target can't hit back." },
  Arquebusier: { summary: "Strikes from 2 tiles away, and the target can't hit back", blurb: "Renaissance gunpowder line. Strikes from 2 tiles away, and the target can't hit back." },
  FieldCannon: { summary: "Strikes from 2 tiles away, and the target can't hit back", blurb: "Industrial gun line. Strikes from 2 tiles away, and the target can't hit back." },
  Howitzer: { summary: 'Indirect fire and built-in Siege', blurb: 'Machine Age gun line. Fires over terrain from 2 tiles away. Its built-in Siege does full damage to Walls up to level V.' },
  Artillery: { summary: 'Indirect fire and built-in Siege', blurb: 'World War gun line. Fires over terrain at visible targets. Its built-in Siege does full damage to Walls up to level VI.' },
  RocketArtillery: { summary: `Indirect fire from ${RULES.rocketArtilleryRange} tiles away; built-in Siege`, blurb: `Modern rocket launchers. Fire over terrain from ${RULES.rocketArtilleryRange} tiles away. Their built-in Siege does full damage to Walls up to level VII.` },
  CombatDrone: { summary: 'Quick indirect fire and built-in Siege', blurb: 'Future strike drones. Quick, and fire over terrain at visible targets. Their built-in Siege does full damage to Walls up to level VIII.' },
  Horseman: { summary: 'Fast riders; beats ranged units', blurb: mountedNote('Ancient') },
  Cataphract: { summary: 'Armoured riders; beats ranged units', blurb: mountedNote('Classical') },
  Knight: { summary: 'Armoured riders; beats ranged units', blurb: mountedNote('Medieval') },
  Cuirassier: { summary: 'Armoured riders; beats ranged units', blurb: mountedNote('Renaissance') },
  Cavalry: { summary: 'Fast riders; beats ranged units', blurb: mountedNote('Industrial') },
  EarlyTank: { summary: `Slow first armour, ${EARLY_TANK_MOVES} moves; beats ranged units`, blurb: `The first armour, of the Machine Age. +${CLASS_BONUS_PERCENT}% strength charging ranged units, with no penalty charging a city.` },
  Tank: { summary: `Heavy armour with ${TANK_MOVES} moves`, blurb: 'Armour of the World War era.' },
  MainBattleTank: { summary: `Modern armour with ${TANK_MOVES} moves`, blurb: 'Armour of the Modern era, stronger than the Tank.' },
  AutonomousArmour: { summary: `Unmanned armour with ${AUTONOMOUS_ARMOUR_MOVES} moves`, blurb: 'Armour of the Future era, stronger than the Main Battle Tank.' },
  Biplane: { summary: `Sees ${RULES.aircraftSight} tiles around its city, strikes ${RULES.biplaneStrikeRange} tiles away and guards as far`, blurb: `Its targets can't hit back, but it does ${RULES.biplaneCityDamagePercent}% damage to city health. Stays in a city's hangar.` },
  Fighter: { summary: `Guards ${RULES.fighterStrikeRange} tiles against air strikes, or strikes as far`, blurb: `Its targets can't hit back. Stays in a city's hangar.` },
  JetFighter: { summary: `Guards ${RULES.jetFighterStrikeRange} tiles against air strikes, or strikes as far`, blurb: `Its targets can't hit back. Stays in a city's hangar.` },
  Bomber: { summary: `Strikes units or cities within ${RULES.bomberRange} tiles`, blurb: `Its targets can't hit back, and it gets +${siegeBonusOf('Bomber')} against city health. Stays in a city's hangar.` },
  JetBomber: { summary: `Strikes units or cities within ${RULES.jetBomberRange} tiles`, blurb: `Its targets can't hit back, and it gets +${siegeBonusOf('JetBomber')} against city health. Stays in a city's hangar.` },
  StealthFighter: { summary: `Guards ${RULES.unitStats.StealthFighter.range} tiles against air strikes, or strikes as far`, blurb: `The only aircraft that stops a Stealth Bomber. Stays in a city's hangar.` },
  StealthBomber: { summary: 'Strikes and scouts anywhere on the map; only Stealth Fighters intercept', blurb: `Its targets can't hit back, and it gets +${siegeBonusOf('StealthBomber')} against city health. Stays in a city's hangar.` },
};

export const UNIT_STATS = Object.fromEntries(
  UNIT_KINDS.map((k) => {
    const { class: _class, eraTier: _tier, designStrength: _ds, designRanged: _dr, siegeBonus: _sb, ...stats } = UNIT_DATA[k];
    return [k, { ...stats, ...UNIT_COPY[k] }];
  }),
) as Record<
  UnitKind,
  {
    cost: number;
    moves: number;
    strength: number;
    ranged: number;
    range: number;
    military: boolean;
    requires: TechId | null;
    upgradesTo: UnitKind | null;
    summary: string;
    blurb: string;
  }
>;

/** What a walled city does besides defending, one wording for Walls and the pieces that replace them. */
export const WALLS_FIRE_RULE = 'the city fires at enemies within 2 tiles (only walled cities fire)';

export const BUILDING_STATS: Record<
  BuildingKind,
  { cost: number; yields: Partial<Yields>; cityStrength: number; requires: TechId | null; summary: string; blurb: string; warBuilding?: boolean; predecessor?: BuildingKind; minPopulation?: number }
> = {
  RiceStorehouse: { cost: 50, yields: { food: 2 }, cityStrength: 0, requires: null, summary: '+2 Food', blurb: 'Not available to any people yet' },
  Granary: { cost: 50, yields: { food: 2 }, cityStrength: 0, requires: null, summary: '+2 Food', blurb: '+2 Food' },
  Workshop: { cost: 60, yields: { production: 2 }, cityStrength: 0, requires: 'BronzeWorking', summary: '+2 Production', blurb: '+2 Production' },
  Market: { cost: 60, yields: { gold: 3 }, cityStrength: 0, requires: 'Currency', summary: '+3 Gold', blurb: '+3 Gold' },
  ImperialDiwan: { cost: 300, yields: {}, cityStrength: 0, requires: 'Currency', summary: 'Build after every city has a Revenue Office; whoever holds its city scores 2 VP', blurb: 'India only: build after every owned city has a Revenue Office. Whoever holds its city scores 2 VP.' },
  Library: { cost: 80, yields: { science: 3 }, cityStrength: 0, requires: 'Writing', summary: '+3 Science', blurb: '+3 Science' },
  Walls: { cost: 100, yields: {}, cityStrength: 10, requires: 'Masonry', warBuilding: true, summary: '+10 city strength and a Walls bar of 100 that takes hits first. Fires at enemies', blurb: '+10 city strength. Hits land on the Walls first; the city fires at enemies within 2 tiles.' },
  FertilizerWorks: { cost: 220, yields: {}, cityStrength: 0, requires: 'Industrialization', summary: 'Uses 1 Niter. Each working Farm here adds 2 extra Food per turn.', blurb: 'Requires a Mill and a working Farm. All worked, unpillaged Farms benefit, including Wheat Farms. There is no limit. Losing Niter stops the bonus.' },
  HaberBoschPlant: { cost: 360, yields: {}, cityStrength: 0, requires: 'MassMobilisation', summary: 'Permanently converts 1 Steel to 2 Niter at a working Factory.', blurb: 'Construction reserves the Steel and ends road support. The Factory supplies Niter for domestic use only.' },
  MunitionsWorks: { cost: 200, yields: {}, cityStrength: 0, requires: 'Industrialization', minPopulation: 4, summary: '1 Niter + 1 Coal → 1 Munitions', blurb: 'Independent industrial building. Converts 1 Niter and 1 Coal into 1 Munitions supply on demand for modern infantry and rocket artillery.' },
  Supermarket: { cost: 360, yields: { food: 4 }, cityStrength: 0, requires: 'GreenRevolution', predecessor: 'Mill', summary: '+4 Food; upgrades your Mill', blurb: '+4 Food, on top of the Granary and Mill' },
  WallsOfConstantinople: { cost: 600, yields: {}, cityStrength: 0, requires: 'Engineering', summary: `First capital only: Walls that grow and mend; ${RULES.factionGoals.Byzantium.vp} VP while they stand`, blurb: `Byzantium, first capital only: bigger Walls, growing each era, mending after ${RULES.constantinopleWallsQuietTurns} turns unattacked. ${RULES.factionGoals.Byzantium.vp} VP while they stand; lost with the city.` },
  AirDefence: { cost: 320, yields: {}, cityStrength: 0, requires: 'GuidedMissiles', summary: 'Meets enemy air strikes on this city', blurb: 'Stops one enemy air strike on this city each turn. Stealth Bombers pass it.' },
  Mill: { cost: 200, yields: { food: 3 }, cityStrength: 0, requires: 'Feudalism', predecessor: 'Granary', summary: '+3 Food; upgrades your Granary', blurb: '+3 Food' },
  Forge: { cost: 320, yields: { production: 3 }, cityStrength: 0, requires: 'IronWorking', predecessor: 'Workshop', minPopulation: 4, summary: '+3 Production; upgrades your Workshop', blurb: '+3 Production' },
  Agoge: { cost: 160, yields: {}, cityStrength: 0, requires: 'Chivalry', warBuilding: true, summary: 'Units trained here start one level higher', blurb: 'Spartan military units trained here start one level higher. Veterans retire here to Honour the Veterans.' },
  ResearchLab: { cost: 360, yields: { science: 6 }, cityStrength: 0, requires: 'Electronics', predecessor: 'University', minPopulation: 8, summary: '+6 Science; upgrades your University', blurb: '+6 Science, on top of the Library and University' },
  University: { cost: 240, yields: { science: 4 }, cityStrength: 0, requires: 'Education', predecessor: 'Library', minPopulation: 5, summary: '+4 Science; upgrades your Library', blurb: '+4 Science' },
  Bank: { cost: 200, yields: { gold: 4 }, cityStrength: 0, requires: 'Banking', predecessor: 'Market', minPopulation: 5, summary: '+4 Gold; upgrades your Market', blurb: '+4 Gold' },
  StockExchange: { cost: 360, yields: { gold: 6 }, cityStrength: 0, requires: 'Electricity', predecessor: 'Bank', minPopulation: 8, summary: '+6 Gold; upgrades your Bank', blurb: '+6 Gold, on top of the Market and Bank' },
  Factory: { cost: 440, yields: { production: 5 }, cityStrength: 0, requires: 'Industrialization', predecessor: 'Forge', minPopulation: 6, summary: '+5 Production; upgrades your Forge', blurb: '+5 Production' },
  UpgradeWalls: { cost: 240, yields: {}, cityStrength: 0, requires: null, warBuilding: true, summary: '+10% Walls health (up to +50%); repairs the Walls', blurb: 'Adds +10% to this city\'s era-scaled Walls bar (up to +50%) and repairs damaged Walls right away.' },
  MaribDam: { cost: 360, yields: { food: 1 }, cityStrength: 0, requires: 'Masonry', summary: 'World wonder: +1 Food and +1 VP (builder only)', blurb: 'Only one can exist. Its city gains +1 Food, and its builder scores +1 VP while holding it.' },
  GreatLibrary: { cost: 400, yields: { science: 1 }, cityStrength: 0, requires: 'Philosophy', summary: 'World wonder: +1 Science and +1 VP (builder only)', blurb: 'Only one can exist. Gives +1 Science and +1 VP to its builder while held; build it in a city with a Library.' },
  GrandCanal: { cost: 400, yields: { gold: 2 }, cityStrength: 0, requires: 'Guilds', summary: 'World wonder: +2 Gold and +1 VP (builder only)', blurb: 'Only one can exist. Its city gains +2 Gold, and its builder scores +1 VP while holding it.' },
  VenetianArsenal: { cost: 600, yields: { production: 2 }, cityStrength: 0, requires: 'MilitaryEngineering', summary: 'World wonder: +2 Production and +1 VP (builder only)', blurb: 'Only one can exist. Its city gains +2 Production, and its builder scores +1 VP while holding it.' },
  SuezCanal: { cost: 600, yields: { gold: 2 }, cityStrength: 0, requires: 'SteamPower', summary: 'World wonder: +2 Gold and +1 VP (builder only)', blurb: 'Only one can exist. Gives +2 Gold and +1 VP to its builder while held; needs two Banks, one in its city.' },
  HighlandParkFordPlant: { cost: 720, yields: { production: 3 }, cityStrength: 0, requires: 'AssemblyLine', summary: 'World wonder: +3 Production and +1 VP (builder only)', blurb: 'Only one can exist. Gives +3 Production and +1 VP to its builder while held; build it in a city with a Factory.' },
  BletchleyPark: { cost: 780, yields: { science: 3 }, cityStrength: 0, requires: 'Electronics', summary: 'World wonder: +3 Science and +1 VP (builder only)', blurb: 'Only one can exist. Its city gains +3 Science, and its builder scores +1 VP while holding it.' },
  KennedySpaceCenter: { cost: 840, yields: { science: 3 }, cityStrength: 0, requires: 'GuidedMissiles', summary: 'World wonder: +3 Science and +1 VP (builder only)', blurb: 'Only one can exist. Its city gains +3 Science, and its builder scores +1 VP while holding it.' },
  Fab18: { cost: 900, yields: { production: 4 }, cityStrength: 0, requires: 'Robotics', summary: 'World wonder: +4 Production and +1 VP (builder only)', blurb: 'Only one can exist. Its city gains +4 Production, and its builder scores +1 VP while holding it.' },
  YamRelayStation: { cost: 600, yields: {}, cityStrength: 0, requires: null, summary: `Links cities by road; whoever holds its tile scores ${RULES.factionGoals.Mongols.vp} VP`, blurb: `Each Mongol empire gets one. It lays roads to every city on the map, and whoever holds its tile scores ${RULES.factionGoals.Mongols.vp} VP.` },
  Roadworks: { cost: 140, yields: { gold: 1 }, cityStrength: 0, requires: 'Engineering', summary: '+1 Gold; links cities within 8 tiles (12 with Railways)', blurb: '+1 Gold. Roads link cities within 8 tiles (12 with Railways) for trade and shared Food, starting at +10%.' },
};

const TECH_TABLE = RULES.techs as unknown as Record<TechId, { name: string; era: number; cost: number }>;

/** The era (0-based) each technology belongs to. */
export const TECH_ERA: Record<TechId, number> = Object.fromEntries(ALL_TECHS.map((t) => [t, TECH_TABLE[t].era])) as Record<TechId, number>;

/** A unit that starts its turn on a road gets this many extra moves; with Railways, the second (core `ROAD_MOVES`, `RAILWAY_MOVES`). */
export const ROAD_MOVES = 1;
export const RAILWAY_MOVES = RULES.railwayMoves;
/** Extra moves for an embarked unit starting its turn on Coast (core `COAST_MOVES`). */
export const COAST_MOVES = 1;

/** Tech diffusion: each other living empire that knows a tech takes this much off its cost, up to the cap (core `TECH_DIFFUSION_*`). */
export const TECH_DIFFUSION_PER_EMPIRE = RULES.techDiffusionPerEmpire;
export const TECH_DIFFUSION_MAX = RULES.techDiffusionMax;

/** The Spartan Hoplite's phalanx: strength beside another Hoplite (core `data::HOPLITE_PHALANX_STRENGTH`). */
export const HOPLITE_PHALANX_STRENGTH: number = RULES.hoplitePhalanxStrength;

/** Era names in order. */
export const ERA_NAMES = RULES.eraNames as readonly string[];
/** An era in a sentence: "the Industrial era", but "the Machine Age" for an era whose name is already an Age. */
export const eraWords = (name: string): string => (/\bAge$/.test(name) ? name : `${name} era`);
export const ERA_COUNT = ERA_NAMES.length;
export const eraName = (era: number): string => ERA_NAMES[Math.min(Math.max(0, era), ERA_COUNT - 1)];
/** An Age's name from its era's name: "Medieval Age"; "Machine Age" stays as it is, because that era's name already ends in Age. */
export const ageName = (era: string): string => (/\bAge$/.test(era) ? era : `${era} Age`);
/** What Industry (Beta) changes in the technology tree; everything it leaves out is the same as Standard. */
const INDUSTRY_TREE = RULES.industry as unknown as {
  requires: Partial<Record<UnitKind | BuildingKind, TechId>>;
  revealedBy: Partial<Record<Resource, TechId>>;
  techCardEffects: Record<Faction, Partial<Record<TechId, string[]>>>;
  techBenefit: Record<Faction, Partial<Record<TechId, boolean>>>;
};
/** The technology a unit or building needs (core `data::unit_requires`, `data::building_requires`). */
export const unitRequires = (unit: UnitKind, industry = false): TechId | null =>
  (industry && INDUSTRY_TREE.requires[unit]) || UNIT_STATS[unit].requires;
export const buildingRequires = (building: BuildingKind, industry = false): TechId | null =>
  (industry && INDUSTRY_TREE.requires[building]) || BUILDING_STATS[building].requires;
/** The technology that shows a resource on the map, null for one always shown (core `resources::revealed_by`). */
export const resourceRevealedBy = (resource: Resource, industry = false): TechId | null =>
  (industry && INDUSTRY_TREE.revealedBy[resource]) || (RULES.resources[resource].revealedBy as TechId | null);

/** The technologies of one era, in research order. */
export const eraTechs = (era: number): TechId[] => TECHS.filter((t) => TECH_ERA[t] === era);


export const TERRAIN_YIELDS = RULES.terrainYields as Record<Terrain, Yields>;

/** Land move cost; null = impassable (water and mountains). */
export function moveCost(t: Terrain | null): number | null {
  switch (t) {
    case 'Ocean':
    case 'Coast':
    case 'Mountains':
    case null:
      return null;
    case 'Forest':
    case 'Hills':
      return 2;
    default:
      return 1;
  }
}

/** Technology that unlocks embarking land units onto Coast tiles (core `data::EMBARK_TECH`). */
export const EMBARK_TECH: TechId = 'Sailing';

/** Whether `owner` (defaults to `view.me`) can embark onto Coast tiles in this viewer-scoped view. */
export function canEmbarkCoast(view: { me: number; research?: { known?: TechId[] } }, owner?: number): boolean {
  return (owner ?? view.me) === view.me && view.research?.known?.includes(EMBARK_TECH) === true;
}

export function isWaterTerrain(t: Terrain | null | undefined): boolean {
  return t === 'Coast' || t === 'Ocean';
}

/** Core `Map::move_cost`: a road tile costs 1 whatever its terrain. `road` is the tile's road mask. */
export function tileMoveCost(t: Terrain | null, road?: number | null): number | null {
  const c = moveCost(t);
  return c !== null && road ? 1 : c;
}

export function alpinePassesEnabled(view: Pick<PlayerView, 'rule_experiments'>): boolean {
  return !view.rule_experiments?.faction_rules_off?.includes('swiss_alpine_passes');
}

/** Core PlayerView::can_cross_mountains. Roads alone never grant passage. */
export function canCrossMountains(view: Pick<PlayerView, 'me' | 'players' | 'rule_experiments'>, owner = view.me): boolean {
  return view.players?.find((p) => p.id === owner)?.faction === 'Switzerland'
    && alpinePassesEnabled(view);
}

/** Core `GameState::tile_move_cost_for`: Coast costs 1 (no road bonus) once `owner` knows `Sailing`. */
export function unitTileMoveCost(
  view: Pick<PlayerView, 'me' | 'players' | 'rule_experiments'> & { research?: { known?: TechId[]; ocean_open?: boolean } },
  t: Terrain | null,
  road?: number | null,
  owner?: number,
): number | null {
  if (t === 'Ocean' && (owner ?? view.me) === view.me && view.research?.ocean_open) return 1;
  if (t === 'Coast' && canEmbarkCoast(view, owner)) return 1;
  if (t === 'Mountains' && canCrossMountains(view, owner)) return tileMoveCost('Hills', road);
  return tileMoveCost(t, road);
}

/** What a tile costs the viewer's units: `unitTileMoveCost`, with the Inca's 1 move through Hills and Forest. */
export function viewerMoveCost(view: Parameters<typeof unitTileMoveCost>[0], t: Terrain, road?: number | null): number | null {
  return (t === 'Hills' || t === 'Forest') && view.players.find((p) => p.id === view.me)?.faction === 'Inca'
    && !view.rule_experiments?.faction_rules_off?.includes('inca_terrain_mobility') ? 1 : unitTileMoveCost(view, t, road);
}

/** Whether `owner` (defaults to the viewer `view.me`) plays under Inca's moneyless Mit'a rule. */
export function isNoGoldPlayer(
  view: { me: number; players: { id: number; faction: Faction }[]; rule_experiments?: { faction_rules_off?: string[] } },
  owner = view.me,
): boolean {
  const faction = view.players.find((p) => p.id === owner)?.faction;
  return faction === 'Inca' && !view.rule_experiments?.faction_rules_off?.includes('inca_mita');
}

/** Core `data::chariot_step_cost`: an Egyptian Chariot Archer pays one more than its full moves for rough ground (Forest or Hills without a road), so entering it takes its whole turn. */
export function chariotStepCost(cost: number | null, maxMoves: number): number | null {
  return cost !== null && cost > 1 ? Math.max(cost, maxMoves + 1) : cost;
}

export function defenseBonus(t: Terrain): number {
  return t === 'Hills' ? 5 : t === 'Forest' ? 3 : 0;
}


export const TERRAIN_NAME: Record<Terrain, string> = {
  Ocean: 'Ocean',
  Coast: 'Coast',
  Grassland: 'Grassland',
  Plains: 'Plains',
  Forest: 'Forest',
  Hills: 'Hills',
  Desert: 'Desert',
  Tundra: 'Tundra',
  Mountains: 'Mountains',
};

/** Display names (core `data::building_name`). An identifier is the PascalCase of its display name. */
export const BUILDING_NAME = RULES.buildingNames as Record<BuildingKind, string>;



export const TECH_NAME: Record<TechId, string> = Object.fromEntries(ALL_TECHS.map((t) => [t, TECH_TABLE[t].name])) as Record<TechId, string>;



/** The army-strength rule in plain words. One wording on every surface. */

/** Decadence is proportional to the lead: `L * c / 100` percent, `c` being the slope. The only place the app mirrors the core's default (`DEFAULT_DECADENCE_SLOPE`); the view's `rule_experiments` overrides it. */
export const DEFAULT_DECADENCE_SLOPE = 0;
/** The optional decadence setting of a game. */
export interface DecadenceRules { decadenceSlope: number }

export function decadenceRules(r?: RuleSwitches): DecadenceRules {
  return { decadenceSlope: r?.decadence_slope ?? DEFAULT_DECADENCE_SLOPE };
}

/**
 * Decadence, in percent of every income, for a lead over the average empire: `L * c / 100` to the nearest percent, in
 * proportion to the lead, with no maximum. Mirrors `RuleExperiments::decadence_percent` exactly (integer maths).
 */
export function decadencePercent(lead: number, rules: DecadenceRules = { decadenceSlope: DEFAULT_DECADENCE_SLOPE }): number {
  if (lead <= 0) return 0;
  return Math.floor((lead * rules.decadenceSlope + 50) / 100);
}

/** The decadence rate in words, for tooltips and the Guide: computed from the same function as the numbers. */
export function decadenceCurveText(rules?: DecadenceRules): string {
  const at = [30, 60, 100, 200].map((l) => `${l}% ahead cuts ${decadencePercent(l, rules)}%`);
  const examples = `For example, ${at.slice(0, -1).join(', ')} and ${at[at.length - 1]}.`;
  return `The cut grows in proportion to your lead, with no maximum. ${examples}`;
}

/** What decadence does not do to Food, one wording (it slows growth instead): nothing is taken, so no city starves. */
export const DECADENCE_FOOD_RULE = 'Food itself is never cut, so no city starves.';

/** Power in plain words, one wording on every surface. */
export const POWER_RULE = `Power is an empire's total yields (Food, Production, Gold and Science) per turn, averaged over the last ${RULES.decadence.powerWindowTurns} turns, so a conquest raises it gradually. The average empire's Power is the mean of everyone still alive, you included. Decadence compares you with it.`;

/** The era rule in plain words, one wording on every surface. */

export interface FactionInfo {
  name: string;
  motto: string;
  /** Complete mechanics text for existing faction tooltips. */
  rule: string;
  ability: string;
  unique: string;
  goal: string;
  weakness: string;
  crest: string;
  glyph: string;
}

const factionInfo = (id: string, name: string, motto: string, ability: string, unique: string, goal: string, weakness: string): FactionInfo => ({
  name, motto, ability, unique, goal, weakness,
  rule: `${ability}${unique ? ` Unique piece: ${unique}` : ''} Weakness: ${weakness}`,
  crest: new URL(`./assets/heraldry/raster/crest-${id}-512.png`, import.meta.url).href,
  glyph: new URL(`./assets/heraldry/glyph-${id}.svg`, import.meta.url).href,
});

/**
 * A faction's unique piece in structured form. The card, the unlock sentence and the prose all read this,
 * so none of them strips numbers out of a sentence: `cost` is its Production price, `effect` the other
 * numbers (the card prints them as icon pairs), `requires` the technology it needs, `rules` whole sentences
 * about this piece only, `other` whole sentences about a sibling piece.
 */
interface UniquePiece { name: string; replaces: string | null; lead?: string; cost: number; effect: string; requires?: string; rules: string[]; other?: string[] }
/** What sets the Keshig apart from a Cataphract besides its numbers (core: one order a turn, `data::attacks_in_melee`): the comparison prints the choice; the build card and hovercard state the limit of a shot. */
export const KESHIG_CHOICE = 'Shoots or charges each turn, never both.';
export const KESHIG_SHOT_LIMIT = 'A shot never moves it and cannot take a city.';
const UNIQUE_PIECE: Record<Exclude<Faction, 'Aztecs' | 'Celts'>, UniquePiece> & { Aztecs: null; Celts: null } = {
  Aztecs: null,
  Switzerland: { name: 'Alpine Redoubt', replaces: 'Walls', cost: 120, effect: '+15 city strength in the Ancient era, adjusted by era', requires: 'Masonry', rules: [] },
  India: { name: 'Revenue Office', replaces: 'Market', cost: 60, effect: '+3 Gold', requires: 'Currency', rules: ['Only India can build the Imperial Diwan after every owned city has one.'] },
  // The Tagmatic Soldier is the Pikeman plus 4 design strength on the era curve, read from the stats so a retuned curve follows (a getter, as the Keshig's).
  get Byzantium(): UniquePiece {
    return { name: 'Tagmatic Soldier', replaces: 'Pikeman', cost: 162, effect: `${unitStatsFor('Byzantium', 'Pikeman').strength} strength, 2 moves`, requires: 'Feudalism', rules: ['Phalangite upgrade costs 84 Gold.'] };
  },
  Germany: { name: 'Ruhr Foundry', replaces: 'Forge', cost: 320, effect: '+6 Production', requires: 'Iron Working', rules: [], other: ['Upgrades a Workshop in a city of 4 or more. Needs Iron.'] },
  Celts: null,
  // The Keshig's numbers are the Cataphract's plus the bow, read from the stats so a retuned bow follows (a getter: `unitStatsFor` needs constants declared further down).
  get Mongols(): UniquePiece {
    const s = unitStatsFor('Mongols', KESHIG_KIND);
    return { name: 'Keshig', replaces: 'Cataphract', cost: effectiveUnitCost('Mongols', KESHIG_KIND), effect: `${s.strength} strength, ${s.ranged} ranged · range ${s.range}, ${s.moves} moves`, rules: [] };
  },
  Sparta: { name: 'Spartan Hoplite', replaces: 'Spearman', cost: 80, effect: '20 strength, 2 moves', rules: [], other: ['Military units trained at the Agoge start one level higher.'] },
  Athens: { name: 'Lyceum', replaces: 'Library', cost: 70, effect: '+5 Science', requires: 'Writing', rules: [] },
  Egypt: { name: 'Royal Granary', replaces: 'Granary', cost: 50, effect: '+3 Food total', rules: [] },
  Rome: { name: 'Castrum', replaces: 'Walls', cost: 100, effect: '+10 city strength', requires: 'Masonry', rules: ['Upgrading a melee unit here restores 50 health.'] },
  Russia: { name: 'Zemstvo', replaces: 'Mill', cost: 200, effect: '+4 Food, +1 Production', requires: 'Feudalism', rules: [] },
  Inca: { name: 'Tambos', replaces: 'Roadworks', cost: RULES.tambosCost, effect: '+1 Food', requires: 'Engineering', rules: [`Roads link cities within ${RULES.tambosRange} tiles (${RULES.railwaysTambosRange} with Railways) for trade and shared Food. Friendly units resting here heal ${RULES.tambosHealBonus} more health.`] },
};
/** Egypt's Grow project (the Nile): the city grows with its surplus Food instead of building. */
export const isGrow = (item: ProductionItem | null | undefined): boolean => item?.kind === 'Project' && item.project === 'Grow';
/** The yield a faction pays its build costs in: Egypt has no Production, so its surplus Food builds (the Nile). */
export const costYield = (faction: Faction): 'Food' | 'Production' => (faction === 'Egypt' ? 'Food' : 'Production');
/** A build cost as the faction pays it: Egypt pays in surplus Food at its conversion rate (one for one by default). */
export const costInFactionYield = (faction: Faction, cost: number): number =>
  faction === 'Egypt' ? Math.ceil((cost * 100) / Math.max(1, RULES.egyptNileBuildPercent)) : cost;
const piecePrice = (faction: Faction, p: UniquePiece): string => `${costInFactionYield(faction, p.cost)} ${costYield(faction)}`;
const requiresSentence = (p: UniquePiece): string[] => p.requires ? [`Needs ${p.requires}.`] : [];
const uniquePieceText = (p: UniquePiece, faction?: Faction): string =>
  [`${p.lead ?? `${p.name} replaces ${p.replaces}`}: ${faction ? piecePrice(faction, p) : `${p.cost} Production`}, ${p.effect}.`, ...requiresSentence(p), ...p.rules, ...(p.other ?? [])].join(' ');
/** The unique piece's line without its numbers: what it replaces, its price (in Food for Egypt), the technology it needs and its rules. For a surface whose faction lines already say the numbers. */
export const uniquePieceBare = (faction: Faction): string => {
  const p = UNIQUE_PIECE[faction];
  return p ? [`${p.lead ?? `${p.name} replaces ${p.replaces}`}: ${piecePrice(faction, p)}.`, ...requiresSentence(p), ...p.rules, ...(p.other ?? [])].join(' ') : '';
};
/** What the unique piece does besides its price, as one run for an unlock card (no closing full stop, like the other unlock sentences): its numbers (followed by `sameAs`, e.g. "same as Walls"), then its rules. */
export const uniquePieceGain = (faction: Faction, sameAs?: string): string => {
  const piece = UNIQUE_PIECE[faction];
  return piece ? [sameAs ? `${piece.effect}, ${sameAs}` : piece.effect, ...piece.rules.map((r) => r.replace(/\.$/, ''))].join('. ') : '';
};
const BYZANTIUM_LEGIONARY = uniquePieceText(UNIQUE_PIECE.Byzantium);
/** Byzantium's rule break, Buy a city (core `buy_city`, rules 85): the card's rule; the Guide prints `byzantiumBuyCityDetail`. */
export const BYZANTIUM_BUY_CITY = 'Buy a bordering rival city with Gold. The Gold goes to its owner.';
/** Its price, the fall of Constantinople (core `buy_city::capital_fall`). */
export const BYZANTIUM_COLLAPSE = 'Lose your capital and you lose every city.';
/** The fine print of Buy a city, from core's constants (the Guide and the faction tooltip). */
export const byzantiumBuyCityDetail = (): string => {
  const b = RULES.buyCity;
  return [
    'Buy a rival’s city that touches your land while you are at Peace or allied with its owner.',
    'Capitals and original capitals are never for sale, nor is a city still resisting its capture.',
    `The price is ${b.base} Gold, plus ${b.perPopulation} per population and ${b.buildingPercent}% of the Gold price of its buildings.`,
    `Each Walls level adds ${b.wallsPercent}%, and each military unit of the owner’s team in or next to the city adds ${b.guardPercent}%.`,
    'A city that holds VP costs double.',
    `Each city you have already bought raises future prices by ${b.priorPurchasePercent}%.`,
    'The sale completes when the turn ends: the city is yours with its population, buildings and land, and its owner gets the Gold.',
    'You can buy one city per turn.',
  ].join(' ');
};
export const BYZANTIUM_COLLAPSE_DETAIL = 'If a rival captures your capital, every other Byzantine city falls to it at the same moment, each captured as usual.';
export const SWISS_PASSES = 'Swiss units cross Mountains at the same movement cost as Hills.';
export const SWISS_CHEAP_BUYS = 'You buy buildings and units at 175% of their Production cost in Gold (others pay 200%).';
export const SWISS_CAPTURE_RULE = 'Lose a city and its captor takes that city’s share of your treasury, by population (twice that for your capital).';
/** Switzerland's tolls in plain words: +1 Gold for every N people in a city (the number is core's `data::SWISS_TOLL_POPULATION`). */
export const swissTollRule = (): string => `Each city earns +1 Gold for every ${RULES.swissTollPopulation} population.`;
/** Switzerland's interest in plain words: no maximum (user, 2026-10-17); the number is core's `data::SWISS_INTEREST_THRESHOLD`. */
export const swissInterestRule = (): string => `Every ${RULES.swissInterestThreshold} Gold in your treasury earns +1 Gold a turn in interest.`;
/** Unique-piece prose where a faction has more than one piece. */
const PIECE_TEXT: Partial<Record<Faction, Partial<Record<string, string>>>> = {
  Byzantium: { 'u:Pikeman': BYZANTIUM_LEGIONARY },
  Celts: {
    'u:Phalangite': `Celtic charge infantry of the Classical era. Built to attack, not hold ground. ${MELEE_NOTE}`,
  },
  Inca: {
    'u:Archer': `Inca slinger. Strikes from ${UNIT_STATS.Archer.range} tiles away, and the target can't hit back.`,
    'b:Roadworks': `Friendly units resting here heal +${RULES.tambosHealBonus} health faster.`,
  },
};
/** The build card's own line for a faction piece: the effect first, short enough to read whole in
 * the production list (the tooltip keeps the full text). */
const CARD_TEXT: Partial<Record<Faction, Partial<Record<string, string>>>> = {
  Mongols: {
    'u:Cataphract': `Also shoots, at range ${RULES.keshig.range} with no return fire; a shot cannot take a city. Replaces Cataphract.`,
  },
  Sparta: {
    'u:Spearman': '20 strength, 2 moves. Replaces Spearman.',
    'b:Agoge': 'Units trained here start at level 2, and veterans retire here for Honour the Veterans.',
  },
};

/** Faction variants change the item's effect; the build list reads this instead of the base summary. */
const CARD_SUMMARY: Partial<Record<Faction, Partial<Record<string, string>>>> = {
  Switzerland: { 'b:Walls': '+15 city strength and a Walls bar that takes hits first. Fires at enemies' },
  Byzantium: { 'u:Pikeman': 'Stronger Pikeman; holds ground and takes cities' },
  Celts: { 'u:Phalangite': `+${RULES.specialUnitNumbers.gaesataeAttack} strength attacking, −${-RULES.specialUnitNumbers.gaesataeDefense} defending; takes cities` },
  Germany: { 'b:Forge': '+6 Production', 'b:Factory': '+5 Production; upgrades your Ruhr Foundry' },
  Mongols: { 'u:Cataphract': 'Rides or shoots at range 2; a shot cannot take a city' },
  Athens: { 'b:Library': '+5 Science', 'b:Market': '+1 Gold' },
  Egypt: { 'b:Granary': '+3 Food', 'u:Archer': `${RULES.specialUnitNumbers.chariotArcherMoves} moves, +${RULES.specialUnitNumbers.chariotArcherVolleyPercent}% shooting melee units; Forest or Hills take its whole turn` },
  Russia: { 'b:Mill': '+4 Food, +1 Production; upgrades your Granary', 'u:Cavalry': `+${RULES.cossackHomelandPercent}% combat strength in or next to own territory` },
  Inca: {
    'u:Archer': `Hills & Forest cost 1 move; +${RULES.specialUnitNumbers.warakaqHillsBonusPercent}% ranged strength from Hills`,
    'b:Roadworks': `+1 Food; links cities within ${RULES.tambosRange} tiles (${RULES.railwaysTambosRange} with Railways)`,
  },
};

/** Core `goals::spec`, exported with the rules: every number a goal counts toward comes from here. */
const goalSpec = (faction: Faction) => RULES.factionGoals[faction];
const goalVp = (faction: Faction): number => goalSpec(faction).vp;
export const factionGoalTarget = (faction: Faction): number => goalSpec(faction).target;
const goalLive = (faction: Faction): boolean => goalSpec(faction).kind === 'Live';
const goalHeld = (faction: Faction): boolean => goalSpec(faction).kind === 'Held';

export interface FactionGoal {
  name: string;
  /** The rule in plain words, short enough for a card. */
  rule: () => string;
  /** Every condition the core checks, for the faction sheet and the Guide (the card's `rule` leaves out the fine print). */
  detail: () => string;
  /** One sentence for the faction sheet; the fine print (`detail`) lives in the Guide. Falls back to `detail`. */
  sheet?: () => string;
  /** The goal as one sentence of what to do, for the Age score check and the phone's people card, where `rule` runs longer; defaults to `rule`. */
  ask?: () => string;
  /** A live goal is held, not earned: it scores only while the condition stands and can be lost. */
  live: boolean;
  /** A held goal belongs to a capturable item (India's Imperial Diwan): whoever holds the item scores it, so it can change hands. Not `live` (its condition is not the owner's own). */
  held?: boolean;
  /** For a held goal: the item whose holder scores ("the Imperial Diwan"), as the terms line names it. */
  heldItem?: string;
  /** What a live goal adds to its rule: the VP is lost when the condition stops holding. */
  liveNote?: string;
  /** The icon of the thing the goal counts. */
  icon: string;
  /** A goal earned by a one-time empire action (`Order::Action`): the action's button label on the race panel. */
  action?: string;
  /** A goal earned by a one-time unit action, offered on the eligible unit itself: the action's button label. */
  unitAction?: string;
  /** Progress rivals can already see (a India city count): the unit and the number it needs. Everything else about a rival's goal is private until it is done. */
  publicCount?: { unit: string; target: number };
}

/**
 * Every faction goal's name, rule, live-or-permanent status and public count, in one place. The
 * victory-race cards, the faction sheets and the Guide all read it, so a redesigned goal is one
 * edit here (the core stays authoritative for what actually scores).
 */
/**
 * The Aztecs use the existing Swarm rule as The New Fire: the one-time sacrifice of population.
 * Its action, dialog and map preview are still built and reachable by any empire whose core goal rule is the Swarm.
 */
export const SWARM_GOAL: FactionGoal = {
  name: 'The New Fire', live: false, icon: 'goal-new-fire', action: 'Kindle the New Fire',
  rule: () => `Offer ${RULES.swarmPopulation} population in one rite (every city keeps 1)`,
  detail: () => `Offer ${RULES.swarmPopulation} population in one rite, biggest cities first; every city keeps 1. Cities and borders shrink`,
};

/** Rome's deed; a missions game asks for a lower level. */
const coloniaAsk = (level: number): string => `Found a city with a level ${level} melee veteran within ${RULES.coloniaBorderReach} tiles of a rival's land`;
export const FACTION_GOAL: Record<Faction, FactionGoal> = {
  Egypt: {
    name: 'The Royal Tomb', live: goalLive('Egypt'), held: goalHeld('Egypt'), heldItem: 'its city', icon: 'goal-royal-tomb', action: 'Build the Royal Tomb',
    rule: () => `Build the Royal Tomb: ${RULES.tombTurns} turns in which no city builds or grows. Whoever holds its city scores ${goalVp('Egypt')} VP`,
    ask: () => `Build the Royal Tomb: ${RULES.tombTurns} turns in which no city builds or grows`,
    detail: () => `While you build it, none of your cities builds or grows. After ${RULES.tombTurns} turns of work it stands at your capital. Whoever holds that city scores ${goalVp('Egypt')} VP`,
  },
  Aztecs: SWARM_GOAL,
  Switzerland: {
    name: 'The Reserve', live: goalLive('Switzerland'), icon: 'yield-gold',
    rule: () => `Keep ${fmtInt(factionGoalTarget('Switzerland'))} Gold in your treasury`,
    detail: () => `Keep ${fmtInt(factionGoalTarget('Switzerland'))} Gold in your treasury. You lose the ${goalVp('Switzerland')} VP while it is below that, and regain it once it recovers`,
    sheet: () => `Keep ${fmtInt(factionGoalTarget('Switzerland'))} Gold in your treasury to hold ${goalVp('Switzerland')} VP`,
  },
  India: {
    name: 'The Imperial Diwan', live: goalLive('India'), held: goalHeld('India'), heldItem: 'the Imperial Diwan', icon: 'building-imperialdiwan',
    rule: () => `Build a Revenue Office in every owned city, then build the Imperial Diwan. Whoever holds its city scores ${goalVp('India')} VP`,
    ask: () => 'Build a Revenue Office in each of your cities, then the Imperial Diwan',
    detail: () => `Every city you own needs a Revenue Office before you can build the Imperial Diwan. Whoever holds its city scores ${goalVp('India')} VP; capture transfers the points`,
    sheet: () => `Build a Revenue Office in every city, then the Imperial Diwan: whoever holds its city scores ${goalVp('India')} VP`,
  },
  Byzantium: {
    name: 'The Walls of Constantinople', live: goalLive('Byzantium'), held: goalHeld('Byzantium'), icon: 'building-wallsofconstantinople',
    rule: () => `Build the Walls of Constantinople in your first capital: ${goalVp('Byzantium')} VP while they stand`,
    ask: () => 'Build the Walls of Constantinople in your first capital',
    detail: () => `Build them in your first capital (${BUILDING_STATS.WallsOfConstantinople.cost} Production, cannot be bought). You hold ${goalVp('Byzantium')} VP while they stand. Their Walls bar grows with each era. After ${RULES.constantinopleWallsQuietTurns} turns without an attack they mend ${RULES.constantinopleWallsRecoveryPercent}% of the bar each turn, and breached Walls rise again. If the city is captured they are destroyed: the captor gains nothing, and you must rebuild them if you retake it`,
    sheet: () => `Build the Walls of Constantinople in your first capital: ${goalVp('Byzantium')} VP while they stand`,
    liveNote: 'You lose the VP if the city is captured; retake it and rebuild them to score again',
  },
  Germany: {
    name: 'Ruhr Foundries', live: goalLive('Germany'), icon: 'building-foundry',
    rule: () => 'Have a Ruhr Foundry in every city you own (at least 4 cities)',
    detail: () => `Have a Ruhr Foundry in every city you own, with at least 4 cities, to hold ${goalVp('Germany')} VP`,
    sheet: () => `Have a Ruhr Foundry in every city you own (at least 4 cities) to hold ${goalVp('Germany')} VP`,
    liveNote: 'You lose the VP if a city lacks a Ruhr Foundry',
  },
  Celts: {
    name: 'Raise the Warbands', live: goalLive('Celts'), icon: 'ui-camp', action: 'Raise the Warbands',
    rule: () => 'Raise the Warbands to keep a warband camp in the territory of every city you own',
    ask: () => 'Keep a warband camp in the territory of each of your cities',
    detail: () => `Raise a warband camp in the territory of each Celtic city. You can do it again ${RULES.wildCooldownTurns} turns later. Barbarians don't attack the Celts, so the camps raid your rivals only. Each camp costs ${RULES.celtsWarbandFeedGold} Gold a turn. You hold the VP while every city has one`,
    sheet: () => `Keep a warband camp in the territory of every city you own to hold ${goalVp('Celts')} VP`,
    liveNote: `You lose the VP in any turn a city has no warband camp, and regain it when every city has one again. After you raise the warbands, you wait ${RULES.wildCooldownTurns} turns to raise them again`,
  },
  Mongols: {
    name: 'The Yam Network', live: goalLive('Mongols'), held: goalHeld('Mongols'), heldItem: 'the Yam Relay Station', icon: 'building-yamrelaystation',
    rule: () => `Build the Yam Relay Station: whoever holds its tile scores ${goalVp('Mongols')} VP`,
    ask: () => 'Build the Yam Relay Station on a tile you choose',
    detail: () => `Build the Yam Relay Station on a chosen tile, one per empire. It replaces that tile's yield and improvement, and lays roads to every city on the map. Whoever holds its tile scores the VP, and every empire's units may cross that holder's land at Peace. Capture the city and both follow you. If the station is destroyed, it can be rebuilt`,
    sheet: () => `Build the Yam Relay Station: whoever holds its tile scores ${goalVp('Mongols')} VP`,
  },
  Sparta: {
    name: 'Honour the Veterans', live: goalLive('Sparta'), icon: 'building-agoge', unitAction: 'Retire this veteran',
    rule: () => `Retire ${factionGoalTarget('Sparta')} veterans in a city with an Agoge`,
    ask: () => `Retire ${factionGoalTarget('Sparta')} veterans of level ${RULES.spartaRetireLevel} or higher in a city with an Agoge`,
    detail: () => `Promote ${factionGoalTarget('Sparta')} veterans to level ${RULES.spartaRetireLevel} or higher, build an Agoge, and retire them there. Each one leaves your army for good`,
  },
  Athens: {
    name: 'Share the Learning', live: goalLive('Athens'), icon: 'building-lyceum', action: 'Share the Learning',
    rule: () => `Share your learning once: every rival gains ${RULES.signalFreeTechs} free technologies of its choice`,
    detail: () => `Share your learning once: every living empire outside your team gains ${RULES.signalFreeTechs} free technologies of its choice, at once`,
  },
  Rome: {
    name: 'Colonia Victrix', live: goalLive('Rome'), held: goalHeld('Rome'), heldItem: 'its city', icon: 'goal-colonia',
    rule: () => `Found a city with a level ${RULES.coloniaLevel} melee veteran within ${RULES.coloniaBorderReach} tiles of a rival's land. Whoever holds it scores ${goalVp('Rome')} VP`,
    ask: () => coloniaAsk(RULES.coloniaLevel),
    detail: () => `Found a city with a level ${RULES.coloniaLevel} melee veteran within ${RULES.coloniaBorderReach} tiles of a rival's land. Whoever holds that city scores ${goalVp('Rome')} VP`,
  },
  Russia: {
    name: 'Scorched Earth', live: goalLive('Russia'), held: goalHeld('Russia'), icon: 'goal-new-fire', action: 'Enact Scorched Earth',
    rule: () => `Destroy all your tile improvements (requires at least ${RULES.russiaScorchedEarthMinImprovements}) for ${goalVp('Russia')} permanent VP`,
    ask: () => `Destroy all your tile improvements (at least ${RULES.russiaScorchedEarthMinImprovements})`,
    detail: () => `Destroy every tile improvement your empire owns (requires at least ${RULES.russiaScorchedEarthMinImprovements} standing improvements) to score ${goalVp('Russia')} permanent VP`,
  },
  Inca: {
    name: 'The Imperial Granaries', live: goalLive('Inca'), icon: 'yield-food',
    rule: () => `Make at least ${RULES.incaGranariesNetFood} surplus Food a turn across your cities`,
    detail: () => `Make at least ${RULES.incaGranariesNetFood} surplus Food a turn across your cities, after feeding your people and army`,
  },
};


const fmtInt = (n: number) => n.toLocaleString('en-US');
/** The goal's short rule (the cards); the full condition is `FACTION_GOAL[f].detail`. */
export const factionGoalRule = (faction: Faction): string => FACTION_GOAL[faction].rule();
/** The goal's act without what it scores: in a missions game it is only a deed. */
export const factionGoalDeed = (faction: Faction): string => (faction === 'Rome' ? coloniaAsk(RULES.missionColoniaLevel) : (FACTION_GOAL[faction].ask ?? FACTION_GOAL[faction].rule)());
/** What a goal scores, in words: "+2 VP once, kept for good" or "+2 VP while held". */
export const factionGoalTerms = (faction: Faction): string => {
  const g = FACTION_GOAL[faction];
  if (faction === 'Byzantium') return `+${goalVp(faction)} VP while the Walls stand`;
  return `+${goalVp(faction)} VP ${g.held ? `while you hold ${g.heldItem ?? 'it'}` : g.live ? 'while held' : 'once, kept for good'}`;
};
/** What to do and what it scores, for a card with no other goal text: "Keep 5,000 Gold in your treasury. +2 VP while held." */
export const factionGoalAsk = (faction: Faction): string => {
  const g = FACTION_GOAL[faction];
  return `${(g.ask ?? g.rule)()}. ${factionGoalTerms(faction)}.`;
};
/** The goal as one line (the picker, the Guide). */
const goalLine = (faction: Faction): string => {
  const g = FACTION_GOAL[faction];
  if (faction === 'Byzantium' || faction === 'Rome' || faction === 'Egypt') return `${g.name}: ${g.detail()}.`;
  return `${g.name}: ${g.detail()} (+${goalVp(faction)} ${g.held ? `VP while you hold ${g.heldItem ?? 'it'}` : g.live ? 'VP while held' : 'VP once, kept for good'}).`;
};

export const FLOWER_WARS = 'Flower Wars: when Aztec melee units help kill an enemy military unit and survive, the nearest Aztec city gains +1 population (no barbarians or Scouts).';
export const AZTEC_NO_HORSES = RULES.aztecNoHorses;
export const HORSE_MOUNTED = RULES.horseMounted as UnitKind[];
/** Core `data::is_horse_mounted`: pre-Modern horse-mounted units (Horseman through Cavalry; not armour). */
export const isHorseMounted = (kind: UnitKind): boolean => HORSE_MOUNTED.includes(kind);
export const FACTION_INFO: Record<Faction, FactionInfo> = {
  Egypt: factionInfo('egypt', 'Egypt', 'The river builds everything.', `Egyptian cities get +${RULES.egyptNileFoodPercent - 100}% Food. Food beyond what their people eat builds whatever the city is working on, units and Settlers included${RULES.egyptNileBuildPercent === 100 ? '' : `: ${RULES.egyptNileBuildPercent} progress for every 100 Food`}.`, uniquePieceText(UNIQUE_PIECE.Egypt, 'Egypt'), goalLine('Egypt'), "Egypt has no Production. A city that is building doesn't grow: switch it to Grow to grow it."),
  Aztecs: factionInfo('aztecs', 'Aztecs', 'War feeds the city. Torches carry the New Fire.', FLOWER_WARS, '', goalLine('Aztecs'), AZTEC_NO_HORSES + '.'),
  Switzerland: factionInfo("switzerland", "Switzerland", "Guard the passes. Keep the accounts.", `${swissTollRule()} ${swissInterestRule()} ${SWISS_CHEAP_BUYS} ${SWISS_PASSES}`, uniquePieceText(UNIQUE_PIECE.Switzerland), goalLine('Switzerland'), `Military unit upkeep is triple: 3 Gold a turn instead of 1. ${SWISS_CAPTURE_RULE}`),
  India: factionInfo("india", "India", "Akbar's regional courts bind a populous empire.", `Cities can be founded 3 tiles apart. +1 Food in every city. Each other Indian city within ${RULES.indiaNetworkRadius} tiles adds ${RULES.indiaNetworkPercentPerCity}% to Food and Production. A city with a Revenue Office pays no city upkeep.`, uniquePieceText(UNIQUE_PIECE.India), goalLine('India'), `Corruption cuts all four city yields by ${RULES.indiaYieldPercentPerHex}% per tile beyond ${RULES.indiaCapitalRadius} from the capital, up to 100%. Production never falls below 3.`),
  Byzantium: factionInfo("byzantium", "Byzantium", "Hold Constantinople.", BYZANTIUM_BUY_CITY, BYZANTIUM_LEGIONARY, goalLine('Byzantium'), BYZANTIUM_COLLAPSE),
  Germany: factionInfo("germany", "Germany", "Coal, steel, and skilled hands.", `Your strategic deposits supply twice as much. Your Gold and Science projects pay more: ${RULES.germanyProjectGoldPercent}% and ${RULES.germanyProjectSciencePercent}% of a city’s Production. Other empires get ${RULES.projectGoldPercent}% and ${RULES.projectSciencePercent}%.`, uniquePieceText(UNIQUE_PIECE.Germany), goalLine('Germany'), 'Each Production building in a German city costs 1 Food.'),
  Celts: factionInfo("celts", "Celts", "Raid, burn and move on.", `A sack takes ${RULES.celtsSackGoldPerPopulation} Gold per population and raises a warband camp. Barbarians don't attack the Celts.`, '', goalLine('Celts'), `Celts burn the cities they capture, except original capitals. A city you founded comes home intact when you retake it. Each barbarian camp within ${RULES.celtsWarbandFeedRadius} tiles of your cities costs ${RULES.celtsWarbandFeedGold} Gold a turn.`),
  Mongols: factionInfo("mongols", "Mongols", "Across the steppe, news travels.", "Military units, Scouts too, get +1 move. Settlers keep 2 moves. Start with a Horseman instead of a Spearman. Horse-mounted units cost 33% less Production and Gold. A city with a Market at least 8 tiles from your capital earns +2 Gold.", uniquePieceText(UNIQUE_PIECE.Mongols), goalLine('Mongols'), "Mongol military units get no defence bonus from terrain, though fortifying still works. The Mongols never build or upgrade Walls, and a city they capture loses its Walls."),
  Sparta: factionInfo("sparta", "Sparta", "Train in the agoge. Hold the line.", `Spartan military units start at level 1, gain experience 50% faster, and alone can reach level 6, Spartan Veteran. Each level adds ${RULES.promotion.strengthPercent}% to a unit's strength. Hoplites gain +${HOPLITE_PHALANX_STRENGTH} strength next to another Hoplite. The melee line fights at full strength when wounded. Capturing a city fully heals Spartan melee units within 2 tiles.`, uniquePieceText(UNIQUE_PIECE.Sparta), goalLine('Sparta'), `Settlers and non-military buildings cost 50% more Production, except Walls and its upgrades and the Agoge.`),
  Athens: factionInfo("athens", "Athens", "Debate in the agora. Study at the Lyceum.", "Every ruin also gives you 20 Science.", uniquePieceText(UNIQUE_PIECE.Athens), goalLine('Athens'), `Markets yield only +1 Gold instead of +3, at the normal ${RULES.buildingStats.Market.cost} Production cost. A rival that captures one of your cities gets one free technology you know and it lacks (once per city for each rival).`),
  Rome: factionInfo('rome', 'Rome', 'Serve the legion. Earn the land.', 'A full-health melee veteran (level 1 or higher) can found a city; the unit is consumed.', 'Legionary replaces the Phalangite: a city it founds starts at population 2. ' + uniquePieceText(UNIQUE_PIECE.Rome), goalLine('Rome'), 'Rome cannot train or buy Settlers.'),
  Russia: factionInfo('russia', 'Russia', 'Endless land. Endless levies.', 'Mass Conscription: land military units (melee, ranged, mounted; not Scouts or Aircraft) cost 50% Production and 50% Gold.', `Cossack replaces Cavalry: +${RULES.cossackHomelandPercent}% combat strength in or next to own territory. ` + uniquePieceText(UNIQUE_PIECE.Russia), goalLine('Russia'), `Every land military unit requires city population 2+, consumes 1 population on training or purchase, and fights at −${RULES.russiaConscriptPenaltyPercent}% combat strength.`),
  Inca: factionInfo('inca', 'Inca', 'Stone, roads, and full granaries — no coin.', `Mit'a moneyless economy: unit upgrades cost 0 Gold, and zero Gold upkeep for armies, cities, or Alliances. Start with a Warak'aq instead of a Spearman. All Inca units spend 1 move to enter Hills or Forest, plus any river crossing cost.`, `Warak'aq replaces the Archer: +${RULES.specialUnitNumbers.warakaqHillsBonusPercent}% ranged strength from Hills. ` + uniquePieceText(UNIQUE_PIECE.Inca), goalLine('Inca'), `The Inca use no Gold; they pay the Tribute in Food. Each military unit beyond the first two costs ${RULES.incaMitaArmyFoodUpkeep} Food per turn from their cities.`),

};

/** Permanent award for the paid faction objective, matching core scoring. */
export const factionGoalVp = (faction: Faction): number => goalVp(faction);
export const GERMANY_PROJECT_GOLD_PERCENT = RULES.germanyProjectGoldPercent;
export const EGYPT_NILE_BUILD_PERCENT = RULES.egyptNileBuildPercent;
export const GERMANY_PROJECT_SCIENCE_PERCENT = RULES.germanyProjectSciencePercent;
/** Every other empire's Gold and Science projects, and everyone's Food project (core `data::PROJECT_*_PERCENT`). */
export const PROJECT_GOLD_PERCENT = RULES.projectGoldPercent;
export const PROJECT_SCIENCE_PERCENT = RULES.projectSciencePercent;
export const PROJECT_FOOD_PERCENT: number = RULES.projectFoodPercent;
/** A faction's share of city Production a project converts (core `project_percent`). */
export const projectPercent = (faction: Faction | undefined, project: 'Gold' | 'Science' | 'Food'): number =>
  project === 'Food' ? PROJECT_FOOD_PERCENT
    : faction === 'Germany'
      ? project === 'Gold' ? GERMANY_PROJECT_GOLD_PERCENT : GERMANY_PROJECT_SCIENCE_PERCENT
      : project === 'Gold' ? PROJECT_GOLD_PERCENT : PROJECT_SCIENCE_PERCENT;
/** Food for the first growth (population 1 to 2) (core `FIRST_GROWTH`). */
export const FIRST_GROWTH = RULES.firstGrowth;
/** Food a later growth costs: `GROWTH_BASE` plus `GROWTH_PER_POP` for every population above 1 (core `data::GROWTH_BASE`, `GROWTH_PER_POP`). */
export const GROWTH_BASE: number = RULES.growthBase;
export const GROWTH_PER_POP: number = RULES.growthPerPop;
/** Each Settler an empire has trained makes the next one cost this much more (core `data::SETTLER_COST_STEP`). */
export const SETTLER_COST_STEP: number = RULES.settlerCostStep;

/** Core `improvements`: names, base costs, upgrade techs and terrain yields, generated. */
export const IMPROVEMENT_INFO = RULES.improvements.kinds as unknown as Record<ImprovementKind, { name: string; upgradedName: string; cost: number; upgradeTech: TechId | null; terrainBaseYields: Yields; terrainUpgradeYields: Yields }>;
export const IMPROVEMENT_KINDS = Object.keys(IMPROVEMENT_INFO).sort() as ImprovementKind[];
/** Every improvement has one build-list line; tile-specific yield forecasts stay in More. */
export const IMPROVEMENT_SUMMARY: Record<ImprovementKind, string> = {
  Aquaculture: 'Adds Food to a worked Coast tile; cannot be pillaged',
  Farm: 'Adds Food to a worked tile; improves automatically later',
  FishingBoats: 'Adds Food on Fish and upgrades later. Cannot be pillaged.',
  LumberMill: 'Adds Production to a worked Forest tile; improves automatically later',
  QuartzMine: 'Adds tile yields and Silicon supply',
  Mine: 'Adds Production to a worked tile, plus supply on Iron or Coal',
  OilWell: 'Adds tile yields and Oil supply',
  Pasture: 'Adds Food to a worked tile; improves automatically later',
  Quarry: 'Adds Production to a worked tile',
  SaltpetreWorks: 'Adds tile yields and Niter supply',
};
/** A project's card text. Egypt's projects convert the build progress its surplus Food makes. */
function projectCopy(project: 'Gold' | 'Science' | 'Food' | 'Grow', faction?: Faction, missions = false): { summary: string; blurb: string } {
  const ours = missions ? ' A project your city runs for a mission stops by itself.' : '';
  if (project === 'Grow') return { summary: 'Grows the city with its surplus Food instead of building', blurb: `Surplus Food grows the city. Alone, it keeps growing; with a queued item after it, it grows once, then starts the next item.${ours}` };
  const pct = projectPercent(faction, project);
  const from = faction === 'Egypt' ? 'the city’s Food-made build progress' : 'city Production';
  return {
    summary: `Turns ${pct}% of ${from} into ${project}`,
    blurb: `While it runs, this city builds nothing else, and ${pct}% of ${faction === 'Egypt' ? 'the city’s Food-made build progress' : 'its Production'} comes out as ${project} every turn. It never finishes: pick another item to stop it.${ours}`,
  };
}
export const improvementName = (kind: ImprovementKind, upgraded = false): string =>
  upgraded ? IMPROVEMENT_INFO[kind].upgradedName : IMPROVEMENT_INFO[kind].name;

export const factionName = (faction: Faction): string => FACTION_INFO[faction].name;

export const FACTION_ADJECTIVE: Record<Faction, string> = {
  Switzerland: 'Swiss', Mongols: 'Mongol', Sparta: 'Spartan', Germany: 'German',
  Aztecs: 'Aztec', India: 'Indian', Byzantium: 'Byzantine', Celts: 'Celtic', Athens: 'Athenian',
  Egypt: 'Egyptian', Rome: 'Roman', Russia: 'Russian', Inca: 'Inca',
};

/** Faction replacement names, generated from core (`data::building_name_for`, `unit_name_for`). */
const FACTION_NAMES = RULES.factionNames as Record<Faction, Partial<Record<BuildingKind | UnitKind, string>>>;
export const factionItemName = (faction: Faction, kind: BuildingKind | UnitKind): string | undefined => FACTION_NAMES[faction]?.[kind];

/** Core `data::MONGOL_WALLS_REASON`. */
const MONGOL_WALLS_REASON: string = RULES.mongolWallsReason;

/** Core `data::is_walls_line`: Walls and every later wall level (the Walls family). */
export function isWallsLine(building: BuildingKind): boolean {
  for (let b: BuildingKind | undefined = building; b; b = BUILDING_STATS[b].predecessor) if (b === 'Walls' || b === 'UpgradeWalls') return true;
  return false;
}

/** Mirrors core `data::faction_excluded_building_at`: the Mongols never have the Walls line (rules 57). */
export function factionExcludedBuilding(faction: Faction, building: BuildingKind): string | null {
  if (faction !== 'Sparta' && building === 'Agoge') return 'Only Sparta can build an Agoge';
  if (building === 'RiceStorehouse') return 'No people can build the Rice Storehouse yet';
  if (faction !== 'India' && building === 'ImperialDiwan') return 'Only India can build the Imperial Diwan';
  if (faction !== 'Byzantium' && building === 'WallsOfConstantinople') return 'Only Byzantium can build the Walls of Constantinople';
  if (faction !== 'Mongols' && building === 'YamRelayStation') return 'Only Mongols can build the Yam Relay Station';
  if (faction === 'Mongols' && isWallsLine(building)) return MONGOL_WALLS_REASON;
  return null;
}

/** Mirrors core `data::available_to_faction`: the faction can build it and it does something
 * for the faction under its own rules. Replacements are the same item kinds. */
/** Core `data::is_workshop_line_building`: the Workshop and its upgrades. */
function isWorkshopLine(building: BuildingKind): boolean {
  for (let b: BuildingKind | undefined = building; b; b = BUILDING_STATS[b].predecessor) if (b === 'Workshop') return true;
  return false;
}
function isMarketLine(building: BuildingKind): boolean {
  for (let b: BuildingKind | undefined = building; b; b = BUILDING_STATS[b].predecessor) if (b === 'Market') return true;
  return false;
}

/** Rule-aware technology display name: in Industry (Beta), Machine Age `Steel` displays as `Indirect Fire`. */
export const techName = (tech: TechId, industry = false): string =>
  industry && tech === 'Steel' ? 'Indirect Fire' : TECH_NAME[tech];

/** Rule-aware building population requirement (Industry Forge is pop 3). */
export const buildingMinPopulation = (building: BuildingKind, industry = false): number =>
  industry && building === 'Forge' ? 3 : (BUILDING_STATS[building].minPopulation ?? 0);

export function availableToFaction(faction: Faction, item: ProductionItem, industry = false): boolean {
  if (item.kind === 'Building' && (item.building === 'FertilizerWorks' || item.building === 'HaberBoschPlant' || item.building === 'MunitionsWorks')) return industry;
  // Nile Egypt grows with Grow, so it has no Food project (core `available_to_faction_rules`).
  if (item.kind === 'Project') {
    if (item.project === 'Grow') return faction === 'Egypt';
    if (item.project === 'Food') return faction !== 'Egypt';
    if (item.project === 'Gold') return faction !== 'Inca';
    return true;
  }
  // The Nile: Egypt has no Production, so the Workshop line would do nothing — except in Industry (Beta),
  // where Workshop/Forge/Factory unlock Steel, Machines, tanks and aircraft at 0 Production.
  if (faction === 'Egypt' && item.kind === 'Building' && isWorkshopLine(item.building)) return industry;
  // Mit'a: Inca uses no Gold, so Market/Bank/Stock Exchange and Suez Canal are unavailable.
  if (faction === 'Inca' && (item.kind === 'Building' || item.kind === 'Wonder') && (isMarketLine(item.building) || item.building === 'SuezCanal')) return false;
  if (item.kind === 'Unit') return (faction !== 'Aztecs' || !HORSE_MOUNTED.includes(item.unit)) && (faction !== 'Rome' || item.unit !== 'Settler');
  if (item.kind === 'Improvement') return true;
  const b = item.building;
  if (factionExcludedBuilding(faction, b)) return false;
  return isGreatWork(b) || b === 'Agoge' || b === 'YamRelayStation' || b === 'ImperialDiwan' || b === 'WallsOfConstantinople'
    || b === 'AirDefence' || b === 'UpgradeWalls' || buildingStatsFor(faction, b).cityStrength > 0
    || Object.values(buildingStatsFor(faction, b).yields).some((n) => !!n);
}

/** Core `data::available_to_player`: no rule reads the era since the Mongols' Walls stopped opening in the Medieval era (rules 57). */
export function availableToPlayer(faction: Faction, item: ProductionItem, industry = false): boolean {
  return availableToFaction(faction, item, industry);
}

/** The building families named in effect lines. Only the Workshop family changes with the faction: Germany's Forge is the Ruhr Foundry. */
const FAMILY_NAMES: Record<string, string> = {
  Granary: 'Granary and Mill', Library: 'Library, University and Research Lab', Market: 'Market and Bank',
  University: 'University and Research Lab',
};
export const familyNames = (faction: Faction | undefined, family: string): string =>
  family === 'Workshop' ? `Workshop, ${itemName({ kind: 'Building', building: 'Forge' }, faction)} and Factory` : FAMILY_NAMES[family];
/** Player-facing wording of core's effect lines: "+1 Food for each Granary and Mill" (not "family"), the viewer's own building names. Core names the standard units; the Mongols' Cataphract is the Keshig: Horsemen upgrade into it, and its own upgrade drops the bow. */
const factionEffectLabel = (faction: Faction, label: string): string => {
  const text = label
    .replace(/^\+1 (\w+) per (Granary|Workshop|Library|Market|University) family$/, (_, y: string, b: string) => `+1 ${y} for each ${familyNames(faction, b)}`)
    .replace(/^Every city claims its best available ring-2 tile$/, 'Each city claims its best tile 2 tiles out')
    .replace(/^Stealth aircraft use 1 Silicon each; earlier aircraft keep Oil$/, 'Stealth aircraft use Silicon instead of Oil');
  return faction === 'Mongols'
    ? text.replace(/^Horsemen can upgrade to Cataphracts$/, 'Horsemen can upgrade to Keshigs').replace(/^Cataphracts can upgrade to (.+)$/, 'Keshigs can upgrade to $1 and lose the bow')
    : text;
};
/** Immediate research effects of a tech (generated from core), in the faction's own words. */
export const techCardEffectsFor = (faction: Faction, tech: TechId, industry = false): string[] =>
  ((industry && INDUSTRY_TREE.techCardEffects[faction][tech]) || (RULES.techCardEffects as Record<Faction, Record<TechId, string[]>>)[faction][tech]).map((label) => factionEffectLabel(faction, label));

/** Core `data::tech_has_benefit`: false means the faction skips the tech (known from the start, never researched). */
export const techHasBenefit = (faction: Faction, tech: TechId, industry = false): boolean =>
  (industry ? INDUSTRY_TREE.techBenefit[faction][tech] : undefined) ?? (RULES.techBenefit as Record<Faction, Record<TechId, boolean>>)[faction][tech];

export const FACTION_PIECES: Record<Exclude<Faction, 'Aztecs' | 'Celts'>, { item: ProductionItem; name: string }> & { Aztecs: null; Celts: null } = {
  Aztecs: null,
  Switzerland: { item: { kind: 'Building', building: 'Walls' }, name: 'Alpine Redoubt' },
  India: { item: { kind: 'Building', building: 'Market' }, name: 'Revenue Office' },
  Byzantium: { item: { kind: 'Unit', unit: 'Pikeman' }, name: 'Tagmatic Soldier' },
  Germany: { item: { kind: 'Building', building: 'Forge' }, name: 'Ruhr Foundry' },
  Celts: null,
  Mongols: { item: { kind: 'Unit', unit: 'Cataphract' }, name: 'Keshig' },
  Sparta: { item: { kind: 'Unit', unit: 'Spearman' }, name: 'Spartan Hoplite' },
  Athens: { item: { kind: 'Building', building: 'Library' }, name: 'Lyceum' },
  Egypt: { item: { kind: 'Building', building: 'Granary' }, name: 'Royal Granary' },
  Rome: { item: { kind: 'Building', building: 'Walls' }, name: 'Castrum' },
  Russia: { item: { kind: 'Building', building: 'Mill' }, name: 'Zemstvo' },
  Inca: { item: { kind: 'Building', building: 'Roadworks' }, name: 'Tambos' },
};

/** What a production card says about an item: a faction piece's own short line, else the description. */
/** The buildings behind a faction goal hold no VP by themselves in a missions game, so their words promise none. */
export const MISSION_BUILDING: Partial<Record<BuildingKind, { summary: string; blurb: string }>> = {
  ImperialDiwan: { summary: 'Build after every city has a Revenue Office; it can count toward a mission', blurb: 'India only: build after every owned city has a Revenue Office. It can count toward a mission.' },
  WallsOfConstantinople: { summary: 'First capital only: Walls that grow and mend; they can count toward a mission', blurb: `Byzantium, first capital only: bigger Walls, growing each era, mending after ${RULES.constantinopleWallsQuietTurns} turns unattacked. Can count toward a mission; lost with the city.` },
  YamRelayStation: { summary: 'Links cities by road; it can count toward a mission', blurb: 'Each Mongol empire gets one. It lays roads to every city on the map, and it can count toward a mission.' },
};
/** "+2 Gold": what a world wonder gives its city. */
const wonderGives = (building: BuildingKind, faction?: Faction): string => nileWonder(faction, building) ? '0 Production in Egypt'
  : Object.entries(faction ? buildingCardStats(faction, building).yields : BUILDING_STATS[building].yields).filter(([, n]) => n).map(([k, n]) => `+${n} ${k[0]!.toUpperCase()}${k.slice(1)}`).join(', ');
/** A world wonder in a missions game: the work of a mission, with no VP and no race. */
function missionWonder(building: BuildingKind, faction?: Faction): { summary: string; blurb: string } {
  const gives = wonderGives(building, faction), needs = greatWorkRequirement(building);
  const name = needs && itemName({ kind: 'Building', building: needs[0] }, faction);
  const where = !needs ? '' : needs[1] > 1 ? ` Needs a ${name} in ${needs[1]} cities, this one included.` : ` Needs a ${name} in its city.`;
  return { summary: `World wonder: ${gives}`, blurb: `Built for a mission. Its city gains ${gives}.${where}` };
}
export const missionBuilding = (item: ProductionItem, missions: boolean, faction?: Faction) => (!missions || (item.kind !== 'Building' && item.kind !== 'Wonder') ? undefined
  : isGreatWork(item.building) ? missionWonder(item.building, faction) : MISSION_BUILDING[item.building]);

export function itemCardText(item: ProductionItem, faction?: Faction, industry = false, missions = false): string {
  const deed = missionBuilding(item, missions, faction);
  if (deed) return deed.blurb;
  if (industry && faction === 'Egypt' && item.kind === 'Building' && isWorkshopLine(item.building)) {
    return itemDescription(item, faction, true);
  }
  return (faction && CARD_TEXT[faction]?.[itemKey(item)]) || itemDescription(item, faction, industry, missions);
}

/** A build card's More adds detail: drop the text's first sentence when it only restates a line the card already shows. */
export function moreText(text: string, ...cardLines: string[]): string {
  const norm = (s: string) => s.toLowerCase().replace(/[.\s]+$/, '').trim();
  const lead = text.match(/^(.*?\.)\s+(\S[\s\S]*)$/);
  return lead && cardLines.some((line) => line && norm(line) === norm(lead[1])) ? lead[2] : text;
}

/** The Nile cancels Production at the city level, after the raw building stats are applied. */
export function nileWonder(faction: Faction | undefined, building: BuildingKind): boolean {
  return faction === 'Egypt' && isGreatWork(building) && isProductionBuilding(building);
}

/** Mit'a (core `data::building_stats_for_rules`): a building whose Gold the Inca get as Food says Food. The text is the
 * standard item's, so the swap is read from the faction's own stat line rather than written per building. */
export function goldAsFood(faction: Faction | undefined, building: BuildingKind, text: string): string {
  if (!faction) return text;
  const was = BUILDING_STATS[building].yields, now = buildingStatsFor(faction, building).yields;
  const swapped = (was.gold ?? 0) > 0 && (now.gold ?? 0) === 0 && (now.food ?? 0) === (was.food ?? 0) + (was.gold ?? 0);
  return swapped ? text.replace(/\bGold\b/g, 'Food') : text;
}

/** Show the payoff before the player has any units drawing on this supply. */
export function industryUse(good: ManufacturedGood, known: readonly TechId[]): string {
  const first = { Steel: 'Crossbowman', Munitions: 'Rifleman', Machines: 'EarlyTank' } as const;
  const tech = unitRequires(first[good], true);
  if (tech && !known.includes(tech)) {
    const unlock = good === 'Munitions' ? 'lets you upgrade Musketmen to Riflemen'
      : `unlocks ${pluralUnit(UNIT_NAME[first[good]])}`;
    return `${techName(tech, true)} ${unlock}. Each needs 1 ${good} supply.`;
  }
  switch (good) {
    case 'Steel': return 'Each Crossbowman needs 1 Steel. Factories use Steel to make Machines.';
    case 'Munitions': return 'Riflemen, Trench Infantry, Infantry and Rocket Artillery each need 1 Munitions supply.';
    case 'Machines': return 'Tanks and aircraft each need 1 Machines supply.';
  }
}

export function industryProduct(building: BuildingKind): ManufacturedGood | null {
  switch (building) {
    case 'Forge': return 'Steel';
    case 'MunitionsWorks': return 'Munitions';
    case 'Factory': return 'Machines';
    default: return null;
  }
}

export function industryBuildingLine(building: BuildingKind, faction: Faction | undefined, known: readonly TechId[]): string | null {
  const recipe = industryBuildingRecipe(building, faction, known.includes('Combustion'));
  const good = industryProduct(building);
  return good ? `${recipe} · ${industryUse(good, known)}` : recipe;
}

/** One short description for every production kind; detail, blockers and forecasts are separate. */
export function itemSummary(item: ProductionItem, faction?: Faction, industry = false, missions = false, known: readonly TechId[] = []): string {
  const deed = missionBuilding(item, missions, faction);
  if (deed) return deed.summary;
  if (industry && item.kind === 'Building') {
    const recipe = industryBuildingLine(item.building, faction, known);
    if (recipe) {
      if (faction === 'Egypt' && isWorkshopLine(item.building)) {
        return `0 Production · ${recipe}`;
      }
      if (item.building === 'Forge' || item.building === 'Factory') {
        const prod = buildingStatsFor(faction ?? 'India', item.building).yields.production ?? 0;
        return prod > 0 ? `+${prod} Production · ${recipe}` : recipe;
      }
      return recipe;
    }
  }
  if (industry && faction === 'Egypt' && item.kind === 'Building' && isWorkshopLine(item.building)) {
    return '0 Production (Egypt); unlocks Steel, Machines, tanks and aircraft';
  }
  const override = faction && CARD_SUMMARY[faction]?.[itemKey(item)];
  if (override) return override;
  if (item.kind === 'Unit') return UNIT_STATS[item.unit].summary;
  if ((item.kind === 'Building' || item.kind === 'Wonder') && nileWonder(faction, item.building)) {
    return `World wonder: 0 Production in Egypt and +${GREAT_WORK_VP} VP (builder only)`;
  }
  if (item.kind === 'Building' || item.kind === 'Wonder') return goldAsFood(faction, item.building, BUILDING_STATS[item.building].summary);
  // The Nile: Egypt has no Production, so its Mine is for Copper's Gold and the supply.
  if (item.kind === 'Improvement') return faction === 'Egypt' && item.improvement === 'Mine' ? 'Gives Gold on Copper, and supply on Iron or Coal' : IMPROVEMENT_SUMMARY[item.improvement];
  return projectCopy(item.project, faction).summary;
}

export function itemDescription(item: ProductionItem, faction?: Faction, industry = false, missions = false): string {
  const deed = missionBuilding(item, missions, faction);
  if (deed) return deed.blurb;
  if (industry && faction === 'Egypt' && item.kind === 'Building' && isWorkshopLine(item.building)) {
    return '0 Production (Egypt); unlocks Steel, Machines, tanks and aircraft.';
  }
  if (item.kind === 'Improvement') {
    const info = IMPROVEMENT_INFO[item.improvement];
    const upgradeNote = info.upgradeTech && info.upgradedName !== info.name
      ? ` Becomes ${/^[AEIOU]/.test(info.upgradedName) ? 'an' : 'a'} ${info.upgradedName} by itself with ${TECH_NAME[info.upgradeTech]}.`
      : '';
    return `Improves a worked tile owned by this city.${upgradeNote}`;
  }
  if (item.kind === 'Project') return projectCopy(item.project, faction, missions).blurb;
  const piece = faction ? FACTION_PIECES[faction] : null;
  const pieceText = faction && (PIECE_TEXT[faction]?.[itemKey(item)] ?? (piece && sameItem(item, piece.item) ? FACTION_INFO[faction].unique : undefined));
  if (faction && pieceText) return pieceText;
  if (faction === 'Sparta' && item.kind === 'Building' && item.building === 'Agoge') return BUILDING_STATS.Agoge.blurb;
  if (faction === 'Athens' && item.kind === 'Building' && item.building === 'Market') return `Athens Markets yield +${buildingStatsFor('Athens', 'Market').yields.gold ?? 0} Gold instead of +${BUILDING_STATS.Market.yields.gold ?? 0}.`;
  if (item.kind === 'Building' && BUILDING_STATS[item.building].predecessor) {
    const stats = BUILDING_STATS[item.building];
    const from = itemName({ kind: 'Building', building: stats.predecessor! }, faction);
    const text = `${stats.blurb}. Upgrades your ${from}.${stats.minPopulation ? ` Needs ${stats.minPopulation} population.` : ''}`;
    if (faction === 'Germany' && item.building === 'Factory') return `${text} ${GERMANY_FACTORY_NOTE}`;
    return faction === 'Mongols' && buildingFamily(item.building) === 'Market' ? `${text} ${MONGOLS_MARKET_NOTE}` : text;
  }
  if (faction === 'Mongols' && item.kind === 'Building' && buildingFamily(item.building) === 'Market') return `${BUILDING_STATS[item.building].blurb}. ${MONGOLS_MARKET_NOTE}`;
  if (item.kind === 'Unit') {
    const stats = unitStatsFor(faction ?? 'India', item.unit);
    return `${stats.strength} strength${stats.ranged ? `, ${stats.ranged} ranged · ${hasUnlimitedAirRange(item.unit) ? 'strikes anywhere on the map' : `range ${stats.range}`}` : ''}${unitClass(item.unit) === 'Air' ? '' : `, ${stats.moves} moves`}. ${UNIT_STATS[item.unit].blurb}`;
  }
  const successor = BUILDING_KINDS.find((b) => BUILDING_STATS[b].predecessor === item.building);
  if (successor) {
    const next = BUILDING_STATS[successor];
    return `${BUILDING_STATS[item.building].blurb}. Upgrades to the ${itemName({ kind: 'Building', building: successor }, faction)}${next.requires ? ` with ${TECH_NAME[next.requires]}` : ''}.`;
  }
  return buildingBlurb(faction, item.building);
}

export function buildingBlurb(faction: Faction | undefined, building: BuildingKind): string {
  if (nileWonder(faction, building)) {
    return `The Nile gives Egypt no Production. Only one empire can build this wonder, and its builder scores +${GREAT_WORK_VP} VP while holding it.`;
  }
  return goldAsFood(faction, building, BUILDING_STATS[building].blurb);
}

/** What a German Factory leaves standing: the Foundry stays, and the goal still counts it (core `goals::factory_cities` counts the Forge-slot building wherever it stands). */
export const GERMANY_FACTORY_NOTE = `The city keeps its Ruhr Foundry, and it still counts for ${FACTION_GOAL.Germany.name}.`;

/** The Mongol Market bonus on Market-family cards (once per city; upgrades add no more). */
const MONGOLS_MARKET_NOTE = 'A city at least 8 tiles from your capital also earns +2 Gold, once for the Market and its upgrades.';

export function itemName(item: ProductionItem, faction?: Faction): string {
  if (item.kind === 'Project') return item.project === 'Grow' ? 'Grow' : `${item.project} project`;
  // An old save can hold an item this build no longer has: its id is the readable fallback, never "undefined".
  if (item.kind === 'Improvement') return IMPROVEMENT_INFO[item.improvement]?.name ?? String(item.improvement);
  const replacement = faction && factionItemName(faction, item.kind === 'Unit' ? item.unit : item.building);
  if (replacement) return replacement;
  // A faction that renames its Walls upgrades them under that name ("Upgrade Alpine Redoubt"), on every screen (#2152).
  const ownWalls = item.kind === 'Building' && item.building === 'UpgradeWalls' && faction && factionItemName(faction, 'Walls');
  if (ownWalls) return `Upgrade ${ownWalls}`;
  return (item.kind === 'Unit' ? UNIT_NAME[item.unit] : BUILDING_NAME[item.building]) ?? String(item.kind === 'Unit' ? item.unit : item.building);
}

/** The viewer's own name for the Forge-slot building, plural ("Forges", "Ruhr Foundries"). */
export function forgesName(faction?: Faction): string {
  const name = itemName({ kind: 'Building', building: 'Forge' }, faction);
  return name.endsWith('y') ? `${name.slice(0, -1)}ies` : `${name}s`;
}

/** An era objective names the standard building. A faction that replaces it reads its own name. */
export function factionObjectiveText(text: string, faction?: Faction): string {
  if (!faction) return text;
  let out = text;
  for (const kind of Object.keys(BUILDING_NAME) as BuildingKind[]) {
    const own = itemName({ kind: 'Building', building: kind }, faction), standard = BUILDING_NAME[kind];
    if (own !== standard) out = out.replace(new RegExp(`\\b(?:a|an) ${standard}\\b(?!-line)`), `${/^[AEIOU]/.test(own) ? 'an' : 'a'} ${own}`);
  }
  return out;
}

export function itemKey(item: ProductionItem): string {
  if (item.kind === 'Improvement') return `i:${item.improvement}:${item.tile.q},${item.tile.r}`;
  if (item.kind === 'Wonder') return `w:${item.building}:${item.tile.q},${item.tile.r}`;
  return item.kind === 'Unit' ? `u:${item.unit}` : item.kind === 'Building' ? `b:${item.building}` : `p:${item.project}`;
}

// Asset filenames still use stable faction IDs. Display copy is free to change independently.
const FACTION_UNIT_ICON: Partial<Record<Faction, Partial<Record<UnitKind, string>>>> = {
  Byzantium: { Pikeman: 'unit-tagmatic' },
  Rome: { Phalangite: 'unit-legionary' },
  Mongols: { Cataphract: 'unit-keshig' }, Sparta: { Spearman: 'unit-spartanhoplite' },
  Aztecs: { Spearman: 'unit-eaglewarrior' }, Egypt: { Archer: 'unit-chariot-archer' }, Celts: { Phalangite: 'unit-gaesatae' }, Athens: { CompositeArcher: 'unit-peltast' },
  India: { Knight: 'unit-warelephant' }, Switzerland: { Pikeman: 'unit-reislaufer' }, Germany: { Tank: 'unit-panzer' },
  Inca: { Archer: 'unit-archer' },
};
const FACTION_BUILDING_ICON: Partial<Record<Faction, Partial<Record<BuildingKind, string>>>> = {
  Switzerland: { Walls: 'building-alpineredoubt' }, Germany: { Forge: 'building-foundry' },
  Athens: { Library: 'building-lyceum' },
  India: { Market: 'building-market-india' },
  Egypt: { Granary: 'building-royalgranary' },
  Rome: { Walls: 'building-castrum' },
  Inca: { Roadworks: 'building-roadworks' },
};

/** A unit's icon name: its faction replacement's own icon when `faction` has one. */
export function unitIconName(kind: UnitKind, faction?: Faction): string {
  return (faction && FACTION_UNIT_ICON[faction]?.[kind]) || `unit-${kind.toLowerCase()}`;
}

/** A building's icon name: its faction replacement's own icon (Alpine Redoubt, Ruhr Foundry, Lyceum) when `faction` has one. */
export function buildingIconName(kind: BuildingKind, faction?: Faction): string {
  if (kind === 'UpgradeWalls') return buildingIconName('Walls', faction);
  return (faction && FACTION_BUILDING_ICON[faction]?.[kind]) || `building-${kind.toLowerCase()}`;
}

/** The icon name for a production item (city panel, production picker and map banner meters). */
export function itemIcon(item: ProductionItem, faction?: Faction): string {
  if (item.kind === 'Improvement') return `improvement-${item.improvement.toLowerCase()}`;
  if (item.kind === 'Wonder') return buildingIconName(item.building, faction);
  return item.kind === 'Unit' ? unitIconName(item.unit, faction) : item.kind === 'Building' ? buildingIconName(item.building, faction) : item.project === 'Grow' ? 'yield-food' : `yield-${item.project.toLowerCase()}`;
}

export function sameItem(a: ProductionItem | null | undefined, b: ProductionItem | null | undefined) {
  return !!a && !!b && itemKey(a) === itemKey(b);
}

/** Higher tiers satisfy the original family without independent stacked buildings. */
function buildingSatisfies(built: BuildingKind, required: BuildingKind): boolean {
  if (built === required) return true;
  const previous = BUILDING_STATS[built].predecessor;
  return !!previous && buildingSatisfies(previous, required);
}
export function hasBuilding(buildings: readonly BuildingKind[], required: BuildingKind): boolean {
  return buildings.some((built) => buildingSatisfies(built, required));
}
/** The first building of its line. An old save's queue can still name a retired building, which is its own line. */
export function buildingFamily(building: BuildingKind): BuildingKind {
  const previous = BUILDING_STATS[building]?.predecessor;
  return previous ? buildingFamily(previous) : building;
}
/** Walls, their upgrades and the Walls of Constantinople: held back while the city is under attack (core `rules::cities::walls_work_blocked`). */
export const isWallsWork = (item: ProductionItem | null | undefined): boolean =>
  item?.kind === 'Building' && (item.building === 'UpgradeWalls' || item.building === 'WallsOfConstantinople' || buildingFamily(item.building) === 'Walls');
export function terrainYieldsFor(faction: Faction, terrain: Terrain): Yields {
  void faction;
  return TERRAIN_YIELDS[terrain];
}

export function unitStatsFor(faction: Faction, kind: UnitKind) {
  return { ...UNIT_STATS[kind], ...factionUnitStats[faction][kind] };
}
/** The Production cost `faction` pays to build `kind` before city/tech modifiers (core `economy::production_cost`: Mongols horse discount). */
export function effectiveUnitCost(faction: Faction, kind: UnitKind): number {
  const base = unitStatsFor(faction, kind).cost;
  return faction === 'Mongols' && HORSE_MOUNTED.includes(kind)
    ? Math.floor((base * RULES.mongolsHorseCostPercent) / 100)
    : base;
}
/** The standard unit as `faction` would field it with only its faction-wide rules: what a faction piece is compared against ("Archer: 15 ranged"). */
export function standardUnitStatsFor(faction: Faction, kind: UnitKind) {
  return { ...UNIT_STATS[kind], ...standardUnitStats[faction][kind] };
}
/** The unit each faction's special unit replaces (core `data::special_unit`): every faction has one. */
export const SPECIAL_UNIT: Record<Faction, UnitKind> = RULES.specialUnits as Record<Faction, UnitKind>;
/** A faction's special unit, as its own people name it ("Eagle Warrior"). */
export const specialUnitName = (faction: Faction): string => itemName({ kind: 'Unit', unit: SPECIAL_UNIT[faction] }, faction);
/** What sets the special unit apart from the plain unit it replaces, in words and from the core's numbers (the stat line shows the rest). */
/** Guide-only fine print for a special unit, a sentence or ''. The card says the short rule (specialUnitEdge). */
export function specialUnitGuideNote(faction: Faction): string {
  return faction === 'Egypt' ? 'A road through Forest or Hills lets it in at the road’s cost.' : '';
}

export function specialUnitEdge(faction: Faction): string {
  const n = RULES.specialUnitNumbers;
  const own = unitStatsFor(faction, SPECIAL_UNIT[faction]);
  const plain = UNIT_STATS[SPECIAL_UNIT[faction]];
  switch (faction) {
    case 'Aztecs': return `+${n.eagleWarriorStrength} strength, +${n.eagleWarriorCost} Production`;
    case 'Celts': return `+${n.gaesataeAttack} strength attacking, −${-n.gaesataeDefense} defending`;
    case 'Athens': return `${n.peltastMoves} moves instead of ${plain.moves}, the same shot`;
    case 'Egypt': return `${n.chariotArcherMoves} moves instead of ${plain.moves}, +${n.chariotArcherVolleyPercent}% when shooting melee units; entering Forest or Hills takes its whole turn`;
    case 'India': return `+${n.warElephantStrength} strength, ${n.warElephantMoves} moves instead of ${plain.moves}, no penalty charging a city`;
    case 'Switzerland': return `+${n.reislauferMountedPercent}% against mounted units, on top of the usual bonus`;
    case 'Germany': return `+${n.panzerMoves - plain.moves} move`;
    case 'Sparta': return `+${HOPLITE_PHALANX_STRENGTH} strength beside another Hoplite`;
    case 'Mongols': return `${own.ranged} ranged · range ${own.range}: shoots or charges each turn`;
    case 'Byzantium': return `+${own.strength - plain.strength} strength, +${own.cost - plain.cost} Production`;
    case 'Rome': return 'A city it founds starts at population 2';
    case 'Russia': return `+${RULES.cossackHomelandPercent}% combat strength in or next to own territory`;
    case 'Inca': return `Ignores Hills & Forest movement penalties; +${n.warakaqHillsBonusPercent}% ranged strength when attacking from Hills`;
  }
}
export function buildingStatsFor(faction: Faction, kind: BuildingKind) {
  return { ...BUILDING_STATS[kind], ...factionBuildingStats[faction][kind], yields: { ...factionBuildingStats[faction][kind].yields } };
}
export function buildingCardStats(faction: Faction, kind: BuildingKind) {
  const stats = buildingStatsFor(faction, kind);
  if (nileWonder(faction, kind)) stats.yields.production = 0;
  return stats;
}
/** Match the core's own-stat-line rule, not later technology bonuses or family totals. */
export const isProductionBuilding = (kind: BuildingKind): boolean => (BUILDING_STATS[kind].yields.production ?? 0) > 0;
/** The standard building as `faction` would build it with only its faction-wide rules (the German discount on a new family): what a faction piece is compared against. */
export function standardBuildingStatsFor(faction: Faction, kind: BuildingKind) {
  return { ...BUILDING_STATS[kind], ...standardBuildingStats[faction][kind], yields: { ...standardBuildingStats[faction][kind].yields } };
}

/** The held VP of a completed world wonder (core `scoring::GREAT_WORK_VP`). */
export const GREAT_WORK_VP = 1;
/** A built world wonder's tile card: who scores it and what its city gets. */
export function wonderTileText(building: BuildingKind, faction?: Faction, missions = false): string {
  if (missions) return `Its city gets ${wonderGives(building, faction)}. The tile itself gives nothing.`;
  const gives = Object.entries(faction ? buildingCardStats(faction, building).yields : BUILDING_STATS[building].yields).filter(([, n]) => n).map(([k, n]) => `+${n} ${k[0].toUpperCase()}${k.slice(1)}`);
  return `Its builder scores +${GREAT_WORK_VP} VP while holding it${gives.length ? `, and its city gets ${gives.join(', ')}` : ''}. The tile itself gives nothing.`;
}
/** The nine world wonders, one per era in era order (core `data::GREAT_WORKS`). */
export const GREAT_WORKS = ['MaribDam', 'GreatLibrary', 'GrandCanal', 'VenetianArsenal', 'SuezCanal', 'HighlandParkFordPlant', 'BletchleyPark', 'KennedySpaceCenter', 'Fab18'] as const;
/** Names that read without "the" ("Bletchley Park", not "the Bletchley Park"). */
const NO_ARTICLE = new Set(['Walls', 'Bletchley Park', 'Kennedy Space Center', 'Fab 18']);
/** "the Marib Dam", but "Bletchley Park": a building or wonder name inside a sentence. */
export const theName = (name: string): string => (NO_ARTICLE.has(name) ? name : `the ${name}`);
export const isGreatWork = (building: BuildingKind) => (GREAT_WORKS as readonly BuildingKind[]).includes(building);
export function greatWorkRequirement(building: BuildingKind): [BuildingKind, number] | null {
  switch (building) {
    case 'GreatLibrary': return ['Library', 1];
    case 'SuezCanal': return ['Bank', 2];
    case 'HighlandParkFordPlant': return ['Factory', 1];
    default: return null;
  }
}
export const greatWorkRules = (faction?: Faction) => {
  const buildYield = faction ? costYield(faction) : 'Production';
  const refund = faction === 'Inca' ? `you lose the ${buildYield} you put in` : `half the ${buildYield} you put in becomes Gold`;
  return `If another empire finishes your wonder first, ${refund}. Capturing a rival's wonder removes its VP; you get none.`;
};

// City spacing and faction range, matching core/data.rs.
/** India may settle at distance 3; other factions require distance 4. */
export const minCityGap = (faction: Faction): number => RULES.cityGaps[faction];
/** Population is territory: a city works every tile it owns within this many hexes. */
export const WORK_RADIUS = RULES.territory.workRadius;
/** Bought tiles: 40 Gold plus 20 per tile the city gained since founding (grown or bought), times a ring surcharge. */
export const TILE_GOLD_BASE = RULES.territory.tileGoldBase;
export const TILE_GOLD_PER_TILE = RULES.territory.tileGoldPerTile;
export const TILE_RING_STEP_PERCENT = RULES.territory.tileRingStepPercent;
/** Core `tile_ring_percent`: 100% at ring 1 (distance from the city), plus the step per ring beyond. */
export const tileRingPercent = (ring: number) => 100 + TILE_RING_STEP_PERCENT * Math.max(0, ring - 1);
export const INDIA_CAPITAL_RADIUS = RULES.indiaCapitalRadius;
export const INDIA_NETWORK_RADIUS = RULES.indiaNetworkRadius;
export const INDIA_NETWORK_PERCENT_PER_CITY = RULES.indiaNetworkPercentPerCity;
export const INDIA_YIELD_PERCENT_PER_HEX = RULES.indiaYieldPercentPerHex;
/** Every empire's starting treasury (core `data::START_GOLD`). */
export const START_GOLD = RULES.startGold;
/** City upkeep: an empire's first this many cities are free (core `data::CITY_UPKEEP_FREE`). */
export const CITY_UPKEEP_FREE: number = RULES.cityUpkeepFree;
/** City upkeep: maximum Gold per city (core `data::CITY_UPKEEP_RATE_CAP`). */
export const CITY_UPKEEP_RATE_CAP: number = RULES.cityUpkeepRateCap;

const WALL_LEVEL_NUMERALS = ['', 'I', 'II', 'III', 'IV', 'V', 'VI', 'VII', 'VIII', 'IX'];
/** Maximum stackable `UpgradeWalls` fortifications (core `data::MAX_WALL_UPGRADES`). */
export const MAX_WALL_UPGRADES = 5;
/** Bonus HP percent per `UpgradeWalls` stack (core `data::WALL_UPGRADE_BONUS_PERCENT`). */
export const WALL_UPGRADE_BONUS_PERCENT = 10;
/** The city's Walls level, or 0 if it has none. Walls are public, in sight or through fog. */
export function wallTierOf(c: { walls: boolean; walls_level?: number }): number {
  return c.walls ? (c.walls_level ?? 1) : 0;
}

/** A Walls level as a Roman numeral ("III"). */
export const wallLevelLabel = (level: number): string => WALL_LEVEL_NUMERALS[level] ?? String(level);
/** Production for Upgrade Walls when the city already has `upgrades` stacks (core `data::upgrade_walls_cost`): 240, 320, 400, 480, 560; a repair at the cap costs 560. */
export const upgradeWallsCost = (upgrades: number): number => 80 * (Math.min(upgrades, MAX_WALL_UPGRADES - 1) + 3);
/** The build list name of Upgrade Walls for a city with `upgrades` stacks (0..MAX_WALL_UPGRADES). */
export const wallsUpgradeName = (upgrades = 0, walls = 'Walls', repair = false): string =>
  repair ? `Repair ${walls}` : upgrades >= MAX_WALL_UPGRADES ? `Upgrade ${walls} (max +${MAX_WALL_UPGRADES * WALL_UPGRADE_BONUS_PERCENT}%)` : `Upgrade ${walls} (+${(upgrades + 1) * WALL_UPGRADE_BONUS_PERCENT}%)`;
/**
 * Upgrade Walls repairs instead of adding a stack: the bar is damaged and the city is already at
 * `MAX_WALL_UPGRADES` (+50%). Core `rules::cities::complete_item`.
 */
export const wallsRepairing = (city: { walls_level?: number; walls_upgrades?: number; walls_hp?: number; walls_max_hp?: number }, _era?: number): boolean => {
  const level = city.walls_level ?? 0;
  return level > 0 && (city.walls_hp ?? 0) < (city.walls_max_hp ?? 0) && (city.walls_upgrades ?? 0) >= MAX_WALL_UPGRADES;
};
