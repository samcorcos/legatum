// What an aircraft in a city's hangar is doing, in plain words, and whether it needs the player (user,
// 2026-10-17, Fighter at T204: "it's not clear to me that anything happened after that"). One place
// for the Air wing card, the Return queue, This Turn and the map's range rings, so they never disagree.
import { cityAtFloor } from './bombard';
import { isOccupied } from './limitedWars';
import { RULES, UNIT_NAME, siegeBonusOf } from './data';
import { guardRange, hasUnlimitedAirRange, isFighter, readyNotice, strikeRange } from './airText';
import { distance, hexAt, hexEq, tileIndex, within } from './hex';
import { atWar, barbariansSpareMe, relationKindOf, relationWith, queuedWarTeams, warDeclaration, warQueuedLater, withQueuedWars } from './diplomacy';
import { BARBARIAN, isBarbarian, ownerName } from './barbarians';
import { UNKNOWN_EMPIRE, unmetPlayer } from './empires';
import { airOrderPlane, describeOrder, pendingAirOrder, pendingPromoteOrder, queuedAircraftDisbands } from './orders';
import { tombOnAfterOrders } from './goalCities';
import { isRazingFinalTurn } from './razeLosses';
import type { AirPick, AircraftView, BattleForecast, Breakdown, CityView, Hex, Order, PlayerView, UnitKind, UnitView } from './types';
import { airRings, type AirOverlay } from './map/airOverlay';
import { upperFirst } from './plural';
import { isIndustryMode } from './industry';
import { upgradeCosts, withThe } from './resources';
import { materialShortage } from './stockpile';
import { goldOnHand, pendingSpend } from './ui/productionPurchases';

export { isFighter, strikeRange, guardRange, readyNotice };

/** Effective strike reach for target filtering (`Infinity` for unlimited-range aircraft). */
/** How far its strikes reach, for choosing targets: everywhere for a Stealth Bomber. */
export const effectiveRange = (kind: UnitKind): number => hasUnlimitedAirRange(kind) ? Infinity : strikeRange(kind);

/** `surprise`: you are at Peace but a War declared this turn opens before the strike resolves, so the strike is legal now. */
export interface Spot { at: Hex; name: string; owner: number; team: number; city: boolean; surprise: boolean; camp?: boolean }

/** An owner in a target's name. An ally's sight shows empires you haven't met, and those stay unnamed (#2805).
 *  The no-break space keeps "Unknown empire" on one line in a target's title. */
const rowOwner = (view: PlayerView, owner: number) => unmetPlayer(view, owner) ? 'Unknown\u00a0empire' : ownerName(view, owner);

/**
 * Visible enemy military units and cities within `range` of the city, one spot per tile: a strike targets a tile, so a
 * city and its garrison are one target, named together ("Surat (Rifleman)"). `hostile` can be struck this turn: at
 * war already, or a War declared this turn (in `orders`) opens before the strike resolves, an ally it draws in included. `peaceful` needs a
 * War declaration first. An empty city down to its last population is left out: no strike can hurt it.
 */
export function spotsIn(view: PlayerView, city: CityView, range: number, orders: Order[] = []): { hostile: Spot[]; peaceful: Spot[] } {
  const teamOf = (owner: number) => view.players.find((p) => p.id === owner)?.team ?? -1;
  const units = view.units.filter((u) => u.military && u.owner !== view.me && distance(u.pos, city.pos) <= range);
  const cities = view.cities.filter((c) => c.owner !== view.me && c.visible && distance(c.pos, city.pos) <= range && !cityAtFloor(view, c));
  const kindsAt = (at: Hex) => units.filter((u) => hexEq(u.pos, at)).map((u) => UNIT_NAME[u.kind]).join(', ');
  const spots: Spot[] = [
    ...cities.map((c) => {
      const garrison = kindsAt(c.pos);
      // A city target names its empire as unit targets do, unless the city shares the name (Athens of Athens).
      // The full empire name keeps the player suffix when two rival teams share a faction ("Athens · AI 7").
      const empire = rowOwner(view, c.owner);
      return { at: c.pos, owner: c.owner, team: teamOf(c.owner), city: true, surprise: false, name: `${garrison ? `${c.name} (${garrison})` : c.name}${empire === c.name ? '' : ` · ${empire}`}` };
    }),
    ...units.filter((u, i) => !cities.some((c) => hexEq(c.pos, u.pos)) && units.findIndex((o) => hexEq(o.pos, u.pos)) === i)
      .map((u) => ({ at: u.pos, owner: u.owner, team: teamOf(u.owner), city: false, surprise: false, name: `${kindsAt(u.pos)} · ${rowOwner(view, u.owner).split(' · ')[0]}` })),
    // Rules 141: an empty barbarian camp in sight can be blown up from the air (no Gold).
    ...(view.barbarian_camps ?? []).filter((c) => c.visible && distance(c.pos, city.pos) <= range && !view.units.some((u) => hexEq(u.pos, c.pos)))
      .map((c) => ({ at: c.pos, owner: BARBARIAN, team: -1, city: false, surprise: false, camp: true, name: 'Barbarian camp' })),
  ].filter((s) => !view.players.some((p) => p.id === s.owner && p.team === view.team));
  const wars = queuedWarTeams(view, orders);
  const surprise = (s: Spot) => !atWar(view, s.owner) && wars.includes(s.team);
  return {
    hostile: spots.filter((s) => atWar(view, s.owner) || surprise(s)).map((s) => ({ ...s, surprise: surprise(s) })),
    peaceful: spots.filter((s) => !atWar(view, s.owner) && !surprise(s)),
  };
}

