// The Army section of the Empire view (`map/EmpireArmy.tsx`): your units by type, what each type can upgrade to, and the order that
// upgrades or rests a whole type. Prices, blockers and what is left to spend come from the same functions as the unit cards.
import { aircraftNeedingOrders, type Hold } from './airWing';
import { isFighter } from './airText';
import { OTHER_ORDERS, armyRows, giveOrder, givenBy, orderOf, takeBack, type ArmyOffer, type ArmyUnitRow, type OrderList } from './armyUpgrades';
import { placeBy } from './decisionLabel';
import { leaveLandText } from './armyStatus';
import { closedLandOwner, isThreat, queuedWarTeams, relationWith, withQueuedWars } from './diplomacy';
import { distance } from './hex';
import { canUnitFortify, pendingAirOrder } from './orders';
import { amountOf, freeStock, shortKind } from './stockpile';
import { STRONG_ARMY_RATIO, teamStats } from './raceView';
import type { VpModel } from './vpModel';
import type { PendingDecision } from './turnFlow';
import type { Cost, Order, OrderError, PlayerView, SupplyKind, UnitView } from './types';
import { hurtNearEnemies } from './ui/advisorTips';
import { pendingSpend } from './ui/productionPurchases';
import { UPGRADE_INCA_CITY, UPGRADE_TERRITORY } from './ui/UnitImprovements';

export interface ArmyUnit extends ArmyUnitRow { withdrawal?: string; place: string | null; level: number; /** A veteran's own name. */ own?: string | null; /** What Return asks about it. */ waits?: PendingDecision; /** Badly hurt with an enemy near. */ danger: boolean; /** Why the engine refused its upgrade. */ refused?: string }
/** Why some units of a type stay as they are: "15 more" + Munitions + "needed for the other 2". `kind`: the material to buy. */
export interface UpgradeGap { text: string; kind?: SupplyKind; after?: string; /** An amount of Gold or a material, and how many units it is for. */ lacks?: number; /** Of several that lack Gold, the one it is for. */ who?: string; /** No click here changes it: where nothing can upgrade, it is said once the type is open. */ quiet?: boolean }
/** What one click upgrades, its whole price, and what keeps the others from it. */
export interface TypeUpgrade { to: string; gain?: string; /** How many of `offers` wait for orders or a promotion, and whether a badly hurt one near an enemy is among them. */ waiting: number; danger: boolean; offers: ArmyOffer[]; gold: number; needs: Cost[]; /** Units with this upgrade, those it can't pay for too. */ of: number; gaps: UpgradeGap[]; /** No click here can change what it lacks: a technology, a place or another order. */ locked: boolean }
/** The order that rests a type, as its unit card names it. `Rest`: some fortify, and those at sea sleep. */
export type RestOrder = 'Fortify' | 'Rest' | 'Sleep' | 'Skip' | 'Air superiority' | 'Wait for target';
/** What one click rests, and why the other units that wait for orders are left to the player. */
export interface TypeRest { order: RestOrder; units: ArmyUnit[]; /** Of `units`: those at sea, when the others fortify. */ atSea: number; /** All that wait for orders. */ of: number; /** Left out: an enemy is near, or an aircraft has a target. */ near: number; /** Left out: the order given failed. A refused upgrade has its own line. */ failed: number;
  /** Left out because they must leave closed land. */ leaving: number; /** Of `units`: those that heal as they rest. */ heal: number }
/** What the button rested. */
export type TypeRested = Pick<TypeRest, 'order' | 'units' | 'atSea'>;
export interface ArmyType { key: string; air: boolean; kind: ArmyUnitRow['kind']; name: string; class: string; era: number; units: ArmyUnit[]; waiting: number; /** Units with a promotion to choose, and of them those that wait for nothing else. */ promote: { all: number; only: number }; worst: number; danger: boolean; /** Null when none waits for orders. */ rest: TypeRest | null; /** What the button rested this turn: what its Undo takes back. */ rested: TypeRested | null;
  upgrades: TypeUpgrade[]; /** Upgrades ordered this turn. */ queued: { to: string[]; count: number; gold: number; needs: Cost[]; /** Those the button ordered: what Undo takes back. The others have their own. */ undo: ArmyUnit[] } | null; /** Upgrades the engine refuses, by reason. */ refused: { to: string[]; units: ArmyUnit[]; why: string }[]; /** Newer units passed over for want of a material. */ heldBack: string[] }

