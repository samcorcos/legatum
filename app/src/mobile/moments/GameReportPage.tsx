// The game report on a phone (docs/design/phone-native/02-spec.md, section 15): a full page behind the end plate's
// Game report, in three parts, each one screen: Summary (the final standings and your story), Over time (one measure
// at a time, full width) and Battles (the wars and the cities that changed hands). Every number is one the core
// recorded (`postgame.ts`, shared with the desktop report).
import { useMemo, useState } from 'react';
import { leaderPortraitUrl } from '../../brand/ornaments';
import { feel } from '../../feel';
import { growthMetrics, METRICS, seriesOf, type Metric, type PostGame } from '../../postgame';
import type { PlayerId, PlayerView } from '../../types';
import { Glyph } from '../../ui/glyph';
import { Icon } from '../../ui/index';
import { isScoreGame, playerScore } from '../../score';

type Part = 'summary' | 'time' | 'battles';
const PARTS: { id: Part; label: string }[] = [{ id: 'summary', label: 'Summary' }, { id: 'time', label: 'Over time' }, { id: 'battles', label: 'Battles' }];
/** "Your story" keeps the lines about you and the game's turning points, at most this many. */
const STORY = 8;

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
    <div className="m-gr-body" role="tabpanel" aria-label={PARTS.find((p) => p.id === part)!.label}>
      {part === 'summary' ? <Summary pg={pg} view={view} /> : part === 'time' ? <OverTime pg={pg} view={view} /> : <Battles pg={pg} />}
    </div>
    <footer className="m-gr-dock">
      <button type="button" className="m-plate-link" onClick={() => { feel.select(); onMap(); }}>View the map</button>
      <button type="button" className="m-plate-go" data-primary-action onClick={() => { feel.select(); onTitle(); }}>{leave}</button>
    </footer>
  </section>;
}

function Summary({ pg, view }: { pg: PostGame; view: PlayerView }) {
  const scored = isScoreGame(view);
  const vp = new Map(pg.stats.map((r) => [r.empire.id, r.vp]));
  const scoreMap = new Map(view.players.map((p) => [p.id, playerScore(p)]));
  const standings = scored
    ? [...pg.empires].sort((a, b) => Number(b.winner) - Number(a.winner) || Number(b.alive) - Number(a.alive) || (scoreMap.get(b.id) ?? 0) - (scoreMap.get(a.id) ?? 0) || (vp.get(b.id) ?? 0) - (vp.get(a.id) ?? 0))
    : pg.empires;
  const story = pg.timeline.filter((t) => t.yours || t.major).slice(-STORY);
  return <>
    <ol className="m-gr-rows" aria-label="Final standings" data-testid="report-standings">
      {standings.map((e) => <li key={e.id} className={`${e.mine ? 'mine' : ''}${e.alive ? '' : ' fallen'}`}>
        <Portrait faction={e.faction} size={36} />
        <p><b>{e.label}</b><small>{e.winner ? 'Won the game' : e.fell !== undefined ? `Fell on turn ${e.fell}` : e.alive ? 'Still standing' : 'Fallen'}</small></p>
        <span className="m-gr-vp"><Icon name="vp" size={16} /><b>{scored ? fmt(scoreMap.get(e.id) ?? 0) : (vp.get(e.id) ?? 0)}</b></span>
      </li>)}
    </ol>
    {story.length > 0 && <>
      <h2 className="m-gr-head">Your story</h2>
      <ul className="m-gr-rows story" data-testid="report-story">
        {story.map((t, i) => <li key={i} className={t.tone}><span className="m-gr-dot"><Glyph name={t.icon} size={20} /></span><p>{t.text.replace(/^Turn \d+: /, '')}</p><span className="m-mut">Turn {t.turn}</span></li>)}
      </ul>
    </>}
  </>;
}

