import type { Order, PlayerView, UnitView } from './types';
import { pendingUnitOrder, UNIT_ACTIONS } from './orders';
import { loadedWasmModule } from './wasmClient';

export const STOP_REASON = {
  Complete: 'nothing reachable left to explore',
  Threatened: 'an enemy unit you can see could attack it',
  Damaged: 'health below 60',
  Blocked: 'the planned route was blocked',
};

/** A manual order overrides the persisted intent immediately in the UI. */
export function isExploring(unit: UnitView, orders: Order[]): boolean {
  const pending = pendingUnitOrder(orders, unit.id);
  return pending ? pending.type === 'SetAutomation' && pending.automation === 'Explore' : unit.automation === 'Explore';
}

export function automatedUnits(view: PlayerView, orders: Order[]): UnitView[] {
  return view.units.filter((u) => u.owner === view.me && isExploring(u, orders)).sort((a, b) => a.id - b.id);
}

/** Both local and online seats plan from exactly the view displayed in their client. */
export async function addAutomatedOrders(view: PlayerView, orders: Order[]): Promise<Order[]> {
  const units = automatedUnits(view, orders);
  if (!units.length) return orders;
  const { loadWasmModule } = await import('./wasmClient');
  const wasm = await loadWasmModule();
  const json = JSON.stringify(view);
  const ids = new Set(units.map((u) => u.id));
  // Drop only the automated unit's turn action so free orders (PromoteUnit, RenameUnit) survive End turn (#1535).
  return [...orders.filter((o) => !(UNIT_ACTIONS.has(o.type) && 'unit' in o && ids.has(o.unit))), ...units.map((u): Order =>
    (JSON.parse(wasm.explore_step(json, u.id)) as Order | null) ?? { type: 'SetAutomation', unit: u.id, automation: null, stop_reason: 'Complete' })];
}

const advisorPlans = new WeakMap<PlayerView, Order[]>();

/** The AI brain plans only from this seat's fogged view; this is advice, never submitted orders. */
export function advisorOrders(view: PlayerView): Order[] | null {
  const cached = advisorPlans.get(view);
  if (cached) return cached;
  const wasm = loadedWasmModule();
  if (!wasm) return null;
  try {
    const orders = JSON.parse(wasm.advisor_orders(JSON.stringify(view))) as Order[];
    if (!Array.isArray(orders)) return null;
    advisorPlans.set(view, orders);
    return orders;
  } catch { return null; }
}
