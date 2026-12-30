import { useState } from 'react';
import { assign, campaignPlans, type CampaignPlan } from '../campaigns';
import { isBarbarian } from '../barbarians';
import { atWar } from '../diplomacy';
import { distance } from '../hex';
import { warFront } from '../limitedWars';
import { useGame } from '../store';
import type { Order, PlayerView } from '../types';
import type { ArmyUnitRow } from '../armyUpgrades';

function forecast(p: CampaignPlan, defend: boolean) {
  if (!p.losses) return '';
  const [lo, hi] = p.losses;
  const time = defend ? 'Hold for 3 turns' : p.turns == null ? 'Beyond 3 turns' : `Take in up to ${p.turns} ${p.turns === 1 ? 'turn' : 'turns'}`;
  return `${time} · Estimated losses ${lo === hi ? lo : lo + '–' + hi}`;
}

export function Campaigns({ view, orders, rows }: { view: PlayerView; orders: Order[]; rows: ArmyUnitRow[] }) {
  const [target, choose] = useState<number | null>(null);
  const [picked, pick] = useState<number[]>([]);
  const plans = campaignPlans(view, orders);
  const cities = view.cities.filter(c => atWar(view, c.owner) || (c.owner === view.me && view.units.some(u =>
    u.military && !isBarbarian(u.owner) && atWar(view, u.owner) && distance(u.pos, c.pos) <= 3)));
  const edit = (id: number, members: number[]) => { choose(id); pick(members); };
  const submit = (id: number, members: number[]) => {
    useGame.getState().editOrders(list => assign(list, id, members));
    choose(null);
    pick([]);
  };
  const city = view.cities.find(c => c.id === target);
  const available = city && view.units.filter(u => u.owner === view.me && u.military && u.kind !== 'Scout' && u.occupation_lock == null
    && !plans.some(p => !p.group.stopped && p.group.city !== target && p.group.members.includes(u.id)))
    .sort((a,b) => distance(a.pos, city.pos) - distance(b.pos, city.pos) || a.id-b.id);
  const draft = city && picked.length ? campaignPlans(view, assign(orders, city.id, picked)).find(p => p.group.city === city.id) : undefined;
  const description = (p: CampaignPlan) => {
    const defend = p.group.owner === view.me;
    const enemy = defend ? view.cities.find(c => c.id === p.group.city)?.occupied_from : p.group.owner;
    const team = view.players.find(x => x.id === enemy)?.team;
    const war = team != null ? warFront(view, team) : undefined;
    const due = war?.ends_turn ?? war?.due_turn;
    return <div className="campaign-reason">{p.reason} {forecast(p, defend)}
      {(due != null || war?.waits) && <strong> {war?.waits ? 'Peace countdown paused while a side holds its victory target.' : `Peace due on turn ${due}.`}</strong>}
    </div>;
  };
  return <section className="campaigns" aria-label="Campaigns">
    <div className="campaign-head"><b>Campaigns</b>
      <select aria-label="Campaign objective" value={target ?? ''} onChange={e => {
        if (!e.target.value) { choose(null); return; }
        const id = Number(e.target.value);
        edit(id, plans.find(p => p.group.city === id)?.group.members ?? []);
      }}>
        <option value="">{cities.length ? 'Choose a city…' : 'No enemy city or threatened home city'}</option>
        {cities.map(c => <option key={c.id} value={c.id}>{c.owner === view.me ? 'Defend' : 'Take'} {c.name}</option>)}
      </select>
    </div>
    {view.campaigns?.filter(g => g.stopped).map(g => <p key={g.city}>{g.name} · {g.stopped}</p>)}
    {plans.map(p => <div key={p.group.city} className="campaign-current">
      <div className="campaign-head"><b>{p.group.owner === view.me ? 'Defend' : 'Take'} {p.group.name}</b>
        <span>{p.group.members.map(id => (rows.find(r => r.id === id)?.name ?? 'Unit') + ' ' + id).join(', ')}</span>
        <button className="btn" onClick={() => {
          useGame.getState().set({ citiesOpen: false });
          useGame.getState().jumpTo(p.group.at, true, true);
        }}>Show on map</button>
        {!p.group.stopped && <button className="btn" onClick={() => edit(p.group.city, p.group.members)}>Edit units</button>}
        {!p.group.stopped && <button className="btn" onClick={() => submit(p.group.city, [])}>End campaign</button>}
      </div>
      {description(p)}
    </div>)}
    {city && <div>
      <p>Closest units first. Units with other orders join the plan when those orders finish.</p>
      <div className="campaign-pick">{available?.map(u => <label key={u.id}>
        <input type="checkbox" checked={picked.includes(u.id)} disabled={picked.length >= 10 && !picked.includes(u.id)}
          onChange={e => pick(e.target.checked ? [...picked,u.id] : picked.filter(id => id !== u.id))} />
        {rows.find(r => r.id === u.id)?.name} {u.id} · {u.hp} health · {distance(u.pos, city.pos)} {distance(u.pos, city.pos) === 1 ? 'tile' : 'tiles'}{u.goto || u.standing_order || u.automation ? ' · ' + (rows.find(r => r.id === u.id)?.status ?? 'Busy') : ''}
      </label>)}</div>
      {draft && description(draft)}
      <div className="campaign-head"><button className="btn primary" disabled={!draft || !!draft.group.stopped} onClick={() => submit(city.id, picked)}>Assign {picked.length} / 10</button>
        <button className="btn" onClick={() => choose(null)}>Cancel</button>
        <small>Estimates use visible enemies. Reinforcements can change the result.</small>
      </div>
    </div>}
  </section>;
}
