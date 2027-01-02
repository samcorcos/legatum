// Limited wars: the settlement being drafted on the peace table: who keeps each city, and what is paid for the ones handed back.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { queueDiplomacy, withoutOrdersTo } from './diplomacy';
import { actButton, actTitle, backlash, fallenLines, ourAct, ours, settlementSpeaker, weDemand, type Backlash } from './limitedWars';
import { empireTitle } from './empires';
import { withThe } from './resources';
import { concessionOf, fitPayment, lockedPart, locksOf, NO_PAYMENT, payLimits, paymentOf, payPairs, sameConcession, samePair, type PayLimits, type PayPair, type Payment, type PaySide } from './settlementPayment';
import { acceptedOrders } from './orders';
import { useGame } from './store';
import type { CityId, ClaimView, Concession, DiplomaticAction, Order, PeaceProposal, PlayerView, SettlementFill, SettlementFillRequest, WarFront } from './types';

export type SettlementAnswer = 'yes' | 'no' | 'human' | 'asking' | 'no_reply' | 'unsupported' | 'unknown';
export type AskTerms = (cities: readonly CityId[], concession?: Concession | null) => SettlementAnswer;
/** What "What else can I get in payment?" came back with; any change to the terms clears it. */
export interface Filled { added: string[]; /** More would have crossed the coalition line. */ line: boolean }

