// The Trade section of the Empire view's side panel (issue 4798): every material with its market price, this turn's trades apart
// from the offers that wait, and the deals that run. A material opens its own page: the market's form, what each empire
// pays or asks for the same amount, the standing sale and the known deposits. Orders are the World market's and Quick deals' own.
import { useEffect, useMemo, useRef, useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { FOOD_DEAL_TURNS, freeGpt, GPT_DEAL_TURNS, MAX_DEAL_FOOD, MAX_DEAL_RESOURCE, ROAD_REQUIRED, withDealTerms } from '../deals';
import { queueDiplomacy } from '../diplomacy';
import { empireTitle } from '../empires';
import { goldNextTurn, materialRow, offersWaiting } from '../empireOverview';
import { handOrder, hasMarket, marketPrice, MOST_A_TURN, sellAbove } from '../market';
import { ASKING_FOR_PRICE, buildResourceTradeRows, knownResourceDeposits, nearestTeamCityHex, tradeStep, tradeTerms, type PaymentMode, type ResourceTradeRow, type TradeItem } from '../quickTrade';
import { verbFor } from '../plural';
import { withThe } from '../resources';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import type { Order, OrderError, PlayerView, SupplyKind } from '../types';
import { undeliveredTrades } from '../undelivered';
import { Amounts } from '../ui/Amounts';
import { BreakdownTable, Icon } from '../ui/bits';
import { useHostResourceQuotes } from '../ui/dealQuotes';
import { Action, diplomacyDesk } from '../ui/diplomacyParts';
import { AnswerRow } from '../ui/AnswerRow';
import { EmpireMark } from '../ui/EmpireIdentity';
import { FORECAST_ASSUMPTIONS } from '../ui/forecastWarnings';
import { GoldStepper } from '../ui/GoldStepper';
import { shortFor, SupplyIcon } from '../ui/SupplyChips';
import { Tip } from '../ui/Tip';
import { TradeIcon } from '../ui/TradeIcon';
import { LOT, lotPrice, Standing, Trade, wholeNumber, type Side } from '../ui/WorldMarket';
import { loadWasmModule } from '../wasmClient';
import { metEmpires, runningWith, sureTrades, tradedKinds, tradesFood, turnsLeft, waitingTrades } from './empireDeals';
import { showEmpire } from './empireOpen';
import './empireDeals.css';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];
const edit = (change: (orders: Order[]) => Order[]) => useGame.getState().editOrders(change);
interface Turn { view: PlayerView; orders: Order[]; errors: OrderError[]; readOnly: boolean }

