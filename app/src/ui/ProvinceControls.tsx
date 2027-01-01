// Provinces: what a province puts first, the province card in one of its cities, and the choice of a city to run
// by hand. The Cities section, the city panel and the questions on the map share them, so each says and orders the same thing.
import { feel } from '../feel';
import { answerDecision } from '../notice';
import { effectiveFocus, FOCUS_RULE, joinLabel, mayJoinProvince, mayRunByHand, movesThisTurn, provinceFocuses, provinceJoins, provinceOf, withoutJoin, withoutMove, withProvinceFocus, withRunByHand } from '../provinces';
import type { CityRow } from '../citiesOverview';
import { useGame } from '../store';
import type { CityId, CityView, Faction, Order, PlayerView, Province } from '../types';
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

/** Keep a city you were giving to a province. If another city was to take its place, a line over the map says it won't. */
export function undoJoin(view: PlayerView, orders: readonly Order[], city: CityId): void {
  const edit = (list: readonly Order[]) => withoutJoin(view, list, city), next = edit(orders);
  const back = orders.find((o) => o.type === 'RunByHand' && !next.includes(o)), name = (id: CityId) => view.cities.find((c) => c.id === id)?.name;
  if (back?.type === 'RunByHand' && back.city !== null) answerDecision(`You keep running ${name(city)}, so ${name(back.city)} stays in its province.`, edit);
  else useGame.getState().editOrders(edit);
}

/** In a city's panel: give a city you run to a province, or run a province city yourself. Null when neither is allowed. */
export function CityRunner({ view, city, orders, disabled }: { view: PlayerView; city: CityView; orders: readonly Order[]; disabled: boolean }) {
  const { editOrders } = useGame.getState();
  const type = provinceOf(view, city.id) ? 'RunByHand' : 'JoinProvince';
  const undo = () => { if (type === 'JoinProvince') undoJoin(view, orders, city.id); else editOrders((list) => withoutMove(list, type, city.id)); feel.select(); };
  if (movesThisTurn(orders, type, city.id)) return <p className="pv-chosen" role="status" data-testid="city-runner-chosen">
    <span>{type === 'JoinProvince' ? 'A governor runs this city from next turn.' : 'You run this city from next turn.'}</span>
    <button type="button" className="btn" disabled={disabled} onClick={undo}>Undo</button>
  </p>;
  const send = (next: (list: readonly Order[]) => Order[]) => { editOrders(next, 'commit'); feel.commit(); };
  if (type === 'RunByHand') return mayRunByHand(view, orders, city.id)
    ? <button type="button" className="btn pv-run" disabled={disabled} data-testid="run-city-yourself" onClick={() => send((list) => [...list, { type, city: city.id }])}>Run this city yourself</button>
    : null;
  if (!mayJoinProvince(view, city.id)) return null;
  // Another city on the move this turn may take the last place in that province.
  const joins = orders.some((o) => o.type === 'JoinProvince' || (o.type === 'RunByHand' && o.city !== null)) ? null : provinceJoins(view, city.pos);
  return <div className="pv-give" data-testid="city-give">
    <button type="button" className="btn" disabled={disabled} data-testid="join-province" data-advisor="joinProvince" onClick={() => send((list) => [...list, { type, city: city.id }])}>{joinLabel(joins)}</button>
    <span className="pv-note">Its governor will choose what to build.</span>
  </div>;
}

/** The rows a player picks a city to run by hand from, or those chosen this turn, each with its Undo. */
export function ReplacementChoice({ view, rows, orders, disabled }: { view: PlayerView; rows: CityRow[]; orders: readonly Order[]; disabled: boolean }) {
  const { editOrders } = useGame.getState();
  const chosen = orders.flatMap((o) => (o.type === 'RunByHand' && o.city !== null ? [o.city] : []));
  if (chosen.length) return <>{chosen.map((id) => <p key={id} className="pv-chosen" role="status" data-testid="run-by-hand-chosen">
    <span>You run <b>{view.cities.find((c) => c.id === id)?.name}</b> from next turn.</span>
    <button type="button" className="btn" disabled={disabled} onClick={() => { editOrders((list) => withoutMove(list, 'RunByHand', id)); feel.select(); }}>Undo</button>
  </p>)}</>;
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
