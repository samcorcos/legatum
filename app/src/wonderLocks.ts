// The Mongols' Yam Relay Station, one per empire: why a city offers none. Shown by the city panel (ui/CityPanel.tsx). No JSX.
import { deedLocked, landmarkOrdered, landmarkTaken } from './missions/model';
import type { CityView, Order, PlayerView } from './types';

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
  if (city.owner !== view.me) return 'No tile here can hold the Yam Relay Station.';
  const at = landmarkOrdered(view, orders), mission = deedLocked(view, orders);
  if (at && at.city.id !== city.id) return `${landmarkTaken(view, at)}.`;
  if (mission) return `Begin the mission “${mission}” first.`;
  // The engine offers it here once the other city has let it go.
  const was = at ? null : landmarkOrdered(view, []);
  return was && was.city.id !== city.id ? `${was.city.name} stops building the Yam Relay Station this turn. You can start it here next turn.` : 'No tile here can hold the Yam Relay Station.';
}
