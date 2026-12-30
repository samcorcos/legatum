// The world market tab of Diplomacy (#4202): every material's price on the left, and one ticket on the right to buy or
// sell the chosen one. A purchase may be filled in part, so the ticket says before ordering what the limit does.
import { useEffect, useState } from 'react';
import { isNoGoldPlayer } from '../data';
import { goldFor, handOrder, MAX_TRADE, priceText, sellAbove, sellable, setHandOrder, setSellAbove, standingQuote, suggestedLimit, tradeQuote, withoutHandOrder, type HandOrder } from '../market';
import { worksUse } from '../reserves';
import { thousands } from '../score';
import { freeStock } from '../stockpile';
import { isReadOnlyObserver, useGame } from '../store';
import { YIELD_COLORS } from '../theme';
import type { MarketView, Order, OrderError, PlayerView, SupplyKind } from '../types';
import { loadWasmModule } from '../wasmClient';
import { Amounts } from './Amounts';
import { Icon } from './bits';
import { GoldStepper } from './GoldStepper';
import { pendingSpend } from './productionPurchases';
import { SupplyIcon } from './SupplyChips';
import './WorldMarket.css';

type Side = 'buy' | 'sell';
const wholeNumber = (text: string): number | null => (/^\d+$/.test(text.trim()) ? Number(text) : null);

export function WorldMarket({ view, orders, errors }: { view: PlayerView; orders: Order[]; errors: OrderError[] }) {
  const draft = useGame((s) => s.marketDraft);
  const readOnly = useGame(isReadOnlyObserver) || view.finished;
  // Prices for an amount come from the engine, which an online game can still be loading.
  const [, loaded] = useState(0);
  useEffect(() => {
    let live = true;
    void loadWasmModule().then(() => { if (live) loaded((n) => n + 1); }, () => undefined);
    return () => { live = false; };
  }, []);
  if (isNoGoldPlayer(view)) return <p className="market-none">The Inca use no Gold, so they can’t use the world market. Trade materials with other empires in deals.</p>;
  const rows = view.market ?? [];
  const open = rows.filter((r) => !r.blocked);
  const chosen = open.find((r) => r.kind === draft?.kind) ?? open[0];
  const stock = pendingSpend(view, orders, errors).stock;
  const pick = (kind: SupplyKind) => useGame.getState().set({ marketDraft: { kind } });
  return <div className="market" data-testid="world-market">
    <table className="market-list">
      <caption className="sr-only">World market prices in Gold</caption>
      <thead><tr><th scope="col">Material</th><th scope="col">Free</th><th scope="col">Buy at <Icon name="yield-gold" size={12} color={YIELD_COLORS.gold} /></th><th scope="col">Sell at <Icon name="yield-gold" size={12} color={YIELD_COLORS.gold} /></th></tr></thead>
      <tbody>{rows.map((row) => {
        if (row.blocked) return <tr key={row.kind} className="market-closed" data-testid={`market-row-${row.kind}`}>
          <th scope="row"><span className="market-name"><SupplyIcon resource={row.kind} size={24} />{row.kind}</span></th>
          <td colSpan={3}>{row.blocked}</td>
        </tr>;
        const held = stock.find((s) => s.kind === row.kind);
        const order = handOrder(orders, row.kind);
        const rule = sellAbove(row, orders);
        const mark = order ? `${order.type === 'MarketBuy' ? 'Buying' : 'Selling'} ${thousands(order.amount)}` : rule !== null ? `Sells above ${thousands(rule)}` : null;
        return <tr key={row.kind} className={row === chosen ? 'on' : undefined} data-testid={`market-row-${row.kind}`} onClick={() => pick(row.kind)}>
          <th scope="row"><button type="button" className="market-name" aria-pressed={row === chosen}>
            <SupplyIcon resource={row.kind} size={24} /><span>{row.kind}{mark && <small>{mark}</small>}</span>
          </button></th>
          <td>{thousands(held ? Math.max(0, freeStock(held)) : 0)}</td>
          <td>{priceText(row.buy_price)}</td>
          <td>{priceText(row.sell_price)}</td>
        </tr>;
      })}</tbody>
    </table>
    {chosen ? <section className="market-ticket" aria-label={chosen.kind}>
      <h3><SupplyIcon resource={chosen.kind} size={32} />{chosen.kind}</h3>
      <Trade key={`${view.turn}-${chosen.kind}-${draft?.side ?? ''}-${draft?.amount ?? ''}`} view={view} row={chosen} orders={orders} errors={errors} readOnly={readOnly}
        side={draft?.kind === chosen.kind ? draft.side : undefined} amount={draft?.kind === chosen.kind ? draft.amount : undefined} />
      <Standing key={chosen.kind} view={view} row={chosen} orders={orders} errors={errors} readOnly={readOnly} />
    </section> : <p className="market-none">You can trade a material here once you know the technology for it.</p>}
  </div>;
}

