/** The advisor explains one decision from an AI plan made from this seat's own view. */
import { buildingText } from '../buildingGain';
import { isIndustryMode, recipeMakes, recipeUses } from '../industry';
import { deedProgressValue, missionsLaid, missionsOpen, missionWork } from '../missions/model';
import { create } from 'zustand';
import { accountsEnabled, getAccountSnapshot } from '../platform/accounts';
import { localGet, localSet } from '../platform/storage';
import { settlerErrand, siteRank, suggestedSite } from './ask/advice';
import { DISCOVERY_IDS, discoverySuggestion, paymentFrom } from './advisorDiscovery';
import { advisorOrders } from '../automation';
import { attacksInMelee, buildingStatsFor, costYield, effectiveTurnLimit, EMBARK_TECH, improvementName, isNoGoldPlayer, waitsUnderAttack, itemKey, itemName, itemSummary, techName, wallsUpgradeName, eraWords } from '../data';
import { cityFireView, cityFireIsLethal } from '../cityFire';
import { placeName, unmetPlayer } from '../empires';
import { atWar, automaticExit, closedLandOwner, isThreat, peacefulAt, queuedWarTeams, relationKindOf, withQueuedWars } from '../diplomacy';
import { canImpose, lastCitiesOccupied, limitedWars, wearinessPercent } from '../limitedWars';
import { campGunsInReach, ownerName } from '../barbarians';
import { distance, hexEq, tileIndex } from '../hex';
import { afterOrderedHits, cityExposed } from '../bombard';
import { emptyCampAt } from '../rangedTargets';
import { acceptedOrders, UNIT_ACTIONS, canUnitFortify, effectiveResearchQueue, pendingResearchQueue, pendingUnitOrder, researchChosen, researchGoal } from '../orders';
import { revealedByTech, withArticle, withThe } from '../resources';
import { nextStep, pendingDecisions, type PendingDecision } from '../turnFlow';
import { openForgeAsk } from '../governorAsk';
import { campId, hireChoices, hireSiteAt, soldierName } from '../hire';
import { tileCycle } from '../map/tileCycle';
import { HOLD_TURNS } from '../victoryHold';
import { techCardUnlocks, todayText } from './techCardUnlocks';
import { YIELD_LABEL, type YieldKey } from './yieldKeys';
import { refusedAmong, refusedBuild, refusedTechs, sameUnitOrder } from './advisorHeld';
import { effectiveTipLog, IMPORTANT_TIPS, introducedNow, missionWonderTip, openCityStep, peaceUnderWay, strategyTip, supportSuggestion, tipKind, type LockLog, type MissionProgress, type MissionProgressLog, type TipKind, type TipLog } from './advisorTips';
import { celticSack, occupiedCityName } from './forecastWarnings';
import { heldProgress, prefersWaterSite, siteOption, tileBordersWater } from './productionChoices';
import { availableWonderSites } from '../map/tilePickers';
import type { Show } from './ask/questions';
import { perkName } from '../promotion';
import { possessiveName } from '../plural';
import { laterAttackText } from '../forecastModel';
import { assaultAlongside, reachesThisTurn } from '../map/battlePreview';
import { cityAdvised, pendingSpend } from './productionPurchases';
import type { BattleForecast, BuildingKind, CityView, Event, Faction, Hex, Order, OrderError, PlayerView, ProductionItem, TeamId, TechId, TreatyKind, UnitView } from '../types';
import type { TurnReport } from '../store';
import type { SectionName } from '../map/empirePanelShown';

/** Learned steps and tips. Ignore the old enabled field. */
export const ADVISOR_KEY = 'legatum.first-game-hints.v2';
/** The percent war weariness costs (`wearinessPercent`) that is worth a first explanation. */
const WEARY_PERCENT = 15;
/** What a province puts first, which city you run by hand, a Forge and what you buy or sell at the world market are your choices: the advisor never makes them for you. */
export const ADVISOR_SKIP_ORDERS: ReadonlySet<Order['type']> = new Set(['SetProvinceFocus', 'JoinProvince', 'RunByHand', 'DeclineForge', 'MarketBuy', 'MarketSell', 'SetSellAbove', 'SetStandingBuy']);
export type AdvisorTarget = { kind: 'tile'; hex: Hex } | { kind: 'control'; name: 'menu' | 'ask' | 'research' | 'turn' | 'race' | 'diplomacy' | 'rivalRow' | 'coalition' | 'found' | 'pillage' | 'promote' | 'renameVeteran' | 'fortify' | 'explore' | 'skip' | 'ranged' | 'build' | 'tech' | 'queueTech' | 'researchQueue' | 'closeResearch' | 'buyTile' | 'buyCity' | 'buyItem' | 'provinceFocus' | 'joinProvince' | 'queueBuild' | 'heal' | 'autoFire' | 'upgrade' | 'airRecon' | 'ping' | 'siege' | 'mapYields' | 'tableView' | 'empireView' | 'wholeMap' | 'cities' | 'egyptGrow' | 'openCity' | 'stockpile' | 'marketBuy' | 'marketSell' | 'missions' | 'missionTree' | 'mission' | 'wonders' | 'landmark' | 'greatDeed' | 'panelTrade' | 'panelNews' | 'hire'; value?: string;
  /** On that empire's page in the Empire view: the very button or line the step is about. */ part?: 'deal' | 'weariness' } | null;
export interface AdvisorStep { instruction: string; key?: string; target: AdvisorTarget }
export interface Suggestion { id: string; title: string; why: string; /** A second, quieter line: how a rule works, for the first showings. */ detail?: string; steps: AdvisorStep[]; current: number; acknowledge?: boolean; tip?: boolean;
  /** Map tiles the card names (an enemy army): its placement keeps them in view where it can. */
  keepClear?: Hex[];
  /** Keep this occupied city clear while the lesson points at Diplomacy. */
  garrisonAt?: Hex;
  /** Questions to offer after it, for a big moment (`ask/moments.ts`). */
  next?: string[];
  /** The one thing to do about a moment, as a button that closes the conversation. */
  show?: Show;
  /** What it recommends, so the player can ask why (`ask/advice.ts`). */
  about?: { site: { unit: number; pos: Hex } } | { item: ProductionItem; city: number; repair?: boolean } | { tech: TechId } }
/** Whether the player can ask about it: a recommendation or a tip, not a lesson or the welcome. */
export const askable = (s: Suggestion) => !s.acknowledge || !!s.tip;
export interface AdvisorContext {
  view: PlayerView;
  orders: Order[];
  errors?: OrderError[];
  selection: { kind: string; id: number } | null;
  humans: number;
  /** An online game: the turn button reads Ready even with one human in this browser. */
  remote?: boolean;
  /** A player paused the online game: no turn ends until someone resumes. */
  paused?: boolean;
  /** True only when the live transport and a human teammate support map pings. */
  canPing?: boolean;
  /** Ping is armed: the next map tap places it. */
  pingArmed?: boolean;
  /** True when "What would it take?" AI deal Gold quotes are on offer (local games, or an online host that answers them). */
  canSuggestDeal?: boolean;
  /** What an empire asks for a treaty now (`quickTrade.ts::dealPrice`); null when quotes are unavailable. */
  dealPrice?: (team: TeamId, kind: TreatyKind) => number | 'refused' | null;
  /** Optional lessons pause for the rest of a turn after one is learned. */
  discoveryTurn?: number;
  yieldsVisible?: boolean;
  /** The resource or good whose chip in the top bar is open, showing its way to the world market. */
  openChip?: string | null;
  /** The 3D map is on screen: in its normal view, or leaned or turned by the player. */
  tableView?: 'normal' | 'moved';
  /** The 3D Empire view toggle button is available on screen (false on the 2D map or before Empire view unlocks). */
  empireAvailable?: boolean;
  /** The sections of the side panel while it is open. This Turn, the race, the missions and the small map's buttons are away then. */
  sections?: readonly SectionName[];
  touch: boolean;
  /** The player asked for only important tips: no lessons and no routine steps. */
  importantOnly?: boolean;
  /** A touch screen is present beside a mouse or trackpad, so the city panel's + Queue buttons show too. */
  touchQueue?: boolean;
  techOpen?: boolean;
  mode?: string;
  local?: Parameters<typeof pendingDecisions>[3];
  forecast?: (unit: number, at: Hex, mode: 'Melee' | 'Ranged') => BattleForecast | null;
  /** Supplying a plan makes the decision logic pure and easy to test. Undefined reads the loaded WASM. */
  plan?: Order[] | null;
  /** Visible events from the turn just resolved. */
  events?: Event[];
  turnLabel?: string;
  /** The city whose Buy a tile placement is open, if any: the advisor guides the last click there. */
  placingTile?: number | null;
  /** Active map placement for a world wonder, if any. */
  placingBuild?: { city: number; building: BuildingKind | null } | null;
  /** The latest resolved turn finished a technology and left no next technology. */
  researchQueueDrained?: boolean;
  /** This turn's own era-entry event, with the turn hash to keep lessons separate across games. */
  eraUp?: { era: number; hash: string };
}
const RESEARCH_FALLBACK = 'Research gives your empire new choices.';
const UNIT_ORDER_FALLBACK = 'Each unit needs an order this turn.';
const ownCities = (v: PlayerView) => v.cities.filter((c) => c.owner === v.me);
const ownUnits = (v: PlayerView) => v.units.filter((u) => u.owner === v.me);
/**
 * A planned move into the land of a team the same plan declares War on this turn (core G20; the AI contest pass
 * clearing a Celtic goal camp). The advisor does not teach that declaration, and the move alone is refused at Peace,
 * so the unit gets its own advice instead.
 */
