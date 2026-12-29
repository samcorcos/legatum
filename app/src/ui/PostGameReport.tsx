// The post-game report, Civ-style: the VP race over the whole game (the headline), each empire's cities,
// population, Science, Gold and military over time, a timeline of the landmark events, and a statistics table.
// Everything comes from the core's recorded history (`PlayerView.history`). ChartsDialog.tsx shows the charts and the
// statistics during play too.
import { useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type ReactNode, type Ref } from 'react';
import { useCoarsePointer } from './useCoarsePointer';
import { keepNameTogether } from './nameWrap';
import { Star } from '../brand/ornaments';
import { METRICS, drawnLength, growthMetrics, raceMetric, seriesOf, timelineByEra, type Metric, type PostGame, type ReportEmpire, type StatRow } from '../postgame';
import { playerColor } from '../theme';
import type { PlayerId, PlayerPublic, PlayerView } from '../types';
import { Amounts } from './Amounts';
import { Glyph, RingMedallion } from './ringMedallion';
import { HistoryChart, fmtInt, type ChartLine } from './HistoryChart';
import { PortraitFrame, PortraitRoundel, Ribbon } from './premium';
import type { RevealTone } from './GameReveal';
import { useGame } from '../store';
import { playTimeReportLine, playTimeSummary } from '../playTime';
import { hasMapReplay } from '../mapReplay';
import { MapReplay } from './MapReplay';

export type Tab = 'race' | 'map' | 'growth' | 'timeline' | 'stats';
export const POSTGAME_ARMY_TEXT = 'highest army points reached';
export const TABS: { id: Tab; label: string; icon: string }[] = [
  { id: 'race', label: 'Victory race', icon: 'vp' },
  { id: 'map', label: 'Map replay', icon: 'emblem-founded' },
  { id: 'growth', label: 'Empires over time', icon: 'emblem-growth' },
  { id: 'timeline', label: 'Timeline', icon: 'emblem-milestone' },
  { id: 'stats', label: 'Statistics', icon: 'ui-statistics' },
];

/** The chart's height from the space its panel actually has (so 1000x600 and 1440x900 both fill without scrolling). */
function useHeight(min = 200) {
  const ref = useRef<HTMLDivElement>(null);
  const [h, setH] = useState(320);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setH(Math.max(min, Math.floor(el.clientHeight)));
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [min]);
  return [ref, h] as const;
}

function Legend({ empires, values, focus, onFocus, unit, live }: { empires: ReportEmpire[]; values: (id: PlayerId) => number; focus: PlayerId | null; onFocus(id: PlayerId | null): void; unit: string; live: boolean }) {
  const unmet = empires.filter((e) => e.unmet).length;
  return (
    <div className="pg-legend" role="list" aria-label="Empires">
      {empires.filter((e) => !e.unmet).map((e) => (
        <button key={e.id} type="button" role="listitem" className={`pg-key ${e.mine ? 'mine' : ''} ${focus === e.id ? 'on' : ''} ${focus !== null && focus !== e.id ? 'dim' : ''}`}
          aria-pressed={focus === e.id} onClick={() => onFocus(focus === e.id ? null : e.id)} title={`${e.name}: ${fmtInt(values(e.id))} ${unit} ${live ? 'now' : 'at the end'}`}>
          <i style={{ background: e.ink }} />
          <PortraitRoundel faction={e.faction} size={20} color={playerColor(e.id)} fallen={!e.alive} />
          <span className="pg-key-name">{keepNameTogether(e.label)}{e.winner && <Star size={8} className="pg-key-star" />}</span>
          <b>{fmtInt(values(e.id))}</b>
        </button>
      ))}
      {unmet > 0 && <p className="pg-unmet" role="listitem">{unmet === 1 ? '1 empire' : `${unmet} empires`} not met yet</p>}
    </div>
  );
}

