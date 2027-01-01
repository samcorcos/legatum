// The world market tab of Diplomacy (#4202, #4641): every material's price on the left, and one ticket on the right to buy
// or sell the chosen one. The price shown is the price paid, and every order is filled.
import { useEffect, useState, type ReactNode } from 'react';
import { freeNow, goldFor, handOrder, isHandOrder, MAX_KEPT, MOST_A_TURN, ruleSale, sellAbove, sellable, setHandOrder, setSellAbove, standingQuote, tradeQuote, withoutHandOrder, type HandOrder } from '../market';
import { acceptedOrders, heldOrder } from '../orders';
import { thousands } from '../score';
import { SMALL_COST } from '../stockpile';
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

export type Side = 'buy' | 'sell';
/** The table prices this many, the least anything costs: one alone would round to a price no larger order pays. */
export const LOT = SMALL_COST;
export const lotPrice = (row: Pick<MarketView, 'kind' | 'q'>, side: Side): string => {
  const quote = tradeQuote(row, LOT), gold = quote && (side === 'buy' ? quote.cost : quote.receipt);
  return gold === null ? '—' : thousands(gold);
};
/** An order by hand in words: "Buying 10", or "Can’t buy 10" when it is refused. */
export const handText = (order: HandOrder, refused: unknown): string =>
  `${order.type === 'MarketBuy' ? (refused ? 'Can’t buy' : 'Buying') : refused ? 'Can’t sell' : 'Selling'} ${order.amount}`;
export const wholeNumber = (text: string): number | null => (/^\d+$/.test(text.trim()) ? Number(text) : null);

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
  const rows = view.market ?? [];
  const open = rows.filter((r) => !r.blocked);
  const chosen = open.find((r) => r.kind === draft?.kind) ?? open[0];
  const stock = pendingSpend(view, orders, errors).stock, live = acceptedOrders(orders, errors);
  const pick = (kind: SupplyKind) => kind !== chosen?.kind && useGame.getState().set({ marketDraft: { kind } });
  return <div className="market" data-testid="world-market">
    <table className="market-list">
      <caption className="sr-only">World market prices in Gold</caption>
      <thead><tr><th scope="col">Material</th><th scope="col">Free</th><th scope="col">Buy {LOT} <Icon name="yield-gold" size={12} color={YIELD_COLORS.gold} /></th><th scope="col">Sell {LOT} <Icon name="yield-gold" size={12} color={YIELD_COLORS.gold} /></th></tr></thead>
      <tbody>{rows.map((row) => {
        if (row.blocked) return <tr key={row.kind} className="market-closed" data-testid={`market-row-${row.kind}`}>
          <th scope="row"><span className="market-name"><SupplyIcon resource={row.kind} size={24} />{row.kind}</span></th>
          <td colSpan={3}>{row.blocked}</td>
        </tr>;
        const hand = heldOrder(orders, errors, isHandOrder(row.kind)), order = hand?.order, refused = hand?.refused;
        const rule = sellAbove(row, live);
        const mark = order ? handText(order, refused) : rule !== null ? `Sells above ${thousands(rule)}` : null;
        return <tr key={row.kind} className={row === chosen ? 'on' : undefined} data-testid={`market-row-${row.kind}`} onClick={() => pick(row.kind)}>
          <th scope="row"><button type="button" className="market-name" aria-pressed={row === chosen}>
            <SupplyIcon resource={row.kind} size={24} /><span>{row.kind}{mark && <small className={refused ? 'bad' : undefined}>{mark}</small>}</span>
          </button></th>
          <td>{thousands(freeNow(view, orders, errors, row.kind, stock))}</td>
          <td>{lotPrice(row, 'buy')}</td>
          <td>{lotPrice(row, 'sell')}</td>
        </tr>;
      })}</tbody>
    </table>
    {chosen ? <section className="market-ticket" aria-label={chosen.kind}>
      <h3><SupplyIcon resource={chosen.kind} size={32} />{chosen.kind}</h3>
      <Trade key={`${view.turn}-${chosen.kind}-${requestKey(draft)}`} view={view} row={chosen} orders={orders} errors={errors} readOnly={readOnly}
        side={draft?.kind === chosen.kind ? draft.side : undefined} amount={draft?.kind === chosen.kind ? draft.amount : undefined} />
      <Standing key={chosen.kind} view={view} row={chosen} orders={orders} errors={errors} readOnly={readOnly} />
    </section> : <p className="market-none">You can trade a material here once you know the technology for it.</p>}
  </div>;
}

