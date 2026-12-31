// Provinces: what a province puts first, the province card in one of its cities, and the choice of a city to run
// by hand. The Cities screen, the city panel and the questions on the map share them, so each says and orders the same thing.
import { feel } from '../feel';
import { effectiveFocus, FOCUS_RULE, provinceFocuses, withoutRunByHand, withProvinceFocus, withRunByHand } from '../provinces';
import type { CityRow } from '../citiesOverview';
import { useGame } from '../store';
import type { Faction, Order, PlayerView, Province } from '../types';
import { signed, YieldIcon } from './bits';
import './ProvinceControls.css';

/** The things this people's governors can put first. */
export function FocusPicker({ province, faction, orders, disabled }: { province: Province; faction: Faction | undefined; orders: readonly Order[]; disabled: boolean }) {
  const focus = effectiveFocus(province, orders);
  return <div className="pv-focus" role="radiogroup" aria-label={`What ${province.name} puts first`} title={FOCUS_RULE} data-testid="province-focus" data-advisor="provinceFocus">
    {provinceFocuses(faction).map((f) => <button key={f} type="button" role="radio" aria-checked={focus === f} className={focus === f ? 'on' : ''} disabled={disabled}
      onClick={() => { useGame.getState().editOrders((list) => withProvinceFocus(list, province, f), 'commit'); feel.select(); }}>{f}</button>)}
  </div>;
}

/** The rows a player picks a city to run by hand from, or the one chosen this turn with its Undo. */
export function ReplacementChoice({ view, rows, orders, disabled }: { view: PlayerView; rows: CityRow[]; orders: readonly Order[]; disabled: boolean }) {
  const { editOrders } = useGame.getState();
  const chosen = orders.findLast((o): o is Extract<Order, { type: 'RunByHand' }> => o.type === 'RunByHand')?.city;
  if (chosen) return <p className="pv-chosen" role="status" data-testid="run-by-hand-chosen">
    <span>You run <b>{view.cities.find((c) => c.id === chosen)?.name}</b> from next turn.</span>
    <button type="button" className="btn" disabled={disabled} onClick={() => { editOrders(withoutRunByHand); feel.select(); }}>Undo</button>
  </p>;
  return <ul className="pv-replacements">
    {rows.map((r) => <li key={r.id} data-testid="replacement" data-city={r.id}>
      <span className="pv-rep-name"><b>{r.name}</b> <small>{r.population} population</small></span>
      <span className="pv-rep-yields">
        <span><YieldIcon k="food" size={13} />{signed(r.foodNet)}</span><span><YieldIcon k="production" size={13} />{r.production}</span>
        <span><YieldIcon k="gold" size={13} />{r.gold}</span><span><YieldIcon k="science" size={13} />{r.science}</span>
      </span>
      <button type="button" className="btn" disabled={disabled} aria-label={`Run ${r.name} yourself`} onClick={() => { editOrders((list) => withRunByHand(list, r.id), 'commit'); feel.commit(); }}>Run it</button>
    </li>)}
  </ul>;
}
