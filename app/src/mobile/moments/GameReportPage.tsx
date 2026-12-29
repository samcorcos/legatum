// The game report on a phone (docs/design/phone-native/02-spec.md, section 15): a full page behind the end plate's
// Game report, in three parts, each one screen: Summary (the final standings and your story), Over time (one measure
// at a time, full width) and Battles (the wars and the cities that changed hands). Every number is one the core
// recorded (`postgame.ts`, shared with the desktop report).
import { useMemo, useState, type CSSProperties } from 'react';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { feel } from '../../feel';
import { drawnLength, growthMetrics, liveCharts, METRICS, raceMetric, seriesOf, type Metric, type PostGame } from '../../postgame';
import { endTurn } from '../../gameOutcome';
import type { PlayerId, PlayerView } from '../../types';
import { Glyph } from '../../ui/glyph';
import { Icon } from '../../ui/index';
import './moments.css';

type Part = 'summary' | 'time' | 'battles';
const PARTS: { id: Part; label: string }[] = [{ id: 'summary', label: 'Summary' }, { id: 'time', label: 'Over time' }, { id: 'battles', label: 'Battles' }];

const fmt = (n: number) => Math.abs(n) >= 10_000 ? `${Math.round(n / 1000)}k` : n.toLocaleString('en-US');

function Portrait({ faction, size }: { faction: string; size: number }) {
  const small = leaderPortraitUrl(faction, true), big = leaderPortraitUrl(faction);
  return small ? <img className="m-gr-portrait" src={small} srcSet={big && big !== small ? `${small} 1x, ${big} 2x` : undefined} alt="" width={size} height={size} loading="eager" draggable={false} />
    : <span className="m-gr-portrait" style={{ width: size, height: size }} />;
}

/** `leave` is the end plate's own word for the way out ("Back to title", or "Leave game" online), so both buttons match. */
export function GameReportPage({ view, pg, leave, onBack, onTitle, onMap }: { view: PlayerView; pg: PostGame; leave: string; onBack(): void; onTitle(): void; onMap(): void }) {
  const [part, setPart] = useState<Part>('summary');
  return <section className="m-plate m-report" role="dialog" aria-modal="true" aria-label="Game report" data-testid="game-report" data-game-overlay data-ready>
    <header className="m-gr-nav">
      <button type="button" className="m-gr-back" aria-label="Back to the result" onClick={() => { feel.select(); onBack(); }}><Icon name="ui-chevron-down" size={18} /></button>
      {/* No turn here: the end plate says the turn, once. */}
      <h1>Game report</h1>
    </header>
    <div className="m-seg" role="tablist">
      {PARTS.map((p) => <button key={p.id} type="button" role="tab" aria-selected={part === p.id} className={part === p.id ? 'on' : undefined} data-part={p.id} onClick={() => { feel.select(); setPart(p.id); }}>{p.label}</button>)}
    </div>
    {/* A new part starts at its top. */}
    <div key={part} className="m-gr-body" role="tabpanel" aria-label={PARTS.find((p) => p.id === part)!.label}>
      {part === 'summary' ? <Summary pg={pg} endedOn={view.ended_early ? endTurn(view) : null} /> : part === 'time' ? <OverTime pg={pg} view={view} /> : <Battles pg={pg} />}
    </div>
    <footer className="m-gr-dock">
      <button type="button" className="m-plate-link" onClick={() => { feel.select(); onMap(); }}>View the map</button>
      <button type="button" className="m-plate-go" data-primary-action onClick={() => { feel.select(); onTitle(); }}>{leave}</button>
    </footer>
  </section>;
}

type LivePart = 'time' | 'wars';
const LIVE_PARTS: { id: LivePart; label: string }[] = [{ id: 'time', label: 'Over time' }, { id: 'wars', label: 'Wars' }];

