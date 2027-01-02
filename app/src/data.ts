import { rulesVersion } from '../rules-version.mjs';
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
  TechId,
  Terrain,
  UnitClass,
  UnitKind,
  Yields,
} from './types';
import { buildingIndustryCosts, industryBuildingRecipe } from './industry';
// The attribute lets Node's ESM loader (Playwright specs import data.ts) load it, as Vite does.
import { SMALL_COST, costText } from './stockpile';
import coreRules from './rules.generated.json' with { type: 'json' };

/** Offline presentation data exported and checked by crates/ai/tests/ui_rules.rs. */
export const RULES = { ...coreRules, saveVersion: rulesVersion };

/** The turn the game ends on: the configured limit, else the default (core `data::DEFAULT_TURN_LIMIT`, rules 62). */
export const effectiveTurnLimit = (limit: number | null | undefined): number => limit ?? RULES.defaultTurnLimit;

/** The turn limit joins the turn label only in the last turns of a game; before that it lives in the tooltip
 *  (user, 2026-11-15). */
const FINAL_TURNS = 25;
export function showsTurnLimit(turn: number, lastTurn: number): boolean {
  return turn <= lastTurn && lastTurn - turn <= FINAL_TURNS;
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
/** The display year of a turn, "1130 AD" (core `calendar::calendar_label`, exported with the rules; display only, never a rule). */
export const calendarLabel = (turn: number): string => CALENDAR_LABELS[Math.min(Math.max(0, Math.floor(turn)), CALENDAR_LABELS.length - 1)];
/** The one plain line that explains the year wherever it is shown. */
export const CALENDAR_NOTE = 'The year follows the turn number and changes nothing in the game.';
export const CAPTURE_RESISTANCE_TURNS: number = RULES.captureResistanceTurns;
export const ignoresWounds = (faction: Faction | undefined, kind: UnitKind): boolean =>
  !!faction && (RULES.woundImmunity[faction] as readonly string[]).includes(kind);

/** Every unit kind in core `UnitKind::ALL` order (exported with the rules). */
export const UNIT_KINDS: UnitKind[] = RULES.unitOrder as UnitKind[];
/** The class rule on a melee unit from the Electronic Age or later (core `combat::triangle_applies`: melee loses +40% vs mounted/armour). */
export const NO_CLASS_BONUS = 'No class bonus against mounted units.';
/** The class bonus (core `combat::CLASS_BONUS_PERCENT`): the percent of its base strength a unit gains against the class it beats. */
export const CLASS_BONUS_PERCENT: number = RULES.classBonusPercent;
/** Core `combat::MOUNTED_CITY_PENALTY_PERCENT`: the percent of its base strength a pre-Electronic Age mounted unit loses charging a city. */
export const MOUNTED_CITY_PENALTY_PERCENT: number = RULES.mountedCityPenaltyPercent;
/** Core `combat::ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT`: the percent of its base strength an armour unit loses attacking a city, Hills, or Forest. */
export const ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT: number = RULES.armourCloseTerrainPenaltyPercent;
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
  'ChipFab',
];
const ALL_TECHS = RULES.techOrder as TechId[];
/** Standard's technologies in research order: five or six per era, nine eras (core `eras::TECHS`, exported with the rules). */
export const TECHS: TechId[] = ALL_TECHS.filter((t) => !(RULES.techsLeftOut as string[]).includes(t));
/** This game's technologies in research order: Industry (Beta) has a tree of its own. */
export const treeTechs = (industry: boolean): TechId[] =>
  industry ? ALL_TECHS.filter((t) => !(RULES.industry.techsLeftOut as string[]).includes(t)) : TECHS;
