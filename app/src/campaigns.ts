import type { Campaign, Order, PlayerView } from './types';
import { loadedWasmModule } from './wasmClient';

export type CampaignPlan = {
  group: Campaign;
  orders: Order[];
  reason: string;
  turns: number | null;
  losses: [number, number] | null;
};

const cache = new WeakMap<PlayerView, Map<string, CampaignPlan[]>>();

/** Shared by the map, the Army list and the unit cycle. Never stage generated orders. */
export function campaignPlans(view: PlayerView, orders: Order[]): CampaignPlan[] {
  if (!view.rule_experiments?.campaigns || (!view.campaigns?.length && !orders.some(o => o.type === 'SetCampaign'))) return [];
  const wasm = loadedWasmModule();
  if (!wasm?.campaign_preview) return [];
  const key = JSON.stringify(orders);
  const recent = cache.get(view) ?? new Map<string, CampaignPlan[]>();
  const found = recent.get(key);
  if (found) return found;
  const plans = JSON.parse(wasm.campaign_preview(JSON.stringify(view), key)) as CampaignPlan[];
  if (recent.size >= 8) recent.clear();
  recent.set(key, plans);
  cache.set(view, recent);
  return plans;
}

export function assign(orders: Order[], city: number, members: number[]): Order[] {
  // Preserve edit order. A unit can leave one roster and join another in the same turn.
  return [...orders, { type: 'SetCampaign', city, members }];
}