/** What the player answered for the aircraft. `planes`: kept as they are for `turn` only. `asleep`: Fighters stay active until damaged, Bombers wait until a target appears.
 * `healing`: resting in the hangar until full health (Heal, H), whatever comes in reach; it asks for orders again once full.
 * `healed`: planes whose Heal ended at full health when this turn's view arrived (the "Healed to full" cue, this turn only). */
export interface Hold { turn: number; planes: number[]; asleep?: number[]; healing?: number[]; healed?: number[];
  /** Of `asleep`: those the Empire view's rest button put there on `turn`, which its Undo wakes. A change by hand takes the aircraft out. */
  rested?: { turn: number; planes: number[] };
  /** What upgrades ordered on `turn` took the place of, so that taking one back restores it. */
  before?: { turn: number; planes: number[]; asleep: number[]; healing: number[] } }

/** What the rest button did this turn, without `changed`. */
export const restedWithout = (held: Hold | undefined, changed: readonly number[]): Hold['rested'] => held?.rested && { ...held.rested, planes: held.rested.planes.filter((id) => !changed.includes(id)) };

/** Whether the player has already answered this aircraft this turn by keeping it as it is. */
const isHeld = (held: Hold | undefined, view: PlayerView, plane: number) => held?.turn === view.turn && held.planes.includes(plane);
const isAsleep = (held: Hold | undefined, plane: number) => !!held?.asleep?.includes(plane);
/** On a Heal order and not yet at full health. */
export const isHealing = (held: Hold | undefined, plane: AircraftView) => !!held?.healing?.includes(plane.id) && plane.hp < 100;
/** Its Heal order just ended at full health: it needs orders again. */
export const healedToFull = (held: Hold | undefined, plane: AircraftView) => !!held?.healed?.includes(plane.id) && plane.hp >= 100;

/** The postures after an edit of the orders. A new order replaces an aircraft's posture; taking back an upgrade (`undone`) gives it back. */
export function holdAfterEdit(hold: Hold, turn: number, changed: readonly number[], upgraded: readonly number[], undone: readonly number[]): Hold {
  // Kept as they were for one turn only, and `hold` may be from an earlier one.
  const held = hold.turn === turn ? hold.planes : [];
  const old = hold.before?.turn === turn ? hold.before : { turn, planes: [], asleep: [], healing: [] };
  // An upgrade swapped for another one keeps what the first replaced; any other order ends it.
  const keep = (was: readonly number[], now: readonly number[] = []) => [...was.filter((id) => !undone.includes(id) && (!changed.includes(id) || upgraded.includes(id))), ...now.filter((id) => upgraded.includes(id) && !was.includes(id))];
  const after = (now: readonly number[] = [], was: readonly number[]) => [...now.filter((id) => !changed.includes(id)), ...was.filter((id) => undone.includes(id) && !now.includes(id))];
  const before = { turn, planes: keep(old.planes, held), asleep: keep(old.asleep, hold.asleep), healing: keep(old.healing, hold.healing) };
  return { ...hold, turn, planes: after(held, old.planes), asleep: after(hold.asleep, old.asleep), healing: after(hold.healing, old.healing), before };
}

/** When a turn's views arrive, end each Heal that reached full health (or whose plane is gone), so a plane
 * damaged again later is not silently put back on Heal; the finished ones keep the "Healed to full" cue for this turn. */
export function settleHealing(airHeld: Record<number, Hold>, views: PlayerView[], previous: PlayerView[] = []): Record<number, Hold> {
  let out = airHeld;
  for (const v of views) {
    const hold = out[v.me];
    if (!hold?.healing?.length && !hold?.healed?.length && !hold?.asleep?.length) continue;
    const before = previous.find((view) => view.me === v.me);
    const asleep = hold.asleep?.filter((id) => {
      const plane = v.aircraft?.find((a) => a.id === id);
      return plane && (!isFighter(plane.kind) || plane.hp >= (before?.aircraft?.find((a) => a.id === id)?.hp ?? 0));
    });
    const hp = new Map((v.aircraft ?? []).map((a) => [a.id, a.hp]));
    const healing = (hold.healing ?? []).filter((id) => (hp.get(id) ?? 100) < 100);
    const healed = (hold.healing ?? []).filter((id) => (hp.get(id) ?? 0) >= 100);
    out = { ...out, [v.me]: { ...hold, asleep, healing, healed } };
  }
  return out;
}

