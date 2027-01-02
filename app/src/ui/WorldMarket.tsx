// The world market's parts on a material's page in the Trade section (#4202, #4641, #4768; `map/EmpireTrade.tsx`): buy or sell it by hand,
// the rules that run every turn, its price, and who traded what. The price shown is the price paid, and every order is filled.
import { useEffect, useState, type ReactNode } from 'react';
import { empireOfPlayer } from '../empires';
import { buyRule, goldFor, handOrder, isHandOrder, MAX_KEPT, MOST_A_TURN, refusedRules, rulePurchases, ruleSale, sellAbove, sellable, sellsAbove, setBuyRule, setHandOrder, setSellAbove, standingQuote, tradeQuote, withoutHandOrder, type HandOrder } from '../market';
import { formatMarketDelta, formatMarketPrice, marketMetrics } from '../marketHistory';
import { acceptedOrders, heldOrder } from '../orders';
import { upperFirst } from '../plural';
import { withThe } from '../resources';
import { thousands } from '../score';
import { isReadOnlyObserver, useGame } from '../store';
import type { BuyRule, MarketNews, MarketView, Order, OrderError, PlayerView, SupplyKind } from '../types';
import { Amounts } from './Amounts';
import { Icon } from './bits';
import { GoldStepper } from './GoldStepper';
import { saleStopsBuilds } from './forecastWarnings';
import { SupplyIcon } from './SupplyChips';
import './WorldMarket.css';

export type Side = 'buy' | 'sell';
/** Hundredths of Gold as the player reads them: "4.6", "12". */
const price = formatMarketPrice;
/** The price once `net` more of it is bought. */
const priceAfter = (row: MarketView, net: number): number => tradeQuote({ kind: row.kind, q: row.q + net }, 1)?.price ?? row.buy_price;
/** An order by hand in words: "Buying 10", or "Can’t buy 10" when it is refused. */
const handText = (order: HandOrder, refused: unknown): string =>
  `${order.type === 'MarketBuy' ? (refused ? 'Can’t buy' : 'Buying') : refused ? 'Can’t sell' : 'Selling'} ${order.amount}`;
export const wholeNumber = (text: string): number | null => (/^\d+$/.test(text.trim()) ? Number(text) : null);

const turnName = (view: PlayerView, turn: number) => (turn === view.turn - 1 ? 'Last turn' : `Turn ${turn}`);
/** What a turn's trades did to the price of a material, and who made them, the largest first. `watching`: nobody is "you". */
function told(view: PlayerView, kind: SupplyKind, n: MarketNews, watching: boolean): { price: string; trades: string } {
  const from = price(n.from), to = price(n.to), direction = n.to > n.from ? 'rose' : 'fell';
  const name = (id: number | null) => (id === null ? watching ? 'An empire not met yet' : 'An empire you have not met' : id === view.me && !watching ? 'You' : upperFirst(withThe(empireOfPlayer(view, id))));
  return {
    price: n.from === n.to ? `${kind} still costs ${to} Gold.` : from === to ? `${kind} ${direction} slightly, to ${to} Gold.` : `${kind} ${direction} from ${from} to ${to} Gold.`,
    trades: [...n.trades].sort((a, b) => Math.abs(b[1]) - Math.abs(a[1])).map(([id, amount]) => `${name(id)} ${amount > 0 ? 'bought' : 'sold'} ${Math.abs(amount)}.`).join(' '),
  };
}