/** A number for each time something asks for the market's form: asked again, the form opens as asked, whatever the player chose in it since. */
export const requestKey = (draft: object | null): number => {
  if (!draft) return 0;
  if (!requests.has(draft)) requests.set(draft, ++asked);
  return requests.get(draft)!;
};
const requests = new WeakMap<object, number>();
let asked = 0;

/** Buy or sell the material by hand: the form, or the order once it is given. The Empire view's Trade section shows it too, with what the empires pay for the same trade (`onDraft`). */
export function Trade({ view, row, orders, errors, readOnly, side: side0, amount: amount0, onDraft, better }: {
  view: PlayerView; row: MarketView; orders: Order[]; errors: OrderError[]; readOnly: boolean; side?: Side; amount?: number; onDraft?: (side: Side, amount: number) => void;
  /** In the Empire view: an offer that beats the market for this amount, shown before the market's own button, which is then quiet. Null while there is none. */ better?: ReactNode;
}) {
  const { kind } = row, title = better !== undefined && <h4>World market</h4>;
  const hand = heldOrder(orders, errors, isHandOrder(kind)), order = hand?.order, refusal = hand?.refused;
  const placed: Side | null = !order ? null : order.type === 'MarketSell' ? 'sell' : 'buy';
  // Opened with an amount to trade, or to do the opposite of the order: the form, even over an order.
  const other = !!side0 && !!placed && side0 !== placed;
  const [editing, setEditing] = useState(amount0 !== undefined || other);
  const [side, setSide] = useState<Side>(side0 ?? placed ?? 'buy');
  const [amountText, setAmount] = useState(String(amount0 ?? (other ? 10 : order?.amount ?? 10)));
  const edit = (change: (orders: Order[]) => Order[]) => useGame.getState().editOrders(change);
  const live = acceptedOrders(orders, errors);
  const shown = order && !editing ? order.amount : wholeNumber(amountText) ?? 0, shownSide = order && !editing ? placed! : side;
  useEffect(() => { onDraft?.(shownSide, shown); }, [shownSide, shown]); // eslint-disable-line react-hooks/exhaustive-deps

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
          setAmount(String(order.amount));
          setEditing(true);
        }}>Change</button>
        <button type="button" className="btn quiet" onClick={() => edit((os) => withoutHandOrder(os, kind))}>Cancel order</button>
      </div>}
    </div>;
  }
  if (readOnly) return null;

  const free = sellable(view, orders, errors, row);
  const most = side === 'sell' ? Math.min(free, MOST_A_TURN) : MOST_A_TURN;
  const amount = wholeNumber(amountText);
  const quote = amount !== null && amount >= 1 && amount <= MOST_A_TURN ? tradeQuote(row, amount) : null;
  const next: HandOrder | null = !quote ? null : { type: side === 'sell' ? 'MarketSell' : 'MarketBuy', kind, amount: amount! };
  const gold = goldFor(view, live, kind);
  const price = quote && (side === 'buy' ? quote.cost : quote.receipt);
  // The rule sells beside a sale by hand, and rests while you buy.
  const above = sellAbove(row, live);
  const byRule = quote && side === 'sell' && above !== null ? standingQuote(row, free, amount!, above)?.sold ?? 0 : 0;
  const why = amount === null || amount < 1 || amount > MOST_A_TURN ? `You can ${side} 1 to ${MOST_A_TURN} ${kind} a turn.`
    : side === 'sell' ? (amount > free ? `You have ${thousands(free)} ${kind} free to sell.` : null)
      : quote && (quote.cost === null || quote.cost > gold) ? `${amount} ${kind} costs ${quote.cost === null ? 'more Gold than anyone has' : `${thousands(quote.cost)} Gold`}. You have ${thousands(gold)} free.` : null;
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
      {(['buy', 'sell'] as const).map((s) => <button type="button" key={s} className={`trade-subtab${side === s ? ' on' : ''}`} aria-pressed={side === s}
        onClick={() => setSide(s)}>{s === 'buy' ? 'Buy' : 'Sell'}</button>)}
    </div>
    <div className="market-field">
      <span className="market-label">Amount</span>
      <GoldStepper value={amountText} onChange={setAmount} grouped max={Math.max(1, most)} label={`${kind} to ${side}`} resource={kind} />
      {most > 0 && amount !== most && <button type="button" className="link" onClick={() => setAmount(String(most))}>{side === 'sell' && free <= MOST_A_TURN ? `All ${free} free` : `${better === undefined ? '' : side === 'buy' ? 'Buy ' : 'Sell '}${MOST_A_TURN}, the most a turn`}</button>}
    </div>
    {better}{title}
    {why ? <p className="market-refused" role="alert"><Icon name="ui-alert" size={14} className="ui-mark" /> <Amounts text={why} /></p>
      : quote && <p className="market-move">Next turn {LOT} {side === 'buy' ? 'cost' : 'sell for'} {lotPrice({ kind, q: row.q + (side === 'buy' ? amount! : -amount! - byRule) }, side)} Gold, if nobody else trades {kind}.</p>}
    {order && side !== placed && <p className="market-replaces" data-testid="market-replaces"><Amounts text={`This replaces your order to ${placed} ${order.amount} ${kind}.`} /></p>}
    {order && <Arrives side={side} />}
    <div className="market-actions">
      <button type={better ? 'button' : 'submit'} className={`btn${better ? '' : ' primary'}`} onClick={better ? send : undefined} data-testid="market-order" disabled={!next || !!why}>
        <Amounts text={`${side === 'sell' ? 'Sell' : 'Buy'} ${next ? `${amount} ` : ''}${kind}${next && price !== null ? ` for ${thousands(price)} Gold` : ''}`} />
      </button>
      {order && <button type="button" className="btn quiet" onClick={() => setEditing(false)}>Keep the old order</button>}
      {!order && <Arrives side={side} />}
    </div>
  </form>;
}

