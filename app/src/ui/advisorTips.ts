/**
 * Situational advice: a short reason drawn from what this seat can see, then what to do about it (user, 2026-11-25:
 * "you should think about building up your army or you might get attacked", "build a city to get iron", "purchase a
 * tile to get iron"). The failure mode is repetitive advice, so every tip is rationed: one key per situation, a
 * cooldown per key, a gap between any two tips, and a tip shows only while its situation still holds.
 */
import { distance, hexAt, hexEq, neighbors } from '../hex';
import { attacksInMelee, buildingStatsFor, builtInSiege, isNoGoldPlayer, itemKey, itemName, sameItem, SIEGE_USES_IRON, techName, UNIT_STATS, unitClass, wallLevelLabel } from '../data';
import { isIndustryMode } from '../industry';
import { siegeTier } from '../combat';
import { airState, airUpgrades, guardRange } from '../airWing';
import { cityFireIsLethal, upgradeSaves } from '../cityFire';
import { fixClause, suppliesAny, withArticle, withThe } from '../resources';
import { siegeBlocker, upgradeCheck } from './UnitImprovements';
import { pendingSpend } from './productionPurchases';
import { effectiveProduction, productionQueue } from '../orders';
import { isExploring } from '../automation';
import { clicksTo, clicksToCity, tileCycle } from '../map/tileCycle';
import { empireOfPlayer, empireTitle, headNameIfMet, isTeamAlive, unmetTeam } from '../empires';
import { pluralName, upperFirst, verbFor } from '../plural';
import { isBarbarian, ownerName } from '../barbarians';
import { atWar, isThreat, relationWith, unqueuedTeams } from '../diplomacy';
import { captureForecast, citiesUnderAttack, forceText } from '../siege';
import type { CityView, Event, Hex, Order, PlayerView, ProductionItem, ProductionOption, Resource, TeamId, TeamStanding, TreatyKind, UnitKind, UnitView } from '../types';
import type { AdvisorStep, Suggestion } from './advisorModel';
import { queuedBuy, withoutBuy } from '../buyCity';
import { freeGold } from '../deals';
import { allianceCost, coalitionLine, coalitionTarget, DECLARE_AND_JOIN, joinButtonLabel } from '../rivalWin';
import { ERA_COUNT, RULES, eraName } from '../data';
import { priceLabel, scoresByItself, theCard, unpaidCards, goldShort, type AgeCardState } from '../celebrate/ageCardText';
import { availableWords, pointsAvailable, recommendedCard, turnsToScore, vpWords } from '../pointsAvailable';
import { ageCards as playCards } from '../ageCards';
import { payDanger, strongerRivalClose, teamArmy } from '../payDanger';
import { isScoreGame, scoreTurnLimit, thousands } from '../score';
import { foodEaten, isProvinceManagedMember } from '../provinces';
import { allDone, cityOf, deedsLeft, missionAt, missionSummary, pursuingGift, missionsOn, savingFor, savingWarning, wonderToChoose } from '../missions/model';

/** A build a tip may name: one short of a resource, or a unit with no room, can't start or be bought now. */
const canStart = (o: ProductionOption) => !o.resource_blocker && !o.no_room;

export { payDanger } from '../payDanger';

/**
 * Turns before a tip of the same kind may show again (and only if its situation still holds). Each repeat of a kind
 * doubles its wait, so advice the player chose not to follow fades instead of nagging.
 */
export const TIP_COOLDOWN = { card: 8, goal: 20, mission: 25, missionWonder: 10, missionRest: 25, cardRisk: 15, cardSave: 20, ageNear: 25, army: 25, war: 30, airDefense: 25, heal: 15, food: 20, resource: 20, gold: 20, buy: 20, upgrade: 20, offer: 1, garrison: 25, defender: 20, siege: 25, peace: 25, ally: 25, aid: 20, support: 0, limit: 4 } as const;
/** Turns between any two different tips, so advice never piles up. (An enemy army at a city is This Turn's alarm, not a tip.) */
export const TIP_GAP = 4;
/** Turn last shown, per tip key; `#<kind>` counts how often that kind has shown this game. */
export type TipLog = Readonly<Record<string, number>>;
/** First turn this browser saw each unit locked against a rival, keyed by unit and rival id. */
export type LockLog = Readonly<Record<string, number>>;
export const tipKind = (key: string) => key.split(':')[0];
export type TipKind = keyof typeof TIP_COOLDOWN;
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

/** Determine whether a tip is already showing this turn, ready, on kind cooldown, or waiting on the inter-tip gap. */
export function tipRationState(log: TipLog, key: string, kind: TipKind, turn: number): TipRationState {
  if (log[key] === turn) return { status: 'active-this-turn' };
  const shown = Object.entries(log).filter(([k]) => !k.startsWith('#'));
  const lastOfKind = Math.max(-Infinity, ...shown.filter(([k]) => tipKind(k) === kind).map(([, t]) => t));
  const wait = TIP_COOLDOWN[kind] * 2 ** Math.max(0, (log[`#${kind}`] ?? 0) - 1);
  if (turn - lastOfKind < wait) return { status: 'cooling-down', untilTurn: lastOfKind + wait };
  // Points on offer (an Age card, a faction act) skip the gap (#2147): the end-turn check stops on them, so another
  // recent tip must not leave the advisor saying "End the turn" first. Their own cooldowns still apply.
  if (kind !== 'goal' && kind !== 'card' && kind !== 'limit') {
    const lastOther = Math.max(-Infinity, ...shown.filter(([k]) => k !== key && k !== 'limit').map(([, t]) => t));
    if (turn - lastOther < TIP_GAP) return { status: 'gap-blocked', untilTurn: lastOther + TIP_GAP };
  }
  return { status: 'ready' };
}
interface Tip { key: string; kind: TipKind; title: string; why: string; detail?: string; steps: AdvisorStep[]; current?: number; keepClear?: Hex[] }

const ownCities = (v: PlayerView) => v.cities.filter((c) => c.owner === v.me);
// Province members can switch to manual builds. Colonies never can.
const buildCities = (v: PlayerView) => ownCities(v).filter((c) => !c.detail?.colony);
const rivalTeam = (v: PlayerView, owner: number) => v.players.find((p) => p.id === owner)?.team !== v.team;
const nearest = <T extends { pos: Hex }>(items: T[], at: Hex) => [...items].sort((a, b) => distance(a.pos, at) - distance(b.pos, at))[0];
const click = (touch: boolean) => (touch ? 'Tap' : 'Click');

/**
 * The step that opens a city by clicking its tile. Clicks on a tile select its own units and aircraft before the city
 * (`tileCycle`). With one of its units in hand (mouse), the unit card's "Open city" link opens it in one click, so the
 * step rings that link; otherwise (an aircraft, or a touch screen's short unit sheet) it counts the clicks still needed.
 */
function openCityStep(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, city: CityView): AdvisorStep {
  const n = selection ? clicksToCity(v, city.pos, selection) : 0;
  const onTile = n > 0 && tileCycle(v, city.pos).some((c) => c.kind === selection!.kind && c.id === selection!.id);
  if (onTile && !touch && selection!.kind === 'unit') return { instruction: 'Click Open city.', target: { kind: 'control', name: 'openCity', value: String(city.id) } };
  const instruction = !onTile ? `${click(touch)} ${city.name}.`
    : n === 1 ? `${click(touch)} ${city.name} again to open it.` : `${click(touch)} ${city.name} ${n} more times to open it.`;
  return { instruction, target: tile(city.pos) };
}
const tile = (hex: Hex) => ({ kind: 'tile' as const, hex });

/**
 * On desktop, CityPanel hides build and buy controls for abstracted province members until the player clicks
 * "Manage city manually". Insert that step before any picker action so the active step always points to a visible control.
 */
function cityBuildSteps(
  v: PlayerView,
  touch: boolean,
  selection: { kind: string; id: number } | null,
  orders: readonly Order[],
  phone: boolean,
  shell: ShellPage,
  city: CityView,
  openStep: AdvisorStep,
  actionStep: AdvisorStep,
): Pick<Tip, 'steps' | 'current'> {
  const inCity = selection?.kind === 'city' && selection.id === city.id;
  if (!phone && !shell && isProvinceManagedMember(v, city, orders)) {
    return {
      current: inCity ? 1 : 0,
      steps: [
        openStep,
        { instruction: `${click(touch)} Manage city manually.`, target: { kind: 'control', name: 'provinceOverride' } },
        actionStep,
      ],
    };
  }
  return { current: inCity ? 1 : 0, steps: [openStep, actionStep] };
}