/** Who traded what, and what it did to the price: newest turn first, and the largest trades first within one. */
export function News({ view, rows }: { view: PlayerView; rows: readonly MarketView[] }) {
  const watching = useGame(isReadOnlyObserver);
  const all = rows.flatMap((row) => (row.news ?? []).map((n) => ({ n, kind: row.kind, units: n.trades.reduce((sum, [, amount]) => sum + Math.abs(amount), 0) })));
  const turns = [...new Set(all.map(({ n }) => n.turn))].sort((a, b) => b - a);
  return <div className="market-news" data-testid="market-news">
    {!turns.length && <p className="market-none">Nobody has traded at the world market lately.</p>}
    {turns.map((turn) => <section key={turn}>
      <h3>{turnName(view, turn)}</h3>
      <ul>{all.filter(({ n }) => n.turn === turn).sort((a, b) => b.units - a.units).map(({ n, kind }) => {
        const line = told(view, kind, n, watching);
        const diff = n.to - n.from;
        return <li key={kind}><SupplyIcon resource={kind} size={24} /><div><div className="market-news-head"><strong>{line.price}</strong>{diff !== 0 && <span className={`market-delta ${diff > 0 ? 'up' : 'down'}`}>{diff > 0 ? '▲' : '▼'} {formatMarketDelta(diff)}</span>}</div><p>{line.trades}</p></div></li>;
      })}</ul>
    </section>)}
  </div>;
}

/** The last turns a material was traded in, on its own page. */
export function LatestTrades({ view, row }: { view: PlayerView; row: MarketView }) {
  const watching = useGame(isReadOnlyObserver);
  if (!row.news?.length) return null;
  return <section className="market-latest" aria-label="Latest trades" data-testid="market-latest"><h4>Latest trades</h4>
    {row.news.slice(0, LATEST).map((n) => { const line = told(view, row.kind, n, watching); return <p key={n.turn}><b>{turnName(view, n.turn)}.</b> {line.price} {line.trades}</p>; })}
  </section>;
}
const LATEST = 3;

/** A number for each time something asks for the market's form: asked again, the form opens as asked, whatever the player chose in it since. */
export const requestKey = (draft: object | null): number => {
  if (!draft) return 0;
  if (!requests.has(draft)) requests.set(draft, ++asked);
  return requests.get(draft)!;
};
const requests = new WeakMap<object, number>();
let asked = 0;

/** What a sale starts at: ten, or all you have free when that is less. */
export const sellStart = (free: number, step = 10) => Math.max(1, Math.min(step, free));

