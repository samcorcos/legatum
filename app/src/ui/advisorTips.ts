/**
 * Situational advice: a short reason drawn from what this seat can see, then what to do about it (user, 2026-11-25:
 * "you should think about building up your army or you might get attacked", "build a city to get iron", "purchase a
 * tile to get iron"). The failure mode is repetitive advice, so every tip is rationed: one key per situation, a
 * cooldown per key, a gap between any two tips, and a tip shows only while its situation still holds.
 */
import { canTrade, howToGet } from '../market';
import { distance, hexAt, hexEq, neighbors, tileIndex } from '../hex';
import { siteBlocker } from '../settlement';
import { attacksInMelee, availableToPlayer, BUILDING_KINDS, UNIT_KINDS, buildingStatsFor, builtInSiege, costYield, hasBuilding, isNoGoldPlayer, itemKey, itemName, sameItem, techName, UNIT_STATS, unitClass, wallLevelLabel } from '../data';
import { siegeTier } from '../combat';
import { airState, airUpgrades, guardRange } from '../airWing';
import { cityFireView, cityFireIsLethal, upgradeSaves } from '../cityFire';
import { LOW_DEPOSIT_TURNS, STRATEGIC_RESOURCES, itemCosts, withArticle, withThe } from '../resources';
import { SMALL_COST, amountOf, freeStock, materialShortage } from '../stockpile';
import { siegeBlocker, upgradeCheck, upgradePrice } from './UnitImprovements';
import { mayAdviseBuying, pendingSpend, purchasePreviews, siegeCosts, viewAdvised } from './productionPurchases';
import { effectiveProduction, effectiveResearchQueue, isPurchase, pendingAirOrder, productionQueue, productionYields } from '../orders';
import { refusedAmong, refusedBuild, refusedTechs, withoutRefusedBuilds } from './advisorHeld';
import { isExploring } from '../automation';
import { clicksTo, clicksToCity, tileCycle } from '../map/tileCycle';
import { empireOfPlayer, empireTitle, headNameIfMet, isTeamAlive, unmetTeam } from '../empires';
import { pluralName, upperFirst, verbFor } from '../plural';
import { isBarbarian, ownerName } from '../barbarians';
import { atWar, isThreat, relationKindOf, relationWith, unqueuedTeams } from '../diplomacy';
import { captureForecast, citiesUnderAttack, forceText } from '../siege';
import type { BuildingKind, CityView, Event, Hex, ManufacturedGood, Order, PlayerView, ProductionItem, ProductionOption, Resource, TeamId, TeamStanding, TechId, TreatyKind, UnitKind, UnitView } from '../types';
import type { AdvisorStep, Suggestion } from './advisorModel';
import { goldForCity, queuedBuy } from '../buyCity';
import { freeGold } from '../deals';
import { campId, hireChoices, soldierName } from '../hire';
import { allianceCost, coalitionLine, coalitionTarget, DECLARE_AND_JOIN, joinButtonLabel } from '../rivalWin';
import { strongerRivalClose, teamArmy } from '../rivalArmies';
import { razeStep } from '../razeOrders';
import { missionDecision } from '../turnFlow';
import { plannedGrowth } from '../citiesOverview';
import { foodComing, foodHelp, foodHelpFull } from './foodHelp';
import { RECIPES, ammoniaPlant, isIndustryMode } from '../industry';
import { thousands } from '../score';
import { canImpose, imposeButtons, isOccupied, settlementFront } from '../limitedWars';
import { foodEaten } from '../provinces';
import { goalRow } from '../goalActionModel';
import { allDone, chosenMissionBuild, cityOf, deedToStart, deedsLeft, demandWords, missionAt, missionSummary, orList, pursuingGift, savingFor, savingWarning, targetWords, wonderToChoose, type MissionNode } from '../missions/model';

/** A build a tip may name: one short of a material, or a unit with no room, can't start or be bought now. Ask it of `viewAdvised`, which counts this turn's orders. */
const canStart = (o: ProductionOption) => !o.resource_blocker && !o.no_room;

/**
 * Turns before a tip of the same kind may show again (and only if its situation still holds). Each repeat of a kind
 * doubles its wait, so advice the player chose not to follow fades instead of nagging.
 */
export const TIP_COOLDOWN = { mission: 25, missionWonder: 10, missionDeed: 10, missionRest: 25, border: 10, army: 25, war: 30, airDefense: 25, heal: 15, food: 20, growth: 20, resource: 20, gold: 20, buy: 20, upgrade: 20, offer: 1, garrison: 25, defender: 20, siege: 25, peace: 25, ally: 25, aid: 20, support: 0 } as const;
/** Turns between any two different tips, so advice never piles up. (An enemy army at a city is This Turn's alarm, not a tip.) */
export const TIP_GAP = 4;
/** Turn last shown, per tip key; `#<kind>` counts how often that kind has shown this game. */
export type TipLog = Readonly<Record<string, number>>;
/** First turn this browser saw each unit locked against a rival, keyed by unit and rival id. */
export type LockLog = Readonly<Record<string, number>>;
export const tipKind = (key: string) => key.split(':')[0];
export type TipKind = keyof typeof TIP_COOLDOWN;
/**
 * What “Only important tips” still says (#5279): a problem or an opening the player could miss. Advice on how to play
 * well stays out, and so does what This Turn or a unit's card already shows.
 */
export const IMPORTANT_TIPS: ReadonlySet<TipKind> = new Set(['border', 'war', 'army', 'airDefense', 'siege', 'food', 'growth', 'resource', 'gold', 'mission', 'missionWonder', 'missionDeed']);
/** Explicit rationing decision for a tip on a given turn. */
export type TipRationState =
  | { readonly status: 'active-this-turn' }
  | { readonly status: 'ready' }
  | { readonly status: 'cooling-down'; readonly untilTurn: number }
  | { readonly status: 'gap-blocked'; readonly untilTurn: number };

/** A log containing entries from a later turn than `turn` belongs to a previous game and starts clean. */
export function effectiveTipLog(saved: TipLog, turn: number): TipLog {
  return Object.entries(saved).some(([k, t]) => !k.startsWith('#') && t > turn) ? {} : saved;
}

/** What introduces the Empire view and the side panel's sections (`empireIntro.ts`). Logged as shown, but no advice: the next tip need not wait for it. */
export const EMPIRE_INTRO = 'moment:empire', SECTIONS_INTRO = 'moment:sections';

/** Whether he introduced one of them this turn. His everyday advice waits for the next turn then, so that no card covers what he has just shown. */
export const introducedNow = (saved: TipLog, turn: number): boolean => { const log = effectiveTipLog(saved, turn); return log[EMPIRE_INTRO] === turn || log[SECTIONS_INTRO] === turn; };

/** Determine whether a tip is already showing this turn, ready, on kind cooldown, or waiting on the inter-tip gap. */
export function tipRationState(log: TipLog, key: string, kind: TipKind, turn: number): TipRationState {
  if (log[key] === turn) return { status: 'active-this-turn' };
  const shown = Object.entries(log).filter(([k]) => !k.startsWith('#'));
  const lastOfKind = Math.max(-Infinity, ...shown.filter(([k]) => tipKind(k) === kind).map(([, t]) => t));
  const wait = TIP_COOLDOWN[kind] * 2 ** Math.max(0, (log[`#${kind}`] ?? 0) - 1);
  if (turn - lastOfKind < wait) return { status: 'cooling-down', untilTurn: lastOfKind + wait };
  const lastOther = Math.max(-Infinity, ...shown.filter(([k]) => k !== key && k !== EMPIRE_INTRO && k !== SECTIONS_INTRO).map(([, t]) => t));
  if (turn - lastOther < TIP_GAP) return { status: 'gap-blocked', untilTurn: lastOther + TIP_GAP };
  return { status: 'ready' };
}
interface Tip { key: string; kind: TipKind; title: string; why: string; detail?: string; steps: AdvisorStep[]; current?: number; keepClear?: Hex[] }

const ownCities = (v: PlayerView) => v.cities.filter((c) => c.owner === v.me);
// You may order a build in a province's city. A colony takes none.
const buildCities = (v: PlayerView) => ownCities(v).filter((c) => !c.detail?.colony && !isOccupied(c));
const rivalTeam = (v: PlayerView, owner: number) => v.players.find((p) => p.id === owner)?.team !== v.team;
/** Military and not a Scout: a Scout alone can't take a healthy city or hold one off. */
const isCombat = (u: UnitView | UnitKind) => (typeof u === 'string' ? UNIT_STATS[u].military && u !== 'Scout' : u.military && u.kind !== 'Scout');
/** Rival soldiers at Peace within this many tiles of an open city raise the border warning (#5246). */
export const BORDER_WARNING_RANGE = 2;
/** Friendly combat units within this many tiles can move into an exposed city as the cheapest defence. */
const BORDER_MOVE_RANGE = 4;
/** Whether `city` has standing or unfinished Walls protecting it (not breached; #5230). */
const hasWalls = (c: CityView): boolean => (c.walls && !c.walls_breached) || (c.walls_hp ?? 0) > 0 || !!c.constantinople_walls;
/** Whether this faction can build Walls at all (the Mongols never build Walls). */
const factionCanHaveWalls = (v: PlayerView): boolean => {
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  return !faction || availableToPlayer(faction, { kind: 'Building', building: 'Walls' }, isIndustryMode(v));
};
/** Whether this player can build Walls now (faction allows them and Masonry is known). */
const canBuildWalls = (v: PlayerView): boolean => factionCanHaveWalls(v) && v.research.known.includes('Masonry');
/** An empire that declared War on, or joined a War against, the player's team in `events`. */
function incomingWar(v: PlayerView, events: readonly Event[]): { team: TeamId; joined: boolean } | null {
  for (const e of events) {
    if (e.type === 'WarDeclared' && [e.relation.a, e.relation.b].includes(v.team)
      && !e.relation.declarers.includes(v.team) && e.relation.declarers.length > 0) {
      return { team: e.relation.declarers[0]!, joined: false };
    }
    if (e.type === 'WarJoined' && e.team !== v.team && [e.relation.a, e.relation.b].includes(v.team)) {
      return { team: e.team, joined: true };
    }
  }
  return null;
}
const nearest = <T extends { pos: Hex }>(items: T[], at: Hex) => [...items].sort((a, b) => distance(a.pos, at) - distance(b.pos, at))[0];
const click = (touch: boolean) => (touch ? 'Tap' : 'Click');

/**
 * The step that opens a city by clicking its tile. Clicks on a tile select its own units and aircraft before the city
 * (`tileCycle`). With one of its units in hand (mouse), the unit card's "Open city" link opens it in one click, so the
 * step rings that link; otherwise (an aircraft, or a touch screen) it counts the clicks still needed.
 */
export function openCityStep(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, city: CityView): AdvisorStep {
  const n = selection ? clicksToCity(v, city.pos, selection) : 0;
  const onTile = n > 0 && tileCycle(v, city.pos).some((c) => c.kind === selection!.kind && c.id === selection!.id);
  if (onTile && !touch && selection!.kind === 'unit') return { instruction: 'Click Open city.', target: { kind: 'control', name: 'openCity', value: String(city.id) } };
  const instruction = !onTile ? `${click(touch)} ${city.name}.`
    : n === 1 ? `${click(touch)} ${city.name} again to open it.` : `${click(touch)} ${city.name} ${n} more times to open it.`;
  return { instruction, target: tile(city.pos) };
}
const tile = (hex: Hex) => ({ kind: 'tile' as const, hex });

/** Open the city, then act in it. */
const cityBuildSteps = (selection: { kind: string; id: number } | null, city: CityView, openStep: AdvisorStep, actionStep: AdvisorStep): Pick<Tip, 'steps' | 'current'> =>
  ({ current: selection?.kind === 'city' && selection.id === city.id ? 1 : 0, steps: [openStep, actionStep] });

/**
 * For the Celts, whose cities train no soldiers: the soldier to hire now at the free place nearest `near`, and the steps to it
 * (the camp, or the capital standing in for one, then its row). `wanted`: the one to name if it can be hired, else the strongest.
 */