const isArmy = (d: PendingDecision) => d.kind === 'unit' || d.kind === 'air' || d.kind === 'promotion';
/** The part of the turn's queue that is about units. */
export const armyDecisions = (decisions: readonly PendingDecision[]): PendingDecision[] => decisions.filter(isArmy);
/** How many units wait for the player: the sum of the Waiting column. One that waits for orders and a promotion counts once. */
export const waitingUnits = (decisions: readonly PendingDecision[]): number => new Set(armyDecisions(decisions).map((d) => ('id' in d ? d.id : 0))).size;

const addCosts = (list: readonly (readonly Cost[])[]): Cost[] => {
  const sums = new Map<SupplyKind, number>();
  for (const { kind, amount } of list.flat()) sums.set(kind, (sums.get(kind) ?? 0) + amount);
  return [...sums].map(([kind, amount]) => ({ kind, amount }));
};
const upgradeOf = (orders: Order[], u: Pick<ArmyUnitRow, 'id' | 'air'>) => {
  const o = orderOf(orders, u);
  return o?.type === 'UpgradeUnit' || o?.type === 'UpgradeAircraft' ? o : undefined;
};
const is = (n: number) => (n === 1 ? 'is' : 'are');

/** What no click here can change: a technology, a place or another order. */
const QUIET = new RegExp(`^(Research |${[UPGRADE_TERRITORY, UPGRADE_INCA_CITY, OTHER_ORDERS].join('|')})|occupied city`);

/** As many of `units` as can become `to` this turn, the highest level first and a badly hurt one near an enemy last, as it may need its turn. Each is paid for after everything ordered so far. */
function planUpgrade(view: PlayerView, orders: Order[], errors: OrderError[], units: ArmyUnit[], to: string): TypeUpgrade {
  const wanting = units.filter((u) => !upgradeOf(orders, u) && u.offers.some((o) => o.name === to));
  let list: OrderList = { orders, errors }, spend = pendingSpend(view, orders, errors);
  const offers: ArmyOffer[] = [], taken: ArmyUnit[] = [], rest: { unit: ArmyUnit; offer: ArmyOffer; why: string }[] = [];
  for (const unit of [...wanting].sort((a, b) => Number(a.danger) - Number(b.danger) || b.level - a.level || b.hp - a.hp || a.id - b.id)) {
    const first = unit.offers.find((o) => o.name === to)!;
    const now = armyRows(view, list.orders, list.errors, unit)[0]?.offers.find((o) => o.name === to);
    if (now && !now.blocker) {
      const next = giveOrder(list, now.order, 'type'), after = pendingSpend(view, next.orders, next.errors);
      // Nothing ordered earlier may lose what it was going to pay with.
      if (after.entries.length === spend.entries.length + 1) { list = next; spend = after; offers.push(now); taken.push(unit); continue; }
    }
    // With too little material left the unit would stop at an older one: what it lacks is the newer one's.
    const short = first.needs.find((c) => { const s = spend.available(first.order).stock.find((x) => x.kind === c.kind); return s && freeStock(s) < c.amount; });
    rest.push({ unit, offer: first, why: first.blocker ?? now?.blocker ?? (short ? `Needs ${short.amount} ${short.kind}: you have 0` : 'Not enough Gold') });
  }
  const by = new Map<string, typeof rest>();
  for (const r of rest) {
    const kind = shortKind(r.why), key = kind ?? (/Gold/.test(r.why) ? 'Gold' : r.why);
    by.set(key, [...(by.get(key) ?? []), r]);
  }
  const some = offers.length > 0 || units.some((u) => upgradeOf(orders, u) && !u.refused);
  const whom = (n: number) => (n < rest.length ? ` for ${n} of them` : !some ? (n === 1 ? '' : ` for all ${n}`) : n === 1 ? ' for the last one' : ` for the other ${n}`);
  const gaps = [...by].map(([key, rows]): UpgradeGap => ({ ...gapOf(key, rows), quiet: QUIET.test(rows[0]!.why) }));
  function gapOf(key: string, rows: typeof rest): UpgradeGap {
    const left = spend.available(rows[0]!.offer.order), n = rows.length, why = rows[0]!.why, kind = shortKind(why);
    if (kind) { const s = left.stock.find((x) => x.kind === kind); return { kind, lacks: n, after: ` needed${whom(n)}`, text: `${Math.max(1, rows.reduce((sum, r) => sum + amountOf(r.offer.needs, kind), 0) - Math.max(0, s ? freeStock(s) : 0))} more ` }; }
    if (key === 'Gold') {
      // The price of them all would hide that one is nearly paid for.
      const costs = rows.map((r) => r.offer.cost ?? 0), least = Math.min(...costs), who = n === 1 ? undefined : costs.every((c) => c === least) ? 'one' : 'the cheapest';
      return { text: `${Math.max(1, least - left.gold)} more Gold`, lacks: n, who, after: ` needed${who ? ` for ${some && who === 'one' ? 'one more' : who === 'one' ? 'one of them' : who}` : whom(n)}` };
    }
    if (why === UPGRADE_TERRITORY) return { text: `${n} ${is(n)} outside your territory` };
    if (why === UPGRADE_INCA_CITY) return { text: `${n} ${is(n)} outside your cities` };
    if (/occupied city/.test(why)) return { text: `${n} ${is(n)} in an occupied city` };
    if (why === OTHER_ORDERS) return { text: `${n} ${n === 1 ? 'has' : 'have'} other orders` };
    return { text: why.replace(/\.$/, '') };
  }
  return { to, gain: wanting[0]?.offers.find((o) => o.name === to)?.gain, waiting: taken.filter((u) => u.waits).length, danger: taken.some((u) => u.danger), offers, gold: offers.reduce((n, o) => n + (o.cost ?? 0), 0), needs: addCosts(offers.map((o) => o.needs)), of: wanting.length, gaps, locked: rest.length > 0 && !offers.length && rest.every((r) => QUIET.test(r.why)) };
}