/** Buy or sell the material by hand: the form, or the order once it is given, with what the empires pay for the same trade (`onDraft`). */
export function Trade({ view, row, orders, errors, readOnly, side: side0, amount: amount0, onDraft, better }: {
  view: PlayerView; row: MarketView; orders: Order[]; errors: OrderError[]; readOnly: boolean; side?: Side; amount?: number; /** `ordered`: it is an order already given, not the form. */ onDraft: (side: Side, amount: number, ordered: boolean) => void;
  /** An offer that beats the market for this amount, shown before the market's own button, which is then quiet. Null while there is none. */ better: ReactNode;
}) {
  const { kind } = row, title = <h4>World market</h4>;
  const hand = heldOrder(orders, errors, isHandOrder(kind)), order = hand?.order, refusal = hand?.refused;
  const placed: Side | null = !order ? null : order.type === 'MarketSell' ? 'sell' : 'buy';
  // Opened with an amount to trade, or to do the opposite of the order: the form, even over an order.
  const other = !!side0 && !!placed && side0 !== placed;
  const [editing, setEditing] = useState(amount0 !== undefined || other);
  const [side, setSide] = useState<Side>(side0 ?? placed ?? 'buy');
  const free = sellable(view, orders, errors, row);
  // Until the player gives an amount: what the order has, or ten, or all there is to sell. Chosen once, when the form opens or changes side: an offer takes from what is free, and must not change the amount it was made for.
  const startAt = (s: Side) => String(order && s === placed ? order.amount : s === 'sell' ? sellStart(free) : 10);
  const [amountText, setText] = useState(() => (amount0 === undefined ? startAt(side) : String(amount0)));
  const [typed, setTyped] = useState(amount0 !== undefined);
  const setAmount = (text: string) => { setText(text); setTyped(true); };
  const turnTo = (s: Side) => { if (s !== side && !typed) setText(startAt(s)); setSide(s); };
  const edit = (change: (orders: Order[]) => Order[]) => useGame.getState().editOrders(change);
  const live = acceptedOrders(orders, errors);
  const shown = order && !editing ? order.amount : wholeNumber(amountText) ?? 0, shownSide = order && !editing ? placed! : side;
  const ordered = !!order && !editing;
  useEffect(() => { onDraft(shownSide, shown, ordered); }, [shownSide, shown, ordered]); // eslint-disable-line react-hooks/exhaustive-deps

  if (order && !editing) {
    const buying = order.type === 'MarketBuy', quote = tradeQuote(row, order.amount), gold = quote && (buying ? quote.cost : quote.receipt);
    return <div className={`market-ordered${refusal ? ' short' : ''}`} data-testid="market-ordered">
      {better}{title}
      <p><Icon name={refusal ? 'ui-alert' : 'ui-check'} size={14} className="ui-mark" /> <strong><Amounts text={`${handText(order, refusal)} ${kind}${gold === null ? '' : ` for ${thousands(gold)} Gold`}`} /></strong></p>
      {refusal && <p className="market-refused" role="alert"><Amounts text={refusal} /></p>}
      {!refusal && <Arrives side={buying ? 'buy' : 'sell'} />}
      {!readOnly && <div className="market-actions">
        <button type="button" className="btn" onClick={() => {
          setSide(placed!);
          setText(String(order.amount));
          setEditing(true);
        }}>Change</button>
        <button type="button" className="btn quiet" onClick={() => edit((os) => withoutHandOrder(os, kind))}>Cancel order</button>
      </div>}
    </div>;
  }
  if (readOnly) return null;

  const most = side === 'sell' ? Math.min(free, MOST_A_TURN) : MOST_A_TURN;
  const amount = wholeNumber(amountText);
  const quote = amount !== null && amount >= 1 && amount <= MOST_A_TURN ? tradeQuote(row, amount) : null;
  const next: HandOrder | null = !quote ? null : { type: side === 'sell' ? 'MarketSell' : 'MarketBuy', kind, amount: amount! };
  const gold = goldFor(view, live, kind);
  const total = quote && (side === 'buy' ? quote.cost : quote.receipt);
  // The rule sells beside a sale by hand, and rests while you buy.
  const above = sellsAbove(row, live);
  const byRule = quote && side === 'sell' && above !== null ? standingQuote(row, free, amount!, above)?.sold ?? 0 : 0;
  const why = amount === null || amount < 1 || amount > MOST_A_TURN ? `You can ${side} 1 to ${MOST_A_TURN} ${kind} a turn.`
    : side === 'sell' ? (amount > free ? `You have ${thousands(free)} ${kind} free to sell.` : null)
      : quote && (quote.cost === null || quote.cost > gold) ? `${amount} ${kind} costs ${quote.cost === null ? 'more Gold than anyone has' : `${thousands(quote.cost)} Gold`}. You have ${thousands(gold)} free.` : null;
  const stops = side === 'sell' && next && !why ? saleStopsBuilds(view, live, next) : null;
  const send = () => {
    if (!next || why) return;
    edit((os) => setHandOrder(os, next));
    setEditing(false);
    // The amount it was opened with is ordered: next turn starts from a fresh ticket.
    if (amount0 !== undefined) useGame.getState().set({ marketDraft: { kind } });
  };
  // Return in the amount gives the order of the filled button. With a better offer above, that is not the market's.
  return <form className="market-form" data-testid="market-form" onSubmit={(e) => { e.preventDefault(); if (!better) send(); }}>
    <div className="trade-subtabs" role="group" aria-label="Buy or sell">
      {(['buy', 'sell'] as const).map((s) => <button type="button" key={s} className={`trade-subtab${side === s ? ' on' : ''}`} data-side={s} aria-pressed={side === s}
        onClick={() => turnTo(s)}>{s === 'buy' ? 'Buy' : 'Sell'}</button>)}
    </div>
    <div className="market-field">
      <span className="market-label">Amount</span>
      <GoldStepper value={amountText} onChange={setAmount} grouped max={Math.max(1, most)} label={`${kind} to ${side}`} resource={kind} />
      {most > 0 && amount !== most && <button type="button" className="link" onClick={() => setAmount(String(most))}>{side === 'sell' && free <= MOST_A_TURN ? `All ${free} free` : `${side === 'buy' ? 'Buy' : 'Sell'} ${MOST_A_TURN}, the most a turn`}</button>}
    </div>
    {better}{title}
    {why ? <p className="market-refused" role="alert"><Icon name="ui-alert" size={14} className="ui-mark" /> <Amounts text={why} /></p>
      : quote && <p className="market-move">{side === 'buy' ? 'Buying raises' : 'Selling lowers'} the price: next turn {kind} costs {price(priceAfter(row, side === 'buy' ? amount! : -amount! - byRule))} Gold, if nobody else trades it.</p>}
    {stops && <p className="market-stops" data-testid="market-stops"><Amounts text={stops} /></p>}
    {order && side !== placed && <p className="market-replaces" data-testid="market-replaces"><Amounts text={`This replaces your order to ${placed} ${order.amount} ${kind}.`} /></p>}
    {order && <Arrives side={side} />}
    <div className="market-actions">
      <button type={better ? 'button' : 'submit'} className={`btn${better ? '' : ' primary'}`} onClick={better ? send : undefined} data-testid="market-order" data-side={side} disabled={!next || !!why}>
        <Amounts text={`${side === 'sell' ? 'Sell' : 'Buy'} ${next ? `${amount} ` : ''}${kind}${next && total !== null ? ` for ${thousands(total)} Gold` : ''}`} />
      </button>
      {order && <button type="button" className="btn quiet" onClick={() => setEditing(false)}>Keep the old order</button>}
      {!order && <Arrives side={side} />}
    </div>
  </form>;
}