/** Buy or sell the material by hand: the form, or the order once it is given. */
function Trade({ view, row, orders, errors, readOnly, side: side0, amount: amount0 }: {
  view: PlayerView; row: MarketView; orders: Order[]; errors: OrderError[]; readOnly: boolean; side?: Side; amount?: number;
}) {
  const { kind } = row;
  const order = handOrder(orders, kind);
  // Opened from the turn report with an amount: the form, even over an order.
  const [editing, setEditing] = useState(amount0 !== undefined);
  const [side, setSide] = useState<Side>(side0 ?? (order?.type === 'MarketSell' ? 'sell' : 'buy'));
  const [amountText, setAmount] = useState(String(amount0 ?? order?.amount ?? 10));
  // The limit follows the price until the player sets one: "all" keeps it at all the free Gold.
  const [limitText, setLimit] = useState<string | 'all' | null>(order?.type === 'MarketBuy' ? String(order.max_gold) : null);
  const edit = (change: (orders: Order[]) => Order[]) => useGame.getState().editOrders(change);
  const refusal = order && errors.find((e) => orders[e.index] === order)?.message;

  if (order && !editing) return <div className="market-ordered" data-testid="market-ordered">
    <p><Icon name={refusal ? 'ui-alert' : 'ui-check'} size={14} className="ui-mark" /> <strong><Amounts text={order.type === 'MarketBuy' ? `Ordered: ${thousands(order.amount)} ${kind} for at most ${thousands(order.max_gold)} Gold` : `Selling ${thousands(order.amount)} ${kind} this turn`} /></strong></p>
    {refusal ? <p className="market-refused" role="alert"><Amounts text={refusal} /></p> : <Forecast row={row} order={order} gold={goldFor(view, orders, kind)} />}
    <Arrives />
    {!readOnly && <div className="market-actions">
      <button type="button" className="btn" onClick={() => {
        setSide(order.type === 'MarketBuy' ? 'buy' : 'sell');
        setAmount(String(order.amount));
        setLimit(order.type === 'MarketBuy' ? String(order.max_gold) : null);
        setEditing(true);
      }}>Change</button>
      <button type="button" className="btn quiet" onClick={() => edit((os) => withoutHandOrder(os, kind))}>Cancel order</button>
    </div>}
  </div>;
  if (readOnly) return null;

  const gold = goldFor(view, orders, kind);
  const free = sellable(view, orders, errors, row);
  const amount = wholeNumber(amountText);
  const valid = amount !== null && amount >= 1 && amount <= MAX_TRADE;
  const quote = valid ? tradeQuote(row, amount) : null;
  const limit = limitText === 'all' ? gold : limitText === null ? suggestedLimit(quote?.cost ?? null, gold) : wholeNumber(limitText);
  const next: HandOrder | null = !valid ? null : side === 'sell' ? { type: 'MarketSell', kind, amount } : limit ? { type: 'MarketBuy', kind, amount, max_gold: limit } : null;
  const filled = side === 'buy' && valid ? tradeQuote(row, amount, limit ?? 0)?.within_limit ?? null : null;
  const why = !valid ? `Enter a whole number from 1 to ${thousands(MAX_TRADE)}.`
    : side === 'sell' ? (amount > free ? `You have ${thousands(free)} ${kind} free to sell.` : null)
      : gold < 1 ? 'You have no Gold free to spend.'
        : !limit ? 'Enter the most Gold you’ll pay.'
          : limit > gold ? `You have ${thousands(gold)} Gold free to spend.`
            : filled === 0 ? `${thousands(limit)} Gold doesn’t buy 1 ${kind}.` : null;
  const after = side === 'buy' ? quote?.price_after_buying : quote?.price_after_selling;
  const canAll = quote?.cost != null && quote.cost <= gold;
  return <form className="market-form" data-testid="market-form" onSubmit={(e) => {
    e.preventDefault();
    if (!next || why) return;
    edit((os) => setHandOrder(os, next));
    setEditing(false);
    // The amount the turn report asked for is ordered: next turn starts from a fresh ticket.
    if (amount0 !== undefined) useGame.getState().set({ marketDraft: { kind } });
  }}>
    <div className="trade-subtabs" role="group" aria-label="Buy or sell">
      {(['buy', 'sell'] as const).map((s) => <button type="button" key={s} className={`trade-subtab${side === s ? ' on' : ''}`} aria-pressed={side === s}
        onClick={() => setSide(s)}>{s === 'buy' ? 'Buy' : 'Sell'}</button>)}
    </div>
    <div className="market-field">
      <span className="market-label">Amount</span>
      <GoldStepper value={amountText} onChange={setAmount} max={side === 'sell' ? Math.max(1, free) : MAX_TRADE} label={`${kind} to ${side}`} resource={kind} />
      {side === 'sell' && free > 0 && amount !== free && <button type="button" className="link" onClick={() => setAmount(String(free))}>All {thousands(free)} free</button>}
      {quote && after !== undefined && <span className="market-move">Price {priceText(side === 'buy' ? row.buy_price : row.sell_price)} → {priceText(after)} each</span>}
    </div>
    {side === 'buy' && <div className="market-field">
      <span className="market-label">Most you’ll pay</span>
      <GoldStepper value={limitText === null || limitText === 'all' ? String(limit ?? 0) : limitText} onChange={setLimit} max={Math.max(1, gold)} step={100} label="Most Gold you’ll pay" />
      {valid && canAll && <button type="button" className="btn market-all" aria-pressed={limitText === 'all'} onClick={() => setLimit('all')}>Get all {thousands(amount)}</button>}
      {valid && canAll && <small className="market-all-note"><Amounts text={limitText === 'all' ? `Your limit is all the Gold you have free. You still pay only the price.` : `“Get all” sets your limit to all the Gold you have free: ${thousands(gold)} Gold.`} /></small>}
    </div>}
    {why ? <p className="market-refused" role="alert"><Amounts text={why} /></p> : next && <Forecast row={row} order={next} gold={gold} />}
    <div className="market-actions">
      <button type="submit" className="btn primary" disabled={!next || !!why}>
        {side === 'sell' ? 'Sell' : filled !== null && valid && filled < amount ? 'Buy up to' : 'Buy'} {valid ? `${thousands(amount)} ` : ''}{kind}
      </button>
      {order && <button type="button" className="btn quiet" onClick={() => setEditing(false)}>Keep the old order</button>}
      <Arrives />
    </div>
  </form>;
}

