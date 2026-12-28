// The Pay plate's logic, shared by the desktop plate (`AgePayDialog.tsx`) and the phone's (`mobile/moments/PayPlate.tsx`):
// which Age card's plate is open (its own small store: the sidebar card, the score ledger, the top bar, the phone's Race
// page and New Age plate open it, and none of them owns it), what leaves your empire line by line, your VP after, why
// it cannot be paid yet, and the order that pays it.
import { create } from 'zustand';
import { UNSUPPLIED_PERCENT, payAgeCard, paymentWords, priceWords, tributeFoodPerTurn, vpWords, type AgeCard } from '../../ageCards';
import { answerDecision } from '../../notice';
import { counted } from '../../plural';
import { thousands } from '../../score';
import type { PlayerView, UnitId } from '../../types';

interface AgePayState {
  /** The Age whose card is being weighed, or null when the plate is closed. */
  era: number | null;
  open(era: number): void;
  close(): void;
}

export const useAgePay = create<AgePayState>((set) => ({
  era: null,
  open: (era) => set({ era }),
  close: () => set({ era: null }),
}));

export type PayRow = { label: string; value: string; tone?: 'neg' | 'pos' };

/** What leaves your empire, line by line, with your own numbers. */
export function payRows(view: PlayerView, card: AgeCard): PayRow[] {
  const price = card.price;
  if (!price) return [];
  switch (price.price) {
    case 'Gold': {
      const income = view.economy.gold_per_turn.total;
      return [
        { label: 'Gold now', value: thousands(card.current) },
        { label: 'Gold after', value: thousands(card.current - price.amount), tone: 'neg' },
        { label: 'Your income', value: `${income >= 0 ? '+' : '−'}${thousands(Math.abs(income))} a turn` },
        ...(income > 0 ? [{ label: 'Turns to earn it back', value: thousands(Math.ceil(price.amount / income)) }] : []),
      ];
    }
    case 'Food': {
      const perTurn = tributeFoodPerTurn(view);
      return [
        { label: 'Your surplus Food', value: `+${thousands(perTurn)} a turn` },
        ...(perTurn > 0 ? [{ label: 'Cities stop growing', value: `about ${counted(Math.ceil(price.amount / perTurn), 'turn')}`, tone: 'neg' as const }] : []),
      ];
    }
    case 'Science': {
      const perTurn = view.economy.science_per_turn.total;
      const now = Math.min(card.current, price.amount);
      const left = price.amount - now;
      return [
        { label: 'Science stored, paid at once', value: thousands(now) },
        { label: 'Still to pay', value: thousands(left), tone: left > 0 ? 'neg' : undefined },
        { label: 'Your Science', value: `+${thousands(perTurn)} a turn` },
        ...(left > 0 && perTurn > 0 ? [{ label: 'Research waits', value: `about ${counted(Math.ceil(left / perTurn), 'turn')}`, tone: 'neg' as const }] : []),
      ];
    }
    case 'Veterans': return [];
    case 'Supply': return [
      { label: price.resources.length === 1 ? 'Resource given up' : 'Resources given up', value: price.resources.join(', ') },
      { label: price.resources.length === 1 ? 'Your units that use it' : 'Your units that use them', value: `${card.unitsHit}` },
      { label: 'Their strength', value: `−${UNSUPPLIED_PERCENT}%`, tone: 'neg' },
      // Core lifts the Levy as turn `paid + turns` ends, so supply is back the turn after (`levy_text`'s "until turn N").
      { label: 'Supply returns', value: `turn ${view.turn + price.turns + 1}` },
    ];
    case 'People': return card.cities.map((c) => ({ label: c.name, value: `${c.population} → ${c.population - c.lost} people`, tone: 'neg' as const }));
    case 'Captures': return [];
  }
}

/** Your team's VP now and after the card, against the target. */
export function vpAfter(view: PlayerView, card: AgeCard): { now: number; after: number; target: number } {
  const mine = view.standings.find((s) => s.team === view.team);
  const now = mine?.vp ?? 0;
  return { now, after: now + card.vp, target: mine?.target ?? 0 };
}

/** A Triumph's first picks: exactly the price's count, the most promoted first. */
export const firstVeterans = (card: AgeCard): UnitId[] => card.veterans.slice(0, card.need).map((v) => v.id);

/** Tap a veteran: pick it while there is room (a one-unit price swaps), or unpick it. */
export function toggleVeteran(card: AgeCard, picked: readonly UnitId[], id: UnitId): UnitId[] {
  if (picked.includes(id)) return picked.filter((x) => x !== id);
  if (picked.length < card.need) return [...picked, id];
  return card.need === 1 ? [id] : [...picked];
}

/** Why Pay is not offered yet (no period), or null when it can be paid with these picks. */
export function payBlocker(card: AgeCard, picked: readonly UnitId[]): string | null {
  if (card.status !== 'ready') return card.blocker ?? 'This card cannot be paid now';
  if (card.price?.price === 'Veterans' && picked.length !== card.need) return `Choose ${counted(card.need, 'unit')} to retire`;
  return null;
}

/** "320 Gold for 1 VP": the trade, as the Pay button says it. */
export const payWorth = (card: AgeCard): string => `${card.price ? priceWords(card.price) : 'the price'} for ${vpWords(card.vp)}`;

/** When the VP arrives. */
export const payWhen = (card: AgeCard): string => (card.price?.price === 'Science' ? 'Once the Science is paid' : 'When the turn ends');

/** Queue the payment as this turn's order (core `Action::PayAgeCard`); `units` are the veterans a Triumph retires. */
export function confirmAgePay(card: AgeCard, units: readonly UnitId[]): void {
  useAgePay.getState().close();
  answerDecision(`${paymentWords(card)}: it happens when the turn ends`, (o) => payAgeCard(o, card.era, card.price?.price === 'Veterans' ? [...units] : []), undefined, 'commit');
}