/** An enemy this close to a unit is near, or as far as the unit moves or shoots when that is more. */
const NEAR = 3;
/** Whether an enemy the player sees, or an enemy city, is close enough that the unit needs a real decision. `war`: the view with this turn's declarations. */
function enemyNear(war: PlayerView, u: UnitView): boolean {
  const reach = Math.max(NEAR, u.max_moves, u.range);
  return war.units.some((e) => e.military && e.hp > 0 && distance(e.pos, u.pos) <= reach && isThreat(war, e.owner))
    || war.cities.some((c) => distance(c.pos, u.pos) <= NEAR && isThreat(war, c.owner));
}
/** The order the button rested `u` with. An aircraft has none: see `restAir` in the store. */
const restedOrder = (orders: Order[], u: Pick<ArmyUnitRow, 'id' | 'air'>) => { const o = orderOf(orders, u); return givenBy(o) === 'rest' ? o : undefined; };

/** One order for a type: a Scout can't fortify, nor can a unit at sea. A civilian only skips the turn, so nobody forgets a Settler. */
function restOrder(view: PlayerView, units: readonly ArmyUnit[]): Pick<TypeRest, 'order' | 'atSea'> {
  const one = units[0]!, ground = units.flatMap((u) => view.units.find((x) => x.id === u.id) ?? []), fortify = ground.filter((u) => canUnitFortify(view, u)).length;
  if (fortify && fortify < ground.length) return { order: 'Rest', atSea: ground.length - fortify };
  return { atSea: 0, order: one.air ? (isFighter(one.kind) ? 'Air superiority' : 'Wait for target') : fortify ? 'Fortify' : ground.some((u) => u.military) ? 'Sleep' : 'Skip' };
}

/** The orders with every unit in `units` resting. Aircraft are not in it: see `restAir` in the store. */
export function restUnits(orders: Order[], units: readonly ArmyUnit[], order: RestOrder): Order[] {
  // A Scout told to stop exploring has an order, and still waits for one: Undo gives that back.
  return units.filter((u) => !u.air).reduce((list: OrderList, { id: unit }) => giveOrder(list, { type: order === 'Skip' ? 'SkipUnit' : 'SleepUnit', unit }, 'rest'), { orders, errors: [] }).orders;
}
/** The orders as they were before the button rested `units`. */
export function undoRest(orders: Order[], units: readonly ArmyUnit[]): Order[] {
  return units.filter((u) => restedOrder(orders, u)).reduce(takeBack, { orders, errors: [] } as OrderList).orders;
}

