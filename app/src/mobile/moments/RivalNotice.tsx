// A rival's victory point or era on a phone (docs/design/phone-native/02-spec.md, section 12): one line under the top
// row, the empire's portrait, who and the new count ("A point for Rome: 6 of 10"), and ×. Never a card over the map and
// never a block: it waits for any full-screen moment, stays a few seconds, and a tap on it opens the Victory race (a
// point) or puts it away (an era). The turn report keeps every line, with how the point was scored. What it says is
// `rivalNotices.ts`, shared with the desktop banner.
import { useEffect, useMemo, useState } from 'react';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { heldMoment } from '../../celebrate/moments';
import { feel } from '../../feel';
import { rivalEraNotices, rivalPointNotices } from '../../rivalNotices';
import { useGame } from '../../store';
import type { Faction, PlayerView } from '../../types';
import { eraNumeral } from '../../ui/eraResearch';
import { Icon } from '../../ui/index';
import { useCelebration } from '../legacy';
import './moments.css';

/** How long a rival's point and a rival's era stay up (the desktop banner's own times). */
const POINT_MS = 9000, ERA_MS = 7000;

interface Line { key: string; text: string; faction: Faction | null; unmet: boolean; era: number | null }

export function RivalNotice({ view }: { view: PlayerView }) {
  const report = useGame((s) => s.report);
  const seat = useGame((s) => s.seat);
  const { active, holding } = useCelebration();
  // Points first, then eras: one line at a time.
  const lines = useMemo<Line[]>(() => {
    if (!report || view.finished) return [];
    const events = report.events[seat] ?? [];
    return [
      ...rivalPointNotices(events, view, report.turn, { labels: true }).map((n) => ({ key: n.key, text: n.title, faction: n.faction, unmet: n.unmet, era: null })),
      ...rivalEraNotices(events, view, report.turn).map((n) => ({ key: `era:${n.key}`, text: n.text, faction: null, unmet: false, era: n.era })),
    ];
  }, [report, seat, view]);
  const [seen, setSeen] = useState<ReadonlySet<string>>(() => new Set());
  // Focus or a mouse over the line stops its clock (timing you can stop, WCAG 2.2.1); it goes on once they leave.
  const [held, setHeld] = useState(false);
  const head = lines.find((l) => !seen.has(l.key)) ?? null;
  // A line that goes (tapped, closed) takes its hold with it: the next one keeps its own time.
  useEffect(() => { setHeld(false); }, [head?.key]);
  // Under a plate nobody could read it, and a moment's strip stands where it would: it waits for both.
  const paused = holding || heldMoment(active) || (!!active && active.tier !== 'minor');
  const next = () => { if (head) setSeen((s) => new Set(s).add(head.key)); };
  useEffect(() => {
    if (!head || paused || held) return;
    const timer = setTimeout(() => setSeen((s) => new Set(s).add(head.key)), head.era === null ? POINT_MS : ERA_MS);
    return () => clearTimeout(timer);
  }, [head, paused, held]);
  if (!head || paused) return null;
  const more = lines.filter((l) => !seen.has(l.key)).length - 1;
  const portrait = head.faction && !head.unmet ? leaderPortraitUrl(head.faction, true) : null;
  const open = () => {
    feel.select();
    next();
    if (head.era === null) useGame.getState().set({ vpExpanded: true });
  };
  return <div className="m-fl m-note m-rival-note" role="status" data-testid={head.era === null ? 'rival-point' : 'rival-era'}
    onFocus={() => setHeld(true)} onBlur={(e) => { if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setHeld(false); }}
    onPointerEnter={(e) => { if (e.pointerType === 'mouse') setHeld(true); }} onPointerLeave={(e) => { if (e.pointerType === 'mouse') setHeld(false); }}>
    <button type="button" className="m-rival-go" onClick={open} aria-label={head.era === null ? `${head.text}. Open the Victory race` : head.text}>
      {head.era !== null ? <span className="m-rival-era" aria-hidden="true">{eraNumeral(head.era - 1)}</span>
        : portrait ? <img src={portrait} alt="" width={26} height={26} draggable={false} /> : <span className="m-rival-era" aria-hidden="true">?</span>}
      {/* The lines waiting behind it are a quiet count after its words, never a column of their own (× shows the next). */}
      <span className="m-rival-text">{head.text}{more > 0 && <span className="m-rival-more"> · {more} more</span>}</span>
    </button>
    <button type="button" className="m-x m-note-x" aria-label="Dismiss" onClick={() => { feel.select(); next(); }}><Icon name="ui-cross" size={14} /></button>
  </div>;
}
