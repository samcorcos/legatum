// The build the advisor would start in an idle city, shared by the old phone layout's Next: Build ring
// (ui/PhoneNextBuild.tsx) and the phone shell's city tray (mobile/trays/cityCards.ts). No JSX, no store.
import { itemKey } from './data';
import type { Order, PlayerView, ProductionItem } from './types';

const isPick = (o: Order, city: number): o is Extract<Order, { type: 'SetProduction' | 'SetProductionQueue' }> =>
  (o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === city;

/**
 * The item key of the build the advisor's plan (the Hard AI's orders for this seat, `automation.ts::advisorOrders`)
 * starts in `cityId`, while that city is the player's, builds nothing, has nothing queued and has no build chosen this
 * turn. Null otherwise: a city already building is never led by a suggestion.
 */
export function advisorBuildPick(view: PlayerView, orders: readonly Order[], cityId: number, plan: readonly Order[] | null | undefined): string | null {
  const city = view.cities.find((c) => c.id === cityId);
  const d = city?.detail;
  if (!city || !d || city.owner !== view.me || d.producing || d.production_queue?.length) return null;
  if (orders.some((o) => isPick(o, city.id))) return null;
  const pick = plan?.find((o) => isPick(o, city.id));
  const item: ProductionItem | undefined = pick?.type === 'SetProduction' ? pick.item : pick?.type === 'SetProductionQueue' ? pick.queue[0] : undefined;
  return item ? itemKey(item) : null;
}
