import type { CSSProperties } from 'react';
import { feel } from '../feel';
import { runningPayments, shortPayments, type ShortPayment } from '../peacePayments';
import { useGame } from '../store';
import type { PlayerView, TeamId } from '../types';
import { Icon } from './bits';
import { openResourceChip } from './ResourceReason';
import { Tip } from './Tip';
import { TradeIcon } from './TradeIcon';
import './tradeAlerts.css';
import './peacePayments.css';

/** The empire that is paid reads the terms; the one that pays sees its stock of the resource. */
export function openShortPayment(p: ShortPayment) {
  if (p.paying) openResourceChip(p.resource);
  else useGame.getState().set({ diplomacyOpen: true, diplomacyTab: 'inbox', diplomacyTeam: p.team ?? null, reportOpen: false, techOpen: false });
  feel.select();
}

/** In This Turn: a Peace payment that fell short for the first time (#4506). */
export function PaymentAlerts({ view }: { view: PlayerView }) {
  const short = shortPayments(view);
  if (!short.length) return null;
  return <div className="trade-alerts" role="region" aria-label="Peace payment short" data-testid="payment-alerts">
    {short.map((p) => {
      const button = <button type="button" className="btn" onClick={() => openShortPayment(p)}>{p.paying ? `Show ${p.resource}` : 'See peace terms'}</button>;
      return <section key={p.id} className="trade-alert" aria-label={p.title}>
        <h4><Icon name="ui-alert" size={16} className="ui-mark" />{p.title}</h4>
        {p.paying ? <Tip hoverOnly content="Peace payments come before construction.">{button}</Tip> : button}
        <p>{p.text}</p>
      </section>;
    })}
  </div>;
}

/** On the other empire's Diplomacy page: what is paid each turn, and how far along it is. */
export function PaymentRows({ view, team }: { view: PlayerView; team: TeamId }) {
  return <>{runningPayments(view, team).map((p) => <div key={p.id} className="payment-row" data-testid="peace-payment">
    <TradeIcon item={p.resource} size={46} />
    <div>
      <strong>{p.title}</strong>
      <small>{p.progress}</small>
      <span className="payment-bar" role="progressbar" aria-label="Turns paid" aria-valuemin={0} aria-valuemax={p.turns} aria-valuenow={p.done} style={{ '--done': `${(100 * p.done) / p.turns}%` } as CSSProperties} />
      <small>Stops if War returns.</small>
      {p.truce !== null && <small>Truce until turn {p.truce}.</small>}
    </div>
  </div>)}</>;
}
