import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { create } from 'zustand';
import { pendingAlarms, useGame, type TurnReport } from '../store';
import { feel, useCombatFx } from '../feel';
import { observerAnimElapsedMs } from '../observer';
import { useReducedMotion } from '../ui/useReducedMotion';
import { motionStill } from '../ui/motion';
import { Icon } from '../ui/bits';
import { heldMoment, momentsForTurn, type Moment } from './moments';
import { LOSSES_SHOWN } from './losses';
import { keepNameTogether } from '../ui/nameWrap';
import { useCelebration } from './MomentLane';

/** Whether the Losses card (or its phone notice) is on screen, or waiting for the turn's fights to play: the advisor's card stands down meanwhile (advisor reviews of #2116 and #2119). */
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
 * first loss and each entry to its own, leaving the tile clear of the card. On a phone it is a short line in the
 * shell's notices column (shell/Notices.tsx), clear of the city alarm and the supplies, that opens the turn report on
 * This turn's sheet.
 */
/**
 * Whether the turn's combat playback still runs: the card waits for the strikes to land, so it never covers them. Worked
 * out in the render a new playback arrives (the card stays mounted from turn to turn), so it never shows for a frame at a
 * new turn on the last turn's answer (UI re-review of #2116).
 */
function usePlaybackLeft(still: boolean): boolean {
  const anim = useGame((s) => s.anim);
  const left = () => {
    if (still || !anim?.plan) return 0;
    if (anim.hold) return Infinity;
    // A replay is over with its fight, when the story card comes back (`useReplayPlaying`): the two return together.
    const end = anim.plan.queue?.replay ? anim.plan.queue.end : Math.max(anim.duration, anim.plan.total);
    return (end - observerAnimElapsedMs(anim, performance.now())) / Math.max(0.25, anim.rate ?? 1);
  };
  const [seen, setSeen] = useState(() => ({ anim, still, playing: left() > 0 }));
  let playing = seen.playing;
  if (seen.anim !== anim || seen.still !== still) {
    playing = left() > 0;
    setSeen({ anim, still, playing });
  }
  useEffect(() => {
    const wait = left();
    if (wait === Infinity || wait <= 0) return;
    const timer = setTimeout(() => setSeen((s) => s.anim === anim && s.still === still ? { ...s, playing: false } : s), wait);
    return () => clearTimeout(timer);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- left reads only `anim` and `still`
  }, [anim, still]);
  return playing;
}

export function LossesCard({ phone = false }: { phone?: boolean }) {
  const { report, card } = useLosses();
  const { active, interrupt } = useCelebration();
  const alarmUp = useGame((s) => pendingAlarms(s).length > 0);
  // The turn report repeats every loss: while it is open the card gives way (UI review of #2116).
  const reportOpen = useGame((s) => s.reportOpen);
  const motionOff = useReducedMotion();
  const animationsOn = useCombatFx((s) => s.enabled);
  const playing = usePlaybackLeft(motionStill(motionOff, animationsOn));
  const [closed, setClosed] = useState<TurnReport | null>(null);
  // A takeover (era, VP, a meeting) or an alarm owns the screen: the card waits behind it, and behind the strikes.
  const visible = !!card?.losses && !!report && closed !== report && !alarmUp && !heldMoment(active) && !reportOpen && !playing;
  // The advisor stands down from the moment the card is waiting on the playback (your fights, #2097 Part 2), so it
  // never flashes up between the last fight and the card; set before paint for the same reason.
  const waiting = !!card?.losses && !!report && closed !== report && playing;
  const held = visible || waiting;
  useLayoutEffect(() => { useLossesShown.setState({ shown: held }); }, [held]);
  useEffect(() => () => useLossesShown.setState({ shown: false }), []);
  // The turn's Destroyed labels hold a few seconds after the playback: as the card comes up, the map glides the first
  // loss clear of it (the Show losses on map offset), so the card never covers its own label (UI review of #2116).
  // It moves the camera once the card is on screen (a frame after it first counts as visible), and only if it still is.
  const cleared = useRef<TurnReport | null>(null);
  useEffect(() => {
    if (!visible || phone || !card?.at || cleared.current === report) return;
    const at = card.at;
    const frame = requestAnimationFrame(() => {
      cleared.current = report;
      useGame.getState().jumpTo(at, true);
    });
    return () => cancelAnimationFrame(frame);
  }, [visible, phone, card, report]);
  if (!visible || !card?.losses || !report) return null;
  const close = () => setClosed(report);
  // A loss shown on the map replays its fight there (#2097 Part 2), when map animations are on.
  const show = (at: NonNullable<Moment['at']>) => { feel.select(); const s = useGame.getState(); s.jumpTo(at, true); s.replayFight(at); };
  const showAll = <button type="button" className="btn" onClick={() => card.at && show(card.at)}>Show losses on map</button>;
  if (phone) {
    const notes = document.querySelector<HTMLElement>('.m-shell [data-testid="phone-notices"]');
    // `m-fl`: the map keeps its jumps, compass and labels clear of the shell's floating parts by that class.
    const toast = <div className={`losses-toast${notes ? ' m-fl' : ''}`} role="status" data-testid="losses-toast" data-moment-lane>
      <button type="button" className="losses-toast-open" onClick={() => {
        // The report was asked for: it does not wait for the strips still to play (#2535).
        feel.select(); close(); interrupt();
        useGame.getState().set({ reportOpen: true, reportTurn: null, reportFocus: 'losses' });
      }}><Icon name="ui-alert" size={14} className="ui-mark" /><span className="losses-toast-title">{keepNameTogether(card.title)}</span><span aria-hidden="true">›</span></button>
      <button type="button" className="losses-toast-x" aria-label="Dismiss losses" onClick={close}><Icon name="ui-cross" size={12} /></button>
    </div>;
    return notes ? createPortal(toast, notes) : toast;
  }
  // Under a timed story card it is one strip (title and its button), never a second card stacked off the window.
  if (active && active.tier !== 'minor') {
    return <div className="losses-strip" role="status" aria-label={card.title} data-testid="losses-card">
      <Icon name="ui-alert" size={14} className="ui-mark" /><b className="losses-strip-title">{keepNameTogether(card.title)}</b>
      {showAll}
      <button type="button" className="losses-toast-x" aria-label="Dismiss losses" onClick={close}><Icon name="ui-cross" size={12} /></button>
    </div>;
  }
  const openReport = () => { feel.select(); close(); useGame.getState().set({ reportOpen: true, reportTurn: null, reportFocus: 'losses' }); };
  const shown = card.losses.slice(0, LOSSES_SHOWN);
  const more = card.losses.length - shown.length;
  return <article className="moment-card major loss losses-card" aria-label={card.title} data-testid="losses-card">
    <button className="moment-dismiss" aria-label="Dismiss losses" onClick={close}><Icon name="ui-cross" size={14} /></button>
    <h2>{keepNameTogether(card.title)}</h2>
    <ul className="losses-list" aria-label="Each loss">
      {shown.map((l, i) => <li key={i}><button type="button" className="link" onClick={() => show(l.at)}>{l.text}</button></li>)}
      {more > 0 && <li><button type="button" className="link muted" onClick={openReport}>+{more} more in the turn report</button></li>}
    </ul>
    <footer>{showAll}</footer>
  </article>;
}
