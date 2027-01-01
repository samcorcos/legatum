import { Fragment, type ReactNode } from 'react';
import type { Breakdown, CityYields, Faction, Yields, YieldSource } from '../types';
import { iconUrl, resourceArtUrl } from '../icons';
import { thousands } from '../score';
import { useGame } from '../store';
import { YIELD_COLORS } from '../theme';
import { Crest, FactionSeal } from '../brand/ornaments';
import { wonderArt, wonderLineLabel, wonderOfLabel } from '../wonders';

export { YIELD_KEYS, YIELD_LABEL, type YieldKey } from './yieldKeys';
import { YIELD_KEYS, YIELD_LABEL, type YieldKey } from './yieldKeys';

/** An icon from the set, painted in `color` (the SVGs use currentColor, which <img> can't set). */
export function MaskIcon({ url, size, color, className, label }: { url: string; size: number; color?: string; className?: string; label?: string }) {
  return (
    <span
      role={label ? 'img' : undefined}
      aria-label={label}
      className={`mask-icon ${className ?? ''}`}
      style={{ width: size, height: size, backgroundColor: color ?? 'currentColor', WebkitMaskImage: `url("${url}")`, maskImage: `url("${url}")` }}
    />
  );
}

/** Good and bad for you: an arrow, never colour alone (the label is for screen readers). */
const TONE_ICON = { good: 'ui-trend-up', bad: 'ui-trend-down' } as const;
export function ToneIcon({ tone, size = 11 }: { tone: 'good' | 'bad' | 'neutral'; size?: number }) {
  return tone === 'neutral' ? <span aria-hidden="true">·</span> : <Icon name={TONE_ICON[tone]} size={size} className="ui-mark" />;
}

/** The circled i of an explanation button (`.info-mark`). */
export const InfoMark = () => <span className="info-mark">i</span>;

export function YieldIcon({ k, size = 14 }: { k: YieldKey; size?: number }) {
  const url = iconUrl(`yield-${k}`);
  return url ? <MaskIcon url={url} size={size} color={YIELD_COLORS[k]} className="yield-icon" label={YIELD_LABEL[k]} /> : null;
}

export function Icon({ name, size = 16, fallback, className, color, label }: { name: string; size?: number; fallback?: ReactNode; className?: string; color?: string; label?: string }) {
  if (name.startsWith('resource-')) {
    const url = resourceArtUrl(name.slice('resource-'.length));
    if (url) return <img src={url} width={size} height={size} className={`resource-art-icon ${className ?? ''}`} alt={label ?? ''} aria-hidden={label ? undefined : true} />;
  }
  const url = iconUrl(name);
  if (url) return <MaskIcon url={url} size={size} color={color} className={`icon ${className ?? ''}`} label={label} />;
  return <>{fallback ?? null}</>;
}

/** A faction's mark by size: the heraldry glyph (tinted) below 40 px, the raster crest from 40 px. */
export function FactionMark({ faction, size = 18, color }: { faction: Faction; size?: number; color?: string }) {
  if (size >= 40) return <Crest faction={faction} size={size} color={color} />;
  return <FactionSeal faction={faction} size={size} color={color ?? 'var(--accent)'} />;
}

export function signed(n: number) {
  return n > 0 ? `+${thousands(n)}` : n < 0 ? `−${thousands(Math.abs(n))}` : '0';
}

export function BreakdownTable({ b, title, unit, plain, signedLabels }: { b: Breakdown; title?: string; unit?: string; plain?: boolean; signedLabels?: string[] }) {
  return (
    <div className="bd">
      {title && <div className="bd-title">{title}</div>}
      {b.parts.length === 0 && <div className="bd-row muted">Nothing yet</div>}
      {b.parts.map(([label, v], i) => (
        <div className={`bd-row${v === 0 ? ' muted' : ''}`} key={i}>
          <span>{wonderOfLabel(label) ? wonderLineLabel(wonderOfLabel(label)!) : label}</span>
          <span className={v < 0 ? 'neg' : ''}>{(i === 0 || plain) && v >= 0 && !signedLabels?.includes(label) ? thousands(v) : signed(v)}</span>
        </div>
      ))}
      <div className="bd-row bd-total">
        <span>Total{unit ? ` ${unit}` : ''}</span>
        <span>{b.total < 0 ? signed(b.total) : thousands(b.total)}</span>
      </div>
    </div>
  );
}

export const TILE_PRIORITY_INFO = {
  Balanced: 'Tile score: 4 × Food + 3 × Production + 2 × Gold.',
  Growth: 'Tile score: 8 × Food + 2 × Production + Gold.',
  Production: 'Tile score: 3 × Food + 8 × Production + Gold.',
};

/** What a tile's score counts most under each focus (`economy.rs::tile_score`: a weighted sum, not a strict order). */
const FOCUS_PICKS = {
  Balanced: 'favours Food a little over Production',
  Growth: 'favours Food far above anything else',
  Production: 'favours Production far above anything else',
};

/** How the city chooses its next claim: said once per breakdown, not under every yield. An Egyptian city always claims for Food.
 *  A natural wonder or a deposit can win over the focus (`cities.rs::claim_score`); only the Guide says so, to keep this short. */
export const tileFocusNoteText = (focus: CityYields['focus'], egypt = false) =>
  `When the city grows, it claims one of the nearest unowned tiles. ${egypt ? 'Egyptian cities pick mostly for Food, whatever they build' : `Its ${focus} focus ${FOCUS_PICKS[focus]}`}.`;

