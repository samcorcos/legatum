// The Mongols' Yam Relay Station, one per empire: why a city offers none. Shown by the city panel (ui/CityPanel.tsx). No JSX.
import { deedLocked } from './missions/model';
import type { CityView, Order, PlayerView, ProductionItem } from './types';

const madeIn = (c: CityView): (ProductionItem | null)[] => [c.detail?.producing ?? null, ...(c.detail?.production_queue ?? [])];

/**
 * Why a Mongol city offers no Yam Relay Station to place: it stands already (here, elsewhere, or in a rival's hands),
 * another of your cities is building it, its mission has not begun, or no tile here qualifies. Null when the city offers one, or is not Mongol.
 */
export function yamRelayHint(view: PlayerView, city: CityView, orders: readonly Order[] = []): string | null {
  if (view.players.find((p) => p.id === city.owner)?.faction !== 'Mongols') return null;
  if (city.detail?.options.some((o) => o.item.kind === 'Wonder' && o.item.building === 'YamRelayStation')) return null;
  const hall = view.courier_halls?.find((h) => h.of === city.owner);
  const nameOf = (id: number, fallback: string) => view.cities.find((c) => c.id === id)?.name ?? fallback;
  if (hall) return hall.holder === city.owner ? `The Yam Relay Station already stands in ${nameOf(hall.city, 'your city')}.`
    : `The Yam Relay Station stands in ${nameOf(hall.city, 'a rival city')}; retake the city instead.`;
  const building = view.cities.find((c) => c.owner === city.owner && c.id !== city.id && c.detail && madeIn(c).some((i) => i?.kind === 'Wonder' && i.building === 'YamRelayStation'));
  const mission = city.owner === view.me ? deedLocked(view, orders) : null;
  return building ? `The Yam Relay Station is already being built in ${building.name}.` : mission ? `Begin the mission “${mission}” first.` : 'No tile here can hold the Yam Relay Station.';
}
