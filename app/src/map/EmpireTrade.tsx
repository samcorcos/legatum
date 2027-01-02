// The Trade section of the Empire view's side panel (issue 4798): every material with its market price, this turn's trades apart
// from the offers that wait, and the deals that run. A material opens its own page: the market's form, what each empire
// pays or asks for the same amount, the standing sale and the known deposits. Orders are made in `market.ts` and `quickTrade.ts`.
import { useEffect, useMemo, useRef, useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { FOOD_DEAL_TURNS, freeGpt, GPT_DEAL_TURNS, gptTotal, MAX_DEAL_FOOD, MAX_DEAL_RESOURCE, ROAD_REQUIRED, withDealTerms } from '../deals';
import { incomingOffers, queueDiplomacy, sameDiplomaticAction, withoutOrdersTo } from '../diplomacy';
import { empireTitle } from '../empires';
import { goldNextTurn, materialRow, uncounted } from '../empireOverview';
import { buyRule, freeNow, hasMarket, isHandOrder, marketPrice, MOST_A_TURN, offered, sellsAbove, withoutHandOrder } from '../market';
import { ASKING_FOR_PRICE, buildResourceTradeRows, knownResourceDeposits, nearestTeamCityHex, tradeStep, tradeTerms, type PaymentMode, type ResourceTradeRow, type TradeItem } from '../quickTrade';
import { acceptedOrders, heldOrder, orderTitle, refusalOf } from '../orders';
import { pluralName, verbFor } from '../plural';
import { YIELD_COLORS } from '../theme';
import { withThe } from '../resources';
import { thousands } from '../score';
import { isGodView, isReadOnlyObserver, useGame } from '../store';
import { SMALL_COST } from '../stockpile';
import type { Order, OrderError, PlayerView, SupplyKind } from '../types';
import { undeliveredTrades } from '../undelivered';
import { useAdvisor } from '../ui/advisorModel';
import { Amounts } from '../ui/Amounts';
import { BreakdownTable, Icon, signed } from '../ui/bits';
import { useHostResourceQuotes } from '../ui/dealQuotes';
import { diplomacyDesk } from '../ui/diplomacyParts';
import { AnswerRow } from '../ui/AnswerRow';
import { EmpireMark } from '../ui/EmpireIdentity';
import { FORECAST_ASSUMPTIONS } from '../ui/forecastWarnings';
import { GoldStepper } from '../ui/GoldStepper';
import { RelationBadge } from '../ui/ringMedallion';
import { pendingSpend } from '../ui/productionPurchases';
import { BUILDS_TAKE, shortFor, SupplyIcon } from '../ui/SupplyChips';
import { guardOrderClick } from '../ui/swallowSecondClick';
import { Tip } from '../ui/Tip';
import { TradeIcon } from '../ui/TradeIcon';
import { LatestTrades, News, Price, requestKey, rowMarks, sellStart, Standing, Trade, wholeNumber, type Side } from '../ui/WorldMarket';
import { formatMarketDelta, formatMarketPrice, marketMetrics } from '../marketHistory';
import { MarketPriceChart, MarketSparkline } from '../ui/MarketChart';
import { loadedWasmModule, loadWasmModule } from '../wasmClient';
import { imposedPeace, metEmpires, offerAtRisk, runningWith, sureTrades, tradedKinds, tradesFood, turnsLeft, waitingTrades, type WaitingTrade } from './empireDeals';
import { showEmpire } from './empireOpen';
import { useEmpirePanel } from './empirePanelShown';
import { usingTab } from '../lastInput';
import './empireDeals.css';

const NO_ORDERS: Order[] = [], NO_ERRORS: OrderError[] = [];
const edit = (change: (orders: Order[]) => Order[]) => useGame.getState().editOrders(change);

/** What an empire is said to pay for, and the amount a sale to it starts at: the least anything costs. */
const LOT = SMALL_COST;

/** How long the buttons that move under a click take no other there (#2421). */
const SWAP_MS = 400;
/** The page last open, for the way back to the list. */
type Opened = TradeItem | 'news' | null;
interface Turn { view: PlayerView; orders: Order[]; errors: OrderError[]; readOnly: boolean }

/** Prices for an amount, and forecasts, come from the engine, which an online game can still be loading. Changes once it has: what was worked out without it is worked out again. */
function useEngine(): number {
  const [engine, loaded] = useState(0);
  useEffect(() => {
    if (loadedWasmModule()) return;
    let live = true;
    void loadWasmModule().then(() => { if (live) loaded((n) => n + 1); }, () => undefined);
    return () => { live = false; };
  }, []);
  return engine;
}

export default function EmpireTrade({ view }: { view: PlayerView }) {
  const orders = useGame((s) => s.orders[s.seat]) ?? NO_ORDERS, errors = useGame((s) => s.errors[s.seat]) ?? NO_ERRORS;
  const readOnly = useGame(isReadOnlyObserver) || !!view.finished, draft = useGame((s) => s.marketDraft);
  useEngine();
  const god = useGame(isGodView), kinds = tradedKinds(view), turn = { view, orders, errors, readOnly };
  const good = draft && (draft.kind === 'Food' ? tradesFood(view) : kinds.some((k) => k.kind === draft.kind && !k.blocked)) ? draft.kind : null;
  const last = useRef<Opened>(null);
  const news = useEmpirePanel((s) => !!s.news) && (god ? pricesShown(view) : hasMarket(view));
  const page = good && !god ? good : news ? 'news' : null;
  useEffect(() => { if (page) last.current = page; }, [page]);
  if (page === 'news') return <div className="ed diplomacy-panel" data-testid="empire-trade">
    <Back onClick={() => useEmpirePanel.setState({ news: false })}>All materials</Back>
    <News view={view} rows={view.market!} />
  </div>;
  if (god) return <div className="ed diplomacy-panel" data-testid="empire-trade"><Prices view={view} back={last.current} /></div>;
  return <div className="ed diplomacy-panel" data-testid="empire-trade" onClickCapture={(e) => guardOrderClick(e, SWAP_MS)}>
    {good ? <Good key={`${good}-${requestKey(draft)}`} {...turn} good={good} side={draft!.side} amount={draft!.amount} quiet={draft!.quiet} /> : <Goods {...turn} kinds={kinds} back={last.current} />}
  </div>;
}

/** Whether the game has a market to show somebody who sees the whole map. The empire it is seen from may use no Gold, which says nothing of the rest. */
const pricesShown = (view: PlayerView) => !!view.market?.length;

/** The world market for someone who sees the whole map: the prices, which are the same for everyone. */
function Prices({ view, back }: { view: PlayerView; back: Opened }) {
  if (!pricesShown(view)) return <p className="muted">This game has no world market.</p>;
  return <>
    <p className="ed-gold"><span /><NewsLink view={view} back={back} /></p>
    <table className="ed-goods">
      <caption className="sr-only">Materials and their world market prices in Gold</caption>
      <thead><tr><th scope="col"><h3>Materials</h3></th><th scope="col">Trend</th><th scope="col">Price {COIN}</th></tr></thead>
      {view.market!.map((row) => <tbody key={row.kind} data-good={row.kind} className="plain"><tr>
        <th scope="row"><span><SupplyIcon resource={row.kind} size={16} />{row.kind}</span></th><td className="ed-trend"><MarketSparkline row={row} turn={view.turn} /></td><td><Price row={row} turn={view.turn} /></td></tr></tbody>)}
    </table>
  </>;
}
const COIN = <Icon name="yield-gold" size={11} color={YIELD_COLORS.gold} />;

/** The way to who traded what. Opened, its lesson is learned. */
function NewsLink({ view, back }: { view: PlayerView; back: Opened }) {
  const at = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (back === 'news' && usingTab()) at.current?.focus(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  return <button ref={at} type="button" className="link ed-news-link" onClick={() => {
    useEmpirePanel.setState({ news: true });
    useAdvisor.getState().markSeen('marketNews', view.turn);
  }}>News</button>;
}

/** Back from a page to its list. It takes the keyboard of a player who uses it, unless opened quietly by the advisor; the list gives it to the row the page was opened from. */
export function Back({ children, onClick, quiet }: { children: string; onClick: () => void; quiet?: boolean }) {
  const at = useRef<HTMLButtonElement>(null);
  useEffect(() => { if (!quiet && usingTab()) at.current?.focus({ preventScroll: true }); at.current?.closest('.ep-body')?.scrollTo?.(0, 0); }, []);
  return <button ref={at} type="button" className="link ed-back" onClick={onClick}>‹ {children}</button>;
}

function Goods({ view, orders, errors, readOnly, kinds, back }: Turn & { kinds: ReturnType<typeof tradedKinds>; back: Opened }) {
  const side = useEmpirePanel((s) => s.side);
  const market = hasMarket(view), list = useRef<HTMLTableElement>(null), closed = kinds.filter((k) => k.blocked), food = tradesFood(view);
  useEffect(() => { if (back && usingTab()) list.current?.querySelector<HTMLElement>(`[data-good="${back}"] button`)?.focus(); }, []); // eslint-disable-line react-hooks/exhaustive-deps
  const best = useBestOffers(view, orders, errors, kinds, !readOnly), live = acceptedOrders(orders, errors);
  // A row that names a buyer opens on that sale, and one that sells every turn on selling, unless the player asked to buy or to sell.
  const open = (kind: TradeItem, sells?: { amount?: number }) => useGame.getState().set({ marketDraft: { kind, ...(sells && side !== 'buy' ? { side: 'sell' as const, ...sells } : side ? { side } : {}) } });
  const next = goldNextTurn(view, orders, errors), foodName = <><TradeIcon item="Food" size={16} />Food</>;
  return <>
    {!readOnly && <Offers view={view} orders={orders} errors={errors} />}
    {(market || !isNoGoldPlayer(view)) && <p className="ed-gold">{isNoGoldPlayer(view) ? <span /> : <Tip summary={`Gold next turn: ${thousands(next.total)}`} content={<><BreakdownTable b={next} title="Gold next turn" />
        {uncounted(orders, errors) && <div className="bd-note">{uncounted(orders, errors)}</div>}
        <div className="bd-note">{FORECAST_ASSUMPTIONS}</div></>}>Gold next turn <b className={next.total < 0 ? 'neg' : undefined}>{thousands(next.total)}</b></Tip>}{market && <NewsLink view={view} back={back} />}</p>}
    {(food || closed.length < kinds.length) && <table ref={list} className="ed-goods">
      <caption className="sr-only">Materials{market ? ' and their world market prices in Gold' : ''}</caption>
      <thead><tr><th scope="col"><h3>Materials</h3></th><th scope="col">Free</th><th scope="col">A turn</th>{market && <><th scope="col" className="ed-trend">Trend</th><th scope="col">Price {COIN}</th></>}<th aria-hidden="true" /></tr></thead>
      {kinds.filter((k) => !k.blocked).map(({ kind }) => {
        const row = view.market?.find((m) => m.kind === kind);
        const m = view.stockpiles?.some((s) => s.kind === kind) ? materialRow(view, orders, errors, kind) : { income: 0 };
        const lacks = readOnly ? [] : shortFor(view, orders, errors, kind), hand = heldOrder(orders, errors, isHandOrder(kind)), above = row ? sellsAbove(row, live) : null, marks = row ? rowMarks(row, orders, errors) : [], offer = best.get(kind);
        const notes = [
          ...lacks.slice(0, 1).map((l) => ({ text: `${l.what.split(':')[0]} needs ${l.short} more`, tone: 'bad' })),
          ...marks.map((mark) => ({ text: mark.text, tone: mark.bad ? 'bad' : '' })),
          ...(offer && !hand ? [{ text: `${offer.name} ${verbFor(offer.name, 'pay')} ${thousands(offer.gold)} Gold for ${LOT}, ${thanMarket(offer.gain, 'sell')}`, tone: 'good' }] : []),
        ];
        // For somebody who only watches, a page that says nothing more is no page.
        const more = !readOnly || marks.length > 0 || !!row?.news?.length || knownResourceDeposits(view, kind).length > 0, name = <><SupplyIcon resource={kind} size={16} />{kind}</>;
        return <tbody key={kind} data-good={kind} data-testid={`trade-good-${kind}`} className={more ? undefined : 'plain'} onClick={!more ? undefined : () => open(kind, offer && !hand ? { amount: LOT } : above !== null && !hand ? {} : undefined)}>
          <tr><th scope="row">{more ? <button type="button">{name}</button> : <span>{name}</span>}</th>
            <td>{thousands(freeNow(view, orders, errors, kind))}</td><td>{m.income ? signed(m.income) : '–'}</td>{market && <><td className="ed-trend">{row && <MarketSparkline row={row} turn={view.turn} />}</td><td>{row && <Price row={row} turn={view.turn} />}</td></>}<td className="ed-go" aria-hidden="true">{more && '›'}</td></tr>
          {notes.length > 0 && <tr className="ed-notes"><td colSpan={market ? 6 : 4}>{notes.map((n) => <span key={n.text} className={n.tone}><Amounts text={n.text} /></span>)}</td></tr>}
        </tbody>;
      })}
      {food && <tbody data-good="Food" data-testid="trade-good-Food" className={readOnly ? 'plain' : undefined} onClick={readOnly ? undefined : () => open('Food')}>
        <tr><th scope="row">{readOnly ? <span>{foodName}</span> : <button type="button">{foodName}</button>}</th><td colSpan={market ? 4 : 2}>Only in a deal</td><td className="ed-go" aria-hidden="true">{!readOnly && '›'}</td></tr>
      </tbody>}
    </table>}
    {closed.length > 0 && <details className="ed-closed" open={closed.length === kinds.length || undefined}><summary>{closed.length === 1 ? '1 material' : `${closed.length} materials`} {readOnly ? 'not open to trade yet' : 'you can’t trade yet'}</summary>
      <ul>{closed.map(({ kind, blocked }) => <li key={kind}><SupplyIcon resource={kind} size={16} />{readOnly ? kind : blocked}</li>)}</ul></details>}
    {!kinds.length && <p className="muted">{readOnly ? 'No material is open to trade yet.' : 'You can trade a material here once you know the technology for it.'}</p>}
    <ThisTurn view={view} orders={orders} errors={errors} readOnly={readOnly} />
    <Deals view={view} />
  </>;
}

/** Trades offered to you, above everything else. */
function Offers({ view, orders, errors }: Omit<Turn, 'readOnly'>) {
  const desk = useDesk(view, orders, errors), ids = new Set(view.diplomacy.proposals.filter((p) => p.kind === 'Trade').map((p) => p.id));
  // An accepted trade is under Trades this turn, and a counter-offer under Offers you made. A declined one keeps its Cancel here.
  const declined = (id: number) => acceptedOrders(orders, errors).some((o) => o.type === 'RespondToProposal' && o.proposal === id && !o.accept);
  const mine = [...desk.open.filter(({ id }) => desk.pending.includes(id) || declined(id)), ...desk.ended].filter(({ id }) => ids.has(id));
  if (!mine.length) return null;
  return <section className="diplo-inbox-section" aria-label="Trades offered to you">
    {mine.map(({ id }) => <AnswerRow key={id} id={id} view={view} forecastView={desk.forecastView} orders={orders} current={id === desk.current} />)}
  </section>;
}
export function useDesk(view: PlayerView, orders: Order[], errors: OrderError[], page?: number) {
  const humans = useGame((s) => s.humans), all = useGame((s) => s.orders), allErrors = useGame((s) => s.errors), engine = useEngine();
  return useMemo(() => diplomacyDesk(view, orders, errors, { humans, orders: all, errors: allErrors }, page), [view, orders, errors, humans, all, allErrors, page, engine]); // eslint-disable-line react-hooks/exhaustive-deps
}

/** An offer's terms for somebody who only watches: no "you". */
const watched = (terms: string) => terms.replace('You give', 'Gives').replace(', and get ', ', and gets ').replace('You pay', 'Pays').replace('You ask them for', 'Asks for').replace('They pay you', 'Receives');

/** What is certain, and apart from it what still needs an answer. */
function ThisTurn({ view, orders, errors, readOnly }: Turn) {
  // A refused answer to an offer has its reason and its Cancel beside that offer, above.
  const above = new Set(readOnly ? [] : incomingOffers(view).filter((p) => p.kind === 'Trade').flatMap((p) => [`accept-${p.id}`, `to-${p.from}`])), here = (t: { key: string; refused?: string }) => !t.refused || !above.has(t.key);
  const sure = sureTrades(view, orders, errors).filter(here), waiting = waitingTrades(view, orders, errors).filter(here), imposed = imposedPeace(view, orders, errors).filter(here);
  const offer = (t: WaitingTrade) => {
    const withdraw = t.proposal === undefined ? undefined : view.diplomacy.actions.find((a) => a.order.type === 'WithdrawProposal' && a.order.proposal === t.proposal)?.order;
    const queued = withdraw && heldOrder(orders, errors, (o) => sameDiplomaticAction(o, withdraw)), leaving = !!queued, them = withThe(empireTitle(view, t.team)), why = t.refused ?? queued?.refused;
    const act = (name: string, label: string, change: (all: Order[]) => Order[]) => <button type="button" className="link" aria-label={label} onClick={() => edit(change)}>{name}</button>;
    return <li key={t.key} className={`ed-offer${why ? ' refused' : ''}`}>
      <span className="ed-offer-top"><EmpireMark view={view} team={t.team} size={18} /><b>{t.title}</b>
        {!readOnly && (t.cancel ? act('Cancel', t.imposed ? `Cancel: ${t.title}` : `Cancel the offer to ${them}`, t.cancel)
          : leaving ? act('Cancel', `Keep the offer to ${them}`, (all) => all.filter((o) => !sameDiplomaticAction(o, withdraw)))
            : withdraw && act('Withdraw', `Withdraw the offer to ${them}`, (all) => queueDiplomacy(all, withdraw, view)))}</span>
      <small><Amounts text={readOnly ? watched(t.terms) : t.terms} /> {why ? null : leaving ? 'Withdrawn when you end the turn.' : t.when}</small>
      {why && <small role="alert"><Amounts text={why} /></small>}
    </li>;
  };
  return <>
    {sure.length > 0 && <section aria-label="Trades this turn" data-testid="sure-trades"><h3>Trades this turn</h3>
      <ul className="ed-list">{sure.map((t) => <li key={t.key} className={t.refused ? 'refused' : undefined}>
        <span><Icon name={t.refused ? 'ui-alert' : 'ui-check'} size={13} className="ui-mark" /> <b><Amounts text={t.text} /></b><small><Amounts text={t.refused ?? t.note} /></small></span>
        {!readOnly && (t.cancel ? <button type="button" className="link" aria-label={`Cancel: ${t.text}`} onClick={() => edit(t.cancel!)}>Cancel</button>
          : t.kind && <button type="button" className="link" aria-label={`Change the rule that ${t.rule === 'buy' ? 'buys' : 'sells'} ${t.kind}`} onClick={() => useGame.getState().set({ marketDraft: { kind: t.kind!, side: t.rule } })}>Change</button>)}
      </li>)}</ul></section>}
    {imposed.length > 0 && <section aria-label={readOnly ? 'Peace imposed' : 'Peace you impose'} data-testid="imposed-peace"><h3>{readOnly ? 'Peace imposed' : 'Peace you impose'}</h3>
      {imposed.some((t) => !t.refused) && <p className="ed-hint">It can’t be refused. Not counted in next turn’s figures.</p>}
      <ul className="ed-list">{imposed.map(offer)}</ul></section>}
    {waiting.length > 0 && <section aria-label={readOnly ? 'Offers made' : 'Offers you made'} data-testid="waiting-trades"><h3>{readOnly ? 'Offers made' : 'Offers you made'}</h3>
      {waiting.some((t) => !t.refused) && <p className="ed-hint">Not counted in next turn’s figures.</p>}
      <ul className="ed-list">{waiting.map(offer)}</ul></section>}
  </>;
}

/** The deals that run, with each empire, and when they end. */
function Deals({ view }: { view: PlayerView }) {
  const late = new Set(undeliveredTrades(view).map((t) => t.team));
  const rows = metEmpires(view).teams.map((team) => ({ team, deals: runningWith(view, team).filter((r) => r.goods) })).filter((r) => r.deals.length);
  if (!rows.length) return null;
  return <section aria-label="Deals running" data-testid="running-deals"><h3>Deals running</h3>
    <ul className="ed-list">{rows.map(({ team, deals }) => <li key={team}><button type="button" className="ed-row" onClick={() => showEmpire(team, true)}>
      <span><EmpireMark view={view} team={team} size={18} /> <b>{empireTitle(view, team)}</b>
        {deals.map((d) => <small key={d.key} className={d.gain ? 'good' : undefined}>{d.text} · {turnsLeft(d.turns!)}</small>)}
        {late.has(team) && <small className="bad">The road is blocked. Nothing arrives.</small>}</span><i aria-hidden="true">›</i>
    </button></li>)}</ul></section>;
}

/** `gain`: how much more than the market pays for the same amount, which the list's price, the cost of buying, does not tell. */
interface BestOffer { name: string; gold: number; gain: number }
/** The empire that pays most for ten of each material you have ten of, where that beats the market. */
function useBestOffers(view: PlayerView, orders: Order[], errors: OrderError[], kinds: { kind: SupplyKind; blocked?: string }[], on: boolean): Map<SupplyKind, BestOffer> {
  const client = useGame((s) => s.client), quote = useHostResourceQuotes(view, false, LOT), names = kinds.filter((k) => !k.blocked).map((k) => k.kind).join(), engine = useEngine();
  return useMemo(() => {
    const out = new Map<SupplyKind, BestOffer>();
    if (!on || !tradesFood(view) || isNoGoldPlayer(view)) return out;
    for (const kind of names ? names.split(',') as SupplyKind[] : []) {
      // No quote yet is no answer: an offer can't beat a price nobody has worked out.
      const market = marketPrice(view, kind, LOT);
      if (!market) continue;
      const row = buildResourceTradeRows(view, orders, client, 'sell', kind, 'lump', quote, LOT, errors).filter((r) => r.status === 'willing').sort((a, b) => a.gold! - b.gold!)[0];
      const gold = row ? -row.gold! : 0;
      if (row && gold > market.sell) out.set(kind, { name: empireTitle(view, row.team), gold, gain: gold - market.sell });
    }
    return out;
  }, [view, orders, errors, client, quote, names, on, engine]); // eslint-disable-line react-hooks/exhaustive-deps
}

/** One material, or Food: trade it at the market, or with an empire. */
function Good({ view, orders, errors, readOnly, good, side: side0, amount: amount0, quiet }: Turn & { good: TradeItem; side?: Side; amount?: number; quiet?: boolean }) {
  const food = good === 'Food', row = food || !hasMarket(view) ? undefined : view.market!.find((m) => m.kind === good);
  const m = !food && view.stockpiles?.some((s) => s.kind === good) ? materialRow(view, orders, errors, good) : null;
  const [now, setNow] = useState<{ side: Side; amount: number; ordered?: boolean }>({ side: side0 ?? 'buy', amount: amount0 ?? (side0 === 'sell' && m ? sellStart(freeNow(view, orders, errors, m.kind)) : tradeStep(good)) });
  const promised = m ? offered(view, orders, errors, m.kind) : 0, lacks = food || readOnly ? [] : shortFor(view, orders, errors, good), trades = !readOnly && tradesFood(view);
  const taken = m && !readOnly ? pendingSpend(view, orders, errors).buildsTake(m.kind) : 0;
  const deal = { view, orders, errors, good, side: now.side, amount: now.amount };
  // With no market to beat, the list below already has the best first.
  const lump = useEmpirePrices(deal, 'lump', trades), best = trades && row ? bestRow(lump, deal) : null;
  const live = acceptedOrders(orders, errors), hand = row && heldOrder(orders, errors, isHandOrder(row.kind)), above = row ? sellsAbove(row, live) : null, keep = row ? buyRule(row, live) : null;
  // A purchase that was refused takes no Gold.
  const fails = !!hand?.refused && hand.order.type === 'MarketBuy' && hand.order.amount === now.amount;
  // The whole price of what the form or the order buys, in place of the order it changes. Said once on the page, by the first price it is true of.
  const bestRisk = best && riskOf(deal, best.row), risk = bestRisk || readOnly || !row || fails || now.side !== 'buy' ? null : offerAtRisk(view, withoutHandOrder(live, row.kind), marketGold(deal) ?? 0, true);
  const priceMeta = row ? marketMetrics(row, view.turn) : null;
  return <>
    <Back quiet={quiet} onClick={() => useGame.getState().set({ marketDraft: null })}>All materials</Back>
    <header className="ed-title">
      <TradeIcon item={good} size={30} />
      <h3>{good}</h3>
      {(m || row) && (
        <span className="ed-title-meta">
          {m && <span>Free <b>{thousands(freeNow(view, orders, errors, m.kind))}</b> · next turn <b>{thousands(m.next)}</b></span>}
          {row && (
            <span className="ed-title-price" data-testid="market-header-price">
              <span>Buy <b>{formatMarketPrice(row.buy_price)}</b> · Sell <b>{formatMarketPrice(row.sell_price)}</b></span>
              {priceMeta && priceMeta.lastDelta !== 0 && (
                <span className={`market-delta ${priceMeta.lastDelta > 0 ? 'up' : 'down'}`}>
                  {priceMeta.lastDelta > 0 ? '▲' : '▼'} {formatMarketDelta(priceMeta.lastDelta)}
                </span>
              )}
            </span>
          )}
        </span>
      )}
    </header>
    {promised > 0 && <p className="ed-hint">{thousands(promised)} promised in offers.</p>}
    {taken > 0 && <p className="ed-hint" data-testid="builds-take">{BUILDS_TAKE} {thousands(taken)}.</p>}
    {lacks.map((l) => <p key={l.what} className="bad ed-lack">{l.what} · {l.short} {good} short</p>)}
    {row ? <section aria-label="Trade">
      <Trade key={view.turn} view={view} row={row} orders={orders} errors={errors} readOnly={readOnly} side={side0} amount={amount0} onDraft={(side, amount, ordered) => setNow({ side, amount, ordered })}
        better={best ? <Best {...deal} row={best.row} gain={best.gain} risk={bestRisk} /> : null} />
      {risk && <p className="ed-hint">{risk}</p>}
    </section> : !readOnly && <Amount good={good} turn={view.turn} side={now.side} amount={now.amount} asked={amount0 !== undefined} free={m ? freeNow(view, orders, errors, m.kind) : undefined} onChange={(side, amount) => setNow({ side, amount })} />}
    {row && now.side === 'buy' && !now.ordered && !readOnly && above !== null && <p className="ed-hint ed-sale" data-testid="buying-over-sale">You sell all {good} above {thousands(above)} every turn{hand?.order.type === 'MarketBuy' && !hand.refused ? ', but not this turn' : ''}. <button type="button" className="link" onClick={() => useGame.getState().set({ marketDraft: { kind: row.kind, side: 'sell' } })}>Change the sale</button></p>}
    {row && <MarketPriceChart view={view} row={row} />}
    {trades && <Empires {...deal} lump={lump} shown={best?.row.team ?? null} warned={!!(bestRisk || risk)} />}
    {row && !readOnly && <Standing key={now.ordered ? 'both' : now.side} side={now.ordered ? undefined : now.side} view={view} row={row} orders={orders} errors={errors} readOnly={false} />}
    {row && readOnly && keep && <p>Every turn, {good} is bought to keep at least {thousands(keep.keep)}, for up to {thousands(keep.price)} Gold each.</p>}
    {row && readOnly && above !== null && <p>Every turn, all {good} above {thousands(above)} is sold.</p>}
    {row && <LatestTrades view={view} row={row} />}
    {!food && now.side === 'buy' && <Deposits view={view} kind={good} />}
  </>;
}

/** Which way and how much, for what the market does not trade. */
function Amount({ good, turn, side, amount, asked, free, onChange }: { good: TradeItem; turn: number; side: Side; amount: number; /** Opened with this amount. */ asked: boolean; /** What there is to sell of a material. */ free?: number; onChange: (side: Side, amount: number) => void }) {
  // Until the player gives an amount, a sale starts at what there is, as at the market: chosen when the form opens, changes side or meets a new turn, never because an offer took from what is free.
  const [text, setText] = useState(String(amount)), [typed, setTyped] = useState(asked), startAt = (s: Side) => String(s === 'sell' && free !== undefined ? sellStart(free, tradeStep(good)) : tradeStep(good)), most = good === 'Food' ? MAX_DEAL_FOOD : MAX_DEAL_RESOURCE;
  const pass = (s: Side, t: string) => { setText(t); onChange(s, wholeNumber(t) ?? 0); }, opened = useRef(turn);
  useEffect(() => { if (opened.current !== turn && !typed) pass(side, startAt(side)); opened.current = turn; }, [turn]); // eslint-disable-line react-hooks/exhaustive-deps
  return <div className="market-form">
    <div className="trade-subtabs" role="group" aria-label="Buy or sell">{(['buy', 'sell'] as const).map((s) => <button type="button" key={s} className={`trade-subtab${side === s ? ' on' : ''}`} aria-pressed={side === s} onClick={() => { if (s !== side) pass(s, typed ? text : startAt(s)); }}>{s === 'buy' ? 'Buy' : 'Sell'}</button>)}</div>
    <div className="market-field"><span className="market-label">{good === 'Food' ? 'Food a turn' : 'Amount'}</span>
      <GoldStepper value={text} onChange={(t) => { setTyped(true); pass(side, t); }} max={most} step={tradeStep(good)} label={`${good} to ${side}`} resource={good === 'Food' ? undefined : good} food={good === 'Food'} /></div>
    {good === 'Food' && <p className="market-move">For {FOOD_DEAL_TURNS} turns.</p>}
  </div>;
}

interface Deal { view: PlayerView; orders: Order[]; errors: OrderError[]; good: TradeItem; side: Side; amount: number }
const validFor = ({ good, amount }: Deal) => amount >= 1 && amount <= (good === 'Food' ? MAX_DEAL_FOOD : MAX_DEAL_RESOURCE);
/** Whether the amount is more than the market trades in a turn, or costs more Gold than anyone has. */
const pastMarket = (deal: Deal): boolean => validFor(deal) && deal.good !== 'Food'
  && (deal.amount > MOST_A_TURN || (deal.side === 'buy' && marketPrice(deal.view, deal.good, deal.amount)?.buy === null));
/** What the market takes or gives for the same amount; null where it does not trade it. */
function marketGold(deal: Deal): number | null {
  const price = validFor(deal) && deal.good !== 'Food' && deal.amount <= MOST_A_TURN ? marketPrice(deal.view, deal.good, deal.amount) : null;
  return price && (deal.side === 'buy' ? price.buy : price.sell);
}
/** What each empire pays or asks for the amount, the best first. */
function useEmpirePrices(deal: Deal, mode: PaymentMode, on = true): ResourceTradeRow[] {
  const { view, orders, errors, side, good, amount } = deal, client = useGame((s) => s.client), valid = on && validFor(deal);
  const quote = useHostResourceQuotes(view, mode === 'gpt', valid ? amount : 0), engine = useEngine();
  return useMemo(() => (valid ? buildResourceTradeRows(view, orders, client, side, good, mode, quote, amount, errors) : []), [view, orders, errors, client, side, good, mode, quote, amount, valid, engine]); // eslint-disable-line react-hooks/exhaustive-deps
}
/** How much better than the market an empire's price at once is, in Gold: below 0 is worse. */
function gainOf(r: ResourceTradeRow, deal: Deal): number | null {
  const market = marketGold(deal);
  return market === null || r.status !== 'willing' || r.paymentMode !== 'lump' ? null : (deal.side === 'sell' ? -(r.gold ?? 0) - market : market - (r.gold ?? 0));
}
/** The offer to put before the market's button: the best one you can still make that beats the market, or that trades what the market can't.
 *  One already on its way stays in the empire's row. */
function bestRow(rows: ResourceTradeRow[], deal: Deal): { row: ResourceTradeRow; gain: number | null } | null {
  // Lower signed Gold is always better. The rows are in that order only once every price is in.
  const only = pastMarket(deal) ? rows.filter((r) => r.canQuickOffer).sort((a, b) => (a.gold ?? 0) - (b.gold ?? 0))[0] : undefined;
  if (only) return { row: only, gain: null };
  const [best] = rows.map((row) => ({ row, gain: gainOf(row, deal) })).filter((r) => r.gain !== null && r.gain > 0 && r.row.canQuickOffer).sort((a, b) => b.gain! - a.gain!);
  return best ?? null;
}

/** The empire whose offer was just sent or taken back: the button that replaces the one pressed takes the keyboard. */
let acted = { team: -1, at: -Infinity };
const act = (team: number, change: (orders: Order[]) => Order[]) => { acted = { team, at: performance.now() }; edit(change); };
const propose = ({ view, good, side, amount }: Deal, r: ResourceTradeRow) => {
  const { resources, food } = tradeTerms(good, side, amount);
  act(r.team, (os) => queueDiplomacy(os, withDealTerms(r.action!.order, r.gold ?? 0, r.gpt ?? 0, resources, food), view));
};
/** An offer's buttons: take it back, send it at the price shown, or change its terms on the negotiating table. */
function Acts({ deal, row: r, lead = false }: { deal: Deal; row: ResourceTradeRow; /** The page's first choice: its button is filled and names the price. */ lead?: boolean }) {
  const { view, good, side, amount } = deal, name = empireTitle(view, r.team), { resources, food } = tradeTerms(good, side, amount), gold = Math.abs(r.gold ?? 0);
  const terms = () => useGame.getState().set({ diplomacyTakeover: { mode: 'deal', team: r.team, kind: 'Trade', gold: r.status === 'willing' ? r.gold ?? 0 : 0, gpt: r.status === 'willing' ? r.gpt ?? 0 : 0, resources, ...(food ? { food } : {}) } });
  const what = `${thousands(amount)} ${good}${good === 'Food' ? ' a turn' : ''}`;
  if (r.status === 'queued') return <button ref={takeKeys} type="button" className="link" aria-label={`Cancel the offer to ${withThe(name)}`} onClick={() => act(r.team, (os) => os.filter((o) => o !== r.queuedOrder))}>Cancel</button>;
  return <>
    {r.canQuickOffer && <button ref={(b) => { if (acted.team === r.team && performance.now() - acted.at < SWAP_MS) takeKeys(b); }} type="button" className={`btn${lead ? ' primary' : ''}`} aria-label={`Offer ${withThe(name)}: ${side} ${what}. ${answerOf(r, side).text}`} onClick={() => propose(deal, r)}>
      {lead ? <Amounts text={gold ? `${side === 'sell' ? 'Ask' : 'Offer'} ${thousands(gold)} Gold` : 'Ask for it'} /> : 'Offer'}</button>}
    {r.canOpenDeal && r.status !== 'refused' && r.status !== 'no_answer' && <button type="button" className="link" aria-label={`Change the terms with ${withThe(name)}`} onClick={terms}>Change terms</button>}
  </>;
}
/** The button just pressed is gone: its Cancel takes the keyboard. */
const takeKeys = (b: HTMLButtonElement | null) => { if (b && document.activeElement === document.body) b.focus(); };
const sentLine = (r: ResourceTradeRow, view: PlayerView) => `${r.queuedOrder ? orderTitle(r.queuedOrder, view) : 'Your offer'}: sent when you end the turn.`;

/** War, Peace or Alliance, right after the empire's name. */
const Relation = ({ row }: { row: ResourceTradeRow }) => <RelationBadge kind={row.relation?.state ?? 'War'} size={13} />;

/** How much more you could buy from them, or how much Food the road carries. */
const spareLine = (r: ResourceTradeRow, { side, good, amount }: Deal, name: string) => (good === 'Food'
  ? side === 'sell' && r.ourSpare >= amount && <small>You can send up to {thousands(r.ourSpare)} Food a turn</small>
  : side === 'buy' && r.theirSpare > 0 && <small>{name} {pluralName(name) ? 'have' : 'has'} {thousands(r.theirSpare)} to sell</small>);

/** How an offer that beats the market compares with it, on the page and in the list. `gain`: null where the market can't trade that many, which only the page's larger amounts can be. */
const thanMarket = (gain: number | null, side: Side): string => (gain === null ? 'The market can’t trade this many now' : `${thousands(gain)} Gold ${side === 'sell' ? 'more' : 'less'} than the market`);

/** The offer that beats the market, before the market's own button. */
function Best({ row: r, gain, risk, ...deal }: Deal & { row: ResourceTradeRow; gain: number | null; risk: string | null }) {
  const { view, side, good, amount } = deal, name = empireTitle(view, r.team);
  return <div className="ed-best" data-testid="best-offer" data-team={r.team}>
    <span><EmpireMark view={view} team={r.team} size={22} />
      <b>{name}</b> <Relation row={r} /> <b><Amounts text={`${side === 'sell' ? verbFor(name, 'pay') : verbFor(name, 'ask')} ${thousands(Math.abs(r.gold ?? 0))} Gold`} /></b> for {thousands(amount)} {good}
          <small className="good">{thanMarket(gain, side)}</small>
          {spareLine(r, deal, name)}
          {r.replaces && <small>{r.replaces}.</small>}
          {risk && <small>{risk}</small>}</span>
    <Acts deal={deal} row={r} lead />
  </div>;
}

/** An offer, made or not yet, beside an earlier one with too little Gold for both. */
const riskOf = ({ view, orders, errors }: Deal, r: ResourceTradeRow): string | null =>
  (r.canQuickOffer || (r.status === 'queued' && !refusalOf(orders, errors, r.queuedOrder)) ? offerAtRisk(view, withoutOrdersTo(view, acceptedOrders(orders, errors), r.team), r.gold ?? 0) : null);

/** What each empire pays or asks for the same amount, the best first, next to the market's price. `lump`: the prices at once. `shown`: the empire that stands above the market. `warned`: the page already says an offer may lapse. */
function Empires({ shown, lump, warned, ...deal }: Deal & { lump: ResourceTradeRow[]; shown: number | null; warned: boolean }) {
  const { view, orders, errors, good, side } = deal, [mode, setMode] = useState<PaymentMode>('lump'), valid = validFor(deal);
  const each = useEmpirePrices(deal, 'gpt', mode === 'gpt'), all = mode === 'gpt' ? each : lump, rows = mode === 'lump' ? all.filter((r) => r.team !== shown) : all;
  const idle = rows.filter(nothingToDo), active = rows.filter((r) => !nothingToDo(r));
  // Willing lump-sum offers that lose to the world market fold away unless already queued or refused, so bad deals don't clutter the trade screen (#5361).
  const isWorse = (r: ResourceTradeRow) => {
    if (mode !== 'lump' || r.status !== 'willing' || r.queuedOrder) return false;
    const more = gainOf(r, deal);
    return more !== null && more < 0;
  };
  const worse = active.filter(isWorse), able = active.filter((r) => !isWorse(r));
  const risky = warned ? undefined : [...able, ...worse].find((r) => riskOf(deal, r));
  // Too little of it free is one reason for all of them: say that, not that nobody buys.
  const short = side === 'sell' && !active.length && rows.length > 0 && rows.every((r) => r.ourSpare < deal.amount && r.reason === rows[0]!.reason) ? rows[0]!.reason : null;
  const line = (r: ResourceTradeRow) => {
    const name = empireTitle(view, r.team), said = answerOf(r, side), mine = r.queuedOrder, refused = refusalOf(orders, errors, mine);
    const more = gainOf(r, deal);
    const road = r.reason === ROAD_REQUIRED ? nearestTeamCityHex(view, r.team) : null;
    return <li key={r.team} data-testid="empire-price" data-team={r.team} data-status={r.status}>
      <span><EmpireMark view={view} team={r.team} size={18} /> <b>{name}</b> <Relation row={r} />
        {/* Refused, this very offer has its reason and its Cancel, and nothing that says it goes. */}
        {!(refused && r.status === 'queued') && <>
          <small className={said.strong ? 'strong' : undefined}><Amounts text={said.text} /></small>
          {more !== null && <small className={more > 0 ? 'good' : undefined}>{more > 0 ? `${thousands(more)} Gold better than the market` : more < 0 ? `${thousands(-more)} Gold worse than the market` : 'The same as the market'}</small>}
          {!refused && spareLine(r, deal, name)}
          {r.queuedQuantity !== null && !refused && <small><Icon name="ui-check" size={12} className="ui-mark" /> {sentLine(r, view)}</small>}
          {r.replaces && r.status === 'willing' && <small>{r.replaces}.</small>}
          {r === risky && <small>{riskOf(deal, r)}</small>}
        </>}
        {refused && <small className="bad" role="alert">{r.status !== 'queued' && `${orderTitle(mine!, view)}: `}{refused}</small>}</span>
      <span className="ed-acts">
        <Acts deal={deal} row={r} />
        {refused && r.status !== 'queued' && <button type="button" className="link" aria-label={`Cancel: ${orderTitle(mine!, view)}`} onClick={() => act(r.team, (os) => os.filter((o) => o !== mine))}>Cancel</button>}
        {road && <button type="button" className="link" aria-label={`Show ${withThe(name)} on the map`} onClick={() => useGame.getState().jumpTo(road, true)}>Show on map</button>}
      </span>
    </li>;
  };
  const worseSummary = `${worse.length === 1 ? '1 empire' : `${worse.length} empires`} ${side === 'sell' ? (worse.length === 1 ? 'pays' : 'pay') + ' less' : (worse.length === 1 ? 'asks' : 'ask') + ' more'} than the market`;
  return <section aria-label="Trade with an empire" className="ed-empires" data-testid="trade-empires">
    <h4>Direct trade offers{shown !== null && mode === 'lump' ? ' (other empires)' : ''}</h4>
    {valid && rows.length > 0 && <p className="ed-hint">Send a diplomatic offer over a road. Empires answer in 1–3 turns.</p>}
    {valid && !isNoGoldPlayer(view) && <div className="ed-pay" role="group" aria-label="Payment">
      {(['lump', 'gpt'] as const).map((m) => <button key={m} type="button" aria-pressed={mode === m} onClick={() => setMode(m)}>{m === 'lump' ? 'Gold at once' : `Gold a turn, ${GPT_DEAL_TURNS} turns`}</button>)}</div>}
    {valid && mode === 'gpt' && side === 'buy' && !isNoGoldPlayer(view) && <p className="ed-hint">You can promise up to {thousands(freeGpt(view, acceptedOrders(orders, errors)))} Gold a turn.</p>}
    {!valid ? <p className="muted">Enter an amount to see what they say.</p> : !rows.length ? <p className="muted">{side === 'buy' ? `No${shown !== null ? ' other' : ''} empire you have met has ${good} to sell.` : `No${shown !== null ? ' other' : ''} empire you have met can buy ${good}.`}</p>
      : short ? <p className="muted"><Amounts text={short} /></p> : <>
        {able.length > 0 ? <ul className="ed-list">{able.map(line)}</ul>
          : !worse.length && <p className="muted">{side === 'buy' ? `No${shown !== null ? ' other' : ''} empire sells you ${good} right now.` : `No${shown !== null ? ' other' : ''} empire buys your ${good} right now.`}</p>}
        {worse.length > 0 && <details className="ed-more" data-testid="worse-than-market"><summary>{worseSummary}</summary><ul className="ed-list">{worse.map(line)}</ul></details>}
        {idle.length > 0 && <details className="ed-more"><summary>{idle.length === 1 ? '1 empire' : `${idle.length} empires`} can’t trade this now</summary><ul className="ed-list">{idle.map(line)}</ul></details>}</>}
  </section>;
}

/** No price, no answer on its way and no terms to change: only the reason. */
const nothingToDo = (r: ResourceTradeRow) => r.status !== 'queued' && !r.canQuickOffer && r.reason !== ASKING_FOR_PRICE && (!r.canOpenDeal || r.status === 'refused' || r.status === 'no_answer');

function answerOf(r: ResourceTradeRow, side: Side): { text: string; strong?: boolean } {
  if (r.status === 'queued') return { text: 'Your offer is ready.' };
  if (r.status === 'unaffordable' && r.gold) return { text: `Asks ${thousands(r.gold)} Gold. ${r.reason}` };
  if (r.noGold) return { text: `${r.noGold === 'you' ? 'You' : 'They'} use no Gold. Change the terms to trade goods instead.` };
  if (r.reason) return { text: r.reason === ASKING_FOR_PRICE || /[.!?]$/.test(r.reason) ? r.reason : `${r.reason}.` };
  const n = Math.abs((r.paymentMode === 'gpt' ? r.gpt : r.gold) ?? 0), unit = r.paymentMode === 'gpt' ? ` a turn, ${gptTotal(r.gpt ?? 0)}` : '';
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