function armyTip(v: PlayerView): Tip | null {
  const rival = strongerRivalClose(v);
  if (!rival) return null;
  // One key for every rival: the warning is about your army, not about who is ahead this time.
  return { key: 'army', kind: 'army', title: 'Build up your army',
    why: `Army points: ${teamArmy(v, rival.team)} for ${headNameIfMet(v, rival.team)}, ${teamArmy(v, v.team)} for you. They are close to you, and a weak army invites an attack.`,
    steps: [{ instruction: 'Build military units, or Walls in your border cities.', target: null }] };
}

function warTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], events: readonly Event[], plan: readonly Order[] | null, phone = false, shell: ShellPage = null): Tip | null {
  if (armyTip(v)) return null;
  const cities = buildCities(v).filter((city) => city.occupation_lock == null);
  const alarmed = new Set(citiesUnderAttack(v, null).map((a) => a.cityId));
  const eligible = cities.filter((city) => !alarmed.has(city.id));
  const exposed = eligible.filter((city) =>
    !v.units.some((u) => u.military && v.players.some((p) => p.id === u.owner && p.team === v.team) && hexEq(u.pos, city.pos)));
  if (!eligible.length) return null;
  const declaration = events.find((e) => e.type === 'WarDeclared' && [e.relation.a, e.relation.b].includes(v.team)
    && !e.relation.declarers.includes(v.team) && e.relation.declarers.length > 0);
  const declaredTeam = declaration?.type === 'WarDeclared' ? declaration.relation.declarers[0] : null;
  const enemies = v.units.filter((u) => u.military && u.hp > 0 && isThreat(v, u.owner) && v.players.some((p) => p.id === u.owner && p.team !== v.team));
  const threats = exposed.flatMap((city) => enemies.filter((u) => distance(u.pos, city.pos) <= 6)
    .map((u) => ({ city, unit: u, d: distance(u.pos, city.pos) })));
  if (!declaration && !threats.length) return null;
  const closest = [...threats].sort((a, b) => a.d - b.d || a.city.id - b.city.id)[0];
  const city = closest?.city ?? eligible[0];
  const owner = closest?.unit.owner ?? v.players.find((p) => p.team === declaredTeam)?.id;
  if (!city || owner == null) return null;
  const people = isBarbarian(owner) ? 'Barbarians' : withThe(empireOfPlayer(v, owner));
  const People = upperFirst(people);
  const count = enemies.filter((u) => v.players.find((p) => p.id === u.owner)?.team === v.players.find((p) => p.id === owner)?.team
    && distance(u.pos, city.pos) <= 6).length;
  const item = plan?.flatMap((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id
    ? o.type === 'SetProduction' ? [o.item] : o.queue : []).find((i) => i.kind === 'Unit' && UNIT_STATS[i.unit].military);
  const build = item?.kind === 'Unit' && UNIT_STATS[item.unit].military && city.detail?.options.some((o) => itemKey(o.item) === itemKey(item) && canStart(o)) ? item : null;
  const fallback = city.detail?.options.find((o) => o.item.kind === 'Unit' && UNIT_STATS[o.item.unit].military && canStart(o))?.item;
  return { key: `war:${city.id}`, kind: 'war', title: closest ? `Defend ${city.name}` : `${People} declared war`,
    why: count === 0 ? `${People} declared war on your team. Defend ${city.name}.`
      : `${People} ${pluralName(people) ? 'have' : 'has'} ${count} military ${count === 1 ? 'unit' : 'units'} near ${city.name}.`,
    ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, openCityStep(v, touch, selection, city),
      { instruction: build ? `Build ${itemName(build, v.players.find((p) => p.id === v.me)?.faction)}.` : 'Build a military unit.',
        target: build || fallback ? { kind: 'control', name: 'build', value: itemKey(build ?? fallback!) } : null }) };
}

/** Turns into a game when a War declared on your team still gets its own forecast card. */
export const EARLY_WAR_TURNS = 50;
/** Tiles from a city that count its enemies and its own units in the early-war forecast. */
export const EARLY_WAR_ENEMY_RANGE = 6, EARLY_WAR_OWN_RANGE = 3;

/**
 * An empire declared War on your team early in the game: the card names the city closest to its army, forecasts what
 * that army does if it all attacks (the city alarm's `captureForecast`, as if every unit stood beside the city), and
 * points at one defence: the Hard plan's defender or Walls there, else the first unit or Walls the city can start.
 * It shows only on the turn the declaration arrives, so once per declaration, and skips the tips' rationing.
 */
function earlyWarTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], events: readonly Event[], plan: readonly Order[] | null, phone = false, shell: ShellPage = null): Tip | null {
  if (v.turn > EARLY_WAR_TURNS) return null;
  const declaration = events.find((e) => e.type === 'WarDeclared' && [e.relation.a, e.relation.b].includes(v.team)
    && !e.relation.declarers.includes(v.team) && e.relation.declarers.length > 0);
  if (declaration?.type !== 'WarDeclared') return null;
  const enemy = declaration.relation.declarers[0];
  const teamOf = (owner: number) => v.players.find((p) => p.id === owner)?.team;
  const army = v.units.filter((u) => u.military && u.kind !== 'Scout' && u.hp > 0 && teamOf(u.owner) === enemy);
  // The visible army decides which city it threatens; its known cities stand in only when no army is in sight.
  const marks = army.length ? army : v.cities.filter((c) => teamOf(c.owner) === enemy);
  const reach = (city: CityView) => Math.min(Infinity, ...marks.map((m) => distance(m.pos, city.pos)));
  const city = buildCities(v).filter((c) => c.occupation_lock == null).sort((a, b) => reach(a) - reach(b) || a.id - b.id)[0];
  // A city already under This Turn's alarm has its forecast on screen: a tip never repeats it.
  if (!city || citiesUnderAttack(v, null).some((a) => a.cityId === city.id)) return null;
  const owner = v.players.find((p) => p.team === enemy)?.id;
  if (owner == null) return null;
  const people = upperFirst(withThe(empireOfPlayer(v, owner)));
  const near = army.filter((u) => distance(u.pos, city.pos) <= EARLY_WAR_ENEMY_RANGE);
  const ring = neighbors(city.pos);
  const { forecast } = captureForecast(v, city.id, near.map((u, i) => ({ ...u, pos: ring[i % ring.length] ?? city.pos })));
  // One military unit per tile: a city holds one defender, so only units outside it count, and the rest stand beside it.
  const mine = v.units.filter((u) => u.military && u.kind !== 'Scout' && teamOf(u.owner) === v.team && distance(u.pos, city.pos) <= EARLY_WAR_OWN_RANGE);
  const garrisoned = mine.some((u) => distance(u.pos, city.pos) === 0);
  const own = mine.filter((u) => distance(u.pos, city.pos) > 0).length;
  const pull = !own ? `Move military units toward ${city.name}.`
    : `You have ${own} military ${own === 1 ? 'unit' : 'units'} within ${EARLY_WAR_OWN_RANGE} tiles: ${garrisoned ? `move ${own === 1 ? 'it' : 'them'} beside ${city.name}.`
      : own === 1 ? `move it into ${city.name}.` : `move one into ${city.name} and the rest beside it.`}`;
  const startable = (item: ProductionItem) => city.detail?.options.some((o) => itemKey(o.item) === itemKey(item) && canStart(o));
  const defends = (item: ProductionItem) => (item.kind === 'Unit' && UNIT_STATS[item.unit].military && item.unit !== 'Scout') || (item.kind === 'Building' && item.building === 'Walls');
  const planned = plan?.flatMap((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id
    ? o.type === 'SetProduction' ? [o.item] : o.queue : []).find((i) => defends(i) && startable(i));
  const options = (city.detail?.options ?? []).filter((o) => canStart(o) && defends(o.item)).map((o) => o.item);
  const build = planned ?? options.find((i) => i.kind === 'Unit') ?? options[0];
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  return { key: `war:declared:${enemy}`, kind: 'war', title: `${people} declared War`,
    why: near.length && forecast.level !== 'quiet' ? `${forceText(near.map((u) => ({ kind: u.kind, faction: v.players.find((p) => p.id === u.owner)?.faction })))} ${near.length === 1 ? 'stands' : 'stand'} near ${city.name}. If they all attack, ${city.name} ${forecast.text.startsWith('At ') ? 'is ' : ''}${forecast.text.charAt(0).toLowerCase()}${forecast.text.slice(1)}.`
      : `You see no enemy army within ${EARLY_WAR_ENEMY_RANGE} tiles of ${city.name}. It is your closest city to them.`,
    // The forecast already carries the per-turn loss; the full breakdown is on the city alarm once they arrive.
    detail: pull,
    // The card names these units and the city: it keeps them (and the city's banner) in view where it can.
    keepClear: [city.pos, ...near.map((u) => u.pos)],
    ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, openCityStep(v, touch, selection, city),
      { instruction: build ? `Build ${itemName(build, faction)}.` : 'Build a defender or Walls.',
        target: build ? { kind: 'control', name: 'build', value: itemKey(build) } : null }) };
}

function healTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[]): Tip | null {
  const enemies = v.units.filter((u) => u.military && u.hp > 0 && isThreat(v, u.owner) && rivalTeam(v, u.owner));
  const unit = v.units.filter((u) => u.owner === v.me && u.military && u.hp < 40 && u.occupation_lock == null
    // A unit already told to heal needs no reminder (it stays near the enemy while it rests).
    && u.standing_order !== 'Heal' && !orders.some((o) => o.type === 'SleepUnit' && o.unit === u.id)
    // Auto-explore pulls a hurt unit back and rests it by itself (its card offers no Heal).
    && !isExploring(u, [...orders])
    && enemies.some((enemy) => distance(u.pos, enemy.pos) <= 3)
    // City fire destroys it this turn whatever it does: no Heal to point at (the card offers none).
    && !cityFireIsLethal(v, u)).sort((a, b) => a.hp - b.hp || a.id - b.id)[0];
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
const landMilitary = (u: UnitView) => u.military && u.kind !== 'Scout' && unitClass(u.kind) !== 'Air';
const hasSiege = (u: UnitView) => !!u.siege || builtInSiege(u.kind);

const FIGHTER_KINDS = new Set(['Biplane', 'Fighter', 'JetFighter', 'StealthFighter']);
const isAirDefenceItem = (item: ProductionItem | null | undefined) => item?.kind === 'Building' && item.building === 'AirDefence';

/**
 * Struck from the air with no Fighter or Air Defence guarding your cities: Fighters intercept one strike per turn
 * as far as they strike, and Air Defence intercepts one strike per turn on its city (rules, air). When a city was
 * struck, only a Fighter or Air Defence that covers it counts; one on order in any city still quiets the tip.
 */
function airDefenseTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], events: readonly Event[], phone = false, shell: ShellPage = null): Tip | null {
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
    .flatMap((city) => (v.aircraft ?? []).filter((a) => a.owner === v.me && a.city === city.id).map((plane) => ({ city, plane })));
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
        ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, openCityStep(v, touch, selection, city),
          { instruction: `Build ${withArticle(label)}.`, target: { kind: 'control', name: 'build', value: itemKey(pick) } }),
      };
    }
  }
  if (stealth) return null;
  const tech = !v.research.known.includes('AirPower') ? 'AirPower'
    : !v.research.known.includes('GuidedMissiles') ? 'GuidedMissiles' : null;
  if (!tech || v.research.current === tech || v.research.queue?.includes(tech)) return null;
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
 * Siege do half damage to Walls. Siege is equipped on a unit in your own territory once Mathematics is known, using 1
 * Iron, and is easy to miss because it sits under the unit's Improve section. The tip names the step that is missing:
 * Mathematics, a unit to equip, Iron, or a unit back in your territory. Iron comes before the trip home: a unit is
 * sent back only when there is Iron for it to use there.
 */
function siegeTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[]): Tip | null {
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
    if (v.research.current === 'Mathematics' || v.research.queue?.includes('Mathematics')) return null;
    const open = v.research.available.some((t) => t.tech === 'Mathematics');
    const mathLabel = techName('Mathematics', isIndustryMode(v));
    return { key, kind: 'siege', title: `Research ${mathLabel} to break Walls`,
      why: `${walls} ${mathLabel} lets you equip Siege, which does more damage to ${targetWalls}.`,
      steps: open
        ? [{ instruction: `${click(touch)} Research at the top.`, target: { kind: 'control', name: 'research' } },
          { instruction: `${click(touch)} ${mathLabel}.`, target: { kind: 'control', name: 'tech', value: 'Mathematics' } }]
        : [{ instruction: `${click(touch)} Research and plan a path to ${mathLabel}.`, target: { kind: 'control', name: 'research' } }] };
  }
  const byDistance = [...mine].sort((a, b) => distance(a.pos, target.pos) - distance(b.pos, target.pos) || a.id - b.id);
  const industry = isIndustryMode(v);
  // Gold and Iron (or Steel in Industry) this turn's orders already use can block the button too, as on the unit's card.
  const spend = pendingSpend(v, [...orders], []);
  const ready = byDistance.find((u) => {
    const { gold, supply, steel, machines } = spend.available({ type: 'UpgradeSiege', unit: u.id });
    return u.siege_offer && !siegeBlocker(u, v, gold, supply, steel, machines) && !cityFireIsLethal(v, u);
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
    const { gold, supply, steel, machines } = spend.available({ type: 'UpgradeSiege', unit: u.id });
    return siegeBlocker(u, v, gold, supply, steel, machines) ? (u.siege_offer?.blocker ?? '') : '';
  });
  // A unit that city fire destroys this turn never makes the trip.
  const outside = byDistance.find((u) => u.siege_offer?.blocker?.includes('territory') && !cityFireIsLethal(v, u));
  if (industry) {
    const iv = v.industry;
    const baseSteelSpare = iv
      ? iv.steel_supply - (iv.steel_direct_used ?? 0) - (iv.steel_reserved ?? 0) - iv.machines_used - (iv.machines_reserved ?? 0)
      : 0;
    const outsideBal = outside ? spend.available({ type: 'UpgradeSiege', unit: outside.id }) : null;
    const noSteel = !!outside && SIEGE_USES_IRON && baseSteelSpare - (outsideBal?.steel ?? 0) - (outsideBal?.machines ?? 0) < 1;
    if (noSteel || blockers.some((b) => b.includes('Steel'))) {
      const forgeName = faction === 'Germany' ? 'Ruhr Foundry' : 'Forge';
      return { key, kind: 'siege', title: 'Get Steel to equip Siege',
        why: `${walls} Each unit needs 1 spare Steel to equip Siege.`,
        steps: [{ instruction: `Build a working ${forgeName} (1 Iron → 1 Steel).`, target: null }] };
    }
  } else {
    // A unit outside your borders is told about the territory first (core `rules/siege.rs`), so its blocker never
    // names Iron. Walking it home is no use with none to spare, so the Iron is checked here as well.
    const spareIron = v.supply?.find((s) => s.resource === 'Iron')?.spare ?? 0;
    const noIron = !!outside && SIEGE_USES_IRON && (spend.available({ type: 'UpgradeSiege', unit: outside.id }).supply.get('Iron') ?? 0) >= spareIron;
    if (noIron || blockers.some((b) => b.includes('Iron'))) {
      // A Levy takes new Iron too, so there is nothing to do until it ends.
      if (v.players.find((p) => p.id === v.me)?.levy?.resources.includes('Iron')) return null;
      const iron = v.supply?.find((s) => s.resource === 'Iron');
      return { key, kind: 'siege', title: 'Get Iron to equip Siege',
        why: `${walls} Each unit needs 1 spare Iron to equip Siege.`,
        steps: [{ instruction: fixClause('Iron', !!iron && suppliesAny(iron), faction), target: null }] };
    }
  }
  const home = outside && nearest(cities, outside.pos);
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

function foodTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], phone = false, shell: ShellPage = null): Tip | null {
  for (const city of buildCities(v)) {
    const detail = city.detail;
    if (!detail || city.occupation_lock != null) continue;
    const pending = orders.some((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id);
    const producing = effectiveProduction([...orders], city.id, detail.producing);
    const changed = pending && !(sameItem(producing, detail.producing) || (!producing && !detail.producing));
    const selected = producing ? detail.options.find((o) => sameItem(o.item, producing)) : null;
    const yields = changed ? producing ? selected?.yields ?? detail.yields : detail.idle_yields ?? detail.yields : detail.yields;
    if (yields.total.food - foodEaten(city) >= 0) continue;
    const faction = v.players.find((p) => p.id === v.me)?.faction;
    const option = detail.options.find((o) => o.item.kind === 'Building' && faction && (buildingStatsFor(faction, o.item.building).yields.food ?? 0) > 0)
      // A project never finishes, so a mission here would wait behind it.
      ?? detail.options.find((o) => o.item.kind === 'Project' && o.item.project === 'Food' && !missionAt(v, city.id, orders) && o.yields.total.food > yields.total.food)
      ?? detail.options.find((o) => o.item.kind === 'Improvement' && (o.improvement?.gain.food ?? 0) > 0);
    if (!option) continue;
    const name = itemName(option.item, v.players.find((p) => p.id === v.me)?.faction);
    return { key: `food:${city.id}`, kind: 'food', title: `${city.name} is starving`,
      why: city.population > 1
        ? `${city.name} loses ${2 * city.population - yields.total.food} Food a turn${!changed && detail.turns_to_starve ? ` and shrinks in ${detail.turns_to_starve} turn${detail.turns_to_starve === 1 ? '' : 's'}` : ''}.`
        : `${city.name} uses more Food than it makes.`,
      ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
        { instruction: `${option.item.kind === 'Project' ? 'Choose' : 'Build'} ${name}.`, target: { kind: 'control', name: 'build', value: itemKey(option.item) } }) };
  }
  return null;
}

/** Hostile military units within two tiles of a city: the ones that can strike it this turn. */
function strikers(v: PlayerView, city: CityView, range = 2) {
  return v.units.filter((u) => u.military && u.hp > 0 && isThreat(v, u.owner) && rivalTeam(v, u.owner) && distance(u.pos, city.pos) <= range);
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
const garrisoned = (v: PlayerView, city: CityView, except?: number) =>
  v.units.some((u) => u.owner === v.me && u.military && u.id !== except && hexEq(u.pos, city.pos));
/** Turns this kind has shown before (the count `noteTip` keeps), not counting this turn's showing. */
const shownBefore = (log: TipLog, key: string, kind: TipKind, turn: number) => (log[`#${kind}`] ?? 0) - (log[key] === turn ? 1 : 0);
/** Longer explanation for the first showings of the support tip; after that the short rule is enough. */
export const SUPPORT_EXPLAINED = 2;

/**
 * Supported defence (rules, combat "Supported defence"): the Hard plan for this seat steps a melee unit into its own
 * garrisoned city that enemies can strike this turn. Support lasts one turn, so this shows every turn it holds,
 * unrationed, until the player orders it; the first showings explain what support does and how it differs from attacking.
 */
export function supportMove(v: PlayerView, plan: readonly Order[] | null, orders: readonly Order[]): { unit: UnitView; city: CityView; enemies: UnitView[] } | null {
  for (const o of plan ?? []) {
    if (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath') continue;
    const unit = v.units.find((u) => u.id === o.unit && u.owner === v.me && u.military && attacksInMelee(u.kind) && u.occupation_lock == null);
    const city = unit && v.cities.find((c) => c.owner === v.me && hexEq(c.pos, o.to) && c.occupation_lock == null);
    if (!unit || !city || hexEq(unit.pos, city.pos) || !garrisoned(v, city, unit.id)) continue;
    // Walled-city fire that destroys the unit before anyone moves: it never arrives to support (#1647).
    if (cityFireIsLethal(v, unit)) continue;
    const enemies = strikers(v, city);
    if (!enemies.length) continue;
    // Already ordered: nothing to teach this turn.
    if (orders.some((x) => (x.type === 'MoveUnit' || x.type === 'MoveUnitPath') && x.unit === unit.id && hexEq(x.to, city.pos))) continue;
    return { unit, city, enemies };
  }
  return null;
}

function supportTip(v: PlayerView, log: TipLog, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], plan: readonly Order[] | null): Tip | null {
  const found = supportMove(v, plan, orders);
  if (!found) return null;
  const { unit, city, enemies } = found;
  const key = `support:${city.id}`;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, v.players.find((p) => p.id === v.me)?.faction);
  const first = shownBefore(log, key, 'support', v.turn) < SUPPORT_EXPLAINED;
  return { key, kind: 'support', title: `Support ${city.name}`,
    why: first ? `${enemyCount(v, enemies)} near ${city.name}. Your ${name} can support it instead of attacking.`
      : `${enemyCount(v, enemies)} near ${city.name}. Your ${name} can support it again.`,
    detail: first ? `Supporters stay on their own tile, share the city's damage and all fight back. If the garrison falls, a supporter takes its place. Support lasts one turn.` : undefined,
    current: selection?.kind === 'unit' && selection.id === unit.id ? 1 : 0,
    steps: [{ instruction: `${click(touch)} your ${name}.`, target: tile(unit.pos) },
      { instruction: touch ? `Tap ${unit.military && attacksInMelee(unit.kind) ? 'Move or attack' : 'Move'}, then tap ${city.name}.` : `Right-click ${city.name}. On a trackpad, click with two fingers.`, target: tile(city.pos) }] };
}

/**
 * Only the garrison stands between a closing enemy army and the city, and the Hard plan builds or buys a melee unit
 * there: that unit appears beside the city (its tile is taken) and can support it. A bought one arrives before combat
 * and supports the city that same turn without an order (rules 95); a built one appears after combat. The support tip
 * takes over once it stands there.
 */
function defenderTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], plan: readonly Order[] | null, phone = false, shell: ShellPage = null): Tip | null {
  for (const city of buildCities(v)) {
    if (city.occupation_lock != null || !garrisoned(v, city)) continue;
    const enemies = strikers(v, city, 3);
    if (enemies.length < 2) continue;
    if (v.units.some((u) => u.owner === v.me && u.military && attacksInMelee(u.kind) && distance(u.pos, city.pos) === 1)) continue;
    const meleeOption = (item: ProductionItem | undefined) => item?.kind === 'Unit' && UNIT_STATS[item.unit].military && attacksInMelee(item.unit)
      && city.detail?.options.some((o) => itemKey(o.item) === itemKey(item) && canStart(o));
    const bought = plan?.flatMap((o) => (o.type === 'BuyItem' && o.city === city.id ? [o.item] : []))[0];
    if (bought && meleeOption(bought)) {
      if (orders.some((o) => o.type === 'BuyItem' && o.city === city.id)) continue;
      const name = itemName(bought, v.players.find((p) => p.id === v.me)?.faction);
      return { key: `defender:${city.id}`, kind: 'defender', title: `Buy a defender for ${city.name}`,
        why: `${enemyCount(v, enemies)} near ${city.name}, and only its garrison defends it. A melee unit bought there supports it this turn.`,
        ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
          { instruction: `${click(touch)} Buy beside ${name}.`, target: { kind: 'control', name: 'buyItem', value: itemKey(bought) } }) };
    }
    const planned = plan?.flatMap((o) => (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city.id
      ? o.type === 'SetProduction' ? [o.item] : o.queue.slice(0, 1) : [])[0];
    if (planned?.kind !== 'Unit' || !UNIT_STATS[planned.unit].military || !attacksInMelee(planned.unit)) continue;
    if (!city.detail?.options.some((o) => itemKey(o.item) === itemKey(planned) && canStart(o))) continue;
    const current = effectiveProduction([...orders], city.id, city.detail?.producing ?? null);
    if (current && sameItem(current, planned)) continue;
    const name = itemName(planned, v.players.find((p) => p.id === v.me)?.faction);
    return { key: `defender:${city.id}`, kind: 'defender', title: `Add a defender beside ${city.name}`,
      why: `${enemyCount(v, enemies)} near ${city.name}, and only its garrison defends it. A unit beside ${city.name} can support it when it is attacked.`,
      ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
        { instruction: `Build ${name}. It appears beside ${city.name}.`, target: { kind: 'control', name: 'build', value: itemKey(planned) } }) };
  }
  return null;
}

function garrisonTip(v: PlayerView, locks: LockLog): Tip | null {
  const held = v.units.filter((u) => u.owner === v.me && u.occupation_lock != null
    && v.players.some((p) => p.id === u.occupation_lock && p.alive) && atWar(v, u.occupation_lock));
  const rival = held.find((u) => held.length >= 2
    || v.turn - (locks[`${u.id}:${u.occupation_lock}`] ?? v.turn) >= 10)?.occupation_lock;
  if (rival == null) return null;
  const people = withThe(ownerName(v, rival));
  return { key: `garrison:${rival}`, kind: 'garrison', title: 'Free your army',
    why: `A conquered city holds part of your army while you fight ${people}. Peace would free it.`,
    steps: [{ instruction: `Consider Peace with ${people} in Diplomacy.`, target: { kind: 'control', name: 'diplomacy' } }] };
}

function resourceTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], placingTile: number | null, preview: Hex | null = null): Tip | null {
  const cities = buildCities(v);
  if (!cities.length) return null;
  for (const s of v.supply ?? []) {
    if (!s.revealed) continue;
    const none = !(s.deposits?.length) && s.supplied.total <= 0;
    const short = (s.idle?.length ?? 0) > 0;
    if (!none && !short) continue;
    const r: Resource = s.resource;
    const reason = short ? `You are short of ${r}: ${s.idle![0]} needs it.` : `You have no ${r}, and some units and buildings need it.`;
    const free = v.tiles.map((t, i) => ({ t, pos: hexAt(i, v.width) })).filter(({ t }) => t.explored && t.resource === r && t.owner === null);
    // Buying a tile beside a city is the quickest way; the cheapest offer wins.
    // Only a purchase the city can make now: Gold in hand, no blocker, no tile already ordered there.
    const tileBought = orders.some((o) => o.type === 'BuyTile' && free.some((f) => hexEq(f.pos, o.tile)));
    if (tileBought) continue;
    const canBuy = (city: CityView) => !isNoGoldPlayer(v) && !city.detail?.buy_tile_blocker && !orders.some((o) => (o.type === 'BuyTile' || o.type === 'BuyItem') && o.city === city.id);
    const offers = cities.filter(canBuy).flatMap((city) => (city.detail?.buyable_tiles ?? []).filter((b) => b.price <= v.economy.gold).filter((b) => free.some((f) => hexEq(f.pos, b.tile))).map((b) => ({ city, ...b })))
      .sort((a, b) => a.price - b.price);
    if (offers[0]) {
      const { city, price, tile: at } = offers[0];
      const inCity = selection?.kind === 'city' && selection.id === city.id;
      // The phone previews the tile first: once it is the advised one, the last step is the aim tray's Buy.
      const previewed = placingTile === city.id && !!preview && hexEq(preview, at);
      return { key: `resource:${r}`, kind: 'resource', title: `Buy the ${r} tile near ${city.name}`,
        why: `${reason} ${city.name} can buy it for ${price} Gold; then improve it.`, current: previewed ? 3 : placingTile === city.id ? 2 : inCity ? 1 : 0,
        steps: [{ instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
          { instruction: `${click(touch)} Buy a tile.`, target: { kind: 'control', name: 'buyTile' } },
          { instruction: `${click(touch)} the ${r} tile.`, target: tile(at) },
          ...(previewed ? [{ instruction: `${click(touch)} Buy.`, target: { kind: 'control' as const, name: 'buyConfirm' as const } }] : [])] };
    }
    const site = free.map((f) => ({ ...f, city: nearest(cities, f.pos) })).filter((f): f is typeof f & { city: CityView } => !!f.city && distance(f.city.pos, f.pos) <= 8)
      .sort((a, b) => distance(a.city.pos, a.pos) - distance(b.city.pos, b.pos))[0];
    if (!site) continue;
    const settler = v.units.find((u) => u.owner === v.me && u.kind === 'Settler');
    const settlerName = settler && itemName({ kind: 'Unit', unit: settler.kind }, v.players.find((p) => p.id === v.me)?.faction ?? 'Switzerland');
    return { key: `resource:${r}`, kind: 'resource', title: `Found a city near the ${r}`,
      why: `${reason} There is unclaimed ${r} near ${site.city.name}. A city beside it can claim it and improve it.`,
      steps: [settler
        ? { instruction: `Send your ${settlerName} to found a city next to the ${r}.`, target: tile(site.pos) }
        : { instruction: `Build a Settler, then found a city next to the ${r}.`, target: tile(site.pos) }] };
  }
  return null;
}

/** Blitz: the last five turns. It is last in the list, so a defence or war tip always comes first, and it never holds another tip back. */
export function limitTip(v: PlayerView): Tip | null {
  if (!isScoreGame(v) || v.finished || v.continued_after_victory) return null;
  const left = (v.turn_limit ?? scoreTurnLimit()) - v.turn + 1;
  if (left < 1 || left > 5) return null;
  return { key: 'limit', kind: 'limit', title: 'Final turns', steps: [{ instruction: 'The Victory race shows the score.', target: { kind: 'control', name: 'race' } }],
    why: left === 1 ? 'Final turn. Only what finishes this turn scores.' : `${left} turns left. Only what finishes by then scores.` };
}

function goldTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], plan: readonly Order[] | null, phone = false, shell: ShellPage = null): Tip | null {
  const gold = v.economy.gold;
  // Swiss Gold earns interest in the treasury, so saving it is a real plan there; Inca has no Gold.
  if (v.turn < 10 || gold < 250 || isNoGoldPlayer(v) || v.players.find((p) => p.id === v.me)?.faction === 'Switzerland') return null;
  if (orders.some((o) => o.type === 'BuyItem' || o.type === 'BuyTile')) return null;
  // A mission under way asks for this Gold to be saved.
  if (savingFor(v, orders)) return null;
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  // What the Hard plan would buy for this seat, when the city can buy it now.
  const buy = plan?.flatMap((o) => {
    if (o.type !== 'BuyItem') return [];
    const city = buildCities(v).find((c) => c.id === o.city && c.occupation_lock == null);
    const option = city?.detail?.options.find((x) => itemKey(x.item) === itemKey(o.item) && canStart(x));
    return city && option ? [{ city, item: o.item }] : [];
  })[0];
  if (buy) {
    const named = itemName(buy.item, faction);
    const name = buy.item.kind === 'Unit' || buy.item.kind === 'Building' ? withArticle(named) : named;
    return { key: 'gold', kind: 'gold', title: 'Spend your Gold',
      why: `You have ${thousands(gold)} Gold. Buy ${name} in ${buy.city.name} instead of saving it.`,
      ...cityBuildSteps(v, touch, selection, orders, phone, shell, buy.city, { instruction: `${click(touch)} ${buy.city.name}.`, target: tile(buy.city.pos) },
        { instruction: `${click(touch)} Buy beside ${named}.`, target: { kind: 'control', name: 'buyItem', value: itemKey(buy.item) } }) };
  }
  // Point at your first city (usually the capital); what to buy there is the player's call.
  const city = buildCities(v)[0];
  if (!city) return null;
  return { key: 'gold', kind: 'gold', title: 'Spend your Gold',
    why: `You have ${thousands(gold)} Gold. Spend it on a unit, building or tile instead of saving it.`,
    ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, { instruction: `${click(touch)} ${city.name}.`, target: tile(city.pos) },
      { instruction: 'Buy what the city needs most.', target: null }) };
}

/**
 * The Hard plan upgrades one of your units and you can afford it now (core `rules::units::upgrade`). The upgrade
 * button sits in the unit's Improve section, so players who never select an old unit never see it.
 */
function upgradeTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], plan: readonly Order[] | null): Tip | null {
  const planned = (plan ?? []).flatMap((o) => (o.type === 'UpgradeUnit' && !orders.some((q) => 'unit' in q && q.unit === o.unit) ? [o.unit] : []));
  const faction = v.players.find((p) => p.id === v.me)?.faction;
  // What this turn's orders leave, as on the unit's card.
  const spend = pendingSpend(v, [...orders], []);
  for (const id of planned) {
    const unit = v.units.find((u) => u.id === id && u.owner === v.me && u.occupation_lock == null);
    if (!unit) continue;
    const { gold, supply, machines, steel, munitions } = spend.available({ type: 'UpgradeUnit', unit: id });
    const check = upgradeCheck(unit, v, gold, supply, machines, steel, munitions);
    const liveTarget = check && !check.blocker && check.cost != null ? check.to : null;
    // A doomed unit's card offers no Upgrade (#1632), unless the upgrade itself saves it.
    if (cityFireIsLethal(v, unit) && !upgradeSaves(v, unit, liveTarget)) continue;
    if (!check || check.blocker || check.cost == null) continue;
    const name = itemName({ kind: 'Unit', unit: unit.kind }, faction), to = itemName({ kind: 'Unit', unit: check.to }, faction);
    const priceText = isNoGoldPlayer(v) ? 'for free' : `for ${thousands(check.cost)} Gold`;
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

const turnsOf = (n: number) => `${n} ${n === 1 ? 'turn' : 'turns'}`;
/** What paying costs you beyond the price, in one short sentence: said with every recommendation to pay. */
function payRisk(v: PlayerView, c: AgeCardState): string {
  const p = c.price;
  switch (p?.price) {
    case 'Gold': return `It leaves you ${thousands(Math.max(0, v.economy.gold - p.amount))} Gold.`;
    case 'Food': return "Your cities don't grow until it is paid.";
    case 'Science': return 'Your research waits until it is paid.';
    case 'Veterans': return `It retires ${p.units === 1 ? 'one of your most experienced units' : `${p.units} of your most experienced units`} for good.`;
    case 'Supply': return `Your units that need ${p.resources.length === 1 ? p.resources[0] : 'a strategic resource'} fight weaker for ${turnsOf(p.turns)}.`;
    case 'People': return p.cities === 1 ? 'Your largest city loses half its people.' : `Your ${p.cities} largest cities lose half their people.`;
    default: return '';
  }
}
/** The same cost as a warning while exposed: "A Levy now would weaken your Iron units for 30 turns." */
function payWarning(v: PlayerView, c: AgeCardState): string {
  const p = c.price;
  switch (p?.price) {
    case 'Gold': return `Paying ${thousands(p.amount)} Gold now would leave you ${thousands(Math.max(0, v.economy.gold - p.amount))} Gold to buy defenders.`;
    case 'Food': return `A Tribute now would stop your cities growing until ${thousands(p.amount)} Food is paid.`;
    case 'Science': return `A Treatise now would stop your research until ${thousands(p.amount)} Science is paid.`;
    case 'Veterans': return `A Triumph now would retire ${p.units === 1 ? 'one of your most experienced units' : `${p.units} of your most experienced units`}.`;
    case 'Supply': return `A Levy now would weaken your ${p.resources.length === 1 ? `${p.resources[0]} units` : 'units that need a strategic resource'} for ${turnsOf(p.turns)}.`;
    case 'People': return `An Emigration now would halve the people of your largest ${p.cities === 1 ? 'city' : 'cities'}.`;
    default: return 'Paying now would weaken you while you are exposed.';
  }
}
const payable = (v: PlayerView) => unpaidCards(v).filter((c) => !scoresByItself(c.kind) && c.price);
/** The Age a Pay order names (core `Action::PayAgeCard`), or null for any other order. */
const payEra = (o: Order): number | null => (o.type === 'Action' && o.action.action === 'PayAgeCard' ? o.action.era : null);
const paying = (orders: readonly Order[]) => orders.some((o) => payEra(o) !== null);
const points = (vp: number) => (vp === 1 ? '1 VP' : `${vp} VP`);
const lowerFirst = (text: string) => `${text.charAt(0).toLowerCase()}${text.slice(1)}`;

/**
 * The next point first: an Age card that can be paid now, when paying is safe or the Hard plan pays it this turn.
 * It names the card, the price and what paying costs, and rings the card's Pay button.
 */
function cardTip(v: PlayerView, touch: boolean, orders: readonly Order[], plan: readonly Order[] | null): Tip | null {
  if (paying(orders)) return null;
  // The one choice of card the top bar's chip and the end-turn check make too: the Hard plan's card when it pays one
  // this turn (as every routine recommendation follows it), else one that scores this turn, oldest first.
  const planned = (plan ?? []).map(payEra).find((era) => era !== null) ?? null;
  const pick = recommendedCard(v, playCards(v, orders), plan);
  const card = pick ? payable(v).find((c) => c.ready && c.era === pick.era) : undefined;
  // While exposed the card waits (the `cardRisk` tip), unless the Hard plan pays it this turn: `pointsAvailable` agrees.
  if (!pick || !card?.price || (planned !== pick.era && payDanger(v))) return null;
  const later = card.nextPrice ? ` Wait for the next Age and it costs ${priceLabel(card.nextPrice)}.` : '';
  // "Available" means this turn; a Treatise or Food Tribute the stores cannot cover yet says when it scores.
  const turns = turnsToScore(v, pick);
  const title = turns === 1 ? availableWords(card.vp) : turns === null ? `Start paying ${theCard(card.name)}` : `+${card.vp} VP in about ${turnsOf(turns)}`;
  return { key: `card:${card.era}`, kind: 'card', title,
    // Emigration's price already says what it costs: no second sentence repeating it.
    why: `You can pay ${theCard(card.name)} now: ${lowerFirst(priceLabel(card.price))}, for ${points(card.vp)} kept for good. ${card.price.price === 'People' ? '' : payRisk(v, card)}`.trim(),
    detail: `Every rival sees what you paid.${later}`,
    steps: [{ instruction: `${click(touch)} Pay on the ${card.age} card in the Victory race.`, target: { kind: 'control', name: 'ageCardPay', value: String(card.era) } }] };
}

/** What a one-time faction act that scores at once costs you, in one short sentence. */
function actCost(v: PlayerView, action: 'Swarm' | 'Broadcast' | 'ScorchedEarth'): string {
  if (action === 'ScorchedEarth') {
    const n = v.actions?.scorched_earth?.improvements ?? 0;
    return `It destroys all ${n} of your tile ${n === 1 ? 'improvement' : 'improvements'}.`;
  }
  return action === 'Broadcast' ? `Every rival gains ${RULES.signalFreeTechs} free technologies.` : `You give up ${RULES.swarmPopulation} population in all, from your biggest cities first.`;
}

/**
 * A one-time faction act that scores VP at once is ready (Scorched Earth, the New Fire, Share the Learning): say so,
 * with its cost, so the points are never missed (issue 2107). It stays available, so the tip does not press for now.
 * Share the Learning waits for the turn its VP would win (`pointsAvailable`), the window the Hard plan uses.
 */
function goalTip(v: PlayerView, touch: boolean, orders: readonly Order[], shell: ShellPage = null): Tip | null {
  const act = pointsAvailable(v, orders).sources.find((s) => s.kind === 'goal');
  if (act?.kind !== 'goal') return null;
  return { key: `goal:${act.action}`, kind: 'goal', title: availableWords(act.vp),
    why: `You can ${act.title.charAt(0).toLowerCase()}${act.title.slice(1)} for ${points(act.vp)}, kept for good. ${actCost(v, act.action)}`,
    detail: 'You can wait: it stays ready.',
    // The phone shell has no goal button: the act is a row in This turn (mobile/sheets/TurnExtras.tsx::GoalTurnRow), ringed
    // once the sheet is open. The toast names the points, so it stays one line at 320 with any act and turn (#2131).
    // A timed game's medallion shows its clock, not "Turn": then it is named by what it is.
    steps: [{ instruction: shell ? `${click(touch)} ${shell.clock ? 'the turn medallion' : `Turn ${v.turn}`} for ${vpWords(act.vp)}.` : `${click(touch)} ${act.title}, then confirm.`, target: { kind: 'control', name: 'goalAction' } }] };
}

/** Mission trees: a mission can be begun and none is under way. Once one is, the sidebar's own quiet line is enough. */
function missionTip(v: PlayerView, touch: boolean, orders: readonly Order[], shell: ShellPage = null): Tip | null {
  if (!missionsOn(v) || v.finished) return null;
  const { ready, active } = missionSummary(v, orders);
  if (!ready.length || active.length) return null;
  return { key: 'mission:begin', kind: 'mission', title: 'Begin a mission',
    why: `Missions score VP. ${ready.length === 1 ? `“${ready[0]!.text.name}” is open to you: choose a city` : `${ready.length} are open to you: choose one and the city`} to do it in.`,
    detail: 'The city starts on it at once. You can work on two missions at a time. You can move or stop one from its card.',
    steps: [{ instruction: shell ? `${click(touch)} ${shell.clock ? 'the turn medallion' : `Turn ${v.turn}`} to begin a mission.` : `${click(touch)} the mission line beside the map.`, target: { kind: 'control', name: 'missions' } }] };
}

/** The one step of a mission its city never takes by itself: which world wonder, and where. A city with other work queued asks nothing, so it is said here. `at`: only for this city (its turn decision, advisorModel.ts). */
export function missionWonderTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[], phone = false, shell: ShellPage = null, at?: number): Tip | null {
  if (!missionsOn(v) || v.finished) return null;
  const node = missionSummary(v, orders).active.find((n) => (at === undefined || n.view?.city === at) && wonderToChoose(v, n, orders) === 'now');
  const city = node && v.cities.find((c) => c.id === node.view?.city);
  if (!city) return null;
  return { key: `missionWonder:${node.chapter}-${node.route}`, kind: 'missionWonder', title: `Start the wonder for “${node.text.name}”`,
    why: `Only you can start the wonder in ${city.name}.`,
    ...cityBuildSteps(v, touch, selection, orders, phone, shell, city, openCityStep(v, touch, selection, city),
      { instruction: 'Choose a world wonder to build.', target: { kind: 'control', name: 'wonders' } }) };
}

/** Its city has done what it can: what is left of a mission is said once in a while, with the way to its card, where it is moved or stopped. */
function missionRestTip(v: PlayerView, touch: boolean, orders: readonly Order[], shell: ShellPage = null): Tip | null {
  if (!missionsOn(v) || v.finished) return null;
  const node = missionSummary(v, orders).active.find((n) => n.view?.deeds?.length && !allDone(n.view.deeds) && !n.view.next && !n.order && !['now', 'soon'].includes(wonderToChoose(v, n, orders) ?? ''));
  const left = node && deedsLeft(node, true), city = node && cityOf(v, node.view);
  if (!left || !city) return null;
  return { key: `missionRest:${node.chapter}-${node.route}`, kind: 'missionRest', title: `Finish “${node.text.name}”`,
    why: `${city} has nothing to build for it now. Still to do: ${left}.`,
    detail: 'You can move or stop the mission from its card.',
    steps: [{ instruction: shell ? `${click(touch)} ${shell.clock ? 'the turn medallion' : `Turn ${v.turn}`} to see your mission.` : `${click(touch)} the mission beside the map.`, target: { kind: 'control', name: 'mission', value: `${node.chapter}-${node.route}` } }] };
}

/**
 * Around the next point, when it cannot simply be paid: a warning before paying while exposed, what an open card
 * still needs, and a reminder that prices rise when a new Age is close.
 */
function cardWatchTip(v: PlayerView, orders: readonly Order[], plan: readonly Order[] | null): Tip | null {
  if (paying(orders)) return null;
  const cards = payable(v);
  // The card the chip and the Pay tip would name (`recommendedCard`), else any ready one.
  const pick = recommendedCard(v, playCards(v, orders), plan);
  const ready = cards.find((c) => c.ready && c.era === pick?.era) ?? cards.find((c) => c.ready);
  const planned = (plan ?? []).map(payEra).find((era) => era !== null) ?? null;
  const danger = payDanger(v);
  if (ready && danger && planned !== ready.era) {
    return { key: `cardRisk:${ready.era}`, kind: 'cardRisk', title: `Wait before you pay ${theCard(ready.name)}`,
      why: `${danger} ${payWarning(v, ready)}`,
      detail: 'The card never expires. Pay it when you are safe.',
      steps: [{ instruction: `The ${ready.age} card stays in the Victory race.`, target: { kind: 'control', name: 'ageCard', value: String(ready.era) } }] };
  }
  if (ready) return null;
  // A new Age is close when you are at the front of the era race with one or two technologies left in your era.
  const front = Math.max(1, ...(v.eras ?? []).filter((e) => e.entered_by.length > 0).map((e) => e.era));
  const left = v.research.era_total - v.research.era_known;
  const rising = cards.find((c) => c.nextPrice);
  if (rising?.price && rising.nextPrice && v.research.era + 1 >= front && v.research.era + 1 < ERA_COUNT && left >= 1 && left <= 2) {
    return { key: `ageNear:${v.research.era + 2}`, kind: 'ageNear', title: 'A new Age is close',
      why: `You are ${left} ${left === 1 ? 'technology' : 'technologies'} from the ${eraName(v.research.era + 1)} era. When it begins, unpaid Age cards cost more: ${theCard(rising.name)} goes from ${priceLabel(rising.price)} to ${priceLabel(rising.nextPrice)}.`,
      steps: [{ instruction: `The ${rising.age} card is in the Victory race.`, target: { kind: 'control', name: 'ageCard', value: String(rising.era) } }] };
  }
  const card = cards[0];
  if (!card?.price) return null;
  const short = goldShort(v, card);
  const need = short !== null ? `Save ${thousands(short)} more Gold for ${theCard(card.name)}: ${priceLabel(card.price)} for ${points(card.vp)}.`
    : card.blocker ? `${card.blocker.replace(/\.$/, '')}. It is worth ${points(card.vp)}.` : null;
  if (!need) return null;
  return { key: `cardSave:${card.era}`, kind: 'cardSave', title: `Your next point: ${theCard(card.name)}`, why: need,
    detail: card.nextPrice ? `It costs ${priceLabel(card.nextPrice)} from the next Age.` : undefined,
    steps: [{ instruction: `The ${card.age} card is in the Victory race.`, target: { kind: 'control', name: 'ageCard', value: String(card.era) } }] };
}

const teamsAtWar = (v: PlayerView, a: TeamId, b: TeamId) => !!v.diplomacy?.relations.some((r) => ((r.a === a && r.b === b) || (r.a === b && r.b === a)) && r.state === 'War');
/** Already talking to `team` this turn: an order queued to it, or an offer either way still open. */
const talking = (v: PlayerView, orders: readonly Order[], team: TeamId) =>
  orders.some((o) => (o.type === 'ProposeTreaty' && o.to === team) || (o.type === 'DeclareWar' && o.against === team)
    || (o.type === 'GiveGold' && v.players.find((p) => p.id === o.to)?.team === team))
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
/** The phone shell's empire page that is open (`{ team }`, null when none), or null off the shell. */
/** The phone shell's page state the tips word their steps by: the open empire, and whether the Turn medallion shows a
 *  turn clock (a timed online game) in place of its "Turn" label. */
type ShellPage = { team: TeamId | null; clock?: boolean } | null;

// Off the phone shell, one step, as the deals lesson: the card hides while Diplomacy is open, so a second step there
// would never show; `touch` chooses only the verb.
// In the phone shell the card stays up over the empire's page, so it takes two: tap the empire's row on the Victory
// race, then the page's own control (`second`), once that empire's page is the one open.
const diplomacySteps = (touch: boolean, team: TeamId, name: string, goal: 'Peace with' | 'Alliance with' | 'Gold for', then: string, shell: ShellPage,
  second: { instruction: string; target: NonNullable<AdvisorStep['target']> }): Pick<Tip, 'steps' | 'current'> => shell ? {
  steps: [
    { instruction: `${goal} ${name}: ${click(touch).toLowerCase()} the Victory race.`, target: { kind: 'control', name: 'rivalRow', value: String(team) } },
    second,
  ],
  current: shell.team === team ? 1 : 0,
} : {
  steps: [{
    instruction: `${click(touch)} ${name} in the rivals list, then ${then}${then.endsWith('?') ? '' : '.'}`,
    target: { kind: 'control', name: 'rivalRow', value: String(team) },
  }],
};

/** Skip pending or refused offers. An unavailable quote leaves the advice unpriced. */
type DealPrice = (team: TeamId, kind: TreatyKind) => number | 'refused' | null;
const unknownPrice: DealPrice = () => null;
/** The deal table's steps: when they ask for Gold, its own button fills it in. */
const dealAct = (touch: boolean, kind: 'Peace' | 'Alliance', gold: number) => gold > 0
  ? `${click(touch)} Make a deal, pick ${kind}, then ${click(touch).toLowerCase()} What would it take?` : `${click(touch)} Make a deal and pick ${kind}.`;
/** The Gold in a price (0 when nothing is asked or it isn't known). */
const goldAsked = (price: number | 'refused' | null) => (typeof price === 'number' ? price : 0);
/** `act` after another step in the same sentence. */
const thenAct = (act: string) => act.charAt(0).toLowerCase() + act.slice(1).replace(/\.$/, '');

/** The Hard plan offers Peace to an empire you are at War with (core `diplomacy`; AI `wants_peace`). */
function peaceTip(v: PlayerView, touch: boolean, orders: readonly Order[], plan: readonly Order[] | null, shell: ShellPage = null, dealPrice: DealPrice = unknownPrice): Tip | null {
  const offer = (plan ?? []).find((o): o is Extract<Order, { type: 'ProposeTreaty' }> => o.type === 'ProposeTreaty' && o.kind === 'Peace'
    && relationWith(v, o.to)?.state === 'War' && !talking(v, orders, o.to) && dealPrice(o.to, 'Peace') !== 'refused');
  if (!offer) return null;
  const name = withThe(empireTitle(v, offer.to));
  const theirs = teamArmy(v, offer.to), mine = teamArmy(v, v.team);
  const leader = raceLeader(v);
  const gold = goldAsked(dealPrice(offer.to, 'Peace'));
  const costs = gold ? `costs ${thousands(gold)} Gold and ` : '';
  const why = theirs > mine
    ? `Army points: ${thousands(theirs)} for ${headNameIfMet(v, offer.to)}, ${thousands(mine)} for you. ${gold ? `For ${thousands(gold)} Gold, they stop attacking and you can rebuild.` : "They can't attack you at Peace, so you can rebuild."}`
    : leader && leader.team !== offer.to && relationWith(v, leader.team)?.state !== 'Alliance'
      ? `${leads(v, leader)} Peace with ${name} ${costs}frees your army to stop ${withThe(empireTitle(v, leader.team))}.`
      : `Peace with ${name} ${costs}frees your army for other work.`;
  const act = dealAct(touch, 'Peace', gold);
  return { key: `peace:${offer.to}`, kind: 'peace', title: `Make Peace with ${name}`, why,
    ...diplomacySteps(touch, offer.to, name, 'Peace with', thenAct(act), shell,
      { instruction: act, target: { kind: 'control', name: 'makeDeal', value: String(offer.to) } }) };
}

/** The Hard plan offers an Alliance (AI `diplomacy`: allies against the race leader, or for safety). */
function allyTip(v: PlayerView, touch: boolean, phone: boolean, orders: readonly Order[], plan: readonly Order[] | null, shell: ShellPage = null, dealPrice: DealPrice = unknownPrice): Tip | null {
  // The Hard plan declares War on the race panel's coalition target and offers an Alliance to one of its enemies: that
  // is the strip's Join the coalition, one confirm for both (`RivalWin.tsx`).
  const coalition = coalitionTarget(v);
  if (coalition && !v.finished && !v.continued_after_victory && coalition.declare && 'action' in coalition.declare && coalition.offers.length > 0
    && (plan ?? []).some((o) => o.type === 'DeclareWar' && o.against === coalition.team)
    && (plan ?? []).some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && coalition.offers.some((x) => x.team === o.to))
    && !talking(v, orders, coalition.team)) {
    // Name the button the strip really shows (`joinButtonLabel`): Declare War and join only when the click adds you to the pact.
    const label = joinButtonLabel(v, coalition.team, unqueuedTeams(v, [...orders], coalition.offers.map((o) => o.team)), orders);
    const joins = label === DECLARE_AND_JOIN;
    return { key: `ally:coalition:${coalition.team}`, kind: 'ally', title: joins ? `Join the coalition against ${headNameIfMet(v, coalition.team)}` : `Declare War on ${headNameIfMet(v, coalition.team)} with allies`,
      why: `${coalitionLine(v, coalition)} ${joins ? 'Joining' : 'This'} declares War on them and offers an Alliance to others already fighting them.`,
      steps: [{ instruction: phone ? `Open the Victory race, then ${click(touch).toLowerCase()} ${label}.` : `${click(touch)} ${label} under their row in the Victory race.`, target: { kind: 'control', name: 'coalition' } }] };
  }
  const offer = (plan ?? []).find((o): o is Extract<Order, { type: 'ProposeTreaty' }> => o.type === 'ProposeTreaty' && o.kind === 'Alliance'
    && relationWith(v, o.to)?.state === 'Peace' && !talking(v, orders, o.to) && dealPrice(o.to, 'Alliance') !== 'refused');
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
    ...diplomacySteps(touch, offer.to, name, 'Alliance with', thenAct(act), shell,
      { instruction: act, target: { kind: 'control', name: 'makeDeal', value: String(offer.to) } }) };
}

