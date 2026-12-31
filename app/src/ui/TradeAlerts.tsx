import type { PlayerView } from '../types';
import { openTrade, undeliveredTitle, undeliveredTrades, undeliveredWhy } from '../undelivered';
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
