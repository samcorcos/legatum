import { feel } from '../feel';
import { useGame } from '../store';
import type { PlayerView, TeamId } from '../types';
import { undeliveredTitle, undeliveredTrades, undeliveredWhy } from '../undelivered';
import { Icon } from './bits';
import { Tip } from './Tip';
import './tradeAlerts.css';

const openTrade = (team: TeamId) => {
  useGame.getState().set({ diplomacyOpen: true, diplomacyTeam: team, reportOpen: false, techOpen: false });
  feel.select();
};

/** Desktop, in This Turn: one card for each partner whose goods don't arrive (#3695). It stays while they don't. */
export function TradeAlerts({ view }: { view: PlayerView }) {
  const trades = undeliveredTrades(view);
  if (!trades.length) return null;
  return <div className="trade-alerts" role="region" aria-label="Trade not arriving" data-testid="trade-alerts">
    {trades.map((t) => <section key={t.partner} className="trade-alert" aria-label={undeliveredTitle(t)}>
      <h4><Icon name="ui-alert" size={16} className="ui-mark" />{undeliveredTitle(t)}</h4>
      <p>{undeliveredWhy(view, t)}</p>
      <button type="button" className="btn" onClick={() => openTrade(t.team)}>See the deal</button>
    </section>)}
  </div>;
}

/** Phone: a pill under the top bar. A tap says why and leads to the deal. */
export function TradeAlertPill({ view }: { view: PlayerView }) {
  const trades = undeliveredTrades(view);
  const first = trades[0];
  if (!first) return null;
  const more = trades.length - 1;
  return <Tip rich className="m-fl m-alarm m-trade-alert" summary={undeliveredTitle(first)}
    content={<div className="bd trade-alert-tip">{trades.map((t) => <div key={t.partner}>
      <div className="bd-title">{undeliveredTitle(t)}</div>
      <div className="bd-note">{undeliveredWhy(view, t)}</div>
      <button type="button" className="btn" onClick={() => openTrade(t.team)}>See the deal</button>
    </div>)}</div>}>
    <span className="m-trade-in" data-testid="mobile-trade-alert">
      <Icon name="ui-alert" size={15} />
      <span className="m-alarm-text">{undeliveredTitle(first)}</span>
      {more > 0 && <span className="m-alarm-more">· +{more}</span>}
    </span>
  </Tip>;
}