function lines(pg: PostGame, view: PlayerView, metric: Metric): ChartLine[] {
  const h = view.history!;
  // An empire you have not met has no line but the race's.
  return pg.empires.filter((e) => !e.unmet || metric === 'vp' || metric === 'score').map((empire) => ({ empire, values: seriesOf(h, metric, empire.id), drawn: drawnLength(pg, h, empire.id) }));
}

export function RaceTab({ pg, view, focus, onFocus }: { pg: PostGame; view: PlayerView; focus: PlayerId | null; onFocus(id: PlayerId | null): void }) {
  const [box, height] = useHeight(180);
  const touch = useCoarsePointer();
  const metric = raceMetric(pg, view.history!);
  const showScore = metric === 'score';
  const m = METRICS[metric];
  const data = useMemo(() => lines(pg, view, metric), [pg, view, metric]);
  const finalVp = (id: PlayerId) => seriesOf(view.history!, 'vp', id).at(-1) ?? 0;
  const live = !view.finished;
  const finalScores = useMemo(() => new Map(pg.stats.map((r) => [r.empire.id, r.score])), [pg.stats]);
  return (
    <div className="pg-tab pg-race" role="tabpanel" aria-label="Victory race">
      <div className="pg-plot">
        <div className="pg-chart" ref={box}>
          <HistoryChart first={pg.firstTurn} last={pg.lastTurn} lines={data} eras={pg.eras} target={showScore ? null : pg.target} step={!showScore} height={height}
            label={`${m.label} of every empire over the game`} unit={m.short} markers={live ? undefined : pg.markers} focus={focus} onFocus={onFocus} />
        </div>
        <Legend empires={pg.empires} values={pg.scored ? (id) => finalScores.get(id) ?? 0 : finalVp} focus={focus} onFocus={onFocus} unit={pg.scored ? 'score' : 'VP'} live={live} />
      </div>
      <p className="pg-note">
        {showScore ? `${live ? '' : 'The score decided the game. '}${m.note}.` : live ? `${pg.scored ? 'Scores are on the right. The chart shows ' : ''}VP at the end of each turn.` : pg.decidedOnScore ? 'The score decided the game; final scores are on the right. The chart shows VP at the end of each turn.'
          : pg.scored ? 'Final scores are on the right. The chart shows VP at the end of each turn.' : 'VP at the end of each turn.'} Bands are the eras, from the turn the first empire {live ? 'you know ' : ''}entered each one. {!live && 'Marks below: wars declared, cities captured. '}{touch ? `Touch the chart for every empire’s ${showScore ? 'score' : 'VP'} on that turn; tap an empire to pick out its line.` : `Point at the chart for every empire’s ${showScore ? 'score' : 'VP'} on that turn; click an empire on the right to pick out its line.`}
      </p>
    </div>
  );
}

export function GrowthTab({ pg, view, focus, onFocus }: { pg: PostGame; view: PlayerView; focus: PlayerId | null; onFocus(id: PlayerId | null): void }) {
  const choices = useMemo(() => growthMetrics(view.history!), [view.history]);
  const [metric, setMetric] = useState<Metric>('cities');
  const [box, height] = useHeight(160);
  const touch = useCoarsePointer();
  const data = useMemo(() => lines(pg, view, metric), [pg, view, metric]);
  const final = (id: PlayerId) => seriesOf(view.history!, metric, id).at(-1) ?? 0;
  const m = METRICS[metric];
  return (
    <div className="pg-tab pg-growth" role="tabpanel" aria-label="Empires over time">
      <div className="pg-switch" role="radiogroup" aria-label="Measure">
        {choices.map((k) => (
          <button key={k} type="button" role="radio" aria-checked={metric === k} className={`pg-seg ${metric === k ? 'on' : ''}`} onClick={() => setMetric(k)}>
            <Glyph name={METRICS[k].icon} size={15} /> {METRICS[k].label}
          </button>
        ))}
      </div>
      <div className="pg-plot">
        <div className="pg-chart" ref={box}>
          <HistoryChart first={pg.firstTurn} last={pg.lastTurn} lines={data} eras={pg.eras} height={height}
            label={`${m.label} of every empire over the game`} unit={m.short} focus={focus} onFocus={onFocus} />
        </div>
        <Legend empires={pg.empires} values={final} focus={focus} onFocus={onFocus} unit={m.short} live={!view.finished} />
      </div>
      <p className="pg-note">{m.note}. {touch ? 'Touch the chart for every empire’s number on that turn; tap an empire to pick out its line.' : 'Point at the chart for every empire\'s number on that turn; click an empire on the right to pick out its line.'}</p>
    </div>
  );
}

