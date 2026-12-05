// The top bar's call when a victory point can be taken now: your VP count and "1 point ready". It shows only while an
// Age card's price can be paid and no payment is ordered this turn, so the bar stays quiet otherwise. It opens the
// card's Pay plate.
import { ageCards, pendingAgePayment, pointsReady, readyCard, vpWords } from '../../ageCards';
import type { Order, OrderError, PlayerView } from '../../types';
import { VpHex } from './AgeCardFace';
import { useAgePay } from './payDialog';
import './ageCard.css';

export function PointReadyChip({ view, orders, errors }: { view: PlayerView; orders: readonly Order[]; errors: readonly OrderError[] }) {
  const open = useAgePay((s) => s.open);
  if (view.finished || pendingAgePayment(orders, errors)) return null;
  const card = readyCard(ageCards(view, orders, errors));
  if (!card) return null;
  const mine = view.standings.find((s) => s.team === view.team);
  const count = mine ? `${mine.vp} of ${mine.target} VP` : '';
  return <button type="button" className="vp-ready-chip" data-testid="point-ready" aria-haspopup="dialog"
    title={`${card.age}: you can pay the ${card.name} for ${vpWords(card.vp)}`}
    aria-label={`${count ? `${count}. ` : ''}${pointsReady(card)}: pay the ${card.name}`} onClick={() => open(card.era)}>
    <VpHex vp={card.vp} size={18} />
    {count && <span className="vp-ready-count">{count}</span>}
    <em>{pointsReady(card)}</em>
  </button>;
}