/** Hard's coalition Gold (AI `plan_coalition_gift`): a little Gold to a partner at War with the race leader. */
function aidTip(v: PlayerView, touch: boolean, orders: readonly Order[], plan: readonly Order[] | null, shell: ShellPage = null): Tip | null {
  const leader = raceLeader(v);
  if (!leader) return null;
  for (const o of plan ?? []) {
    if (o.type !== 'GiveGold') continue;
    // The plan does not say whether this is military aid or a mission gift.
    if (pursuingGift(v, orders)) return null;
    const team = v.players.find((p) => p.id === o.to && p.alive)?.team;
    if (team === undefined || team === v.team || team === leader.team || !teamsAtWar(v, team, leader.team) || talking(v, orders, team)) continue;
    const name = withThe(empireTitle(v, team));
    return { key: 'aid', kind: 'aid', title: `Give Gold to ${name}`,
      why: `${leads(v, leader)} ${thousands(o.amount)} Gold helps ${name} keep fighting ${withThe(empireTitle(v, leader.team))}.`, detail: spendingNote(v, orders),
      ...diplomacySteps(touch, team, name, 'Gold for', `${click(touch).toLowerCase()} Give Gold and send ${thousands(o.amount)} Gold`, shell,
        { instruction: `${click(touch)} Give Gold and send ${thousands(o.amount)} Gold.`, target: { kind: 'control', name: 'giveGold', value: String(team) } }) };
  }
  return null;
}