const Arrives = ({ side }: { side: Side }) => <p className="market-arrives">{side === 'buy' ? 'Arrives next turn, even if no empire sells any.' : 'The Gold arrives next turn.'}</p>;

interface Mark { text: string; bad?: boolean }
/** What its row says of a material in the list: the order by hand, and each standing rule. What was refused is in red, and a rule refused this turn leaves the one before it in force. */
export const rowMarks = (row: MarketView, orders: readonly Order[], errors: readonly OrderError[]): Mark[] => {
  const live = acceptedOrders(orders, errors), hand = heldOrder(orders, errors, isHandOrder(row.kind)), keep = buyRule(row, live), above = sellsAbove(row, live);
  const refused = (type: Order['type']) => refusedRules(orders, errors, row.kind).filter((r) => r.order.type === type).map(({ text }) => ({ text, bad: true }));
  return [
    ...(hand ? [{ text: handText(hand.order, hand.refused), bad: !!hand.refused }] : []),
    ...refused('SetStandingBuy'),
    ...(keep ? [{ text: `Keeps at least ${thousands(keep.keep)}` }] : []),
    ...refused('SetSellAbove'),
    ...(above !== null ? [{ text: `Sells above ${thousands(above)}` }] : []),
  ];
};

/** What one costs, with a coloured arrow and Gold change when last turn's trades moved it, or a neutral label vs normal when quiet. */
export function Price({ row, turn }: { row: MarketView; turn: number }) {
  const m = marketMetrics(row, turn), moved = m.lastDelta;
  const vsNormal = moved === 0 && m.vsBasePct !== null && m.vsBasePct !== 0
    ? { short: `${Math.abs(m.vsBasePct)}% ${m.vsBasePct > 0 ? 'over' : 'under'}`, full: `${Math.abs(m.vsBasePct)}% ${m.vsBasePct > 0 ? 'above' : 'below'} normal` }
    : null;
  return <span className="market-price-cell">
    <span className="market-price-main">
      {moved !== 0 && <span className={`market-moved ${moved > 0 ? 'up' : 'down'}`} role="img" aria-label={moved > 0 ? 'Rose last turn' : 'Fell last turn'}>{moved > 0 ? '▲' : '▼'}</span>}
      {price(row.buy_price)}
    </span>
    {moved !== 0
      ? <small className={`market-delta ${moved > 0 ? 'up' : 'down'}`}>{formatMarketDelta(moved)}</small>
      : vsNormal && <small className="market-vs-normal" aria-label={vsNormal.full}>{vsNormal.short}</small>}
  </span>;
}

