import { useState } from 'react';
import { useGame } from '../store';
import { eraName, isNoGoldPlayer, itemName, unitClass, unitEraTier } from '../data';
import { pendingAirOrder, pendingUnitOrder, setAirOrder, setUnitOrder } from '../orders';
import { unitNeed } from '../resources';
import type { Order, OrderError, PlayerView, Resource } from '../types';
import { pendingSpend } from './productionPurchases';
import { upgradeCheck } from './UnitImprovements';
import './armyOverview.css';

type Offer = { order: Order; name: string; cost: number | null; need?: Resource | null; blocker: string | null };
type Row = { id: number; air: boolean; name: string; class: string; era: number; hp: number; status: string; heldBack?: string; offers: Offer[] };
type SortKey = 'name' | 'class' | 'era' | 'hp' | 'status';

/** View-owned prices and the same reservations as the individual unit cards. */
export function armyRows(view: PlayerView, orders: Order[], errors: OrderError[]): Row[] {
  const spend = pendingSpend(view, orders, errors);
  const noGold = isNoGoldPlayer(view);
  const faction = view.players.find((p) => p.id === view.me)?.faction;
  const name = (kind: Parameters<typeof unitClass>[0]) => itemName({ kind: 'Unit', unit: kind }, faction);
  const ground = view.units.filter((u) => u.owner === view.me).map((u): Row => {
    const pending = pendingUnitOrder(orders, u.id);
    const order: Order = { type: 'UpgradeUnit', unit: u.id };
    const balance = spend.available(order);
    const check = upgradeCheck(u, view, balance.gold, balance.supply);
    const status = pending?.type === 'UpgradeUnit' ? 'Upgrade queued' : pending ? 'Order queued'
      : u.occupation_lock != null ? 'Locked' : u.standing_order === 'Heal' ? 'Healing'
      : u.standing_order === 'AutoFire' ? 'Auto-fire' : u.standing_order === 'Sleep' || u.fortify > 0 ? 'Fortified'
      : u.automation ? 'Automated' : u.goto ? 'Moving' : 'Idle';
    return { id: u.id, air: false, name: name(u.kind), class: unitClass(u.kind) ?? 'Civilian', era: unitEraTier(u.kind), hp: u.hp, status, heldBack: u.upgrade_held_back ? `${name(u.upgrade_held_back.to)} needs ${u.upgrade_held_back.need}` : undefined,
      offers: check ? [{ order, name: name(check.to), cost: check.cost, need: check.need,
        blocker: pending ? 'Cancel the queued order in the unit card first.' : check.blocker ?? (u.upgrade_cost === null ? 'Upgrade unavailable here.' : null) }] : [] };
  });
  const air = (view.aircraft ?? []).filter((u) => u.owner === view.me).map((u): Row => {
    const pending = pendingAirOrder(orders, u.id);
    const balance = spend.available({ type: 'UpgradeAircraft', plane: u.id });
    return { id: u.id, air: true, name: name(u.kind), class: 'Air', era: unitEraTier(u.kind), hp: u.hp,
      status: pending?.type === 'UpgradeAircraft' ? 'Upgrade queued' : pending ? 'Order queued' : 'At base',
      offers: (u.upgrade_options ?? []).map((option) => {
        const need = unitNeed(option.to);
        const spare = need && need !== unitNeed(u.kind) ? (view.supply?.find((s) => s.resource === need)?.spare ?? 0) - (balance.supply.get(need) ?? 0) : 1;
        return { order: { type: 'UpgradeAircraft', plane: u.id, to: option.via }, name: name(option.to), cost: noGold ? 0 : option.cost, need,
          blocker: pending ? 'Cancel the queued order in the aircraft card first.' : !noGold && balance.gold < option.cost ? `Needs ${option.cost} Gold (${balance.gold} available).` : spare <= 0 ? `Needs 1 spare ${need}.` : null };
      }) };
  });
  return [...ground, ...air];
}

export function ArmyOverview({ view, orders, errors, readOnly }: { view: PlayerView; orders: Order[]; errors: OrderError[]; readOnly: boolean }) {
  const [sort, setSort] = useState<{ key: SortKey; dir: number }>({ key: 'era', dir: 1 });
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
    useGame.getState().editOrders((list, current) => {
      const state = useGame.getState();
      if (current.me !== view.me || current.finished || !state.humans.includes(current.me) || !current.players.find((p) => p.id === current.me)?.is_human) return list;
      // Re-check live reservations before a second click can spend the same Gold or supply.
      const fresh = armyRows(current, list, useGame.getState().errors[useGame.getState().seat] ?? []).flatMap((r) => r.offers)
        .find((o) => JSON.stringify(o.order) === JSON.stringify(offer.order));
      if (!fresh || fresh.blocker) return list;
      return offer.order.type === 'UpgradeAircraft' ? setAirOrder(list, offer.order) : setUnitOrder(list, offer.order);
    });
  };
  return <>
    <p className="army-summary"><b>{rows.length} {rows.length === 1 ? 'unit' : 'units'}</b> · Oldest units first by default. Click a unit to show it on the map.{readOnly && ' Observation only.'}</p>
    <div className="co-scroll" tabIndex={-1}>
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
            <span className="co-sub">{noGold ? 'Free' : offer.cost !== null ? `${offer.cost} Gold` : 'Price unavailable'}{offer.need ? ` · 1 ${offer.need} supply` : ''}</span>
            {offer.blocker && <span className="co-sub">{offer.blocker}</span>}
          </div>) : <span className="co-sub army-no-upgrade">No upgrade</span>}{row.heldBack && <span className="co-sub">{row.heldBack}</span>}</td>
        </tr>)}</tbody>
      </table>}
    </div>
  </>;
}