const Arrives = () => <p className="market-arrives">Arrives next turn.</p>;

/** What the order does, in one sentence, before it is given and after. */
function Forecast({ row, order, gold }: { row: MarketView; order: HandOrder; gold: number }) {
  const quote = tradeQuote(row, order.amount, order.type === 'MarketBuy' ? order.max_gold : 0);
  if (!quote) return null;
  const n = thousands(order.amount), { kind } = order;
  if (order.type === 'MarketSell') return <p className="market-forecast" data-testid="market-forecast">
    <Amounts text={`${n} ${kind}, about ${thousands(quote.receipt)} Gold. You get less if other empires sell ${kind} too.`} />
  </p>;
  const limit = thousands(order.max_gold);
  const short = quote.within_limit < order.amount;
  const text = !short
    ? `${n} ${kind}, about ${thousands(quote.cost!)} Gold. You get all ${n} unless other empires’ orders push the cost above your limit of ${limit} Gold.`
    : `You will get about ${thousands(quote.within_limit)} ${kind}, not ${n}. ${quote.cost === null ? 'Nobody has the Gold for all of them.' : `All ${n} cost about ${thousands(quote.cost)} Gold, and ${quote.cost > gold ? `you have ${thousands(gold)} Gold free` : `your limit is ${limit} Gold`}.`}`;
  return <p className={`market-forecast${short ? ' short' : ''}`} data-testid="market-forecast">{short && <Icon name="ui-alert" size={14} className="ui-mark" />} <Amounts text={text} /></p>;
}

