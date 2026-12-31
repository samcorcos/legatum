// Limited wars: the settlement being drafted on the peace table: who keeps each city, and what is paid for the ones handed back.
import { useCallback, useMemo, useState } from 'react';
import { queueDiplomacy, withoutOrdersTo } from './diplomacy';
import { actButton, actTitle, backlash, fallenLines, ourAct, ours, settlementSpeaker, weDemand, type Backlash } from './limitedWars';
import { empireTitle } from './empires';
import { withThe } from './resources';
import { concessionOf, fitPayment, lockedPart, locksOf, payLimits, payPair, paymentOf, sameConcession, type PayLimits, type PayPair, type Payment, type PaySide } from './settlementPayment';
import { useGame } from './store';
import type { CityId, ClaimView, Concession, DiplomaticAction, Order, PeaceProposal, PlayerView, WarFront } from './types';

export type SettlementAnswer = 'yes' | 'no' | 'human' | 'unknown';
export type AskTerms = (cities: readonly CityId[], concession?: Concession | null) => SettlementAnswer;
/** What "What else can I get in payment?" came back with; any change to the terms clears it. */
export interface Filled { added: string[]; /** More would have crossed the coalition line. */ line: boolean }

export interface SettlementDraft {
  front: WarFront;
  held: ClaimView[]; lost: ClaimView[]; others: ClaimView[];
  cities: CityId[];
  /** Whether you ask for a payment or make one; null when no city could be paid for. */
  side: PaySide | null;
  pair: PayPair | null;
  payment: Payment; limits: PayLimits; concession: Concession | null;
  /** Put other terms on the table. */
  set(cities: readonly CityId[], payment?: Payment): void;
  pay(payment: Payment): void;
  /** Back to their offer, or to no terms at all. */
  reset(): void;
  /** The game can fill in the open parts of the payment. */
  canFill: boolean;
  fill(): void;
  filled: Filled | null;
  answer: SettlementAnswer;
  /** What they would say to other terms. */
  ask: AskTerms;
  /** They would sign these cities without a payment, but not what is locked. */
  lockedTooMuch: boolean;
  backlash: Backlash[];
  action: DiplomaticAction | undefined;
  blocked: string | null;
  /** The table shows their open offer exactly: there is nothing new to send. */
  unchanged: boolean;
  /** They have no free city: these terms need no signature. */
  impose: boolean;
  /** What these terms are called, and the button that sends them. */
  title: string; button: string;
  /** The empires they put out of the game, a line each. */
  fallen: string[];
  propose(): boolean;
}

const same = (a: readonly CityId[], b: readonly CityId[]) => a.length === b.length && a.every((id) => b.includes(id));

/** The settlement on the table with `team`: it opens on the queued terms or their offer, else with every city you hold given back;
 *  `first` is a city kept or asked for besides. Their untouched offer is held whole: they can ask for a free city of yours, which you can never offer. */
