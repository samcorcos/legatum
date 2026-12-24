import { useId, useLayoutEffect, useRef } from 'react';
import { keepTurns } from '../format';
import { connectionOver, noConnectionReason } from '../connectionWords';
import { useGame } from '../store';
import { pendingDecisions, queueOrder, reviewDecision, type PendingDecision } from '../turnFlow';
import { awayLine, awayPlayers, namesList, type AwayPlayer } from '../awayPlayers';
import { closeTips } from './Tip';
import { Icon } from './bits';
import { availableWords, pointsAvailable, sourceList } from '../pointsAvailable';
import { openPoints } from './ageCard/openPoints';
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
    case 'goal': return first.act ?? first.title;
    case 'freeTechs': return first.label;
    case 'promotion': {
      const unit = (first.label.split(':')[0] ?? '').replace(/^Promote\s+/, '').trim();
      return unit ? `Promote the ${unit}` : 'Promote the unit';
    }
    case 'treasury': return 'Fix the treasury';
    case 'unit': return `Give the ${(first.label.split(':')[0] ?? '').replace(/ #\d+$/, '')} orders`;
    case 'air': return 'Review the aircraft';
    case 'city': return 'Choose production';
    case 'research': return 'Choose research';
  }
}

export function EndTurnConfirmation({ onConfirm }: { onConfirm: () => void }) {
  const review = useGame((s) => s.endTurnConfirmation);
  const views = useGame((s) => s.views);
  const orders = useGame((s) => s.orders);
  const errors = useGame((s) => s.errors);
  const humans = useGame((s) => s.humans);
  const siegeSeen = useGame((s) => s.siegeSeen);
  const airHeld = useGame((s) => s.airHeld);
  const report = useGame((s) => s.report);
  const selection = useGame((s) => s.selection);
  const awayKey = useGame((s) => JSON.stringify(awayPlayers(s)));
  const away = JSON.parse(awayKey) as AwayPlayer[];
  const offline = useGame((s) => s.client?.kind === 'remote' && s.net?.conn !== 'open');
  const net = useGame((s) => s.net);
  const blocked = useGame((s) => !!s.busy) || offline;
  // The connection is over: the way on is the banner's buttons, which this dialog would cover and block.
  const over = offline && !!net && connectionOver(net);
  const dialog = useRef<HTMLDialogElement>(null);
  const firstButton = useRef<HTMLButtonElement>(null);
  const title = useId();
  const description = useId();
  const pointsLine = useId();
  const current = review && views?.[review.seat] === review.view && orders[review.seat] === review.orders && !review.view.finished;
  const close = () => useGame.getState().set({ endTurnConfirmation: null });
  useLayoutEffect(() => {
    const el = dialog.current;
    if (!current || !el) return;
    const opener = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    closeTips();
    el.showModal();
    // Repeated Return lands on navigation, never on the consequential confirmation.
    firstButton.current?.focus({ preventScroll: true });
    return () => { el.close(); if (opener?.isConnected) opener.focus({ preventScroll: true }); };
  }, [current, review]);
  useLayoutEffect(() => { if (over && current) close(); }, [over, current]);
  if (!current || !review) return null;
  // VP you could still score this turn: the primary claims it when no decision comes first.
  const points = pointsAvailable(review.view, review.orders, errors[review.seat]);
  // A faction act the VP line already names is said once, there, not again as a decision.
  const listed = pendingDecisions(review.view, review.orders, errors[review.seat], { humans, orders, errors, siegeSeen, airHeld, seat: review.seat, report, goalDecisionSeen: useGame.getState().goalDecisionSeen })
    .filter((d) => !(d.kind === 'goal' && points.sources.some((s) => s.kind === 'goal' && s.action === d.action)));
  // Listed in the order the queue visits them; the primary goes to one decision, chosen once, and is named after it.
  const pending = queueOrder(listed, review.view);
  const first = reviewDecision(listed, selection, review.view);
  const who = namesList(away.map((a) => a.name));
  const claim = !first ? points.sources[0] ?? null : null;
  // Name the decision the primary button opens (pillar 9), not just "the first one".
  const go = claim ? claim.title : endTurnPrimaryLabel(first, away);
  return <dialog ref={dialog} className="modal end-turn-confirmation" aria-labelledby={title} aria-describedby={away.length || pending.length ? description : pointsLine}
    onCancel={(e) => { e.preventDefault(); close(); }}>
    <button className="icon-btn end-turn-close" onClick={close} aria-label="Keep planning" title="Keep planning (Esc)"><Icon name="ui-cross" size={14} /></button>
    <h2 id={title}>{pending.length ? 'End turn with decisions pending?' : points.vp ? 'End turn with VP unclaimed?' : `End the turn without ${who}?`}</h2>
    <p id={description} hidden={!away.length && !pending.length}>
      {away.length > 0 && <>{awayLine(away, 'turn')}{pending.length ? ' ' : ''}</>}
      {pending.length > 0 && <>{pending.length === 1 ? 'This still needs you.' : `These ${pending.length} still need you.`} Units without orders stay put and come back next turn.</>}
    </p>
    {pending.length > 0 && <ul>{pending.map((d) => <li key={`${d.kind}-${'id' in d ? d.id : ''}`}>{keepTurns(d.label)}</li>)}</ul>}
    {points.vp > 0 && <p id={pointsLine} className="end-turn-points" data-testid="end-turn-points"><b>{availableWords(points.vp)}</b>: you can {sourceList(points)}.</p>}
    {offline && <p className="act-reason" role="status">{noConnectionReason(net)}</p>}
    <div className="end-turn-actions">
      <button ref={firstButton} className="btn primary" disabled={blocked} onClick={() => {
        close();
        if (claim) openPoints(claim);
        else if (first) useGame.getState().openDecision(first);
      }}>{go}</button>
      <button className="btn" disabled={blocked} onClick={onConfirm}>End turn anyway</button>
    </div>
  </dialog>;
}