export function hireSteps(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, near: Hex, orders: readonly Order[], wanted?: UnitKind): (Pick<Tip, 'steps'> & { current: number; unit: UnitKind; at: Hex; city?: CityView }) | null {
  const strength = (kind: UnitKind) => Math.max(UNIT_STATS[kind].strength, UNIT_STATS[kind].ranged);
  for (const site of [...v.hire?.sites ?? []].sort((a, b) => distance(a.at, near) - distance(b.at, near))) {
    const { rows, queued } = hireChoices(v, site, orders), open = queued ? [] : rows.filter((r) => !r.reason).map((r) => r.option.unit);
    const unit = open.find((kind) => kind === wanted) ?? [...open].sort((a, b) => strength(b) - strength(a))[0];
    if (!unit) continue;
    const city = site.capital ? v.cities.find((c) => hexEq(c.pos, site.at)) : undefined;
    const there = city ? { kind: 'city', id: city.id } : { kind: 'camp', id: campId(v, site.at) };
    return { unit, at: site.at, city, current: selection?.kind === there.kind && selection.id === there.id ? 1 : 0,
      steps: [city ? openCityStep(v, touch, selection, city) : { instruction: `${click(touch)} the barbarian camp.`, target: tile(site.at) },
        { instruction: `${click(touch)} Hire on ${soldierName(unit)}.`, target: { kind: 'control', name: 'hire', value: unit } }] };
  }
  return null;
}
const plannedHire = (plan: readonly Order[] | null): UnitKind | undefined => plan?.find((o) => o.type === 'HireUnit')?.kind;
/** How the Celts defend `city`: hire a soldier, else build Walls, else move a unit there. */
function celticDefense(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, city: CityView, orders: readonly Order[], plan: readonly Order[] | null): Pick<Tip, 'steps' | 'current'> {
  const hire = hireSteps(v, touch, selection, city.pos, orders, plannedHire(plan));
  if (hire) return { steps: hire.steps, current: hire.current };
  const walls = city.detail?.options.find((o) => o.item.kind === 'Building' && o.item.building === 'Walls' && canStart(o))?.item;
  return walls ? cityBuildSteps(selection, city, openCityStep(v, touch, selection, city), { instruction: 'Build Walls.', target: { kind: 'control', name: 'build', value: itemKey(walls) } })
    : { steps: [{ instruction: `Move a military unit to ${city.name}.`, target: tile(city.pos) }], current: 0 };
}

/**
 * At Peace, a visible rival combat soldier stands within 2 tiles of an own city with no Walls (standing or unfinished)
 * and no defender inside (#5246). States only visible facts — never reveals AI war plans — and points at the cheapest
 * available defence: move a nearby soldier in, build/hire/buy a defender, build Walls, or research Masonry.
 */
function borderTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[], plan: readonly Order[] | null): Tip | null {
  const peaceSoldiers = v.units.filter((u) => isCombat(u) && unitClass(u.kind) !== 'Air' && u.hp > 0
    && !isBarbarian(u.owner) && relationKindOf(v, u.owner) === 'Peace');
  if (!peaceSoldiers.length) return null;
  const alarmed = new Set(citiesUnderAttack(v, null).map((a) => a.cityId));
  const teamOf = (owner: number) => v.players.find((p) => p.id === owner)?.team;
  const defends = (item: ProductionItem) => (item.kind === 'Unit' && isCombat(item.unit) && unitClass(item.unit) !== 'Air')
    || (item.kind === 'Building' && item.building === 'Walls');
  const candidates = buildCities(v)
    .filter((city) => city.occupation_lock == null && !alarmed.has(city.id) && !hasWalls(city))
    .filter((city) => !v.units.some((u) => isCombat(u) && u.hp > 0 && teamOf(u.owner) === v.team && hexEq(u.pos, city.pos)))
    // The player already acted to defend this city on this turn.
    .filter((city) => !orders.some((o) =>
      ((o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && hexEq(o.to, city.pos)
        && v.units.some((u) => u.id === o.unit && u.owner === v.me && isCombat(u)))
      || (o.type === 'BuyItem' && o.city === city.id && defends(o.item))
      || (o.type === 'SetProduction' && o.city === city.id && defends(o.item))
      || (o.type === 'SetProductionQueue' && o.city === city.id && !!o.queue[0] && defends(o.queue[0]))))
    .map((city) => {
      const near = peaceSoldiers.filter((u) => distance(u.pos, city.pos) <= BORDER_WARNING_RANGE)
        .sort((a, b) => distance(a.pos, city.pos) - distance(b.pos, city.pos) || a.id - b.id);
      return { city, near, minDist: near[0] ? distance(near[0].pos, city.pos) : Infinity };
    })
    .filter((entry) => entry.near.length > 0)
    .sort((a, b) => a.minDist - b.minDist || b.near.length - a.near.length || a.city.id - b.city.id);

  const faction = v.players.find((p) => p.id === v.me)?.faction;
  const ownerFaction = (id: number) => v.players.find((p) => p.id === id)?.faction;
  const cities = ownCities(v);

  for (const { city, near } of candidates) {
    const first = near[0]!;
    const owners = [...new Set(near.map((u) => u.owner))];
    const singleOwner = owners.length === 1 ? owners[0]! : null;
    let who: string;
    if (near.length === 1) {
      const uName = itemName({ kind: 'Unit', unit: first.kind }, ownerFaction(first.owner));
      const ownerLabel = withThe(empireOfPlayer(v, first.owner));
      const namesOwner = uName.startsWith('Spartan ') && ownerLabel === 'Sparta';
      who = `${upperFirst(withArticle(uName))}${namesOwner ? '' : ` from ${ownerLabel}`}`;
    } else if (singleOwner !== null) {
      const force = upperFirst(forceText(near.map((u) => ({ kind: u.kind, faction: ownerFaction(u.owner) }))));
      const ownerLabel = withThe(empireOfPlayer(v, singleOwner));
      const allNamed = ownerLabel === 'Sparta' && near.every((u) => itemName({ kind: 'Unit', unit: u.kind }, ownerFaction(u.owner)).startsWith('Spartan '));
      who = allNamed ? force : `${force} from ${ownerLabel}`;
    } else {
      who = `${near.length} rival military units`;
    }
    const dists = [...new Set(near.map((u) => distance(u.pos, city.pos)))];
    const where = dists.length === 1
      ? `${dists[0]!} ${dists[0] === 1 ? 'tile' : 'tiles'} from ${city.name}`
      : `within ${BORDER_WARNING_RANGE} tiles of ${city.name}`;
    const why = `${who} ${near.length === 1 ? 'is' : 'are'} ${where}, and ${city.name} has no defender.`;
    const keepClear = [city.pos, ...near.map((u) => u.pos)];
    const key = `border:${city.id}`;

    // 1. Cheapest defence: move a nearby free own combat soldier into the city (0 Gold, 0 Production).
    const mover = v.units
      .filter((u) => u.owner === v.me && isCombat(u) && unitClass(u.kind) !== 'Air' && u.hp > 0 && u.occupation_lock == null
        && distance(u.pos, city.pos) > 0 && distance(u.pos, city.pos) <= BORDER_MOVE_RANGE
        && !cities.some((other) => other.id !== city.id && hexEq(other.pos, u.pos))
        && !held.some((o) => 'unit' in o && o.unit === u.id)
        && !cityFireIsLethal(cityFireView(v, orders), u))
      .sort((a, b) => distance(a.pos, city.pos) - distance(b.pos, city.pos) || a.id - b.id)[0];
    if (mover) {
      const mName = itemName({ kind: 'Unit', unit: mover.kind }, faction);
      return {
        key, kind: 'border', title: `Defend ${city.name}`, why, keepClear,
        current: selection?.kind === 'unit' && selection.id === mover.id ? 1 : 0,
        steps: [
          { instruction: `${click(touch)} your ${mName}.`, target: tile(mover.pos) },
          { instruction: touch ? `Tap ${attacksInMelee(mover.kind) ? 'Move or attack' : 'Move'}, then tap ${city.name}.` : `Right-click ${city.name} to move it inside.`, target: tile(city.pos) },
        ],
      };
    }

    // 2. Celts: hire a soldier at the nearest camp or capital.
    if (v.hire) {
      const hire = hireSteps(v, touch, selection, city.pos, orders, plannedHire(plan));
      if (hire) return { key, kind: 'border', title: `Defend ${city.name}`, why, keepClear, steps: hire.steps, current: hire.current };
    }

    const producing = effectiveProduction(orders, city.id, city.detail?.producing ?? null);
    const alreadyBuildingDefense = !!producing && defends(producing);
    const opts = city.detail?.options ?? [];
    const landUnits = opts.filter((o) => o.item.kind === 'Unit' && isCombat(o.item.unit) && unitClass(o.item.unit) !== 'Air');
    const buyable = !isNoGoldPlayer(v) && !held.some((o) => isPurchase(o, city.id))
      ? (() => {
        const preview = purchasePreviews(null, city, v, [...orders], []);
        return landUnits.flatMap((o) => {
          if (!mayAdviseBuying(v, city, o.item, orders)) return [];
          const cost = preview.options.get(itemKey(o.item))?.cost ?? o.buy_cost;
          return cost !== null ? [{ option: o, cost }] : [];
        }).sort((a, b) => a.cost - b.cost || a.option.cost - b.option.cost)[0] ?? null;
      })()
      : null;

    // 3. Build the fastest/cheapest combat defender in this city when not already building one.
    if (!alreadyBuildingDefense && !v.hire) {
      const plannedItem = plan?.flatMap((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id
        ? o.type === 'SetProduction' ? [o.item] : o.queue : [])
        .find((i) => i.kind === 'Unit' && isCombat(i.unit) && unitClass(i.unit) !== 'Air');
      const startableUnits = landUnits.filter(canStart).sort((a, b) => a.turns - b.turns || a.cost - b.cost);
      const pick = (plannedItem && startableUnits.find((o) => sameItem(o.item, plannedItem))) ?? startableUnits[0];
      if (pick) {
        const buyDetail = buyable && pick.turns > 1
          ? `Or buy ${withArticle(itemName(buyable.option.item, faction))} now for ${thousands(buyable.cost)} Gold.`
          : undefined;
        return {
          key, kind: 'border', title: `Defend ${city.name}`, why, keepClear,
          ...(buyDetail ? { detail: buyDetail } : {}),
          ...cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
            { instruction: `Build ${itemName(pick.item, faction)}.`, target: { kind: 'control', name: 'build', value: itemKey(pick.item) } }),
        };
      }
    }

    // 4. Buy a defender now if the city is already building a slow defender or cannot start a unit build.
    if (buyable && (!alreadyBuildingDefense || (city.detail?.turns_to_complete ?? 2) > 1)) {
      const bName = itemName(buyable.option.item, faction);
      return {
        key, kind: 'border', title: `Defend ${city.name}`, why, keepClear, detail: spendingNote(v, orders),
        ...cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
          { instruction: `${click(touch)} Buy beside ${bName} (${thousands(buyable.cost)} Gold).`, target: { kind: 'control', name: 'buyItem', value: itemKey(buyable.option.item) } }),
      };
    }

    // 5. Build Walls if Masonry is known and Walls can start.
    const wallsOpt = canBuildWalls(v) ? opts.find((o) => o.item.kind === 'Building' && o.item.building === 'Walls' && canStart(o)) : undefined;
    if (!alreadyBuildingDefense && wallsOpt) {
      return {
        key, kind: 'border', title: `Defend ${city.name}`, why, keepClear,
        ...cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
          { instruction: `Build ${itemName(wallsOpt.item, faction)}.`, target: { kind: 'control', name: 'build', value: itemKey(wallsOpt.item) } }),
      };
    }

    // 6. Research Masonry if Walls are not known yet (and faction can build Walls).
    if (factionCanHaveWalls(v) && !v.research.known.includes('Masonry')
      && v.research.current !== 'Masonry' && !v.research.queue?.includes('Masonry')
      && !effectiveResearchQueue([...orders], v.research).includes('Masonry')
      && !refusedTechs(refusedAmong(held, orders)).includes('Masonry')) {
      const masonryOpen = v.research.available.some((t) => t.tech === 'Masonry');
      const masonryLabel = techName('Masonry', isIndustryMode(v));
      const wName = itemName({ kind: 'Building', building: 'Walls' }, faction);
      return {
        key, kind: 'border', title: `Research ${masonryLabel} for ${wName}`, why, keepClear,
        steps: masonryOpen
          ? [{ instruction: `${click(touch)} Research at the top.`, target: { kind: 'control', name: 'research' } },
            { instruction: `${click(touch)} ${masonryLabel}.`, target: { kind: 'control', name: 'tech', value: 'Masonry' } }]
          : [{ instruction: `${click(touch)} Research and plan a path to ${masonryLabel}.`, target: { kind: 'control', name: 'research' } }],
      };
    }
  }
  return null;
}

function armyTip(v: PlayerView): Tip | null {
  const rival = strongerRivalClose(v);
  if (!rival) return null;
  const walls = canBuildWalls(v);
  // One key for every rival: the warning is about your army, not about who is ahead this time.
  return { key: 'army', kind: 'army', title: 'Build up your army',
    why: `Army points: ${teamArmy(v, rival.team)} for ${headNameIfMet(v, rival.team)}, ${teamArmy(v, v.team)} for you. They are close to you, and a weak army invites an attack.`,
    steps: [{ instruction: v.hire
      ? walls ? 'Hire soldiers at barbarian camps, or build Walls in your border cities.' : 'Hire soldiers at barbarian camps.'
      : walls ? 'Build military units, or Walls in your border cities.' : 'Build military units.', target: null }] };
}

function warTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, events: readonly Event[], plan: readonly Order[] | null, orders: readonly Order[]): Tip | null {
  if (armyTip(v)) return null;
  const cities = buildCities(v).filter((city) => city.occupation_lock == null);
  const alarmed = new Set(citiesUnderAttack(v, null).map((a) => a.cityId));
  const eligible = cities.filter((city) => !alarmed.has(city.id));
  const exposed = eligible.filter((city) =>
    !v.units.some((u) => isCombat(u) && v.players.some((p) => p.id === u.owner && p.team === v.team) && hexEq(u.pos, city.pos)));
  if (!eligible.length) return null;
  const war = incomingWar(v, events);
  const enemies = v.units.filter((u) => isCombat(u) && u.hp > 0 && isThreat(v, u.owner) && v.players.some((p) => p.id === u.owner && p.team !== v.team));
  const threats = exposed.flatMap((city) => enemies.filter((u) => distance(u.pos, city.pos) <= 6)
    .map((u) => ({ city, unit: u, d: distance(u.pos, city.pos) })));
  if (!war && !threats.length) return null;
  const closest = [...threats].sort((a, b) => a.d - b.d || a.city.id - b.city.id)[0];
  const city = closest?.city ?? eligible[0];
  const owner = closest?.unit.owner ?? v.players.find((p) => p.team === war?.team)?.id;
  if (!city || owner == null) return null;
  const people = isBarbarian(owner) ? 'Barbarians' : withThe(empireOfPlayer(v, owner));
  const People = upperFirst(people);
  const count = enemies.filter((u) => v.players.find((p) => p.id === u.owner)?.team === v.players.find((p) => p.id === owner)?.team
    && distance(u.pos, city.pos) <= 6).length;
  const item = plan?.flatMap((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id
    ? o.type === 'SetProduction' ? [o.item] : o.queue : []).find((i) => i.kind === 'Unit' && isCombat(i.unit));
  const build = item?.kind === 'Unit' && isCombat(item.unit) && city.detail?.options.some((o) => itemKey(o.item) === itemKey(item) && canStart(o)) ? item : null;
  const fallback = city.detail?.options.find((o) => o.item.kind === 'Unit' && isCombat(o.item.unit) && canStart(o))?.item;
  return { key: `war:${city.id}`, kind: 'war', title: closest ? `Defend ${city.name}` : war?.joined ? `${People} joined the War` : `${People} declared war`,
    why: count === 0 ? `${People} ${war?.joined ? 'joined the War against' : 'declared war on'} your team. Defend ${city.name}.`
      : `${People} ${pluralName(people) ? 'have' : 'has'} ${count} military ${count === 1 ? 'unit' : 'units'} near ${city.name}.`,
    ...v.hire ? celticDefense(v, touch, selection, city, orders, plan) : cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
      { instruction: build ? `Build ${itemName(build, v.players.find((p) => p.id === v.me)?.faction)}.` : 'Build a military unit.',
        target: build || fallback ? { kind: 'control', name: 'build', value: itemKey(build ?? fallback!) } : null }) };
}

/** Turns into a game when a War declared on your team still gets its own forecast card. */
export const EARLY_WAR_TURNS = 50;
/** Tiles from a city that count its enemies and its own units in the early-war forecast. */
export const EARLY_WAR_ENEMY_RANGE = 6, EARLY_WAR_OWN_RANGE = 3;

/**
 * An empire declared War on, or joined a War against, your team early in the game: the card names the city closest to
 * its army, forecasts what that army does if it all attacks (the city alarm's `captureForecast`, as if every unit stood
 * beside the city), and points at one defence: the AI's planned defender or Walls there, else the first unit or Walls
 * the city can start. It shows only on the turn the declaration or join arrives (even when the city alarm is already
 * up, so the player still gets the build step; #5246), and skips the tips' rationing.
 */
const earlyWarTip = (v: PlayerView, ...rest: DropFirst<Parameters<typeof warDeclared>>): Tip | null => v.turn > EARLY_WAR_TURNS ? null : warDeclared(v, ...rest);
type DropFirst<T extends unknown[]> = T extends [unknown, ...infer R] ? R : never;
/** War declared on, or joined against, the player's team last turn. `city`: the one of theirs it is about. */
export function warDeclared(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, events: readonly Event[], plan: readonly Order[] | null, orders: readonly Order[] = []): (Tip & { city: number }) | null {
  const war = incomingWar(v, events);
  if (!war) return null;
  const { team: enemy, joined } = war;
  const teamOf = (owner: number) => v.players.find((p) => p.id === owner)?.team;
  const army = v.units.filter((u) => isCombat(u) && u.hp > 0 && teamOf(u.owner) === enemy);
  // The visible army decides which city it threatens; its known cities stand in only when no army is in sight.
  const marks = army.length ? army : v.cities.filter((c) => teamOf(c.owner) === enemy);
  const reach = (city: CityView) => Math.min(Infinity, ...marks.map((m) => distance(m.pos, city.pos)));
  const city = buildCities(v).filter((c) => c.occupation_lock == null).sort((a, b) => reach(a) - reach(b) || a.id - b.id)[0];
  if (!city) return null;
  const owner = v.players.find((p) => p.team === enemy)?.id;
  if (owner == null) return null;
  const people = upperFirst(withThe(empireOfPlayer(v, owner)));
  const near = army.filter((u) => distance(u.pos, city.pos) <= EARLY_WAR_ENEMY_RANGE);
  const ring = neighbors(city.pos);
  const { forecast } = captureForecast(v, city.id, near.map((u, i) => ({ ...u, pos: ring[i % ring.length] ?? city.pos })));
  // One military unit per tile: a city holds one defender, so only units outside it count, and the rest stand beside it.
  const mine = v.units.filter((u) => isCombat(u) && teamOf(u.owner) === v.team && distance(u.pos, city.pos) <= EARLY_WAR_OWN_RANGE);
  const garrisoned = mine.some((u) => distance(u.pos, city.pos) === 0);
  const own = mine.filter((u) => distance(u.pos, city.pos) > 0).length;
  const pull = !own ? `Move military units toward ${city.name}.`
    : `You have ${own} military ${own === 1 ? 'unit' : 'units'} within ${EARLY_WAR_OWN_RANGE} tiles: ${garrisoned ? `move ${own === 1 ? 'it' : 'them'} beside ${city.name}.`
      : own === 1 ? `move it into ${city.name}.` : `move one into ${city.name} and the rest beside it.`}`;
  const startable = (item: ProductionItem) => city.detail?.options.some((o) => itemKey(o.item) === itemKey(item) && canStart(o));
  const defends = (item: ProductionItem) => (item.kind === 'Unit' && isCombat(item.unit)) || (item.kind === 'Building' && item.building === 'Walls');
  const planned = plan?.flatMap((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id
    ? o.type === 'SetProduction' ? [o.item] : o.queue : []).find((i) => defends(i) && startable(i));
  const options = (city.detail?.options ?? []).filter((o) => canStart(o) && defends(o.item)).map((o) => o.item);
  const build = planned ?? options.find((i) => i.kind === 'Unit') ?? options[0];
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  return { key: `war:declared:${enemy}`, kind: 'war', city: city.id, title: joined ? `${people} joined the War` : `${people} declared War`,
    why: near.length && forecast.level !== 'quiet' ? `${forceText(near.map((u) => ({ kind: u.kind, faction: v.players.find((p) => p.id === u.owner)?.faction })))} ${near.length === 1 ? 'stands' : 'stand'} near ${city.name}. If they all attack, ${city.name} ${forecast.text.startsWith('At ') ? 'is ' : ''}${forecast.text.charAt(0).toLowerCase()}${forecast.text.slice(1)}.`
      : `You see no enemy army within ${EARLY_WAR_ENEMY_RANGE} tiles of ${city.name}. It is your closest city to them.`,
    // The forecast already carries the per-turn loss; the full breakdown is on the city alarm once they arrive.
    detail: pull,
    // The card names these units and the city: it keeps them (and the city's banner) in view where it can.
    keepClear: [city.pos, ...near.map((u) => u.pos)],
    ...v.hire ? celticDefense(v, touch, selection, city, orders, plan) : cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
      { instruction: build ? `Build ${itemName(build, faction)}.` : canBuildWalls(v) ? 'Build a defender or Walls.' : 'Build a defender.',
        target: build ? { kind: 'control', name: 'build', value: itemKey(build) } : null }) };
}

/** Your badly hurt units with a visible enemy near, the worst first: those an attack could destroy, and not told to heal yet. */
export function hurtNearEnemies(v: PlayerView, orders: readonly Order[]): UnitView[] {
  const enemies = v.units.filter((u) => u.military && u.hp > 0 && isThreat(v, u.owner) && rivalTeam(v, u.owner));
  return v.units.filter((u) => u.owner === v.me && u.military && u.hp < 40 && u.occupation_lock == null
    // A unit already told to heal needs no reminder (it stays near the enemy while it rests).
    && u.standing_order !== 'Heal' && !orders.some((o) => o.type === 'SleepUnit' && o.unit === u.id)
    // Auto-explore pulls a hurt unit back and rests it by itself (its card offers no Heal).
    && !isExploring(u, [...orders])
    && enemies.some((enemy) => distance(u.pos, enemy.pos) <= 3)
    // City fire destroys it this turn whatever it does: no Heal to point at (the card offers none).
    && !cityFireIsLethal(cityFireView(v, orders), u)).sort((a, b) => a.hp - b.hp || a.id - b.id);
}

function healTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[]): Tip | null {
  const unit = hurtNearEnemies(v, orders).find((u) => !held.some((o) => o.type === 'SleepUnit' && o.unit === u.id));
  if (!unit) return null;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, v.players.find((p) => p.id === v.me)?.faction);
  const city = nearest(ownCities(v), unit.pos);
  const canHealHere = (unit.resting_heal?.total ?? 0) > 0;
  return { key: `heal:${unit.id}`, kind: 'heal', title: canHealHere ? `Heal your ${name}` : `Pull your ${name} back to heal`,
    why: 'Units heal faster in your territory. A badly hurt unit can die in one attack.',
    current: selection?.kind === 'unit' && selection.id === unit.id ? 1 : 0,
    steps: [{ instruction: `${click(touch)} your ${name}.`, target: tile(unit.pos) },
      { instruction: canHealHere ? city ? `Use Heal, or move toward ${city.name}.` : 'Use Heal or move into your territory.'
        : city ? touch ? `Tap ${city.name}, then tap it again to move there.` : `Right-click ${city.name} to move there.` : 'Move into your territory to heal.',
        target: canHealHere ? { kind: 'control', name: 'heal' } : city ? tile(city.pos) : null }] };
}

/** A walled enemy city this close to one of your land units, or to one of your cities, is a siege you are facing. */
export const SIEGE_TIP_RANGE = 8;
const landMilitary = (u: UnitView) => isCombat(u) && unitClass(u.kind) !== 'Air';
const hasSiege = (u: UnitView) => !!u.siege || builtInSiege(u.kind);

const FIGHTER_KINDS = new Set(['Biplane', 'Fighter', 'JetFighter', 'StealthFighter']);
const isAirDefenceItem = (item: ProductionItem | null | undefined) => item?.kind === 'Building' && item.building === 'AirDefence';

/**
 * Struck from the air with no Fighter or Air Defence guarding your cities: Fighters intercept one strike per turn
 * as far as they strike, and Air Defence intercepts one strike per turn on its city (rules, air). When a city was
 * struck, only a Fighter or Air Defence that covers it counts; one on order in any city still quiets the tip.
 */
function airDefenseTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[], events: readonly Event[]): Tip | null {
  const cities = buildCities(v).filter((c) => c.occupation_lock == null);
  if (!cities.length) return null;
  const strikeEvent = events.find((e) => e.type === 'Battle' && e.air_strike
    && rivalTeam(v, e.attacker_owner)
    && !rivalTeam(v, e.defender.owner));
  const recentContact = (v.air_contacts ?? []).find((c) => rivalTeam(v, c.owner) && atWar(v, c.owner) && v.turn - c.turn <= 2);
  const attackerId = strikeEvent?.type === 'Battle' ? strikeEvent.attacker_owner : recentContact?.owner;
  if (attackerId == null) return null;
  // Only a Stealth Fighter stops a Stealth Bomber, and it stops every other aircraft too. A battle report hides the
  // striker's kind, so a hangar the team has seen is what tells.
  const stealth = (v.air_contacts ?? []).some((c) => c.owner === attackerId && c.kind === 'StealthBomber');
  const hitAt = strikeEvent?.type === 'Battle' ? strikeEvent.at : null;
  const struck = hitAt && cities.find((c) => hexEq(c.pos, hitAt));
  const covers = (base: Hex | undefined, range: number) => !struck || (!!base && distance(base, struck.pos) <= range);
  const guards = (kind: UnitKind) => (stealth ? kind === 'StealthFighter' : FIGHTER_KINDS.has(kind));
  const isGuardItem = (item: ProductionItem | null | undefined) => item?.kind === 'Unit' && guards(item.unit);
  const isDefence = (item: ProductionItem | null | undefined) => isGuardItem(item) || (!stealth && isAirDefenceItem(item));
  // Already has a Fighter guarding there, an Air Defence building, or is building/buying one.
  const hasFighter = (v.aircraft ?? []).some((a) => a.owner === v.me && guards(a.kind) && covers(cities.find((c) => c.id === a.city)?.pos, guardRange(a.kind)));
  const hasAirDef = !stealth && cities.some((c) => c.has_air_defence && covers(c.pos, 0));
  const queuedOrBuilding = cities.some((c) => {
    const queue = productionQueue([...orders], c.id, c.detail?.producing ?? null, c.detail?.production_queue ?? []);
    return queue.some(isDefence);
  }) || orders.some((o) => (o.type === 'BuyItem' && isDefence(o.item))
    || (o.type === 'UpgradeAircraft' && stealth && (v.aircraft ?? []).some((a) => a.id === o.plane && a.owner === v.me && a.kind === 'JetFighter')));
  if (hasFighter || hasAirDef || queuedOrBuilding) return null;
  const empire = empireOfPlayer(v, attackerId);
  const people = upperFirst(withThe(empire));
  const have = pluralName(empire) ? 'have' : 'has';
  const threat = strikeEvent ? `${people} struck from the air.` : `${people} ${have} aircraft.`;
  const key = `airDefense:${attackerId}`;
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  // Prefer a city near the strike (or capital) that can defend now.
  const ordered = hitAt ? [...cities].sort((a, b) => distance(a.pos, hitAt) - distance(b.pos, hitAt) || a.id - b.id) : cities;
  // Against Stealth Bombers, a Jet Fighter you have becomes the Stealth Fighter for Gold, sooner than one can be built.
  // The one selected comes first, so the tip never sends you from it to another.
  const jets = !stealth ? [] : ordered.filter((c) => covers(c.pos, guardRange('StealthFighter')))
    .flatMap((city) => (v.aircraft ?? []).filter((a) => a.owner === v.me && a.city === city.id && !pendingAirOrder([...held], a.id)).map((plane) => ({ city, plane })));
  const chosen = jets.findIndex(({ plane }) => selection?.kind === 'air' && plane.id === selection.id);
  if (chosen > 0) jets.unshift(...jets.splice(chosen, 1));
  for (const { city, plane } of jets) {
    const upgrade = airUpgrades(v, plane, airState(v, city, plane, [...orders], undefined), [...orders], []).options.find((u) => guards(u.to) && !u.blocker);
    if (!upgrade) continue;
    const name = itemName({ kind: 'Unit', unit: plane.kind }, faction), to = itemName({ kind: 'Unit', unit: upgrade.to }, faction);
    const n = clicksTo(v, city.pos, selection, (c) => c.kind === 'air' && c.id === plane.id);
    return {
      key, kind: 'airDefense', title: `Upgrade your ${name}`,
      why: `${people} ${have} Stealth Bombers. Only ${to}s intercept them, within ${guardRange(upgrade.to)} tiles of their city.`,
      current: n === 0 ? 1 : 0,
      steps: [
        { instruction: `${click(touch)} ${city.name}${n > 1 ? ` ${n} times` : ''} to select your ${name}.`, target: tile(city.pos) },
        { instruction: `${click(touch)} Upgrade to ${to}.`, target: { kind: 'control', name: 'upgrade' } },
      ],
    };
  }
  for (const city of ordered) {
    const opts = city.detail?.options ?? [];
    const fighter = opts.find((o) => o.item.kind === 'Unit' && guards(o.item.unit) && canStart(o) && covers(city.pos, guardRange(o.item.unit)));
    const ad = stealth || !covers(city.pos, 0) ? undefined : opts.find((o) => isAirDefenceItem(o.item) && canStart(o));
    const pick = fighter?.item ?? ad?.item;
    if (pick) {
      const label = itemName(pick, faction);
      const why = pick.kind === 'Building'
        ? `${threat} Air Defence guards its city from air strikes.`
        : stealth ? `${people} ${have} Stealth Bombers. Only ${label}s intercept them, within ${guardRange('StealthFighter')} tiles of their city.`
        : `${threat} ${label}s intercept air strikes within ${guardRange((pick as Extract<ProductionItem, { kind: 'Unit' }>).unit)} tiles of their city.`;
      return {
        key, kind: 'airDefense', title: 'Defend against air strikes',
        why,
        ...cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
          { instruction: `Build ${withArticle(label)}.`, target: { kind: 'control', name: 'build', value: itemKey(pick) } }),
      };
    }
  }
  if (stealth) return null;
  const tech = !v.research.known.includes('AirPower') ? 'AirPower'
    : !v.research.known.includes('GuidedMissiles') ? 'GuidedMissiles' : null;
  if (!tech || v.research.current === tech || v.research.queue?.includes(tech) || refusedTechs(refusedAmong(held, orders)).includes(tech)) return null;
  const open = v.research.available.some((t) => t.tech === tech);
  const techLabel = techName(tech, isIndustryMode(v));
  return {
    key, kind: 'airDefense', title: `Research ${techLabel} for air defence`,
    why: `${threat} ${techLabel} unlocks ${tech === 'AirPower' ? `Fighters to intercept strikes within ${guardRange('Fighter')} tiles` : 'Air Defence to guard your cities'}.`,
    steps: open
      ? [{ instruction: `${click(touch)} Research at the top.`, target: { kind: 'control', name: 'research' } },
        { instruction: `${click(touch)} ${techLabel}.`, target: { kind: 'control', name: 'tech', value: tech } }]
      : [{ instruction: `${click(touch)} Research and plan a path to ${techLabel}.`, target: { kind: 'control', name: 'research' } }],
  };
}

/**
 * At war beside a walled enemy city with no unit that can break Walls (rules, combat "Breakable Walls"): units without
 * Siege do half damage to Walls. Siege is equipped on a unit in your own territory once Mathematics is known, for 10
 * Iron, and is easy to miss because it sits under the unit's Improve section. The tip names the step that is missing:
 * Mathematics, a unit to equip, Iron, or a unit back in your territory. Iron comes before the trip home: a unit is
 * sent back only when there is enough Iron.
 */
function siegeTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[]): Tip | null {
  const mine = v.units.filter((u) => u.owner === v.me && landMilitary(u) && u.hp > 0);
  if (!mine.length) return null;
  const cities = ownCities(v);
  const walled = v.cities.filter((c) => c.walls && !c.walls_breached && c.owner !== v.me && rivalTeam(v, c.owner) && atWar(v, c.owner)
    && (mine.some((u) => distance(u.pos, c.pos) <= SIEGE_TIP_RANGE) || cities.some((own) => distance(own.pos, c.pos) <= SIEGE_TIP_RANGE)));
  // Nearest walled city to your army first.
  const near = (c: CityView) => Math.min(...mine.map((u) => distance(u.pos, c.pos)));
  const target = [...walled].sort((a, b) => near(a) - near(b) || a.id - b.id)[0];
  if (!target) return null;
  // A unit that already breaks Walls, or one ordered to equip Siege this turn, means the player knows.
  if (mine.some(hasSiege) || orders.some((o) => o.type === 'UpgradeSiege')) return null;
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  const level = target.walls_level ?? 1;
  // The target's Walls under its owner's name ("Bern has Alpine Redoubt II."); Walls are plural, a single fort is not.
  const targetWalls = itemName({ kind: 'Building', building: 'Walls' }, v.players.find((p) => p.id === target.owner)?.faction);
  const them = targetWalls === 'Walls' ? 'them' : 'it';
  const walls = `${target.name} has ${targetWalls} ${wallLevelLabel(level)}.`;
  const key = `siege:${target.owner}`;
  const reach = siegeTier(v.research.known);
  if (reach === 0) {
    if (v.research.current === 'Mathematics' || v.research.queue?.includes('Mathematics') || refusedTechs(refusedAmong(held, orders)).includes('Mathematics')) return null;
    const open = v.research.available.some((t) => t.tech === 'Mathematics');
    const mathLabel = techName('Mathematics', isIndustryMode(v));
    return { key, kind: 'siege', title: `Research ${mathLabel} to break Walls`,
      why: `${walls} ${mathLabel} lets you equip Siege, which does more damage to ${targetWalls}.`,
      steps: open
        ? [{ instruction: `${click(touch)} Research at the top.`, target: { kind: 'control', name: 'research' } },
          { instruction: `${click(touch)} ${mathLabel}.`, target: { kind: 'control', name: 'tech', value: 'Mathematics' } }]
        : [{ instruction: `${click(touch)} Research and plan a path to ${mathLabel}.`, target: { kind: 'control', name: 'research' } }] };
  }
  // A unit whose Siege was refused shows it as chosen already: another unit can still take it.
  const byDistance = mine.filter((u) => !held.some((o) => o.type === 'UpgradeSiege' && o.unit === u.id)).sort((a, b) => distance(a.pos, target.pos) - distance(b.pos, target.pos) || a.id - b.id);
  // Gold and materials this turn's orders already use can block the button too, as on the unit's card.
  const spend = pendingSpend(v, [...orders], []);
  const ready = byDistance.find((u) => {
    const { gold, stock } = spend.available({ type: 'UpgradeSiege', unit: u.id });
    return u.siege_offer && !siegeBlocker(u, v, gold, stock) && !cityFireIsLethal(cityFireView(v, orders), u);
  });
  if (ready) {
    const name = itemName({ kind: 'Unit', unit: ready.kind }, faction);
    // Siege below the city's level still helps, but only up to its own level is it full damage (rules, combat "Breakable Walls").
    return { key, kind: 'siege', title: 'Equip Siege to break Walls',
      why: reach >= level ? `${walls} Siege lets a unit do full damage to ${them}.` : `${walls} Siege lets a unit do more damage to ${them}, and full damage to ${targetWalls} up to level ${wallLevelLabel(reach)}.`,
      current: selection?.kind === 'unit' && selection.id === ready.id ? 1 : 0,
      steps: [{ instruction: `${click(touch)} your ${name}.`, target: tile(ready.pos) },
        { instruction: `${click(touch)} Siege.`, target: { kind: 'control', name: 'siege' } }] };
  }
  const blockers = byDistance.map((u) => {
    const { gold, stock } = spend.available({ type: 'UpgradeSiege', unit: u.id });
    return siegeBlocker(u, v, gold, stock) ?? '';
  });
  // A unit that city fire destroys this turn never makes the trip.
  const outside = byDistance.find((u) => u.siege_offer?.blocker?.includes('territory') && !cityFireIsLethal(cityFireView(v, orders), u));
  // A unit outside your borders is told about the territory first (core `rules/siege.rs`), so its blocker never
  // names the material. Walking it home is no use without enough, so that is checked here as well.
  const material = siegeCosts(v)[0]?.kind;
  const lack = (outside && materialShortage(spend.available({ type: 'UpgradeSiege', unit: outside.id }).stock, siegeCosts(v)))
    ?? blockers.find((b) => b.includes(`${SMALL_COST} ${material}:`))?.replace(/^Siege: n/, 'N');
  if (lack) {
    // With none coming in, the shortage itself says how to get some. The market sells it, or a deal does.
    const get = material && howToGet(v, material);
    const wait = !/\bready in\b/.test(lack) ? (get ? ` Or ${get}.` : '') : get ? ` Wait, or ${get}.` : ` Wait for more ${material}.`;
    return { key, kind: 'siege', title: `Get ${material} to equip Siege`, why: `${walls} Siege costs ${SMALL_COST} ${material}.`, steps: [{ instruction: lack + wait, target: material ? { kind: 'control', name: 'stockpile', value: material } : null }] };
  }
  const home = outside && nearest(cities.filter((c) => !isOccupied(c)), outside.pos);
  if (outside && home) {
    const name = itemName({ kind: 'Unit', unit: outside.kind }, faction);
    return { key, kind: 'siege', title: 'Equip Siege at home',
      why: `${walls} Siege is equipped in your own territory.`,
      current: selection?.kind === 'unit' && selection.id === outside.id ? 1 : 0,
      steps: [{ instruction: `${click(touch)} your ${name}.`, target: tile(outside.pos) },
        { instruction: touch ? `Tap ${home.name}, then tap it again to move there.` : `Right-click ${home.name} to move there.`, target: tile(home.pos) }] };
  }
  return null;
}

function foodTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[]): Tip | null {
  for (const city of buildCities(v)) {
    const detail = city.detail;
    if (!detail || city.occupation_lock != null) continue;
    // A city being razed can't starve: razing itself takes its population (core `rules/cities.rs`).
    const raze = razeStep(city, orders);
    if (raze === 'starting' || raze === 'on') continue;
    const producing = effectiveProduction(orders, city.id, detail.producing);
    const { changed, planned: yields } = productionYields(detail, producing);
    if (yields.total.food - foodEaten(city) >= 0) continue;
    const faction = v.players.find((p) => p.id === v.me)?.faction;
    const why = city.population > 1
      ? `${city.name} loses ${2 * city.population - yields.total.food} Food a turn${!changed && detail.turns_to_starve ? ` and shrinks in ${detail.turns_to_starve} turn${detail.turns_to_starve === 1 ? '' : 's'}` : ''}.`
      : `${city.name} uses more Food than it makes.`;
    // Far from India's capital the listed Food is wrong, so what helps goes by the real gain (#4755).
    const help = foodHelp(v, city, orders, [], yields.total.food);
    if (help && foodComing(help)) continue;
    if (help?.status === 'running' || help?.status === 'nothing') return { key: `food:${city.id}`, kind: 'food', title: `${city.name} is starving`, why,
      steps: [{ instruction: foodHelpFull(help), target: null }] };
    const option = help?.option ?? detail.options.find((o) => o.item.kind === 'Building' && canStart(o) && faction && (buildingStatsFor(faction, o.item.building).yields.food ?? 0) > 0)
      // A project never finishes, so a mission here would wait behind it.
      ?? detail.options.find((o) => o.item.kind === 'Project' && o.item.project === 'Food' && !missionAt(v, city.id, orders) && o.yields.total.food > yields.total.food)
      ?? detail.options.find((o) => o.item.kind === 'Improvement' && canStart(o) && (o.improvement?.gain.food ?? 0) > 0);
    if (!option) continue;
    const name = itemName(option.item, v.players.find((p) => p.id === v.me)?.faction);
    return { key: `food:${city.id}`, kind: 'food', title: `${city.name} is starving`, why,
      ...cityBuildSteps(selection, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
        { instruction: `${option.item.kind === 'Project' ? 'Choose' : 'Build'} ${name}.`, target: { kind: 'control', name: 'build', value: itemKey(option.item) } }) };
  }
  return null;
}

/** A city this many turns from its next population grows slowly enough to say so. */
const SLOW_GROWTH_TURNS = 12;
/**
 * A city that grows slowly or not at all and has no Food building on the way, though one it can finish before it next
 * grows would clearly help. Only for “Only important tips” (#5279): in full, the city's own build advice covers it.
 */
function growthTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[]): Tip | null {
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  // Egypt builds with the Food its city would grow on, so the build itself delays the growth.
  if (!faction || costYield(faction) === 'Food') return null;
  const cities = buildCities(v).filter((c) => c.detail).map((city) => {
    // As the city panel forecasts it, with this turn's orders.
    const { growth, taken, razing, surplus } = plannedGrowth(v, city, orders);
    const wait = growth?.state === 'growing' ? growth.turns ?? 0 : growth?.state === 'stagnant' && !taken && !razing ? Infinity : 0;
    return { city, wait, surplus };
  }).filter(({ wait }) => wait >= SLOW_GROWTH_TURNS).sort((a, b) => (a.wait === b.wait ? 0 : b.wait - a.wait));
  for (const { city, wait, surplus } of cities) {
    const detail = city.detail!;
    const added = (item: ProductionItem) => item.kind !== 'Building' ? 0
      : detail.options.find((o) => sameItem(o.item, item))?.gain?.total.food ?? buildingStatsFor(faction, item.building).yields.food ?? 0;
    if (productionQueue(orders, city.id, detail.producing, detail.production_queue).some((item) => added(item) > 0)) continue;
    if (orders.some((o) => o.type === 'BuyItem' && o.city === city.id && added(o.item) > 0)) continue;
    const option = detail.options.find((o) => canStart(o) && o.turns > 0 && o.turns < wait && added(o.item) > 0 && added(o.item) * 4 >= surplus);
    if (!option) continue;
    const name = itemName(option.item, faction);
    return { key: `growth:${city.id}`, kind: 'growth', title: `Build ${name} in ${city.name}`,
      why: `${city.name} ${wait === Infinity ? 'isn’t growing' : `grows in ${wait} turns`}. ${name} adds ${added(option.item)} Food a turn.`,
      ...cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
        { instruction: `Build ${name}.`, target: { kind: 'control', name: 'build', value: itemKey(option.item) } }) };
  }
  return null;
}

/** Hostile military units (Scouts excluded) within two tiles of a city: the ones that can strike it this turn. */
function strikers(v: PlayerView, city: CityView, range = 2) {
  return v.units.filter((u) => isCombat(u) && u.hp > 0 && isThreat(v, u.owner) && rivalTeam(v, u.owner) && distance(u.pos, city.pos) <= range);
}
/** "Rome has 3 military units", or "3 enemy military units" when more than one empire is there. */
function enemyCount(v: PlayerView, units: { owner: number }[]): string {
  const owners = [...new Set(units.map((u) => u.owner))];
  const n = units.length, noun = `military ${n === 1 ? 'unit' : 'units'}`;
  const onlyOwner = owners.length === 1 ? owners[0] : undefined;
  if (onlyOwner !== undefined && isBarbarian(onlyOwner)) return `Barbarians have ${n} ${noun}`;
  if (onlyOwner === undefined) return `${n} enemy ${noun} are`;
  const owner = empireOfPlayer(v, onlyOwner);
  return `${upperFirst(withThe(owner))} ${pluralName(owner) ? 'have' : 'has'} ${n} ${noun}`;
}
// Any military unit, including a Scout, holds the city tile so units moving in support it.
const garrisoned = (v: PlayerView, city: CityView, except?: number) =>
  v.units.some((u) => u.owner === v.me && u.military && u.id !== except && hexEq(u.pos, city.pos));
/** Turns this kind has shown before (the count `noteTip` keeps), not counting this turn's showing. */
const shownBefore = (log: TipLog, key: string, kind: TipKind, turn: number) => (log[`#${kind}`] ?? 0) - (log[key] === turn ? 1 : 0);
/** Longer explanation for the first showings of the support tip; after that the short rule is enough. */
export const SUPPORT_EXPLAINED = 2;

/**
 * Supported defence (rules, combat "Supported defence"): the AI's plan for this seat steps a military unit into its own
 * garrisoned city that enemies can strike this turn. Show the tip until the player gives the order.
 * The first showings explain what support does and how it differs from attacking.
 */
export function supportMove(v: PlayerView, plan: readonly Order[] | null, orders: readonly Order[], held: readonly Order[] = orders): { unit: UnitView; city: CityView; enemies: UnitView[] } | null {
  for (const o of plan ?? []) {
    if (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath') continue;
    const unit = v.units.find((u) => u.id === o.unit && u.owner === v.me && u.military && u.occupation_lock == null);
    const city = unit && v.cities.find((c) => c.owner === v.me && hexEq(c.pos, o.to) && c.occupation_lock == null);
    if (!unit || !city || distance(unit.pos, city.pos) !== 1 || !garrisoned(v, city, unit.id)) continue;
    if (unit.goto && !unit.needs_orders && hexEq(unit.goto, city.pos)) continue;
    // Walled-city fire that destroys the unit before anyone moves: it never arrives to support (#1647).
    if (cityFireIsLethal(cityFireView(v, orders), unit)) continue;
    const enemies = strikers(v, city);
    if (!enemies.length) continue;
    // Already ordered, or refused and waiting for its fix: nothing to teach this turn.
    if (held.some((x) => (x.type === 'MoveUnit' || x.type === 'MoveUnitPath') && x.unit === unit.id && hexEq(x.to, city.pos))) continue;
    return { unit, city, enemies };
  }
  return null;
}

function supportTip(v: PlayerView, log: TipLog, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[], plan: readonly Order[] | null): Tip | null {
  const found = supportMove(v, plan, orders, held);
  if (!found) return null;
  const { unit, city, enemies } = found;
  const key = `support:${city.id}`;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, v.players.find((p) => p.id === v.me)?.faction);
  const first = shownBefore(log, key, 'support', v.turn) < SUPPORT_EXPLAINED;
  return { key, kind: 'support', title: `Support ${city.name}`,
    why: first ? `${enemyCount(v, enemies)} near ${city.name}. Your ${name} can support it instead of attacking.`
      : `${enemyCount(v, enemies)} near ${city.name}. Your ${name} can support it again.`,
    detail: first ? `Supporters stay on their own tile, share the city's damage and all fight back. If the garrison falls, a supporter takes its place. The order ends after two turns without support.` : undefined,
    current: selection?.kind === 'unit' && selection.id === unit.id ? 1 : 0,
    steps: [{ instruction: `${click(touch)} your ${name}.`, target: tile(unit.pos) },
      { instruction: touch ? `Tap ${unit.military && attacksInMelee(unit.kind) ? 'Move or attack' : 'Move'}, then tap ${city.name}.` : `Right-click ${city.name}. On a trackpad, click with two fingers.`, target: tile(city.pos) }] };
}

/**
 * Only the garrison stands between a closing enemy army and the city, and the AI's plan builds or buys a melee unit
 * there: that unit appears beside the city (its tile is taken) and can support it. A bought one arrives before combat
 * and supports the city that same turn without an order (rules 95); a built one appears after combat. The support tip
 * takes over once it stands there.
 */
function defenderTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[], plan: readonly Order[] | null): Tip | null {
  for (const city of buildCities(v)) {
    if (city.occupation_lock != null || !garrisoned(v, city)) continue;
    const enemies = strikers(v, city, 3);
    if (enemies.length < 2) continue;
    const supportsHere = (u: UnitView) => attacksInMelee(u.kind)
      || orders.some((o) => (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && o.unit === u.id && hexEq(o.to, city.pos));
    if (v.units.some((u) => u.owner === v.me && isCombat(u) && supportsHere(u) && distance(u.pos, city.pos) === 1)) continue;
    const bought = plan?.flatMap((o) => (o.type === 'BuyItem' && o.city === city.id ? [o.item] : []))[0];
    if (bought?.kind === 'Unit' && isCombat(bought.unit) && attacksInMelee(bought.unit) && mayAdviseBuying(v, city, bought, orders.filter((o) => !isPurchase(o, city.id)))) {
      if (held.some((o) => isPurchase(o, city.id))) continue;
      const name = itemName(bought, v.players.find((p) => p.id === v.me)?.faction);
      return { key: `defender:${city.id}`, kind: 'defender', title: `Buy a defender for ${city.name}`,
        why: `${enemyCount(v, enemies)} near ${city.name}, and only its garrison defends it. A melee unit bought there supports it this turn.`,
        ...cityBuildSteps(selection, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
          { instruction: `${click(touch)} Buy beside ${name}.`, target: { kind: 'control', name: 'buyItem', value: itemKey(bought) } }) };
    }
    const planned = plan?.flatMap((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id
      ? o.type === 'SetProduction' ? [o.item] : o.queue.slice(0, 1) : [])[0];
    if (planned?.kind !== 'Unit' || !isCombat(planned.unit) || !attacksInMelee(planned.unit)) continue;
    if (!city.detail?.options.some((o) => itemKey(o.item) === itemKey(planned) && canStart(o))) continue;
    const current = effectiveProduction([...orders], city.id, city.detail?.producing ?? null);
    const refused = refusedBuild(refusedAmong(held, orders), city.id);
    if ((current && sameItem(current, planned)) || (refused && sameItem(refused, planned))) continue;
    const name = itemName(planned, v.players.find((p) => p.id === v.me)?.faction);
    return { key: `defender:${city.id}`, kind: 'defender', title: `Add a defender beside ${city.name}`,
      why: `${enemyCount(v, enemies)} near ${city.name}, and only its garrison defends it. A unit beside ${city.name} can support it when it is attacked.`,
      ...cityBuildSteps(selection, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
        { instruction: `Build ${name}. It appears beside ${city.name}.`, target: { kind: 'control', name: 'build', value: itemKey(planned) } }) };
  }
  return null;
}

// A queued settlement can still fail at resolution. Leave the lesson unseen so it can return.
export function peaceUnderWay(v: PlayerView, orders: readonly Order[], rival: number): boolean {
  const team = v.players.find((p) => p.id === rival)?.team;
  if (team == null) return false;
  if (orders.some((o) => (o.type === 'ProposeSettlement' || (o.type === 'ProposeTreaty' && o.kind === 'Peace')) && o.to === team)) return true;
  return v.diplomacy.proposals.some((p) => (p.kind ?? 'Peace') === 'Peace'
    && ((p.from === team && p.to === v.team) || (p.from === v.team && p.to === team))
    && (!canImpose(v, team) || orders.some((o) => o.type === 'RespondToProposal' && o.proposal === p.id && o.accept)));
}

function garrisonTip(v: PlayerView, locks: LockLog, orders: readonly Order[]): Tip | null {
  const held = v.units.filter((u) => u.owner === v.me && u.occupation_lock != null
    && v.players.some((p) => p.id === u.occupation_lock && p.alive) && atWar(v, u.occupation_lock));
  const rival = held.find((u) => (held.length >= 2
    || v.turn - (locks[`${u.id}:${u.occupation_lock}`] ?? v.turn) >= 10) && !peaceUnderWay(v, orders, u.occupation_lock!))?.occupation_lock;
  if (rival == null) return null;
  const people = withThe(ownerName(v, rival)), team = v.players.find((p) => p.id === rival)!.team;
  return { key: `garrison:${rival}`, kind: 'garrison', title: 'Free your army',
    why: `A conquered city holds part of your army while you fight ${people}. Peace would free it.`,
    steps: [{ instruction: `Consider Peace with ${people} in Diplomacy.`, target: { kind: 'control', name: 'diplomacy', value: String(team) } }] };
}

type ResourceUser =
  | { kind: 'build'; name: string; amount: number; tech: TechId | null }
  | { kind: 'works'; name: string; amount: number };

const WORKS_BUILDINGS: readonly BuildingKind[] = ['Forge', 'MunitionsWorks', 'Factory', 'HaberBoschPlant', 'ChipFab'];

/** Recipes a single building runs each turn in `city` (core `stockpile::WorksCity::makes`, `industry.ts::factoryNote`). */
function buildingRecipes(city: CityView, building: BuildingKind, orders: readonly Order[]): readonly (ManufacturedGood | 'Niter')[] {
  const buildings = city.detail?.buildings ?? [];
  const producing = effectiveProduction(orders, city.id, city.detail?.producing ?? null);
  switch (building) {
    case 'Forge':
      // Once upgraded to a Factory, the Factory runs Steel itself below unless diverted to a Haber–Bosch Plant.
      return buildings.includes('Forge') && !ammoniaPlant(city, producing) ? ['Steel'] : [];
    case 'MunitionsWorks':
      return hasBuilding(buildings, 'MunitionsWorks') ? ['Munitions'] : [];
    case 'Factory':
      if (!hasBuilding(buildings, 'Factory')) return [];
      return ammoniaPlant(city, producing) ? ['Machines'] : ['Machines', 'Steel'];
    case 'HaberBoschPlant':
      return hasBuilding(buildings, 'HaberBoschPlant') && hasBuilding(buildings, 'Factory') ? ['Niter'] : [];
    case 'ChipFab':
      return hasBuilding(buildings, 'ChipFab') ? ['Microchips'] : [];
    default:
      return [];
  }
}

/**
 * Why this empire wants `r`: first the cheapest item a city can start now; else in Industry, an owned works that uses
 * `r` each turn (`RECIPES`, summing every recipe that building runs in its city); else the earliest-era unlockable item
 * (then cheapest) not already built in every city. Null when nothing this people builds or owns takes `r`.
 */
function firstUser(v: PlayerView, cities: readonly CityView[], r: Resource, orders: readonly Order[], have: number): ResourceUser | null {
  const faction = v.players.find((p) => p.id === v.me)?.faction ?? 'India';
  const industry = isIndustryMode(v);
  const startable = cities.flatMap((c) => c.detail?.options ?? [])
    .map((o) => ({ kind: 'build' as const, name: itemName(o.item, faction), amount: amountOf(itemCosts(v, o.item), r), tech: null }))
    .filter((u) => u.amount > 0)
    .sort((a, b) => a.amount - b.amount)[0];
  if (startable) return startable;
  if (industry) {
    const active = cities.filter((c) => !c.detail?.resistance);
    const works = WORKS_BUILDINGS.flatMap((building) => {
      const amount = Math.max(0, ...active.map((c) =>
        buildingRecipes(c, building, orders).reduce((sum, made) => sum + amountOf(RECIPES[made].uses, r), 0)));
      return amount > 0 ? [{ kind: 'works' as const, name: itemName({ kind: 'Building', building }, faction), amount }] : [];
    });
    const pick = works.find((w) => have < w.amount) ?? works[0];
    if (pick) return pick;
  }
  const allHave = (item: ProductionItem) => cities.length > 0 && item.kind === 'Building'
    && cities.every((c) => hasBuilding(c.detail?.buildings ?? [], item.building));
  const unlockOf = (item: ProductionItem): TechId | null => v.research.unlocks.find((u) => sameItem(u.item, item))?.tech ?? null;
  const eraOf = (tech: TechId | null): number => (tech ? v.research.catalog.find((t) => t.tech === tech)?.era : undefined) ?? Infinity;
  const known = new Set(v.research.known);
  const every: ProductionItem[] = [...BUILDING_KINDS.map((building) => ({ kind: 'Building', building }) as const), ...UNIT_KINDS.map((unit) => ({ kind: 'Unit', unit }) as const)]
    .filter((it) => availableToPlayer(faction, it, industry) && !allHave(it));
  const fallback = every.map((item) => {
    const tech = unlockOf(item);
    return { name: itemName(item, faction), amount: amountOf(itemCosts(v, item), r), era: eraOf(tech), tech: tech && !known.has(tech) ? tech : null };
  }).filter((u) => u.amount > 0).sort((a, b) => a.era - b.era || a.amount - b.amount)[0];
  return fallback ? { kind: 'build', name: fallback.name, amount: fallback.amount, tech: fallback.tech } : null;
}

function resourceTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[], placingTile: number | null): Tip | null {
  const cities = buildCities(v);
  if (!cities.length) return null;
  // What this turn's orders leave, and what they bring.
  const spend = pendingSpend(v, orders), stock = spend.spare(), ahead = spend.forecast();
  const industry = isIndustryMode(v);
  for (const r of STRATEGIC_RESOURCES) {
    const s = stock.find((row) => row.kind === r);
    /** What a purchase or a deal of this turn brings. */
    const arrives = Math.max(0, ahead.find((row) => row.kind === r)?.coming[0] ?? 0);
    const have = s ? freeStock(s) + arrives : 0;
    const user = s?.revealed ? firstUser(v, cities, r, orders, have) : null;
    if (!s || !user) continue;
    // Its deposits are all about to run out: find the next one while there is time.
    const ending = s.deposits?.length && s.deposits.every((d) => d.turns_left && d.turns_left <= LOW_DEPOSIT_TURNS)
      ? Math.max(...s.deposits.map((d) => d.turns_left!)) : null;
    if (!ending && (s.deposits?.length || s.income.total > 0 || have >= user.amount)) continue;
    const market = canTrade(v, r) ? '; the world market sells it' : '';
    const reason = ending
      ? `Your last ${r} deposit runs out in ${ending} ${ending === 1 ? 'turn' : 'turns'}.`
      : user.kind === 'works'
        ? `Your ${user.name} uses ${user.amount} ${r} a turn, and you don’t have enough${market}.`
        : user.tech
          ? `Once you research ${techName(user.tech, industry)}, ${withArticle(user.name)} costs ${user.amount} ${r}, and you don’t have enough${market}.`
          : `${upperFirst(withArticle(user.name))} costs ${user.amount} ${r}, and you don’t have enough${market}.`;
    const free = v.tiles.map((t, i) => ({ t, pos: hexAt(i, v.width) })).filter(({ t }) => t.explored && t.resource === r && t.owner === null);
    // Buying a tile beside a city is the quickest way; the cheapest offer wins.
    // Only a purchase the city can make now: Gold in hand, no blocker, no tile already ordered there.
    const tileBought = orders.some((o) => o.type === 'BuyTile' && free.some((f) => hexEq(f.pos, o.tile)));
    if (tileBought) continue;
    // Gold a purchase or an offer already promises is not for spending twice.
    const gold = Math.min(v.economy.gold, freeGold(v, [...orders]));
    const canBuy = (city: CityView) => !isNoGoldPlayer(v) && !city.detail?.buy_tile_blocker && !held.some((o) => isPurchase(o, city.id));
    const offers = cities.filter(canBuy).flatMap((city) => (city.detail?.buyable_tiles ?? []).filter((b) => b.price <= gold).filter((b) => free.some((f) => hexEq(f.pos, b.tile))).map((b) => ({ city, ...b })))
      .sort((a, b) => a.price - b.price);
    if (offers[0]) {
      const { city, price, tile: at } = offers[0];
      const inCity = selection?.kind === 'city' && selection.id === city.id;
      return { key: `resource:${r}`, kind: 'resource', title: `Buy the ${r} tile near ${city.name}`,
        why: `${reason} ${city.name} can buy the tile for ${price} Gold; then improve it.`, current: placingTile === city.id ? 2 : inCity ? 1 : 0,
        steps: [{ instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
          { instruction: `${click(touch)} Buy a tile.`, target: { kind: 'control', name: 'buyTile' } },
          { instruction: `${click(touch)} the ${r} tile.`, target: tile(at) }] };
    }
    const site = free.map((f) => ({ ...f, city: nearest(cities, f.pos) })).filter((f): f is typeof f & { city: CityView } => !!f.city && distance(f.city.pos, f.pos) <= 8)
      .sort((a, b) => distance(a.city.pos, a.pos) - distance(b.city.pos, b.pos))
      // A tile too close to a city to found beside can't be claimed this way.
      .find((f) => neighbors(f.pos).some((h) => v.tiles[tileIndex(h, v.width, v.height)]?.explored && !siteBlocker(v, h)));
    if (!site) {
      const get = ending && howToGet(v, r);
      if (!get) continue;
      return { key: `resource:${r}`, kind: 'resource', title: `Find more ${r}`, why: `${reason} You can ${get}.`,
        steps: [{ instruction: `${click(touch)} ${r} at the top.`, target: { kind: 'control', name: 'stockpile', value: r } }] };
    }
    const settler = v.units.find((u) => u.owner === v.me && u.kind === 'Settler');
    const settlerName = settler && itemName({ kind: 'Unit', unit: settler.kind }, v.players.find((p) => p.id === v.me)?.faction ?? 'Switzerland');
    return { key: `resource:${r}`, kind: 'resource', title: `Found a city near the ${r}`,
      why: ending ? `${reason} Another lies near ${site.city.name}.` : `${reason} There is unclaimed ${r} near ${site.city.name}. A city beside it can claim it and improve it.`,
      steps: [settler
        ? { instruction: `Send your ${settlerName} to found a city next to the ${r}.`, target: tile(site.pos) }
        : { instruction: `Build a Settler, then found a city next to the ${r}.`, target: tile(site.pos) }] };
  }
  return null;
}

function goldTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[], plan: readonly Order[] | null): Tip | null {
  // What this turn's upgrades, gifts and deals leave.
  const gold = freeGold(v, [...orders]), have = gold < v.economy.gold ? `You have ${thousands(gold)} Gold left after your queued orders.` : `You have ${thousands(gold)} Gold.`;
  // Swiss Gold earns interest in the treasury, so saving it is a real plan there; Inca has no Gold.
  if (v.turn < 10 || gold < 250 || isNoGoldPlayer(v) || v.players.find((p) => p.id === v.me)?.faction === 'Switzerland') return null;
  if (orders.some((o) => o.type === 'BuyItem' || o.type === 'BuyTile' || o.type === 'MarketBuy' || o.type === 'HireUnit')) return null;
  // A refused purchase still takes its city's one place for a purchase.
  const open = buildCities(v).filter((c) => !held.some((o) => isPurchase(o, c.id)));
  // A mission under way asks for this Gold to be saved.
  if (savingFor(v, orders)) return null;
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  // What the AI's plan would buy for this seat, when the city can buy it now.
  const buy = plan?.flatMap((o) => {
    if (o.type !== 'BuyItem') return [];
    const city = open.find((c) => c.id === o.city && c.occupation_lock == null);
    return city && mayAdviseBuying(v, city, o.item, orders) ? [{ city, item: o.item }] : [];
  })[0];
  if (buy) {
    const named = itemName(buy.item, faction);
    const name = buy.item.kind === 'Unit' || buy.item.kind === 'Building' ? withArticle(named) : named;
    return { key: 'gold', kind: 'gold', title: 'Spend your Gold',
      why: `${have} Buy ${name} in ${buy.city.name} instead of saving it.`,
      ...cityBuildSteps(selection, buy.city, { instruction: `${click(touch)} ${buy.city.name}.`, target: tile(buy.city.pos) },
        { instruction: `${click(touch)} Buy beside ${named}.`, target: { kind: 'control', name: 'buyItem', value: itemKey(buy.item) } }) };
  }
  const home = buildCities(v).find((c) => c.is_capital) ?? buildCities(v)[0];
  const hire = v.hire && home ? hireSteps(v, touch, selection, home.pos, orders, plannedHire(plan)) : null;
  if (hire) return { key: 'gold', kind: 'gold', title: 'Spend your Gold', why: `${have} Hire ${withArticle(soldierName(hire.unit))} instead of saving it.`, steps: hire.steps, current: hire.current };
  // Point at your first city (usually the capital) where this Gold buys something: a tile, or a build whose materials are free too.
  // What to buy there is the player's call.
  const city = open.find((c) => (!c.detail!.buy_tile_blocker && c.detail!.buyable_tiles.some((t) => t.price <= gold))
    || c.detail!.options.some((o) => (o.buy_cost ?? Infinity) <= gold && mayAdviseBuying(v, c, o.item, orders)));
  if (!city) return null;
  return { key: 'gold', kind: 'gold', title: 'Spend your Gold',
    why: `${have} Spend it on a ${v.hire ? '' : 'unit, '}building or tile instead of saving it.`,
    ...cityBuildSteps(selection, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
      { instruction: 'Buy what the city needs most.', target: null }) };
}

/**
 * The AI's plan upgrades one of your units and you can afford it now (core `rules::units::upgrade`). The upgrade
 * button sits in the unit's Improve section, so players who never select an old unit never see it.
 */
function upgradeTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[], plan: readonly Order[] | null): Tip | null {
  const planned = (plan ?? []).flatMap((o) => (o.type === 'UpgradeUnit' && !orders.some((q) => 'unit' in q && q.unit === o.unit) && !held.some((q) => q.type === 'UpgradeUnit' && q.unit === o.unit) ? [o.unit] : []));
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  // What this turn's orders leave, as on the unit's card.
  const spend = pendingSpend(v, [...orders], []);
  for (const id of planned) {
    const unit = v.units.find((u) => u.id === id && u.owner === v.me && u.occupation_lock == null);
    if (!unit) continue;
    const { gold, stock } = spend.available({ type: 'UpgradeUnit', unit: id });
    const check = upgradeCheck(unit, v, gold, stock);
    const liveTarget = check && !check.blocker && check.cost != null ? check.to : null;
    // A doomed unit's card offers no Upgrade (#1632), unless the upgrade itself saves it.
    if (cityFireIsLethal(cityFireView(v, orders), unit) && !upgradeSaves(cityFireView(v, orders), unit, liveTarget)) continue;
    if (!check || check.blocker || check.cost == null) continue;
    const name = itemName({ kind: 'Unit', unit: unit.kind }, faction), to = itemName({ kind: 'Unit', unit: check.to }, faction);
    const priceText = upgradePrice(v, check);
    return { key: 'upgrade', kind: 'upgrade', title: `Upgrade your ${name}`,
      why: `Your ${name} can upgrade to ${to} ${priceText}.`, detail: spendingNote(v, orders),
      current: selection?.kind === 'unit' && selection.id === unit.id ? 1 : 0,
      steps: [{ instruction: `${click(touch)} your ${name}.`, target: tile(unit.pos) },
        { instruction: `${click(touch)} Upgrade to ${to}.`, key: touch ? undefined : 'U', target: { kind: 'control', name: 'upgrade' } }] };
  }
  return null;
}

