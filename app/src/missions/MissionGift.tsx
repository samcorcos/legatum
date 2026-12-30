import { useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { canGiftTo, dealsOn, giftRecipient, queuedGift } from '../deals';
import { queuedWarTeams } from '../diplomacy';
import { empireOfPlayer } from '../empires';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerId, PlayerView } from '../types';
import { GiftControl } from '../ui/GiveGold';
import { giftLeft, subsidyCounts, type MissionNode } from './model';

export function MissionGift({ view, node, orders }: { view: PlayerView; node: MissionNode; orders: Order[] }) {
  const observer = useGame(isReadOnlyObserver);
  const [choice, choose] = useState<PlayerId | null>(null);
  const left = giftLeft(node);
  if (observer || left <= 0) return null;

  const met = new Set(view.players.filter((p) => p.alive && p.team !== view.team &&
    (view.diplomacy.met === undefined || view.diplomacy.met.includes(p.team))).map((p) => p.team));
  // A surprise war also brings in defenders. Keep direct declarations even when they take effect later.
  const wars = new Set(queuedWarTeams(view, orders));
  for (const order of orders) if (order.type === 'DeclareWar') wars.add(order.against);
  const subsidy = !!node.text.subsidy;
  const targets = [...met].flatMap((team) => {
    const to = giftRecipient(view, team);
    if (to === null || !canGiftTo(view, team) || wars.has(team) || (subsidy && !subsidyCounts(view, team, wars))) return [];
    return [{ to, ...queuedGift(view, to, orders) }];
  });
  const reason = isNoGoldPlayer(view) ? 'Your empire doesn’t use Gold.'
    : !dealsOn(view) ? 'Gifts to other teams are off in this game.'
    : !met.size ? 'Meet another team first.'
    : ![...met].some((team) => giftRecipient(view, team) !== null) ? 'No other team you’ve met uses Gold.'
    : subsidy ? 'No empire you can give Gold to is at War while you are at Peace with both sides.'
    : 'You can’t give Gold to teams at War with you or joining a War against you.';
  const selected = targets.find((t) => t.to === choice) ?? targets.find((t) => t.promised);
  const amount = left - targets.reduce((sum, t) => sum + (t === selected ? 0 : t.arrives), 0);
  return <div className="ms-gift">
    <p className="ms-keep">{subsidy ? 'Only an empire at War counts, while you are at Peace with both sides.' : 'Allies count.'} Teammates and deals don’t. Each team’s gifts back to yours count against what you give them.</p>
    {!targets.length ? <p className="ms-keep">{reason}</p> : <>
      <label>{left} Gold to go
        <select aria-label="Give Gold to" value={selected?.to ?? ''} onChange={(e) => choose(Number(e.target.value))}>
          <option value="" disabled>Choose an empire</option>
          {targets.map(({ to, promised }) => <option key={to} value={to}>{empireOfPlayer(view, to)}{promised ? ` · ${promised} Gold queued` : ''}</option>)}
        </select>
      </label>
      {selected && (amount <= 0 && !selected.promised
        ? <p className="ms-keep" role="status">You’ve already queued at least {left} Gold in gifts.</p>
        : <GiftControl key={selected.to} view={view} to={selected.to} orders={orders} defaultAmount={amount} />)}
    </>}
  </div>;
}
