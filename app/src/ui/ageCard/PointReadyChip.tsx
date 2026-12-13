// The chip opens the leading ready card's Pay plate. While no card can be paid,
// it shows the newest open card's progress and scrolls to that card on click.
import { ageCards, pendingAgePayment, pointsReady, readyCard, vpWords } from '../../ageCards';
import type { Order, OrderError, PlayerView } from '../../types';
import { VpHex, progressWords } from './AgeCardFace';
import { useAgePay } from './payDialog';
import './ageCard.css';

export function PointReadyChip({ view, orders, errors }: { view: PlayerView; orders: readonly Order[]; errors: readonly OrderError[] }) {
  const open = useAgePay((s) => s.open);
  if (view.finished || pendingAgePayment(orders, errors)) return null;
  const cards = ageCards(view, orders, errors);
  const card = readyCard(cards);
  if (!card) {
    const next = cards.filter((c) => c.status === 'open' || c.status === 'paying' || c.status === 'met').sort((a, b) => b.era - a.era)[0];
    if (!next) return null;
    const count = progressWords(next);
    const label = count ? `${next.name} ${count}` : `${next.name} · ${vpWords(next.vp)}`;
    return <button type="button" className="vp-ready-chip quiet" data-testid="age-card-chip"
      aria-label={`${next.age} card: ${label}. Show the card`}
      onClick={() => document.querySelector(`[data-advisor="age-card"][data-era="${next.era}"]`)?.scrollIntoView({ block: 'center', behavior: 'smooth' })}>
      <VpHex vp={next.vp} size={18} />
      <span>{label}</span>
    </button>;
  }
  const mine = view.standings.find((s) => s.team === view.team);
  const count = mine ? `${mine.vp} of ${mine.target} VP` : '';
  const readyCount = cards.filter((c) => c.status === 'ready').length;
  const readyLabel = pointsReady(card, readyCount);
  const payout = vpWords(card.vp);
  const onePerTurn = readyCount > 1 ? 'Pay one Age card per turn. ' : '';
  const accessibleLabel = readyCount > 1
    ? `${readyLabel}. ${onePerTurn}Pay the ${card.name} for ${payout}`
    : `${readyLabel}: pay the ${card.name}`;
  return <button type="button" className="vp-ready-chip" data-testid="point-ready" aria-haspopup="dialog"
    title={`${onePerTurn}${card.age}: you can pay the ${card.name} for ${payout}`}
    aria-label={`${count ? `${count}. ` : ''}${accessibleLabel}`}
    onClick={() => open(card.era)}>
    <VpHex vp={card.vp} size={18} />
    {count && <span className="vp-ready-count">{count}</span>}
    <em>{readyLabel}</em>
  </button>;
}
