// What the works leave of each material (core `Order::SetReserve`, `stockpile::reserve`): a standing setting the player
// changes in a stockpile chip's tip. A change queued this turn is already in the income the chips show.
import { itemName } from './data';
import { MICROCHIPS_PER_FAB, MUNITIONS_PER_WORKS, ammoniaPlant } from './industry';
import { KEPT, looseStock, pendingOutgoingResources } from './stockpile';
import type { BuildingKind, CityId, Order, PlayerView, Resource, StockpileView, SupplyKind } from './types';

const RECIPES: { good: SupplyKind; works: BuildingKind; inputs: readonly SupplyKind[] }[] = [
  { good: 'Steel', works: 'Forge', inputs: ['Iron'] },
  { good: 'Munitions', works: 'MunitionsWorks', inputs: ['Niter', 'Coal'] },
  { good: 'Machines', works: 'Factory', inputs: ['Steel', 'Oil'] },
  { good: 'Microchips', works: 'ChipFab', inputs: ['Machines', 'Silicon', 'Oil'] },
];

const worksCities = (view: PlayerView, good: SupplyKind): readonly CityId[] => {
  const iv = view.industry;
  return (good === 'Steel' ? iv?.forge_cities : good === 'Munitions' ? iv?.munitions_cities : good === 'Machines' ? iv?.factory_cities : iv?.chip_fab_cities) ?? [];
};
const inputsOf = (view: PlayerView, recipe: typeof RECIPES[number]) =>
  recipe.good === 'Microchips' && view.research.known.includes('NuclearFission') ? recipe.inputs.filter((k) => k !== 'Oil') : recipe.inputs;

/** Whether the empire's working works use `kind`, so what they leave of it matters. */
export const worksUse = (view: PlayerView, kind: SupplyKind): boolean =>
  RECIPES.some((r) => worksCities(view, r.good).length > 0 && inputsOf(view, r).includes(kind));

/** What `works` leaves of each material it uses: "10 Niter", "10 Coal". */
export const leftBy = (view: PlayerView, works: BuildingKind): [SupplyKind, number][] =>
  inputsOf(view, RECIPES.find((r) => r.works === works)!).map((kind) => [kind, view.stockpiles?.find((s) => s.kind === kind)?.keep ?? KEPT]);

/** The orders with `kind`'s reserve set to `keep`; none is needed for the setting already in force. */
export function setReserve(orders: readonly Order[], row: Pick<StockpileView, 'kind' | 'keep'>, keep: number, standing: number): Order[] {
  const at = orders.findIndex((o) => o.type === 'SetReserve' && o.kind === row.kind);
  if (keep === standing) return orders.filter((_, i) => i !== at);
  const next = [...orders];
  next[at < 0 ? next.length : at] = { type: 'SetReserve', kind: row.kind, keep };
  return next;
}

/**
 * The stockpiles with this turn's queued reserves and sales by hand in force: what the works leave, and the income that
 * follows (core `stockpile::income_from`). The market sells before the works use any.
 */
export function withReserves(view: PlayerView, orders: readonly Order[], rejected: ReadonlySet<number>): readonly StockpileView[] {
  const stock = view.stockpiles ?? [];
  const keeps = new Map(stock.map((s) => [s.kind, s.keep]));
  orders.forEach((o, i) => { if (o.type === 'SetReserve' && !rejected.has(i)) keeps.set(o.kind, o.keep); });
  const sold = new Map(orders.flatMap((o, i) => (o.type === 'MarketSell' && !rejected.has(i) ? [[o.kind, o.amount] as const] : [])));
  if (!sold.size && stock.every((s) => keeps.get(s.kind) === s.keep)) return stock;

  const faction = view.players.find((p) => p.id === view.me)?.faction ?? 'India';
  const madeAt = (works: BuildingKind) => `Made at your ${itemName({ kind: 'Building', building: works }, faction)}`;
  const made = new Set(RECIPES.flatMap((r) => [`Made into ${r.good}`, madeAt(r.works)]));
  const parts = new Map(stock.map((s) => [s.kind, s.income.parts.filter(([label]) => !made.has(label))]));
  // The income rows already hold what a Peace takes this turn. What one brings in arrives after the works have run.
  const arrives = ([label, n]: readonly [string, number]) => n > 0 && label.startsWith('Peace terms with ');
  const free = new Map(stock.map((s) => [s.kind,
    looseStock(s) - (sold.get(s.kind) ?? 0) - pendingOutgoingResources(view, s.kind as Resource) + parts.get(s.kind)!.reduce((n, p) => n + (arrives(p) ? 0 : p[1]), 0)]));
  for (const recipe of RECIPES) {
    const { good, works } = recipe, inputs = inputsOf(view, recipe), cities = worksCities(view, good);
    // A Factory on ammonia makes no Steel.
    const working = good === 'Steel' ? cities.filter((id) => { const c = view.cities.find((x) => x.id === id); return !c || !ammoniaPlant(c); }) : cities;
    const runs = Math.min(working.length * (good === 'Munitions' ? MUNITIONS_PER_WORKS : 1), ...inputs.map((k) => (free.get(k) ?? 0) - (keeps.get(k) ?? 0)));
    if (runs <= 0) continue;
    for (const kind of inputs) {
      free.set(kind, free.get(kind)! - runs);
      parts.get(kind)!.push([`Made into ${good}`, -runs]);
    }
    const n = runs * (good === 'Microchips' ? MICROCHIPS_PER_FAB : 1);
    free.set(good, (free.get(good) ?? 0) + n);
    parts.get(good)?.push([madeAt(works), n]);
  }
  return stock.map((s) => ({ ...s, keep: keeps.get(s.kind)!, income: { total: parts.get(s.kind)!.reduce((n, [, v]) => n + v, 0), parts: parts.get(s.kind)! } }));
}
