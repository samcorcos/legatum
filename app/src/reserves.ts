// What the works leave of each material (core `Order::SetReserve`, `stockpile::reserve`): a standing setting the player
// changes in a stockpile chip's tip. A change queued this turn is already in the income the chips show.
import { promisedResources } from './deals';
import { MUNITIONS_PER_WORKS, ammoniaPlant } from './industry';
import { soldAtMarket, withoutHandOrder } from './market';
import { KEPT, looseStock, pendingOutgoingResources } from './stockpile';
import type { BuildingKind, CityId, Order, PlayerView, StockpileView, SupplyKind } from './types';
import { clientCall } from './wasmClient';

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
 * `stock`, as this turn's orders leave it, with the income that follows: the works run on what is left after builds,
 * purchases, offers and the market's sales. `orders` are the accepted ones. The engine works it out (core
 * `stockpile::planned_income`); until it has loaded, the income is the one the turn began with.
 */
export function withWorksIncome(view: PlayerView, orders: readonly Order[], stock: readonly StockpileView[]): readonly StockpileView[] {
  if (!view.industry) return stock;
  const promised = (kind: SupplyKind) => pendingOutgoingResources(view, kind) + promisedResources(view, withoutHandOrder(orders, kind), kind);
  const rows = stock.map((s) => {
    const { byHand, byRule } = soldAtMarket(view, orders, s);
    return { kind: s.kind, keep: s.keep, income: s.income, left: looseStock(s) - promised(s.kind) - byHand - byRule };
  });
  const before = new Map(view.stockpiles?.map((s) => [s.kind, s]));
  if (rows.every((r) => { const s = before.get(r.kind)!; return r.keep === s.keep && r.left === looseStock(s) - pendingOutgoingResources(view, r.kind); })) return stock;

  const standing = Object.fromEntries(RECIPES.map(({ good }) => {
    const cities = worksCities(view, good);
    // A Factory on ammonia makes no Steel.
    const working = good === 'Steel' ? cities.filter((id) => { const c = view.cities.find((x) => x.id === id); return !c || !ammoniaPlant(c); }) : cities;
    return [good, working.length * (good === 'Munitions' ? MUNITIONS_PER_WORKS : 1)];
  }));
  const faction = view.players.find((p) => p.id === view.me)?.faction ?? 'India';
  const income = clientCall<Partial<Record<SupplyKind, StockpileView['income']>>>({}, { m: 'stock_income', known: view.research.known, faction, rows, standing });
  return income ? stock.map((s) => ({ ...s, income: income[s.kind] ?? s.income })) : stock;
}