/** An idle Fighter would otherwise fly. Send a stand-down order every turn of its local Heal. */
export function withAirHealing(view: PlayerView, orders: Order[], held?: Hold, destination: 'engine' | 'map' = 'engine'): Order[] {
  if (!held?.healing?.length) return orders;
  const healing = (view.aircraft ?? []).filter((a) => a.owner === view.me && (destination === 'map' || isFighter(a.kind))
    && isHealing(held, a) && !pendingAirOrder(orders, a.id));
  return [...orders, ...healing.map((a): Order => ({ type: 'AirHeal', plane: a.id }))];
}

/** What a resting aircraft heals a turn, with a Ground Crew promotion queued this turn counted: the engine
 * applies promotions before healing (core `air::resting_heal`), so the card must not show the old rate. */
export function airRestingHeal(plane: AircraftView, orders: Order[] = []): Breakdown | null {
  const base = plane.resting_heal ?? null;
  if (!base || pendingPromoteOrder(orders, plane.id)?.perk !== 'GroundCrew' || !plane.promotion_choices?.includes('GroundCrew')) return base;
  const crew = RULES.promotion.groundCrewHeal;
  return { total: base.total + crew, parts: [...base.parts, ['Ground Crew', crew]] };
}

/** Turns a resting aircraft needs to reach full health (null: already full, or it heals nothing). */
export function airTurnsToHeal(plane: AircraftView, orders: Order[] = []): number | null {
  const rate = airRestingHeal(plane, orders)?.total ?? 0;
  return plane.hp >= 100 || rate <= 0 ? null : Math.ceil((100 - plane.hp) / rate);
}

export type AirState =
  /** An air strike, recon, upgrade, rebase or disband is queued. */
  | { kind: 'ordered'; order: Order }
  /** Enemies in range and nothing decided yet: the player may strike. */
  | { kind: 'ready'; targets: number }
  /** A Fighter with nothing to strike, or one the player chose to keep home: it intercepts by itself. `held`: answered (this turn, or asleep); otherwise it still needs orders. */
  | { kind: 'guard'; targets: number; held: boolean; asleep: boolean; healing: boolean }
  /** A Bomber with no target (or one the player chose to hold). `healing`: on a Heal order, held until full health. */
  | { kind: 'idle'; targets: number; held: boolean; asleep: boolean; healing: boolean; peaceful: Spot[] };

