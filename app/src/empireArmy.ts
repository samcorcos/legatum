// The Army section of the Empire view (`map/EmpireArmy.tsx`): your units by type, what each type can upgrade to, and the order that
// upgrades a whole type. Prices, blockers and what is left to spend come from the same functions as the unit cards.
import { OTHER_ORDERS, armyRows, type ArmyOffer, type ArmyUnitRow } from './armyUpgrades';
import { placeBy } from './decisionLabel';
import { exitStatus, leaveLandText } from './armyStatus';
import { closedLandOwner, queuedWarTeams, relationWith, withQueuedWars } from './diplomacy';
import { clearAirOrder, clearUnitOrder, pendingAirOrder, pendingUnitOrder, setAirOrder, setUnitOrder } from './orders';
import { amountOf, freeStock, shortKind } from './stockpile';
import { STRONG_ARMY_RATIO, teamStats } from './raceView';
import type { VpModel } from './vpModel';
import type { PendingDecision } from './turnFlow';
import type { Cost, Order, OrderError, PlayerView, SupplyKind } from './types';
import { hurtNearEnemies } from './ui/advisorTips';
import { pendingSpend } from './ui/productionPurchases';
import { UPGRADE_INCA_CITY, UPGRADE_TERRITORY } from './ui/UnitImprovements';

export interface ArmyUnit extends ArmyUnitRow { withdrawal?: string; place: string | null; level: number; /** A veteran's own name. */ own?: string | null; /** What Return asks about it. */ waits?: PendingDecision; /** Badly hurt with an enemy near. */ danger: boolean; /** Why the engine refused its upgrade. */ refused?: string }
/** Why some units of a type stay as they are: "15 more" + Munitions + "needed for the other 2". `kind`: the material to buy. */
export interface UpgradeGap { text: string; kind?: SupplyKind; after?: string }
/** What one click upgrades, its whole price, and what keeps the others from it. */
export interface TypeUpgrade { to: string; gain?: string; /** How many of `offers` wait for orders or a promotion, and whether a badly hurt one near an enemy is among them. */ waiting: number; danger: boolean; offers: ArmyOffer[]; gold: number; needs: Cost[]; /** Units with this upgrade, those it can't pay for too. */ of: number; gaps: UpgradeGap[]; /** Only a technology is missing. */ locked: boolean }
export interface ArmyType { key: string; air: boolean; kind: ArmyUnitRow['kind']; name: string; class: string; era: number; units: ArmyUnit[]; waiting: number; worst: number; danger: boolean;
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
  const o = u.air ? pendingAirOrder(orders, u.id) : pendingUnitOrder(orders, u.id);
  return o?.type === 'UpgradeUnit' || o?.type === 'UpgradeAircraft' ? o : undefined;
};
const withOffer = (orders: Order[], o: ArmyOffer) => (o.order.type === 'UpgradeAircraft' ? setAirOrder(orders, o.order) : setUnitOrder(orders, o.order));
const is = (n: number) => (n === 1 ? 'is' : 'are');

