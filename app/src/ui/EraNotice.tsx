import { useCallback, useEffect, useMemo, useState } from 'react';
import { useGame } from '../store';
import { empireOfPlayer, headNameIfMet, UNKNOWN_EMPIRE, unmetTeam } from '../empires';
import { BUILDING_NAME, FACTION_GOAL, theName } from '../data';
import { goalCityKindOf } from '../goalCities';
import { playerColor } from '../theme';
import type { Event, Faction, PlayerId, PlayerView } from '../types';
import { cardTitle } from '../celebrate/ageCardText';
import { heldMoment } from '../celebrate/moments';
import { useCelebration } from '../celebrate/MomentLane';
import { Icon } from './bits';
import { EmpireCrest } from './vpParts';
import { eraName, eraNumeral } from './eraResearch';
import './EraNotice.css';

/** How long a rival's era banner stays over the map. */
const ERA_NOTICE_MS = 7000;

export interface EraNoticeLine { key: string; /** 1-based, as the event. */ era: number; first: boolean; text: string }

/**
 * Rival empires entering an era, from the turn's public `EraEntered` events: "India entered the Industrial era first".
 * Your own and your teammates' era-ups have their own cards (`EraUpTakeover`); everyone's stay in the turn report.
 */
function useEraNotices(): EraNoticeLine[] {
  const report = useGame((s) => s.report);
  const seat = useGame((s) => s.seat);
  const view = useGame((s) => (s.views ? s.views[s.seat] : null));
  return useMemo(() => {
    if (!report || !view) return [];
    const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
    // The first empire into an era opens the Age, and the Age's score check names it (its opener line), so this notice skips it.
    return (report.events[seat] ?? []).flatMap((e, i) => e.type === 'EraEntered' && !team.has(e.player) && !e.first
      ? [{ key: `${report.turn}:${i}`, era: e.era, first: e.first,
        text: `${empireOfPlayer(view, e.player)} entered the ${eraName(e.era - 1)} era${e.first ? ' first' : ''}` }] : []);
    // The first empire into an era leads; the rest follow.
  }, [report, seat, view]).sort((a, b) => Number(b.first) - Number(a.first));
}

/** How long a rival's point stays over the map: long enough to read two short lines, short enough not to pile up. */
const POINT_NOTICE_MS = 9000;

/** A rival's victory point as the banner tells it. */
export interface PointNotice {
  key: string; player: PlayerId; faction: Faction; unmet: boolean;
  /** Who, and where it leaves them on the track: "A point for Rome: 6 of 10". */
  title: string;
  /** How: "Levy: gave up all its Iron for 30 turns. Its units that need Iron fight weaker." */
  text: string;
}

const lowerFirst = (s: string) => s.charAt(0).toLowerCase() + s.slice(1);

/**
 * What an Age card's payment leaves its payer open to, in one short sentence. A rival that paid is weaker somewhere
 * for a while, and every payment is public so the others can act on it.
 */
function exposure(view: PlayerView, player: PlayerId, kind: string | undefined): string {
  const p = view.players.find((x) => x.id === player);
  if (kind === 'Levy') {
    const what = p?.levy?.resources.length === 1 ? p.levy.resources[0] : 'them';
    return ` Its units that need ${what} fight weaker${p?.levy ? ` until turn ${p.levy.until + 1}` : ''}.`;
  }
  if (kind === 'OpenGates') return p?.gates ? ` It can build no Walls there until turn ${p.gates.until + 1}.` : ' It can build no Walls there for now.';
  if (kind === 'Treatise') return ' Its research waited for it.';
  return '';
}

/**
 * Every VP a rival gained this turn, from the viewer's public events: who, how, and the new count on the track. Points
 * that already have a public card (a goal city, a capital taken) are left to that card, so nothing is told twice.
 */
