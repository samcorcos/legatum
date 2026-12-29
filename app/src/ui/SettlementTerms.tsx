// Limited wars (Beta): the cities a Peace settles, as the peace table's body. One component for the desktop plate
// (celebrate/SettlementTable.tsx) and the phone page (mobile/pages/race/SettlementPage.tsx), which frame it.
import { useState } from 'react';
import { backlashText, imposeText, noDealText, wearinessParts } from '../limitedWars';
import type { SettlementDraft } from '../settlementDraft';
import type { CityId, ClaimView, PlayerView, Weariness } from '../types';
import { Icon } from './bits';
import './settlementTerms.css';

function Row({ c, on, keep, back, note, toggle }: { c: ClaimView; on: boolean; keep: string; back: string; note?: string; toggle(city: CityId): void }) {
  const pick = (next: boolean) => { if (next !== on) toggle(c.city); };
  return <li className="st-row" data-testid={`settle-${c.city}`}>
    <span className="st-city"><b>{c.name}</b>{note && <small>{note}</small>}</span>
    <span className="st-choice" role="group" aria-label={c.name}>
      <button type="button" aria-pressed={on} className={on ? 'on' : ''} onClick={() => pick(true)}>{keep}</button>
      <button type="button" aria-pressed={!on} className={on ? '' : 'on'} onClick={() => pick(false)}>{back}</button>
    </span>
  </li>;
}

function Tired({ who, w }: { who: string; w: Weariness }) {
  return <div className="st-tired">
    <span className="st-tired-who">{who}</span>
    <span className="st-bar" role="meter" aria-label={`${who}: war weariness`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={w.total}><i style={{ width: `${w.total}%` }} /></span>
    <b>{w.total}</b>
    <small>{wearinessParts(w)}</small>
  </div>;
}

export function SettlementTerms({ view, draft: d, name, asking = false }: { view: PlayerView; draft: SettlementDraft; name: string; /** Opened to ask for a city. */ asking?: boolean }) {
  // Asking for a city your army never took is the greedy option: folded until one is asked for.
  const [more, setMore] = useState(asking || d.others.some((c) => d.cities.includes(c.city)));
  const on = (c: ClaimView) => d.cities.includes(c.city);
  const points = (c: ClaimView) => (c.points > 1 ? `Original capital: counts as ${c.points} conquests` : undefined);
  const imposing = imposeText(view, d.front);
  return <div className="st-terms" data-testid="settlement-terms">
    {imposing && <p className={`st-impose${d.impose ? '' : ' hot'}`} data-testid="settle-impose">{imposing}</p>}
    {d.held.length > 0 && <section aria-label="Cities you occupy"><div className="st-head"><h3>You occupy</h3>
        {d.held.length > 2 && <button type="button" className="st-more" data-testid="settle-all" onClick={() => d.keepAll(!d.held.some(on))}>{d.held.some(on) ? 'Give all back' : 'Keep all'}</button>}</div>
      <ul>{d.held.map((c) => <Row key={c.city} c={c} on={on(c)} keep="Keep" back="Give back" note={points(c)} toggle={d.toggle} />)}</ul></section>}
    {d.lost.length > 0 && d.impose && <p className="st-note">You get back {d.lost.map((c) => c.name).join(', ')}.</p>}
    {d.lost.length > 0 && !d.impose && <section aria-label="Cities they occupy"><h3>They occupy</h3>
      <ul>{d.lost.map((c) => <Row key={c.city} c={c} on={on(c)} keep="Let them keep" back="Get back" note={points(c)} toggle={d.toggle} />)}</ul></section>}
    {d.held.length + d.lost.length === 0 && <p className="st-note">{d.cities.length === 0 ? 'Neither side occupies a city: Peace changes no borders.' : 'Neither side occupies a city.'}</p>}
    {d.others.length > 0 && <section aria-label="Cities you may ask for">
      {more ? <><h3>{d.held.length + d.lost.length ? 'Ask for more' : 'Ask for a city'}</h3>
        <p className="st-note">Your army doesn’t hold these. Each counts as 2 conquests.</p>
        <ul>{d.others.map((c) => <Row key={c.city} c={c} on={on(c)} keep="Demand" back="Leave" toggle={d.toggle} />)}</ul></>
        : <button type="button" className="st-more" data-testid="settle-more" onClick={() => setMore(true)}>+ Ask for more cities</button>}
    </section>}
    {d.backlash.length > 0 && <div className="st-price">{d.backlash.map((b) => <p key={b.team} className={`st-backlash${b.after >= b.target ? ' hot' : ''}`} data-testid="settle-backlash"><Icon name="ui-alert" size={13} />{backlashText(view, b)}</p>)}</div>}
    <section aria-label="War weariness"><h3>War weariness</h3>
      <Tired who="You" w={d.front.mine} /><Tired who={name} w={d.front.theirs} />
      <p className="st-note" data-testid="settle-no-deal">{d.impose && 'If you wait: '}{noDealText(view, d.front, d.blocked || d.unchanged || d.impose ? undefined : d.cities)}</p></section>
  </div>;
}

/** When the terms take effect or can be answered. */
export const IMPOSE_WHEN = 'Peace comes when you end the turn, unless one of their cities is won back first.';

const lowerThe = (name: string) => name.replace(/^The /, 'the ');

/** Their answer to the cities on the table: an AI empire's is live, a player's is their own. */
export function settlementVerdict(d: SettlementDraft, they: string): { tone: 'yes' | 'no' | 'muted'; text: string } | null {
  if (d.unchanged || d.impose) return null;
  return d.answer === 'yes' ? { tone: 'yes', text: `${they} would sign this now.` }
    : d.answer === 'no' ? { tone: 'no', text: `${they} won’t sign this now.` }
      : d.answer === 'human' ? { tone: 'muted', text: `A player leads ${lowerThe(they)}: they answer for themselves.` } : null;
}
