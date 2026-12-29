import { useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { canGiftTo, dealsOn, giftRecipient, queuedGift } from '../deals';
import { empireOfPlayer } from '../empires';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerId, PlayerView } from '../types';
import { GiftControl } from '../ui/GiveGold';
import { giftLeft, type MissionNode } from './model';

export function MissionGift({ view, node, orders }: { view: PlayerView; node: MissionNode; orders: Order[] }) {
  const observer = useGame(isReadOnlyObserver);
  const [choice, choose] = useState<PlayerId | null>(null);
  const left = giftLeft(node);
  if (observer || left <= 0) return null;

  const met = new Set(view.players.filter((p) => p.alive && p.team !== view.team &&
    (view.diplomacy.met === undefined || view.diplomacy.met.includes(p.team))).map((p) => p.team));
  const targets = [...met].flatMap((team) => {
    const to = giftRecipient(view, team);
    if (to === null || !canGiftTo(view, team) || orders.some((o) => o.type === 'DeclareWar' && o.against === team)) return [];
    return [{ to, ...queuedGift(view, to, orders) }];
  });
  const reason = isNoGoldPlayer(view) ? 'Your empire doesn’t use Gold.'
    : !dealsOn(view) ? 'Gifts to other teams are off in this game.'
    : !met.size ? 'Meet another team first.'
    : ![...met].some((team) => giftRecipient(view, team) !== null) ? 'No other team you’ve met uses Gold.'
    : 'You can’t give Gold to a team you’re at War with or declaring War on.';
  const selected = targets.find((t) => t.to === choice) ?? targets.find((t) => t.promised);
  const amount = left - targets.reduce((sum, t) => sum + (t === selected ? 0 : t.arrives), 0);
  return <div className="ms-gift">
    <p className="ms-keep">Allies count. Teammates and deals don’t. Each team’s gifts back to yours count against what you give them.</p>
    {!targets.length ? <p className="ms-keep">{reason}</p> : <>
      <label>{left} Gold to go
        <select aria-label="Give Gold to" value={selected?.to ?? ''} onChange={(e) => choose(Number(e.target.value))}>
          <option value="" disabled>Choose an empire</option>
          {targets.map(({ to, promised }) => <option key={to} value={to}>{empireOfPlayer(view, to)}{promised ? ` · ${promised} Gold queued` : ''}</option>)}
        </select>
      </label>
      {selected && <GiftControl key={selected.to} view={view} to={selected.to} orders={orders} defaultAmount={Math.max(0, amount)} />}
    </>}
  </div>;
}