/** One measure at a time, full width: every empire's line, yours drawn heavier, the final values listed under it. */
function OverTime({ pg, view }: { pg: PostGame; view: PlayerView }) {
  const metrics: Metric[] = useMemo(() => ['vp', ...growthMetrics(view.history!)], [view]);
  const [metric, setMetric] = useState<Metric>('vp');
  const [focus, setFocus] = useState<PlayerId | null>(null);
  const h = view.history!;
  const lines = pg.empires.map((e) => ({ e, values: seriesOf(h, metric, e.id) }));
  const W = 360, H = 200, pad = 4;
  const turns = Math.max(1, pg.lastTurn - pg.firstTurn);
  const max = Math.max(1, ...lines.flatMap((l) => l.values));
  const x = (i: number) => pad + ((W - 2 * pad) * i) / turns;
  const y = (v: number) => H - pad - ((H - 2 * pad) * v) / max;
  const path = (values: number[]) => values.map((v, i) => `${i ? 'L' : 'M'}${x(i).toFixed(1)} ${y(v).toFixed(1)}`).join('');
  const final = (values: number[]) => values.at(-1) ?? 0;
  return <>
    {/* One row of icons (seven fit at 320 px); the chosen measure is named over the chart. */}
    <div className="m-gr-metrics" role="radiogroup" aria-label="Measure">
      {metrics.map((m) => <button key={m} type="button" role="radio" aria-checked={metric === m} aria-label={METRICS[m].label} className={metric === m ? 'on' : undefined} onClick={() => { feel.select(); setMetric(m); }}>
        <Glyph name={METRICS[m].icon} size={20} /></button>)}
    </div>
    <h2 className="m-gr-head" data-testid="report-metric">{METRICS[metric].label}</h2>
    <figure className="m-gr-chart" data-testid="report-chart">
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label={`${METRICS[metric].label} of every empire over the game`}>
        <line x1={pad} x2={W - pad} y1={H - pad} y2={H - pad} className="axis" />
        {metric === 'vp' && pg.target ? <line x1={pad} x2={W - pad} y1={y(pg.target)} y2={y(pg.target)} className="target" /> : null}
        {lines.filter((l) => !l.e.mine).map((l) => <path key={l.e.id} d={path(l.values)} stroke={l.e.ink} className={focus !== null && focus !== l.e.id ? 'dim' : undefined} />)}
        {lines.filter((l) => l.e.mine).map((l) => <path key={l.e.id} d={path(l.values)} stroke={l.e.ink} className={`mine${focus !== null && focus !== l.e.id ? ' dim' : ''}`} />)}
      </svg>
      <figcaption><span>Turn {pg.firstTurn}</span><span>{METRICS[metric].note}</span><span>Turn {pg.lastTurn}</span></figcaption>
    </figure>
    <ol className="m-gr-rows compact" aria-label="At the end">
      {[...lines].sort((a, b) => final(b.values) - final(a.values)).map((l) => <li key={l.e.id} className={l.e.mine ? 'mine' : undefined}>
        <button type="button" aria-pressed={focus === l.e.id} onClick={() => setFocus(focus === l.e.id ? null : l.e.id)}>
          <i style={{ background: l.e.ink }} /><p><b>{l.e.label}</b></p><b className="m-gr-val">{fmt(final(l.values))}</b>
        </button>
      </li>)}
    </ol>
  </>;
}

/** The wars and the cities taken, in order, and each empire's tally of them. */
function Battles({ pg }: { pg: PostGame }) {
  const fought = pg.stats.filter((r) => r.wars || r.captured || r.lost);
  return <>
    {fought.length > 0 && <p className="m-gr-key"><Icon name="ui-tally-battle" size={14} /> wars · <Icon name="ui-tally-city" size={14} /> cities taken and lost</p>}
    {fought.length > 0 && <ol className="m-gr-rows compact" aria-label="Wars and cities" data-testid="report-battles">
      {fought.map((r) => <li key={r.empire.id} className={r.empire.mine ? 'mine' : undefined}>
        <Portrait faction={r.empire.faction} size={28} /><p><b>{r.empire.label}</b></p>
        <span className="m-gr-tally" aria-label={`${r.wars} wars, ${r.captured} cities taken, ${r.lost} lost`}>
          <span><Icon name="ui-tally-battle" size={14} />{r.wars}</span>
          {(r.captured > 0 || r.lost > 0) && <span><Icon name="ui-tally-city" size={14} />{r.captured > 0 && <span className="m-pos">+{r.captured}</span>}{r.lost > 0 && <span className="m-neg">−{r.lost}</span>}</span>}
        </span>
      </li>)}
    </ol>}
    {pg.markers.length > 0 ? <ul className="m-gr-rows story" data-testid="report-markers">
      {pg.markers.map((m, i) => <li key={i} className={m.mine ? 'mine' : undefined}><Icon name={m.lane === 'war' ? 'ui-tally-battle' : 'ui-tally-city'} size={20} />
        <p>{m.text.replace(/^Turn \d+: /, '')}</p><span className="m-mut">Turn {m.turn}</span></li>)}
    </ul> : <p className="m-plate-lines">No wars were fought this game.</p>}
  </>;
}