export function useSettlementDraft(view: PlayerView, front: WarFront, offer?: PeaceProposal, first?: CityId): SettlementDraft {
  const client = useGame((s) => s.client);
  const orders = useGame((s) => s.orders[s.seat]);
  const queued = orders?.find((o): o is Extract<Order, { type: 'ProposeSettlement' }> => o.type === 'ProposeSettlement' && o.to === front.enemy);
  const impose = !!front.impose;
  // An imposed Peace keeps only cities your team occupies.
  const all = (front.cities ?? []).filter((c) => !impose || c.holder !== c.legal);
  const theirs = offer?.settlement?.cities, theirPay = offer?.settlement?.concession ?? null;
  const held = all.filter((c) => c.holder !== c.legal && ours(view, c.holder));
  const lost = all.filter((c) => c.holder !== c.legal && !ours(view, c.holder));
  const others = all.filter((c) => c.holder === c.legal);
  /** What a draft can hold: their exact terms, or cities the front lists. */
  const valid = (next: readonly CityId[]) => (theirs && same(next, theirs) ? [...theirs] : next.filter((id) => all.some((c) => c.city === id)));
  // Asking for every city back and offering nothing is always refused: a side that holds none of theirs starts from what they hold.
  const [cities, setCities] = useState<CityId[]>(() => withCity(first, queued?.cities
    ?? (theirs && !impose ? valid(theirs) : held.length || impose ? [] : lost.filter((c) => c.kept).map((c) => c.city))));
  const [wanted, setWanted] = useState<Payment>(() => (queued ? paymentOf(queued.concession, true) : impose ? paymentOf(null) : paymentOf(theirPay)));
  const [filled, setFilled] = useState<Filled | null>(null);
  const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === front.enemy);
  const lead = settlementSpeaker(view, front.enemy);
  const key = [...cities].sort((a, b) => a - b).join(',');

  const side: PaySide | null = !front.payments?.length && !theirPay ? null
    : theirPay && !impose ? (ours(view, theirPay.payer) ? 'pay' : 'get') : held.length ? 'get' : lost.length ? 'pay' : null;
  const wantedPay = concessionOf(wanted, theirPay);
  // A plain Peace offer moves no city.
  const unchanged = !impose && !!offer && same(cities, theirs ?? []) && sameConcession(wantedPay, theirPay);
  const own = payPair(view, front, side, cities);
  const pair: PayPair | null = unchanged && theirPay ? theirPay : own;
  const rest = useMemo(() => withoutOrdersTo(view, orders ?? [], front.enemy), [view, orders, front.enemy]);
  const limits = useMemo(() => payLimits(view, front, pair, cities, rest), [view, front, pair?.payer, pair?.recipient, key, rest]);
  // The wish is kept: a limit that a city switch lowers and raises again brings the amount back.
  const payment = unchanged ? wanted : fitPayment(wanted, limits), concession = unchanged ? theirPay : concessionOf(payment, pair);

  const ask = useCallback<AskTerms>((asked, paid = null) => {
    if (!lead) return 'human';
    const says = client?.settlementAnswer?.(view.me, lead.id, asked, paid);
    return says == null ? 'unknown' : says ? 'yes' : 'no';
  }, [client, view, lead?.id]);
  const blocked = view.finished ? 'The game is over' : impose ? null : action?.blocked_reason ?? (action ? null : 'Peace can’t be offered now');
  const paid = JSON.stringify(concession);
  const answer = useMemo(() => (unchanged ? 'unknown' : ask(cities, concession)), [ask, key, paid, unchanged]);
  const locked = concessionOf(lockedPart(payment), pair);
  const lockedTooMuch = useMemo(() => !impose && side === 'get' && answer === 'no' && !!locked && ask(cities, locked) === 'no' && ask(cities, null) === 'yes', [answer, impose, side, JSON.stringify(locked), key, ask]);
  const canFill = side === 'get' && !!pair && limits.returned > 0 && !!client?.settlementFill && (impose || !view.players.find((p) => p.id === pair.payer)?.is_human);

  const terms = { to: front.enemy, cities, impose, concession };
  const act = ourAct(view, terms), them = withThe(empireTitle(view, front.enemy));
  // A counter-offer that asks for nothing is still named as one.
  const countering = !!offer && !impose && act !== 'surrender';
  const title = countering ? `Your counter-offer to ${them}` : act === 'offer' ? `Peace with ${them}` : actTitle(view, front.enemy, act, weDemand(view, terms));
  return {
    title, button: countering ? 'Send counter-offer' : actButton(view, front.enemy, act), fallen: fallenLines(view, front.enemy, { cities, claims: front.cities ?? [], proposer: view.me }).map((l) => l.text),
    front, held, lost, others, cities, side, pair, payment, limits, concession, canFill, filled, answer, ask, lockedTooMuch, action, blocked, unchanged, impose,
    set: (next, pay = wanted) => { setCities(valid(next)); setWanted(pay); setFilled(null); },
    reset: () => { setCities([...(theirs ?? [])]); setWanted(paymentOf(theirPay)); setFilled(null); },
    pay: (next) => { setWanted(next); setFilled(null); },
    fill: () => {
      const got = pair && client?.settlementFill?.(view.me, { cities, payer: pair.payer, recipient: pair.recipient, impose, locks: locksOf(payment) });
      if (got?.kind !== 'filled') return;
      const now = paymentOf(got.concession), gold = payment.goldLock ? payment.gold : now.gold;
      const goods = payment.resourceLock ? payment : now;
      const next: Payment = { ...payment, gold, resource: goods.resource, amount: goods.amount, atOnce: goods.resource ? goods.atOnce : payment.atOnce,
        goldAdded: !payment.goldLock && gold > 0, resourceAdded: !payment.resourceLock && !!goods.resource };
      setWanted(next);
      setFilled({ line: !!got.below_line, added: [...(next.goldAdded ? [`${gold} Gold`] : []), ...(next.resourceAdded ? [`${next.amount} ${next.resource} ${next.atOnce ? 'at once' : 'a turn'}`] : [])] });
    },
    backlash: backlash(view, front, cities, impose ? 'at_signing' : 'at_answer', concession),
    propose: () => {
      if (blocked || unchanged) return false;
      const order: Order = { type: 'ProposeSettlement', to: front.enemy, cities: [...cities].sort((a, b) => a - b), ...(impose && { impose }), ...(concession && { concession }) };
      useGame.getState().editOrders((now) => queueDiplomacy(now, order, view));
      return true;
    },
  };
}

const withCity = (city: CityId | undefined, cities: readonly CityId[]) => (city === undefined || cities.includes(city) ? [...cities] : [...cities, city]);