/** Wait this long after editing online terms before asking the host, matching `dealQuotes.ts`. */
const ASK_DELAY_MS = 250;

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
  /** Waiting on the host to answer "What else can I get in payment?". */
  filling: boolean;
  fillError: 'no_reply' | 'unsupported' | null;
  filled: Filled | null;
  answer: SettlementAnswer;
  /** What they would say to other terms. */
  ask: AskTerms;
  /** Re-ask the host after a timeout (`no_reply`). */
  retry(): void;
  /** They would sign these cities without a payment, but not what is locked. */
  lockedTooMuch: boolean;
  /** Online locked-terms probe is still waiting or timed out, so refit/fix must wait. */
  lockedState: 'asking' | 'no_reply' | null;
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
  const forecastTick = useGame((s) => s.forecastTick);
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
  const [pendingFill, setPendingFill] = useState<SettlementFillRequest | null>(null);
  const [fillError, setFillError] = useState<'no_reply' | 'unsupported' | null>(null);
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
  const paid = JSON.stringify(concession);
  const draftSig = `${key}|${paid}`;
  const remote = client?.kind === 'remote';
  // Online edits wait ASK_DELAY_MS before sending so typing does not burn the relay's 5 msg/s rate limit; initial open asks immediately.
  const [settledSig, setSettledSig] = useState(draftSig);
  useEffect(() => {
    if (!remote || settledSig === draftSig) return;
    const timer = setTimeout(() => setSettledSig(draftSig), ASK_DELAY_MS);
    return () => clearTimeout(timer);
  }, [remote, draftSig, settledSig]);
  const debouncing = remote && settledSig !== draftSig;

  const [retryEpoch, setRetryEpoch] = useState(0);
  const retryActiveRef = useRef(false);
  const retryOnce = retryActiveRef.current;
  useEffect(() => { retryActiveRef.current = false; }, [retryEpoch, forecastTick, draftSig]);

  const ask = useCallback<AskTerms>((askedCities, paidTerms = null) => {
    // The empire that pays answers for itself (AI `answers`), else the one that speaks for its team.
    const who = paidTerms && !ours(view, paidTerms.payer) ? view.players.find((p) => p.id === paidTerms.payer) : lead;
    if (!who || who.is_human) return 'human';
    if (!client) return 'unknown';
    if (debouncing) return 'asking';
    const res = client.settlementAnswer(view.me, who.id, askedCities, paidTerms, retryOnce);
    if (res.status === 'asking') return 'asking';
    if (res.status === 'no_reply') return 'no_reply';
    if (res.status === 'unsupported') return 'unsupported';
    return res.value == null ? 'unknown' : res.value ? 'yes' : 'no';
  }, [client, view, lead?.id, forecastTick, debouncing, retryOnce, retryEpoch]);

  const applyFill = useCallback((got: SettlementFill | null) => {
    if (got?.kind !== 'filled') return;
    const now = paymentOf(got.concession), coins = payment.goldLock ? payment : now, gold = coins.gold;
    const goods = payment.resourceLock ? payment : now;
    const next: Payment = { ...payment, gold, goldEach: gold ? coins.goldEach : payment.goldEach, resource: goods.resource, amount: goods.amount, atOnce: goods.resource ? goods.atOnce : payment.atOnce,
      goldAdded: !payment.goldLock && gold > 0, resourceAdded: !payment.resourceLock && !!goods.resource };
    setAsked({ payment: next, pair });
    setFilled({ line: !!got.below_line, added: [...(next.goldAdded ? [`${gold} Gold${next.goldEach ? ' a turn' : ''}`] : []), ...(next.resourceAdded ? [`${next.amount} ${next.resource} ${next.atOnce ? 'at once' : 'a turn'}`] : [])] });
  }, [payment, pair]);

  useEffect(() => {
    if (!pendingFill || !client) return;
    const res = client.settlementFill(view.me, pendingFill, retryOnce);
    if (res.status === 'asking') return;
    if (res.status === 'no_reply') {
      setFillError('no_reply');
      return;
    }
    if (res.status === 'unsupported') {
      setPendingFill(null);
      setFillError('unsupported');
      return;
    }
    setPendingFill(null);
    setFillError(null);
    applyFill(res.value);
  }, [pendingFill, client, view.me, forecastTick, retryOnce, retryEpoch, applyFill]);

  const clearPendingFill = () => { setPendingFill(null); setFillError(null); setFilled(null); };
  const blocked = view.finished ? 'The game is over' : undecided.length ? `Choose Keep or Give back for ${undecided.length > 2 ? `${undecided.length} cities` : held.filter((c) => undecided.includes(c.city)).map((c) => c.name).join(' and ')}` : impose ? null : action?.blocked_reason ?? (action ? null : 'Peace can’t be offered now');
  const answer = useMemo(() => (unchanged ? 'unknown' : ask(cities, concession)), [ask, key, paid, unchanged]);
  const locked = concessionOf(lockedPart(payment), pair);
  const lockedCheck = !impose && side === 'get' && answer === 'no' && !!locked;
  const lockedKey = JSON.stringify(locked);
  const lockedAnswer = useMemo<SettlementAnswer | null>(() => (lockedCheck ? ask(cities, locked) : null), [lockedCheck, ask, key, lockedKey]);
  const citiesFreeAnswer = useMemo<SettlementAnswer | null>(() => (lockedCheck && lockedAnswer === 'no' ? ask(cities, null) : null), [lockedCheck, lockedAnswer, ask, key]);
  const lockedTooMuch = lockedCheck && lockedAnswer === 'no' && citiesFreeAnswer === 'yes';
  const lockedState: 'asking' | 'no_reply' | null =
    lockedAnswer === 'asking' || citiesFreeAnswer === 'asking' ? 'asking'
    : lockedAnswer === 'no_reply' || citiesFreeAnswer === 'no_reply' ? 'no_reply'
    : null;
  const canFill = !undecided.length && side === 'get' && !!pair && limits.returned > 0 && !!client && (impose || !view.players.find((p) => p.id === pair.payer)?.is_human) && answer !== 'unsupported' && fillError !== 'unsupported';

  const terms = { to: front.enemy, cities, impose, concession };
  const act = ourAct(view, terms), them = withThe(empireTitle(view, front.enemy));
  // A counter-offer that asks for nothing is still named as one.
  const countering = !!offer && !impose && act !== 'surrender';
  const title = countering ? `Your counter-offer to ${them}` : act === 'offer' ? `Peace with ${them}` : actTitle(view, front.enemy, act, weDemand(view, terms));
  return {
    title, button: countering ? 'Send counter-offer' : actButton(view, front.enemy, act), fallen: fallenLines(view, front.enemy, { cities, claims: front.cities ?? [], proposer: view.me }).map((l) => l.text),
    front, held, lost, others, cities, undecided, side, pair, pairs, payment, limits, concession, canFill, filling: !!pendingFill && fillError === null, fillError, filled, answer, ask, lockedTooMuch, lockedState, action, blocked, unchanged, impose,
    retry: () => {
      setSettledSig(draftSig);
      setFillError(null);
      retryActiveRef.current = true;
      setRetryEpoch((n) => n + 1);
    },
    set: (next, pay, one) => { setCities([...next]); setDecided((now) => (one === undefined ? held.map((c) => c.city) : [...now, one])); if (pay) setAsked({ payment: pay, pair }); clearPendingFill(); },
    reset: () => { setCities([...(theirs ?? [])]); setAsked({ payment: paymentOf(theirPay), pair: theirPay }); clearPendingFill(); },
    pay: (next) => { setAsked({ payment: next, pair }); clearPendingFill(); },
    choosePair: (next) => { setAsked({ payment: NO_PAYMENT, pair: next }); clearPendingFill(); },
    fill: () => {
      if (!pair || !client) return;
      const req: SettlementFillRequest = { cities: [...cities], payer: pair.payer, recipient: pair.recipient, impose, locks: locksOf(payment) };
      setFillError(null);
      const res = client.settlementFill(view.me, req, true);
      if (res.status === 'asking') { setPendingFill(req); return; }
      if (res.status === 'no_reply') { setPendingFill(req); setFillError('no_reply'); return; }
      if (res.status === 'unsupported') { setFillError('unsupported'); return; }
      setPendingFill(null);
      applyFill(res.value);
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
