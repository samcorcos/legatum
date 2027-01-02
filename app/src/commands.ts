// Player commands shared by the map, the action bar and keyboard shortcuts.
import { coarsePointer } from './ui/useCoarsePointer';
import { pledgesWithWar } from './rivalWin';
import { allyCityRefusal, atWar, canEnter, guardGivesWay, peacefulAt, peacefulRangedAt, queueDiplomacy, queuedWarTeams, relationKindOf, unqueuedTeams, warDeclaration, warQueuedLater, warQueuedNow, withQueuedWars } from './diplomacy';
import { CHECKING_ORDERS, isReadOnlyObserver, useGame } from './store';
import type { Hex, Order, PlayerView, TeamId, UnitKind, UnitView, VeteranPerk } from './types';
import { acceptedOrders, clearAirOrder, clearUnitOrder, orderUnit, pendingUnitOrder, setAirOrder, setPromoteOrder, setRenameOrder, setUnitOrder, unitsNeedingOrders } from './orders';
import { distance, hexEq, tileIndex } from './hex';
import { shotBlockReason } from './los';
import { hasRangedShot, rangedEnemyAt, shootsOnTap } from './rangedTargets';
import { cityFireAdvice, cityFireIsLethal, cityFireView, declarationFire, lethalCityName, upgradeSaves } from './cityFire';
import { feel } from './feel';
import { itemName, isWaterTerrain, attacksInMelee, canAutoExplore } from './data';
import { declarationArrival, routeClears } from './movePreview';
import { impassableNotice, joinRoute, previewPath, shelterNotice } from './path';
import { isExploring } from './automation';
import { foundCityUnitBlocker } from './settlement';
import { panelOpened } from './map/empirePanelShown';
import { answerDecision } from './notice';
import { headNameIfMet, nameIfMet } from './empires';
import { withThe } from './resources';
import { occupationRangedRefusal, occupationRefusal } from './ui/forecastWarnings';
import { canRemoveSiege, siegeBlocker, upgradeCheck } from './ui/UnitImprovements';
import { pendingSpend } from './ui/productionPurchases';

const st = () => useGame.getState();

function acceptedSeatOrders() {
  const { orders, errors, seat } = st();
  return acceptedOrders(orders[seat] ?? [], errors[seat]);
}

function seatView(): PlayerView | null {
  const s = st();
  return s.views ? s.views[s.seat] : null;
}

export function selectedOwnUnit(): UnitView | null {
  const s = st();
  const v = seatView();
  if (!v || v.finished || isReadOnlyObserver(s) || s.selection?.kind !== 'unit') return null;
  const id = s.selection.id;
  const u = v.units.find((x) => x.id === id);
  return u && u.owner === v.me ? u : null;
}

/** The selected unit an order to `at` is for. None when `at` is off the map, as where a click misses the board: that never gives an order. */
function unitOrderedTo(at: Hex): UnitView | null {
  const v = seatView();
  return v && tileIndex(at, v.width, v.height) >= 0 ? selectedOwnUnit() : null;
}

function selectedOwnAircraft() {
  const s = st();
  const v = seatView();
  if (!v || v.finished || isReadOnlyObserver(s) || s.selection?.kind !== 'air') return undefined;
  const id = s.selection.id;
  return v.aircraft?.find((plane) => plane.id === id && plane.owner === v.me);
}

/** The enemy (other team) unit or city a move there attacks, if any is known. A city at Peace is asked about first (`peacefulAt`), even with an enemy's guard in it. */
export function enemyAt(v: PlayerView, h: Hex): { kind: 'unit' | 'city'; owner: number } | null {
  const c = v.cities.find((c) => hexEq(c.pos, h) && atWar(v, c.owner));
  if (c) return { kind: 'city', owner: c.owner };
  if (v.cities.some((c) => hexEq(c.pos, h)) && peacefulAt(v, h)) return null;
  const u = v.units.find((u) => hexEq(u.pos, h) && atWar(v, u.owner));
  if (u) return { kind: 'unit', owner: u.owner };
  return null;
}

export { peacefulAt, peacefulRangedAt, warDeclaration, warQueuedNow };

export { emptyCampAt, rangedEnemyAt } from './rangedTargets';