/** The charts during play, over the Victory race page: the report's own Over time, and each empire's wars and cities taken. */
export function ChartsPage({ view, neutral, onBack }: { view: PlayerView; neutral: boolean; onBack(): void }) {
  const pg = useMemo(() => liveCharts(view, { neutral }), [view, neutral]);
  const [part, setPart] = useState<LivePart>('time');
  if (!pg) return null;
  return <section className="m-plate m-report m-charts" role="dialog" aria-modal="true" aria-label="Charts" data-testid="charts-page" data-game-overlay data-ready>
    <header className="m-gr-nav">
      <button type="button" className="m-gr-back" aria-label="Back to the Victory race" onClick={() => { feel.select(); onBack(); }}><Icon name="ui-chevron-down" size={18} /></button>
      <h1>Charts</h1>
    </header>
    <div className="m-seg" role="tablist">
      {LIVE_PARTS.map((p) => <button key={p.id} type="button" role="tab" aria-selected={part === p.id} className={part === p.id ? 'on' : undefined} data-part={p.id} onClick={() => { feel.select(); setPart(p.id); }}>{p.label}</button>)}
    </div>
    <div key={part} className="m-gr-body" role="tabpanel" aria-label={LIVE_PARTS.find((p) => p.id === part)!.label}>
      {part === 'time' ? <OverTime pg={pg} view={view} /> : <Tallies pg={pg} empty="No wars have been fought yet." />}
    </div>
  </section>;
}

/** `endedOn`: the turn the players ended the game themselves, so the standings are not a result. */
function Summary({ pg, endedOn }: { pg: PostGame; endedOn: number | null }) {
  const final = new Map(pg.stats.map((r) => [r.empire.id, pg.scored ? r.score : r.vp]));
  const story = pg.story;
  return <>
    {endedOn !== null && <p className="m-gr-key">Game ended on turn {endedOn}</p>}
    <ol className="m-gr-rows" aria-label="Final standings" data-testid="report-standings">
      {pg.empires.map((e) => <li key={e.id} className={`${e.mine ? 'mine' : ''}${e.alive ? '' : ' fallen'}`}>
        <Portrait faction={e.faction} size={36} />
        <p><b>{e.label}</b><small>{e.winner ? 'Won the game' : e.fell !== undefined ? `Fell on turn ${e.fell}` : e.alive ? 'Still standing' : 'Fallen'}</small></p>
        <span className="m-gr-vp">{pg.scored ? <small>Score</small> : <Icon name="vp" size={16} />}<b>{fmt(final.get(e.id) ?? 0)}</b></span>
      </li>)}
    </ol>
    {story.length > 0 && <>
      <h2 className="m-gr-head">{pg.neutral ? 'Key events' : 'Your story'}</h2>
      <ul className="m-gr-rows story" data-testid="report-story">
        {story.map((t, i) => <li key={i} className={t.tone}><span className="m-gr-dot"><Glyph name={t.icon} size={20} /></span><p>{t.text.replace(/^Turn \d+: /, '')}</p><span className="m-mut">Turn {t.turn}</span></li>)}
      </ul>
    </>}
  </>;
}

