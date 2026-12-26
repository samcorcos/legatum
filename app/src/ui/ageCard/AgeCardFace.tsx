// An Age card as a physical card: the Age, the card's name and worth, its price in plain words with your own numbers,
// and one gilt Pay button when the price can be paid. Render only: the card says what the core says (`ageCards.ts`).
import { Icon } from '../bits';
import { nextPriceLine, payLabel, vpWords, type AgeCard } from '../../ageCards';
import { thousands } from '../../score';
import './ageCard.css';

const STATE_WORD: Record<AgeCard['status'], string> = {
  ready: 'Ready to pay', met: 'Scores at turn end', paying: 'Being paid', queued: 'Ordered', open: 'Open', scored: 'Scored',
};

/** The hexagonal "+1" seal a payment wears: the VP it gives. */
export function VpHex({ vp, size = 20 }: { vp: number; size?: number }) {
  return <span className="agc-hex" style={{ ['--hex' as string]: `${size}px` }} aria-hidden="true">+{vp}</span>;
}

/** A thin bar for a count toward a price: Gold or Science against the price, captures made. */
function PriceMeter({ card, label }: { card: AgeCard; label: string }) {
  const shown = Math.min(card.current, card.target);
  return <span className="agc-meter" role="progressbar" aria-label={label} aria-valuemin={0} aria-valuemax={card.target} aria-valuenow={shown}>
    <i style={{ width: `${card.target > 0 ? Math.min(100, (shown / card.target) * 100) : 0}%` }} />
  </span>;
}

/** The count a card shows while it cannot be paid yet: "300 of 450 Gold", "0 of 1 capture". */
export function progressWords(card: AgeCard): string | null {
  const price = card.price;
  if (!price) return null;
  const shown = Math.min(card.current, card.target);
  switch (price.price) {
    case 'Gold': return card.blocker ? null : `${thousands(shown)} of ${thousands(card.target)} Gold`;
    case 'Food': return card.status === 'paying' ? `${thousands(shown)} of ${thousands(card.target)} Food` : null;
    case 'Science': return `${thousands(shown)} of ${thousands(card.target)} Science`;
    case 'Captures': return `${shown} of ${card.target} ${card.target === 1 ? 'capture' : 'captures'}`;
    default: return null;
  }
}

export interface AgeCardFaceProps {
  card: AgeCard;
  /** Open the Pay plate for this card. Absent where nothing can be ordered (an observer, a finished game). */
  onPay?: (era: number) => void;
  /** Withdraw the payment ordered this turn. */
  onCancel?: () => void;
  /** Fold the card back to its row: its top line becomes the button. Absent where the card can't fold. */
  onFold?: (era: number) => void;
  /** The engine's refusal of the payment ordered this turn. */
  refusal?: string | null;
}

/** The card, face up. */
export function AgeCardFace({ card, onPay, onCancel, onFold, refusal }: AgeCardFaceProps) {
  const next = nextPriceLine(card);
  const progress = progressWords(card);
  // Gold short of the price, a Treatise or Food Tribute being paid and a capture card count up; the other prices are paid whole.
  const kind = card.price?.price;
  const counts = progress !== null && ((kind === 'Gold' && card.status === 'open') || ((kind === 'Science' || kind === 'Food') && card.status === 'paying') || (kind === 'Captures' && card.status !== 'scored'));
  const blocker = card.blocker;
  const top = <>
    <span>{card.age} · {vpWords(card.vp)}</span>
    <span className="agc-state">{STATE_WORD[card.status]}{onFold && <> <span className="agc-mark" aria-hidden="true">▴</span></>}</span>
  </>;
  return <article tabIndex={-1} className={`agc is-${card.status}`} data-testid="age-card" data-advisor="age-card" data-era={card.era} data-status={card.status} aria-label={`${card.age}: ${card.name}, ${vpWords(card.vp)}`}>
    {onFold
      ? <button type="button" className="agc-age agc-fold" data-testid="age-card-fold" onClick={() => onFold(card.era)}
          aria-label={`${card.age} · ${vpWords(card.vp)}, ${STATE_WORD[card.status].toLowerCase()}. Fold the card`}>{top}</button>
      : <header className="agc-age">{top}</header>}
    <h4 className="agc-name">{card.name}</h4>
    <p className="agc-rule">{card.rule}</p>
    {counts && <div className="agc-count"><PriceMeter card={card} label={progress!} /><small>{progress}</small></div>}
    {card.facts.map((f) => <small key={f} className="agc-fact">{f}</small>)}
    {card.status === 'ready' && onPay && <button type="button" className="agc-pay" data-testid="age-card-pay" data-advisor="age-card-pay" onClick={() => onPay(card.era)}>
      <VpHex vp={card.vp} /><span>{payLabel(card)}</span>
    </button>}
    {card.status === 'queued' && <p className="agc-queued" data-testid="age-card-queued">
      <span><Icon name="ui-check" size={12} className="ui-mark" /> <b>{card.price?.price === 'Food' ? 'Payment starts when the turn ends' : 'Paid when the turn ends'}</b></span>
      {onCancel && <button type="button" className="link" onClick={onCancel}>Cancel</button>}
    </p>}
    {card.status === 'met' && <p className="agc-queued"><span><Icon name="ui-check" size={12} className="ui-mark" /> <b>+{vpWords(card.vp)} when the turn ends</b></span></p>}
    {blocker && <p className="agc-blocker" data-testid="age-card-blocker">{blocker}.</p>}
    {refusal && <p className="agc-refusal" role="alert">{refusal}</p>}
    {next && <p className="agc-next" data-testid="age-card-next">{next}</p>}
  </article>;
}

/** A card face down in the stack: one line that turns it up. With `count`, an open card that counts up says how far it is instead of "Open". */
export function AgeCardTab({ card, onOpen, count = false }: { card: AgeCard; onOpen: (era: number) => void; count?: boolean }) {
  const progress = count && (card.status === 'open' || card.status === 'paying') ? progressWords(card) : null;
  return <button type="button" className={`agc-tab is-${card.status}`} data-testid="age-card-tab" data-advisor="age-card" data-era={card.era} data-status={card.status} onClick={() => onOpen(card.era)}
    aria-label={`${card.age}: ${card.name}, ${vpWords(card.vp)}, ${STATE_WORD[card.status].toLowerCase()}${progress ? `, ${progress}` : ''}. Show the card`}>
    <span className="agc-tab-age">{card.age} · {vpWords(card.vp)}</span>
    <span className="agc-tab-name">{card.name}</span>
    <span className={`agc-state${progress ? ' agc-tab-count' : ''}`}>{progress ?? STATE_WORD[card.status]} <span className="agc-mark" aria-hidden="true">▾</span></span>
  </button>;
}