/** The rules that trade the material every turn, apart from the order above. `side`: only the one that trades that way; without it, both. */
export function Standing({ view, row, orders, errors, readOnly, side }: { view: PlayerView; row: MarketView; orders: Order[]; errors: OrderError[]; readOnly: boolean; side?: Side }) {
  const { kind } = row;
  // A refused order neither trades nor pauses a rule.
  const order = handOrder(acceptedOrders(orders, errors), kind);
  const edit = (change: (orders: Order[]) => Order[]) => useGame.getState().editOrders(change);
  const refused = (type: 'SetSellAbove' | 'SetStandingBuy') => heldOrder(orders, errors, (o) => o.type === type && o.kind === kind)?.refused;
  return <section className="market-standing" data-testid="market-standing">
    <h4>Every turn</h4>
    {side !== 'sell' && <KeepRule {...{ view, row, orders, errors, readOnly, order, edit }} refusal={refused('SetStandingBuy')} />}
    {side !== 'buy' && <SellRule {...{ view, row, orders, errors, readOnly, order, edit }} refusal={refused('SetSellAbove')} />}
  </section>;
}

interface RuleProps {
  view: PlayerView; row: MarketView; orders: Order[]; errors: OrderError[]; readOnly: boolean;
  order: HandOrder | undefined; refusal: string | undefined; edit: (change: (orders: Order[]) => Order[]) => void;
}
const RuleLine = ({ refusal, text, testid }: { refusal: string | undefined; text: string | null; testid: string }) => refusal
  ? <p className="market-refused" role="alert"><Amounts text={refusal} /></p>
  : text ? <p data-testid={testid}><Amounts text={text} /></p> : null;

/** "At least 100 Coal, for up to 8 Gold each": buys what is missing while the price allows. */
function KeepRule({ view, row, orders, errors, readOnly, order, refusal, edit }: RuleProps) {
  const { kind } = row;
  const rule = buyRule(row, orders);
  // A first limit that buys today and leaves room for the price to rise a little.
  const start: BuyRule = rule ?? { keep: 50, price: Math.ceil((row.buy_price * 1.2) / 100) };
  const [keepText, setKeep] = useState(String(start.keep));
  const [priceText, setPrice] = useState(String(start.price));
  const read = (keep: string, each: string): BuyRule | null => {
    const k = wholeNumber(keep), p = wholeNumber(each);
    return k && p && k <= MAX_KEPT && p <= MAX_KEPT ? { keep: k, price: p } : null;
  };
  const set = (next: BuyRule | null) => edit((os) => setBuyRule(os, row, next));
  const change = (keep: string, each: string) => {
    setKeep(keep);
    setPrice(each);
    const next = read(keep, each);
    if (next) set(next);
  };
  const tidy = () => { if (!read(keepText, priceText)) { setKeep(String(start.keep)); setPrice(String(start.price)); } };
  const now = rule && !refusal ? rulePurchases(view, orders, errors).get(kind) : undefined;
  const one = now && now.one !== null ? `1 ${kind} costs ${thousands(now.one)} Gold` : `${kind} costs more Gold than anyone has`;
  const text = !rule ? null : order ? `Paused this turn, because you are trading ${kind} by hand.`
    : !now ? null : now.missing === 0 ? 'You have enough.'
      : now.bought > 0 ? `This turn: ${now.bought} ${kind} for ${thousands(now.gold)} Gold.`
        : now.one === null || now.one > rule.price ? `Waiting: ${one}, above your limit.`
          : now.interest ? 'Paused to protect your interest while you offer Gold each turn.'
            : now.spare === 0 ? now.reserve ? `Waiting: you need ${thousands(now.reserve)} Gold for upkeep and payments.` : 'Waiting: you have no Gold to spare.' : `Waiting: ${one}, and you have ${thousands(now.spare)} to spare.`;
  return <div className="market-rule" data-testid="market-keep">
    <label><input type="checkbox" checked={!!rule} disabled={readOnly} onChange={(e) => { set(e.target.checked ? read(keepText, priceText) ?? start : null); bringOut(e.target); }} /> Keep a stock</label>
    {rule && <div className="market-field market-limit">
      <span>At least</span>
      {readOnly ? <strong>{thousands(rule.keep)}</strong>
        : <GoldStepper value={keepText} onChange={(v) => change(v, priceText)} onBlur={tidy} max={MAX_KEPT} label={`Keep at least this much ${kind}`} resource={kind} grouped />}
      <span className="market-pair">for up to {readOnly ? <strong>{thousands(rule.price)}</strong>
        : <GoldStepper value={priceText} onChange={(v) => change(keepText, v)} onBlur={tidy} step={1} max={MAX_KEPT} label={`Most Gold for one ${kind}`} grouped />} each</span>
    </div>}
    <RuleLine refusal={refusal} text={text} testid="market-keep-forecast" />
  </div>;
}