/** Ask before attacking a team at Peace (Civ-style). `unit` null: declaring from a city card. */
export function promptWar(team: TeamId, unit: number | null = null, target: Hex | null = null, ranged = false, air = false) {
  const view = seatView();
  if (!view) return;
  // War on them is already queued (on an ally it starts next turn): never ask to declare it a second time (#2099).
  if (warQueuedLater(view, acceptedSeatOrders(), team)) {
    st().set({ error: `War with ${withThe(nameIfMet(view, team))} starts next turn. You can attack then.` });
    feel.invalid();
    return;
  }
  st().setMode('normal');
  st().set({ warPrompt: { seat: st().seat, view, unit, target, team, ranged, air } });
}

/**
 * Confirmed in the Declare War dialog: queue the declaration and the attack together. A ranged
 * attack can't wait for a War that only starts next turn, so then only the declaration is queued.
 */
export function declareWarAndAttack(unit: number | null, target: Hex | null, team: TeamId, ranged = false, air = false, allies: TeamId[] = []) {
  const view = seatView();
  if (!view) return;
  const war = warDeclaration(view, team);
  st().set({ warPrompt: null });
  if (!('action' in war)) return;
  const now = war.action.effective_turn === view.turn;
  const attack: Order | null = unit === null || target === null || (ranged && !now) ? null
    : air ? { type: 'AirStrike', plane: unit, target }
    // A plain MoveUnit: the core pathfinds once War opens the borders and follows the unit if it moves.
    : ranged ? { type: 'RangedAttack', unit, target } : { type: 'MoveUnit', unit, to: target };
  // Joining a coalition: the Alliance offers to the leader's enemies go with the declaration. A team the player already
  // has an order toward (an offer with their own terms) keeps it: the bundle never replaces it.
  const offers = allies.flatMap((t) => view.diplomacy.actions.filter((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === t && !a.blocked_reason).slice(0, 1));
  const fresh = (orders: Order[]) => offers.filter((a) => unqueuedTeams(view, orders, [(a.order as { to: TeamId }).to]).length);
  const beforeOrders = st().orders[st().seat] ?? [];
  const offeredAllies = fresh(beforeOrders);
  const joinsCoalition = pledgesWithWar(view, team, allies, beforeOrders);
  // G17: the decision is confirmed over the map, with Undo, only when the War declaration itself passes validation (#2805).
  answerDecision(() => {
    const name = withThe(nameIfMet(view, team));
    const start = `War declared on ${name}; it starts ${now ? 'this' : 'next'} turn`;
    if (attack?.type === 'MoveUnit' || attack?.type === 'RangedAttack') {
      const mover = view.units.find((u) => u.id === attack.unit);
      if (!mover) return start;
      const label = itemName({ kind: 'Unit', unit: mover.kind }, view.players.find((p) => p.id === mover.owner)?.faction);
      const fire = declarationFire(view, mover, war.action, beforeOrders);
      if (fire) return attack.type === 'RangedAttack'
        ? `War declared on ${name}; your ${label} fires, but ${fire.city} destroys it`
        : `War declared on ${name}; ${fire.city} destroys your ${label} before anyone moves`;
      if (attack.type === 'MoveUnit') {
        const turns = declarationArrival(view, mover, attack.to, war.action, beforeOrders);
        if (!turns) return start;
        if (turns > 1) return `War declared on ${name}; your ${label} only moves this turn`;
      }
    }
    return attack ? `War declared on ${name}; the attack goes in ${now ? 'this' : 'next'} turn`
      : offeredAllies.length ? `War declared on ${name}. Alliance offered to ${offeredAllies.map((a) => headNameIfMet(view, (a.order as { to: TeamId }).to)).join(', ')}.${joinsCoalition ? ' You join the coalition next turn.' : ''}`
      : start;
  }, (orders) => {
    const offered = fresh(orders).reduce((o, a) => queueDiplomacy(o, a.order, view), queueDiplomacy(orders, war.action.order, view));
    // Joining the coalition also pledges to the coalition pact against that team (rules 97), when it is open to us.
    const pledge = pledgesWithWar(view, team, allies, offered);
    const declared: Order[] = pledge ? [...offered, { type: 'Coalition', against: team, join: true }] : offered;
    return !attack ? declared : attack.type === 'AirStrike' ? setAirOrder(declared, attack) : setUnitOrder(declared, attack);
  }, undefined, attack ? 'commitAttack' : 'commit', team);
  if (!attack) return;
  if (air) { st().airAnswered(attack.type === 'AirStrike' ? attack.plane : unit!); return; }
  const selected = st().selection;
  const plan = st().orders, opened = panelOpened();
  setTimeout(() => { if (st().selection === selected && st().orders === plan && !opened()) st().nextUnit(); }, 120);
}

/** Cancelled: keep the Peace. An attack already queued on that target (now invalid) is dropped. */
export function cancelWarPrompt() {
  const prompt = st().warPrompt;
  st().set({ warPrompt: null });
  if (!prompt || prompt.unit === null || !prompt.target) return;
  const { unit, target } = prompt;
  if (prompt.air) return;
  st().editOrders((orders) => {
    const o = pendingUnitOrder(orders, unit);
    const aimed = o && (o.type === 'RangedAttack' ? hexEq(o.target, target) : (o.type === 'MoveUnit' || o.type === 'MoveUnitPath') && hexEq(o.to, target));
    return aimed ? clearUnitOrder(orders, unit) : orders;
  });
}

/** What core would say about this one unit order before it is queued (local clients; online validates on the host). */
function orderProblem(order: Order): string | null {
  const s = st();
  const view = seatView();
  if (!view || !s.client || s.client.kind === 'remote') return null;
  const next = setUnitOrder(s.orders[s.seat] ?? [], order);
  try {
    return s.client.validate(view.me, next).find((e) => e.index === next.length - 1)?.message ?? null;
  } catch {
    return null;
  }
}

/** Why your ally's guard in your own side's city can't change places with this soldier (core `occupation::relief_blocker`), or null. */
export function swapRefusal(view: PlayerView, u: UnitView, to: Hex): string | null {
  return u.military && guardGivesWay(view, to) && view.units.some((g) => g.military && hexEq(g.pos, to) && relationKindOf(view, g.owner) === 'Alliance')
    ? orderProblem({ type: 'MoveUnit', unit: u.id, to }) : null;
}

function mustLeave(view: PlayerView, unit: UnitView) {
  if (!unit.exit_path) return false;
  const planned = withQueuedWars(view, queuedWarTeams(view, acceptedSeatOrders()));
  return !canEnter(planned, unit.kind, view.tiles[tileIndex(unit.pos, view.width, view.height)].owner);
}

function issue(order: Order, advance = true) {
  const view = seatView();
  const unit = view?.units.find((u) => u.id === orderUnit(order));
  if (view && unit && mustLeave(view, unit) && order.type !== 'DisbandUnit') {
    if (order.type !== 'MoveUnit' && order.type !== 'MoveUnitPath') return refuse('Move closer to an exit from closed land.');
    const problem = orderProblem(order);
    if (problem) return refuse(problem);
  }
  const attack = order.type === 'RangedAttack' || ((order.type === 'MoveUnit' || order.type === 'MoveUnitPath') && view && enemyAt(view, order.to));
  st().editOrders((orders) => setUnitOrder(orders, order), attack ? 'commitAttack' : 'commit');
  if (st().mode === 'move') st().setMode('normal');
  // Advance only if the player hasn't selected something else (e.g. F then a quick Return) or opened the side panel meanwhile.
  const selected = st().selection;
  const plan = st().orders, opened = panelOpened();
  if (advance) setTimeout(() => { if (st().selection === selected && st().orders === plan && !opened()) st().nextUnit(); }, 120);
}

/** Occupation lock: a locked unit cannot leave its city, so a move or disband is refused at the click with the reason and nothing is queued. */
function lockedRefusal(u: UnitView): boolean {
  const view = seatView();
  const why = view && occupationRefusal(view, u);
  if (!why) return false;
  st().set({ error: `${why}.` });
  feel.invalid();
  return true;
}

function liveUpgradeTarget(view: PlayerView, u: UnitView): UnitKind | null {
  const s = st();
  const orders = s.orders[s.seat] ?? [];
  const order: Order = { type: 'UpgradeUnit', unit: u.id };
  const at = orders.findIndex((o) => o.type === 'UpgradeUnit' && o.unit === u.id);
  const errors = s.errors[s.seat] ?? [], balance = pendingSpend(view, orders, errors).available(order, at < 0 ? orders.length : at);
  const check = upgradeCheck(u, view, balance.gold, balance.stock);
  return check && (!check.blocker || at >= 0) && check.cost !== null ? check.to : null;
}

/**
 * Walled-city fire destroys this unit before anyone moves: no order can save it, so its card offers none (#1632)
 * and the keys queue none either. Says why, like a refused button.
 */
function doomedRefusal(u: UnitView): boolean {
  const view = seatView();
  if (!view) return false;
  const orders = acceptedSeatOrders();
  const fire = cityFireView(view, orders);
  if (!cityFireIsLethal(fire, u)) return false;
  // An upgrade resolves before the shot and can raise the unit's defense enough to survive it.
  refuse(`${lethalCityName(fire, u) ?? 'City fire'} destroys this unit before anyone moves. ${upgradeSaves(fire, u, liveUpgradeTarget(view, u)) ? 'Only an upgrade saves it.' : cityFireAdvice(view, u, orders)}`);
  return true;
}

/** Occupation lock: a locked unit cannot shoot or auto-fire out of its city. */
function lockedRangedRefusal(u: UnitView): boolean {
  const view = seatView();
  const why = view && occupationRangedRefusal(view, u);
  if (!why) return false;
  st().set({ error: `${why}.` });
  feel.invalid();
  return true;
}

export function moveSelected(to: Hex, waypoint = false) {
  const u = unitOrderedTo(to);
  if (!u) return;
  if (hexEq(u.pos, to)) {
    st().editOrders((o) => clearUnitOrder(o, u.id));
    return;
  }
  const view = seatView()!;
  // A unit that fights only at range shoots a target it can hit, as in Civ 6; it never walks in to melee by accident.
  // A War declared this turn opens before the shots land (#2099), so its targets count.
  const planned = withQueuedWars(view, queuedWarTeams(view, acceptedSeatOrders()));
  if (shootsOnTap(planned, u, to, st().mode)) {
    rangedSelected(to);
    return;
  }
  if (lockedRefusal(u)) return;
  const shelter = shelterNotice(planned, to);
  if (shelter) return refuse(shelter);
  const peace = u.military ? peacefulAt(planned, to) : null;
  const impassable = impassableNotice(peace ? withQueuedWars(planned, [peace.team]) : planned, u, to);
  if (impassable) return refuse(impassable);
  if (peace) {
    // An ally's city is a place to pass through, not a target: say so. War on an ally is declared in Diplomacy.
    const ally = allyCityRefusal(view, to);
    if (ally && !warQueuedLater(view, acceptedSeatOrders(), peace.team)) return refuse(ally);
    // Never a silent bounce: attacking a team at Peace is a decision, asked for explicitly.
    promptWar(peace.team, u.id, to);
    return;
  }
  // A War queued this turn opens the way: the core finds the route once it starts.
  if (u.military && peacefulAt(view, to)) return issue({ type: 'MoveUnit', unit: u.id, to });
  // A guard that can't take this unit's tile won't change places with it: say so, and queue nothing.
  const swap = swapRefusal(view, u, to);
  if (swap) return refuse(swap);
  // Reissuing an order recalculates its route. The map shows a confirmed path as submitted,
  // but feeding that old path back into previewPath would make a detour impossible to correct.
  const otherOrders = acceptedSeatOrders().filter((o) => !('unit' in o && o.unit === u.id));
  const path = previewPath(view, u.pos, to, otherOrders, u.id, { avoidEnemyReach: true, clears: routeClears(view) });
  if (!path && view.tiles[tileIndex(to, view.width, view.height)]?.explored) {
    const problem = orderProblem({ type: 'MoveUnit', unit: u.id, to });
    if (problem) return refuse(problem);
  }
  if (waypoint && path?.length) {
    // The unit stays selected while Shift is held so more stops can be added (finishWaypoints advances on release).
    stopsByUnit.set(u.id, [to]);
    issue({ type: 'MoveUnitPath', unit: u.id, to, path, stop_on_block: true }, false);
    waypointPending = true;
    return;
  }
  stopsByUnit.delete(u.id);
  issue(path && path.length > 1 ? { type: 'MoveUnitPath', unit: u.id, to, path } : { type: 'MoveUnit', unit: u.id, to });
}

/**
 * The route a Shift+right-click extends: the unit's queued confirmed route, or, with `from` (the unit's tile), a queued
 * move to a tile next to it (a one-tile move is queued as `MoveUnit`) as a route of that one tile, so adding a stop
 * keeps the move the player gave. Null when there is neither.
 */
export function waypointRoute(orders: readonly Order[], unit: number, from?: Hex): Hex[] | null {
  for (const o of orders) {
    if (o.type === 'MoveUnitPath' && o.unit === unit) return o.path;
    if (o.type === 'MoveUnit' && o.unit === unit && from && distance(from, o.to) === 1) return [o.to];
  }
  return null;
}

/**
 * Where the unit's queued move attacks, if it does: its destination holds an enemy, counting a War declared this turn,
 * which is only queued while the view still says Peace (#2099). Such a move is queued as a route, or as a plain
 * `MoveUnit` to a tile further off when War on a team at Peace is declared for it (`moveSelected`).
 */
export function queuedAttack(view: PlayerView, orders: readonly Order[], unit: number): Hex | null {
  const o = orders.find((x) => (x.type === 'MoveUnit' || x.type === 'MoveUnitPath') && x.unit === unit);
  if (!o || (o.type !== 'MoveUnit' && o.type !== 'MoveUnitPath')) return null;
  return enemyAt(withQueuedWars(view, queuedWarTeams(view, orders)), o.to) ? o.to : null;
}

/**
 * Shift+right-click: add a stop to the selected unit's route (Civ-style waypoints). The new leg is
 * planned from the end of the queued route and joined on; the order keeps exactly this route
 * (`stop_on_block`), so the unit never takes another way round.
 */
export function addWaypointSelected(to: Hex) {
  const u = unitOrderedTo(to);
  if (!u) return;
  if (st().mode === 'ranged') {
    rangedSelected(to);
    return;
  }
  if (lockedRefusal(u)) return;
  const view = seatView()!;
  const mine = acceptedSeatOrders();
  const base = waypointRoute(mine, u.id, u.pos);
  const end = base?.at(-1) ?? u.pos;
  // A queued attack takes no stop, a route or a move further off alike (`queuedAttack`), before a new route replaces it.
  // Shift+right-click on the attack's own target changes nothing; anywhere else, the unit's own tile included (a far
  // attack's `end` is that tile), is refused rather than cancelling the attack.
  const attack = queuedAttack(view, mine, u.id);
  if (attack && hexEq(attack, to)) return;
  if (attack) {
    // A civilian never attacks: its route only ends on an enemy, where it is blocked, so no stop goes past it either.
    st().set({ error: u.military
      ? 'This route already ends in an attack. Right-click without Shift to start a new route.'
      : 'This route ends on an enemy. Right-click without Shift to start a new route.' });
    feel.invalid();
    return;
  }
  if (!base || (u.military && peacefulAt(view, to))) {
    moveSelected(to, true);
    return;
  }
  if (hexEq(end, to)) return;
  const others = mine.filter((o) => !('unit' in o && o.unit === u.id));
  const leg = previewPath(view, end, to, others, u.id, { clears: routeClears(view) });
  if (!leg?.length) {
    st().set({ error: 'No route to that tile.' });
    feel.invalid();
    return;
  }
  const path = joinRoute(u.pos, base, leg);
  if (!path.length) {
    stopsByUnit.delete(u.id);
    st().editOrders((o) => clearUnitOrder(o, u.id));
    return;
  }
  // The move the stop is added to ends at the route's first stop (`routeStops` drops any mark no longer on the route).
  stopsByUnit.set(u.id, [...(stopsByUnit.get(u.id) ?? [end]), to]);
  issue({ type: 'MoveUnitPath', unit: u.id, to: path[path.length - 1], path, stop_on_block: true }, false);
  waypointPending = true;
}

/** The stops the player placed on a unit's current exact route (client-only marks; a stop no longer on the route is dropped). */
const stopsByUnit = new Map<number, Hex[]>();
let waypointPending = false;
export function routeStops(orders: readonly Order[], unit: number): Hex[] {
  const path = waypointRoute(orders, unit);
  if (!path) return [];
  return (stopsByUnit.get(unit) ?? []).filter((s) => path.some((h) => hexEq(h, s)));
}
/** Shift released after adding stops: move on to the next unit needing orders, as a plain right-click would have. */
export function finishWaypoints() {
  if (!waypointPending) return;
  waypointPending = false;
  const selected = st().selection, opened = panelOpened();
  setTimeout(() => { if (st().selection === selected && !opened()) st().nextUnit(); }, 120);
}

export function rangedSelected(target: Hex) {
  const u = unitOrderedTo(target);
  if (!u || u.ranged <= 0) return;
  if (lockedRangedRefusal(u)) return;
  if (distance(u.pos, target) > u.range) {
    // A mounted archer (the Keshig) can ride at the target instead: say so, never leave the player at a dead end.
    st().set({ error: `Target is out of range: this unit reaches ${u.range} ${u.range === 1 ? 'tile' : 'tiles'}.${attacksInMelee(u.kind) ? (coarsePointer() ? ' Cancel the shot and tap it to charge instead.' : ' Right-click it to charge instead.') : ''}` });
    feel.invalid();
    return;
  }
  const view = seatView()!;
  const blocked = shotBlockReason(view, u.pos, target, u.kind);
  if (blocked) {
    st().set({ error: blocked });
    feel.invalid();
    return;
  }
  // Every War queued this turn counts, with the allies it draws in: they open before the shots land.
  const planned = withQueuedWars(view, queuedWarTeams(view, acceptedSeatOrders()));
  const enemy = rangedEnemyAt(planned, target);
  const peace = enemy ? null : peacefulRangedAt(planned, target);
  if (peace) {
    // Never an order that looks accepted and then fails: attacking a team at Peace asks first.
    promptWar(peace.team, u.id, target, true);
    return;
  }
  const order: Order = { type: 'RangedAttack', unit: u.id, target };
  const problem = !enemy ? 'Nothing to fire on there: pick an enemy military unit, city or camp in range.' : orderProblem(order);
  if (problem) {
    // Nothing is queued, and targeting stays on so another tile can be picked.
    st().set({ error: `${problem.charAt(0).toUpperCase()}${problem.slice(1)}${/[.!?]$/.test(problem) ? '' : '.'}` });
    feel.invalid();
    return;
  }
  st().setMode('normal');
  issue(order);
}

export function sleepSelected() {
  const u = selectedOwnUnit();
  if (u && !doomedRefusal(u)) issue({ type: 'SleepUnit', unit: u.id });
}

/**
 * Why a unit cannot take the Heal order now, in plain words, or null when it can. Mirrors core's
 * `units::check_heal` so the button and the H key say why before an order is queued.
 */
export function healBlocker(u: UnitView): string | null {
  if (u.hp >= 100) return 'Already at full health: nothing to heal.';
  if (u.resting_heal && u.resting_heal.total <= 0) return 'Closed foreign territory: nothing heals here. Leave it first.';
  return null;
}

/** Turns a resting unit needs to reach full HP at its current rate (null: it does not heal here). */
export function turnsToHeal(u: UnitView): number | null {
  const rate = u.resting_heal?.total ?? 0;
  return u.hp >= 100 || rate <= 0 ? null : Math.ceil((100 - u.hp) / rate);
}

/** What Heal would do where the unit stands: the rate with its sources, and the turns to full (null when it heals nothing). */
export function healForecast(u: UnitView): string | null {
  const turns = turnsToHeal(u);
  if (!turns || !u.resting_heal) return null;
  const parts = u.resting_heal.parts.filter(([, n]) => n !== 0);
  // A heal that is all home territory reads as where it happens; any other mix keeps its sources.
  const home = parts.length === 1 && parts[0][0] === 'Home territory';
  const sources = parts.map(([label, n]) => `${label} ${n > 0 ? '+' : ''}${n}`).join(', ');
  return `Heals ${u.resting_heal.total} health a turn ${home ? 'in your territory' : `here${sources ? ` (${sources})` : ''}`}: full in ${turns} ${turns === 1 ? 'turn' : 'turns'}.`;
}

/** Rest like Fortify or Sleep, but wake and ask for orders the turn HP is full (H). */
export function healSelected() {
  const u = selectedOwnUnit();
  if (!u || doomedRefusal(u)) return;
  const blocked = healBlocker(u);
  if (blocked) {
    st().set({ error: blocked });
    feel.invalid();
    return;
  }
  issue({ type: 'SleepUnit', unit: u.id, until_healed: true });
}

export function toggleAutoFireSelected() {
  const u = selectedOwnUnit();
  const v = seatView();
  // Only a ranged unit standing in one of our cities can auto-fire (the V key reaches here for any unit).
  if (u && v && u.ranged > 0 && v.cities.some((c) => c.owner === v.me && hexEq(c.pos, u.pos))) {
    const pending = st().orders[st().seat].find((o) => o.type === 'SetAutoFire' && o.unit === u.id);
    const enabled = pending?.type === 'SetAutoFire' ? !pending.enabled : u.standing_order !== 'AutoFire';
    if (enabled && lockedRangedRefusal(u)) return;
    issue({ type: 'SetAutoFire', unit: u.id, enabled });
  }
}

export function foundCitySelected() {
  const u = selectedOwnUnit();
  const v = seatView();
  // The button shows why it is disabled; the B key and map menu follow the same rule and say the same reason.
  if (u && doomedRefusal(u)) return;
  const blocked = u && v ? foundCityUnitBlocker(v, u) : null;
  if (blocked) { refuse(blocked); return; }
  if (u && v) {
    // A city is about to occupy this tile, so the advance skips whatever stands on it: selecting a
    // stacked escort would turn the next click on the new city into a move. Until then nothing is selected.
    const tile = u.pos, settler = u.id;
    issue({ type: 'FoundCity', unit: settler }, false);
    st().set({ selection: null });
    const plan = st().orders, opened = panelOpened();
    setTimeout(() => {
      const now = seatView();
      if (!now || st().selection !== null || st().orders !== plan || opened()) return;
      const rest = unitsNeedingOrders(now, acceptedSeatOrders()).filter((x) => !hexEq(x.pos, tile));
      const next = rest.find((x) => x.id > settler) ?? rest[0];
      if (next) st().select({ kind: 'unit', id: next.id }, true);
    }, 120);
  }
}

export function disbandSelected(advance = true) {
  const aircraft = selectedOwnAircraft();
  if (aircraft) {
    st().editOrders((orders) => setAirOrder(orders, { type: 'DisbandUnit', unit: aircraft.id }), 'commit');
    st().set({ air: { plane: null, what: null, hover: null } });
    return;
  }
  const u = selectedOwnUnit();
  if (!u || lockedRefusal(u)) return;
  issue({ type: 'DisbandUnit', unit: u.id }, advance);
}

/** A key that would act on a greyed-out button says the button's reason instead of doing nothing. */
function refuse(why: string): void {
  st().set({ error: /[.!?]$/.test(why) ? why : `${why}.` });
  feel.invalid();
}

export function upgradeSelected() {
  const u = selectedOwnUnit();
  const v = seatView();
  if (!u || !v) return;
  // The same check as the unit panel's Upgrade row, so the U key and the button agree (and say the same reason).
  const s = st();
  const orders = s.orders[s.seat] ?? [];
  const order: Order = { type: 'UpgradeUnit', unit: u.id };
  const at = orders.findIndex((o) => o.type === 'UpgradeUnit' && o.unit === u.id);
  const errors = s.errors[s.seat] ?? [], balance = pendingSpend(v, orders, errors).available(order, at < 0 ? orders.length : at);
  const check = upgradeCheck(u, v, balance.gold, balance.stock);
  const liveTarget = check && (!check.blocker || at >= 0) && check.cost !== null ? check.to : null;
  if (!upgradeSaves(cityFireView(v, acceptedOrders(orders, errors)), u, liveTarget) && doomedRefusal(u)) return;
  if (!check) return;
  if (check.blocker && at < 0) { refuse(check.blocker); return; }
  if (check.cost === null && at < 0) return;
  issue(order, false);
}

/** Buy Siege for the selected unit (core `Order::UpgradeSiege`). */
export function siegeSelected() {
  const u = selectedOwnUnit();
  const v = seatView();
  if (!u?.siege_offer || !v || doomedRefusal(u)) return;
  const s = st();
  const orders = s.orders[s.seat] ?? [];
  const order: Order = { type: 'UpgradeSiege', unit: u.id };
  const at = orders.findIndex((o) => o.type === 'UpgradeSiege' && o.unit === u.id);
  const errors = s.errors[s.seat] ?? [], balance = pendingSpend(v, orders, errors).available(order, at < 0 ? orders.length : at);
  const blocked = siegeBlocker(u, v, balance.gold, balance.stock);
  if (blocked && at < 0) { refuse(blocked); return; }
  issue(order, false);
}

/** Take Siege off the selected unit (core `Order::RemoveSiege`). */
export function removeSiegeSelected() {
  const u = selectedOwnUnit();
  const v = seatView();
  if (!u || !v || !canRemoveSiege(u, v) || doomedRefusal(u)) return;
  issue({ type: 'RemoveSiege', unit: u.id }, false);
}

/** Queue a free-action veteran specialization for a specific own unit without touching its normal order (core `Order::PromoteUnit`). */
export function promoteUnit(unitId: number, perk: VeteranPerk): boolean {
  const s = st();
  const v = seatView();
  if (!v || v.finished || isReadOnlyObserver(s)) return false;
  // A based aircraft climbs its own air ladder through the same free action.
  const u = v.units.find((x) => x.id === unitId && x.owner === v.me) ?? v.aircraft?.find((a) => a.id === unitId && a.owner === v.me);
  if (!u?.promotion_choices?.includes(perk)) return false;
  s.editOrders((orders) => setPromoteOrder(orders, u.id, perk), 'commit');
  return true;
}

/** Let go of a garrison held in a captured city once its promotion is chosen or put off: it was selected only for that. */
export function releaseHeldUnit(): void {
  const s = st(), sel = s.selection, v = seatView();
  if (sel?.kind === 'unit' && v?.units.some((u) => u.id === sel.id && u.owner === v.me && u.occupation_lock != null)) s.select(null);
}

/** Queue a free-action veteran rename for a specific own level 3+ combat unit or aircraft. */
export function renameUnit(unitId: number, rawName: string): boolean {
  const s = st();
  const v = seatView();
  if (!v || v.finished || isReadOnlyObserver(s)) return false;
  const u = v.units.find((x) => x.id === unitId && x.owner === v.me);
  const plane = u ? undefined : v.aircraft?.find((a) => a.id === unitId && a.owner === v.me);
  if (plane ? (plane.level ?? 0) < 3 : !u || !u.military || (u.level ?? 0) < 3) return false;
  const cleaned = rawName.trim().replace(/\s+/g, ' ');
  if (!cleaned) return false;
  s.editOrders((orders) => setRenameOrder(orders, unitId, cleaned), 'commit');
  return true;
}

/** Pillage the enemy improved resource tile the selected unit stands on (core `Order::Pillage`). */
export function pillageSelected() {
  const u = selectedOwnUnit();
  if (u && u.pillage && !doomedRefusal(u)) issue({ type: 'Pillage', unit: u.id }, false);
}

export function cancelSelected() {
  const aircraft = selectedOwnAircraft();
  if (aircraft) {
    st().editOrders((orders) => clearAirOrder(orders, aircraft.id));
    return;
  }
  const u = selectedOwnUnit();
  if (u) st().editOrders((o) => clearUnitOrder(o, u.id));
}

export function skipSelected() {
  const u = selectedOwnUnit();
  if (!u) return;
  // A doomed unit has nothing to skip (it never asks for orders), so Space just moves on; a last shot can still be declined.
  const v = seatView();
  const fire = v && cityFireView(v, acceptedSeatOrders());
  if (!fire || !cityFireIsLethal(fire, u) || hasRangedShot(fire, u)) issue({ type: 'SkipUnit', unit: u.id }, false);
  st().nextUnit();
}

export function toggleRangedMode() {
  const u = selectedOwnUnit();
  if (!u || u.ranged <= 0 || (st().mode !== 'ranged' && lockedRangedRefusal(u))) return;
  const v = seatView();
  if (st().mode !== 'ranged' && v && isWaterTerrain(v.tiles[tileIndex(u.pos, v.width, v.height)]?.terrain)) {
    refuse('Embarked units cannot make ranged attacks');
    return;
  }
  st().setMode(st().mode === 'ranged' ? 'normal' : 'ranged');
}

/** User intent only: automatic observer acknowledgements must remain quiet. */
export function readySelected(seat = st().seat) {
  const before = st().ready[seat];
  const result = st().toggleReady(seat);
  const feedback = () => {
    const after = st().ready[seat];
    if (after !== before) feel.ready(after);
  };
  // Normal readiness stays synchronous. Planning may first need to initialize WASM, and a cancelled War the host's answer.
  if (st().busy === 'Planning automation…' || st().busy === CHECKING_ORDERS) return result.then(feedback);
  feedback();
  return result;
}

export function toggleAutoExploreSelected() {
  const u = selectedOwnUnit();
  if (!u || !canAutoExplore(u.kind) || st().busy) return;
  const view = seatView();
  if (view && mustLeave(view, u)) return refuse('Leave closed land before exploring.');
  const exploring = isExploring(u, st().orders[st().seat]);
  if (!exploring && (lockedRefusal(u) || doomedRefusal(u))) return;
  const automation = exploring ? null : 'Explore';
  st().editOrders((orders) => setUnitOrder(orders, { type: 'SetAutomation', unit: u.id, automation }));
  feel.select();
}

/** Explicit mouse targeting uses the same preview and validated move/attack command as right-click. */
export function toggleMoveSelected() {
  const u = selectedOwnUnit();
  if (!u || (st().mode !== 'move' && lockedRefusal(u))) return;
  st().setMode(st().mode === 'move' ? 'normal' : 'move');
  document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true });
}