/** Below this health the old Army window marks a unit red. */
export const HURT_BELOW = 60;
/** `need`: no heading, but what the player can act on first. */
export type ArmySortKey = 'need' | 'name' | 'count' | 'waiting' | 'worst' | 'class' | 'era';
export interface ArmySort { key: ArmySortKey; dir: 1 | -1 }
export const DEFAULT_ARMY_SORT: ArmySort = { key: 'need', dir: 1 };
/** Types with units that wait (or were rested this turn, so Undo stays where the click was), then those to upgrade now (or upgraded this turn, so Undo stays where the click was), then the other fighting units, then civilians. */
const needRank = (t: ArmyType) => (t.waiting || t.rested ? 0 : t.queued || t.refused.length || t.upgrades.some((u) => u.offers.length) ? 1 : t.class ? 2 : 3);
/** The same heading again turns the order round. Counts start with the most. */
export const nextArmySort = (now: ArmySort, key: ArmySortKey): ArmySort => (now.key === key ? { key, dir: now.dir === 1 ? -1 : 1 } : { key, dir: key === 'count' || key === 'waiting' ? -1 : 1 });
export function sortTypes(types: ArmyType[], { key, dir }: ArmySort): ArmyType[] {
  if (key === 'need') return [...types].sort((a, b) => needRank(a) - needRank(b) || a.era - b.era || a.name.localeCompare(b.name));
  const of = (t: ArmyType) => (key === 'count' ? t.units.length : t[key]);
  return [...types].sort((a, b) => { const x = of(a), y = of(b); return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y))) * dir || a.name.localeCompare(b.name); });
}

export function armyTypes(view: PlayerView, orders: Order[], errors: OrderError[], decisions: readonly PendingDecision[], held?: Hold): ArmyType[] {
  const waits = new Map<number, PendingDecision>();
  // A unit with both asks for its promotion first, as Return does.
  for (const d of armyDecisions(decisions)) if ('id' in d && !waits.has(d.id)) waits.set(d.id, d);
  // The part of the queue that a resting order answers, and which of it needs a real decision.
  const failed = new Set(errors.flatMap((e) => orders[e.index] ?? [])), valid = orders.filter((o) => !failed.has(o));
  const asks = new Map<number, 'rest' | 'near' | 'leaving' | 'failed' | 'upgrade'>(), war = withQueuedWars(view, queuedWarTeams(view, valid));
  const targets = new Set(decisions.some((d) => d.kind === 'air') ? aircraftNeedingOrders(view, valid, held).filter((a) => a.targets > 0).map((a) => a.plane.id) : []);
  const broken = (o: Order) => (o.type === 'UpgradeUnit' || o.type === 'UpgradeAircraft' ? 'upgrade' : 'failed');
  for (const d of decisions) {
    if (d.kind === 'air') { const given = pendingAirOrder(orders, d.id); asks.set(d.id, given ? broken(given) : targets.has(d.id) ? 'near' : 'rest'); }
    if (d.kind === 'unit') { const u = view.units.find((x) => x.id === d.id); const given = [...failed].find((o) => 'unit' in o && o.unit === d.id); asks.set(d.id, given ? broken(given) : d.leaving ? 'leaving' : u && enemyNear(war, u) ? 'near' : 'rest'); }
  }
  const promotes = new Set(decisions.flatMap((d) => (d.kind === 'promotion' ? [d.id] : [])));
  const healing = (u: ArmyUnit) => (u.hp < 100 ? ((u.air ? view.aircraft : view.units) as { id: number; resting_heal?: { total: number } | null }[] | undefined)?.find((x) => x.id === u.id)?.resting_heal?.total ?? 0 : null);
  const restOf = (units: ArmyUnit[]): TypeRest | null => {
    const waiting = units.filter((u) => asks.has(u.id)), list = waiting.filter((u) => asks.get(u.id) === 'rest');
    if (!waiting.length) return null;
    const heals = list.map(healing);
    return { ...restOrder(view, list.length ? list : waiting), units: list, of: waiting.length, near: waiting.filter((u) => asks.get(u.id) === 'near').length, failed: waiting.filter((u) => asks.get(u.id) === 'failed').length,
      leaving: waiting.filter((u) => asks.get(u.id) === 'leaving').length, heal: heals.filter((n) => n !== null && n > 0).length };
  };
  const resting = (u: ArmyUnit) => {
    if (u.air) return held?.rested?.turn === view.turn && held.rested.planes.includes(u.id) && !!held.asleep?.includes(u.id) && !asks.has(u.id) && !pendingAirOrder(orders, u.id);
    const o = restedOrder(orders, u);
    return !!o && !failed.has(o);
  };
  const danger = new Set(hurtNearEnemies(view, valid).map((u) => u.id)), entries = pendingSpend(view, orders, errors).entries;
  const groups = new Map<string, ArmyUnit[]>();
  for (const row of armyRows(view, orders, errors)) {
    const u = row.air ? undefined : view.units.find((x) => x.id === row.id), plane = row.air ? view.aircraft?.find((x) => x.id === row.id) : undefined;
    const base = plane && view.cities.find((c) => c.id === plane.city)?.name, key = `${row.air ? 'air' : 'land'}-${row.kind}`;
    const owner = row.leavingOwner;
    const withdrawal = owner == null ? undefined : leaveLandText(view, owner);
    groups.set(key, [...(groups.get(key) ?? []), { ...row, withdrawal, place: u ? placeBy(view, u.pos, closedLandOwner(view, u) ?? view.me) : base ? `in ${base}` : null, level: (u ?? plane)?.level ?? 0, own: (u ?? plane)?.name, waits: waits.get(row.id), danger: danger.has(row.id), refused: errors.find((e) => orders[e.index] && orders[e.index] === upgradeOf(orders, row))?.message }]);
  }
  return [...groups].map(([key, list]) => {
    const units = [...list].sort((a, b) => Number(!!b.waits) - Number(!!a.waits) || a.hp - b.hp || a.id - b.id), one = units[0]!;
    const targets = [...new Set(units.filter((u) => !upgradeOf(orders, u)).flatMap((u) => u.offers.map((o) => o.name)))];
    const target = (u: ArmyUnit, o: Order) => u.offers.find((f) => o.type !== 'UpgradeAircraft' || !o.to || (f.order.type === 'UpgradeAircraft' && f.order.to === o.to))?.name ?? [];
    const reasons = [...new Set(units.flatMap((u) => u.refused ?? []))].map((why) => { const list = units.filter((u) => u.refused === why); return { why, units: list, to: [...new Set(list.flatMap((u) => target(u, upgradeOf(orders, u)!)))] }; });
    const ordered = units.filter((u) => !u.refused).flatMap((u) => { const o = upgradeOf(orders, u); return o ? [{ u, o, paid: entries.find((e) => e.order === o) }] : []; });
    const rested = units.filter(resting);
    return { key, air: one.air, rest: restOf(units), rested: rested.length ? { ...restOrder(view, rested), units: rested } : null, kind: one.kind, name: one.name, class: one.class, era: one.era, units, waiting: units.filter((u) => u.waits).length, promote: { all: units.filter((u) => promotes.has(u.id)).length, only: units.filter((u) => promotes.has(u.id) && !asks.has(u.id)).length }, worst: Math.min(...units.map((u) => u.hp)), danger: units.some((u) => u.danger),
      upgrades: targets.map((to) => planUpgrade(view, orders, errors, units, to)), heldBack: [...new Set(units.flatMap((u) => u.heldBack ?? []))],
      refused: reasons, queued: ordered.length ? { undo: ordered.filter((x) => givenBy(x.o) === 'type').map((x) => x.u), count: ordered.length, gold: ordered.reduce((n, x) => n + (x.paid?.gold ?? 0), 0), needs: addCosts(ordered.map((x) => x.paid?.supplies ?? [])),
        to: [...new Set(ordered.flatMap(({ u, o }) => target(u, o)))] } : null };
  });
}