function TimelineTab({ pg, view }: { pg: PostGame; view: PlayerView }) {
  const [mineOnly, setMineOnly] = useState(true);
  const entries = pg.timeline.filter((t) => !mineOnly || t.yours || t.major);
  const groups = timelineByEra(pg, entries);
  const faction = (id: PlayerId) => view.players.find((p) => p.id === id)?.faction;
  return (
    <div className="pg-tab pg-timeline" role="tabpanel" aria-label="Timeline">
      <div className="pg-switch" role="radiogroup" aria-label="Which events">
        <button type="button" role="radio" aria-checked={mineOnly} className={`pg-seg ${mineOnly ? 'on' : ''}`} onClick={() => setMineOnly(true)}>{pg.neutral ? 'Key events' : 'Your story'}</button>
        <button type="button" role="radio" aria-checked={!mineOnly} className={`pg-seg ${!mineOnly ? 'on' : ''}`} onClick={() => setMineOnly(false)}>Every empire</button>
        <span className="pg-count">{entries.length} events</span>
      </div>
      <div className="pg-scroll" tabIndex={0} aria-label="Events in turn order">
        {groups.map((g) => (
          <section key={g.era} className="pg-era">
            <h3><span>{g.name} era</span><small>turns {g.from}–{g.to}</small></h3>
            <ol>
              {g.entries.map((t, i) => (
                <li key={`${t.turn}-${i}`} className={`pg-event ${t.tone}`}>
                  <span className="pg-turn">{t.turn}</span>
                  <RingMedallion icon={t.icon} tone={t.tone === 'mine' ? 'gilt' : t.tone === 'against' ? 'bad' : 'neutral'} size={24} sign={t.tone === 'against' ? 'Against you' : undefined} />
                  <span className="pg-faces">
                    {t.who.slice(0, 2).map((id) => { const f = faction(id); return f ? <PortraitRoundel key={id} faction={f} size={20} color={playerColor(id)} /> : null; })}
                  </span>
                  <span className="pg-ev-text"><Amounts text={t.text} /></span>
                </li>
              ))}
            </ol>
          </section>
        ))}
        {!entries.length && <p className="pg-empty">No recorded events.</p>}
      </div>
    </div>
  );
}

const COLS: { key: keyof Omit<StatRow, 'empire'>; label: string; icon?: string; title: string }[] = [
  { key: 'score', label: 'Score', title: 'Score at the end' },
  { key: 'vp', label: 'VP', icon: 'vp', title: 'VP at the end' },
  { key: 'peakVp', label: 'Peak VP', icon: 'vp', title: 'Most VP held at any point' },
  { key: 'cities', label: 'Cities', icon: 'city', title: 'Cities at the end (most at any point below)' },
  { key: 'population', label: 'Population', icon: 'title-most-populous', title: 'Population at the end' },
  { key: 'production', label: 'Production', icon: 'yield-production', title: 'Production made over the whole game' },
  { key: 'science', label: 'Science', icon: 'yield-science', title: 'Science produced over the whole game' },
  { key: 'techs', label: 'Technologies', icon: METRICS.techs.icon, title: 'Technologies known at the end' },
  { key: 'peakArmy', label: 'Army', icon: METRICS.army.icon, title: `Army: ${POSTGAME_ARMY_TEXT}` },
  { key: 'founded', label: 'Founded', icon: 'mark-found', title: 'Cities founded' },
  { key: 'captured', label: 'Taken', icon: 'emblem-captured', title: 'Cities captured or razed' },
  { key: 'lost', label: 'Lost', icon: 'ui-alert', title: 'Cities lost to capture or razing' },
  { key: 'wars', label: 'Wars', icon: 'ui-tally-battle', title: 'Wars fought' },
];

