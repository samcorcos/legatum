// The top bar's Age card. While a card's price can be paid it is the gilt call: your VP count and "1 point ready",
// opening the card's Pay plate. Otherwise it is a quiet line naming the newest open card and how far you are
// ("Tribute 300 of 450 Gold"), so the card is always in view on a short screen; a click scrolls the sidebar to it.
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
  return <button type="button" className="vp-ready-chip" data-testid="point-ready" aria-haspopup="dialog"
    title={`${card.age}: you can pay the ${card.name} for ${vpWords(card.vp)}`}
    aria-label={`${count ? `${count}. ` : ''}${pointsReady(card)}: pay the ${card.name}`} onClick={() => open(card.era)}>
    <VpHex vp={card.vp} size={18} />
    {count && <span className="vp-ready-count">{count}</span>}
    <em>{pointsReady(card)}</em>
  </button>;
}