export default function EmpireTrade({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const readOnly = useGame(isReadOnlyObserver) || !!view.finished, draft = useGame((s) => s.marketDraft);
  // Prices for an amount come from the engine, which an online game can still be loading.
  const [, loaded] = useState(0);
  useEffect(() => {
    let live = true;
    void loadWasmModule().then(() => { if (live) loaded((n) => n + 1); }, () => undefined);
    return () => { live = false; };
  }, []);
  const kinds = tradedKinds(view), turn = { view, orders, errors, readOnly };
  const good = draft && (draft.kind === 'Food' ? tradesFood(view) : kinds.some((k) => k.kind === draft.kind && !k.blocked)) ? draft.kind : null;
  const last = useRef<TradeItem | null>(null);
  useEffect(() => { if (good) last.current = good; }, [good]);
  return <div className="ed diplomacy-panel" data-testid="empire-trade">
    {good ? <Good key={`${good}-${draft!.side ?? ''}-${draft!.amount ?? ''}`} {...turn} good={good} side={draft!.side} amount={draft!.amount} /> : <Goods {...turn} kinds={kinds} back={last.current} />}
  </div>;
}

/** Back from a page to its list. It takes the keyboard, and the list gives it to the row the page was opened from. */
export function Back({ children, onClick }: { children: string; onClick: () => void }) {
  const at = useRef<HTMLButtonElement>(null);
  useEffect(() => { at.current?.focus({ preventScroll: true }); at.current?.closest('.ep-body')?.scrollTo?.(0, 0); }, []);
  return <button ref={at} type="button" className="link ed-back" onClick={onClick}>‹ {children}</button>;
}

function Goods({ view, orders, errors, readOnly, kinds, back }: Turn & { kinds: ReturnType<typeof tradedKinds>; back: TradeItem | null }) {
  const market = hasMarket(view), list = useRef<HTMLTableElement>(null), closed = kinds.filter((k) => k.blocked), food = tradesFood(view);
  useEffect(() => { if (back) list.current?.querySelector<HTMLElement>(`[data-good="${back}"] button`)?.focus(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const best = useBestOffers(view, orders, errors, kinds);
  const open = (kind: TradeItem) => useGame.getState().set({ marketDraft: { kind } });
  const next = goldNextTurn(view, orders, errors);
  return <>
    <Offers view={view} orders={orders} errors={errors} />
    {!isNoGoldPlayer(view) && <p className="ed-gold"><span>Gold <b>{thousands(view.economy.gold)}</b></span>
      {food && <span>Spare <b>{thousands(freeGpt(view, orders))}</b> a turn</span>}
      <Tip summary={`Gold next turn: ${thousands(next.total)}`} content={<><BreakdownTable b={next} title="Gold next turn" />
        {offersWaiting(orders, errors) && <div className="bd-note">Offers you make this turn are not counted until they are answered.</div>}
        <div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}>Next turn <b className={next.total < 0 ? 'neg' : undefined}>{thousands(next.total)}</b></Tip></p>}
    {(food || closed.length < kinds.length) && <table ref={list} className="ed-goods">
      <caption className="sr-only">Materials{market ? ' and their world market prices in Gold' : ''}</caption>
      <thead><tr><th scope="col"><h3>Materials</h3></th><th scope="col">Free</th><th scope="col">Next turn</th>{market && <><th scope="col">Buy {LOT}</th><th scope="col">Sell {LOT}</th></>}<th aria-hidden="true" /></tr></thead>
      {kinds.filter((k) => !k.blocked).map(({ kind }) => {
        const row = view.market?.find((m) => m.kind === kind);
        const m = view.stockpiles?.some((s) => s.kind === kind) ? materialRow(view, orders, errors, kind) : { now: 0, next: 0 };
        const lacks = shortFor(view, orders, errors, kind), order = handOrder(orders, kind), above = row ? sellAbove(row, orders) : null, offer = best.get(kind);
        const notes = [
          ...lacks.slice(0, 1).map((l) => ({ text: `${l.what.split(':')[0]} needs ${l.short} more`, tone: 'bad' })),
          ...(order ? [{ text: order.type === 'MarketBuy' ? `Buying ${order.amount}` : `Selling ${order.amount}`, tone: '' }] : []),
          ...(above !== null ? [{ text: `Sells above ${thousands(above)}`, tone: '' }] : []),
          ...(offer && !order ? [{ text: `${offer.name} pays ${thousands(offer.gold)} for ${LOT}`, tone: 'good' }] : []),
        ];
        return <tbody key={kind} data-good={kind} data-testid={`trade-good-${kind}`} onClick={() => open(kind)}>
          <tr><th scope="row"><button type="button"><SupplyIcon resource={kind} size={16} />{kind}</button></th>
            <td>{thousands(m.now)}</td><td><b>{thousands(m.next)}</b></td>{market && row && <><td>{lotPrice(row, 'buy')}</td><td>{lotPrice(row, 'sell')}</td></>}<td className="ed-go" aria-hidden="true">›</td></tr>
          {notes.length > 0 && <tr className="ed-notes"><td colSpan={6}>{notes.map((n) => <span key={n.text} className={n.tone}>{n.text}</span>)}</td></tr>}
        </tbody>;
      })}
      {food && <tbody data-good="Food" data-testid="trade-good-Food" onClick={() => open('Food')}>
        <tr><th scope="row"><button type="button"><TradeIcon item="Food" size={16} />Food</button></th><td colSpan={market ? 4 : 2}>Only in a deal</td><td className="ed-go" aria-hidden="true">›</td></tr>
      </tbody>}
    </table>}
    {closed.length > 0 && <details className="ed-closed" open={closed.length === kinds.length || undefined}><summary>{closed.length === 1 ? '1 material' : `${closed.length} materials`} you can’t trade yet</summary>
      <ul>{closed.map(({ kind, blocked }) => <li key={kind}><SupplyIcon resource={kind} size={16} />{blocked}</li>)}</ul></details>}
    {!kinds.length && <p className="muted">You can trade a material here once you know the technology for it.</p>}
    <ThisTurn view={view} orders={orders} errors={errors} readOnly={readOnly} />
    <Deals view={view} />
  </>;
}

/** Trades offered to you, above everything else. */
function Offers({ view, orders, errors }: Omit<Turn, 'readOnly'>) {
  const desk = useDesk(view, orders, errors), ids = new Set(view.diplomacy.proposals.filter((p) => p.kind === 'Trade').map((p) => p.id));
  const mine = [...desk.open, ...desk.ended].filter(({ id }) => ids.has(id));
  if (!mine.length) return null;
  return <section className="diplo-inbox-section" aria-label="Trades offered to you">
    {mine.map(({ id }) => <AnswerRow key={id} id={id} view={view} forecastView={desk.forecastView} orders={orders} current={id === desk.current} />)}
  </section>;
}
export function useDesk(view: PlayerView, orders: Order[], errors: OrderError[]) {
  const humans = useGame((s) => s.humans), all = useGame((s) => s.orders), allErrors = useGame((s) => s.errors);
  return useMemo(() => diplomacyDesk(view, orders, errors, { humans, orders: all, errors: allErrors }), [view, orders, errors, humans, all, allErrors]);
}

/** What is certain, and apart from it what still needs an answer. */
function ThisTurn({ view, orders, errors, readOnly }: Turn) {
  const sure = sureTrades(view, orders, errors), waiting = waitingTrades(view, orders, errors);
  return <>
    {sure.length > 0 && <section aria-label="Trades this turn" data-testid="sure-trades"><h3>Trades this turn</h3>
      <ul className="ed-list">{sure.map((t) => <li key={t.key} className={t.refused ? 'refused' : undefined}>
        <span><Icon name={t.refused ? 'ui-alert' : 'ui-check'} size={13} className="ui-mark" /> <b><Amounts text={t.text} /></b><small><Amounts text={t.refused ?? t.note} /></small></span>
        {!readOnly && (t.cancel ? <button type="button" className="link" aria-label={`Cancel: ${t.text}`} onClick={() => edit(t.cancel!)}>Cancel</button>
          : t.kind && <button type="button" className="link" aria-label={`Change the standing sale of ${t.kind}`} onClick={() => useGame.getState().set({ marketDraft: { kind: t.kind! } })}>Change</button>)}
      </li>)}</ul></section>}
    {waiting.length > 0 && <section aria-label="Waiting for an answer" data-testid="waiting-trades"><h3>Waiting for an answer</h3>
      <p className="ed-hint">Not counted in the figures above.</p>
      <ul className="ed-list">{waiting.map((t) => {
        const withdraw = t.proposal === undefined ? undefined : view.diplomacy.actions.find((a) => a.order.type === 'WithdrawProposal' && a.order.proposal === t.proposal);
        return <li key={t.key} className={t.refused ? 'refused' : undefined}>
          <span><EmpireMark view={view} team={t.team} size={18} /> <b>{empireTitle(view, t.team)}</b><small><Amounts text={t.terms} /></small><small><Amounts text={t.refused ?? t.when} /></small></span>
          {!readOnly && (t.cancel ? <button type="button" className="link" aria-label={`Cancel the offer to ${withThe(empireTitle(view, t.team))}`} onClick={() => edit(t.cancel!)}>Cancel</button>
            : withdraw && <Action compact action={withdraw} view={view} orders={orders} />)}
        </li>;
      })}</ul></section>}
  </>;
}

/** The deals that run, with each empire, and when they end. */
function Deals({ view }: { view: PlayerView }) {
  const late = new Set(undeliveredTrades(view).map((t) => t.team));
  const rows = metEmpires(view).teams.map((team) => ({ team, deals: runningWith(view, team).filter((r) => r.goods) })).filter((r) => r.deals.length);
  if (!rows.length) return null;
  return <section aria-label="Deals running" data-testid="running-deals"><h3>Deals running</h3>
    <ul className="ed-list">{rows.map(({ team, deals }) => <li key={team}><button type="button" className="ed-row" onClick={() => showEmpire(team)}>
      <span><EmpireMark view={view} team={team} size={18} /> <b>{empireTitle(view, team)}</b>
        {deals.map((d) => <small key={d.key} className={d.gain ? 'good' : undefined}>{d.text} · {turnsLeft(d.turns!)}</small>)}
        {late.has(team) && <small className="bad">The road is blocked. Nothing arrives.</small>}</span><i aria-hidden="true">›</i>
    </button></li>)}</ul></section>;
}

/** The empire that pays most for ten of each material you have ten of, where that beats the market. */
function useBestOffers(view: PlayerView, orders: Order[], errors: OrderError[], kinds: { kind: SupplyKind; blocked?: string }[]): Map<SupplyKind, { name: string; gold: number }> {
  const client = useGame((s) => s.client), quote = useHostResourceQuotes(view, false, LOT), names = kinds.filter((k) => !k.blocked).map((k) => k.kind).join();
  return useMemo(() => {
    const out = new Map<SupplyKind, { name: string; gold: number }>();
    if (view.finished || !tradesFood(view) || isNoGoldPlayer(view)) return out;
    for (const kind of names ? names.split(',') as SupplyKind[] : []) {
      const row = buildResourceTradeRows(view, orders, client, 'sell', kind, 'lump', quote, LOT).filter((r) => r.status === 'willing').sort((a, b) => a.gold! - b.gold!)[0];
      if (row && -row.gold! > (marketPrice(view, kind, LOT)?.sell ?? 0)) out.set(kind, { name: empireTitle(view, row.team), gold: -row.gold! });
    }
    return out;
  }, [view, orders, errors, client, quote, names]);
}

/** One material, or Food: trade it at the market, or with an empire. */
function Good({ view, orders, errors, readOnly, good, side: side0, amount: amount0 }: Turn & { good: TradeItem; side?: Side; amount?: number }) {
  const food = good === 'Food', row = food || !hasMarket(view) ? undefined : view.market!.find((m) => m.kind === good);
  const [now, setNow] = useState<{ side: Side; amount: number }>({ side: side0 ?? 'buy', amount: amount0 ?? tradeStep(good) });
  const m = !food && view.stockpiles?.some((s) => s.kind === good) ? materialRow(view, orders, errors, good) : null;
  const lacks = food ? [] : shortFor(view, orders, errors, good), trades = !readOnly && tradesFood(view);
  const deal = { view, orders, errors, good, side: now.side, amount: now.amount };
  // With no market to beat, the list below already has the best first.
  const lump = useEmpirePrices(deal, 'lump', trades && !!row), best = trades && row ? bestRow(lump, deal) : null;
  return <>
    <Back onClick={() => useGame.getState().set({ marketDraft: null })}>All materials</Back>
    <header className="ed-title"><TradeIcon item={good} size={30} /><h3>{good}</h3>{m && <span>Free <b>{thousands(m.now)}</b> · next turn <b>{thousands(m.next)}</b></span>}</header>
    {lacks.map((l) => <p key={l.what} className="bad ed-lack">{l.what} · {l.short} {good} short</p>)}
    {row ? <section aria-label="Trade">
      <Trade key={`${view.turn}-${side0 ?? ''}-${amount0 ?? ''}`} view={view} row={row} orders={orders} errors={errors} readOnly={readOnly} side={side0} amount={amount0} onDraft={(side, amount) => setNow({ side, amount })}
        better={best ? <Best {...deal} row={best.row} gain={best.gain} /> : null} />
    </section> : !readOnly && <Amount good={good} side={now.side} start={now.amount} onChange={(side, amount) => setNow({ side, amount })} />}
    {trades && <Empires {...deal} shown={best?.row.team ?? null} />}
    {row && <Standing view={view} row={row} orders={orders} errors={errors} readOnly={readOnly} />}
    {!food && now.side === 'buy' && <Deposits view={view} kind={good} />}
  </>;
}

/** Which way and how much, for what the market does not trade. */
function Amount({ good, side, start, onChange }: { good: TradeItem; side: Side; start: number; onChange: (side: Side, amount: number) => void }) {
  const [text, setText] = useState(String(start)), most = good === 'Food' ? MAX_DEAL_FOOD : MAX_DEAL_RESOURCE;
  const pass = (s: Side, t: string) => onChange(s, wholeNumber(t) ?? 0);
  return <div className="market-form">
    <div className="trade-subtabs" role="group" aria-label="Buy or sell">{(['buy', 'sell'] as const).map((s) => <button type="button" key={s} className={`trade-subtab${side === s ? ' on' : ''}`} aria-pressed={side === s} onClick={() => pass(s, text)}>{s === 'buy' ? 'Buy' : 'Sell'}</button>)}</div>
    <div className="market-field"><span className="market-label">{good === 'Food' ? 'Food a turn' : 'Amount'}</span>
      <GoldStepper value={text} onChange={(t) => { setText(t); pass(side, t); }} max={most} step={tradeStep(good)} label={`${good} to ${side}`} resource={good === 'Food' ? undefined : good} food={good === 'Food'} /></div>
    {good === 'Food' && <p className="market-move">For {FOOD_DEAL_TURNS} turns.</p>}
  </div>;
}

interface Deal { view: PlayerView; orders: Order[]; errors: OrderError[]; good: TradeItem; side: Side; amount: number }
const validFor = ({ good, amount }: Deal) => amount >= 1 && amount <= (good === 'Food' ? MAX_DEAL_FOOD : MAX_DEAL_RESOURCE);
/** What the market takes or gives for the same amount; null where it does not trade it. */
function marketGold(deal: Deal): number | null {
  const price = validFor(deal) && deal.good !== 'Food' && deal.amount <= MOST_A_TURN ? marketPrice(deal.view, deal.good, deal.amount) : null;
  return price && (deal.side === 'buy' ? price.buy : price.sell);
}
/** What each empire pays or asks for the amount, the best first. */
function useEmpirePrices(deal: Deal, mode: PaymentMode, on = true): ResourceTradeRow[] {
  const { view, orders, side, good, amount } = deal, client = useGame((s) => s.client), valid = on && validFor(deal);
  const quote = useHostResourceQuotes(view, mode === 'gpt', valid ? amount : 0);
  return useMemo(() => (valid ? buildResourceTradeRows(view, orders, client, side, good, mode, quote, amount) : []), [view, orders, client, side, good, mode, quote, amount, valid]);
}
/** How much better than the market an empire's price at once is, in Gold: below 0 is worse. */
function gainOf(r: ResourceTradeRow, deal: Deal): number | null {
  const market = marketGold(deal);
  return market === null || r.status !== 'willing' || r.paymentMode !== 'lump' ? null : (deal.side === 'sell' ? -(r.gold ?? 0) - market : market - (r.gold ?? 0));
}
/** The offer to put before the market's button: one on its way already, or the best that beats the market. */
function bestRow(rows: ResourceTradeRow[], deal: Deal): { row: ResourceTradeRow; gain: number | null } | null {
  const queued = rows.find((r) => r.status === 'queued');
  if (queued) return { row: queued, gain: null };
  const [best] = rows.map((row) => ({ row, gain: gainOf(row, deal) })).filter((r) => r.gain !== null && r.gain > 0 && r.row.canQuickOffer).sort((a, b) => b.gain! - a.gain!);
  return best ?? null;
}

const propose = ({ view, good, side, amount }: Deal, r: ResourceTradeRow) => {
  const { resources, food } = tradeTerms(good, side, amount);
  edit((os) => queueDiplomacy(os, withDealTerms(r.action!.order, r.gold ?? 0, r.gpt ?? 0, resources, food), view));
};
/** An offer's buttons: take it back, send it at the price shown, or change its terms on the negotiating table. */
function Acts({ deal, row: r, lead = false }: { deal: Deal; row: ResourceTradeRow; /** The page's first choice: its button is filled and names the price. */ lead?: boolean }) {
  const { view, good, side, amount } = deal, name = empireTitle(view, r.team), { resources, food } = tradeTerms(good, side, amount), gold = Math.abs(r.gold ?? 0);
  const terms = () => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: r.team, kind: 'Trade', gold: r.status === 'willing' ? r.gold ?? 0 : 0, gpt: r.status === 'willing' ? r.gpt ?? 0 : 0, resources, ...(food ? { food } : {}) } });
  const what = `${thousands(amount)} ${good}${good === 'Food' ? ' a turn' : ''}`;
  if (r.status === 'queued') return <button type="button" className="link" aria-label={`Cancel the offer to ${withThe(name)}`} onClick={() => edit((os) => os.filter((o) => o !== r.queuedOrder))}>Cancel</button>;
  return <>
    {r.canQuickOffer && <button type="button" className={`btn${lead ? ' primary' : ''}`} aria-label={`Offer ${withThe(name)}: ${side} ${what}. ${answerOf(r, side).text}`} onClick={() => propose(deal, r)}>
      {lead ? <Amounts text={gold ? `${side === 'sell' ? 'Ask' : 'Offer'} ${thousands(gold)} Gold` : 'Ask for it'} /> : 'Offer'}</button>}
    {r.canOpenDeal && r.status !== 'refused' && r.status !== 'no_answer' && <button type="button" className="link" aria-label={`Change the terms with ${withThe(name)}`} onClick={terms}>Change terms</button>}
  </>;
}
const sentLine = (r: ResourceTradeRow) => `Offer for ${thousands(r.queuedQuantity!)} goes out when you end the turn.`;

/** The offer that beats the market, before the market's own button. */
function Best({ row: r, gain, ...deal }: Deal & { row: ResourceTradeRow; gain: number | null }) {
  const { view, side, good, amount } = deal, name = empireTitle(view, r.team), refused = r.queuedOrder && deal.errors.find((e) => deal.orders[e.index] === r.queuedOrder)?.message;
  return <div className="ed-best" data-testid="best-offer" data-team={r.team}>
    <span><EmpireMark view={view} team={r.team} size={22} />
      {r.status === 'queued' ? <><b>{name}</b><small><Icon name="ui-check" size={12} className="ui-mark" /> {r.queuedQuantity === null ? 'Your offer goes out when you end the turn.' : sentLine(r)}</small></>
        : <><b><Amounts text={`${name} ${side === 'sell' ? verbFor(name, 'pay') : verbFor(name, 'ask')} ${thousands(Math.abs(r.gold ?? 0))} Gold`} /></b> for {thousands(amount)} {good}
          <small className="good">{thousands(gain!)} Gold {side === 'sell' ? 'more' : 'less'} than the market</small>
          {r.replaces && <small>{r.replaces}.</small>}</>}
      {refused && <small className="bad" role="alert">{refused}</small>}</span>
    <Acts deal={deal} row={r} lead />
  </div>;
}

/** What each empire pays or asks for the same amount, the best first, next to the market's price. `shown`: the one that stands above the market. */
function Empires({ shown, ...deal }: Deal & { shown: number | null }) {
  const { view, orders, errors, good, side } = deal, [mode, setMode] = useState<PaymentMode>('lump'), valid = validFor(deal);
  const all = useEmpirePrices(deal, mode), rows = mode === 'lump' ? all.filter((r) => r.team !== shown) : all;
  const idle = rows.filter(nothingToDo), able = rows.filter((r) => !nothingToDo(r));
  const line = (r: ResourceTradeRow) => {
    const name = empireTitle(view, r.team), said = answerOf(r, side), mine = r.queuedOrder, refused = mine && errors.find((e) => orders[e.index] === mine)?.message;
    const more = gainOf(r, deal);
    const road = r.reason === ROAD_REQUIRED ? nearestTeamCityHex(view, r.team) : null;
    return <li key={r.team} data-testid="empire-price" data-team={r.team} data-status={r.status}>
      <span><EmpireMark view={view} team={r.team} size={18} /> <b>{name}</b>
        <small className={said.strong ? 'strong' : undefined}><Amounts text={said.text} /></small>
        {more !== null && <small className={more > 0 ? 'good' : undefined}>{more > 0 ? `${thousands(more)} Gold better than the market` : more < 0 ? `${thousands(-more)} Gold worse than the market` : 'The same as the market'}</small>}
        {side === 'buy' && good !== 'Food' && r.theirSpare > 0 && r.status !== 'willing' && <small>{thousands(r.theirSpare)} free</small>}
        {r.queuedQuantity !== null && <small><Icon name="ui-check" size={12} className="ui-mark" /> {sentLine(r)}</small>}
        {refused && <small className="bad" role="alert">{refused}</small>}
        {r.replaces && r.status === 'willing' && <small>{r.replaces}.</small>}</span>
      <span className="ed-acts">
        <Acts deal={deal} row={r} />
        {road && <button type="button" className="link" aria-label={`Show ${withThe(name)} on the map`} onClick={() => useGame.getState().jumpTo(road, true)}>Show on map</button>}
      </span>
    </li>;
  };
  return <section aria-label="Trade with an empire" className="ed-empires" data-testid="trade-empires">
    <h4>{side === 'sell' ? 'Sell to' : 'Buy from'} {shown !== null && mode === 'lump' ? 'another' : 'an'} empire</h4>
    {valid && !isNoGoldPlayer(view) && <div className="ed-pay" role="group" aria-label="Payment">
      {(['lump', 'gpt'] as const).map((m) => <button key={m} type="button" aria-pressed={mode === m} onClick={() => setMode(m)}>{m === 'lump' ? 'Gold at once' : `Gold a turn, ${GPT_DEAL_TURNS} turns`}</button>)}</div>}
    {!valid ? <p className="muted">Enter an amount to see what they say.</p> : !rows.length ? <p className="muted">{side === 'buy' ? `No${shown !== null ? ' other' : ''} empire you have met has ${good} to sell.` : `No${shown !== null ? ' other' : ''} empire you have met can buy ${good}.`}</p>
      : <>{able.length > 0 ? <ul className="ed-list">{able.map(line)}</ul> : <p className="muted">{side === 'buy' ? `No${shown !== null ? ' other' : ''} empire sells you ${good} right now.` : `No${shown !== null ? ' other' : ''} empire buys your ${good} right now.`}</p>}
        {idle.length > 0 && <details className="ed-more"><summary>{idle.length === 1 ? '1 empire' : `${idle.length} empires`} you can’t trade it with now</summary><ul className="ed-list">{idle.map(line)}</ul></details>}</>}
  </section>;
}

/** No price, no answer on its way and no terms to change: only the reason. */
const nothingToDo = (r: ResourceTradeRow) => r.status !== 'queued' && !r.canQuickOffer && r.reason !== ASKING_FOR_PRICE && (!r.canOpenDeal || r.status === 'refused' || r.status === 'no_answer');

function answerOf(r: ResourceTradeRow, side: Side): { text: string; strong?: boolean } {
  if (r.status === 'queued') return { text: 'Your offer is ready.' };
  if (r.reason) return { text: r.reason === ASKING_FOR_PRICE || /[.!?]$/.test(r.reason) ? r.reason : `${r.reason}.` };
  const n = Math.abs((r.paymentMode === 'gpt' ? r.gpt : r.gold) ?? 0), unit = r.paymentMode === 'gpt' ? ' a turn' : '';
  return { text: n ? `${side === 'sell' ? 'Pays' : 'Asks'} ${thousands(n)} Gold${unit}` : 'Free', strong: true };
}

function Deposits({ view, kind }: { view: PlayerView; kind: SupplyKind }) {
  const known = knownResourceDeposits(view, kind);
  if (!known.length) return null;
  return <details className="ed-more"><summary>Known {kind} on the map ({known.length})</summary>
    <ul className="ed-list">{known.map((d) => <li key={`${d.at.q},${d.at.r}`}>
      <span><b>{d.ownerLabel}</b><small>{d.distance !== null && `${d.distance} ${d.distance === 1 ? 'tile' : 'tiles'} away · `}{d.improved ? 'improved' : 'not improved'}</small></span>
      <button type="button" className="link" onClick={() => useGame.getState().jumpTo(d.at, true)}>Show on map</button></li>)}</ul></details>;
}