/** One measure at a time, full width: every empire's line, yours drawn heavier, the final values listed under it. */
function OverTime({ pg, view }: { pg: PostGame; view: PlayerView }) {
  const race = raceMetric(pg, view.history!);
  const metrics: Metric[] = useMemo(() => [...new Set<Metric>([race, 'vp']), ...growthMetrics(view.history!)], [race, view]);
  const [picked, setMetric] = useState<Metric | null>(null);
  const metric = picked && metrics.includes(picked) ? picked : race;
  const isRace = metric === 'vp' || metric === 'score';
  const [focus, setFocus] = useState<PlayerId | null>(null);
  const h = view.history!;
  const live = !view.finished;
  // An empire you have not met has no line but the race's, and no row: one line counts them.
  const lines = pg.empires.filter((e) => !e.unmet || isRace).map((e) => {
    const values = seriesOf(h, metric, e.id);
    // A fallen empire's line stops on the turn it fell.
    return { e, values, drawn: values.slice(0, drawnLength(pg, h, e.id)) };
  });
  const unmet = pg.empires.filter((e) => e.unmet).length;
  const W = 360, H = 200, pad = 4;
  const turns = Math.max(1, pg.lastTurn - pg.firstTurn);
  const target = metric === 'vp' ? pg.target : null;
  const max = Math.max(1, target ?? 0, ...lines.flatMap((l) => l.drawn));
  const x = (i: number) => pad + ((W - 2 * pad) * i) / turns;
  const y = (v: number) => H - pad - ((H - 2 * pad) * v) / max;
  const path = (values: number[]) => values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join('');
  const final = (values: number[]) => values.at(-1) ?? 0;
  return <>
    {/* Icons only, in two rows when one would make them narrower than 44 px; the chosen measure is named over the chart. */}
    <div className="m-gr-metrics" role="radiogroup" aria-label="Measure" style={{ '--cols': metrics.length > 7 ? Math.ceil(metrics.length / 2) : metrics.length } as CSSProperties}>
      {metrics.map((m) => <button key={m} type="button" role="radio" aria-checked={metric === m} aria-label={METRICS[m].label} className={metric === m ? 'on' : undefined} onClick={() => { feel.select(); setMetric(m); }}>
        <Glyph name={METRICS[m].icon} size={20} /></button>)}
    </div>
    <h2 className="m-gr-head" data-testid="report-metric">{METRICS[metric].label}</h2>
    <figure className="m-gr-chart" data-testid="report-chart">
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label={`${METRICS[metric].label} of every empire over the game`}>
        <line x1={pad} x2={W - pad} y1={H - pad} y2={H - pad} className="axis" />
        {target ? <line x1={pad} x2={W - pad} y1={y(target)} y2={y(target)} className="target" /> : null}
        {lines.filter((l) => !l.e.mine).map((l) => <path key={l.e.id} d={path(l.drawn)} stroke={l.e.ink} className={focus !== null && focus !== l.e.id ? 'dim' : undefined} />)}
        {lines.filter((l) => l.e.mine).sort((a, b) => Number(a.e.id === view.me) - Number(b.e.id === view.me)).map((l) => <path key={l.e.id} d={path(l.drawn)} stroke={l.e.ink} className={`mine${focus !== null && focus !== l.e.id ? ' dim' : ''}`} />)}
      </svg>
      <figcaption><span>Turn {pg.firstTurn}</span><span>{target ? `VP each turn · target ${target}` : `${isRace && pg.decidedOnScore && !live ? 'The score decided the game. ' : ''}${METRICS[metric].note}`}</span><span>Turn {pg.lastTurn}</span></figcaption>
    </figure>
    <ol className="m-gr-rows compact" aria-label={live ? 'Now' : 'At the end'}>
      {lines.filter((l) => !l.e.unmet).sort((a, b) => final(b.values) - final(a.values)).map((l) => <li key={l.e.id} className={l.e.mine ? 'mine' : undefined}>
        <button type="button" aria-pressed={focus === l.e.id} onClick={() => setFocus(focus === l.e.id ? null : l.e.id)}>
          <i style={{ background: l.e.ink }} /><p><b>{l.e.label}</b></p><b className="m-gr-val">{fmt(final(l.values))}</b>
        </button>
      </li>)}
    </ol>
    {unmet > 0 && <p className="m-gr-key">{unmet === 1 ? '1 empire' : `${unmet} empires`} not met yet</p>}
  </>;
}

/** Each empire's wars, and the cities it took and lost. `empty`: what to say when nobody fought. */
function Tallies({ pg, empty }: { pg: PostGame; empty?: string }) {
  const fought = pg.stats.filter((r) => r.wars || r.captured || r.lost);
  if (!fought.length) return empty ? <p className="m-plate-lines">{empty}</p> : null;
  return <>
    <p className="m-gr-key"><Icon name="ui-tally-battle" size={14} /> wars · <Icon name="ui-tally-city" size={14} /> cities taken and lost</p>
    <ol className="m-gr-rows compact" aria-label="Wars and cities" data-testid="report-battles">
      {fought.map((r) => <li key={r.empire.id} className={r.empire.mine ? 'mine' : undefined}>
        <Portrait faction={r.empire.faction} size={28} /><p><b>{r.empire.label}</b></p>
        <span className="m-gr-tally" aria-label={`${r.wars} wars, ${r.captured} cities taken, ${r.lost} lost`}>
          <span><Icon name="ui-tally-battle" size={14} />{r.wars}</span>
          {(r.captured > 0 || r.lost > 0) && <span><Icon name="ui-tally-city" size={14} />{r.captured > 0 && <span className="m-pos">+{r.captured}</span>}{r.lost > 0 && <span className="m-neg">−{r.lost}</span>}</span>}
        </span>
      </li>)}
    </ol>
  </>;
}

/** The wars and the cities taken, in order, and each empire's tally of them. */
function Battles({ pg }: { pg: PostGame }) {
  return <>
    <Tallies pg={pg} />
    {pg.markers.length > 0 ? <ul className="m-gr-rows story" data-testid="report-markers">
      {pg.markers.map((m, i) => <li key={i} className={m.mine ? 'mine' : undefined}><Icon name={m.lane === 'war' ? 'ui-tally-battle' : 'ui-tally-city'} size={20} />
        <p>{m.text.replace(/^Turn \d+: /, '')}</p><span className="m-mut">Turn {m.turn}</span></li>)}
    </ul> : <p className="m-plate-lines">No wars were fought this game.</p>}
  </>;
}
