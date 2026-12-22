// The chip says the VP you can score this turn ("+3 VP available": the recommended Age card and a one-time
// faction act such as Scorched Earth) and opens the leading one (issue 2107). While nothing can be scored,
// it shows the newest open card's progress and scrolls to that card on click.
import { ageCards, pendingAgePayment, vpWords } from '../../ageCards';
import { availableWords, pointsAvailable, sourceList } from '../../pointsAvailable';
import type { Order, OrderError, PlayerView } from '../../types';
import { VpHex, progressWords } from './AgeCardFace';
import { openPoints } from './openPoints';
import './ageCard.css';

export function PointReadyChip({ view, orders, errors }: { view: PlayerView; orders: readonly Order[]; errors: readonly OrderError[] }) {
  if (view.finished) return null;
  const points = pointsAvailable(view, orders, errors);
  const lead = points.sources[0];
  if (!lead) {
    if (pendingAgePayment(orders, errors)) return null;
    const cards = ageCards(view, orders, errors);
    const next = cards.filter((c) => c.status === 'open' || c.status === 'paying' || c.status === 'met').sort((a, b) => b.era - a.era)[0];
    if (!next) return null;
    const count = progressWords(next);
    const label = count ? `${next.name} ${count}` : `${next.name} · ${vpWords(next.vp)}`;
    return <button type="button" className="vp-ready-chip quiet" data-testid="age-card-chip"
      title={`${next.age} card: ${label}`}
      aria-label={`${next.age} card: ${label}. Show the card`}
      onClick={() => document.querySelector(`[data-advisor="age-card"][data-era="${next.era}"]`)?.scrollIntoView({ block: 'center', behavior: 'smooth' })}>
      <VpHex vp={next.vp} size={18} />
      <span>{label}</span>
    </button>;
  }
  const mine = view.standings.find((s) => s.team === view.team);
  const count = mine ? `${mine.vp} of ${mine.target} VP` : '';
  const label = availableWords(points.vp);
  const onePerTurn = points.moreCards > 0 ? ' Pay one Age card per turn.' : '';
  const what = `You can ${sourceList(points)}.${onePerTurn}`;
  return <button type="button" className="vp-ready-chip" data-testid="point-ready" aria-haspopup="dialog"
    title={what}
    aria-label={`${count ? `${count}. ` : ''}${label}: ${sourceList(points)}.${onePerTurn}`}
    onClick={() => openPoints(lead)}>
    <VpHex vp={points.vp} size={18} />
    {count && <span className="vp-ready-count">{count}</span>}
    <em>{label}</em>
  </button>;
}