export const FACTIONS: Faction[] = ["Switzerland", "India", "Byzantium", "Germany", "Celts", "Mongols", "Sparta", "Athens", "Aztecs", "Egypt", "Rome", "Russia", "Inca", "Mali"];
/** The people a new lobby selects for you (`crates/client/src/lobby.rs::DEFAULT_PEOPLE`). `FACTIONS` keeps its order: the seeded Random draws and saved data depend on it. */
export const DEFAULT_PEOPLE: Faction = 'Athens';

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
/** Core `data::KESHIG_KIND`: the unit the Mongol Keshig is (the Medieval mounted slot, the Knight's). */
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
  return `A unit with Siege does full damage to Walls up to level I, II or III. Mathematics gives level I, Machinery level II and Metallurgy level III. It is equipped in your own territory and costs ${SMALL_COST} ${mat}. The unit keeps it until you remove it, which gives the ${SMALL_COST} ${mat} back. Industrial and later units have it built in. Their Siege reaches level IV in the Industrial era and one more level in each later era.`;
};
/** Core `data::siege_gold`: Gold for Siege on a unit of this kind, the base price scaled by the unit's era. */
export const siegeGold = (kind: UnitKind): number => eraScaled(RULES.siege.baseGold, unitEraTier(kind));
/** Core `data::SIEGE_USES_IRON`: Siege costs Iron (Steel in Industry). */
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
const mountedNote = (era: string) => `Riders of the ${eraWords(era)}: +${CLASS_BONUS_PERCENT}% strength charging ranged units, −${MOUNTED_CITY_PENALTY_PERCENT}% charging a city. Harrying: charges overtake fleeing enemies.`;
/** What a whole class does. A build row names the class instead and leaves this to its details (`rowSummary`). */
const MELEE_SUMMARY = 'Holds ground and takes cities; beats mounted units';
const RANGED_SUMMARY = "Strikes from 2 tiles away, and the target can't hit back";
const FAST_RIDERS_SUMMARY = 'Fast riders; beats ranged units';
const ARMOURED_RIDERS_SUMMARY = 'Armoured riders; beats ranged units';
const CLASS_SUMMARIES: readonly string[] = [MELEE_SUMMARY, RANGED_SUMMARY, FAST_RIDERS_SUMMARY, ARMOURED_RIDERS_SUMMARY];
const UNIT_COPY: Record<UnitKind, { summary: string; blurb: string }> = {
  Scout: { summary: 'Explores quickly and finds ruins and rivals', blurb: 'Fast explorer. Finds ruins and rivals.' },
  Settler: { summary: 'Founds a city. Costs 1 population.', blurb: 'Founds a new city. A city needs 2 population to train one, and loses 1 population when it does.' },
  Spearman: { summary: MELEE_SUMMARY, blurb: `The spear line of the Ancient era. ${MELEE_NOTE}` },
  Phalangite: { summary: MELEE_SUMMARY, blurb: `The pike phalanx of the Classical era. ${MELEE_NOTE}` },
  Pikeman: { summary: MELEE_SUMMARY, blurb: `The pike line of the Medieval era. ${MELEE_NOTE}` },
  Musketman: { summary: MELEE_SUMMARY, blurb: `The musket line of the Renaissance. ${MELEE_NOTE}` },
  Rifleman: { summary: MELEE_SUMMARY, blurb: `The rifle line of the Industrial era. ${MELEE_NOTE}` },
  TrenchInfantry: { summary: MELEE_SUMMARY, blurb: `The trench line of the Machine Age. ${MELEE_NOTE}` },
  Infantry: { summary: 'Electronic Age infantry; takes cities', blurb: 'Stronger than Trench Infantry.' },
  MechanisedInfantry: { summary: `Infantry with ${RULES.mechanisedInfantryMoves} moves, keeping pace with armour; takes cities`, blurb: 'Modern infantry in armoured carriers.' },
  HunterKiller: { summary: 'Armed autonomous ground robot; takes cities', blurb: 'A four-legged armed autonomous robot.' },
  Archer: { summary: RANGED_SUMMARY, blurb: "Strikes from 2 tiles away, and the target can't hit back." },
  CompositeArcher: { summary: RANGED_SUMMARY, blurb: "Classical composite bow. Strikes from 2 tiles away, and the target can't hit back." },
  Crossbowman: { summary: RANGED_SUMMARY, blurb: "Medieval crossbow line. Strikes from 2 tiles away, and the target can't hit back." },
  Arquebusier: { summary: RANGED_SUMMARY, blurb: "Renaissance gunpowder line. Strikes from 2 tiles away, and the target can't hit back." },
  FieldCannon: { summary: RANGED_SUMMARY, blurb: "Industrial gun line. Strikes from 2 tiles away, and the target can't hit back." },
  Howitzer: { summary: 'Indirect fire and built-in Siege', blurb: 'Machine Age gun line. Fires over terrain from 2 tiles away. Its built-in Siege does full damage to Walls up to level V.' },
  Artillery: { summary: `Indirect fire from ${RULES.artilleryRange} tiles away; built-in Siege`, blurb: `Fires over terrain from ${RULES.artilleryRange} tiles away. Built-in Siege deals full damage to Walls up to level VI.` },
  RocketArtillery: { summary: `Indirect fire from ${RULES.rocketArtilleryRange} tiles away; built-in Siege`, blurb: `Modern rocket launchers. Fire over terrain from ${RULES.rocketArtilleryRange} tiles away. Their built-in Siege does full damage to Walls up to level VII.` },
  CombatDrone: { summary: 'Quick indirect fire and built-in Siege', blurb: 'Future strike drones. Quick, and fire over terrain at visible targets. Their built-in Siege does full damage to Walls up to level VIII.' },
  Horseman: { summary: FAST_RIDERS_SUMMARY, blurb: mountedNote('Ancient') },
  Cataphract: { summary: ARMOURED_RIDERS_SUMMARY, blurb: mountedNote('Classical') },
  Knight: { summary: ARMOURED_RIDERS_SUMMARY, blurb: mountedNote('Medieval') },
  Cuirassier: { summary: ARMOURED_RIDERS_SUMMARY, blurb: mountedNote('Renaissance') },
  Cavalry: { summary: FAST_RIDERS_SUMMARY, blurb: mountedNote('Industrial') },
  EarlyTank: { summary: `Slow first armour, ${EARLY_TANK_MOVES} moves; beats ranged units`, blurb: `The first armour, of the Machine Age. +${CLASS_BONUS_PERCENT}% strength charging ranged units; −${ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% attacking cities, Hills or Forest.` },
  Tank: { summary: `Heavy armour with ${TANK_MOVES} moves; beats ranged units`, blurb: `Armour of the Electronic Age. +${CLASS_BONUS_PERCENT}% strength charging ranged units; −${ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% attacking cities, Hills or Forest.` },
  MainBattleTank: { summary: `Modern armour with ${TANK_MOVES} moves; beats ranged units`, blurb: `Armour of the Modern era, stronger than the Tank. +${CLASS_BONUS_PERCENT}% strength charging ranged units; −${ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% attacking cities, Hills or Forest.` },
  AutonomousArmour: { summary: `Unmanned armour with ${AUTONOMOUS_ARMOUR_MOVES} moves; beats ranged units`, blurb: `Armour of the Future era, stronger than the Main Battle Tank. +${CLASS_BONUS_PERCENT}% strength charging ranged units; −${ARMOUR_CLOSE_TERRAIN_PENALTY_PERCENT}% attacking cities, Hills or Forest.` },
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
  ImperialDiwan: { cost: 300, yields: {}, cityStrength: 0, requires: 'Currency', summary: 'Only during a mission, once every city has a Revenue Office', blurb: 'India only: build it during the mission that asks for it, once every city you own has a Revenue Office.' },
  Library: { cost: 80, yields: { science: 3 }, cityStrength: 0, requires: 'Writing', summary: '+3 Science', blurb: '+3 Science' },
  Walls: { cost: 100, yields: {}, cityStrength: 10, requires: 'Masonry', warBuilding: true, summary: '+10 city strength and a Walls bar of 100 that takes hits first. Fires at enemies', blurb: '+10 city strength. Hits land on the Walls first; the city fires at enemies within 2 tiles.' },
  FertilizerWorks: { cost: 220, yields: {}, cityStrength: 0, requires: 'Industrialization', summary: 'Each working Farm here adds 2 extra Food per turn.', blurb: 'Requires a Mill and a working Farm. All worked, unpillaged Farms benefit, including Wheat Farms. There is no limit.' },
  HaberBoschPlant: { cost: 360, yields: {}, cityStrength: 0, requires: 'MassMobilisation', summary: industryBuildingRecipe('HaberBoschPlant')!, blurb: 'Once you start it, the Factory makes no Steel and sends no Production by road.' },
  ChipFab: { cost: 400, yields: {}, cityStrength: 0, requires: 'Semiconductors', minPopulation: 8, summary: industryBuildingRecipe('ChipFab')!, blurb: 'For jets, stealth aircraft, rocket artillery and drones.' },
  MunitionsWorks: { cost: 200, yields: {}, cityStrength: 0, requires: 'Gunpowder', minPopulation: 4, summary: industryBuildingRecipe('MunitionsWorks')!, blurb: 'For gunpowder infantry, artillery and bombers.' },
  Supermarket: { cost: 360, yields: { food: 4 }, cityStrength: 0, requires: 'GreenRevolution', predecessor: 'Mill', summary: '+4 Food; upgrades your Mill', blurb: '+4 Food, on top of the Granary and Mill' },
  WallsOfConstantinople: { cost: 600, yields: {}, cityStrength: 0, requires: 'Engineering', summary: 'First capital only, during a mission: Walls that grow and mend', blurb: `Byzantium, first capital only, during the mission that asks for them: bigger Walls, growing each era, mending after ${RULES.constantinopleWallsQuietTurns} turns unattacked. Lost with the city.` },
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
  MaribDam: { cost: 360, yields: { food: 1 }, cityStrength: 0, requires: 'Masonry', summary: 'World wonder: +1 Food', blurb: 'Built for a mission. Its city gains +1 Food.' },
  GreatLibrary: { cost: 400, yields: { science: 1 }, cityStrength: 0, requires: 'Philosophy', summary: 'World wonder: +1 Science', blurb: 'Built for a mission. Its city gains +1 Science.' },
  GrandCanal: { cost: 400, yields: { gold: 2 }, cityStrength: 0, requires: 'Guilds', summary: 'World wonder: +2 Gold', blurb: 'Built for a mission. Its city gains +2 Gold.' },
  VenetianArsenal: { cost: 600, yields: { production: 2 }, cityStrength: 0, requires: 'MilitaryEngineering', summary: 'World wonder: +2 Production', blurb: 'Built for a mission. Its city gains +2 Production.' },
  SuezCanal: { cost: 600, yields: { gold: 2 }, cityStrength: 0, requires: 'SteamPower', summary: 'World wonder: +2 Gold', blurb: 'Built for a mission. Its city gains +2 Gold.' },
  HighlandParkFordPlant: { cost: 720, yields: { production: 3 }, cityStrength: 0, requires: 'AssemblyLine', summary: 'World wonder: +3 Production', blurb: 'Built for a mission. Its city gains +3 Production.' },
  BletchleyPark: { cost: 780, yields: { science: 3 }, cityStrength: 0, requires: 'Electronics', summary: 'World wonder: +3 Science', blurb: 'Built for a mission. Its city gains +3 Science.' },
  KennedySpaceCenter: { cost: 840, yields: { science: 3 }, cityStrength: 0, requires: 'GuidedMissiles', summary: 'World wonder: +3 Science', blurb: 'Built for a mission. Its city gains +3 Science.' },
  Fab18: { cost: 900, yields: { production: 4 }, cityStrength: 0, requires: 'Robotics', summary: 'World wonder: +4 Production', blurb: 'Built for a mission. Its city gains +4 Production.' },
  YamRelayStation: { cost: 600, yields: {}, cityStrength: 0, requires: null, summary: 'Links cities by road. Only during a mission', blurb: 'Each Mongol empire gets one, built during the mission that asks for it. It lays roads to every city on the map.' },
  Roadworks: { cost: 140, yields: { gold: 1 }, cityStrength: 0, requires: 'Engineering', summary: '+1 Gold; links cities within 8 tiles (12 with Railways)', blurb: '+1 Gold. Roads link cities within 8 tiles (12 with Railways) for trade, cheaper technologies and shared Food, starting at +10%.' },
};

