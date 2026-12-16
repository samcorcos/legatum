import { useMemo } from 'react';
import { tileBuyState } from '../cityTileBuy';
import { toggleBuyTile } from '../orders';
import { useGame } from '../store';
import type { CityView, PlayerView } from '../types';
import { CostChip } from './CostChip';
import { Amounts } from './Amounts';
import './CityBorders.css';

/**
 * The city's one "Buy a tile" control. A building city shows it as a full-width row under "Tiles N worked · M owned" (slot
 * `territory`); an idle city, whose panel opens on the picker, shows a compact button in the picker's head (slot `inline`). It
 * opens the placement mode on the map, where every buyable tile carries its price. Disabled, the label stays and the reason sits
 * beside it in sentence case. Once a tile is queued the control becomes a row (slot `row`, or `territory`) naming the tile, with
 * its cost chip and a Cancel. A tile uses the city's one purchase a turn, shared with buying an item: a queued item purchase
 * disables the button ("Cancel the Settler purchase first"), as a queued tile refuses an item. An occupied city (frozen by an
 * occupation lock) shows no control: its banner already says it buys nothing.
 */
export function CityBorders({ city, view, onChoose, slot }: { city: CityView; view: PlayerView; onChoose: () => void; slot: 'row' | 'inline' | 'territory' }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? [];
  const errors = useGame((s) => s.errors[s.seat]) ?? [];
  const editOrders = useGame((s) => s.editOrders);
  const buy = useMemo(() => tileBuyState(city, view, orders, errors), [city, view, orders, errors]);
  if (!city.detail) return null;
  if (buy.queued) {
    if (slot === 'inline') return null;
    const { tile, what, price, goldBefore, error } = buy.queued;
    return <div className="city-borders" data-testid="city-buy-tile">
      <div className="city-borders-buy">
        <span className="city-borders-queued">Buying {what}</span>
        <CostChip spends={[{ unit: 'Gold', amount: price, from: goldBefore, to: goldBefore - price }]} when="after Ready" />
        <button className="btn" disabled={view.finished} aria-label={`Cancel buying the tile: ${what}`}
          onClick={() => editOrders((o) => toggleBuyTile(o, city.id, tile))}>Cancel</button>
        {error ? <span className="hint bad">{error}</span> : null}
      </div>
    </div>;
  }
  if (slot === 'row') return null;
  const reason = buy.reason;
  const wide = slot === 'territory';
  const button = <button className={`btn city-borders-button${wide ? ' wide' : ''}`} disabled={view.finished || !!reason} title={buy.blocker ?? undefined}
    data-testid="city-buy-tile" aria-describedby={reason ? `city-buy-tile-reason-${city.id}` : undefined} onClick={onChoose}>
    {reason ? 'Buy a tile' : <>Buy a tile · from <Amounts text={`${buy.cheapest} Gold`} /></>}
  </button>;
  const control = <>{button}{reason ? <span className="city-borders-reason" id={`city-buy-tile-reason-${city.id}`}>{reason}</span> : null}</>;
  return slot === 'inline' ? control : <div className={`city-borders${wide ? ' wide' : ''}`}>{control}</div>;
}