/** The state of one aircraft this turn. `held`: the player chose "establish air superiority" / "hold" for it. */
export function airState(view: PlayerView, city: CityView, plane: AircraftView, orders: Order[], held: Hold | undefined): AirState {
  const order = pendingAirOrder(orders, plane.id);
  if (order) return { kind: 'ordered', order };
  const { hostile: struck, peaceful } = spotsIn(view, city, effectiveRange(plane.kind), orders);
  // Barbarians never attack the Celts, so they neither wake a sleeping plane nor ask for an answer: the Strike picker
  // still lists them (`spotsIn`), but the card does not demand a decision over them.
  const spared = barbariansSpareMe(view);
  // An empty camp can be struck from the picker but never asks for an answer on its own.
  const hostile = struck.filter((s) => !s.camp && !(spared && isBarbarian(s.owner)));
  // A patrol continues through enemy sightings. Only a waiting Bomber wakes for a target.
  const asleep = isAsleep(held, plane.id) && (isFighter(plane.kind) || !hostile.length);
  // Healing holds it until full health even with a target in reach: the point is to sit the fight out.
  const healing = isHealing(held, plane);
  const isHold = isHeld(held, view, plane.id) || asleep || healing;
  if (hostile.length && !isHold) return { kind: 'ready', targets: hostile.length };
  return isFighter(plane.kind)
    ? { kind: 'guard', targets: hostile.length, held: isHold, asleep, healing }
    : { kind: 'idle', targets: hostile.length, held: isHold, asleep, healing, peaceful };
}

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? '' : 's'}`;

/** The one line of what the aircraft is doing now, with its job in plain words. */
export function airHeadline(plane: AircraftView, city: CityView, state: AirState, view?: PlayerView, orders: Order[] = []): string {
  const name = city.name;
  const unlimited = hasUnlimitedAirRange(plane.kind);
  if (state.kind === 'ordered' && state.order.type === 'AirHeal') return 'Healing in the hangar';
  if (state.kind === 'ordered' && state.order.type === 'DisbandUnit') return 'Disbands at turn end';
  if (state.kind === 'ordered' && state.order.type === 'AirStrike') {
    // What the Air Defence does matters more than the guard it gives up.
    const defence = view ? ORDERED_STRIKE[orderedStrikeDefence(view, orders, plane, state.order.target) ?? 'none'] : '';
    return defence || !isFighter(plane.kind) ? `Striking this turn${defence}` : 'Striking this turn, so it will not intercept';
  }
  if ((state.kind === 'guard' || state.kind === 'idle') && state.healing) {
    const turns = airTurnsToHeal(plane, orders);
    const full = turns ? `: full in ${plural(turns, 'turn')}` : '';
    return isFighter(plane.kind) ? `Healing in the hangar${full}` : `Healing${full}`;
  }
  if (isFighter(plane.kind)) {
    if (state.kind === 'ordered') return state.order.type === 'AirRecon' ? 'Scouting this turn; it still guards' : state.order.type === 'UpgradeAircraft' ? 'Upgrading this turn' : 'Patrolling from this city before rebasing';
    if (state.kind === 'ready') return `${plural(state.targets, 'target')} within ${strikeRange(plane.kind)} tiles`;
    return `Air superiority: covers ${guardRange(plane.kind)} tiles around ${name}`;
  }
  if (state.kind === 'ordered') return state.order.type === 'AirRecon' ? 'Scouting this turn' : state.order.type === 'UpgradeAircraft' ? 'Upgrading this turn' : 'Rebasing this turn';
  if (state.kind === 'ready') return unlimited ? `${plural(state.targets, 'target')} visible` : `${plural(state.targets, 'target')} within ${strikeRange(plane.kind)} tiles`;
  if (state.kind === 'idle' && state.asleep) return unlimited ? 'Waiting: wakes when an enemy is visible' : 'Waiting: wakes when an enemy is within reach';
  if (state.kind === 'idle' && state.held) return 'Waiting this turn';
  // The target list below the headline must never contradict it: at Peace the empire is in range, it just is not a target yet.
  if (state.kind === 'idle' && state.peaceful.length) return `${peacefulNames(view, state.peaceful)} within reach, but ${peaceTie(view, state.peaceful)}`;
  return unlimited ? 'No visible targets on the map' : `No targets within ${strikeRange(plane.kind)} tiles`;
}

/** Who is in range but not at War with you, each once. Empires not met go last and are counted: "the Mongols", "2 unknown empires".
 *  Three or more are only counted ("3 empires"): the target list names them (#2805). */
function peaceWith(view: PlayerView | undefined, peaceful: Spot[]): string[] {
  if (!view) return ['an empire'];
  const owners = [...new Set(peaceful.map((s) => s.owner))], met = owners.filter((o) => !unmetPlayer(view, o)), hidden = owners.length - met.length;
  if (owners.length >= 3) return [`${owners.length} empires`];
  return [...new Set(met.map((o) => withThe(ownerName(view, o)))), ...(hidden ? [hidden === 1 ? UNKNOWN_EMPIRE : `${hidden} unknown empires`] : [])];
}

/** How you stand with the empires a strike would need War on: "at Peace", "allied", or "not at War" when they differ (#2805). */
export function peaceWord(view: PlayerView | undefined, peaceful: Spot[]): 'at Peace' | 'allied' | 'not at War' {
  const allies = view ? peaceful.filter((s) => relationKindOf(view, s.owner) === 'Alliance').length : 0;
  return !allies ? 'at Peace' : allies === peaceful.length ? 'allied' : 'not at War';
}
/** `peaceWord` after "within reach, but": two allies in reach are allied with you, not said to be with each other. */
function peaceTie(view: PlayerView | undefined, peaceful: Spot[]): string {
  const word = peaceWord(view, peaceful);
  return word === 'at Peace' ? word : `${word} with you`;
}

/** A target's name as a title: when it wraps, the "·" goes with the owner, not at the end of the first line (#2805). */
export const spotTitle = (name: string): string => name.replace(/ · /g, ' ·\u00a0');

/** `peaceWith` to start a sentence: "Byzantium is" / "The Mongols are" / "Byzantium and an unknown empire are". */
function peacefulNames(view: PlayerView | undefined, peaceful: Spot[]): string {
  const names = peaceWith(view, peaceful);
  return `${upperFirst(names.join(' and '))} ${names.length === 1 && !/^the |empires$/.test(names[0]) ? 'is' : 'are'}`;
}

/** What War would do about targets you are not at War with: "within reach: declare War to strike". A War is with a whole team, so
 *  it is teams that make it a choice. War on an ally starts next turn, so there is no strike this turn; and during a
 *  Peace guarantee no War can be declared (#2805). */
function warToStrike(view: PlayerView, peaceful: Spot[], orders: Order[]): string {
  // A team whose War is already queued needs no declaration: only the others are a choice.
  const open = peaceful.filter((s) => !warQueuedLater(view, orders, s.team)), teams = [...new Set(open.map((s) => s.team))];
  const reach = `within reach, but ${peaceTie(view, peaceful)}`;
  if (!teams.length) return `${reach}: War starts next turn`;
  const starts = teams.flatMap((t) => { const war = warDeclaration(view, t); return 'action' in war ? [war.action.effective_turn] : []; });
  if (!starts.length) {
    const until = teams.map((t) => relationWith(view, t)?.guarantee_until ?? 0);
    return `${reach}: you can't declare War ${until.every((turn) => turn > view.turn) ? `before turn ${Math.min(...until)}` : 'now'}`;
  }
  // "Declare War" already says you are not at War, and the longest hint has no room to say it twice. An alliance is worth saying.
  const strike = `${peaceWord(view, peaceful) === 'allied' ? reach : 'within reach'}: declare War ${teams.length === 1 ? `${open.length < peaceful.length ? `on ${peaceWith(view, open).join(' and ')} ` : ''}to strike`
    : `on ${open.length < peaceful.length ? 'one of the others' : 'one'} to strike it`}`;
  if (starts.every((turn) => turn > view.turn)) return `${strike} next turn`;
  return `${strike}. ${starts.some((turn) => turn > view.turn) ? 'War on an ally starts next turn' : 'You can strike the same turn'}`;
}