const Arrives = ({ side }: { side: Side }) => <p className="market-arrives">{side === 'buy' ? 'Arrives next turn.' : 'The Gold arrives next turn.'}</p>;

/** The rule that sells a surplus every turn, apart from the order above. */
export function Standing({ view, row, orders, errors, readOnly }: { view: PlayerView; row: MarketView; orders: Order[]; errors: OrderError[]; readOnly: boolean }) {
  const { kind } = row;
  const above = sellAbove(row, orders);
  const [text, setText] = useState(String(above ?? 50));
  // A refused order neither sells nor pauses the rule.
  const order = handOrder(acceptedOrders(orders, errors), kind);
  const set = (n: number | null) => useGame.getState().editOrders((os) => setSellAbove(os, row, n));
  const typed = wholeNumber(text);
  const change = (value: string) => {
    setText(value);
    const n = wholeNumber(value);
    if (above !== null && n !== null && n <= MAX_KEPT) set(n);
  };
  const refusal = heldOrder(orders, errors, (o) => o.type === 'SetSellAbove' && o.kind === kind)?.refused;
  const byHand = order?.type === 'MarketSell' ? order.amount : 0;
  const quote = ruleSale(view, orders, errors, row);
  const left = quote ? quote.offered - quote.sold : 0;
  return <section className="market-standing" data-testid="market-standing">
    <div className="market-field">
      <label><input type="checkbox" checked={above !== null} disabled={readOnly || (above === null && (typed === null || typed > MAX_KEPT))}
        onChange={(e) => set(e.target.checked ? typed : null)} /> Every turn, sell {kind} above</label>
      {readOnly ? <strong>{above === null ? '' : thousands(above)}</strong>
        : <GoldStepper value={text} onChange={change} onBlur={() => { if (typed === null) setText(String(above ?? 50)); }} min={0} max={MAX_KEPT} label={`Sell ${kind} above`} resource={kind} grouped showIcon={false} />}
    </div>
    {refusal ? <p className="market-refused" role="alert"><Amounts text={refusal} /></p>
      : above !== null && <p data-testid="market-standing-forecast"><Amounts text={order?.type === 'MarketBuy' ? `Paused this turn, because you are buying ${kind}.`
        : !quote ? '' : quote.offered === 0 ? 'Nothing to sell this turn.'
          : byHand === MOST_A_TURN ? `Sells nothing more this turn: ${MOST_A_TURN} is the most you can sell in a turn.`
            : quote.sold === 0 ? `Sells nothing this turn: ${kind} sells for less than 1 Gold each.`
            : `This turn: ${thousands(quote.sold)} ${kind} for ${thousands(quote.gold)} Gold.${left && byHand + quote.sold === MOST_A_TURN ? ` ${MOST_A_TURN} is the most you can sell in a turn.` : left ? ` You keep the other ${thousands(left)}, because ${left === 1 ? 'it' : 'they'} would sell for less than 1 Gold${left === 1 ? '' : ' each'}.` : ''}`} /></p>}
  </section>;
}
