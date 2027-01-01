// Limited wars: the settlement being drafted on the peace table: who keeps each city, and what is paid for the ones handed back.
import { useCallback, useMemo, useState } from 'react';
import { queueDiplomacy, withoutOrdersTo } from './diplomacy';
import { actButton, actTitle, backlash, fallenLines, ourAct, ours, settlementSpeaker, weDemand, type Backlash } from './limitedWars';
import { empireTitle } from './empires';
import { withThe } from './resources';
import { concessionOf, fitPayment, lockedPart, locksOf, NO_PAYMENT, payLimits, paymentOf, payPairs, sameConcession, samePair, type PayLimits, type PayPair, type Payment, type PaySide } from './settlementPayment';
import { acceptedOrders } from './orders';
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
  /** Cities you hold that an imposed Peace still needs an answer for: keep or give back. Nothing is sent before that. */
  undecided: CityId[];
  /** Whether you ask for a payment or make one; null when no city could be paid for. */
  side: PaySide | null;
  pair: PayPair | null;
  /** Who else could pay or be paid on these terms; choosing one starts a new payment. */
  pairs: PayPair[]; choosePair(pair: PayPair): void;
  payment: Payment; limits: PayLimits; concession: Concession | null;
  /** Put other terms on the table. They settle every city, or only `one` when a single switch was pressed. */
  set(cities: readonly CityId[], payment?: Payment, one?: CityId): void;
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

/** The settlement on the table with `team`: it opens on the queued terms or their offer, else with every city you hold given back.
 *  An imposed Peace takes effect when the turn ends, without the other side's agreement, so it assumes nothing: you choose for each city. `first` is a city kept or asked for besides. Their untouched offer is held whole: they can ask for a free city of yours, which you can never offer. */
