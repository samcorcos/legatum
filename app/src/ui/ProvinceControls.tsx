// Provinces (Beta): what a province puts first, the province card in one of its cities, and the choice of a city to run
// by hand. The Cities screen, the city panel and the phone's pages share them, so each says and orders the same thing.
import { feel } from '../feel';
import { effectiveFocus, FOCUS_RULE, PROVINCE_FOCUSES, withoutRunByHand, withProvinceFocus, withRunByHand } from '../provinces';
import type { CityRow } from '../citiesOverview';
import { useGame } from '../store';
import type { Order, PlayerView, Province } from '../types';
import { signed, YieldIcon } from './bits';
import './ProvinceControls.css';

/** The five things a governor can put first. The phone passes its own segment style. */
export function FocusPicker({ province, orders, disabled, className = 'pv-focus' }: { province: Province; orders: readonly Order[]; disabled: boolean; className?: string }) {
  const focus = effectiveFocus(province, orders);
  return <div className={className} role="radiogroup" aria-label={`What ${province.name} puts first`} title={FOCUS_RULE} data-testid="province-focus" data-advisor="provinceFocus" data-advisor-target="provinceFocus">
    {PROVINCE_FOCUSES.map((f) => <button key={f} type="button" role="radio" aria-checked={focus === f} className={focus === f ? 'on' : ''} disabled={disabled}
      onClick={() => { useGame.getState().editOrders((list) => withProvinceFocus(list, province, f), 'commit'); feel.select(); }}>{f}</button>)}
  </div>;
}

/** The rows a player picks a city to run by hand from, or the one chosen this turn with its Undo. */
export function ReplacementChoice({ view, rows, orders, disabled, compact = false }: { view: PlayerView; rows: CityRow[]; orders: readonly Order[]; disabled: boolean; compact?: boolean }) {
  const { editOrders } = useGame.getState();
  const chosen = orders.findLast((o): o is Extract<Order, { type: 'RunByHand' }> => o.type === 'RunByHand')?.city;
  const button = compact ? 'm-btn' : 'btn';
  if (chosen) return <p className="pv-chosen" role="status" data-testid="run-by-hand-chosen">
    <span>You run <b>{view.cities.find((c) => c.id === chosen)?.name}</b> from next turn.</span>
    <button type="button" className={button} disabled={disabled} onClick={() => { editOrders(withoutRunByHand); feel.select(); }}>Undo</button>
  </p>;
  return <ul className="pv-replacements">
    {rows.map((r) => <li key={r.id} data-testid="replacement" data-city={r.id}>
      <span className="pv-rep-name"><b>{r.name}</b> <small>{r.population} population</small></span>
      <span className="pv-rep-yields">
        <span><YieldIcon k="food" size={13} />{signed(r.foodNet)}</span><span><YieldIcon k="production" size={13} />{r.production}</span>
        <span><YieldIcon k="gold" size={13} />{r.gold}</span><span><YieldIcon k="science" size={13} />{r.science}</span>
      </span>
      <button type="button" className={button} disabled={disabled} aria-label={`Run ${r.name} yourself`} onClick={() => { editOrders((list) => withRunByHand(list, r.id), 'commit'); feel.commit(); }}>Run it</button>
    </li>)}
  </ul>;
}
