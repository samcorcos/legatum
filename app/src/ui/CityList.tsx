import { useGame } from '../store';
import { empireOfPlayer } from '../empires';
import type { PlayerView } from '../types';
import { itemName } from '../data';
import { effectiveProduction } from '../orders';
import { PlayerBadge } from './PlayerBadge';
import { queueHeadBlock } from './forecastWarnings';
import { feel } from '../feel';
import { isOccupied } from '../limitedWars';

/** Every known city is reachable without the canvas, including cities already producing. */
export function CityList({ view }: { view: PlayerView }) {
  const select = useGame((s) => s.select);
  const selection = useGame((s) => s.selection);
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const cities = [...view.cities].sort((a, b) => Number(b.owner === view.me) - Number(a.owner === view.me) || a.name.localeCompare(b.name));
  // The count is yours; known foreign cities are listed too, and counted separately.
  const mine = cities.filter((c) => c.owner === view.me).length;
  const foreign = cities.length - mine;
  // An eliminated empire can have no known cities to list.
  if (!cities.length) return null;
  return (
    <details className="city-list">
      <summary>Cities seen <b>{mine}</b>{foreign > 0 && <span className="muted"> · {foreign} foreign</span>}</summary>
      <div className="city-list-items" role="group" aria-label="Cities seen">
        {cities.map((city) => {
          const owner = view.players.find((p) => p.id === city.owner);
          return (
            <button key={city.id} aria-pressed={selection?.kind === 'city' && selection.id === city.id}
              onClick={() => { select({ kind: 'city', id: city.id }, true); feel.select(); }}>
              <PlayerBadge id={city.owner} name={empireOfPlayer(view, city.owner)} />
              <span>{city.name}</span>
              {city.detail && (() => {
                if (city.detail.disposition === 'Occupied') {
                  return <span className="muted city-list-production">{isOccupied(city) ? 'Occupied' : 'Occupied outpost'}</span>;
                }
                if (city.detail.disposition === 'Pending') {
                  return <span className="muted city-list-production">Choose disposition</span>;
                }
                // Pending choices count. A queue with nothing in production starts next, waits, or holds an item the city can't build.
                const current = effectiveProduction(orders, city.id, city.detail.producing);
                const head = city.detail.production_queue?.[0];
                const block = head && queueHeadBlock(city.detail, head);
                return <span className="muted city-list-production">{current ? itemName(current, owner?.faction)
                  : head ? `${!block ? 'Next' : block.kind === 'gone' ? "Can't build" : 'Waiting'}: ${itemName(head, owner?.faction)}` : 'No production'}</span>;
              })()}
            </button>
          );
        })}
      </div>
    </details>
  );
}