function opensWar(v: PlayerView, plan: Order[], o: Order): boolean {
  if (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath') return false;
  const owner = v.tiles[tileIndex(o.to, v.width, v.height)]?.owner;
  const team = owner == null ? undefined : v.players.find((p) => p.id === owner)?.team;
  // A move onto a peaceful rival's unit or city still teaches itself: right-clicking it opens the Declare War dialog.
  return team !== undefined && !peacefulAt(v, o.to) && plan.some((d) => d.type === 'DeclareWar' && d.against === team);
}
const factionOf = (v: PlayerView) => v.players.find((p) => p.id === v.me)?.faction ?? 'Switzerland';
const otherSide = (v: PlayerView, owner: number) => owner !== v.me && v.players.find((p) => p.id === owner)?.team !== v.team;
/** The unit an order to `at` attacks. An ally's never is: it may guard a city it freed for you. */
function enemyAt(v: PlayerView, at: Hex) {
  const enemies = v.units.filter((u) => hexEq(u.pos, at) && otherSide(v, u.owner) && relationKindOf(v, u.owner) !== 'Alliance');
  return enemies.find((u) => u.military) ?? enemies[0];
}

/** The plan predates the player's orders. Leave a destination to its first mover unless the units can share it or fight together. */
function destinationTaken(ctx: AdvisorContext, unit: UnitView, move: Order, orders: Order[]): boolean {
  if (move.type !== 'MoveUnit' && move.type !== 'MoveUnitPath') return false;
  const { view: v } = ctx;
  const { to } = move;
  if (enemyAt(v, to) || v.cities.some((c) => hexEq(c.pos, to) && otherSide(v, c.owner)) || threatenedGarrison(v, unit, to)) return false;
  return ownUnits(v).some((other) => {
    if (other.id === unit.id || other.military !== unit.military) return false;
    const action = pendingUnitOrder(orders, other.id);
    if (action) return (action.type === 'MoveUnit' || action.type === 'MoveUnitPath') && hexEq(action.to, to);
    // Core clears a march before resolving a shot, even if the shot fails.
    const target = other.goto ?? automaticExit(v, other)?.at(-1);
    return !!target && hexEq(target, to) && !ctx.orders.some((o) => o.type === 'RangedAttack' && o.unit === other.id);
  });
}

// Match the technologies the AI planner prioritizes under threat (`crates/ai/src/research.rs::is_military_tech`).
const DEFENCE_TECHS = new Set<TechId>(['Masonry', 'Mathematics', 'Feudalism', 'Machinery', 'Chivalry', 'Gunpowder', 'PikeAndShot', 'Metallurgy', 'MilitaryEngineering', 'Rifling', 'MilitaryScience', 'Cannonry', 'ReplaceableParts', 'Combustion', 'Automobile', 'Steel', 'Flight', 'Robotics', 'StealthTechnology']);
function researchWhy(order: Extract<Order, { type: 'SetResearch' | 'SetResearchQueue' }>, view: PlayerView): string {
  const tech = order.type === 'SetResearch' ? order.tech : order.techs[0];
  if (!tech) return RESEARCH_FALLBACK;
  const industry = isIndustryMode(view);
  const unlocks = techCardUnlocks(view.research, tech, factionOf(view), industry);
  const military = DEFENCE_TECHS.has(tech) && unlocks.find((u) => u.kind === 'Unit' || u.label === 'Walls');
  const nearArmy = view.units.some((u) => u.military && otherSide(view, u.owner) && ownCities(view).some((c) => distance(c.pos, u.pos) <= 6)
    && (isThreat(view, u.owner) || (!unmetPlayer(view, u.owner) && (view.players.find((p) => p.id === u.owner)?.army ?? 0) > (view.players.find((p) => p.id === view.me)?.army ?? 0))));
  const ahead = view.players.some((p) => p.alive && otherSide(view, p.id) && p.era > view.research.era + 1
    && view.cities.some((c) => c.owner === p.id && ownCities(view).some((own) => distance(c.pos, own.pos) <= 12)));
  const label = techName(tech, industry);
  if (military && (nearArmy || ahead)) return `${nearArmy ? 'A foreign military unit is near one of your cities' : 'A rival is ahead in research'}: ${label} unlocks ${military.label}.`;
  if (industry && tech === 'Semiconductors') return 'Semiconductors reveals Silicon and unlocks Chip Fabs for your advanced units.';
  const resource = revealedByTech(tech, industry)[0];
  if (resource) return `${label} shows ${resource} on the map.`;
  if (tech === view.research.ocean_tech) return `With Sailing and ${label}, cross the Ocean to the east. Found a city there and it manages its own Production.`;
  if (tech === EMBARK_TECH) return `${label} lets your land units cross Coast tiles.`;
  // Explain technologies that have no buildings or units to unlock.
  if (tech === 'ScientificMethod') {
    const today = todayText(view.research, tech);
    return `${label} adds 10% Science in cities with a University${today ? `: ${today.replace('No', 'no')}` : ''}.`;
  }
  if (tech === 'Penicillin') return `${label} helps your resting land units heal faster.`;
  const unlock = unlocks.find((u) => u.kind !== 'Effect');
  if (!unlock) return RESEARCH_FALLBACK;
  const main = unlock.yields.find(([key]) => key === 'food' || key === 'production' || key === 'gold' || key === 'science');
  return `${label} unlocks the ${unlock.label}${main ? `: +${main[1]} ${YIELD_LABEL[main[0]]} in a city` : ''}.`;
}
const nearestCity = (v: PlayerView, at: Hex) => ownCities(v).sort((a, b) => distance(a.pos, at) - distance(b.pos, at))[0];
/** A march to a threatened garrison keeps its destination even when another defender is heading there. */
function threatenedGarrison(view: PlayerView, unit: UnitView, to: Hex): CityView | null {
  if (!unit.military || hexEq(unit.pos, to)) return null;
  const city = view.cities.find((c) => c.owner === view.me && hexEq(c.pos, to));
  if (!city || !view.units.some((u) => u.owner === view.me && u.military && u.id !== unit.id && hexEq(u.pos, to))) return null;
  return view.units.some((u) => u.military && isThreat(view, u.owner) && otherSide(view, u.owner) && distance(u.pos, to) <= 2) ? city : null;
}

/** Only a unit beside the city can support against an attack in the first movement round. */
export function supportedCity(view: PlayerView, unit: UnitView, to: Hex): CityView | null {
  return distance(unit.pos, to) === 1 ? threatenedGarrison(view, unit, to) : null;
}

/**
 * Routine steps (moving a unit, Fortify, Skip, Auto-explore, End turn, Close Research) are taught only until the
 * player has done each on PRACTICE_TURNS different turns; after that the advisor stays quiet about them (user, 2026-11-25:
 * "it doesn't need to show me where to move my unit every time"). Builds, research, Settlers, Found City and attacks
 * are advice rather than controls, so they always show.
 */
export const PRACTICE_TURNS = 3;
export type PracticeKind = 'move' | 'fortify' | 'skip' | 'explore' | 'endTurn' | 'closeResearch';
export type Practice = Readonly<Partial<Record<PracticeKind, number>>>;
/** The routine a unit order practises, or null when the order is advice worth showing every time. */
export function practiceKind(order: Order | undefined, view: PlayerView): PracticeKind | null {
  if (!order) return 'move';
  switch (order.type) {
    case 'MoveUnit': case 'MoveUnitPath': {
      const unit = view.units.find((u) => u.id === order.unit);
      if (!unit || unit.kind === 'Settler') return null;
      const attack = view.units.some((u) => hexEq(u.pos, order.to) && otherSide(view, u.owner)) || view.cities.some((c) => hexEq(c.pos, order.to) && otherSide(view, c.owner));
      return attack || supportedCity(view, unit, order.to) ? null : 'move';
    }
    case 'SleepUnit': return 'fortify';
    case 'SkipUnit': return 'skip';
    case 'SetAutomation': return order.automation === 'Explore' ? 'explore' : null;
    default: return null;
  }
}
const learned = (practice: Practice, kind: PracticeKind | null) => kind !== null && (practice[kind] ?? 0) >= PRACTICE_TURNS;
const validOrders = ({ orders, errors }: { orders: readonly Order[]; errors?: readonly OrderError[] }) => acceptedOrders(orders, errors);

/** What a unit or building is good for, in its card's own words: "Archer: Strikes from 2 tiles away, and the target can't hit back." */
function cardReason(item: ProductionItem, faction: Faction): string {
  const text = itemSummary(item, faction);
  return `${itemName(item, faction)}: ${text}${/[.!?]$/.test(text) ? '' : '.'}`;
}

/** One honest reason drawn from visible facts. Forecast odds appear only when the client supplies them. */
export function advisorWhy(order: Order, view: PlayerView, city?: CityView, unit?: UnitView, forecast?: AdvisorContext['forecast'], orders: readonly Order[] = [], errors?: readonly OrderError[]): string {
  if ((order.type === 'SetProduction' || order.type === 'SetProductionQueue') && city) {
    const item = order.type === 'SetProduction' ? order.item : order.queue[0];
    if (!item) return `${city.name} needs something to build.`;
    if (item.kind === 'Project' && item.project === 'Grow') return `${city.name} uses its surplus Food to grow.`;
    if (item.kind === 'Unit' && item.unit === 'Settler') return 'A Settler founds a new city, and more cities grow your empire.';
    if (item.kind === 'Unit' && item.unit === 'Scout') return 'A Scout can find city sites, ruins and rivals.';
    if (item.kind === 'Unit') {
      const near = view.units.filter((u) => u.military && isThreat(view, u.owner) && distance(u.pos, city.pos) <= 6);
      if (near.length) return `Enemy units are near ${city.name}.`;
      const units = ownUnits(view).filter((u) => u.military).length, cities = ownCities(view).length;
      if (!units) return `You have no military units guarding ${city.name}.`;
      return `You have ${units} military ${units === 1 ? 'unit' : 'units'} for ${cities} ${cities === 1 ? 'city' : 'cities'}.`;
    }
    // Wall upgrades and the wonder wait while the city is under attack (core `walls_work_blocked`).
    // The faction's own Walls name, as on the build button ("Alpine Redoubt", "Castrum"; #2174), worded with no verb to agree.
    const walls = itemName({ kind: 'Building', building: 'Walls' }, factionOf(view));
    // What it gives this city: the number on its build row (#4755, #4777).
    const here = city.detail?.options.find((o) => itemKey(o.item) === itemKey(item))?.gain;
    if (item.kind === 'Building' && item.building === 'Walls') {
      if (city.walls) return `Reinforce ${walls} to repair damage after combat.`;
      const finished = buildingText(item.building, factionOf(view), here)?.sentence(city.name);
      return `Even unfinished defenses absorb hits. ${finished ?? `${city.name} can fire once construction finishes.`}`;
    }
    if (waitsUnderAttack(item) && city.detail?.walls_blocked) return `No ${item.kind === 'Building' && item.building === 'WallsOfConstantinople' ? itemName(item, factionOf(view)) : `${walls} upgrade`} work can finish while ${city.name} is under attack. The build waits.`;
    if (item.kind === 'Building' && item.building === 'UpgradeWalls') return (city.walls_hp ?? 0) < (city.walls_max_hp ?? 0) ? `This build repairs ${city.name}'s damaged ${walls} right away.` : `Upgrade ${walls} adds ${here?.walls?.added ?? '+10%'} health to ${city.name}'s ${walls}.`;
    if (item.kind === 'Building') {
      const faction = factionOf(view);
      // In Industry (Beta) (#3333), Egypt's Workshop/Forge/Factory grant 0 Production and exist
      // strictly for the strategic Steel/Machines industrial chain.
      if (faction === 'Egypt' && view.rule_experiments?.industry) {
        if (item.building === 'Workshop') return `Workshop adds no Production for Egypt, but unlocks Forge and Factory in ${city.name} for Steel and Machines.`;
        if (item.building === 'Forge') return `Forge adds no Production for Egypt, but turns ${recipeUses('Steel')} into ${recipeMakes('Steel')} each turn in ${city.name}.`;
        if (item.building === 'Factory') return `Factory adds no Production for Egypt, but makes Machines for armour and aircraft.`;
      }
      if (item.building === 'ChipFab') return `Each turn it turns ${recipeUses('Microchips')} into ${recipeMakes('Microchips')}.`;
      if (item.building === 'MunitionsWorks') return `Each turn it turns ${recipeUses('Munitions')} into ${recipeMakes('Munitions')}.`;
      const yields = buildingStatsFor(faction, item.building).yields;
      const gain = (['food', 'production', 'gold', 'science'] as YieldKey[]).find((key) => (yields[key] ?? 0) > 0);
      const text = buildingText(item.building, faction, here, { corrupt: !!city.detail?.corruption });
      if (text) return text.sentence(city.name);
      if (gain) return `${itemName(item, faction)} adds ${yields[gain]} ${YIELD_LABEL[gain]} in ${city.name}.`;
      return cardReason(item, faction);
    }
    if (item.kind === 'Improvement') {
      const opt = city.detail?.options.find((o) => itemKey(o.item) === itemKey(item));
      const impName = itemName(item, factionOf(view));
      if (opt?.improvement?.repair) return `Repair the pillaged ${impName} at half cost to restore its tile bonus.`;
      return `${impName} adds its tile bonus in ${city.name}.`;
    }
    return `${city.name} can put its ${costYield(factionOf(view))} to work.`;
  }
  if (order.type === 'SetResearch' || order.type === 'SetResearchQueue') {
    return researchWhy(order, view);
  }
  if (order.type === 'SetAutomation') return 'Exploring finds city sites, ruins and rivals.';
  if (order.type === 'FoundCity') return 'A new city gives your empire more room to grow.';
  if (order.type === 'Pillage') {
    const p = unit?.pillage;
    const imp = p ? improvementName(p.improvement, false) : 'tile';
    if (p?.gold) return `Pillage the enemy ${imp} for ${p.gold} Gold and stop its tile bonus.`;
    if (p?.food) {
      const food = p.food;
      const city = view.cities.find((c) => c.id === food.city)?.name ?? 'your nearest city';
      return `Pillage the enemy ${imp} for ${food.food} Food in ${city} and stop its tile bonus.`;
    }
    if (p?.heal) {
      const gain = Math.min(p.heal, Math.max(0, 100 - (unit?.hp ?? 100)));
      return gain > 0
        ? `Pillage the enemy ${imp} to heal ${gain} health and stop its tile bonus.`
        : `Pillage the enemy ${imp} to stop its tile bonus.`;
    }
    return 'Pillaging stops the enemy tile’s improvement bonus until repaired.';
  }
  if (order.type === 'PromoteUnit') {
    return `Choose ${perkName(order.perk)} to keep its perk permanently. Promoting is a free action${unit?.occupation_lock != null ? '' : ' — this unit still acts this turn'}.`;
  }
  if (order.type === 'SleepUnit') return unit && canUnitFortify(view, unit) ? 'Fortified units defend better and heal.' : 'Sleeping keeps this unit in place. A nearby enemy can wake it.';
  if ((order.type === 'MoveUnit' || order.type === 'MoveUnitPath' || order.type === 'RangedAttack') && unit) {
    const at = order.type === 'RangedAttack' ? order.target : order.to;
    const queuedOrders = validOrders({ orders, errors });
    const enemy = enemyAt(view, at);
    const enemyCity = view.cities.find((c) => hexEq(c.pos, at) && otherSide(view, c.owner));
    if (enemy || enemyCity) {
      // An empty city at 0 health is taken by walking in; a shot kills population instead (rules 141).
      // Only its own side's unit, or one at War with you by the time you attack, defends it: any other steps aside (core `bombard::garrisoned`).
      const wars = withQueuedWars(view, queuedWarTeams(view, queuedOrders));
      if (enemyCity && cityExposed(view, enemyCity) && !view.units.some((u) => u.military && hexEq(u.pos, at) && atWar(wars, u.owner))) {
        // A Celtic capture burns the city: "sacks", as the forecast says (#2180).
        const takes = celticSack(view, enemyCity, unit.owner) ? 'sacks' : enemyCity.freed_for != null ? 'frees' : 'captures';
        if (order.type !== 'RangedAttack') return `Walking in ${takes} ${enemyCity.name}.`;
        const { population } = enemyCity;
        const hit = afterOrderedHits({ bombard: { population, population_lost: population > 1 ? 1 : 0 } }, view, queuedOrders, unit.id, at).bombard;
        if (hit?.population_lost === 0) {
          return population > 1 ? `After your other attacks, this shot only hits an enemy who moves in. A melee unit ${takes} ${enemyCity.name} by walking in.`
            : `${enemyCity.name} is at 1 population, so this shot only hits an enemy who moves in. A melee unit ${takes} it by walking in.`;
        }
        return `This shot kills 1 population in ${enemyCity.name}. A melee unit ${takes} it by walking in.`;
      }
      // Only a city order carries over. Neither target has a fight to forecast this turn (#1551, #4994).
      const plan = [...queuedOrders.filter((o) => !((o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit === unit.id)), order];
      if (order.type !== 'RangedAttack' && !reachesThisTurn(view, unit.id, at, plan)) {
        return enemyCity ? `Your ${unitName(view, unit)} moves toward ${enemyCity.name} this turn and attacks when it arrives.`
          : laterAttackText(unitName(view, unit), { unit: `the enemy ${unitName(view, enemy!)}` });
      }
      let odds: number | undefined;
      try { odds = forecast?.(unit.id, at, order.type === 'RangedAttack' ? 'Ranged' : 'Melee')?.win_chance; } catch { /* No forecast is safer than guessed odds. */ }
      // Combat is exact (rules 103): the forecast's chance is 0 or 100. For a city with health it is the chance to drop
      // that health to 0, not to capture the city (a shot never captures, and a capture needs the pooled assault
      // forecast), so the line says only that.
      // Include saved marches just as the hover does. A refused shot still cancels a march (#5143).
      const hasOtherQueuedAttack = enemyCity
        ? assaultAlongside(wars, unit.id, at, orders, errors, order.type === 'RangedAttack').some((a) => a.unit !== unit.id)
        : !!enemy && queuedOrders.some((o) =>
          (o.type === 'RangedAttack' && o.unit !== unit.id && hexEq(o.target, at))
          || ((o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit !== unit.id && hexEq(o.to, at) && reachesThisTurn(view, o.unit, at, plan))
          || (o.type === 'AirStrike' && hexEq(o.target, at)));
      if (enemyCity && enemyCity.hp > 0) {
        if (odds == null) return `This attacks ${enemyCity.name}.`;
        if (odds >= 100) return `This attack drops ${enemyCity.name} to 0 health.`;
        return hasOtherQueuedAttack
          ? `${enemyCity.name} keeps some health after this attack alone. Check the combined forecast for the full result.`
          : `${enemyCity.name} keeps some health after this attack.`;
      }
      if (odds != null) {
        if (hasOtherQueuedAttack) {
          return odds >= 100
            ? 'This attack alone destroys the target. Check the combined forecast with your other queued attack.'
            : 'The target survives this attack alone. Check the combined forecast with your other queued attack.';
        }
        return odds >= 100 ? 'This attack destroys the target.' : 'The target survives this attack.';
      }
      if (hasOtherQueuedAttack) return 'Another unit already targets this enemy. Check the combined forecast for the full result.';
      return `This attacks ${enemyCity?.name ?? 'an enemy unit'}.`;
    }
    const supported = supportedCity(view, unit, at);
    if (supported) return `Support ${supported.name}: your ${itemName({ kind: 'Unit', unit: unit.kind }, factionOf(view))} stays beside it, shares its damage and fights back.`;
    if (unit.kind === 'Settler') {
      const errand = settlerErrand(view, unit, at);
      if (errand) return errand;
      const site = suggestedSite(view, unit, at);
      if (site === null) return 'You can’t found a city on that tile.';
      if (site && siteRank(view, unit, at, queuedOrders) === 1) return 'This is the best spot for a city found so far.';
      return site && (site.band === 'Poor' || site.band === 'Fair') ? 'There is room for a city here.' : 'This is a good place for a city.';
    }
    if (unit.kind === 'Scout') return 'Exploring finds city sites, ruins and rivals.';
    // Moving into your own undefended city at 0 health (rules 141): every hit there now kills population.
    const fallen = view.cities.find((c) => c.owner === view.me && hexEq(c.pos, at) && cityExposed(view, c));
    if (fallen && view.units.some((u) => u.military && u.id !== unit.id && hexEq(u.pos, at))) return `Guard ${fallen.name}.`;
    if (fallen) return fallen.population <= 1 ? `${fallen.name} is undefended: an enemy melee unit can capture it. A unit inside defends it.`
      : `Each hit on ${fallen.name} now kills 1 population, down to 1. A unit inside takes the hits first.`;
    // In sight and empty: a camp only remembered may have its guard.
    if (order.type !== 'RangedAttack' && unit.military && emptyCampAt(view, at)) return 'Walking in clears the barbarian camp.';
    const home = nearestCity(view, at);
    if (home && distance(home.pos, at) <= 2 && view.units.some((u) => u.military && isThreat(view, u.owner) && distance(u.pos, home.pos) <= 6)) return `Guard ${home.name}: enemy units are near.`;
    if (home && distance(home.pos, at) < distance(home.pos, unit.pos)) return `Move closer to ${home.name}.`;
    return UNIT_ORDER_FALLBACK;
  }
  return 'This is your best move right now.';
}

const tile = (hex: Hex): AdvisorTarget => ({ kind: 'tile', hex });
const control = (name: Exclude<NonNullable<AdvisorTarget>, { kind: 'tile' }>['name'], value?: string): AdvisorTarget => ({ kind: 'control', name, value });
const unitName = (v: PlayerView, u: UnitView) => itemName({ kind: 'Unit', unit: u.kind }, v.players.find((p) => p.id === u.owner)?.faction);
/** Names the place when two of the player's own units share a name so the lesson points to the right one (#1632 item 22). */
function advisorUnitLabel(v: PlayerView, u: UnitView): string {
  const base = unitName(v, u);
  if (ownUnits(v).filter((other) => unitName(v, other) === base).length <= 1) return base;
  const place = placeName(v, u.pos, Infinity);
  if (!place) return base;
  return v.cities.some((c) => hexEq(c.pos, u.pos)) ? `${base} in ${place}` : `${base} ${place}`;
}
const selected = (ctx: AdvisorContext, kind: string, id: number) => ctx.selection?.kind === kind && ctx.selection.id === id;

/**
 * The AI's plan can pick a world wonder's tile that differs from the tile holding its progress or
 * (for Marib Dam and Grand Canal) the map's `"By water"` suggestion. Keep the advisor's ringed tile
 * aligned with the build card and placement overlay, excluding tiles already claimed by another queued wonder.
 */
function onHeldTile(view: PlayerView, city: CityView, item: ProductionItem, orders: Order[]): ProductionItem {
  if (item.kind !== 'Wonder' || !city.detail) return item;
  const available = availableWonderSites(city.detail, city.id, item.building, 'build', orders).map((s) => s.option);
  const pool = available.length ? available : city.detail.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === item.building);
  const picked = siteOption(pool, () => false, city.detail.producing, view);
  if (!picked || picked.item.kind !== 'Wonder') return item;
  if (heldProgress(picked, city.detail.producing) > 0) return picked.item;
  if (prefersWaterSite(item.building) && tileBordersWater(view, picked.item.tile)) return picked.item;
  return item;
}

function citySuggestion(ctx: AdvisorContext, city: CityView, order?: Extract<Order, { type: 'SetProduction' | 'SetProductionQueue' }>, refused = false): Suggestion {
  const planned = order?.type === 'SetProduction' ? order.item : order?.queue[0];
  const item = planned && onHeldTile(ctx.view, city, planned, ctx.orders);
  const upgradeWalls = item?.kind === 'Building' && item.building === 'UpgradeWalls';
  const repairsWalls = city.walls && item?.kind === 'Building' && item.building === 'Walls';
  const name = item && (upgradeWalls ? wallsUpgradeName(city.walls_upgrades ?? 0, itemName({ kind: 'Building', building: 'Walls' }, factionOf(ctx.view))) : itemName(item, factionOf(ctx.view)));
  const opt = item ? city.detail?.options.find((o) => itemKey(o.item) === itemKey(item)) : undefined;
  const isRepair = item?.kind === 'Improvement' && !!opt?.improvement?.repair;
  const wonder = item?.kind === 'Wonder' ? item : null;
  const soldier = item?.kind === 'Unit' && item.unit !== 'Settler' && item.unit !== 'Scout';
  const placing = !!wonder && ctx.placingBuild?.city === city.id && ctx.placingBuild.building === wonder.building;
  const grow = item?.kind === 'Project' && item.project === 'Grow';
  const verb = repairsWalls ? 'Reinforce' : isRepair ? 'Repair' : 'Build';
  const press = ctx.touch ? 'Tap' : 'Click';
  const action = grow ? 'Grow' : `${verb} on ${name}`;
  const steps: AdvisorStep[] = [
    { instruction: `${press} ${city.name}.`, target: tile(city.pos) },
    { instruction: name ? `${press} ${action}.` : refused ? `Change what ${city.name} builds.` : 'Choose a unit or building to build.', target: item ? control('build', itemKey(item)) : null },
    ...(wonder ? [{ instruction: `${press} the ringed tile.`, target: tile(wonder.tile) }] : []),
  ];
  return { id: `city:${city.id}`, title: grow ? `Grow ${city.name}` : name ? `${verb} ${name} in ${city.name}` : `Choose a build in ${city.name}`,
    why: (order ? advisorWhy(order, ctx.view, city) : refused ? `The game refused your build order in ${city.name}.` : `${city.name} needs something to build.`)
      + (soldier ? ` ${cardReason(item!, factionOf(ctx.view))}` : ''),
    about: item ? { item, city: city.id, ...((isRepair || repairsWalls) && { repair: true }) } : undefined,
    current: placing ? 2 : selected(ctx, 'city', city.id) ? 1 : 0,
    steps };
}
/** The soldier the plan hires for the Celts (`hire.ts`): the camp, then its row. Nothing once that camp has an order. */
function hireSuggestion(ctx: AdvisorContext, plan: Order[] | null | undefined, skipped: readonly string[]): Suggestion | null {
  const v = ctx.view;
  for (const o of plan ?? []) {
    if (o.type !== 'HireUnit') continue;
    const site = hireSiteAt(v, o.camp), id = `hire:${tileIndex(o.camp, v.width, v.height)}`;
    if (!site || skipped.includes(id)) continue;
    const { rows, queued, refused } = hireChoices(v, site, ctx.orders, ctx.errors);
    if (queued || refused || rows.find((r) => r.option.unit === o.kind)?.reason !== null) continue;
    const city = site.capital ? v.cities.find((c) => hexEq(c.pos, site.at)) : undefined;
    const name = soldierName(o.kind), press = ctx.touch ? 'Tap' : 'Click';
    return { id, title: `Hire ${withArticle(name)}`, why: city ? `No camp can stand in your land, so ${city.name} hires soldiers for Gold.` : 'Your cities don’t train soldiers. Barbarian camps hire them out for Gold.',
      steps: [city ? openCityStep(v, ctx.touch, ctx.selection ?? null, city) : { instruction: `${press} the barbarian camp.`, target: tile(site.at) },
        { instruction: `${press} Hire on ${name}.`, target: control('hire', o.kind) }],
      current: selected(ctx, city ? 'city' : 'camp', city ? city.id : campId(v, site.at)) ? 1 : 0 };
  }
  return null;
}
function researchSuggestion(ctx: AdvisorContext, techs: TechId[], queue: TechId[]): Suggestion {
  const matched = techs.findIndex((tech, i) => queue[i] !== tech);
  const done = matched < 0 ? techs.length : matched;
  const industry = isIndustryMode(ctx.view);
  const names = techs.map((tech) => techName(tech, industry));
  const title = names.length > 1 ? `Queue research: ${names.join(', then ')}` : names.length ? `Research ${names[0]}` : 'Choose research';
  const steps: AdvisorStep[] = [
    { instruction: `${ctx.touch ? 'Tap' : 'Click'} Research at the top.`, key: ctx.touch ? undefined : 'T', target: control('research') },
    { instruction: names[0] ? `${ctx.touch ? 'Tap' : 'Click'} ${names[0]}.` : 'Choose a technology.', target: techs[0] ? control('tech', techs[0]) : null },
    ...techs.slice(1).map((tech): AdvisorStep => ({ instruction: `${ctx.touch ? 'Tap' : 'Click'} + on ${techName(tech, industry)} to queue it next.`, target: control('queueTech', tech) })),
  ];
  // The one its step points at, once those before it are queued.
  const firstTech = techs[matched] ?? techs[0];
  return { id: 'research', title, why: firstTech ? researchWhy({ type: 'SetResearch', tech: firstTech }, ctx.view) : RESEARCH_FALLBACK,
    about: firstTech ? { tech: firstTech } : undefined, current: ctx.techOpen ? 1 + done : 0, steps };
}
function unitSuggestion(ctx: AdvisorContext, unit: UnitView, refused: readonly Order[], order?: Order): Suggestion | null {
  // Walled-city fire destroys this unit before anyone moves: skip doomed units except for a ranged shot that still lands (#1632 item 22).
  const fire = cityFireView(ctx.view, validOrders(ctx));
  if (cityFireIsLethal(fire, unit) && order?.type !== 'RangedAttack') return null;
  const name = advisorUnitLabel(ctx.view, unit), first: AdvisorStep = { instruction: `${ctx.touch ? 'Tap' : 'Click'} your ${name}.`, target: tile(unit.pos) };
  const current = selected(ctx, 'unit', unit.id) ? 1 : 0;
  if (order?.type !== 'PromoteUnit' && closedLandOwner(fire, unit) != null) {
    const to = automaticExit(fire, unit)?.at(-1);
    if (!to || refused.some((o) => sameUnitOrder(o, { type: 'MoveUnit', unit: unit.id, to }))) return null;
    return { id: `unit:${unit.id}`, current, title: `Move your ${name} out of closed land`,
      why: 'It walks out automatically if you end the turn without orders.',
      steps: [first, { instruction: ctx.touch ? 'Tap the ringed tile twice.' : 'Right-click the ringed tile.', target: tile(to) }] };
  }
  // A refused Sleep rules out the rest advice below, but still leaves a way out above.
  if (!order && refused.some((o) => o.type === 'SleepUnit' && o.unit === unit.id)) return null;
  const site = order?.type === 'FoundCity' ? unit.pos : unit.kind === 'Settler' && (order?.type === 'MoveUnit' || order?.type === 'MoveUnitPath') ? order.to : null;
  const base = { id: `unit:${unit.id}`, current, steps: [first], about: site ? { site: { unit: unit.id, pos: site } } : undefined, why: order ? advisorWhy(order, ctx.view, undefined, unit, ctx.forecast, ctx.orders, ctx.errors) : UNIT_ORDER_FALLBACK };
  const canFortify = canUnitFortify(ctx.view, unit);
  const idleAction = canFortify ? 'Fortify' : 'Sleep';
  if (!order && unit.kind === 'Settler') return { ...base, title: `Move your ${name} to a city site`, why: 'A Settler founds a new city, and more cities grow your empire.',
    steps: [first, { instruction: `Move your ${name} to a safe city site and found a city there. If the map marks a Best spot, try that first.`, target: null }] };
  if (!order) return { ...base, title: `Give your ${name} an order`, steps: [first, { instruction: ctx.touch ? `Tap ${idleAction}, or move it, or tap Skip this turn.` : `Click ${idleAction}, or move it, or press Space to skip.`, target: control('fortify') }] };
  if (order.type === 'MoveUnit' || order.type === 'MoveUnitPath' || order.type === 'RangedAttack') {
    const at = order.type === 'RangedAttack' ? order.target : order.to;
    const enemy = enemyAt(ctx.view, at);
    const targetCity = ctx.view.cities.find((c) => hexEq(c.pos, at) && otherSide(ctx.view, c.owner));
    const targetLabel = targetCity?.name ?? (enemy ? `the ${unitName(ctx.view, enemy)}` : 'the ringed tile');
    const ranged = order.type === 'RangedAttack';
    if (ranged) return { ...base, title: `Attack with your ${name}`, current: !selected(ctx, 'unit', unit.id) ? 0 : ctx.mode === 'ranged' ? 2 : 1,
      steps: [first, { instruction: `${ctx.touch ? 'Tap' : 'Click'} Ranged Attack.`, key: ctx.touch ? undefined : 'R', target: control('ranged') },
        { instruction: `${ctx.touch ? 'Tap' : 'Click'} ${targetLabel}.`, target: tile(at) }] };
    const garrison = !enemy && !targetCity ? threatenedGarrison(ctx.view, unit, at) : null;
    return { ...base, title: garrison && distance(unit.pos, at) === 1 ? `Support ${garrison.name} with your ${name}` : `${ranged || enemy || targetCity ? 'Attack' : 'Move'} with your ${name}`,
      steps: [first, { instruction: garrison
        // A tap on a tile that holds your own unit selects it; Move or attack makes the tap an order.
        ? ctx.touch ? `Tap ${unit.military && attacksInMelee(unit.kind) ? 'Move or attack' : 'Move'}, then tap ${garrison.name}.` : `Right-click ${garrison.name}. On a trackpad, click with two fingers.`
        : ctx.touch ? `Tap ${targetLabel}, then tap it again.` : `Right-click ${targetLabel}. On a trackpad, click with two fingers.`, target: tile(at) }] };
  }
  const actions: Partial<Record<Order['type'], { title: string; instruction: string; key?: string; target: AdvisorTarget }>> = {
    SleepUnit: { title: canFortify ? `Fortify your ${name}` : `Put your ${name} to sleep`, instruction: `${ctx.touch ? 'Tap' : 'Click'} ${idleAction}.`, key: 'F', target: control('fortify') },
    FoundCity: { title: 'Found a new city', instruction: `${ctx.touch ? 'Tap' : 'Click'} Found City.`, key: 'B', target: control('found') },
    Pillage: { title: `Pillage with your ${name}`, instruction: `${ctx.touch ? 'Tap' : 'Click'} Pillage.`, key: 'Shift+P', target: control('pillage') },
    PromoteUnit: order.type === 'PromoteUnit' ? { title: `Promote your ${name}`, instruction: `${ctx.touch ? 'Tap' : 'Click'} ${perkName(order.perk)} in the promotion picker.`, target: control('promote', order.perk) } : undefined,
    SetAutomation: order.type === 'SetAutomation' && order.automation === 'Explore' ? { title: `Explore with your ${name}`, instruction: `${ctx.touch ? 'Tap' : 'Click'} Auto-explore.`, key: 'E', target: control('explore') } : undefined,
  };
  const action = actions[order.type];
  return action ? { ...base, title: action.title, steps: [first, { instruction: action.instruction, key: ctx.touch ? undefined : action.key, target: action.target }] } : null;
}

/** The early lesson on winning: the target, the hold, the last turn and the ways to score. */
export function howToWin(v: PlayerView): Suggestion {
  const mine = v.standings.find((s) => s.team === v.team);
  const target = mine?.target ?? 10, team = (mine?.members.length ?? 1) > 1 ? ' with your team' : '';
  return { id: 'howToWin', title: 'How to win', current: 0, acknowledge: true,
    why: `Fight a rival and get ${target} victory points (VP)${team}. Once you have done both, keep the VP for ${HOLD_TURNS} turns to win. If nobody does by turn ${effectiveTurnLimit(v.turn_limit)}, the most VP wins, among teams that have fought a rival. You have fought once you deal or take damage in a battle with one.`,
    steps: [{ instruction: missionsOpen(v) ? 'Missions and rival capitals score VP. “See all” opens your mission tree.' : 'Rival capitals score VP now. Missions open in the Classical Age.', target: control('missionTree') }] };
}

/** The plan predates this turn's orders: whether they leave too little for a build it picked, or something else needs its materials. */
function lacksMaterials(ctx: AdvisorContext, id: number, item: ProductionItem | undefined): boolean {
  const { view: v } = ctx, orders = validOrders(ctx), city = item ? v.cities.find((c) => c.id === id) : undefined;
  return !!city && !!cityAdvised(v, city, pendingSpend(v, orders)).detail?.options.find((o) => itemKey(o.item) === itemKey(item!))?.resource_blocker;
}

/** A new era's most useful choices, read from the AI's plan and the view's own unlocks. */
function newEraSuggestion(ctx: AdvisorContext, plan: Order[] | null): Suggestion | null {
  const { view: v, eraUp } = ctx;
  if (!eraUp || eraUp.era <= 1 || eraUp.era !== v.research.era + 1) return null;
  const eraTechs = new Set(v.research.catalog.filter((option) => option.era === v.research.era).map((option) => option.tech));
  const known = new Set(v.research.known);
  const newlyKnown = v.research.unlocks.filter((unlock) => eraTechs.has(unlock.tech) && known.has(unlock.tech)
    && (unlock.item.kind === 'Unit' || unlock.item.kind === 'Building'));
  const builds = plan?.filter((order) => {
    // A city at work for its mission is left to it.
    if ('city' in order && typeof order.city === 'number' && missionWork(v, order.city, ctx.orders)) return false;
    const item = order.type === 'SetProduction' ? order.item : order.type === 'SetProductionQueue' ? order.queue[0] : null;
    if (item && 'city' in order && typeof order.city === 'number' && lacksMaterials(ctx, order.city, item)) return false;
    return item && newlyKnown.some((unlock) => itemKey(unlock.item) === itemKey(item));
  }) ?? [];
  const build = builds[0];
  const item = build?.type === 'SetProduction' ? build.item : build?.type === 'SetProductionQueue' ? build.queue[0] : null;
  // Once the player has set that city's production, the build line would be stale: fall back to research.
  const city = build && 'city' in build && !ctx.orders.some((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === build.city)
    ? v.cities.find((c) => c.id === build.city && c.owner === v.me) : null;
  const plannedTechs = plan?.flatMap((order) => order.type === 'SetResearch' ? [order.tech]
    : order.type === 'SetResearchQueue' ? order.techs : []) ?? [];
  const industry = isIndustryMode(v);
  const tech = plannedTechs.find((planned) => eraTechs.has(planned) && !known.has(planned)
    && !refusedTechs(refusedAmong(ctx.orders, validOrders(ctx))).includes(planned)) ?? null;
  const techChoices = tech ? techCardUnlocks(v.research, tech, factionOf(v), industry) : [];
  const plannedBuilds = builds.flatMap((order) => {
    const choice = order.type === 'SetProduction' ? order.item : order.type === 'SetProductionQueue' ? order.queue[0] : null;
    return choice ? [itemName(choice, factionOf(v))] : [];
  });
  const techUnlocks = techChoices.filter((entry) => entry.kind === 'Unit' || entry.kind === 'Building').map((entry) => entry.label);
  const effect = techChoices.find((entry) => entry.kind === 'Effect')?.label;
  const names = [...new Set([...plannedBuilds, ...techUnlocks, ...newlyKnown.map((unlock) => unlock.name)])].slice(0, 3);
  const joinNames = (items: string[]) => items.length === 3 ? `${items[0]}, ${items[1]} and ${items[2]}` : items.join(' and ');
  const buildName = item ? itemName(item, factionOf(v)) : null;
  const otherNames = names.filter((name) => name !== buildName);
  const researchNames = tech ? techUnlocks.filter((name) => otherNames.includes(name)).slice(0, buildName ? 2 : 3) : [];
  const extraNames = otherNames.filter((name) => !researchNames.includes(name));
  const queue = effectiveResearchQueue(validOrders(ctx), v.research);
  const queuedTech = queue[0];
  const researchTech = tech ?? queuedTech;
  const tName = (t: TechId) => techName(t, industry);
  const verb = ctx.touch ? 'Tap' : 'Click';
  const researchStep = !researchTech ? `${verb} Research to choose a technology.`
    : queue.includes(researchTech) ? `${verb} Research to review ${tName(researchTech)}.`
      : `${verb} Research, then choose ${tName(researchTech)}.`;
  const why = buildName && city
    ? researchNames.length && extraNames.length ? `This era brings ${joinNames(names)}.`
      : `You can now build ${buildName} in ${city.name}.${researchNames.length ? ` Research ${tName(tech!)} for ${joinNames(researchNames)}.` : tech && effect ? ` Research ${tName(tech)}: ${effect}.` : extraNames.length ? ` This era also brings ${joinNames(extraNames)}.` : ''}`
    : tech && researchNames.length ? `Research ${tName(tech)} for ${joinNames(researchNames)}.${extraNames.length ? ` This era also brings ${joinNames(extraNames)}.` : ''}`
      : tech ? effect ? `Research ${tName(tech)}: ${effect}.` : `Research ${tName(tech)} next.`
        : names.length ? `This era brings ${joinNames(names)}.`
          : queuedTech ? `Your next technology is ${tName(queuedTech)}.` : `Choose a technology from the ${eraWords(v.research.era_name)}.`;
  return { id: `era:${v.me}:${eraUp.era}:${eraUp.hash}`, title: `${eraWords(v.research.era_name)}: what's new`, why,
    steps: [city && buildName ? { instruction: `${verb} ${city.name} to build ${buildName}.`, target: tile(city.pos) }
      : { instruction: researchStep, target: control('research') }],
    current: 0, acknowledge: true };
}

/** The report names the turn just resolved; its view has already advanced. */
export function eraEntryFromReport(report: Pick<TurnReport, 'turn' | 'events' | 'hash'> | null, view: PlayerView, seat: number,
  history: readonly Pick<TurnReport, 'turn' | 'events' | 'hash'>[] = []): AdvisorContext['eraUp'] {
  const recent = report?.turn === view.turn - 1 ? [report] : [];
  for (const resolved of [...history, ...recent].reverse()) {
    if (resolved.turn >= view.turn) continue;
    const entry = resolved.events[seat]?.flatMap((event) => event.type === 'EraEntered' && event.player === view.me
      && event.era === view.research.era + 1 ? [{ era: event.era, hash: resolved.hash }] : []).at(-1);
    if (entry) return entry;
  }
  return undefined;
}

/** The section of the side panel that has what a step points at. */
const SECTION_OF: Partial<Record<string, SectionName>> = { race: 'Overview', coalition: 'Overview', missions: 'Overview', missionTree: 'Overview', mission: 'Overview', diplomacy: 'Diplomacy', rivalRow: 'Diplomacy', panelTrade: 'Trade', panelNews: 'Trade' };

/** Advice that can't wait: a decision that comes before the units and the cities, a city to support, and a War declared on you. */
const urgentAdvice = (s: Suggestion): boolean => /^(answer:|peacePayment$|tip:support:|tip:war:declared)/.test(s.id);

/** What to suggest now. Before the Industrial Age the panel has two sections: what needs another one waits until the panel closes, and the next suggestion has its place. */
export function advisorSuggestion(ctx: AdvisorContext, seen: readonly string[], skipped: readonly string[], practice: Practice = {}, tips: TipLog = {}, locks: LockLog = {}, missionProgress: MissionProgressLog = {}): Suggestion | null {
  const waiting: string[] = [], quiet = introducedNow(tips, ctx.view.turn);
  for (;;) {
    const s = suggest(ctx, [...seen, ...waiting], [...skipped, ...waiting], practice, tips, locks, missionProgress), target = s?.steps[s.current]?.target;
    const needs = target?.kind === 'control' ? SECTION_OF[target.name] : undefined;
    if (!s || (quiet ? urgentAdvice(s) : !needs || !ctx.sections || ctx.sections.includes(needs))) return s;
    if (waiting.includes(s.id)) return null;
    waiting.push(s.id);
  }
}

function suggest(ctx: AdvisorContext, seen: readonly string[], skipped: readonly string[], practice: Practice, tips: TipLog, locks: LockLog, missionProgress: MissionProgressLog): Suggestion | null {
  const began = ctx.view, v = missionsLaid(began, validOrders(ctx));
  ctx = { ...ctx, view: v };
  if (v.finished || v.players.find((p) => p.id === v.me)?.alive === false) return null;
  // This Turn says what threatens your last city and what can save it: a card here would cover that city (#4448).
  if (lastCitiesOccupied(v).length) return null;
  // Touch skips the welcome card and drops straight into the first live step, carrying the pan/zoom line there.
  const welcomeSeen = ctx.touch || seen.includes('welcome');
  // How to look around comes first on desktop: a player who can't move the map takes it for broken.
  // It is about the map, so it waits while Research covers it.
  const lessons = !ctx.importantOnly;
  if (lessons && v.turn === 1 && !welcomeSeen && !ctx.techOpen) return { id: 'welcome', title: 'Your advisor will guide you', why: "I'll suggest what to do each turn. Click me to ask a question.",
    detail: 'Drag the map, or use WASD or the arrow keys, to look around. Scroll to zoom.', steps: [], current: 0, acknowledge: true };
  // It names the map's controls, so it waits while Research covers them.
  // This Turn and the missions stand down while a city is open, so a card that points at them waits for it to close.
  const cityOpen = ctx.selection?.kind === 'city';
  if (lessons && v.turn > 1 && welcomeSeen && !seen.includes('report') && !ctx.techOpen && !(ctx.touch && cityOpen)) return { id: 'report', title: 'Read the Turn report', why: 'The Turn report lists battles, discoveries and failed orders.', steps: [{ instruction: ctx.touch ? ctx.sections ? 'Tap Turn report.' : 'Tap This Turn, then Turn report.' : 'Press L to open the Turn report.', key: ctx.touch ? undefined : 'L', target: null }], current: 0, acknowledge: true };
  // How to win, early, so a new player knows what VP are for.
  // It targets the Victory race on the map, so it waits while Research covers the screen.
  if (lessons && v.turn >= 3 && !v.continued_after_victory && seen.includes('report') && !seen.includes('howToWin') && !ctx.techOpen && !cityOpen) return howToWin(v);
  const rawPlan = ctx.plan === undefined ? advisorOrders(began) : ctx.plan;
  const plan = rawPlan ? rawPlan.filter((o) => !ADVISOR_SKIP_ORDERS.has(o.type)) : rawPlan;
  const orders = validOrders(ctx), refused = refusedAmong(ctx.orders, orders);
  // Situational advice comes before the routine decisions, but never interrupts a unit or panel already in hand.
  const situational = (only?: ReadonlySet<TipKind>): Suggestion | null => {
    if (ctx.techOpen || ctx.placingBuild) return null;
    const tip = strategyTip(v, tips, ctx.touch, ctx.selection, validOrders(ctx), ctx.placingTile ?? null, locks, ctx.events ?? [], plan, ctx.dealPrice, ctx.orders, only, missionProgress);
    // Clicks on a city the tip rings select its own units and aircraft first: keep the tip up until the city opens.
    // (With one of its units in hand, the step rings that unit card's Open city link instead of the tile.)
    const first = tip?.steps[0]?.target;
    const ringed = first?.kind === 'tile' ? first.hex
      : first?.kind === 'control' && first.name === 'openCity' ? v.cities.find((c) => String(c.id) === first.value)?.pos : undefined;
    const garrisonOfTarget = !!tip && tip.current === 0 && !!ctx.selection && !!ringed
      && v.cities.some((c) => c.owner === v.me && hexEq(c.pos, ringed))
      && tileCycle(v, ringed).some((c) => c.kind !== 'city' && c.kind === ctx.selection!.kind && c.id === ctx.selection!.id);
    if (tip && !skipped.includes(tip.id) && (!ctx.selection || tip.current > 0 || garrisonOfTarget)) return tip;
    return null;
  };
  if (ctx.importantOnly) return situational(IMPORTANT_TIPS);
  // Match SeatBar. Error indexes refer to the original orders, including any that need fixing.
  const decisions = pendingDecisions(v, ctx.orders, ctx.errors, ctx.local);
  const urgentDecision = decisions.some((d) => d.kind !== 'city' && d.kind !== 'unit' && d.kind !== 'research');
  const era = newEraSuggestion(ctx, plan);
  if (era && !seen.includes(era.id) && !ctx.techOpen && !ctx.selection && !urgentDecision) return era;
  const choice = plan?.find((o): o is Extract<Order, { type: 'SetResearch' | 'SetResearchQueue' }> => o.type === 'SetResearch' || o.type === 'SetResearchQueue');
  const queue = effectiveResearchQueue(orders, v.research);
  const planned = choice?.type === 'SetResearch' ? [choice.tech] : choice?.techs ?? [];
  // A refused choice still fills the shown queue: a click there does nothing and + adds behind it, so only a technology outside it is named.
  const stuck = refusedTechs(refused);
  const recommended = planned.filter((tech) => !stuck.includes(tech) && v.research.available.some((option) => option.tech === tech)).slice(0, stuck.length ? 1 : 3);
  const nextPick = queue.every((tech, i) => recommended[i] === tech) ? recommended[queue.length] : undefined;
  const nextTech = nextPick ?? v.research.available.find((option) => !queue.includes(option.tech))?.tech;
  if (!seen.includes('researchQueue') && !skipped.includes('researchQueue') &&
      nextTech && !stuck.length &&
      ((ctx.techOpen && queue.length === 1) || (ctx.researchQueueDrained && !researchChosen(orders, v.research)))) {
    const nextLabel = techName(nextTech, isIndustryMode(v));
    return { id: 'researchQueue', title: 'Queue your research', acknowledge: true, current: ctx.techOpen ? 1 : 0,
      why: queue.length ? (ctx.touch ? 'Queued technologies keep research moving. Tapping a later technology sets your path there; + adds it to your queue.' : 'Queued technologies keep research moving. Clicking a later technology sets your path there; Shift+click or + adds to your queue.') : 'Choose a technology to resume research.',
      steps: [{ instruction: `${ctx.touch ? 'Tap' : 'Click'} Research at the top.`, target: control('research') },
        { instruction: queue.length
          ? `${ctx.touch ? 'Tap' : 'Click'} + on ${nextLabel} to queue it next.`
          : `${ctx.touch ? 'Tap' : 'Click'} ${nextLabel} to research it next.`, target: control('queueTech', nextTech) }] };
  }
  const pendingQueue = pendingResearchQueue(orders);
  if (pendingQueue?.length && nextPick && !skipped.includes('research')) {
    return researchSuggestion(ctx, recommended, queue);
  }
  // Research is chosen but its panel is still open: closing it is the next step, since the rest of the turn is behind it.
  // Only after a choice made this turn, so opening Research later to browse isn't nagged; "Not now" dismisses it.
  // A goal answers an empty queue too, so choosing one (or clearing the queue under one) also leaves only the closing.
  const firstChosen = pendingQueue?.[0];
  const heading = !queue.length && orders.some((o) => o.type === 'SetResearchGoal' || o.type === 'SetResearchQueue') ? researchGoal(orders, v.research) : null;
  if (ctx.techOpen && (firstChosen || heading) && !skipped.includes('closeResearch') && !learned(practice, 'closeResearch')) {
    const industry = isIndustryMode(v);
    const tech = firstChosen && techName(firstChosen, industry);
    return { id: 'closeResearch', title: 'Close Research', why: heading ? `You are heading for ${techName(heading, industry)}. Your other decisions are on the map.` : tech ? `${tech} is chosen. Your other decisions are on the map.` : 'Your research is chosen. Your other decisions are on the map.',
      steps: [{ instruction: `${ctx.touch ? 'Tap' : 'Click'} Close.`, key: ctx.touch ? undefined : 'Esc', target: control('closeResearch') }], current: 0 };
  }
  // A city alarm is answered on the map: when the AI's plan supports the city, that order comes before the alarm.
  if (welcomeSeen && !ctx.techOpen && !ctx.placingBuild) {
    const support = supportSuggestion(v, tips, ctx.touch, ctx.selection, orders, plan, ctx.orders);
    if (support && !skipped.includes(support.id) && (!ctx.selection || support.current > 0)) return support;
  }
  // Not now skips the advice, but the turn button still opens the same decision.
  const { selection } = ctx;
  const { next } = nextStep(decisions, selection && (selection.kind === 'unit' || selection.kind === 'air' || selection.kind === 'city')
    ? { kind: selection.kind, id: selection.id } : null, v);
  const opens = (d: PendingDecision) => next?.kind === d.kind && (!('id' in d) || ('id' in next && next.id === d.id));
  const answerId = (d: PendingDecision) => `answer:${d.kind}:${'id' in d ? d.id : ''}`;
  const firstHandled = decisions.findIndex((d) => d.kind === 'city' || d.kind === 'unit' || d.kind === 'research' || d.kind === 'promotion');
  const unanswered = decisions.find((d, i) => (firstHandled < 0 || i < firstHandled) && opens(d) && !skipped.includes(answerId(d)));
  if (unanswered) {
    const d = unanswered, id = answerId(d);
    // The lesson uses the selected aircraft's controls even when Next goes to another plane.
    if (d.kind === 'air' && selection?.kind === 'air') {
      const discovery = discoverySuggestion(ctx, seen, skipped, practice);
      if (discovery?.id === 'airOperations' || discovery?.id === 'airHeal') return discovery;
    }
    // Once the player opened the endangered unit or completing city, stop telling them to tap Next: Treasury again.
    if (d.kind === 'treasury' && !ctx.techOpen && d.target && ctx.selection?.kind === d.target.kind && ctx.selection.id === d.target.id) {
      return null;
    }
    const offer = d.kind === 'diplomacy' ? v.diplomacy.proposals.find((p) => p.id === d.id && (p.kind ?? 'Peace') === 'Peace') : undefined, peace = !!offer;
    // Their offer is the time to learn that a city handed back can be paid for.
    if (offer && paymentFrom(v, ctx.orders) === offer.from) {
      const discovery = discoverySuggestion(ctx, seen, skipped, practice);
      if (discovery?.id === 'peacePayment') return discovery;
    }
    // Inside Research the turn's button is under the takeover: name only what is on screen, its Close.
    return { id, title: peace ? 'Answer the peace talks' : 'Answer this first', why: d.label, current: 0,
      steps: [ctx.techOpen
        ? { instruction: `${ctx.touch ? 'Tap' : 'Click'} Close to leave Research.`, key: ctx.touch ? undefined : 'Esc', target: control('closeResearch') }
        : { instruction: `${ctx.touch ? 'Tap' : 'Click'} ${ctx.turnLabel ?? d.label}.`, target: control('turn') }] };
  }
  // Everything after this is everyday advice, but for a War declared on you.
  if (introducedNow(tips, v.turn)) {
    const war = ctx.techOpen || ctx.placingBuild || ctx.selection ? null : strategyTip(v, tips, ctx.touch, null, orders, null, locks, ctx.events ?? [], plan, ctx.dealPrice, ctx.orders, undefined, missionProgress);
    return war && urgentAdvice(war) && !skipped.includes(war.id) ? war : null;
  }
  const garrison = ownUnits(v).find((u) => u.occupation_lock != null && !peaceUnderWay(v, orders, u.occupation_lock));
  if (garrison && !seen.includes('garrisonLock') && !ctx.techOpen && !ctx.selection) {
    const city = occupiedCityName(v, garrison), people = withThe(ownerName(v, garrison.occupation_lock!));
    // The fall of Constantinople settles every occupied Byzantine city at once (core `limited_wars::annex_fallen`).
    const seat = v.byzantine_capitals?.find((f) => f.player === garrison.occupation_lock)?.capital;
    const seatName = v.cities.find((c) => c.id === seat)?.name;
    const capital = seat == null ? null : `${possessiveName(people)} capital${seatName ? `, ${seatName},` : ''}`;
    const held = v.cities.find((c) => c.pos.q === garrison.pos.q && c.pos.r === garrison.pos.r);
    const canRaze = held?.detail?.captured && !held.original_capital && !held.detail.raze_blocker;
    const enemy = v.players.find((p) => p.id === garrison.occupation_lock)?.team ?? -1;
    return { id: 'garrisonLock', garrisonAt: garrison.pos, title: `Your ${unitName(v, garrison)} is garrisoning ${city}`,
      why: `You occupy ${city}, but it isn’t yours until Peace with ${people} gives it to you${capital ? ` or ${capital} falls` : ''}. Until then your garrison can’t leave or shoot. If it dies, replace it by the end of movement or the city returns to ${people}.${held?.raze_progress ? ` Finish razing it to add ${held.raze_progress[1]} population to Avenge the envoys. Peace ends the fire.` : canRaze ? ` Or select ${city} and raze it: your army is free once the city is destroyed.` : ''}`,
      steps: [held?.raze_progress && canRaze ? { instruction: held.razing ? `Keep a garrison in ${city} until it is gone.` : `Select ${city} and choose Raze.`, target: tile(held.pos) } : { instruction: canImpose(v, enemy) ? `Impose Peace on ${people} in Diplomacy and choose whether to keep ${city}.` : `Offer Peace to ${people} in Diplomacy and choose who keeps ${city}.`, target: control('diplomacy', String(enemy)) }],
      current: 0, acknowledge: true };
  }
  // Weariness is a cost no other rule explains, so say it once, when it first costs a noticeable amount.
  const tired = wearinessPercent(v);
  if (tired >= WEARY_PERCENT && !seen.includes('warWeariness') && !ctx.techOpen && !ctx.selection) {
    // Each side's weariness is on the enemy's own page: open the War that tires you most.
    const worst = [...(limitedWars(v)?.wars ?? [])].sort((a, b) => b.mine.total - a.mine.total)[0];
    return { id: 'warWeariness', title: 'Your people are tired of War',
      why: `War weariness ${isNoGoldPlayer(v) ? `makes your army eat ${tired}% more Food` : `takes ${tired}% of your cities’ Gold`}. It rises with turns, lost units and lost cities, and stops at Peace.`,
      steps: [{ instruction: `${ctx.touch ? 'Tap' : 'Click'} Diplomacy to see how tired each side is.`, target: { ...control('diplomacy', worst && String(worst.enemy))!, part: 'weariness' } as AdvisorTarget }],
      current: 0, acknowledge: true };
  }
  // Barbarian guns fire over terrain once half the empires know Steel (core `barbarians::knows_tech`): say it once,
  // the first time a unit of yours stands within their reach, rather than let the first lost unit teach it.
  const guns = !seen.includes('barbarianGuns') && !ctx.techOpen && !ctx.selection ? campGunsInReach(v) : null;
  if (guns) {
    return { id: 'barbarianGuns', title: 'Barbarian guns fire over hills',
      why: isIndustryMode(v)
        ? 'Half the empires know Indirect Fire, so barbarian guns now fire over hills and forests.'
        : 'Half the empires know Steel, so barbarian guns now fire over hills and forests.',
      steps: [{ instruction: `Keep your ${unitName(v, guns.unit)} back from the barbarians, or clear their camp.`, target: { kind: 'tile', hex: guns.at } }],
      current: 0, acknowledge: true };
  }
  const tip = welcomeSeen ? situational() : null;
  if (tip) return tip;
  if (welcomeSeen) {
    // How to look at the 3D map waits for the turn's builds, research and promotions, but not for units: some always want orders.
    const undecided = decisions.some((d) => d.kind === 'city' || d.kind === 'research' || d.kind === 'promotion');
    const discovery = discoverySuggestion(ctx, seen, undecided ? [...skipped, 'tableView'] : skipped, practice);
    if (discovery) return discovery;
  }
  const withTouchPanHint = (s: Suggestion): Suggestion => (ctx.touch && v.turn === 1
    && !orders.some((o) => o.type === 'MoveUnit' || o.type === 'MoveUnitPath')
    && !ctx.selection && !ctx.techOpen && !ctx.placingBuild && s.current === 0 && !s.detail
    ? { ...s, detail: 'Drag to move the map. Pinch to zoom.' } : s);
  // A camp's hire list is a decision of its own: nothing else speaks over it.
  if (ctx.selection?.kind === 'camp' && !ctx.techOpen) return hireSuggestion(ctx, plan, skipped);
  // Follow the screen: the open Research panel covers any map selection behind it; otherwise the selected city or unit is in hand.
  const inHand = (d: (typeof decisions)[number]) => ctx.techOpen
    ? d.kind === 'research'
    : (d.kind === 'city' || d.kind === 'unit' || d.kind === 'promotion') && ctx.selection?.kind === (d.kind === 'promotion' ? 'unit' : d.kind) && ctx.selection.id === d.id;
  for (const d of [...decisions.filter(inHand), ...decisions.filter((d) => !inHand(d))]) {
    // A governor's question is the player's to answer.
    if (d.kind === 'city' && d.asks) continue;
    if (d.kind === 'city') {
      const city = ownCities(v).find((c) => c.id === d.id);
      if (!city || city.detail?.colony || skipped.includes(`city:${d.id}`)) continue;
      // Once the player chooses a wonder, let the plan point to its tile instead of asking them to choose again.
      const wonder = !ctx.placingBuild && missionWonderTip(v, ctx.touch, ctx.selection, orders, city.id);
      if (wonder) {
        if (skipped.includes(`tip:${wonder.key}`)) continue;
        return withTouchPanHint({ id: `city:${city.id}`, title: wonder.title, why: wonder.why, steps: wonder.steps, current: wonder.current ?? 0 });
      }
      // A build this turn's orders leave too little for is left out, and so is a refused one: the city's list already has it first.
      const chosen = refusedBuild(refused, city.id);
      const advised = (item: ProductionItem | undefined) => !lacksMaterials(ctx, city.id, item) && !(item && chosen && itemKey(item) === itemKey(chosen));
      const choice = plan?.find((o): o is Extract<Order, { type: 'SetProduction' | 'SetProductionQueue' }> => (o.type === 'SetProduction' && o.city === city.id && advised(o.item))
        || (o.type === 'SetProductionQueue' && o.city === city.id && advised(o.queue[0])));
      return withTouchPanHint(citySuggestion(ctx, city, choice, !!chosen));
    }
    if (d.kind === 'research') {
      if (skipped.includes('research') || researchChosen(orders, v.research)) continue;
      return withTouchPanHint(researchSuggestion(ctx, recommended, queue));
    }
    if (d.kind === 'promotion') {
      if (skipped.includes(`promotion:${d.id}`)) continue;
      const unit = ownUnits(v).find((u) => u.id === d.id);
      if (!unit) continue;
      // A held garrison can't be clicked on the map: the turn button opens its promotion, and only while it comes first.
      if (unit.occupation_lock != null && !selected(ctx, 'unit', unit.id)) {
        if (!opens(d)) continue;
        return { id: `promotion:${unit.id}`, title: `Promote your ${unitName(v, unit)}`, why: `It can still take a promotion while garrisoning ${occupiedCityName(v, unit)}. Promoting is free.`, current: 0,
          steps: [{ instruction: `${ctx.touch ? 'Tap' : 'Click'} ${ctx.turnLabel ?? 'Promote veteran'}.`, target: control('turn') }] };
      }
      const planned = plan?.find((o) => o.type === 'PromoteUnit' && o.unit === unit.id);
      if (planned && !refused.some((o) => o.type === 'PromoteUnit' && o.unit === unit.id && planned.type === 'PromoteUnit' && o.perk === planned.perk)) {
        const suggestion = unitSuggestion(ctx, unit, refused, planned);
        // Its own id: Not now puts off the promotion, not the unit's order for the turn.
        if (suggestion) return withTouchPanHint({ ...suggestion, id: `promotion:${unit.id}` });
      }
    }
    if (d.kind === 'unit') {
      if (skipped.includes(`unit:${d.id}`)) continue;
      const unit = ownUnits(v).find((u) => u.id === d.id);
      if (!unit) continue;
      const planned = plan?.find((o) => UNIT_ACTIONS.has(o.type) && 'unit' in o && o.unit === unit.id);
      // The planner skips for reasons the card cannot show (an escort, a held-back unit), so "skip" would teach waiting.
      const choice = planned && (planned.type === 'SkipUnit' || opensWar(v, plan!, planned)
        || destinationTaken(ctx, unit, planned, orders) || refused.some((o) => sameUnitOrder(o, planned))) ? undefined : planned;
      if (learned(practice, choice ? practiceKind(choice, v) : unit.kind === 'Settler' ? null : 'move')) continue;
      const suggestion = unitSuggestion(ctx, unit, refused, choice) ?? unitSuggestion(ctx, unit, refused);
      if (suggestion) return withTouchPanHint(suggestion);
    }
  }
  const hire = ctx.techOpen || ctx.placingBuild ? null : hireSuggestion(ctx, plan, skipped);
  if (hire) return withTouchPanHint(hire);
  // Return answers a governor's open question, so it does not end the turn yet.
  if (openForgeAsk(v, orders, [], ctx.selection)) return null;
  if (!decisions.length && learned(practice, 'endTurn') && !ctx.touch &&
      !ctx.techOpen && !ctx.placingBuild && !seen.includes('commandBar')) {
    return { id: 'commandBar', title: 'Ask a question', why: 'I can answer questions about your game. The command bar finds a city or screen by name.',
      steps: [{ instruction: 'Click Ask to ask me. For the command bar, press ⌘K on Mac or Ctrl+K.', target: control('ask') }], current: 0, acknowledge: true };
  }
  if (decisions.length || learned(practice, 'endTurn') || skipped.includes('endTurn')) return null;
  const solo = ctx.humans <= 1 && !ctx.remote; // Matches the turn button's label (SeatBar).
  return { id: 'endTurn', title: solo ? 'End the turn' : 'Ready for the turn', why: ctx.paused ? 'Your orders are set. The game is paused, so the turn can’t end until someone chooses Resume.' : ctx.remote ? 'Your orders are set. The turn ends when everyone is ready or the timer runs out.' : 'Your orders are set. Every empire’s orders happen together.',
    steps: [{ instruction: `${ctx.touch ? 'Tap' : 'Click'} ${solo ? 'End turn' : 'Ready'}.`, key: ctx.touch ? undefined : 'Return', target: control('turn', 'end') }], current: 0 };
}

// Older builds rewrite the lesson log. Keep each game's switch separate, and ignore the old browser-wide opt-out.
const GAME_ADVISORS = 'legatum.game-advisors.v1', IMPORTANT_ONLY = 'legatum.game-advisors-important.v1';
function gameSwitches(store: string): Map<string, boolean> {
  try {
    const saved = JSON.parse(localGet(store) ?? '{}');
    return new Map(Object.entries(saved).filter((entry): entry is [string, boolean] => typeof entry[1] === 'boolean'));
  } catch { return new Map(); }
}

function rememberSwitch(store: string, key: string, on: boolean) {
  // Read before writing so that playing another game in a second tab doesn't lose its setting.
  const games = gameSwitches(store);
  games.delete(key);
  games.set(key, on);
  localSet(store, JSON.stringify(Object.fromEntries([...games].slice(-200))));
}

function newGameAdvisor(): boolean {
  // Browser fixtures start games before they know the generated campaign id.
  const fixture = (globalThis as { __legatumAdvisorEnabled?: boolean }).__legatumAdvisorEnabled;
  return fixture ?? (accountsEnabled() ? getAccountSnapshot().advisorEnabled : undefined) ?? true;
}

interface AdvisorPreferences { seen: string[]; practice: Practice; tips: TipLog; locks: LockLog; missions: MissionProgressLog; gameKey: string | null }
export function readAdvisorPreferences(): AdvisorPreferences {
  try {
    const raw: unknown = JSON.parse(globalThis.localStorage?.getItem(ADVISOR_KEY) ?? 'null');
    if (raw && typeof raw === 'object') {
      const p = raw as { seen?: unknown; tutorial?: unknown; practice?: unknown; tips?: unknown; locks?: unknown; missions?: unknown; gameKey?: unknown };
      return {
        practice: readPractice(p.practice),
        tips: readTips(p.tips),
        locks: readTips(p.locks),
        missions: readMissionProgress(p.missions),
        seen: Array.isArray(p.seen) ? p.seen.filter((x): x is string => typeof x === 'string') : Array.isArray(p.tutorial) ? p.tutorial.filter((x): x is string => typeof x === 'string') : [],
        gameKey: typeof p.gameKey === 'string' && p.gameKey.length > 0 ? p.gameKey : null,
      };
    }
  } catch { /* Storage may be unavailable. */ }
  return { seen: [], practice: {}, tips: {}, locks: {}, missions: {}, gameKey: null };
}
const PRACTICE_KINDS: readonly PracticeKind[] = ['move', 'fortify', 'skip', 'explore', 'endTurn', 'closeResearch'];
function readPractice(raw: unknown): Practice {
  if (!raw || typeof raw !== 'object') return {};
  const out: Partial<Record<PracticeKind, number>> = {};
  for (const kind of PRACTICE_KINDS) {
    const n = (raw as Record<string, unknown>)[kind];
    if (typeof n === 'number' && Number.isFinite(n) && n > 0) out[kind] = Math.min(Math.floor(n), PRACTICE_TURNS);
  }
  return out;
}
function readTips(raw: unknown): TipLog {
  if (!raw || typeof raw !== 'object') return {};
  return Object.fromEntries(Object.entries(raw as Record<string, unknown>).filter((e): e is [string, number] => typeof e[1] === 'number' && Number.isFinite(e[1])));
}
function readMissionProgress(raw: unknown): MissionProgressLog {
  if (!raw || typeof raw !== 'object') return {};
  const out: Record<string, MissionProgress> = {};
  for (const [key, val] of Object.entries(raw as Record<string, unknown>)) {
    if (!val || typeof val !== 'object') continue;
    const e = val as { since?: unknown; counts?: unknown; done?: unknown; turn?: unknown };
    if (typeof e.since === 'number' && Number.isFinite(e.since)
      && typeof e.done === 'number' && Number.isFinite(e.done)
      && typeof e.turn === 'number' && Number.isFinite(e.turn)
      && Array.isArray(e.counts) && e.counts.every((x): x is number => typeof x === 'number' && Number.isFinite(x))) {
      out[key] = { since: e.since, counts: e.counts, done: e.done, turn: e.turn };
    }
  }
  return out;
}
function missionProgressEqual(a: MissionProgressLog, b: MissionProgressLog): boolean {
  const keysA = Object.keys(a), keysB = Object.keys(b);
  if (keysA.length !== keysB.length) return false;
  return keysA.every((k) => {
    const x = a[k], y = b[k];
    return !!x && !!y && x.since === y.since && x.done === y.done && x.turn === y.turn
      && x.counts.length === y.counts.length && x.counts.every((v, i) => v === y.counts[i]);
  });
}
function savePreferences({ seen, practice, tips, locks, missions, gameKey }: AdvisorPreferences) {
  try { globalThis.localStorage?.setItem(ADVISOR_KEY, JSON.stringify({ seen, practice, tips, locks, missions, ...(gameKey ? { gameKey } : {}) })); } catch { /* Session state still works. */ }
}
/** Cohesive turn-tagged set so turn-scoped items can never drift out of sync with their turn. */
export type TurnScoped<T> =
  | { readonly kind: 'empty' }
  | { readonly kind: 'active'; readonly turn: number; readonly items: readonly T[] };

export const EMPTY_TURN_SCOPE: TurnScoped<never> = { kind: 'empty' };

export function itemsForTurn<T>(scope: TurnScoped<T>, turn: number): readonly T[] {
  return scope.kind === 'active' && scope.turn === turn ? scope.items : [];
}

export function addTurnItems<T>(scope: TurnScoped<T>, turn: number, items: readonly T[]): TurnScoped<T> {
  const existing = itemsForTurn(scope, turn);
  const fresh = [...new Set(items)].filter((item) => !existing.includes(item));
  if (!fresh.length) return scope.kind === 'active' && scope.turn === turn ? scope : EMPTY_TURN_SCOPE;
  return { kind: 'active', turn, items: [...existing, ...fresh] };
}

interface AdvisorState extends AdvisorPreferences {
  enabled: boolean;
  /** In this game he speaks only when something important looks missed. */
  importantOnly: boolean;
  /** The suggestion the card shows now (null when none), so other parts of the layout can make room for it. */
  showing: string | null;
  /** The tile the active advisor step rings (so a unit card does not fill a competing button, and a tap there opens no card over the next step). */
  tileTarget: Hex | null;
  /** True while the advisor is off or must stay silent (paused, the Guide, a takeover, a celebration, no game). */
  quiet: boolean;
  /** Turn-tagged suggestions dismissed with "Not now" for the active turn. */
  turnSkipped: TurnScoped<string>;
  markSeen(id: string, turn?: number): void;
  discoveryTurn: number;
  /** Turn-tagged routines already counted this turn, so doing one twice in one turn counts once. */
  turnPractised: TurnScoped<PracticeKind>;
  /** Last turn observed in the active game session (not persisted), used to detect rewinds/restarts. */
  lastObservedTurn: number | null;
  practise(kinds: readonly PracticeKind[], turn: number): void;
  resetPractice(): void;
  /** Record a tip as shown on this turn. An earlier turn than any logged means a new game: the log starts over. */
  noteTip(key: string, turn: number): void;
  /** Observe the live game view and stable game identity (campaign or online game id) to update locks and reset per-game history on game switches. */
  observeGame(view: PlayerView, gameKey?: string | null): void;
  observeLocks(view: PlayerView): void;
  skip(id: string, turn: number): void;
  setEnabled(enabled: boolean): void;
  setImportantOnly(on: boolean): void;
}

/** True when `turn` / `gameKey` belongs to a different or rewound game than the advisor store's current per-game history. */
export function isNewGameScope(
  s: Pick<AdvisorState, 'gameKey' | 'lastObservedTurn' | 'discoveryTurn' | 'tips'>,
  turn: number,
  gameKey?: string | null,
): boolean {
  const normalizedKey = gameKey && gameKey.length > 0 ? gameKey : null;
  const switchedGame = gameKey !== undefined && s.gameKey !== null && s.gameKey !== normalizedKey;
  const tipsAhead = effectiveTipLog(s.tips, turn) !== s.tips;
  const turnRegressed = (s.lastObservedTurn !== null && turn < s.lastObservedTurn) || s.discoveryTurn > turn || tipsAhead;
  return switchedGame || turnRegressed;
}

function observeGameState(s: AdvisorState, view: PlayerView, gameKey?: string | null): AdvisorState {
  const normalizedKey = gameKey && gameKey.length > 0 ? gameKey : null;
  // observeLocks omits the key. An online game waiting for its id explicitly passes null.
  const nextGameKey = gameKey === undefined ? s.gameKey : normalizedKey;
  const switchedGame = gameKey !== undefined && s.gameKey !== null && s.gameKey !== normalizedKey;
  const newGame = isNewGameScope(s, view.turn, gameKey);
  const turnRegressed = newGame && !switchedGame;
  const locks: Record<string, number> = {};
  for (const unit of view.units) {
    if (unit.owner !== view.me || unit.occupation_lock == null) continue;
    const key = `${unit.id}:${unit.occupation_lock}`;
    const since = switchedGame ? undefined : s.locks[key];
    locks[key] = since !== undefined && since <= view.turn ? since : view.turn;
  }
  const locksChanged = Object.keys(locks).length !== Object.keys(s.locks).length
    || Object.entries(locks).some(([key, since]) => s.locks[key] !== since);
  const missions: Record<string, MissionProgress> = {};
  for (const m of view.missions ?? []) {
    if (m.player !== view.me || m.status !== 'active' || !m.deeds?.length) continue;
    const key = `${m.chapter}-${m.route}`;
    const since = m.since ?? view.turn;
    const counts = m.deeds.map(deedProgressValue);
    const done = m.deeds.reduce((mask, d, i) => (d.done ? mask | (1 << i) : mask), 0);
    const prior = switchedGame ? undefined : s.missions[key];
    if (prior && prior.since === since && prior.turn <= view.turn && prior.counts.length === counts.length) {
      const advanced = ((done & ~prior.done) !== 0) || counts.some((c, i) => c > prior.counts[i]!);
      missions[key] = {
        since,
        counts,
        done,
        turn: advanced ? view.turn : prior.turn,
      };
    } else {
      const untouched = m.deeds.every((d) => !d.done && d.have <= 0 && (d.total?.[0] ?? 0) <= 0);
      missions[key] = {
        since,
        counts,
        done,
        turn: untouched && m.since !== undefined && m.since <= view.turn ? m.since : view.turn,
      };
    }
  }
  const missionsChanged = !missionProgressEqual(s.missions, missions);
  const nextTips = switchedGame
    ? (Object.keys(s.tips).length ? {} : s.tips)
    : turnRegressed
      ? effectiveTipLog(s.tips, view.turn)
      : s.tips;
  const tipsChanged = nextTips !== s.tips;
  const gameKeyChanged = nextGameKey !== s.gameKey;
  let { enabled, importantOnly } = s;
  if (gameKey !== undefined && (gameKeyChanged || s.lastObservedTurn === null)) {
    const waitingForId = s.gameKey === null && s.lastObservedTurn !== null && nextGameKey?.startsWith('online:');
    const saved = nextGameKey ? gameSwitches(GAME_ADVISORS).get(nextGameKey) : undefined;
    enabled = saved ?? (waitingForId ? s.enabled : newGameAdvisor());
    if (nextGameKey && saved === undefined) rememberSwitch(GAME_ADVISORS, nextGameKey, enabled);
    const chosen = nextGameKey ? gameSwitches(IMPORTANT_ONLY).get(nextGameKey) : undefined;
    importantOnly = chosen ?? (waitingForId ? s.importantOnly : false);
    if (nextGameKey && importantOnly && chosen === undefined) rememberSwitch(IMPORTANT_ONLY, nextGameKey, true);
  }
  const nextDiscoveryTurn = newGame ? -1 : s.discoveryTurn;
  const nextTurnSkipped = newGame ? EMPTY_TURN_SCOPE : s.turnSkipped;
  const nextTurnPractised = newGame ? EMPTY_TURN_SCOPE : s.turnPractised;
  const sessionChanged = gameKeyChanged || s.lastObservedTurn !== view.turn
    || nextDiscoveryTurn !== s.discoveryTurn || nextTurnSkipped !== s.turnSkipped || nextTurnPractised !== s.turnPractised;
  if (!locksChanged && !missionsChanged && !tipsChanged && !sessionChanged) return s;
  const next: AdvisorState = {
    ...s,
    locks: locksChanged ? locks : s.locks,
    missions: missionsChanged ? missions : s.missions,
    tips: nextTips,
    gameKey: nextGameKey,
    enabled,
    importantOnly,
    discoveryTurn: nextDiscoveryTurn,
    turnSkipped: nextTurnSkipped,
    turnPractised: nextTurnPractised,
    lastObservedTurn: view.turn,
  };
  if (locksChanged || missionsChanged || tipsChanged || gameKeyChanged) savePreferences(next);
  return next;
}

/** The advisor's card is on the screen: its step, or its own button, is the screen's main action. */
export const useAdvisorCardOpen = (): boolean => useAdvisor((s) => !s.quiet && s.showing !== null);

export const useAdvisor = create<AdvisorState>((set) => ({
  ...readAdvisorPreferences(),
  enabled: true,
  importantOnly: false,
  showing: null,
  tileTarget: null,
  quiet: true,
  discoveryTurn: -1,
  turnSkipped: EMPTY_TURN_SCOPE,
  turnPractised: EMPTY_TURN_SCOPE,
  lastObservedTurn: null,
  practise: (kinds, turn) => set((s) => {
    const done = itemsForTurn(s.turnPractised, turn);
    const fresh = [...new Set(kinds)].filter((k) => !done.includes(k));
    if (!fresh.length) return s;
    const practice = { ...s.practice };
    for (const k of fresh) practice[k] = Math.min((practice[k] ?? 0) + 1, PRACTICE_TURNS);
    const next = { ...s, practice, turnPractised: addTurnItems(s.turnPractised, turn, fresh) };
    savePreferences(next);
    return next;
  }),
  markSeen: (id, turn) => set((s) => {
    if (s.seen.includes(id)) return s;
    const next = {
      ...s,
      seen: [...s.seen, id],
      discoveryTurn: turn !== undefined && DISCOVERY_IDS.some((known) => known === id) ? turn : s.discoveryTurn,
    };
    savePreferences(next);
    return next;
  }),
  skip: (id, turn) => set((s) => ({ turnSkipped: addTurnItems(s.turnSkipped, turn, [id]) })),
  noteTip: (key, turn) => set((s) => {
    if (s.tips[key] === turn) return s;
    const log = effectiveTipLog(s.tips, turn);
    const newGame = log !== s.tips;
    const count = `#${tipKind(key)}`;
    const next = {
      ...s,
      tips: { ...log, [key]: turn, [count]: (log[count] ?? 0) + 1 },
      discoveryTurn: newGame && s.discoveryTurn > turn ? -1 : s.discoveryTurn,
    };
    savePreferences(next);
    return next;
  }),
  observeGame: (view, gameKey) => set((s) => observeGameState(s, view, gameKey)),
  observeLocks: (view) => set((s) => observeGameState(s, view)),
  resetPractice: () => set((s) => { const next = { ...s, practice: {}, turnPractised: EMPTY_TURN_SCOPE }; savePreferences(next); return next; }),
  setEnabled: (enabled) => set((s) => {
    if (s.gameKey) rememberSwitch(GAME_ADVISORS, s.gameKey, enabled);
    return { enabled };
  }),
  setImportantOnly: (importantOnly) => set((s) => {
    if (s.gameKey) rememberSwitch(IMPORTANT_ONLY, s.gameKey, importantOnly);
    if (!importantOnly || s.seen.includes('welcome')) return { importantOnly };
    // Chosen on the welcome itself: it is answered, and Return goes back to the turn.
    const next = { ...s, importantOnly, seen: [...s.seen, 'welcome'] };
    savePreferences(next);
    return next;
  }),
}));