/** The orders with a whole type's upgrade added, worked out again from the orders as they are now. */
export function upgradeType(view: PlayerView, orders: Order[], errors: OrderError[], key: string, to: string): Order[] {
  const type = armyTypes(view, orders, errors, []).find((t) => t.key === key);
  const offers = type?.upgrades.find((u) => u.to === to)?.offers ?? [];
  return offers.reduce((list: OrderList, o) => giveOrder(list, o.order, 'type'), { orders, errors }).orders;
}
/** The orders without the upgrades of `units`: each goes back to what it was doing. */
export const undoUpgrades = (orders: Order[], units: readonly Pick<ArmyUnitRow, 'id' | 'air'>[]): Order[] =>
  units.filter((u) => upgradeOf(orders, u)).reduce(takeBack, { orders, errors: [] } as OrderList).orders;

/** Your army beside those of the empires you have met, from the same public numbers as the Rivals table. Those at War with you come first, then the strongest. */
export interface ArmyRival { name: string; army: number; war: boolean; strong: boolean }
export function compareArmies(view: PlayerView, model: VpModel): { name: string; mine: number; team: boolean; rivals: ArmyRival[]; unmet: number } {
  const own = model.rows.find((r) => r.team === view.team), mine = own ? teamStats(view, own).army : 0;
  const others = model.rows.filter((r) => r !== own);
  const rivals = others.filter((r) => !r.unmet).map((r) => {
    const army = teamStats(view, r).army;
    return { name: r.label, army, war: relationWith(view, r.team)?.state === 'War', strong: army > 0 && army >= mine * STRONG_ARMY_RATIO };
  }).sort((a, b) => Number(b.war) - Number(a.war) || b.army - a.army);
  return { name: own?.label ?? '', mine, team: (own?.members.length ?? 1) > 1, rivals, unmet: others.filter((r) => r.unmet).reduce((n, r) => n + r.members.length, 0) };
}