/** Why a Bomber (or a Fighter) has nothing to strike, when it is not just that nobody is there. */
export function noTargetReason(view: PlayerView, city: CityView, kind: UnitKind, orders: Order[] = []): string {
  const unlimited = hasUnlimitedAirRange(kind);
  const range = strikeRange(kind);
  const { hostile, peaceful } = spotsIn(view, city, effectiveRange(kind), orders);
  // War queued this turn counts: strikes land after it starts.
  const warView = withQueuedWars(view, queuedWarTeams(view, orders));
  const floored = hostile.length ? [] : view.cities.filter((c) => atWar(warView, c.owner) && cityAtFloor(view, c) && distance(c.pos, city.pos) <= effectiveRange(kind));
  // A guard at Peace inside one can still be struck, once you declare War.
  if (floored.length && !floored.some((c) => peaceful.some((s) => hexEq(s.at, c.pos)))) return `${floored[0].name} is at 1 population. Only a melee unit can take it.`;
  if (peaceful.length) return `${peacefulNames(view, peaceful)} ${warToStrike(view, peaceful, orders)}.`;
  // Spared barbarians are in reach but never attack you, so the card asks for no answer over them (`airState`).
  if (hostile.length && barbariansSpareMe(view) && hostile.every((s) => isBarbarian(s.owner))) {
    return unlimited
      ? 'Only barbarians are visible on the map, and they don\'t attack you. You can still strike them.'
      : `Only barbarians are within ${range} tiles of ${city.name}, and they don't attack you. You can still strike them.`;
  }
  return unlimited
    ? 'No enemy unit or city is visible on the map.'
    : `No enemy unit or city is visible within ${range} tiles of ${city.name}.`;
}

/** Whether the aircraft still wants an answer this turn: nothing ordered, held or put to sleep (with a target in reach or not). */
const unanswered = (state: AirState) => state.kind === 'ready' || ((state.kind === 'guard' || state.kind === 'idle') && !state.held);

/** Your aircraft that need orders now, like any unit: no strike, rebase, hold or sleep yet (targets may be 0). */
export function aircraftNeedingOrders(view: PlayerView, orders: Order[], held: Hold | undefined): { plane: AircraftView; city: CityView; targets: number }[] {
  if (view.finished) return [];
  return (view.aircraft ?? []).filter((a) => a.owner === view.me).flatMap((plane) => {
    const city = view.cities.find((c) => c.id === plane.city && c.owner === view.me);
    if (!city) return [];
    const state = airState(view, city, plane, orders, held);
    return unanswered(state) && state.kind !== 'ordered' ? [{ plane, city, targets: state.targets }] : [];
  }).sort((a, b) => a.plane.id - b.plane.id);
}

/** Your Fighters that are on guard now (answered "establish air superiority", asleep, or with no strike ordered), by city: This Turn lists them so the player knows they are active. */
export function fightersOnGuard(view: PlayerView, orders: Order[], held: Hold | undefined): { plane: AircraftView; city: CityView }[] {
  return (view.aircraft ?? []).filter((a) => a.owner === view.me && isFighter(a.kind)).flatMap((plane) => {
    const city = view.cities.find((c) => c.id === plane.city && c.owner === view.me);
    if (!city) return [];
    const state = airState(view, city, plane, orders, held);
    return state.kind === 'guard' && state.held && !state.healing ? [{ plane, city }] : [];
  }).sort((a, b) => a.plane.id - b.plane.id);
}

/** The hexes an open picker offers: targets within the aircraft's strike range (`peaceTeam`: needs a War declaration first), or own cities it can rebase to. */
export function pickerCandidates(view: PlayerView, city: CityView, plane: AircraftView, what: AirPick, orders: Order[] = [], errors: { index: number }[] = []): { at: Hex; city?: CityView; peaceTeam?: number }[] {
  if (what === 'strike') {
    const { hostile, peaceful } = spotsIn(view, city, effectiveRange(plane.kind), orders);
    return [...hostile.map((s) => ({ at: s.at })), ...peaceful.map((s) => ({ at: s.at, peaceTeam: s.team }))];
  }
  if (what === 'recon') return reconTargets(view, city, plane.kind).map((at) => ({ at }));
  return rebaseOptions(view, city, orders, errors).filter((option) => option.available).map(({ city: c }) => ({ at: c.pos, city: c }));
}

/** Every tile on the map an aircraft can scout: 1 to its strike range from its city, or any other tile on the map for unlimited-range aircraft (core `validate_recon`). */
export function reconTargets(view: PlayerView, city: CityView, kind: UnitKind): Hex[] {
  if (hasUnlimitedAirRange(kind)) {
    const out: Hex[] = [];
    for (let i = 0; i < view.width * view.height; i++) {
      const at = hexAt(i, view.width);
      if (distance(at, city.pos) >= 1) out.push(at);
    }
    return out;
  }
  return within(city.pos, strikeRange(kind)).filter((at) => distance(at, city.pos) >= 1 && tileIndex(at, view.width, view.height) >= 0);
}