export function TileFocusNote({ yields }: { yields: CityYields }) {
  const egypt = useGame((s) => { const v = s.views?.[s.seat]; return v?.players.find((p) => p.id === v.me)?.faction === 'Egypt'; });
  return <div className="bd-note tile-focus-note">{tileFocusNoteText(yields.focus, egypt)}</div>;
}

/** `population`: a city whose people eat. Its Food table then ends in what is left over, the figure the city panel shows. */
export function YieldSourceTable({ yields, k, context = true, population }: { yields: CityYields; k: YieldKey; context?: boolean; population?: number }) {
  const rows = yields.sources.filter((s) => s.yields[k] !== 0);
  const eaten = k === 'food' ? 2 * (population ?? 0) : 0;
  return (
    <div className="bd">
      <div className="bd-title">
        <YieldIcon k={k} /> {YIELD_LABEL[k]}
      </div>
      {context && <TileFocusNote yields={yields} />}
      {rows.length === 0 && <div className="bd-row muted">No sources</div>}
      {rows.map((s, i) => {
        // A natural wonder's bonus is a named line of its own: its painting, "Grand Canyon +25%", the amount with its icon.
        const wonder = wonderOfLabel(s.label);
        return (
          <div className={`bd-row${wonder ? ' bd-wonder' : ''}`} key={i} data-wonder={wonder ?? undefined}>
            <span>{wonder ? <><img src={wonderArt(wonder, 'b', 128)} width={24} height={24} alt="" />{wonderLineLabel(wonder)}</> : s.label}</span>
            <span className={s.yields[k] < 0 ? 'neg' : ''}>{signed(s.yields[k])}{wonder && <> <YieldIcon k={k} size={12} /></>}</span>
          </div>
        );
      })}
      {yields.sources
        .filter((s) => YIELD_KEYS.every((y) => s.yields[y] === 0))
        .map((s, i) => (
          <div className="bd-row muted" key={`z${i}`}>
            <span>{s.label}</span>
            <span>0</span>
          </div>
        ))}
      {eaten > 0 && <div className="bd-row"><span>Eaten by {population} population</span><span className="neg">{signed(-eaten)}</span></div>}
      <div className="bd-row bd-total">
        <span>{eaten > 0 ? 'Left over' : 'Total per turn'}</span>
        <span>{eaten > 0 ? signed(yields.total.food - eaten) : yields.total[k]}</span>
      </div>
    </div>
  );
}

export function Bar({ value, max, color, className }: { value: number; max: number; color: string; className?: string }) {
  const f = max > 0 ? Math.max(0, Math.min(1, value / max)) : 0;
  return (
    <div className={`bar ${className ?? ''}`}>
      <div className="bar-fill" style={{ width: `${f * 100}%`, background: color }} />
    </div>
  );
}

/** A requirement not met: an empty ring (the × is only for close and remove). */
export function NotMetMark({ size = 11, className = '' }: { size?: number; className?: string }) {
  return <span className={`not-met-mark ${className}`} role="img" aria-label="missing" style={{ width: size - 2, height: size - 2 }} />;
}

export function Kbd({ children }: { children: ReactNode }) {
  return <kbd className="kbd">{children}</kbd>;
}

/** These two labels spell out how much they take, so a building that changes the amount changes the label too. */
const sourceName = (label: string) => /^(Corruption|Industry): /.exec(label)?.[1] ?? label;
/**
 * The sources of a yield that a building adds or changes, and by how much. `idle`: `after` is the city with nothing being
 * built, so what only `before` has (a running project) is not the building's doing.
 */
export function changedSources(before: YieldSource[], after: YieldSource[], k: YieldKey, idle: boolean): [string, number][] {
  const change = new Map<string, number>();
  for (const s of after) change.set(sourceName(s.label), (change.get(sourceName(s.label)) ?? 0) + s.yields[k]);
  for (const s of before) if (!idle || change.has(sourceName(s.label))) change.set(sourceName(s.label), (change.get(sourceName(s.label)) ?? 0) - s.yields[k]);
  return [...change].filter(([, n]) => n !== 0);
}

/**
 * What a building changes in a city: each yield that changes, now → after, with the sources that change it. The city panel's
 * own yields list every source. `leftOver`: Food after the people eat, said when the building changes Food.
 * `basis`: what both sides leave out, added to the note.
 */
export function YieldsAfter({ now, before, after, leftOver, idle = false, basis = '' }: { now: Yields; before: YieldSource[]; after: CityYields; leftOver: number; idle?: boolean; basis?: string }) {
  return (
    <div className="bd yields-after">
      <div className="bd-title">After completion</div>
      <div className="bd-note">At today's population{basis}.</div>
      {YIELD_KEYS.filter((k) => after.total[k] !== now[k]).map((k) => <Fragment key={k}>
        <div className="bd-row">
          <span><YieldIcon k={k} size={12} /> {YIELD_LABEL[k]}</span>
          <span>{now[k]} → {after.total[k]}</span>
        </div>
        {changedSources(before, after.sources, k, idle).map(([label, n]) => <div className="bd-row bd-part" key={label}><span>{label}</span><span>{signed(n)}</span></div>)}
        {k === 'food' && <div className="bd-row bd-part"><span>Left over after feeding the population</span><span>{leftOver < 0 ? signed(leftOver) : leftOver}</span></div>}
      </Fragment>)}
    </div>
  );
}