export function StatsTab({ pg, playTime, live = false }: { pg: PostGame; playTime: ReturnType<typeof playTimeSummary>; live?: boolean }) {
  // A game recorded before Production was kept has no Production column.
  // A score game shows the score that decided it in place of Peak VP.
  const production = pg.stats.some((r) => r.production > 0);
  const cols = COLS.filter((c) => (c.key !== 'production' || production) && c.key !== (pg.scored ? 'peakVp' : 'score'));
  const best = Object.fromEntries(cols.map((c) => [c.key, Math.max(...pg.stats.map((r) => r[c.key]))]));
  return (
    <div className="pg-tab pg-stats" role="tabpanel" aria-label="Statistics">
      {playTime && <p className="pg-play-time">{playTimeReportLine(playTime)}</p>}
      <div className="pg-scroll" tabIndex={0}>
        <table className="pg-table">
          <thead>
            <tr>
              <th scope="col" className="pg-th-name">Empire</th>
              {cols.map((c) => <th key={c.key} scope="col" title={live ? c.title.replace('at the end', 'now').replace('the whole game', 'the game so far') : c.title}>{c.icon && <Glyph name={c.icon} size={14} />}<span>{c.label}</span></th>)}
            </tr>
          </thead>
          <tbody>
            {pg.stats.map((r) => (
              <tr key={r.empire.id} className={`${r.empire.mine ? 'mine' : ''} ${r.empire.winner ? 'win' : ''} ${r.empire.alive ? '' : 'out'}`}>
                <th scope="row">
                  <span className="pg-row-who">
                    <PortraitRoundel faction={r.empire.faction} size={24} color={playerColor(r.empire.id)} fallen={!r.empire.alive} />
                    <span>{keepNameTogether(r.empire.label)}{r.empire.winner && <Star size={8} className="pg-key-star" />}{r.empire.fell !== undefined && <small>Fell on turn {r.empire.fell}</small>}</span>
                  </span>
                </th>
                {cols.map((c) => (
                  <td key={c.key} className={r[c.key] === best[c.key] && r[c.key] > 0 ? 'best' : ''}>
                    {fmtInt(r[c.key])}{c.key === 'cities' && <small>/{r.peakCities}</small>}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      <p className="pg-note">Cities: held {live ? 'now' : 'at the end'} / most ever held. {pg.scored ? '' : 'Peak VP: most VP held at any point. '}{production ? 'Production and Science: totals' : 'Science: total'} for the {live ? 'game so far' : 'whole game'}. Army: {POSTGAME_ARMY_TEXT}. Taken and Lost: cities captured or razed. Bold is the highest in each column.{live && pg.empires.some((e) => e.unmet) ? ' Empires you have not met are left out.' : ''}</p>
    </div>
  );
}

export function ReportTabs({ tabs, active, onPick, firstRef }: { tabs: typeof TABS; active: Tab; onPick(tab: Tab): void; firstRef?: Ref<HTMLButtonElement> }) {
  const list = useRef<HTMLDivElement>(null);
  const onKey = (e: KeyboardEvent, i: number) => {
    const d = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!d) return;
    e.preventDefault();
    const j = (i + d + tabs.length) % tabs.length;
    onPick(tabs[j]!.id);
    list.current?.querySelectorAll<HTMLElement>('[role="tab"]')[j]?.focus();
  };
  return <div ref={list} className="pg-tabs" role="tablist" aria-label="Report">
    {tabs.map((t, i) => (
      <button key={t.id} ref={i === 0 ? firstRef : undefined} role="tab" type="button" aria-selected={active === t.id} tabIndex={active === t.id ? 0 : -1}
        className={`pg-tab-btn ${active === t.id ? 'on' : ''}`} onClick={() => onPick(t.id)} onKeyDown={(e) => onKey(e, i)} data-tab={t.id}>
        <Glyph name={t.icon} size={15} /> {t.label}
      </button>
    ))}
  </div>;
}

export function PostGameReport({
  view, pg, titleId, title, ribbon, reason, kicker, hero, tone, onTitle, onMap, onReplay, onContinue,
}: {
  view: PlayerView;
  pg: PostGame;
  titleId: string;
  title: string;
  ribbon: string;
  reason: string | null;
  kicker: string;
  hero: PlayerPublic[];
  tone: RevealTone;
  onTitle(): void;
  onMap(): void;
  onReplay(): void;
  onContinue?(): void;
}) {
  const client = useGame((s) => s.client);
  const playTime = playTimeSummary(client?.archive?.());
  const tabs = useMemo(() => (hasMapReplay(view) ? TABS : TABS.filter((t) => t.id !== 'map')), [view]);
  const [tab, setTab] = useState<Tab>('race');
  const activeTab: Tab = tabs.some((t) => t.id === tab) ? tab : 'race';
  const [focus, setFocus] = useState<PlayerId | null>(null);
  let body: ReactNode;
  if (activeTab === 'race') body = <RaceTab pg={pg} view={view} focus={focus} onFocus={setFocus} />;
  else if (activeTab === 'map') body = <MapReplay pg={pg} view={view} focus={focus} onFocus={setFocus} />;
  else if (activeTab === 'growth') body = <GrowthTab pg={pg} view={view} focus={focus} onFocus={setFocus} />;
  else if (activeTab === 'timeline') body = <TimelineTab pg={pg} view={view} />;
  else body = <StatsTab pg={pg} playTime={playTime} />;
  const lead: ReportEmpire | undefined = pg.empires.find((e) => e.id === hero[0]?.id);
  const more = <>
    {onContinue && <button className="btn" onClick={onContinue}>One more turn</button>}
    <button className="btn" onClick={onMap}>Keep looking at the map</button>
    <button className="btn quiet" onClick={onReplay}>Replay the reveal</button>
  </>;
  return (
    <div className={`pg pg-${tone}`} data-testid="postgame-report">
      <header className="pg-head">
        <div className="pg-hero">
          {hero.slice(0, 2).map((m) => <PortraitFrame key={m.id} faction={m.faction} fallen={tone === 'fallen'} crestSize={26} />)}
        </div>
        <div className="pg-title">
          <div className="go-kicker"><Star size={7} /> {kicker} · Game report <Star size={7} /></div>
          <div className="pg-title-line">
            <h1 id={titleId}>{title}</h1>
            <Ribbon tone={tone === 'fallen' ? 'red' : tone === 'draw' ? 'gilt' : 'ink'}>{ribbon}</Ribbon>
          </div>
          {reason && <p className="pg-reason"><Amounts text={reason} /></p>}
          {pg.partial && <p className="pg-partial">The record starts on turn {pg.firstTurn}: this game was saved before Legatum kept a history.</p>}
        </div>
        <ReportTabs tabs={tabs} active={activeTab} onPick={setTab} />
      </header>
      <div className="pg-body">{body}</div>
      <footer className="go-actions pg-actions">
        <button className="btn primary" onClick={onTitle}>Return to title</button>
        {more}
        {lead && <span className="pg-sign" aria-hidden="true"><Star size={7} /> {pg.lastTurn - pg.firstTurn + 1} turns recorded</span>}
      </footer>
    </div>
  );
}