/** Said with any advice to spend while a mission saves Gold. */
const spendingNote = (v: PlayerView, orders: readonly Order[]) => savingWarning(v, orders) ?? undefined;

/** Mission trees: a mission can be begun and none is under way. Once one is, the sidebar's own quiet line is enough. */
function missionTip(v: PlayerView, touch: boolean, orders: readonly Order[], held: readonly Order[], selection: { kind: string } | null): Tip | null {
  // The missions it points at are off the screen while a city is open.
  if (v.finished || selection?.kind === 'city') return null;
  // This Turn already asks for it, and the turn can't end without it.
  if (missionDecision(v, held, orders)) return null;
  const { ready, active } = missionSummary(v, orders);
  if (!ready.length || active.length || refusedAmong(held, orders).some((o) => o.type === 'PursueMission')) return null;
  return { key: 'mission:begin', kind: 'mission', title: 'Begin a mission',
    why: `Missions score VP. ${ready.length === 1 ? `“${ready[0]!.text.name}” is open to you: choose a city` : `${ready.length} are open to you: choose one and the city`} to do it in.`,
    detail: 'The city starts on it at once. You can work on two missions at a time. A mission to take a city keeps the cities it names once it begins. You can move or stop one from its card.',
    steps: [{ instruction: `${click(touch)} the mission line beside the map.`, target: { kind: 'control', name: 'missions' } }] };
}

/** The one step of a mission its city never takes by itself: which world wonder, and where. A city with other work queued asks nothing, so it is said here. `at`: only for this city (its turn decision, advisorModel.ts). */
export function missionWonderTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], at?: number): Tip | null {
  if (v.finished) return null;
  const node = missionSummary(v, orders).active.find((n) => (at === undefined || n.view?.city === at) && wonderToChoose(v, n, orders) === 'now');
  const city = node && v.cities.find((c) => c.id === node.view?.city);
  if (!city) return null;
  return { key: `missionWonder:${node.chapter}-${node.route}`, kind: 'missionWonder', title: `Start the wonder for “${node.text.name}”`,
    why: `Only you can start the wonder in ${city.name}.`,
    ...cityBuildSteps(selection, city, openCityStep(v, touch, selection, city),
      { instruction: 'Choose a world wonder to build.', target: { kind: 'control', name: 'wonders' } }) };
}

/** The same for a great deed, which no city starts by itself: its landmark, in the city the mission's card opens, or its own action beside the map. */
function missionDeedTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[]): Tip | null {
  if (v.finished) return null;
  const node = missionSummary(v, orders).active.find((n) => n.text.great_deed !== undefined && !n.view?.deeds?.[n.text.great_deed]?.done);
  if (!node) return null;
  const tip = (act: string): Omit<Tip, 'steps'> => ({ key: `missionDeed:${node.chapter}-${node.route}`, kind: 'missionDeed', title: `${act} for “${node.text.name}”`, why: 'This mission needs it, and only you can start it.' });
  // A refused order for the deed itself still holds its button.
  const build = deedToStart(v, node, held);
  if (build) {
    const name = `the ${itemName(build.item, v.players.find((p) => p.id === v.me)?.faction)}`;
    return { ...tip(`Start ${name}`), ...cityBuildSteps(selection, build.city, openCityStep(v, touch, selection, build.city), { instruction: `Choose ${name}.`, target: { kind: 'control', name: 'landmark' } }) };
  }
  // The action's button is off the screen while a city is open.
  const row = selection?.kind === 'city' ? null : goalRow(v, held);
  if (row?.type !== 'action' || row.ordered || row.why || row.dialog === 'TombPause') return null;
  return { ...tip(row.label), steps: [{ instruction: `${click(touch)} ${row.label}.`, target: { kind: 'control', name: 'greatDeed' } }] };
}

/** The mission still has work of its own to start or under way, so its city is not at rest: a wonder, a landmark or the great deed's action. */
function deedWorks(v: PlayerView, node: MissionNode, orders: readonly Order[]): boolean {
  if (chosenMissionBuild(v, node, orders)) return true;
  if (node.text.great_deed === undefined || node.view?.deeds?.[node.text.great_deed]?.done) return false;
  const row = goalRow(v, orders);
  return !!deedToStart(v, node, orders) || (row?.type === 'action' && (!row.why || row.dialog === 'TombPause'));
}

/** Its city has done what it can: what is left of a mission is said once in a while, with the way to its card, where it is moved or stopped. */
function missionRestTip(v: PlayerView, touch: boolean, orders: readonly Order[], selection: { kind: string } | null): Tip | null {
  // The missions it points at are off the screen while a city is open.
  if (v.finished || selection?.kind === 'city') return null;
  const node = missionSummary(v, orders).active.find((n) => n.view?.deeds?.length && !allDone(n.view.deeds) && !n.view.next && !n.order && wonderToChoose(v, n, orders) !== 'now' && !deedWorks(v, n, orders));
  const left = node && deedsLeft(node, true), city = node && cityOf(v, node.view);
  if (!left || !city) return null;
  // A city already taken comes first: its Peace or its hold is the next thing to do.
  const open = node.view?.targets?.filter((t) => !t.done) ?? [], named = open.find((t) => t.taken !== undefined) ?? open.find((t) => t.way) ?? open[0];
  const demand = node.view?.demand?.done ? undefined : node.view?.demand, noWay = open.length > 0 && open.every((t) => t.taken === undefined && !t.way);
  return { key: `missionRest:${node.chapter}-${node.route}`, kind: 'missionRest', title: `Finish “${node.text.name}”`,
    why: `${city} has nothing to build for it now. Still to do: ${left}.`,
    detail: noWay ? `Your army knows no way to ${orList(open.map((t) => t.name))} now. Wait for one to open, or stop the mission from its card.`
      : named ? `${named.name}: ${targetWords(named, node.text.terms, v.turn)}.` : demand ? `${demandWords(v, demand)}.` : 'You can move or stop the mission from its card.',
    steps: [{ instruction: `${click(touch)} the mission beside the map.`, target: { kind: 'control', name: 'mission', value: `${node.chapter}-${node.route}` } }] };
}

/** An order to `team` is queued this turn. Pass every queued order: a refused one still takes its place. */
const ordered = (v: PlayerView, orders: readonly Order[], team: TeamId) =>
  orders.some((o) => ((o.type === 'ProposeTreaty' || o.type === 'ProposeSettlement') && o.to === team) || (o.type === 'DeclareWar' && o.against === team)
    || (o.type === 'GiveGold' && v.players.find((p) => p.id === o.to)?.team === team));
/** Already talking to `team` this turn: an order queued to it, or an offer either way still open. */
const talking = (v: PlayerView, orders: readonly Order[], team: TeamId) => ordered(v, orders, team)
  || (v.diplomacy?.proposals ?? []).some((p) => (p.from === v.team && p.to === team) || (p.from === team && p.to === v.team));
/** The race leader other than your team, once it holds half its VP target (the public VP track). An empire you
 * haven't met stays unnamed, as in the Victory race, so it gives no reason here. */
function raceLeader(v: PlayerView): TeamStanding | null {
  const lead = v.standings.filter((s) => s.team !== v.team && isTeamAlive(v, s.team))
    .sort((a, b) => b.vp * a.target - a.vp * b.target)[0];
  return lead && lead.vp * 2 >= lead.target && !unmetTeam(v, lead.team) ? lead : null;
}
// "Race leader: Mongols" reads right for singular and plural empire names alike.
const leads = (v: PlayerView, s: TeamStanding) => `Race leader: ${empireTitle(v, s.team)}, ${s.vp} of ${s.target} VP.`;
// One step, as the deals lesson: the card hides while Diplomacy is open, so a second step there would never show;
// `touch` chooses only the verb.
const diplomacySteps = (touch: boolean, team: TeamId, name: string, then: string): AdvisorStep[] => [{
  instruction: `${click(touch)} ${name} in the rivals list, then ${then}${then.endsWith('?') ? '' : '.'}`,
  target: { kind: 'control', name: 'rivalRow', value: String(team), ...(/Make a deal/.test(then) && { part: 'deal' as const }) },
}];

/** Skip pending or refused offers. An unavailable quote leaves the advice unpriced. */
type DealPrice = (team: TeamId, kind: TreatyKind) => number | 'refused' | null;
const unknownPrice: DealPrice = () => null;
/** The deal table's steps: when they ask for Gold, its own button fills it in. At War the table has only Peace, so there is nothing to pick; at Peace it opens on the first agreement they could sign. */
const dealAct = (touch: boolean, kind: 'Peace' | 'Alliance', gold: number) => kind === 'Peace'
  ? `${click(touch)} Make a deal, then ${click(touch).toLowerCase()} ${gold > 0 ? 'What would it take?' : 'Offer Peace.'}`
  : `${click(touch)} Make a deal${gold > 0 ? ',' : ' and'} add ${kind} if it isn’t already on the table${gold > 0 ? `, then ${click(touch).toLowerCase()} What would it take?` : '.'}`;