/** Why an aircraft cannot scout now, or null: it has used its order, or no tile is in reach. */
export function reconBlocker(view: PlayerView, city: CityView, plane: AircraftView, orders: Order[] = []): string | null {
  if (view.finished) return 'Recon unavailable: the game is over.';
  if (pendingAirOrder(orders, plane.id)) return 'Recon unavailable: this aircraft already has an order this turn (one per aircraft).';
  if (reconTargets(view, city, plane.kind).length) return null;
  return hasUnlimitedAirRange(plane.kind)
    ? 'Recon unavailable: no other tile is on the map.'
    : `Recon unavailable: no tile within ${strikeRange(plane.kind)} tiles of ${city.name} is on the map.`;
}

/** Every own city in rebase range, including unavailable hangars and the reason they are full. */
export function rebaseOptions(view: PlayerView, city: CityView, orders: Order[] = [], errors: { index: number }[] = []) {
  const validOrders = orders.filter((_, index) => !errors.some((error) => error.index === index));
  const disbanded = new Set(queuedAircraftDisbands(view, orders, errors).map((plane) => plane.id));
  return view.cities
    .filter((candidate) => candidate.owner === view.me && candidate.id !== city.id)
    .map((candidate) => {
      const queued = validOrders.filter((order) => order.type === 'Rebase' && order.to === candidate.id).length;
      const count = (view.aircraft ?? []).filter((aircraft) => aircraft.city === candidate.id && !disbanded.has(aircraft.id)).length + queued;
      const cap = view.research.known.includes('StealthTechnology') ? 3 : RULES.airBaseCap;
      const razingFinalTurn = isRazingFinalTurn(candidate, validOrders, tombOnAfterOrders(view, validOrders), view);
      return { city: candidate, count, queued, cap, razingFinalTurn, available: !razingFinalTurn && !isOccupied(candidate) && count < cap };
    });
}

/** What the map draws for the selected own city's aircraft: their range rings, and the open picker's candidates. */
export function airOverlayFor(view: PlayerView, cityId: number, air: { plane: number | null; what: AirPick | null; hover: Hex | null }, orders: Order[] = [], errors: { index: number }[] = [], held?: Hold): AirOverlay | null {
  const city = view.cities.find((c) => c.id === cityId && c.owner === view.me);
  const planes = (view.aircraft ?? []).filter((a) => a.city === cityId && a.owner === view.me);
  const visible = planes.filter((a) => (!isHealing(held, a) && pendingAirOrder(orders, a.id)?.type !== 'AirHeal')
    || (air.plane === a.id && air.what));
  if (!city || !planes.length || view.finished) return null;
  const plane = planes.find((a) => a.id === air.plane);
  const candidates = plane && air.what ? pickerCandidates(view, city, plane, air.what, orders, errors).map((c) => c.at) : [];
  return { center: city.pos, rings: airRings([...new Set(visible.map((a) => a.kind))]), candidates, pickKind: plane && air.what ? air.what : null, hover: air.hover,
    hoverLabel: plane && air.what === 'rebase' && air.hover ? view.cities.find((c) => c.owner === view.me && c.pos.q === air.hover!.q && c.pos.r === air.hover!.r)?.name ?? null : null };
}

/** A stand-in map unit for a hangar aircraft, so the unit forecast card can describe its strike (as core does for `forecast_air_strike`). */
export function aircraftAsUnit(plane: AircraftView, city: CityView): UnitView {
  const stats = RULES.unitStats[plane.kind];
  return {
    id: plane.id, owner: plane.owner, kind: plane.kind, pos: city.pos, hp: plane.hp, moves_left: 1, max_moves: 1, goto: null,
    fortify: 0, strength: stats.strength, ranged: stats.ranged, range: stats.range, military: true, level: plane.level ?? 0, upgrade_cost: null,
  };
}

/** Another strike you ordered on `target` meets its Air Defence, so this aircraft's passes it. The Air Defence meets one
 * strike a turn, the lowest aircraft id's whatever the order they were given in; a Stealth Bomber's never counts
 * (core `rules::air::air_defence_at`). */
export function airDefenceSpent(view: PlayerView, orders: readonly Order[], plane: number, target: Hex): boolean {
  return orders.some((o) => o.type === 'AirStrike' && o.plane < plane && hexEq(o.target, target)
    && view.aircraft?.some((a) => a.id === o.plane && a.owner === view.me && a.kind !== 'StealthBomber'));
}

/** A teammate has an aircraft built before `plane` (its id) that can reach `target`: a strike by it would meet the Air Defence
 * first. The view shows a teammate's aircraft but never their air orders (#2532). */
export function teammateMayMeetDefence(view: PlayerView, plane: number, target: Hex): boolean {
  return !!view.aircraft?.some((a) => {
    if (a.owner === view.me || a.id >= plane || a.kind === 'StealthBomber') return false;
    const base = view.cities.find((c) => c.id === a.city);
    return !!base && distance(base.pos, target) <= strikeRange(a.kind);
  });
}

