import { useId, useLayoutEffect, useRef } from 'react';
import { useTableWait } from '../negotiation/guard';
import { keepTurns } from '../format';
import { connectionOver, noConnectionReason } from '../connectionWords';
import { useGame } from '../store';
import { pendingDecisions, queueOrder, reviewDecision, WONDER_CHOICE, type PendingDecision } from '../turnFlow';
import { awayLine, awayPlayers, namesList, type AwayPlayer } from '../awayPlayers';
import { shortReason } from '../market';
import { openMarket, shortPurchases } from '../marketAlerts';
import { Amounts } from './Amounts';
import { Icon } from './bits';
import { useModalDialog } from './useModalDialog';
import './tradeAlerts.css';
import './EndTurnConfirmation.css';


/**
 * Primary button label for the end-turn dialog (pillar 9): names the decision the button opens rather than
 * letting unhandled kinds fall through to research.
 */
export function endTurnPrimaryLabel(first: PendingDecision | null | undefined, away: readonly Pick<AwayPlayer, 'name'>[]): string {
  if (!first) {
    const who = namesList(away.map((a) => a.name));
    return away.length ? (away.length === 1 ? `Wait for ${who}` : 'Wait for them') : 'Keep planning';
  }
  switch (first.kind) {
    case 'diplomacy': return first.call ? 'Answer call to arms' : 'Answer offer';
    case 'siege': return 'Go to the city';
    case 'freeTechs': return first.label;
    case 'promotion': {
      const unit = (first.label.split(':')[0] ?? '').replace(/^Promote\s+/, '').trim();
      return unit ? `Promote the ${unit}` : 'Promote the unit';
    }
    case 'treasury': return 'Fix the treasury';
    case 'unit': return `Give the ${(first.label.split(':')[0] ?? '').replace(/ #\d+$/, '')} orders`;
    case 'air': return 'Review the aircraft';
    case 'city': return first.label.startsWith(WONDER_CHOICE) ? WONDER_CHOICE : 'Choose production';
    case 'research': return 'Choose research';
  }
}

export function EndTurnConfirmation({ onConfirm }: { onConfirm: () => void }) {
  const waiting = useTableWait();
  const review = useGame((s) => s.endTurnConfirmation);
  const views = useGame((s) => s.views);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const siegeSeen = useGame((s) => s.siegeSeen);
  const airHeld = useGame((s) => s.airHeld);
  const selection = useGame((s) => s.selection);
  const awayKey = useGame((s) => JSON.stringify(awayPlayers(s)));
  const away = JSON.parse(awayKey) as AwayPlayer[];
  const offline = useGame((s) => s.client?.kind === 'remote' && s.net?.conn !== 'open');
  const net = useGame((s) => s.net);
  const blocked = useGame((s) => !!s.busy) || offline;
  // The connection is over: the way on is the banner's buttons, which this dialog would cover and block.
  const over = offline && !!net && connectionOver(net);
  const firstButton = useRef<HTMLButtonElement>(null);
  const title = useId();
  const description = useId();
  const current = review && views?.[review.seat] === review.view && orders[review.seat] === review.orders && !review.view.finished;
  const close = () => useGame.getState().set({ endTurnConfirmation: null });
  // Repeated Return lands on navigation, never on the consequential confirmation.
  const { dialogProps } = useModalDialog({ open: !!current, onClose: close, reopenKey: review, initialFocus: firstButton, restoreFocus: true });
  useLayoutEffect(() => { if (over && current) close(); }, [over, current]);
  if (!current || !review) return null;
  const listed = pendingDecisions(review.view, review.orders, errors[review.seat], { humans, orders, errors, siegeSeen, airHeld, seat: review.seat });
  // Listed in the order the queue visits them; the primary goes to one decision, chosen once, and is named after it.
  const pending = queueOrder(listed, review.view);
  const first = reviewDecision(listed, selection, review.view);
  const who = namesList(away.map((a) => a.name));
  // Name the decision the primary button opens (pillar 9), not just "the first one".
  // A market order that will be cut short is no decision, but it is said once more before the turn ends.
  const short = shortPurchases(review.view, review.orders, errors[review.seat]);
  const go = !first && short[0] ? `See the ${short[0].order.kind} order` : endTurnPrimaryLabel(first, away);
  return <dialog {...dialogProps} className="modal end-turn-confirmation" aria-labelledby={title} aria-describedby={description}>
    <button className="icon-btn end-turn-close" onClick={close} aria-label="Keep planning" title="Keep planning (Esc)"><Icon name="ui-cross" size={14} /></button>
    <h2 id={title}>{pending.length ? 'End turn with decisions pending?' : short.length ? 'End the turn with a market order cut short?' : `End the turn without ${who}?`}</h2>
    {short.length > 0 && <div className="trade-alerts" data-testid="end-turn-market">{short.map((f) => <section key={f.order.kind} className="trade-alert">
      <p><Icon name="ui-alert" size={16} className="ui-mark" /> <Amounts text={shortReason(f)} /></p>
      {/* With nothing else pending, the primary button already opens the first one. */}
      {(first || f !== short[0]) && <button type="button" className="btn" onClick={() => { close(); openMarket(f.order.kind); }}>See the order</button>}
    </section>)}</div>}
    <p id={description}>
      {away.length > 0 && <>{awayLine(away, 'turn')}{pending.length ? ' ' : ''}</>}
      {pending.length > 0 && <>{pending.length === 1 ? 'This still needs you.' : `These ${pending.length} still need you.`} Units without orders stay put and come back next turn.</>}
    </p>
    {pending.length > 0 && <ul>{pending.map((d) => <li key={`${d.kind}-${'id' in d ? d.id : ''}`}>{keepTurns(d.label)}</li>)}</ul>}
    {offline && <p className="act-reason" role="status">{noConnectionReason(net)}</p>}
    <div className="end-turn-actions">
      <button ref={firstButton} className="btn primary" disabled={blocked} onClick={() => {
        close();
        if (first) useGame.getState().openDecision(first);
        else if (short[0]) openMarket(short[0].order.kind);
      }}>{go}</button>
      <button className="btn" disabled={blocked || waiting} onClick={onConfirm}>End turn anyway</button>
    </div>
  </dialog>;
}