const TECH_TABLE = RULES.techs as unknown as Record<TechId, { name: string; era: number; cost: number }>;

/** The era (0-based) each technology belongs to. */
export const TECH_ERA: Record<TechId, number> = Object.fromEntries(ALL_TECHS.map((t) => [t, TECH_TABLE[t].era])) as Record<TechId, number>;

/** A unit that starts its turn on a road gets this many extra moves; with Railways, the second (core `ROAD_MOVES`, `RAILWAY_MOVES`). */
export const ROAD_MOVES = 1;
export const RAILWAY_MOVES = RULES.railwayMoves;
/** Extra moves for an embarked unit starting its turn on Coast (core `COAST_MOVES`). */
export const COAST_MOVES = 1;

/** Tech diffusion: each empire that knows a technology and is joined to you by an open trade road takes this much off its cost, up to the cap (core `TECH_DIFFUSION_*`). */
export const TECH_DIFFUSION_PER_EMPIRE = RULES.techDiffusionPerEmpire;
export const TECH_DIFFUSION_MAX = RULES.techDiffusionMax;
/** Once you know Education, a technology with any such discount costs this much less again (core `EDUCATION_DIFFUSION_PERCENT`). */
export const TECH_DIFFUSION_EDUCATION = RULES.educationDiffusionPercent;

/** Production each research of Recursive AI adds, in percent (core `recursive_ai::PERCENT`). */
export const RECURSIVE_AI_PERCENT = RULES.recursiveAiPercent;

/** The Spartan Hoplite's phalanx: strength beside another Hoplite (core `data::HOPLITE_PHALANX_STRENGTH`). */
export const HOPLITE_PHALANX_STRENGTH: number = RULES.hoplitePhalanxStrength;

/** Era names in order. */
export const ERA_NAMES = RULES.eraNames as readonly string[];
/** An era in a sentence: "the Industrial era", but "the Machine Age" for an era whose name is already an Age. */
export function eraWords(name: string, word: 'era' | 'Era' = 'era'): string { return /\bAge$/.test(name) ? name : `${name} ${word}`; }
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

/** The era rule in plain words, one wording on every surface. */

export interface FactionInfo {
  name: string;
  motto: string;
  /** Complete mechanics text for existing faction tooltips. */
  rule: string;
  ability: string;
  unique: string;
  weakness: string;
  crest: string;
  glyph: string;
}

