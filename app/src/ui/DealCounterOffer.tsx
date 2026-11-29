import { useEffect, useState } from 'react';
import { dealsOn, freeGold } from '../deals';
import { useGame } from '../store';
import type { Order, PlayerView, TeamId, TreatyKind } from '../types';

/** A read-only question. Filling terms never sends an offer. */
export function DealCounterOffer({ view, team, kind, orders, onQuote }: {
  view: PlayerView; team: TeamId; kind: TreatyKind; orders: Order[]; onQuote(gold: number): void;
}) {
  const client = useGame((s) => s.client);
  const [message, setMessage] = useState<string | null>(null);
  useEffect(() => setMessage(null), [view.turn, view.me, team, kind]);
  const rivals = view.players.filter((p) => p.team === team && p.alive);
  if (!dealsOn(view) || !client?.dealCounterOffer || !rivals.length || rivals.some((p) => p.is_human)) return null;
  const ask = () => {
    try {
      const gold = client.dealCounterOffer!(view.me, team, kind);
      if (gold === null) {
        setMessage('They refuse these terms at any allowed Gold price.');
        return;
      }
      onQuote(gold);
      const have = Math.max(0, freeGold(view, orders));
      setMessage(gold > have ? `They need ${gold} Gold. You have ${have} available.`
        : gold > 0 ? `They need ${gold} Gold.`
          : gold < 0 ? `They will pay up to ${-gold} Gold.` : 'No Gold is needed.');
    } catch (error) {
      setMessage(error instanceof Error ? error.message : 'A price is unavailable right now.');
    }
  };
  return <div className="deal-counter-offer">
    <button className="btn quiet" onClick={ask}>What would it take?{kind !== 'Peace' ? ` (${kind === 'Alliance' ? 'Alliance' : 'Open Borders'})` : ''}</button>
    {message && <p role="status">{message} Their answer may change before the offer arrives.</p>}
  </div>;
}