/** A rule just switched on grows by its amounts and its forecast, which could be below the fold. */
const bringOut = (box: HTMLElement) => { requestAnimationFrame(() => box.closest('.market-rule')?.scrollIntoView?.({ block: 'nearest' })); };

/** "All above 50": sells a surplus. */
function SellRule({ view, row, orders, errors, readOnly, order, refusal, edit }: RuleProps) {
  const { kind } = row;
  const above = sellAbove(row, orders);
  const [text, setText] = useState(String(above ?? 50));
  const set = (n: number | null) => edit((os) => setSellAbove(os, row, n));
  const typed = wholeNumber(text);
  const change = (value: string) => {
    setText(value);
    const n = wholeNumber(value);
    if (n !== null && n <= MAX_KEPT) set(n);
  };
  const byHand = order?.type === 'MarketSell' ? order.amount : 0;
  const quote = above === null ? null : ruleSale(view, orders, errors, row);
  const left = quote ? quote.offered - quote.sold : 0;
  const keep = buyRule(row, acceptedOrders(orders, errors))?.keep ?? 0;
  const kept = above !== null && keep > above ? `Sells only above ${thousands(keep)}, the amount you keep.` : '';
  const forecast = above === null ? null : order?.type === 'MarketBuy' ? `Paused this turn, because you are buying ${kind}.`
    : !quote ? null : quote.offered === 0 ? kept || 'Nothing to sell this turn.'
      : byHand === MOST_A_TURN ? `Sells nothing more this turn: ${MOST_A_TURN} is the most you can sell in a turn.`
        : quote.sold === 0 ? `Sells nothing this turn: ${kind} sells for less than 1 Gold each.`
          : `This turn: ${thousands(quote.sold)} ${kind} for ${thousands(quote.gold)} Gold.${left && byHand + quote.sold === MOST_A_TURN ? ` ${MOST_A_TURN} is the most you can sell in a turn.` : left ? ` You keep the other ${thousands(left)}, because ${left === 1 ? 'it' : 'they'} would sell for less than 1 Gold${left === 1 ? '' : ' each'}.` : ''}${kept && ` ${kept}`}`;
  return <div className="market-rule" data-testid="market-sell">
    <label><input type="checkbox" checked={above !== null} disabled={readOnly}
      onChange={(e) => { set(e.target.checked ? typed !== null && typed <= MAX_KEPT ? typed : 50 : null); bringOut(e.target); }} /> Sell extra</label>
    {above !== null && <div className="market-field market-limit">
      <span>All above</span>
      {readOnly ? <strong>{thousands(above)}</strong>
        : <GoldStepper value={text} onChange={change} onBlur={() => { if (typed === null) setText(String(above)); }} min={0} max={MAX_KEPT} label={`Sell ${kind} above`} resource={kind} grouped />}
    </div>}
    <RuleLine refusal={refusal} text={forecast} testid="market-standing-forecast" />
  </div>;
}
