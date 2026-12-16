import { useEffect, useMemo, useState } from 'react';
import { create } from 'zustand';
import { pendingAlarms, useGame, type TurnReport } from '../store';
import { feel } from '../feel';
import { Icon } from '../ui/bits';
import { heldMoment, momentsForTurn, type Moment } from './moments';
import { LOSSES_SHOWN } from './losses';
import { useCelebration } from './MomentLane';

/** Whether the Losses card (or its phone notice) is on screen: the advisor's card stands down while it is (advisor review of #2116). */
export const useLossesShown = create<{ shown: boolean }>(() => ({ shown: false }));

/** The turn's Losses moment for this seat, if any (`losses.ts`). */
function useLosses(): { report: TurnReport | null; card: Moment | null } {
  const report = useGame((s) => s.report);
  const seat = useGame((s) => s.seat);
  const view = useGame((s) => s.views?.[s.seat]);
  const card = useMemo(() => {
    if (!report || !view || view.finished) return null;
    const moments = report.moments?.[seat] ?? momentsForTurn(report.events[seat] ?? [], view.me, null, view);
    return moments.find((m) => m.losses?.length) ?? null;
  }, [report, seat, view]);
  return { report, card };
}

/**
 * Your losses this turn, never silent (#2097): a sober card beside the turn's story that stays until you close it or
 * the next turn resolves. It owns no key (Return and Esc stay with the story and the map); Show on map goes to the
 * first loss and each entry to its own, leaving the tile clear of the card. On a phone it is a one-line notice that
 * opens the turn report on This turn's sheet.
 */
export function LossesCard({ phone = false }: { phone?: boolean }) {
  const { report, card } = useLosses();
  const { active } = useCelebration();
  const alarmUp = useGame((s) => pendingAlarms(s).length > 0);
  const [closed, setClosed] = useState<TurnReport | null>(null);
  // A takeover (era, VP, a meeting) or an alarm owns the screen: the card waits behind it.
  const visible = !!card?.losses && !!report && closed !== report && !alarmUp && !heldMoment(active);
  useEffect(() => { useLossesShown.setState({ shown: visible }); }, [visible]);
  useEffect(() => () => useLossesShown.setState({ shown: false }), []);
  if (!visible || !card?.losses || !report) return null;
  const close = () => setClosed(report);
  // A loss shown on the map replays its fight there (#2097 Part 2), when map animations are on.
  const show = (at: NonNullable<Moment['at']>) => { feel.select(); const s = useGame.getState(); s.jumpTo(at, true); s.replayFight(at); };
  if (phone) {
    return <div className="losses-toast" role="status" data-testid="losses-toast">
      <button type="button" className="losses-toast-open" onClick={() => {
        feel.select(); close();
        useGame.getState().set({ reportOpen: true, reportTurn: null, reportFocus: 'losses' });
      }}><Icon name="ui-alert" size={14} className="ui-mark" /><span>{card.title}</span><span aria-hidden="true">›</span></button>
      <button type="button" className="losses-toast-x" aria-label="Dismiss losses" onClick={close}><Icon name="ui-cross" size={12} /></button>
    </div>;
  }
  const shown = card.losses.slice(0, LOSSES_SHOWN);
  const more = card.losses.length - shown.length;
  return <article className="moment-card major loss losses-card" aria-label={card.title} data-testid="losses-card">
    <button className="moment-dismiss" aria-label="Dismiss losses" onClick={close}><Icon name="ui-cross" size={14} /></button>
    <div className="moment-kicker">{card.kicker}</div>
    <h2>{card.title}</h2>
    <ul className="losses-list" aria-label="Each loss">
      {shown.map((l, i) => <li key={i}><button type="button" className="link" onClick={() => show(l.at)}>{l.text}</button></li>)}
      {more > 0 && <li className="muted">and {more} more in the turn report</li>}
    </ul>
    <footer>
      <button type="button" className="btn" onClick={() => card.at && show(card.at)}>Show on map</button>
    </footer>
  </article>;
}