/** Byzantium: a rival city it can buy now with the Gold it has (core `buy_city`), cheapest first. */
function buyTip(v: PlayerView, touch: boolean, selection: { kind: string; id: number } | null, orders: readonly Order[]): Tip | null {
  if (queuedBuy(orders)) return null;
  const best = (v.city_buys ?? []).filter((b) => b.buyer === v.me && !b.blocker && b.price <= freeGold(v, withoutBuy([...orders])))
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
export function supportSuggestion(view: PlayerView, saved: TipLog, touch = false, selection: { kind: string; id: number } | null = null, orders: readonly Order[] = [], plan: readonly Order[] | null = null): Suggestion | null {
  if (view.turn < 3) return null;
  const log = effectiveTipLog(saved, view.turn);
  const tip = supportTip(view, log, touch, selection, orders, plan);
  return tip && { id: `tip:${tip.key}`, title: tip.title, why: tip.why, detail: tip.detail, steps: tip.steps, current: tip.current ?? 0, acknowledge: true, tip: true, ...(tip.keepClear ? { keepClear: tip.keepClear } : {}) };
}

/** The tip to show now, or null. A tip already shown this turn keeps showing until the player dismisses it. */
export function strategyTip(view: PlayerView, saved: TipLog, touch = false, selection: { kind: string; id: number } | null = null, orders: readonly Order[] = [], placingTile: number | null = null, locks: LockLog = {}, events: readonly Event[] = [], plan: readonly Order[] | null = null, phone = false, shell: ShellPage = null, preview: Hex | null = null, dealPrice: DealPrice = unknownPrice): Suggestion | null {
  if (view.turn < 3) return null;
  // A log from a later turn than now belongs to another game: start clean (noteTip clears it when the next tip shows).
  const log = effectiveTipLog(saved, view.turn);
  // Support must be ordered again each turn the city can be struck, so it skips the rationing and goes first.
  const support = supportSuggestion(view, saved, touch, selection, orders, plan);
  if (support) return support;
  // An early War declared on you is shown the turn it arrives, past the rationing: it comes once per declaration.
  const early = earlyWarTip(view, touch, selection, orders, events, plan, phone, shell);
  const tips = [cardTip(view, touch, orders, plan), goalTip(view, touch, orders, shell), missionTip(view, touch, orders, shell), missionWonderTip(view, touch, selection, orders, phone, shell), garrisonTip(view, locks), armyTip(view), warTip(view, touch, selection, orders, events, plan, phone, shell), airDefenseTip(view, touch, selection, orders, events, phone, shell), defenderTip(view, touch, selection, orders, plan, phone, shell), healTip(view, touch, selection, orders), siegeTip(view, touch, selection, orders), cardWatchTip(view, orders, plan), foodTip(view, touch, selection, orders, phone, shell), resourceTip(view, touch, selection, orders, placingTile, preview), missionRestTip(view, touch, orders, shell), upgradeTip(view, touch, selection, orders, plan), peaceTip(view, touch, orders, plan, shell, dealPrice), allyTip(view, touch, phone, orders, plan, shell, dealPrice), aidTip(view, touch, orders, plan, shell), buyTip(view, touch, selection, orders), goldTip(view, touch, selection, orders, plan, phone, shell), limitTip(view)].filter((t): t is Tip => !!t);
  const tip = early
    ?? tips.find((t) => tipRationState(log, t.key, t.kind, view.turn).status === 'active-this-turn')
    ?? tips.find((t) => tipRationState(log, t.key, t.kind, view.turn).status === 'ready');
  if (!tip) return null;
  return { id: `tip:${tip.key}`, title: tip.title, why: tip.why, detail: tip.detail, steps: tip.steps, current: tip.current ?? 0, acknowledge: true, tip: true, ...(tip.keepClear ? { keepClear: tip.keepClear } : {}) };
}
