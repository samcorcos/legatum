// World Ages in the sidebar: the Age cards sit on the table, face up. Each open Age is a card with its price and your
// own numbers; a price you can pay turns the card gilt and shows the one Pay button. Scored Ages fold to a quiet line.
// On a short window with a city alert there is no room for a face-up card: every open Age is one row, with its count if it has one, until you open it,
// and a card you can pay is its name beside its Pay button (#2462).
import { useEffect, useRef, useState } from 'react';
import { useGame } from '../store';
import { answerDecision } from '../notice';
import { Tip } from './Tip';
import { ERA_COUNT } from '../data';
import { eraName } from './eraResearch';
import { counted } from '../plural';
import { ageCards, ageEffects, agePaymentRefusal, cancelAgePayment, turnsLeft, type AgeCard } from '../ageCards';
import { recommendedCard } from '../pointsAvailable';
import type { Order, OrderError, PlayerView } from '../types';
import { AgeCardFace, AgeCardTab } from './ageCard/AgeCardFace';
import { useAgePay } from './ageCard/payDialog';
import { useCityAlarms } from './useCityAlarms';
import './eraObjectives.css';

/** The card the stack shows face up when none is picked: the card the chip, the end-turn check and the advisor name
 *  (`recommendedCard`), else the one in hand, else the newest open Age. */
export function leadCard(view: PlayerView, cards: readonly AgeCard[], plan?: readonly Order[] | null): AgeCard | null {
  const open = cards.filter((c) => c.status !== 'scored');
  return recommendedCard(view, open, plan) ?? open.find((c) => c.status === 'queued') ?? open.find((c) => c.status === 'met') ?? open.find((c) => c.status === 'paying') ?? open[open.length - 1] ?? null;
}

/** Up to this window height the cards fold beside a city alert; taller, one open card fits (a met capture card under a countdown needs about 820). */
const SHORT_WINDOW = '(max-height: 780px)';

function useShortWindow(): boolean {
  const [short, setShort] = useState(() => globalThis.matchMedia?.(SHORT_WINDOW).matches ?? false);
  useEffect(() => {
    const media = globalThis.matchMedia?.(SHORT_WINDOW);
    if (!media) return;
    const update = () => setShort(media.matches);
    update();
    media.addEventListener?.('change', update);
    return () => media.removeEventListener?.('change', update);
  }, []);
  return short;
}

export interface AgeCardStackProps {
  view: PlayerView;
  orders?: readonly Order[];
  errors?: readonly OrderError[];
  /** Open the Pay plate. Absent where nothing can be ordered. */
  onPay?: (era: number) => void;
  onCancel?: () => void;
  /** No room for a face-up card: one row each, and a card with nothing to press starts as a tab. */
  folded?: boolean;
}

/** The Age cards for one seat: one face up, the other open Ages as tabs under it, the scored ones as a line. Nothing at all once every card is scored, unless a Levy still runs. */
export function AgeCardStack({ view, orders = [], errors = [], onPay, onCancel, folded = false }: AgeCardStackProps) {
  const cards = ageCards(view, orders, errors);
  // A card opened while there was room doesn't stay open once the stack folds, and one opened from the fold closes with the turn.
  const [pick, setPick] = useState<{ era: number; folded: boolean; turn: number } | null>(null);
  const picked = pick?.folded === folded && (!folded || pick.turn === view.turn) ? pick.era : null;
  // Opening or folding a card replaces the button that was pressed, so the focus follows the card (#2462).
  const section = useRef<HTMLElement>(null), moved = useRef<number | null>(null);
  useEffect(() => {
    if (moved.current !== null) section.current?.querySelector<HTMLElement>(`[data-advisor="age-card"][data-era="${moved.current}"]`)?.focus();
    moved.current = null;
  }, [pick]);
  const turnUp = (era: number) => { moved.current = era; setPick({ era, folded, turn: view.turn }); };
  const fold = (era: number) => { moved.current = era; setPick(null); };
  const open = cards.filter((c) => c.status !== 'scored');
  const scored = cards.filter((c) => c.status === 'scored');
  const refusal = agePaymentRefusal(orders, errors);
  const leading = leadCard(view, cards);
  const acts = !!leading && (leading.status === 'ready' || leading.status === 'queued' || refusal?.era === leading.era);
  const unpicked = folded && !acts ? null : leading;
  const lead = open.find((c) => c.era === picked) ?? unpicked;
  const me = view.players.find((p) => p.id === view.me);
  const effects = me ? ageEffects(me, '', true).filter((e) => e.kind === 'levy') : [];
  // Nothing to pay and no Levy running: the scored cards are in the Score ledger (#2184).
  if (!open.length && !effects.length) return null;
  const newest = Math.max(0, ...cards.map((c) => c.era));
  return <section ref={section} className={`sidebar-objective age-cards${folded ? ' is-folded' : ''}`} data-testid="era-hud" aria-label="Age cards">
    <h3 className="sidebar-section-link age">Age cards</h3>
    {effects.map((e) => {
      const until = me!.levy!.until;
      return <Tip key={e.kind} as="div" hoverOnly className={`agc-effect is-${e.kind}`} content={e.title}>
        <b>{e.label}</b><span>{counted(turnsLeft(until, view.turn), 'turn')} left</span>
      </Tip>;
    })}
    {lead && <AgeCardFace card={lead} onPay={onPay} onCancel={onCancel} onFold={folded && lead !== unpicked ? fold : undefined} refusal={refusal?.era === lead.era ? refusal.message : null} />}
    {open.filter((c) => c !== lead).reverse().map((c) => <AgeCardTab key={c.era} card={c} count={folded} onOpen={turnUp} />)}
    {scored.length > 0 && <p className="agc-scored" data-testid="age-cards-scored">
      Scored: {scored.map((c) => c.age.replace(/ Age$/, '')).join(', ')} · {scored.reduce((n, c) => n + c.vp, 0)} VP
    </p>}
    {cards.length > 0 && newest < ERA_COUNT && <small className="agc-reveal">The next card is revealed when any empire enters the {eraName(newest)} era.</small>}
  </section>;
}

/** The stack for the seat in play, wired to the Pay plate and this turn's orders. */
export function SidebarAgeCards({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]);
  const errors = useGame((s) => s.errors[s.seat]);
  const openPay = useAgePay((s) => s.open);
  const short = useShortWindow(), alarms = useCityAlarms();
  const cancel = () => { answerDecision('The payment is withdrawn', (o) => cancelAgePayment(o)); };
  return <AgeCardStack view={view} orders={orders ?? []} errors={errors ?? []} onPay={openPay} onCancel={cancel} folded={short && alarms.length > 0} />;
}