const factionInfo = (id: string, name: string, motto: string, ability: string, unique: string, weakness: string): FactionInfo => ({
  name, motto, ability, unique, weakness,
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
/** What sets the Keshig apart from a Knight besides its numbers (core: one order a turn, `data::attacks_in_melee`): the comparison prints the choice; the build card and hovercard state the limit of a shot. */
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
  Germany: { name: 'Ruhr Foundry', replaces: 'Forge', cost: 180, effect: '+6 Production', requires: 'Iron Working', rules: [], other: ['Upgrades a Workshop in a city of 3 or more. Costs 40 Iron and 20 Coal.'] },
  Celts: null,
  // The Keshig's numbers are the Knight's plus the bow, read from the stats so a retuned bow follows (a getter: `unitStatsFor` needs constants declared further down).
  get Mongols(): UniquePiece {
    const s = unitStatsFor('Mongols', KESHIG_KIND);
    return { name: 'Keshig', replaces: UNIT_NAME[KESHIG_KIND], cost: effectiveUnitCost('Mongols', KESHIG_KIND), effect: `${s.strength} strength, ${s.ranged} ranged · range ${s.range}, ${s.moves} moves`, rules: [] };
  },
  Sparta: { name: 'Spartan Hoplite', replaces: 'Spearman', cost: 80, effect: '20 strength, 2 moves', rules: [], other: ['Military units trained at the Agoge start one level higher.'] },
  Athens: { name: 'Lyceum', replaces: 'Library', cost: 70, effect: '+5 Science', requires: 'Writing', rules: [] },
  Egypt: { name: 'Royal Granary', replaces: 'Granary', cost: 50, effect: '+3 Food total', rules: [] },
  Rome: { name: 'Castrum', replaces: 'Walls', cost: 100, effect: '+10 city strength', requires: 'Masonry', rules: ['Upgrading a melee unit here restores 50 health.'] },
  Russia: { name: 'Zemstvo', replaces: 'Mill', cost: 200, effect: '+4 Food, +1 Production', requires: 'Feudalism', rules: [] },
  Inca: { name: 'Tambos', replaces: 'Roadworks', cost: RULES.tambosCost, effect: '+1 Food', requires: 'Engineering', rules: [`Roads link cities within ${RULES.tambosRange} tiles (${RULES.railwaysTambosRange} with Railways) for trade, cheaper technologies and shared Food. Friendly units resting here heal ${RULES.tambosHealBonus} more health.`] },
  Mali: { name: 'Sankore Madrasa', replaces: 'University', cost: 240, effect: '+4 Science', requires: 'Education', rules: [`Adds ${RULES.sankoreSciencePerDeposit} Science per working strategic deposit on the city’s land, up to ${RULES.sankoreDepositScienceCap}.`] },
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
/** Germany's piece with Industry, where a Forge costs less and needs fewer people than the piece's own line says. The build card shows the price. */
const foundryInIndustry = (effect = ''): string =>
  `${UNIQUE_PIECE.Germany.name} replaces ${UNIQUE_PIECE.Germany.replaces}${effect}. ${requiresSentence(UNIQUE_PIECE.Germany)[0]} Upgrades a Workshop in a city of ${buildingMinPopulation('Forge', true)} or more. Costs ${costText(buildingIndustryCosts('Forge'))!.replace(' · ', ' and ')}.`;
/** The unique piece's line without its numbers: what it replaces, its price (in Food for Egypt), the technology it needs and its rules. For a surface whose faction lines already say the numbers. */
export const uniquePieceBare = (faction: Faction, industry = false): string => {
  if (industry && faction === 'Germany') return foundryInIndustry();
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
/** Its price, the fall of Constantinople (core `buy_city::collapse`). */
export const BYZANTIUM_COLLAPSE = 'Lose your capital and your empire falls. Armies keep the cities they hold; the rest become barbarian camps that raid the conqueror.';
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
export const BYZANTIUM_COLLAPSE_DETAIL = 'If a rival captures your capital and you don’t hold it again when that turn’s fighting ends, you are out of the game. Each army keeps the Byzantine cities it holds. Every other Byzantine city becomes a barbarian camp that raids the captor. The bigger the city, the more raiders its camp can hire.';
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
    'b:Roadworks': `Units resting here heal ${RULES.tambosHealBonus} more health.`,
  },
  Mali: {
    'u:Knight': 'Malian heavy cavalry. Destroying an enemy unit grants Mali the strategic and manufactured materials that unit cost.',
    'b:University': `Timbuktu mosque and centre of teaching. Adds +${RULES.sankoreSciencePerDeposit} Science per working strategic deposit on the city’s land, up to +${RULES.sankoreDepositScienceCap}.`,
  },
};
/** The build card's own line for a faction piece: the effect first, short enough to read whole in
 * the production list (the tooltip keeps the full text). */
const CARD_TEXT: Partial<Record<Faction, Partial<Record<string, string>>>> = {
  Mongols: {
    [`u:${KESHIG_KIND}`]: `Shoots at range ${RULES.keshig.range} without return fire. A shot cannot take a city.`,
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
  Mongols: { [`u:${KESHIG_KIND}`]: `Charges or shoots at range ${RULES.keshig.range}. A shot cannot take a city` },
  Athens: { 'b:Library': '+5 Science', 'b:Market': '+1 Gold' },
  Egypt: { 'b:Granary': '+3 Food', 'u:Archer': `${RULES.specialUnitNumbers.chariotArcherMoves} moves, +${RULES.specialUnitNumbers.chariotArcherVolleyPercent}% shooting melee units; Forest or Hills take its whole turn` },
  Russia: { 'b:Mill': '+4 Food, +1 Production; upgrades your Granary', 'u:Cavalry': `+${RULES.cossackHomelandPercent}% combat strength in or next to own territory` },
  Inca: {
    'u:Archer': `Hills & Forest cost 1 move; +${RULES.specialUnitNumbers.warakaqHillsBonusPercent}% ranged strength from Hills`,
    'b:Roadworks': `+1 Food; links cities within ${RULES.tambosRange} tiles (${RULES.railwaysTambosRange} with Railways)`,
  },
  Mali: {
    'u:Knight': 'Destroying an enemy unit takes the materials that unit cost',
    'b:University': `+4 Science; adds ${RULES.sankoreSciencePerDeposit} Science per working strategic deposit here (up to ${RULES.sankoreDepositScienceCap})`,
  },
};

/** Core `goals::spec`, exported with the rules: every number a great deed counts toward comes from here. */
const deedTarget = (faction: Faction): number => RULES.factionGoals[faction].target;

/** A people's own great deed (core `goals.rs`): a mission of its tree asks for it, and it scores nothing by itself. */
export interface GreatDeed {
  name: string;
  /** What to do, as one sentence without its full stop. */
  rule: () => string;
  /** The icon of the thing the deed counts. */
  icon: string;
  /** A deed done by a one-time empire action (`Order::Action`): the action's button label. */
  action?: string;
  /** A deed done by a one-time unit action, offered on the eligible unit itself: the action's button label. */
  unitAction?: string;
}

export const GREAT_DEED = {
  Egypt: { name: 'The Royal Tomb', icon: 'goal-royal-tomb', action: 'Build the Royal Tomb', rule: () => `Build the Royal Tomb: ${RULES.tombTurns} turns in which no city builds or grows` },
  Switzerland: { name: 'The Reserve', icon: 'yield-gold', rule: () => `Keep ${fmtInt(deedTarget('Switzerland'))} Gold in your treasury` },
  India: { name: 'The Imperial Diwan', icon: 'building-imperialdiwan', rule: () => 'Build a Revenue Office in each of your cities, then the Imperial Diwan' },
  Byzantium: { name: 'The Walls of Constantinople', icon: 'building-wallsofconstantinople', rule: () => 'Build the Walls of Constantinople in your first capital' },
  Germany: { name: 'Ruhr Foundries', icon: 'building-foundry', rule: () => `Have a Ruhr Foundry in every city you own (at least ${deedTarget('Germany')} cities)` },
  Celts: { name: 'Raise the Warbands', icon: 'ui-camp', action: 'Raise the Warbands', rule: () => 'Keep a warband camp in the territory of each of your cities' },
  Mongols: { name: 'The Yam Network', icon: 'building-yamrelaystation', rule: () => 'Build the Yam Relay Station on a tile you choose' },
  Sparta: { name: 'Honour the Veterans', icon: 'building-agoge', unitAction: 'Retire this veteran', rule: () => `Retire ${deedTarget('Sparta')} veterans of level ${RULES.spartaRetireLevel} or higher in a city with an Agoge` },
  Athens: { name: 'Share the Learning', icon: 'building-lyceum', action: 'Share the Learning', rule: () => `Share your learning once: every rival gains ${RULES.signalFreeTechs} free technologies of its choice` },
  Rome: { name: 'Colonia Victrix', icon: 'goal-colonia', rule: () => `Found a city with a level ${RULES.coloniaLevel} melee veteran within ${RULES.coloniaBorderReach} tiles of a rival's land` },
  Inca: { name: 'The Imperial Granaries', icon: 'yield-food', rule: () => `Make at least ${RULES.incaGranariesNetFood} surplus Food a turn across your cities` },
  Mali: { name: 'The Great Hajj', icon: 'yield-gold', rule: () => `For ${RULES.hajjTurns} turns running, all Gold your cities and deposits earn goes equally to met rivals (you still pay upkeep)` },
} satisfies Partial<Record<Faction, GreatDeed>>;
/** The faction's great deed; undefined for the Aztecs and Russia, whose trees ask for none. */
export const greatDeed = (faction: Faction): GreatDeed | undefined => (GREAT_DEED as Partial<Record<Faction, GreatDeed>>)[faction];

const fmtInt = (n: number) => n.toLocaleString('en-US');
export const FLOWER_WARS = 'Flower Wars: when Aztec melee units help kill an enemy military unit and survive, the nearest Aztec city gains +1 population (no barbarians or Scouts).';
export const AZTEC_NO_HORSES = RULES.aztecNoHorses;
export const HORSE_MOUNTED = RULES.horseMounted as UnitKind[];
/** Core `data::is_horse_mounted`: pre-Modern horse-mounted units (Horseman through Cavalry; not armour). */
export const isHorseMounted = (kind: UnitKind): boolean => HORSE_MOUNTED.includes(kind);
export const ARMOUR = RULES.armour as UnitKind[];
/** Core `data::is_armour`: mechanised armour (Early Tank through Autonomous Armour). */
export const isArmour = (kind: UnitKind): boolean => ARMOUR.includes(kind);
export const FACTION_INFO: Record<Faction, FactionInfo> = {
  Egypt: factionInfo('egypt', 'Egypt', 'The river builds everything.', `Egyptian cities get +${RULES.egyptNileFoodPercent - 100}% Food. Food beyond what their people eat builds whatever the city is working on, units and Settlers included${RULES.egyptNileBuildPercent === 100 ? '' : `: ${RULES.egyptNileBuildPercent} progress for every 100 Food`}.`, uniquePieceText(UNIQUE_PIECE.Egypt, 'Egypt'), "Egypt has no Production. A city that is building doesn't grow: switch it to Grow to grow it."),
  Aztecs: factionInfo('aztecs', 'Aztecs', 'War feeds the city. Torches carry the New Fire.', FLOWER_WARS, '', AZTEC_NO_HORSES + '.'),
  Switzerland: factionInfo("switzerland", "Switzerland", "Guard the passes. Keep the accounts.", `${swissTollRule()} ${swissInterestRule()} ${SWISS_CHEAP_BUYS} ${SWISS_PASSES}`, uniquePieceText(UNIQUE_PIECE.Switzerland), `Military unit upkeep is triple: 3 Gold a turn instead of 1. ${SWISS_CAPTURE_RULE}`),
  India: factionInfo("india", "India", "Akbar's regional courts bind a populous empire.", `Cities can be founded 3 tiles apart. +1 Food in every city. Each other Indian city within ${RULES.indiaNetworkRadius} tiles adds ${RULES.indiaNetworkPercentPerCity}% to Food and Production. A Revenue Office halves the corruption rate in its city.`, uniquePieceText(UNIQUE_PIECE.India), `Corruption cuts all four city yields by ${RULES.indiaYieldPercentPerHex}% per tile beyond ${RULES.indiaCapitalRadius} from the capital, up to 100%. Production never falls below 3.`),
  Byzantium: factionInfo("byzantium", "Byzantium", "Hold Constantinople.", BYZANTIUM_BUY_CITY, BYZANTIUM_LEGIONARY, BYZANTIUM_COLLAPSE),
  Germany: factionInfo("germany", "Germany", "Coal, steel, and skilled hands.", `Your strategic deposits give twice as much. Your Gold and Science projects pay more: ${RULES.germanyProjectGoldPercent}% and ${RULES.germanyProjectSciencePercent}% of a city’s Production. Other empires get ${RULES.projectGoldPercent}% and ${RULES.projectSciencePercent}%.`, uniquePieceText(UNIQUE_PIECE.Germany), 'Each Production building in a German city costs 1 Food.'),
  Celts: factionInfo("celts", "Celts", "Raid, burn and move on.", `A sack takes ${RULES.celtsSackGoldPerPopulation} Gold per population and raises a warband camp. Barbarians don't attack the Celts.`, '', `Celts burn the cities they capture, except original capitals. A city you founded comes home intact when you retake it. Each barbarian camp within ${RULES.celtsWarbandFeedRadius} tiles of your cities costs ${RULES.celtsWarbandFeedGold} Gold a turn.`),
  Mongols: factionInfo("mongols", "Mongols", "Across the steppe, news travels.", "Military units, Scouts too, get +1 move. Settlers keep 2 moves. Start with a Horseman instead of a Spearman. Horse-mounted units cost 33% less Production and Gold. Each city joined by road to another of your cities earns +1 Gold.", uniquePieceText(UNIQUE_PIECE.Mongols), "Mongol military units get no defence bonus from terrain, though fortifying still works. The Mongols never build or upgrade Walls, and a city they capture loses its Walls."),
  Sparta: factionInfo("sparta", "Sparta", "Train in the agoge. Hold the line.", `Spartan military units start at level 1, gain experience 50% faster, and alone can reach level 6, Spartan Veteran. Each level adds ${RULES.promotion.strengthPercent}% to a unit's strength. Hoplites gain +${HOPLITE_PHALANX_STRENGTH} strength next to another Hoplite. The melee line fights at full strength when wounded. Capturing a city fully heals Spartan melee units within 2 tiles.`, uniquePieceText(UNIQUE_PIECE.Sparta), `Settlers and non-military buildings cost 50% more Production, except Walls and its upgrades and the Agoge.`),
  Athens: factionInfo("athens", "Athens", "Debate in the agora. Study at the Lyceum.", "Every ruin also gives you 20 Science.", uniquePieceText(UNIQUE_PIECE.Athens), `Markets yield only +1 Gold instead of +3, at the normal ${RULES.buildingStats.Market.cost} Production cost. A rival that captures one of your cities gets one free technology you know and it lacks (once per city for each rival).`),
  Rome: factionInfo('rome', 'Rome', 'Serve the legion. Earn the land.', 'A full-health melee veteran (level 1 or higher) can found a city; the unit is consumed.', 'Legionary replaces the Phalangite: a city it founds starts at population 2. ' + uniquePieceText(UNIQUE_PIECE.Rome), 'Rome cannot train or buy Settlers.'),
  Russia: factionInfo('russia', 'Russia', 'Endless land. Endless levies.', 'Mass Conscription: land military units (melee, ranged, mounted; not Scouts or Aircraft) cost 50% Production and 50% Gold.', `Cossack replaces Cavalry: +${RULES.cossackHomelandPercent}% combat strength in or next to own territory. ` + uniquePieceText(UNIQUE_PIECE.Russia), `Every land military unit requires city population 2+, consumes 1 population on training or purchase, and fights at −${RULES.russiaConscriptPenaltyPercent}% combat strength.`),
  Inca: factionInfo('inca', 'Inca', 'Stone, roads, and full granaries — no coin.', `Mit'a moneyless economy: unit upgrades cost 0 Gold, and zero Gold upkeep for armies or Alliances. Start with a Warak'aq instead of a Spearman. All Inca units spend 1 move to enter Hills or Forest, plus any river crossing cost.`, `Warak'aq replaces the Archer: +${RULES.specialUnitNumbers.warakaqHillsBonusPercent}% ranged strength from Hills. ` + uniquePieceText(UNIQUE_PIECE.Inca), `The Inca use no Gold. Each military unit beyond the first two costs ${RULES.incaMitaArmyFoodUpkeep} Food per turn from their cities.`),
  Mali: factionInfo('mali', 'Mali', 'Gold of Bambuk, trade across the desert.', 'Working strategic deposits pay Gold instead of materials at first market price (4 Gold per Iron, 6 per Niter or Coal, 8 per Oil, 10 per Silicon, outside city Gold).', `Mandekalu Cavalry replaces the Knight: destroying an enemy unit takes the materials that unit cost. ` + uniquePieceText(UNIQUE_PIECE.Mali), 'Your strategic deposits give 0 Iron, Niter, Coal, Oil or Silicon (they still run out as they are dug). You must buy materials on the World Market or trade for them.'),

};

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
  QuartzMine: 'Adds tile yields and more Silicon a turn',
  Mine: 'Adds Production to a worked tile, and more Iron or Coal a turn',
  OilWell: 'Adds tile yields and more Oil a turn',
  Pasture: 'Adds Food to a worked tile; improves automatically later',
  Quarry: 'Adds Production to a worked tile',
  SaltpetreWorks: 'Adds tile yields and more Niter a turn',
};
/** A project's card text. Egypt's projects convert the build progress its surplus Food makes. */
function projectCopy(project: 'Gold' | 'Science' | 'Food' | 'Grow', faction?: Faction): { summary: string; blurb: string } {
  const ours = ' A project your city runs for a mission stops by itself.';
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
  Egypt: 'Egyptian', Rome: 'Roman', Russia: 'Russian', Inca: 'Inca', Mali: 'Malian',
};

/** Faction replacement names, generated from core (`data::building_name_for`, `unit_name_for`). */
const FACTION_NAMES = RULES.factionNames as Record<Faction, Partial<Record<BuildingKind | UnitKind, string>>>;
/** The unit names that "New rules for peoples" changes (core `data::unit_name_rules`). */
const TEST_NAMES = RULES.peoplesTestUnitNames as Partial<Record<Faction, Partial<Record<BuildingKind | UnitKind, string>>>>;

let peoplesRules = false;
/**
 * Whether the game on screen, or the setup whose people are shown, plays "New rules for peoples" (core
 * `RuleExperiments::peoples_test`). Names and special units follow it. Set by the store whenever the game on screen
 * changes, and by the faction sheet in the setup.
 */
export function showPeoplesRules(on: boolean) { peoplesRules = on; }

export function factionItemName(faction: Faction, kind: BuildingKind | UnitKind): string | undefined {
  const changed = peoplesRules ? TEST_NAMES[faction]?.[kind] : undefined;
  if (!changed) return FACTION_NAMES[faction]?.[kind];
  return changed === UNIT_NAME[kind as UnitKind] ? undefined : changed;
}

/** How many units one build or purchase gives `faction`, or the viewer: two Conscripts, else one (core `economy::units_made`). */
export const unitsMade = (view: { rule_experiments?: { peoples_test?: boolean }; players?: readonly { id: number; faction: Faction }[]; me?: number }, item: ProductionItem | null | undefined, faction = view.players?.find((p) => p.id === view.me)?.faction): number =>
  item?.kind === 'Unit' && item.unit === 'Musketman' && view.rule_experiments?.peoples_test && faction === 'Russia'
    ? RULES.conscriptsPerBuild : 1;
/** "2 Conscripts" for a unit that comes in pairs, else its name: what a finished build or purchase gave. */
export function builtItemName(item: ProductionItem, faction?: Faction): string {
  const name = itemName(item, faction);
  return isConscript(item, faction) ? `${RULES.conscriptsPerBuild} ${pluralUnit(name)}` : name;
}
/** Whether the item is Russia's Conscript, which comes in pairs. */
export const isConscript = (item: ProductionItem, faction?: Faction): boolean =>
  peoplesRules && faction === 'Russia' && item.kind === 'Unit' && item.unit === 'Musketman';
/** What the Conscript changes against the Musketman, on its cards, the faction sheet and in the Guide. */
export const CONSCRIPT_EDGE = 'one build or purchase gives two, for 2 population, and each costs its own materials';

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
export function isWorkshopLine(building: BuildingKind): boolean {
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
  if (item.kind === 'Building' && (item.building === 'FertilizerWorks' || item.building === 'HaberBoschPlant' || item.building === 'MunitionsWorks' || item.building === 'ChipFab')) return industry;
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
  Granary: 'Granary and Mill', Library: 'Library, University and Research Lab', Market: 'Market and Bank', Bank: 'Bank and Stock Exchange',
  University: 'University and Research Lab',
};
export const familyNames = (faction: Faction | undefined, family: string): string =>
  family === 'Workshop' ? `Workshop, ${itemName({ kind: 'Building', building: 'Forge' }, faction)} and Factory` : FAMILY_NAMES[family];
/** Player-facing wording of core's effect lines: "+1 Food for each Granary and Mill" (not "family"), the viewer's own building names. Core names the standard units; the Mongols upgrade Cataphracts to Keshigs, which lose their bows on the next upgrade. */
const factionEffectLabel = (faction: Faction, label: string): string => {
  const text = label
    .replace(/^\+1 (\w+) per (Granary|Workshop|Library|Market|Bank|University) family$/, (_, y: string, b: string) => `+1 ${y} for each ${familyNames(faction, b)}`)
    .replace(/^Every city claims its best available ring-2 tile$/, 'Each city claims its best tile 2 tiles out');
  return faction === 'Mongols'
    ? text.replace(/^Cataphracts can upgrade to Knights$/, 'Cataphracts can upgrade to Keshigs').replace(/^Knights can upgrade to (.+)$/, 'Keshigs can upgrade to $1 and lose the bow')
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
  Mongols: { item: { kind: 'Unit', unit: KESHIG_KIND }, name: 'Keshig' },
  Sparta: { item: { kind: 'Unit', unit: 'Spearman' }, name: 'Spartan Hoplite' },
  Athens: { item: { kind: 'Building', building: 'Library' }, name: 'Lyceum' },
  Egypt: { item: { kind: 'Building', building: 'Granary' }, name: 'Royal Granary' },
  Rome: { item: { kind: 'Building', building: 'Walls' }, name: 'Castrum' },
  Russia: { item: { kind: 'Building', building: 'Mill' }, name: 'Zemstvo' },
  Inca: { item: { kind: 'Building', building: 'Roadworks' }, name: 'Tambos' },
  Mali: { item: { kind: 'Building', building: 'University' }, name: 'Sankore Madrasa' },
};

/** What a production card says about an item: a faction piece's own short line, else the description. */
/** "+2 Gold": what a world wonder gives its city. */
const wonderGives = (building: BuildingKind, faction?: Faction): string => nileWonder(faction, building) ? '0 Production in Egypt'
  : Object.entries(faction ? buildingCardStats(faction, building).yields : BUILDING_STATS[building].yields).filter(([, n]) => n).map(([k, n]) => `+${n} ${k[0]!.toUpperCase()}${k.slice(1)}`).join(', ');
/** A world wonder is the work of a mission: what its city gains, and the building it needs. */
function wonderText(building: BuildingKind, faction?: Faction): { summary: string; blurb: string } {
  const gives = wonderGives(building, faction), needs = greatWorkRequirement(building);
  const name = needs && itemName({ kind: 'Building', building: needs[0] }, faction);
  const where = !needs ? '' : needs[1] > 1 ? ` Needs a ${name} in ${needs[1]} cities, this one included.` : ` Needs a ${name} in its city.`;
  return { summary: `World wonder: ${gives}`, blurb: `Built for a mission. Its city gains ${gives}.${where}` };
}
/** The buildings whose stat line already says what they do for a mission. */
export const DEED_BUILDINGS: readonly BuildingKind[] = ['ImperialDiwan', 'WallsOfConstantinople', 'YamRelayStation'];
/** Whether only the great deed's mission lets a city make this: the Yam Relay Station, the Imperial Diwan or the Walls of Constantinople. */
export const isDeedBuild = (item: ProductionItem): boolean => (item.kind === 'Building' || item.kind === 'Wonder') && DEED_BUILDINGS.includes(item.building);
/** The words of a build that missions ask for: a world wonder, or the building behind a great deed. */
export const missionBuilding = (item: ProductionItem, faction?: Faction): { summary: string; blurb: string } | undefined => (item.kind !== 'Building' && item.kind !== 'Wonder' ? undefined
  : isGreatWork(item.building) ? wonderText(item.building, faction) : DEED_BUILDINGS.includes(item.building) ? BUILDING_STATS[item.building] : undefined);

export function itemCardText(item: ProductionItem, faction?: Faction, industry = false): string {
  const deed = missionBuilding(item, faction);
  if (deed) return deed.blurb;
  if (industry && faction === 'Egypt' && item.kind === 'Building' && isWorkshopLine(item.building)) {
    return itemDescription(item, faction, true);
  }
  return (faction && CARD_TEXT[faction]?.[itemKey(item)]) || itemDescription(item, faction, industry);
}

/** The Nile cancels Production at the city level, after the raw building stats are applied. */
export function nileWonder(faction: Faction | undefined, building: BuildingKind): boolean {
  return faction === 'Egypt' && isGreatWork(building) && isProductionBuilding(building);
}

/** Use the current owner’s yields for both the short build card and its description. */
function buildingGoldText(faction: Faction | undefined, building: BuildingKind, text: string): string {
  if (faction === 'Egypt' && (building === 'Market' || building === 'Bank')) {
    return text.replace(/^\+\d+ Gold/, `+${buildingStatsFor(faction, building).yields.gold} Gold`);
  }
  return goldAsFood(faction, building, text);
}

/** Mit'a (core `data::building_stats_for_rules`): a building whose Gold the Inca get as Food says Food. The text is the
 * standard item's, so the swap is read from the faction's own stat line rather than written per building. */
export function goldAsFood(faction: Faction | undefined, building: BuildingKind, text: string): string {
  if (!faction) return text;
  const was = BUILDING_STATS[building].yields, now = buildingStatsFor(faction, building).yields;
  const swapped = (was.gold ?? 0) > 0 && (now.gold ?? 0) === 0 && (now.food ?? 0) === (was.food ?? 0) + (was.gold ?? 0);
  return swapped ? text.replace(/\bGold\b/g, 'Food') : text;
}

/** What a good is for, in one line: what each thing costs is in the Guide. */
function industryUse(good: ManufacturedGood, known: readonly TechId[]): string {
  const first = { Steel: 'Crossbowman', Munitions: 'Musketman', Machines: 'EarlyTank', Microchips: null } as const;
  const unit = first[good], tech = unit && unitRequires(unit, true);
  if (tech && !known.includes(tech)) return `${techName(tech, true)} unlocks ${good === 'Munitions' ? 'Musketmen and Arquebusiers' : pluralUnit(UNIT_NAME[unit])}.`;
  switch (good) {
    case 'Steel': return 'Arms Crossbowmen and cavalry, and builds Factories.';
    case 'Munitions': return 'Arms infantry, artillery and bombers.';
    case 'Machines': return 'Builds tanks, aircraft and Chip Fabs.';
    case 'Microchips': return 'Builds jets, drones and rocket artillery.';
  }
}

export function industryProduct(building: BuildingKind): ManufacturedGood | null {
  switch (building) {
    case 'Forge': return 'Steel';
    case 'MunitionsWorks': return 'Munitions';
    case 'ChipFab': return 'Microchips';
    case 'Factory': return 'Machines';
    default: return null;
  }
}

export function industryBuildingLine(building: BuildingKind, known: readonly TechId[]): string | null {
  const recipe = industryBuildingRecipe(building);
  const good = industryProduct(building);
  return good ? `${recipe}. ${industryUse(good, known)}` : recipe;
}

/** One short description for every production kind; detail, blockers and forecasts are separate. */
export function itemSummary(item: ProductionItem, faction?: Faction, industry = false, known: readonly TechId[] = []): string {
  const deed = missionBuilding(item, faction);
  if (deed) return deed.summary;
  if (industry && item.kind === 'Building') {
    const recipe = industryBuildingLine(item.building, known);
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
  if (isConscript(item, faction)) return 'One build or purchase gives two';
  const plain = peoplesRules && faction === 'Russia' && item.kind === 'Unit';
  const override = faction && !plain && CARD_SUMMARY[faction]?.[itemKey(item)];
  if (override) return override;
  if (item.kind === 'Unit') {
    const { summary, moves } = UNIT_STATS[item.unit];
    // The Panzer and the Mongols' units move further than the ordinary unit that the summary describes.
    return faction ? summary.replace(`${moves} moves`, `${unitStatsFor(faction, item.unit).moves} moves`) : summary;
  }
  if (item.kind === 'Building' || item.kind === 'Wonder') return buildingGoldText(faction, item.building, BUILDING_STATS[item.building].summary);
  // The Nile: Egypt has no Production, so its Mine is for Copper's Gold and the resource.
  if (item.kind === 'Improvement') return faction === 'Egypt' && item.improvement === 'Mine' ? 'Gives Gold on Copper, and more Iron or Coal a turn' : IMPROVEMENT_SUMMARY[item.improvement];
  return projectCopy(item.project, faction).summary;
}

/** The summary as a build row shows it: nothing for a unit that only does what its class does, else what is special about it. */
export function rowSummary(item: ProductionItem, summary: string): string {
  if (item.kind !== 'Unit') return summary;
  return CLASS_SUMMARIES.includes(summary) ? '' : summary.replace(/; beats (ranged|mounted) units$/, '');
}

export function itemDescription(item: ProductionItem, faction?: Faction, industry = false): string {
  const deed = missionBuilding(item, faction);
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
  if (item.kind === 'Project') return projectCopy(item.project, faction).blurb;
  if (industry && faction === 'Germany' && item.kind === 'Building' && item.building === 'Forge') return foundryInIndustry(`: ${UNIQUE_PIECE.Germany.effect}`);
  const piece = faction ? FACTION_PIECES[faction] : null;
  const pieceText = faction && (PIECE_TEXT[faction]?.[itemKey(item)] ?? (piece && sameItem(item, piece.item) ? factionUnique(faction) : undefined));
  if (faction && pieceText) return pieceText;
  if (faction === 'Sparta' && item.kind === 'Building' && item.building === 'Agoge') return BUILDING_STATS.Agoge.blurb;
  if (faction === 'Athens' && item.kind === 'Building' && item.building === 'Market') return `Athens Markets yield +${buildingStatsFor('Athens', 'Market').yields.gold ?? 0} Gold instead of +${BUILDING_STATS.Market.yields.gold ?? 0}.`;
  if (item.kind === 'Building' && BUILDING_STATS[item.building].predecessor) {
    const stats = BUILDING_STATS[item.building];
    const from = itemName({ kind: 'Building', building: stats.predecessor! }, faction);
    const people = buildingMinPopulation(item.building, industry);
    const text = `${buildingGoldText(faction, item.building, stats.blurb)}. Upgrades your ${from}.${people ? ` Needs ${people} population.` : ''}`;
    if (faction === 'Germany' && item.building === 'Factory') return `${text} ${GERMANY_FACTORY_NOTE}`;
    return text;
  }
  if (faction === 'Mongols' && item.kind === 'Building' && item.building === 'Roadworks') return `+1 Gold and roads to cities within 8 tiles (12 with Railways). ${MONGOLS_SILK_ROAD}`;
  if (item.kind === 'Unit') {
    const stats = faction ? unitStatsFor(faction, item.unit) : UNIT_STATS[item.unit];
    // The War Elephant charges a city without the penalty that the ordinary mounted line names.
    const blurb = faction === 'India' && item.unit === 'Knight' ? stats.blurb.replace(`, −${MOUNTED_CITY_PENALTY_PERCENT}% charging a city`, '') : stats.blurb;
    return `${stats.strength} strength${stats.ranged ? `, ${stats.ranged} ranged · ${hasUnlimitedAirRange(item.unit) ? 'strikes anywhere on the map' : `range ${stats.range}`}` : ''}${unitClass(item.unit) === 'Air' ? '' : `, ${stats.moves} moves`}. ${blurb}`;
  }
  const successor = BUILDING_KINDS.find((b) => BUILDING_STATS[b].predecessor === item.building);
  if (successor) {
    const next = BUILDING_STATS[successor];
    return `${buildingGoldText(faction, item.building, BUILDING_STATS[item.building].blurb)}. Upgrades to the ${itemName({ kind: 'Building', building: successor }, faction)}${next.requires ? ` with ${TECH_NAME[next.requires]}` : ''}.`;
  }
  return buildingBlurb(faction, item.building);
}

/**
 * What a building is besides its yields and its price, as short lines: for the details of a build row that already says what it
 * adds to its city. Comparisons with other peoples stay in listed values. `sharing`: the row's details say what its
 * roads bring.
 */
export function buildingUse(building: BuildingKind, faction: Faction, { industry = false, sharing = false } = {}): string[] {
  const name = (b: BuildingKind) => itemName({ kind: 'Building', building: b }, faction);
  const stats = BUILDING_STATS[building];
  const piece = FACTION_PIECES[faction], unique = piece && sameItem(piece.item, { kind: 'Building', building }) ? UNIQUE_PIECE[faction] : null;
  const upgrades = stats.predecessor && `pgrades your ${name(stats.predecessor)}`;
  const needs = buildingMinPopulation(building, industry), people = needs ? ` Needs ${needs} population.` : '';
  const next = BUILDING_KINDS.find((b) => BUILDING_STATS[b].predecessor === building);
  if (building === 'Roadworks') {
    // The Tambos' comparison gives its range and what else it does.
    const links = `Roads link cities${faction === 'Inca' ? '' : ' within 8 tiles (12 with Railways)'}`;
    return sharing && faction === 'Inca' ? [] : [`${links}${sharing ? '.' : ' for trade, cheaper technologies and shared Food.'}`];
  }
  if (building === 'Walls') return [`Hits land on the Walls first; the city fires at enemies within 2 tiles.`, unique ? `${unique.name} replaces Walls.` : ''].filter(Boolean);
  if (building === 'FertilizerWorks') return ['Every worked, unpillaged Farm counts, including Wheat Farms.'];
  if (unique) return [`${unique.name} replaces ${unique.replaces}${upgrades ? ` and u${upgrades}` : ''}.${people}`, ...unique.rules];
  // One that makes neither yields nor a good is all rule. A good's uses follow its recipe.
  if (!Object.keys(stats.yields).length && !industryProduct(building)) return [itemDescription({ kind: 'Building', building }, faction, industry)];
  const gold = (b: BuildingKind, f?: Faction) => (f ? buildingStatsFor(f, b) : BUILDING_STATS[b]).yields.gold ?? 0;
  return [
    faction === 'Athens' && building === 'Market' ? `Athens Markets make ${gold('Market') - gold('Market', 'Athens')} Gold less than a standard Market.` : '',
    upgrades ? `U${upgrades}.${people}` : next ? `Upgrades to the ${name(next)}${BUILDING_STATS[next].requires ? ` with ${TECH_NAME[BUILDING_STATS[next].requires!]}` : ''}.` : '',
    faction === 'Germany' && building === 'Factory' ? GERMANY_FACTORY_NOTE : '',
  ].filter(Boolean);
}

export function buildingBlurb(faction: Faction | undefined, building: BuildingKind): string {
  if (nileWonder(faction, building)) {
    return `The Nile gives Egypt no Production. Build it for a mission.`;
  }
  return buildingGoldText(faction, building, BUILDING_STATS[building].blurb);
}

/** What a German Factory leaves standing: the Foundry stays, and the deed still counts it (core `goals::factory_cities` counts the Forge-slot building wherever it stands). */
export const GERMANY_FACTORY_NOTE = `The city keeps its Ruhr Foundry, and it still counts for ${GREAT_DEED.Germany.name}.`;

/** The Mongols' Silk Road (core `economy::silk_road`), on their sheet and the Roadworks card. */
export const MONGOLS_SILK_ROAD = `Each city joined by road to another of your cities earns +${RULES.silkRoadGold} Gold.`;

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

/** "Mongol Scout", but a faction's own piece already carries its name ("Spartan Hoplite"). */
export const ownedName = (adjective: string, unit: string) => unit.startsWith(`${adjective} `) ? unit : `${adjective} ${unit}`;

/** The viewer's own name for the Forge-slot building, plural ("Forges", "Ruhr Foundries"). */
export function forgesName(faction?: Faction): string {
  const name = itemName({ kind: 'Building', building: 'Forge' }, faction);
  return name.endsWith('y') ? `${name.slice(0, -1)}ies` : `${name}s`;
}

/** An era objective names the standard building. A faction that replaces it reads its own name. */

export function itemKey(item: ProductionItem): string {
  if (item.kind === 'Improvement') return `i:${item.improvement}:${item.tile.q},${item.tile.r}`;
  if (item.kind === 'Wonder') return `w:${item.building}:${item.tile.q},${item.tile.r}`;
  return item.kind === 'Unit' ? `u:${item.unit}` : item.kind === 'Building' ? `b:${item.building}` : `p:${item.project}`;
}

// Asset filenames still use stable faction IDs. Display copy is free to change independently.
const FACTION_UNIT_ICON: Partial<Record<Faction, Partial<Record<UnitKind, string>>>> = {
  Byzantium: { Pikeman: 'unit-tagmatic' },
  Rome: { Phalangite: 'unit-legionary' },
  Mongols: { [KESHIG_KIND]: 'unit-keshig' }, Sparta: { Spearman: 'unit-spartanhoplite' },
  Aztecs: { Spearman: 'unit-eaglewarrior' }, Egypt: { Archer: 'unit-chariot-archer' }, Celts: { Phalangite: 'unit-gaesatae' }, Athens: { CompositeArcher: 'unit-peltast' },
  India: { Knight: 'unit-warelephant' }, Switzerland: { Pikeman: 'unit-reislaufer' }, Germany: { Tank: 'unit-panzer' },
  Inca: { Archer: 'unit-archer' },
  Mali: { Knight: 'unit-knight' },
};
const FACTION_BUILDING_ICON: Partial<Record<Faction, Partial<Record<BuildingKind, string>>>> = {
  Switzerland: { Walls: 'building-alpineredoubt' }, Germany: { Forge: 'building-foundry' },
  Athens: { Library: 'building-lyceum' },
  India: { Market: 'building-market-india' },
  Egypt: { Granary: 'building-royalgranary' },
  Rome: { Walls: 'building-castrum' },
  Inca: { Roadworks: 'building-roadworks' },
  Mali: { University: 'building-university' },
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
/** Only upgrades and the Walls of Constantinople are held back while the city is under attack (core `rules::cities::walls_work_blocked`). */
export const waitsUnderAttack = (item: ProductionItem | null | undefined): boolean =>
  item?.kind === 'Building' && (item.building === 'UpgradeWalls' || item.building === 'WallsOfConstantinople');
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
/** The same under the rules on screen: with "New rules for peoples" Russia's is the Conscript. */
export const specialUnit = (faction: Faction): UnitKind => peoplesRules && faction === 'Russia' ? 'Musketman' : SPECIAL_UNIT[faction];
/** A faction's special unit, as its own people name it ("Eagle Warrior"). */
export const specialUnitName = (faction: Faction): string => itemName({ kind: 'Unit', unit: specialUnit(faction) }, faction);
/** The Guide's line on a faction's own pieces, under the rules on screen. */
export const factionUnique = (faction: Faction): string => peoplesRules && faction === 'Russia'
  ? `Conscript replaces Musketman: ${CONSCRIPT_EDGE}. ${uniquePieceText(UNIQUE_PIECE.Russia)}` : FACTION_INFO[faction].unique;
/** What sets the special unit apart from the plain unit it replaces, in words and from the core's numbers (the stat line shows the rest). */
/** Guide-only fine print for a special unit, a sentence or ''. The card says the short rule (specialUnitEdge). */
export function specialUnitGuideNote(faction: Faction): string {
  return faction === 'Egypt' ? 'A road through Forest or Hills lets it in at the road’s cost.' : '';
}

export function specialUnitEdge(faction: Faction): string {
  const n = RULES.specialUnitNumbers;
  const own = unitStatsFor(faction, specialUnit(faction));
  const plain = UNIT_STATS[specialUnit(faction)];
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
    case 'Russia': return peoplesRules ? CONSCRIPT_EDGE : `+${RULES.cossackHomelandPercent}% combat strength in or next to own territory`;
    case 'Inca': return `Ignores Hills & Forest movement penalties; +${n.warakaqHillsBonusPercent}% ranged strength when attacking from Hills`;
    case 'Mali': return 'When it destroys an enemy unit, Mali takes the materials that unit cost';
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

/** A built world wonder's tile card: what its city gets. */
export const wonderTileText = (building: BuildingKind, faction?: Faction): string => `Its city gets ${wonderGives(building, faction)}. The tile itself gives nothing.`;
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
/** Production for Upgrade Walls when the city already has `upgrades` stacks (core `data::upgrade_walls_cost`): 240, 320, 400, 480, 560. */
export const upgradeWallsCost = (upgrades: number): number => 80 * (Math.min(upgrades, MAX_WALL_UPGRADES - 1) + 3);
/** The build list name of Upgrade Walls for a city with `upgrades` stacks (0..MAX_WALL_UPGRADES). */
export const wallsUpgradeName = (upgrades = 0, walls = 'Walls'): string =>
  upgrades >= MAX_WALL_UPGRADES ? `Upgrade ${walls} (max +${MAX_WALL_UPGRADES * WALL_UPGRADE_BONUS_PERCENT}%)` : `Upgrade ${walls} (+${(upgrades + 1) * WALL_UPGRADE_BONUS_PERCENT}%)`;
