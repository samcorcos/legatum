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
      ...rivalPointNotices(events, view, report.turn).map((n) => ({ key: n.key, text: n.title, faction: n.faction, unmet: n.unmet, era: null })),
      ...rivalEraNotices(events, view, report.turn).map((n) => ({ key: `era:${n.key}`, text: n.text, faction: null, unmet: false, era: n.era })),
    ];
  }, [report, seat, view]);
  const [seen, setSeen] = useState<ReadonlySet<string>>(() => new Set());
  const head = lines.find((l) => !seen.has(l.key)) ?? null;
  // Under a plate nobody could read it, and a moment's strip stands where it would: it waits for both.
  const paused = holding || heldMoment(active) || (!!active && active.tier !== 'minor');
  const next = () => { if (head) setSeen((s) => new Set(s).add(head.key)); };
  useEffect(() => {
    if (!head || paused) return;
    const timer = setTimeout(() => setSeen((s) => new Set(s).add(head.key)), head.era === null ? POINT_MS : ERA_MS);
    return () => clearTimeout(timer);
  }, [head, paused]);
  if (!head || paused) return null;
  const more = lines.filter((l) => !seen.has(l.key)).length - 1;
  const portrait = head.faction && !head.unmet ? leaderPortraitUrl(head.faction, true) : null;
  const open = () => {
    feel.select();
    next();
    if (head.era === null) useGame.getState().set({ vpExpanded: true });
  };
  return <div className="m-fl m-rival-note" role="status" data-testid={head.era === null ? 'rival-point' : 'rival-era'}>
    <button type="button" className="m-rival-go" onClick={open} aria-label={head.era === null ? `${head.text}. Open the Victory race` : head.text}>
      {head.era !== null ? <span className="m-rival-era" aria-hidden="true">{eraNumeral(head.era - 1)}</span>
        : portrait ? <img src={portrait} alt="" width={26} height={26} draggable={false} /> : <span className="m-rival-era" aria-hidden="true">?</span>}
      <span className="m-rival-text">{head.text}</span>
      {more > 0 && <span className="m-rival-more" aria-label={`${more} more`}>+{more}</span>}
    </button>
    <button type="button" className="m-rival-x" aria-label="Dismiss" onClick={() => { feel.select(); next(); }}><Icon name="ui-cross" size={14} /></button>
  </div>;
}