/** The Gold in a price (0 when nothing is asked or it isn't known). */
const goldAsked = (price: number | 'refused' | null) => (typeof price === 'number' ? price : 0);
/** `act` after another step in the same sentence. */
const thenAct = (act: string) => act.charAt(0).toLowerCase() + act.slice(1).replace(/\.$/, '');

/** The AI's plan offers Peace to an empire you are at War with (core `diplomacy`; AI `wants_peace`). */
function peaceTip(v: PlayerView, touch: boolean, held: readonly Order[], plan: readonly Order[] | null, dealPrice: DealPrice = unknownPrice): Tip | null {
  const offer = (plan ?? []).find((o): o is Extract<Order, { type: 'ProposeTreaty' | 'ProposeSettlement' }> => (o.type === 'ProposeSettlement' || (o.type === 'ProposeTreaty' && o.kind === 'Peace'))
    && relationWith(v, o.to)?.state === 'War'
    // An imposed Peace replaces any open offer.
    && !(o.type === 'ProposeSettlement' && o.impose ? ordered : talking)(v, held, o.to) && (!!settlementFront(v, o.to) || dealPrice(o.to, 'Peace') !== 'refused'));
  if (!offer) return null;
  const name = withThe(empireTitle(v, offer.to)), limited = !!settlementFront(v, offer.to);
  const theirs = teamArmy(v, offer.to), mine = teamArmy(v, v.team);
  const leader = raceLeader(v);
  // Limited wars: this Peace settles cities, not Gold, so its table has neither treaties to pick nor a price to ask.
  const gold = limited ? 0 : goldAsked(dealPrice(offer.to, 'Peace'));
  const costs = gold ? `costs ${thousands(gold)} Gold and ` : '';
  const why = theirs > mine
    ? `Army points: ${thousands(theirs)} for ${headNameIfMet(v, offer.to)}, ${thousands(mine)} for you. ${gold ? `For ${thousands(gold)} Gold, they stop attacking and you can rebuild.` : "They can't attack you at Peace, so you can rebuild."}`
    : leader && leader.team !== offer.to && relationWith(v, leader.team)?.state !== 'Alliance'
      ? `${leads(v, leader)} Peace with ${name} ${costs}frees your army to stop ${withThe(empireTitle(v, leader.team))}.`
      : `Peace with ${name} ${costs}frees your army for other work.`;
  const imposing = offer.type === 'ProposeSettlement' && !!offer.impose;
  const act = imposing ? `${click(touch)} Make a deal, choose which cities to keep${offer.concession ? ' and what they pay' : ''}, then select ${imposeButtons(v, offer.to)}.`
    : limited ? `${click(touch)} Make a deal, choose who keeps each city${offer.type === 'ProposeSettlement' && offer.concession ? ' and what is paid' : ''}, then send it.` : dealAct(touch, 'Peace', gold);
  return { key: `peace:${offer.to}`, kind: 'peace', title: imposing ? `Impose Peace on ${name}` : `Make Peace with ${name}`, why: imposing ? 'All their cities are occupied, so they can’t refuse your terms.' : why,
    steps: diplomacySteps(touch, offer.to, name, thenAct(act)) };
}

/** The AI's plan offers an Alliance (AI `diplomacy`: allies against the race leader, or for safety). */
function allyTip(v: PlayerView, touch: boolean, held: readonly Order[], plan: readonly Order[] | null, dealPrice: DealPrice = unknownPrice): Tip | null {
  // The AI's plan declares War on the race panel's coalition target and offers an Alliance to one of its enemies: that
  // is the strip's Join the coalition, one confirm for both (`RivalWin.tsx`).
  // With every ally's place taken by an order from you, its button declares War alone.
  const coalition = coalitionTarget(v), allies = coalition ? unqueuedTeams(v, [...held], coalition.offers.map((o) => o.team)) : [];
  if (coalition && !v.finished && !v.continued_after_victory && coalition.declare && 'action' in coalition.declare
    && (plan ?? []).some((o) => o.type === 'DeclareWar' && o.against === coalition.team)
    && (plan ?? []).some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && coalition.offers.some((x) => x.team === o.to))
    && !talking(v, held, coalition.team) && allies.length > 0) {
    // Name the button the strip really shows (`joinButtonLabel`): Declare War and join only when the click adds you to the pact.
    const label = joinButtonLabel(v, coalition.team, allies, held);
    const joins = label === DECLARE_AND_JOIN;
    return { key: `ally:coalition:${coalition.team}`, kind: 'ally', title: joins ? `Join the coalition against ${headNameIfMet(v, coalition.team)}` : `Declare War on ${headNameIfMet(v, coalition.team)} with allies`,
      why: `${coalitionLine(v, coalition)} ${joins ? 'Joining' : 'This'} declares War on them and offers an Alliance to others already fighting them.`,
      steps: [{ instruction: `${click(touch)} ${label} under their row in the Victory race.`, target: { kind: 'control', name: 'coalition' } }] };
  }
  const offer = (plan ?? []).find((o): o is Extract<Order, { type: 'ProposeTreaty' }> => o.type === 'ProposeTreaty' && o.kind === 'Alliance'
    && relationWith(v, o.to)?.state === 'Peace' && !talking(v, held, o.to) && dealPrice(o.to, 'Alliance') !== 'refused');
  if (!offer) return null;
  const name = withThe(empireTitle(v, offer.to));
  const leader = raceLeader(v);
  const why = leader && leader.team !== offer.to && relationWith(v, leader.team)?.state !== 'Alliance'
    ? `Ally with ${name} to stop the race leader, ${withThe(empireTitle(v, leader.team))} (${leader.vp} of ${leader.target} VP).`
    : `${upperFirst(name)} would help you if you are attacked.`;
  const gold = goldAsked(dealPrice(offer.to, 'Alliance'));
  const act = dealAct(touch, 'Alliance', gold);
  const action = v.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.to === offer.to && a.order.kind === 'Alliance');
  // What they ask is paid now; the upkeep follows each turn.
  const cost = action ? allianceCost({ ...action, cost: action.cost + gold }, v) : gold ? `${thousands(gold)} Gold now` : '';
  return { key: `ally:${offer.to}`, kind: 'ally', title: `Ally with ${name}`, why: `${why}${cost ? ` It costs ${cost}.` : ''}`,
    steps: diplomacySteps(touch, offer.to, name, thenAct(act)) };
}

const teamsAtWar = (v: PlayerView, a: TeamId, b: TeamId) => !!v.diplomacy?.relations.some((r) => ((r.a === a && r.b === b) || (r.a === b && r.b === a)) && r.state === 'War');

/** The AI's coalition Gold (AI `plan_coalition_gift`): a little Gold to a partner at War with the race leader. */
function aidTip(v: PlayerView, touch: boolean, orders: readonly Order[], held: readonly Order[], plan: readonly Order[] | null): Tip | null {
  const leader = raceLeader(v);
  if (!leader) return null;
  for (const o of plan ?? []) {
    if (o.type !== 'GiveGold') continue;
    // The plan does not say whether this is military aid or a mission gift.
    if (pursuingGift(v, orders)) return null;
    const team = v.players.find((p) => p.id === o.to && p.alive)?.team;
    if (team === undefined || team === v.team || team === leader.team || !teamsAtWar(v, team, leader.team) || talking(v, held, team)) continue;
    const name = withThe(empireTitle(v, team));
    return { key: 'aid', kind: 'aid', title: `Give Gold to ${name}`,
      why: `${leads(v, leader)} ${thousands(o.amount)} Gold helps ${name} keep fighting ${withThe(empireTitle(v, leader.team))}.`, detail: spendingNote(v, orders),
      steps: diplomacySteps(touch, team, name, `${click(touch).toLowerCase()} Give Gold and send ${thousands(o.amount)} Gold`) };
  }
  return null;
}

/** Byzantium: a rival city it can buy now with the Gold it has (core `buy_city`), cheapest first. */
function buyTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], held: readonly Order[]): Tip | null {
  if (queuedBuy(orders)) return null;
  // A refused one still stands in its city's panel, in the button's place.
  const refused = queuedBuy(held)?.city;
  const best = (v.city_buys ?? []).filter((b) => b.buyer === v.me && !b.blocker && b.city !== refused && b.price <= goldForCity(v, orders))
    .sort((a, b) => a.price - b.price || a.city - b.city)[0];
  const city = best && v.cities.find((c) => c.id === best.city);
  if (!best || !city) return null;
  const owner = empireOfPlayer(v, city.owner);
  const inCity = selection?.kind === 'city' && selection.id === city.id;
  return { key: 'buy', kind: 'buy', title: `You can buy ${city.name}`,
    why: `${city.name} touches your land and costs ${thousands(best.price)} Gold. ${upperFirst(withThe(owner))} ${verbFor(owner, 'get')} the Gold, and the city becomes yours when the turn ends.`, detail: spendingNote(v, orders),
    current: inCity ? 1 : 0,
    steps: [{ instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
      { instruction: `${click(touch)} Buy ${city.name}.`, target: { kind: 'control', name: 'buyCity' } }] };
}

/** The support tip as a suggestion, or null. It answers a city alarm, so the advisor checks it before the turn's alarms too. */
export function supportSuggestion(view: PlayerView, saved: TipLog, touch = false, selection: { kind: string; id: number } | null = null, orders: readonly Order[] = [], plan: readonly Order[] | null = null, held: readonly Order[] = orders): Suggestion | null {
  if (view.turn < 3) return null;
  const log = effectiveTipLog(saved, view.turn);
  const tip = supportTip(view, log, touch, selection, orders, held, plan);
  return tip && { id: `tip:${tip.key}`, title: tip.title, why: tip.why, detail: tip.detail, steps: tip.steps, current: tip.current ?? 0, acknowledge: true, tip: true, ...(tip.keepClear ? { keepClear: tip.keepClear } : {}) };
}

/** The tip to show now, or null. A tip already shown this turn keeps showing until the player dismisses it.
 *  `orders` are the accepted ones, for what you can afford; `held` adds the refused ones, which still take their places.
 *  `only`: the kinds to choose from. */
export function strategyTip(view: PlayerView, saved: TipLog, touch = false, selection: { kind: string; id: number } | null = null, orders: readonly Order[] = [], placingTile: number | null = null, locks: LockLog = {}, events: readonly Event[] = [], plan: readonly Order[] | null = null, dealPrice: DealPrice = unknownPrice, held: readonly Order[] = orders, only?: ReadonlySet<TipKind>): Suggestion | null {
  if (view.turn < 3) return null;
  // A log from a later turn than now belongs to another game: start clean (noteTip clears it when the next tip shows).
  const log = effectiveTipLog(saved, view.turn);
  // A city may fall this turn, so support advice goes first even after a recent tip.
  const support = only ? null : supportSuggestion(view, saved, touch, selection, orders, plan, held);
  if (support) return support;
  // An early War declared on you is shown the turn it arrives, past the rationing: it comes once per declaration.
  // `live`: what each city can still pay for. `open`: that, without the builds a refused order already holds.
  const refused = refusedAmong(held, orders), live = viewAdvised(view, orders), open = withoutRefusedBuilds(live, refused);
  const early = earlyWarTip(open, touch, selection, events, plan, orders);
  const tips = [missionTip(view, touch, orders, held, selection), missionWonderTip(view, touch, selection, orders), missionDeedTip(view, touch, selection, orders, held), garrisonTip(view, locks, orders), warTip(open, touch, selection, events, plan, orders), borderTip(open, touch, selection, orders, held, plan), armyTip(view), airDefenseTip(open, touch, selection, orders, held, events), defenderTip(live, touch, selection, orders, held, plan), healTip(view, touch, selection, orders, held), siegeTip(view, touch, selection, orders, held), foodTip(open, touch, selection, orders), only ? growthTip(open, touch, selection, orders) : null, resourceTip(view, touch, selection, orders, held, placingTile), missionRestTip(view, touch, orders, selection), upgradeTip(view, touch, selection, orders, held, plan), peaceTip(view, touch, held, plan, dealPrice), allyTip(view, touch, held, plan, dealPrice), aidTip(view, touch, orders, held, plan), buyTip(view, touch, selection, orders, held), goldTip(view, touch, selection, orders, held, plan)].filter((t): t is Tip => !!t && (!only || only.has(t.kind)));
  const tip = early
    ?? tips.find((t) => tipRationState(log, t.key, t.kind, view.turn).status === 'active-this-turn')
    ?? tips.find((t) => tipRationState(log, t.key, t.kind, view.turn).status === 'ready');
  if (!tip) return null;
  return { id: `tip:${tip.key}`, title: tip.title, why: tip.why, detail: tip.detail, steps: tip.steps, current: tip.current ?? 0, acknowledge: true, tip: true, ...(tip.keepClear ? { keepClear: tip.keepClear } : {}) };
}
