import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useGame } from '../store';
import { playerColor } from '../theme';
import { rivalEraNotices, rivalPointNotices, type EraNoticeLine, type PointNotice } from '../rivalNotices';
import { heldMoment } from '../celebrate/moments';
import { useReplayPlaying } from '../celebrate/FightStrip';
import { useCelebration } from '../celebrate/MomentLane';
import { useLossesShown } from '../celebrate/LossesCard';
import { Icon } from './bits';
import { EmpireCrest } from './vpParts';
import { eraNumeral } from './eraResearch';
import { useClearOfRibbon } from './useClearOfRibbon';
import './EraNotice.css';

/** How long a rival's era banner stays over the map. */
const ERA_NOTICE_MS = 7000;

export { rivalPointNotices, type EraNoticeLine, type PointNotice };

/** Rival empires entering an era this turn (`rivalNotices.ts`). */
function useEraNotices(): EraNoticeLine[] {
  const report = useGame((s) => s.report);
  const seat = useGame((s) => s.seat);
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  return useMemo(() => (report && view ? rivalEraNotices(report.events[seat] ?? [], view, report.turn) : []), [report, seat, view]);
}

/** How long a rival's point stays over the map: long enough to read two short lines, short enough not to pile up. */
const POINT_NOTICE_MS = 9000;

function usePointNotices(): PointNotice[] {
  const report = useGame((s) => s.report);
  const seat = useGame((s) => s.seat);
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  return useMemo(() => (report && view && !view.finished ? rivalPointNotices(report.events[seat] ?? [], view, report.turn) : []), [report, seat, view]);
}

/**
 * A rival's victory point: a brief banner over the map naming the empire, how it scored and its new count. It never
 * blocks play: it waits for any full-screen moment to close, shows each point for a few seconds in turn, and a click
 * or its close button moves on. The turn report keeps every line.
 */
function PointBanner({ notice, more, covered, next }: { notice: PointNotice; more: number; covered: boolean; next(): void }) {
  const box = useRef<HTMLDivElement>(null);
  useClearOfRibbon(box, '--era-notice-drop', covered, '--era-notice-height');
  useEffect(() => {
    if (covered) return;
    const timer = setTimeout(next, POINT_NOTICE_MS);
    return () => clearTimeout(timer);
  }, [covered, next]);
  if (covered) return null;
  return <div ref={box} className="toast era-notice point-notice" role="status" data-testid="point-notice" onClick={next}>
    <EmpireCrest e={{ faction: notice.faction, ink: playerColor(notice.player), unmet: notice.unmet }} size={30} />
    <span className="point-notice-text"><b>{notice.title}</b><span>{notice.text}</span>{more > 0 && <small>{more} more to come</small>}</span>
    <button className="icon-btn" aria-label="Dismiss" onClick={(e) => { e.stopPropagation(); next(); }}><Icon name="ui-cross" size={12} /></button>
  </div>;
}

/** A banner over the map for rivals' points and era-ups, one at a time: points first, then the era notice. */
export function EraNotice() {
  const points = usePointNotices();
  const [pointsDone, setPointsDone] = useState<string | null>(null);
  const batch = points.map((p) => p.key).join(',');
  const pointsUp = points.length > 0 && pointsDone !== batch;
  const done = useCallback(() => setPointsDone(batch), [batch]);
  // A notice would cover an open report's title and close button, a replayed fight's strip and Skip, or the Losses
  // card's headline and close button: it waits for all three (#2428). Under a takeover, a held card or an alarm nobody
  // could read it: its few seconds start once the screen is clear.
  const reportOpen = useGame((s) => s.reportOpen);
  const losses = useLossesShown((s) => s.shown);
  const { active, holding } = useCelebration();
  const covered = useReplayPlaying() || reportOpen || losses || holding || heldMoment(active);
  return <>
    {pointsUp && <PointBannerQueue key={batch} notices={points} covered={covered} done={done} />}
    <EraBanner waiting={pointsUp || covered} />
  </>;
}

/** Plays the turn's point banners and reports when the last one has gone, so the era notice can follow. */
function PointBannerQueue({ notices, covered, done }: { notices: PointNotice[]; covered: boolean; done(): void }) {
  const [left, setLeft] = useState(notices);
  const next = useCallback(() => setLeft((l) => l.slice(1)), []);
  useEffect(() => { if (!left.length) done(); }, [left, done]);
  const head = left[0];
  if (!head) return null;
  return <PointBanner key={head.key} notice={head} more={left.length - 1} covered={covered} next={next} />;
}

function EraBanner({ waiting }: { waiting: boolean }) {
  const notices = useEraNotices();
  const [dismissed, setDismissed] = useState<string | null>(null);
  const shown = notices[0] ?? null;
  const key = shown?.key ?? null;
  useEffect(() => {
    if (!key || waiting) return;
    const timer = setTimeout(() => setDismissed(key), ERA_NOTICE_MS);
    return () => clearTimeout(timer);
  }, [key, waiting]);
  const up = !!shown && !waiting && dismissed !== shown.key;
  const box = useRef<HTMLDivElement>(null);
  useClearOfRibbon(box, '--era-notice-drop', up, '--era-notice-height');
  if (!up) return null;
  const more = notices.length - 1;
  return <div ref={box} className={`toast era-notice${shown.first ? ' first' : ''}`} role="status" data-testid="era-notice" data-first={shown.first} onClick={() => setDismissed(shown.key)}>
    <span className="era-notice-numeral" aria-hidden="true">{eraNumeral(shown.era - 1)}</span>
    <span className="era-notice-text"><b>{shown.text}</b>{more > 0 && <small> · {more} more in the turn report</small>}</span>
    <button className="icon-btn" aria-label="Dismiss" onClick={(e) => { e.stopPropagation(); setDismissed(shown.key); }}><Icon name="ui-cross" size={12} /></button>
  </div>;
}
