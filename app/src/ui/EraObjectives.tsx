// World Ages in the sidebar: the Age cards sit on the table, face up. Each open Age is a card with its price and your
// own numbers; a price you can pay turns the card gilt and shows the one Pay button. Scored Ages fold to a quiet line.
import { useState } from 'react';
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
import './eraObjectives.css';

/** The card the stack shows face up when none is picked: the card the chip, the end-turn check and the advisor name
 *  (`recommendedCard`), else the one in hand, else the newest open Age. */
export function leadCard(view: PlayerView, cards: readonly AgeCard[], plan?: readonly Order[] | null): AgeCard | null {
  const open = cards.filter((c) => c.status !== 'scored');
  return recommendedCard(view, open, plan) ?? open.find((c) => c.status === 'queued') ?? open.find((c) => c.status === 'met') ?? open.find((c) => c.status === 'paying') ?? open[open.length - 1] ?? null;
}

export interface AgeCardStackProps {
  view: PlayerView;
  orders?: readonly Order[];
  errors?: readonly OrderError[];
  /** Open the Pay plate. Absent where nothing can be ordered. */
  onPay?: (era: number) => void;
  onCancel?: () => void;
}

/** The Age cards for one seat: one face up, the other open Ages as tabs under it, the scored ones as a line. */
export function AgeCardStack({ view, orders = [], errors = [], onPay, onCancel }: AgeCardStackProps) {
  const cards = ageCards(view, orders, errors);
  const [picked, setPicked] = useState<number | null>(null);
  const open = cards.filter((c) => c.status !== 'scored');
  const scored = cards.filter((c) => c.status === 'scored');
  const lead = open.find((c) => c.era === picked) ?? leadCard(view, cards);
  const refusal = agePaymentRefusal(orders, errors);
  const me = view.players.find((p) => p.id === view.me);
  const effects = me ? ageEffects(me, '', true).filter((e) => e.kind === 'levy') : [];
  if (!cards.length && !effects.length) return null;
  const newest = Math.max(0, ...cards.map((c) => c.era));
  return <section className="sidebar-objective age-cards" data-testid="era-hud" aria-label="Age cards">
    <h3 className="sidebar-section-link age">Age cards</h3>
    {effects.map((e) => {
      const until = me!.levy!.until;
      return <Tip key={e.kind} as="div" hoverOnly className={`agc-effect is-${e.kind}`} content={e.title}>
        <b>{e.label}</b><span>{counted(turnsLeft(until, view.turn), 'turn')} left</span>
      </Tip>;
    })}
    {lead && <AgeCardFace card={lead} onPay={onPay} onCancel={onCancel} refusal={refusal?.era === lead.era ? refusal.message : null} />}
    {open.filter((c) => c !== lead).reverse().map((c) => <AgeCardTab key={c.era} card={c} onOpen={setPicked} />)}
    {cards.length > 0 && !open.length && <p className="agc-none">Every Age card so far is scored.</p>}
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
  const cancel = () => { answerDecision('The payment is withdrawn', (o) => cancelAgePayment(o)); };
  return <AgeCardStack view={view} orders={orders ?? []} errors={errors ?? []} onPay={openPay} onCancel={cancel} />;
}