/** The rule that sells a surplus every turn, apart from the order above. */
function Standing({ view, row, orders, errors, readOnly }: { view: PlayerView; row: MarketView; orders: Order[]; errors: OrderError[]; readOnly: boolean }) {
  const { kind } = row;
  const above = sellAbove(row, orders);
  const [text, setText] = useState(String(above ?? 50));
  const order = handOrder(orders, kind);
  const set = (n: number | null) => useGame.getState().editOrders((os) => setSellAbove(os, row, n));
  const typed = wholeNumber(text);
  const change = (value: string) => {
    setText(value);
    const n = wholeNumber(value);
    if (above !== null && n !== null && n <= MAX_TRADE) set(n);
  };
  const refusal = errors.find((e) => { const o = orders[e.index]; return o?.type === 'SetSellAbove' && o.kind === kind; })?.message;
  const keep = view.stockpiles?.find((s) => s.kind === kind)?.keep;
  const quote = above === null ? null : standingQuote(row, sellable(view, orders, errors, row), order?.type === 'MarketSell' ? order.amount : 0, above);
  const left = quote ? quote.offered - quote.sold : 0;
  return <section className="market-standing" data-testid="market-standing">
    <div className="market-field">
      <label><input type="checkbox" checked={above !== null} disabled={readOnly || (above === null && (typed === null || typed > MAX_TRADE))}
        onChange={(e) => set(e.target.checked ? typed : null)} /> Every turn, sell all {kind} above</label>
      {readOnly ? <strong>{above === null ? '' : thousands(above)}</strong>
        : <GoldStepper value={text} onChange={change} onBlur={() => { if (typed === null) setText(String(above ?? 50)); }} min={0} max={MAX_TRADE} label={`Sell all ${kind} above`} resource={kind} showIcon={false} />}
    </div>
    {refusal ? <p className="market-refused" role="alert"><Amounts text={refusal} /></p>
      : above !== null && <p data-testid="market-standing-forecast"><Amounts text={order?.type === 'MarketBuy' ? `Paused this turn, because you are buying ${kind}.`
        : !quote ? '' : quote.offered === 0 ? 'Nothing to sell this turn.'
          : quote.sold === 0 ? `Sells nothing this turn: ${kind} sells for less than 1 Gold each.`
            : `This turn: ${thousands(quote.sold)} ${kind} for about ${thousands(quote.gold)} Gold.${left ? ` The other ${thousands(left)} would sell for less than 1 Gold each.` : ''}`} /></p>}
    {worksUse(view, kind) && keep !== undefined && <p className="muted">Your buildings use {kind} above {thousands(keep)}. That is a separate setting, in the top bar.</p>}
  </section>;
}