/** As many of `units` as can become `to` this turn, the highest level first and a badly hurt one near an enemy last, as it may need its turn. Each is paid for after everything ordered so far. */
function planUpgrade(view: PlayerView, orders: Order[], errors: OrderError[], units: ArmyUnit[], to: string): TypeUpgrade {
  const wanting = units.filter((u) => !upgradeOf(orders, u) && u.offers.some((o) => o.name === to));
  let list = orders, spend = pendingSpend(view, list, errors);
  const offers: ArmyOffer[] = [], taken: ArmyUnit[] = [], rest: { unit: ArmyUnit; offer: ArmyOffer; why: string }[] = [];
  for (const unit of [...wanting].sort((a, b) => Number(a.danger) - Number(b.danger) || b.level - a.level || b.hp - a.hp || a.id - b.id)) {
    const first = unit.offers.find((o) => o.name === to)!;
    const now = armyRows(view, list, errors, unit)[0]?.offers.find((o) => o.name === to);
    if (now && !now.blocker) {
      const next = withOffer(list, now), after = pendingSpend(view, next, errors);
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
  const gaps = [...by].map(([key, rows]): UpgradeGap => {
    const left = spend.available(rows[0]!.offer.order), n = rows.length, why = rows[0]!.why, kind = shortKind(why);
    if (kind) { const s = left.stock.find((x) => x.kind === kind); return { kind, after: ` needed${whom(n)}`, text: `${Math.max(1, rows.reduce((sum, r) => sum + amountOf(r.offer.needs, kind), 0) - Math.max(0, s ? freeStock(s) : 0))} more ` }; }
    if (key === 'Gold') return { text: `${Math.max(1, rows.reduce((sum, r) => sum + (r.offer.cost ?? 0), 0) - left.gold)} more Gold needed${whom(n)}` };
    if (why === UPGRADE_TERRITORY) return { text: `${n} ${is(n)} outside your territory` };
    if (why === UPGRADE_INCA_CITY) return { text: `${n} ${is(n)} outside your cities` };
    if (/occupied city/.test(why)) return { text: `${n} ${is(n)} in an occupied city` };
    if (why === OTHER_ORDERS) return { text: `${n} ${n === 1 ? 'has' : 'have'} other orders` };
    return { text: why.replace(/\.$/, '') };
  });
  return { to, gain: wanting[0]?.offers.find((o) => o.name === to)?.gain, waiting: taken.filter((u) => u.waits).length, danger: taken.some((u) => u.danger), offers, gold: offers.reduce((n, o) => n + (o.cost ?? 0), 0), needs: addCosts(offers.map((o) => o.needs)), of: wanting.length, gaps, locked: rest.length > 0 && !offers.length && rest.every((r) => /^Research /.test(r.why)) };
}

/** Below this health the old Army window marks a unit red. */
export const HURT_BELOW = 60;
/** `need`: no heading, but what the player can act on first. */
export type ArmySortKey = 'need' | 'name' | 'count' | 'waiting' | 'worst' | 'class' | 'era';
export interface ArmySort { key: ArmySortKey; dir: 1 | -1 }
export const DEFAULT_ARMY_SORT: ArmySort = { key: 'need', dir: 1 };
/** Types with units that wait, then those to upgrade now (or upgraded this turn, so Undo stays where the click was), then the other fighting units, then civilians. */
const needRank = (t: ArmyType) => (t.waiting ? 0 : t.queued || t.refused.length || t.upgrades.some((u) => u.offers.length) ? 1 : t.class ? 2 : 3);
/** The same heading again turns the order round. Counts start with the most. */
export const nextArmySort = (now: ArmySort, key: ArmySortKey): ArmySort => (now.key === key ? { key, dir: now.dir === 1 ? -1 : 1 } : { key, dir: key === 'count' || key === 'waiting' ? -1 : 1 });
export function sortTypes(types: ArmyType[], { key, dir }: ArmySort): ArmyType[] {
  if (key === 'need') return [...types].sort((a, b) => needRank(a) - needRank(b) || a.era - b.era || a.name.localeCompare(b.name));
  const of = (t: ArmyType) => (key === 'count' ? t.units.length : t[key]);
  return [...types].sort((a, b) => { const x = of(a), y = of(b); return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y))) * dir || a.name.localeCompare(b.name); });
}

