import { useState } from 'react';
import { empireOfPlayer } from '../empires';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, PlayerId, PlayerView } from '../types';
import { GiftControl } from '../ui/GiveGold';
import { giftLeft, missionGiftOptions, type MissionNode } from './model';

export function MissionGift({ view, node, orders }: { view: PlayerView; node: MissionNode; orders: Order[] }) {
  const observer = useGame(isReadOnlyObserver), errors = useGame((s) => s.errors[s.seat]);
  const [choice, choose] = useState<PlayerId | null>(null);
  const left = giftLeft(node);
  if (observer || left <= 0) return null;

  const { rule, targets, reason } = missionGiftOptions(view, node, orders, errors);
  const selected = targets.find((t) => t.to === choice) ?? targets.find((t) => t.queued);
  const amount = left - targets.reduce((sum, t) => sum + (t === selected ? 0 : t.arrives), 0);
  return <div className="ms-gift">
    <p className="ms-keep">{rule}</p>
    {!targets.length ? <p className="ms-keep">{reason}</p> : <>
      <label>{left} Gold to go
        <select aria-label="Give Gold to" value={selected?.to ?? ''} onChange={(e) => choose(Number(e.target.value))}>
          <option value="" disabled>Choose an empire</option>
          {targets.map(({ to, promised }) => <option key={to} value={to}>{empireOfPlayer(view, to)}{promised ? ` · ${promised} Gold queued` : ''}</option>)}
        </select>
      </label>
      {selected && (amount <= 0 && !selected.queued
        ? <p className="ms-keep" role="status">You’ve already queued at least {left} Gold in gifts.</p>
        : <GiftControl key={selected.to} view={view} to={selected.to} orders={orders} defaultAmount={amount} />)}
    </>}
  </div>;
}