export function rivalPointNotices(events: readonly Event[], view: PlayerView, turn: number = view.turn): PointNotice[] {
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const out: PointNotice[] = [];
  const add = (i: number, player: PlayerId, vp: number, text: string) => {
    const p = view.players.find((x) => x.id === player);
    if (!p || team.has(player) || vp <= 0) return;
    const unmet = unmetTeam(view, p.team);
    // "the Celts", "the Romans": the people, as the alarms name them; in a team of several, the member that scored.
    const alone = view.players.filter((x) => x.team === p.team).length === 1;
    const name = unmet ? UNKNOWN_EMPIRE : alone ? headNameIfMet(view, p.team) : empireOfPlayer(view, player);
    const s = view.standings?.find((x) => x.team === p.team);
    out.push({ key: `${turn}:${i}`, player, faction: p.faction, unmet,
      title: `${vp === 1 ? 'A point' : `${vp} points`} for ${name}${s ? `: ${s.vp} of ${s.target}` : ''}`, text });
  };
  events.forEach((e, i) => {
    switch (e.type) {
      case 'EraObjectiveScored': {
        const card = view.eras?.find((x) => x.era === e.era)?.objectives.find((o) => o.slot === e.slot);
        const name = card?.name ?? cardTitle(e.objective);
        add(i, e.player, e.vp ?? card?.vp ?? 1, `${name}${e.how ? `: ${lowerFirst(e.how)}` : ' card scored'}.${exposure(view, e.player, card?.objective?.kind)}`);
        break;
      }
      case 'GreatWorkCompleted':
        add(i, e.player, e.vp, `${e.again ? 'Took' : 'Built'} ${theName(BUILDING_NAME[e.building])}. Whoever holds its city has the points.`);
        break;
      case 'FactionGoalCompleted':
        // A goal city founded or built has its own public card; one taken by capture is told by the capture.
        if (goalCityKindOf(e.faction)) break;
        add(i, e.player, e.vp, `Faction goal: ${FACTION_GOAL[e.faction].name}.`);
        break;
      case 'CapitalSacked':
        add(i, e.captor, 1, `Sacked ${e.name}, an original capital. Kept for good.`);
        break;
    }
  });
  return out;
}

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
function PointBanner({ notice, more, next }: { notice: PointNotice; more: number; next(): void }) {
  const { active, holding } = useCelebration();
  // Under a takeover or an alarm nobody could read it: its few seconds start once the screen is clear.
  const paused = holding || heldMoment(active);
  useEffect(() => {
    if (paused) return;
    const timer = setTimeout(next, POINT_NOTICE_MS);
    return () => clearTimeout(timer);
  }, [paused, next]);
  if (paused) return null;
  return <div className="toast era-notice point-notice" role="status" data-testid="point-notice" onClick={next}>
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
  return <>
    {pointsUp && <PointBannerQueue key={batch} notices={points} done={done} />}
    <EraBanner waiting={pointsUp} />
  </>;
}

/** Plays the turn's point banners and reports when the last one has gone, so the era notice can follow. */
function PointBannerQueue({ notices, done }: { notices: PointNotice[]; done(): void }) {
  const [left, setLeft] = useState(notices);
  const next = useCallback(() => setLeft((l) => l.slice(1)), []);
  useEffect(() => { if (!left.length) done(); }, [left, done]);
  if (!left.length) return null;
  return <PointBanner key={left[0].key} notice={left[0]} more={left.length - 1} next={next} />;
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
  if (!shown || waiting || dismissed === shown.key) return null;
  const more = notices.length - 1;
  return <div className={`toast era-notice${shown.first ? ' first' : ''}`} role="status" data-testid="era-notice" data-first={shown.first} onClick={() => setDismissed(shown.key)}>
    <span className="era-notice-numeral" aria-hidden="true">{eraNumeral(shown.era - 1)}</span>
    <span className="era-notice-text"><b>{shown.text}</b>{more > 0 && <small> · {more} more in the turn report</small>}</span>
    <button className="icon-btn" aria-label="Dismiss" onClick={(e) => { e.stopPropagation(); setDismissed(shown.key); }}><Icon name="ui-cross" size={12} /></button>
  </div>;
}
