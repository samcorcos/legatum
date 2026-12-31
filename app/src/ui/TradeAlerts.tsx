import { shortReason } from '../market';
import { openMarket, shortPurchases, shortPurchaseTitle } from '../marketAlerts';
import type { Order, OrderError, PlayerView } from '../types';
import { openTrade, undeliveredTitle, undeliveredTrades, undeliveredWhy } from '../undelivered';
import { Amounts } from './Amounts';
import { Icon } from './bits';
import './tradeAlerts.css';

/** In This Turn: one card for each partner whose goods don't arrive (#3695). It stays while they don't. */
export function TradeAlerts({ view }: { view: PlayerView }) {
  const trades = undeliveredTrades(view);
  if (!trades.length) return null;
  return <div className="trade-alerts" role="region" aria-label="Trade not arriving" data-testid="trade-alerts">
    {trades.map((t) => <section key={t.partner} className="trade-alert" aria-label={undeliveredTitle(t)}>
      <h4><Icon name="ui-alert" size={16} className="ui-mark" />{undeliveredTitle(t)}</h4>
      <button type="button" className="btn" onClick={() => openTrade(t.team)}>See the deal</button>
      <p>{undeliveredWhy(view, t)}</p>
    </section>)}
  </div>;
}

/** In This Turn: each of your purchases at the world market that will be cut short (#4202). */
export function MarketAlerts({ view, orders, errors }: { view: PlayerView; orders: Order[]; errors: OrderError[] }) {
  const short = shortPurchases(view, orders, errors);
  if (!short.length) return null;
  return <div className="trade-alerts" role="region" aria-label="Market orders cut short" data-testid="market-alerts">
    {short.map((f) => <section key={f.order.kind} className="trade-alert stacked" aria-label={shortPurchaseTitle(f)}>
      <h4><Icon name="ui-alert" size={16} className="ui-mark" />{shortPurchaseTitle(f)}</h4>
      <p><Amounts text={shortReason(f)} /></p>
      <button type="button" className="btn" onClick={() => openMarket(f.order.kind)}>See the order</button>
    </section>)}
  </div>;
}
