import { useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { canGiftTo, dealsOn, giftRecipient, queuedGift } from '../deals';
import { queuedWarTeams } from '../diplomacy';
import { empireOfPlayer, empireTitle } from '../empires';
import { acceptedOrders, heldOrder } from '../orders';
import { withThe } from '../resources';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerId, PlayerView, TeamId } from '../types';
import { GiftControl } from '../ui/GiveGold';
import { giftLeft, subsidyCounts, type MissionNode } from './model';

export function MissionGift({ view, node, orders }: { view: PlayerView; node: MissionNode; orders: Order[] }) {
  const observer = useGame(isReadOnlyObserver), errors = useGame((s) => s.errors[s.seat]);
  const [choice, choose] = useState<PlayerId | null>(null);
  const left = giftLeft(node);
  if (observer || left <= 0) return null;

  const met = new Set(view.players.filter((p) => p.alive && p.team !== view.team &&
    (view.diplomacy.met === undefined || view.diplomacy.met.includes(p.team))).map((p) => p.team));
  // A surprise war also brings in defenders. Keep direct declarations even when they take effect later.
  const live = acceptedOrders(orders, errors), wars = new Set(queuedWarTeams(view, live));
  for (const order of live) if (order.type === 'DeclareWar') wars.add(order.against);
  const subsidy = !!node.text.subsidy;
  const backOf = (team: TeamId) => node.view?.gifts_back?.find(([t]) => t === team)?.[1] ?? 0;
  const targets = [...met].flatMap((team) => {
    const to = giftRecipient(view, team);
    if (to === null || !canGiftTo(view, team) || wars.has(team) || (subsidy && !subsidyCounts(view, team, wars))) return [];
    // A refused gift keeps its place and its Cancel, but gives nothing.
    return [{ team, to, back: backOf(team), queued: !!heldOrder(orders, errors, (o) => o.type === 'GiveGold' && o.to === to), ...queuedGift(view, to, live) }];
  });
  const reason = isNoGoldPlayer(view) ? 'Your empire doesn’t use Gold.'
    : !dealsOn(view) ? 'Gifts to other teams are off in this game.'
    : !met.size ? 'Meet another team first.'
    : ![...met].some((team) => giftRecipient(view, team) !== null) ? 'No other team you’ve met uses Gold.'
    : subsidy ? 'No empire you can give Gold to is at War with another empire while you are at Peace with both sides.'
    : 'You can’t give Gold to teams at War with you or joining a War against you.';
  const selected = targets.find((t) => t.to === choice) ?? targets.find((t) => t.queued);
  const still = left - targets.reduce((sum, t) => sum + (t === selected ? 0 : Math.max(0, t.arrives - t.back)), 0);
  const amount = still + (selected?.back ?? 0);
  return <div className="ms-gift">
    <p className="ms-keep">{subsidy ? 'Teammates and deals don’t count.' : 'Allies count. Teammates and deals don’t.'} Each team’s gifts back to yours count against what you give them.</p>
    {!targets.length ? <p className="ms-keep">{reason}</p> : <>
      <label>{left} Gold to go
        <select aria-label="Give Gold to" value={selected?.to ?? ''} onChange={(e) => choose(Number(e.target.value))}>
          <option value="" disabled>Choose an empire</option>
          {targets.map(({ to, promised }) => <option key={to} value={to}>{empireOfPlayer(view, to)}{promised ? ` · ${promised} Gold queued` : ''}</option>)}
        </select>
      </label>
      {selected && selected.back > 0 && still > 0 && <p className="ms-keep" data-testid="gift-back">{thousands(selected.back)} Gold from {withThe(empireTitle(view, selected.team))} counts against your gift, so it takes {thousands(amount)}.</p>}
      {selected && (still <= 0 && !selected.queued
        ? <p className="ms-keep" role="status">You’ve already queued at least {left} Gold in gifts.</p>
        : <GiftControl key={`${selected.to}-${amount}`} view={view} to={selected.to} orders={orders} defaultAmount={amount} />)}
    </>}
  </div>;
}