export function useSettlementDraft(view: PlayerView, front: WarFront, offer?: PeaceProposal, first?: CityId): SettlementDraft {
  const client = useGame((s) => s.client);
  const orders = useGame((s) => s.orders[s.seat]), errors = useGame((s) => s.errors[s.seat]);
  const queued = orders?.find((o): o is Extract<Order, { type: 'ProposeSettlement' }> => o.type === 'ProposeSettlement' && o.to === front.enemy);
  const impose = !!front.impose;
  // An imposed Peace keeps only cities your team occupies.
  const all = (front.cities ?? []).filter((c) => !impose || c.holder !== c.legal);
  const theirs = offer?.settlement?.cities, theirPay = offer?.settlement?.concession ?? null;
  const held = all.filter((c) => c.holder !== c.legal && ours(view, c.holder));
  const lost = all.filter((c) => c.holder !== c.legal && !ours(view, c.holder));
  const others = all.filter((c) => c.holder === c.legal);
  // Asking for every city back and offering nothing is always refused: a side that holds none of theirs starts from what they hold.
  const [chosen, setCities] = useState<CityId[]>(() => withCity(first, queued?.cities
    ?? (theirs && !impose ? theirs : held.length || impose ? [] : lost.map((c) => c.city))));
  const [decided, setDecided] = useState<CityId[]>(() => (queued ? held.map((c) => c.city) : first === undefined ? [] : [first]));
  const undecided = impose ? held.map((c) => c.city).filter((id) => !decided.includes(id)) : [];
  // The payment as last set, and between whom.
  const [asked, setAsked] = useState<{ payment: Payment; pair: PayPair | null }>(() => (queued ? { payment: paymentOf(queued.concession, true), pair: queued.concession ?? null }
    : { payment: paymentOf(impose ? null : theirPay), pair: impose ? null : theirPay }));
  const [filled, setFilled] = useState<Filled | null>(null);
  const action = view.diplomacy.actions.find((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Peace' && a.order.to === front.enemy);
  const lead = settlementSpeaker(view, front.enemy);
  const side: PaySide | null = !front.payments?.length && !theirPay ? null
    : theirPay && !impose ? (ours(view, theirPay.payer) ? 'pay' : 'get') : held.length ? 'get' : lost.length ? 'pay' : null;
  // Terms of yours hold only cities the front lists; only their untouched offer can name another.
  const listed = chosen.filter((id) => all.some((c) => c.city === id));
  // A payment stays between the two it was set for. Once no city goes back between them, it is not asked of anyone else.
  const pairs = payPairs(view, front, side, listed), own = pairs.find((p) => samePair(p, asked.pair)) ?? pairs[0] ?? null;
  const wanted = !asked.pair || samePair(asked.pair, own) ? asked.payment : NO_PAYMENT;
  // A plain Peace offer moves no city.
  const unchanged = !impose && !!offer && same(chosen, theirs ?? []) && sameConcession(concessionOf(asked.payment, asked.pair ?? own), theirPay);
  const cities = unchanged ? chosen : listed, key = [...cities].sort((a, b) => a - b).join(',');
  const pair: PayPair | null = unchanged && theirPay ? theirPay : own;
  const rest = useMemo(() => withoutOrdersTo(view, acceptedOrders(orders ?? [], errors), front.enemy), [view, orders, errors, front.enemy]);
  const limits = useMemo(() => payLimits(view, front, pair, cities, rest), [view, front, pair?.payer, pair?.recipient, key, rest]);
  // The wish is kept: a limit that a city switch lowers and raises again brings the amount back.
  const payment = unchanged ? asked.payment : fitPayment(wanted, limits), concession = unchanged ? theirPay : concessionOf(payment, pair);

  const ask = useCallback<AskTerms>((asked, paid = null) => {
    // The empire that pays answers for itself (AI `answers`), else the one that speaks for its team.
    const who = paid && !ours(view, paid.payer) ? view.players.find((p) => p.id === paid.payer) : lead;
    if (!who || who.is_human) return 'human';
    const says = client?.settlementAnswer?.(view.me, who.id, asked, paid);
    return says == null ? 'unknown' : says ? 'yes' : 'no';
  }, [client, view, lead?.id]);
  const blocked = view.finished ? 'The game is over' : undecided.length ? `Choose Keep or Give back for ${undecided.length > 2 ? `${undecided.length} cities` : held.filter((c) => undecided.includes(c.city)).map((c) => c.name).join(' and ')}` : impose ? null : action?.blocked_reason ?? (action ? null : 'Peace can’t be offered now');
  const paid = JSON.stringify(concession);
  const answer = useMemo(() => (unchanged ? 'unknown' : ask(cities, concession)), [ask, key, paid, unchanged]);
  const locked = concessionOf(lockedPart(payment), pair);
  const lockedTooMuch = useMemo(() => !impose && side === 'get' && answer === 'no' && !!locked && ask(cities, locked) === 'no' && ask(cities, null) === 'yes', [answer, impose, side, JSON.stringify(locked), key, ask]);
  const canFill = !undecided.length && side === 'get' && !!pair && limits.returned > 0 && !!client?.settlementFill && (impose || !view.players.find((p) => p.id === pair.payer)?.is_human);

  const terms = { to: front.enemy, cities, impose, concession };
  const act = ourAct(view, terms), them = withThe(empireTitle(view, front.enemy));
  // A counter-offer that asks for nothing is still named as one.
  const countering = !!offer && !impose && act !== 'surrender';
  const title = countering ? `Your counter-offer to ${them}` : act === 'offer' ? `Peace with ${them}` : actTitle(view, front.enemy, act, weDemand(view, terms));
  return {
    title, button: countering ? 'Send counter-offer' : actButton(view, front.enemy, act), fallen: fallenLines(view, front.enemy, { cities, claims: front.cities ?? [], proposer: view.me }).map((l) => l.text),
    front, held, lost, others, cities, undecided, side, pair, pairs, payment, limits, concession, canFill, filled, answer, ask, lockedTooMuch, action, blocked, unchanged, impose,
    set: (next, pay, one) => { setCities([...next]); setDecided((now) => (one === undefined ? held.map((c) => c.city) : [...now, one])); if (pay) setAsked({ payment: pay, pair }); setFilled(null); },
    reset: () => { setCities([...(theirs ?? [])]); setAsked({ payment: paymentOf(theirPay), pair: theirPay }); setFilled(null); },
    pay: (next) => { setAsked({ payment: next, pair }); setFilled(null); },
    choosePair: (next) => { setAsked({ payment: NO_PAYMENT, pair: next }); setFilled(null); },
    fill: () => {
      const got = pair && client?.settlementFill?.(view.me, { cities, payer: pair.payer, recipient: pair.recipient, impose, locks: locksOf(payment) });
      if (got?.kind !== 'filled') return;
      const now = paymentOf(got.concession), coins = payment.goldLock ? payment : now, gold = coins.gold;
      const goods = payment.resourceLock ? payment : now;
      const next: Payment = { ...payment, gold, goldEach: gold ? coins.goldEach : payment.goldEach, resource: goods.resource, amount: goods.amount, atOnce: goods.resource ? goods.atOnce : payment.atOnce,
        goldAdded: !payment.goldLock && gold > 0, resourceAdded: !payment.resourceLock && !!goods.resource };
      setAsked({ payment: next, pair });
      setFilled({ line: !!got.below_line, added: [...(next.goldAdded ? [`${gold} Gold${next.goldEach ? ' a turn' : ''}`] : []), ...(next.resourceAdded ? [`${next.amount} ${next.resource} ${next.atOnce ? 'at once' : 'a turn'}`] : [])] });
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