/** What an Air Defence does to a strike you ordered, after "Striking this turn" on its aircraft: the forecast is gone
 * once the order is given, and another strike can change the answer. Null when no Air Defence is in play. */
function orderedStrikeDefence(view: PlayerView, orders: readonly Order[], plane: AircraftView, target: Hex): 'stopped' | 'may' | 'other' | 'another' | null {
  if (plane.kind === 'StealthBomber' || !view.cities.some((c) => hexEq(c.pos, target) && c.has_air_defence)) return null;
  const teammate = teammateMayMeetDefence(view, plane.id, target);
  if (airDefenceSpent(view, orders, plane.id, target)) return teammate ? 'another' : 'other';
  return teammate ? 'may' : 'stopped';
}
const ORDERED_STRIKE = { stopped: ' · Air Defence stops the strike', may: ' · Air Defence may stop it', other: ' · Air Defence stops your other strike', another: ' · Air Defence stops another strike', none: '' };

/** What a strike on a target at Peace waits for, as its row says it: War on an ally starts next turn, so the strike can't go in with it,
 *  and a Peace guarantee allows no War until it ends (#2805). */
export function peaceStrikeText(view: PlayerView, team: number, orders: Order[]): string {
  if (warQueuedLater(view, orders, team)) return 'War starts next turn';
  const war = warDeclaration(view, team);
  if (!('action' in war)) {
    const until = relationWith(view, team)?.guarantee_until ?? 0;
    return until > view.turn ? `No War before turn ${until}` : "Can't declare War now";
  }
  return war.action.effective_turn > view.turn ? 'Declare War, strike next turn' : 'Declare War and strike';
}

/** `forecast` is null at Peace (`peace`: declare War first); a War declared this turn (`spot.surprise`) is projected, so it has one (#2099). */
type StrikeTarget = { at: Hex; name: string; spot: Spot; peace: boolean; forecast: BattleForecast | null };

/** Everything this aircraft could hit now, one row per tile (`spotsIn`), best first and those an Air Defence stops
 * last (their forecast still says what a landed strike would do), with the forecast (core `forecast_air_strike`), then the Peace targets that need a War declaration first. */
export function strikeTargets(hostile: Spot[], peaceful: Spot[], forecast: (at: Hex) => BattleForecast | null): StrikeTarget[] {
  const seen: StrikeTarget[] = [];
  for (const s of hostile) {
    if (seen.some((t) => hexEq(t.at, s.at))) continue;
    const f = forecast(s.at);
    if (f || s.surprise) seen.push({ at: s.at, name: s.name, spot: s, peace: false, forecast: f });
  }
  const damage = (t: StrikeTarget) => t.forecast?.expected_damage_to_defender ?? -1;
  const stopped = (t: StrikeTarget) => Number(!!t.forecast?.air_defence);
  seen.sort((a, b) => stopped(a) - stopped(b) || damage(b) - damage(a));
  for (const s of peaceful) if (!seen.some((t) => hexEq(t.at, s.at))) seen.push({ at: s.at, name: s.name, spot: s, peace: true, forecast: null });
  return seen;
}

/** An aircraft's status without its "needs orders", for a card that can send none (an online connection that is over). */
export const withoutAsk = (status: string): string => status.replace(/^Needs orders · (.)/, (_, c: string) => c.toUpperCase()).replace(/ · needs orders$/, '');

