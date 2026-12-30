import { Campaigns } from './Campaigns';
import { useState } from 'react';
import { armyRows, withUpgrade, type ArmyOffer, type ArmyUnitRow } from '../armyUpgrades';
import { thousands } from '../score';
import { useGame } from '../store';
import { useCoarsePointer } from './useCoarsePointer';
import { eraName, isNoGoldPlayer } from '../data';
import type { Order, OrderError, PlayerView } from '../types';
import './armyOverview.css';

type Offer = ArmyOffer;
type Row = ArmyUnitRow;
type SortKey = 'name' | 'class' | 'era' | 'hp' | 'status';

export { armyRows };

export function ArmyOverview({ view, orders, errors, readOnly }: { view: PlayerView; orders: Order[]; errors: OrderError[]; readOnly: boolean }) {
  const [sort, setSort] = useState<{ key: SortKey; dir: number }>({ key: 'era', dir: 1 });
  const touch = useCoarsePointer();
  const noGold = isNoGoldPlayer(view);
  const rows = armyRows(view, orders, errors).sort((a, b) => {
    const x = a[sort.key], y = b[sort.key];
    return (typeof x === 'number' && typeof y === 'number' ? x - y : String(x).localeCompare(String(y))) * sort.dir || a.id - b.id;
  });
  const go = (row: Row) => {
    useGame.getState().set({ citiesOpen: false });
    useGame.getState().select({ kind: row.air ? 'air' : 'unit', id: row.id }, true);
    requestAnimationFrame(() => document.querySelector<HTMLElement>('[data-game-map]')?.focus({ preventScroll: true }));
  };
  const upgrade = (offer: Offer) => {
    if (readOnly || offer.blocker) return;
    useGame.getState().editOrders((list, current) => withUpgrade(list, current, view.me, offer));
  };
  return <>
    <p className="army-summary"><b>{rows.length} {rows.length === 1 ? 'unit' : 'units'}</b> · Oldest units first by default. {touch ? 'Tap' : 'Click'} a unit to show it on the map.{readOnly && ' Observation only.'}</p>
    <div className="co-scroll" tabIndex={-1}>
      {view.rule_experiments?.campaigns && !readOnly && <Campaigns view={view} orders={orders} rows={rows} />}
      {rows.length === 0 ? <p className="co-empty">You have no units.</p> : <table className="co-table army-table">
        <thead><tr>{(['name', 'class', 'era', 'hp', 'status'] as const).map((key) => {
          const active = sort.key === key;
          return <th key={key} scope="col" className={`army-col-${key}${active ? ' sorted' : ''}`} aria-sort={active ? sort.dir === 1 ? 'ascending' : 'descending' : 'none'}>
            <button type="button" className="co-sort" onClick={() => setSort({ key, dir: active ? -sort.dir : 1 })}>
              <span>{({ name: 'Unit', class: 'Class', era: 'Era', hp: 'Health', status: 'Status' })[key]}</span>
              <span className={`co-arrow army-arrow${active ? ' on' : ''}`} aria-hidden="true">{active ? (sort.dir === 1 ? '↑' : '↓') : '↕'}</span>
            </button>
          </th>;
        })}<th scope="col" className="army-col-modernize"><span className="army-th-label">Modernize</span></th></tr></thead>
        <tbody>{rows.map((row) => <tr key={`${row.air}-${row.id}`} data-testid="army-row" data-unit={row.id}>
          <th scope="row" className="army-unit-cell"><button type="button" className="co-city" onClick={() => go(row)} aria-label={`Show ${row.name} ${row.id} on map`}>{row.name}<span className="co-sub">#{row.id}</span></button></th>
          <td data-label="Class" className="army-class-cell">{row.class}</td>
          <td data-label="Era" className="army-era-cell">{eraName(row.era)}</td>
          <td data-label="Health" className="army-hp-cell"><span className={row.hp < 60 ? 'bad' : undefined}>{row.hp}</span><span className="army-hp-max">/100</span></td>
          <td data-label="Status" className="army-status-cell"><span className={`army-status${row.status === 'Idle' ? ' idle' : row.status === 'Upgrade queued' ? ' queued' : ''}`}>{row.status}</span></td>
          <td className="army-upgrades">{row.offers.length ? row.offers.map((offer) => <div key={offer.name}>
            <button type="button" className="btn" disabled={readOnly || !!offer.blocker} onClick={() => upgrade(offer)}>Upgrade to {offer.name}</button>
            <span className="co-sub">{noGold ? 'Free' : offer.cost !== null ? `${thousands(offer.cost)} Gold` : 'Price unavailable'}{offer.need ? ` · 1 ${offer.needs?.map((s) => s === 'Microchips' ? 'Microchip' : s).join(' · 1 ') ?? offer.need} supply` : ''}</span>
            {offer.blocker && <span className="co-sub">{offer.blocker}</span>}
          </div>) : <span className="co-sub army-no-upgrade">No upgrade</span>}{row.heldBack && <span className="co-sub">{row.heldBack}</span>}</td>
        </tr>)}</tbody>
      </table>}
    </div>
  </>;
}