export function armyTypes(view: PlayerView, orders: Order[], errors: OrderError[], decisions: readonly PendingDecision[]): ArmyType[] {
  const waits = new Map<number, PendingDecision>();
  // A unit with both asks for its promotion first, as Return does.
  for (const d of armyDecisions(decisions)) if ('id' in d && !waits.has(d.id)) waits.set(d.id, d);
  const danger = new Set(hurtNearEnemies(view, orders).map((u) => u.id)), entries = pendingSpend(view, orders, errors).entries;
  const warView = withQueuedWars(view, queuedWarTeams(view, orders));
  const groups = new Map<string, ArmyUnit[]>();
  for (const row of armyRows(view, orders, errors)) {
    const u = row.air ? undefined : view.units.find((x) => x.id === row.id), plane = row.air ? view.aircraft?.find((x) => x.id === row.id) : undefined;
    const base = plane && view.cities.find((c) => c.id === plane.city)?.name, key = `${row.air ? 'air' : 'land'}-${row.kind}`;
    const owner = u && !pendingUnitOrder(orders, u.id) ? closedLandOwner(warView, u) : null;
    const leaving = u && owner != null ? { withdrawal: leaveLandText(view, owner), status: exitStatus(u) } : {};
    groups.set(key, [...(groups.get(key) ?? []), { ...row, ...leaving, place: u ? placeBy(view, u.pos) : base ? `in ${base}` : null, level: (u ?? plane)?.level ?? 0, own: (u ?? plane)?.name, waits: waits.get(row.id), danger: danger.has(row.id), refused: errors.find((e) => orders[e.index] && orders[e.index] === upgradeOf(orders, row))?.message }]);
  }
  return [...groups].map(([key, list]) => {
    const units = [...list].sort((a, b) => Number(!!b.waits) - Number(!!a.waits) || a.hp - b.hp || a.id - b.id), one = units[0]!;
    const targets = [...new Set(units.filter((u) => !upgradeOf(orders, u)).flatMap((u) => u.offers.map((o) => o.name)))];
    const target = (u: ArmyUnit, o: Order) => u.offers.find((f) => o.type !== 'UpgradeAircraft' || !o.to || (f.order.type === 'UpgradeAircraft' && f.order.to === o.to))?.name ?? [];
    const reasons = [...new Set(units.flatMap((u) => u.refused ?? []))].map((why) => { const list = units.filter((u) => u.refused === why); return { why, units: list, to: [...new Set(list.flatMap((u) => target(u, upgradeOf(orders, u)!)))] }; });
    const ordered = units.filter((u) => !u.refused).flatMap((u) => { const o = upgradeOf(orders, u); return o ? [{ u, o, paid: entries.find((e) => e.order === o) }] : []; });
    return { key, air: one.air, kind: one.kind, name: one.name, class: one.class, era: one.era, units, waiting: units.filter((u) => u.waits).length, worst: Math.min(...units.map((u) => u.hp)), danger: units.some((u) => u.danger),
      upgrades: targets.map((to) => planUpgrade(view, orders, errors, units, to)), heldBack: [...new Set(units.flatMap((u) => u.heldBack ?? []))],
      refused: reasons, queued: ordered.length ? { undo: ordered.filter((x) => byButton.has(x.o)).map((x) => x.u), count: ordered.length, gold: ordered.reduce((n, x) => n + (x.paid?.gold ?? 0), 0), needs: addCosts(ordered.map((x) => x.paid?.supplies ?? [])),
        to: [...new Set(ordered.flatMap(({ u, o }) => target(u, o)))] } : null };
  });
}

/** The upgrades a type's button ordered. One ordered by hand is not its to take back. */
const byButton = new WeakSet<Order>();
/** The orders with a whole type's upgrade added, worked out again from the orders as they are now. */
export function upgradeType(view: PlayerView, orders: Order[], errors: OrderError[], key: string, to: string): Order[] {
  const type = armyTypes(view, orders, errors, []).find((t) => t.key === key);
  const offers = type?.upgrades.find((u) => u.to === to)?.offers ?? [];
  for (const o of offers) byButton.add(o.order);
  return offers.reduce(withOffer, orders);
}
/** The orders without the upgrades of `units`: each goes back to what it was doing. */
export const undoUpgrades = (orders: Order[], units: readonly Pick<ArmyUnitRow, 'id' | 'air'>[]): Order[] =>
  units.filter((u) => upgradeOf(orders, u)).reduce((list, u) => (u.air ? clearAirOrder(list, u.id) : clearUnitOrder(list, u.id)), orders);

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