/** What one hangar aircraft can be told this turn, and which answer leads. `shown`: the picker open on it now. */
export function airChoices(view: PlayerView, city: CityView, plane: AircraftView, orders: Order[], errors: { index: number; message?: string }[], held: Hold | undefined, shown: AirPick | null = null, observer = false) {
  const accepted = orders.filter((_, index) => !errors.some((error) => error.index === index));
  const state = airState(view, city, plane, accepted, held);
  const fighter = isFighter(plane.kind);
  const unlimited = hasUnlimitedAirRange(plane.kind);
  const reach = spotsIn(view, city, unlimited ? Infinity : strikeRange(plane.kind), orders);
  const inReach = reach.hostile.length + reach.peaceful.length;
  // Something here can be struck, or have War declared on it now: not so under a Peace guarantee, or with War on an ally already queued (#2805).
  const canStrike = reach.hostile.length > 0 || reach.peaceful.some((s) => !warQueuedLater(view, orders, s.team) && 'action' in warDeclaration(view, s.team));
  const standing = state.kind === 'guard' || state.kind === 'idle';
  const heldNow = standing && state.held;
  const asleep = standing && state.asleep;
  const healing = standing && state.healing;
  const unanswered = state.kind === 'ready' || (standing && !state.held);
  const ready = state.kind === 'ready';
  // Held for this turn only (an aircraft put to sleep is waiting, not answered).
  const answered = heldNow && !asleep && !healing;
  const rebases = rebaseOptions(view, city, orders, errors);
  const canRebase = rebases.some((r) => r.available);
  const reconWhy = reconBlocker(view, city, plane, orders);
  // Heal: offered to a damaged aircraft (or one already healing, to stop it). It heals in its hangar on any turn it takes no order.
  const healOffered = state.kind !== 'ordered' && (plane.hp < 100 || healing);
  // The target list only says why when nothing in it can be struck, so the answer that led before it opened still leads (#2805).
  const picking = !!shown && !(shown === 'strike' && !canStrike);
  const healPrimary = healOffered && !healing && unanswered && !canStrike && !picking;
  const holdLabel = fighter ? 'Air superiority' : asleep ? 'Wake' : 'Wait for target';
  // Hold and Skip end in the same order when a target is in reach, so only the one that names the aircraft's job shows.
  const showHold = fighter ? state.kind !== 'ordered' : asleep || (unanswered && !ready);
  const showSkip = (unanswered && !(ready && fighter)) || (answered && !fighter);
  // One primary answer: Strike when it can lead to one, otherwise Heal or Hold.
  const strikePrimary = unanswered && canStrike && shown !== 'rebase';
  const holdPrimary = unanswered && !canStrike && !picking && !healPrimary;
  // The status line, from the refused order itself when one will not resolve; an aircraft that still needs an answer says so.
  const refused = orders.find((o, i) => airOrderPlane(o) === plane.id && errors.some((e) => e.index === i));
  const refusedText = refused?.type === 'Rebase' ? `Rebasing to ${view.cities.find((c) => c.id === refused.to)?.name ?? 'another city'}`
    : refused ? describeOrder(refused, view).replace(/^[^:]*: /, '').replace(/^./, (c) => c.toUpperCase()) : '';
  const headline = airHeadline(plane, city, state, view, accepted);
  // An order that will or may fail reads as bad news, not as an order given.
  const defence = state.kind === 'ordered' && state.order.type === 'AirStrike' ? orderedStrikeDefence(view, accepted, plane, state.order.target) : null;
  const stopped = defence === 'stopped' || defence === 'may';
  const range = strikeRange(plane.kind);
  const status = observer
    ? (fighter ? `Based in ${city.name} · guards ${guardRange(plane.kind)} tiles` : `Based in ${city.name}`)
    : refused ? `${refusedText} · won’t resolve`
    : unanswered && healedToFull(held, plane) ? 'Healed to full · needs orders'
    : state.kind === 'guard' && unanswered ? `Needs orders · on guard over ${guardRange(plane.kind)} tiles around ${city.name}`
    : state.kind === 'idle' && unanswered ? `Needs orders · ${state.peaceful.length ? `${upperFirst(peaceWord(view, state.peaceful))} with ${peaceWith(view, state.peaceful).join(' and ').replace(/(an|\d+) unknown/, '$1\u00a0unknown')}` : unlimited ? 'no visible targets' : `no targets within ${range} tiles`}`
    : headline;
  // The Fighter button always toggles a standing patrol, even with targets in range.
  const holdSleeps = fighter || asleep || (unanswered && !ready);
  return { refused, stopped, status, holdSleeps, state, fighter, unlimited, reach, inReach, heldNow, asleep, healing, unanswered, ready, answered, rebases, canRebase, reconWhy, healOffered, healPrimary, holdLabel, showHold, showSkip, strikePrimary, holdPrimary };
}

/** What an aircraft upgrade gives, in a few words (the air card's Improve row). */
export function upgradeEffect(to: UnitKind): string {
  switch (to) {
    // One distance for both: a fighter guards as far as it strikes (airWing.test.ts holds it).
    case 'Fighter': case 'JetFighter': return `Air Superiority and strikes within ${strikeRange(to)} tiles`;
    case 'Bomber': return `Strikes ${strikeRange('Bomber')} tiles away, +${siegeBonusOf('Bomber')} against city health`;
    case 'JetBomber': return `Strikes ${strikeRange('JetBomber')} tiles away, +${siegeBonusOf('JetBomber')} against city health`;
    case 'StealthFighter': return 'Intercepts Stealth Bombers';
    case 'StealthBomber': return 'Strikes and scouts anywhere on the map; only a Stealth Fighter can stop it';
    default: return hasUnlimitedAirRange(to) ? 'Strikes and scouts anywhere on the map' : `Strikes ${strikeRange(to)} tiles away`;
  }
}

/**
 * The upgrades an aircraft can take now, one per line it can upgrade along (a Biplane: Fighter or Bomber, the player's
 * choice), each with its Gold cost, the materials it costs and, when it cannot be bought now, why. None while the aircraft has an order this turn.
 */
export function airUpgrades(view: PlayerView, plane: AircraftView, state: AirState, orders: Order[], errors: { index: number; message?: string }[]) {
  const spend = pendingSpend(view, orders, errors as Parameters<typeof pendingSpend>[2]);
  const before = spend.available({ type: 'UpgradeAircraft', plane: plane.id });
  const options = state.kind === 'ordered' ? [] : (plane.upgrade_options ?? []).map((option) => {
    const needs = upgradeCosts(plane.kind, option.to, isIndustryMode(view));
    const blocker = before.gold < option.cost ? `Not enough Gold: the upgrade costs ${option.cost} and ${goldOnHand(before.gold, view)}.`
      : materialShortage(before.stock, needs);
    return { ...option, needs, blocker, name: UNIT_NAME[option.to] };
  });
  return { options, gold: before.gold, kept: before.kept };
}
