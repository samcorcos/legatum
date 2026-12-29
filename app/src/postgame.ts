// The post-game report's model: thin typed wrapper over `crates/client/src/postgame.rs` (precomputed
// worker report while main is deferred, direct `Game.player_game_report` when backed by a synced live
// engine, else narrow `PostGameInput` via `Game.client_call`), plus chart metadata and tiny
// presentation helpers (`seriesOf`, `drawnLength`, `eraAt`, `timelineByEra`).
import { ERA_NAMES } from './data';
import { unmetSeats } from './empires';
import { liveReportEngineFor, precomputedReportFor } from './settlement';
import { playerInk } from './theme';
import type { Chronicle, Faction, GameHistory, PlayerId, PlayerView, TeamId } from './types';
import { clientCall } from './wasmClient';

export type Metric = 'score' | 'vp' | 'cities' | 'territory' | 'population' | 'production' | 'science' | 'techs' | 'gold' | 'army';

export const METRICS: Record<Metric, { label: string; short: string; icon: string; note: string }> = {
  score: { label: 'Score', short: 'Score', icon: 'ui-statistics', note: 'Score at the end of each turn' },
  vp: { label: 'VP', short: 'VP', icon: 'vp', note: 'VP at the end of each turn' },
  cities: { label: 'Cities', short: 'Cities', icon: 'city', note: 'Cities held at the end of each turn' },
  territory: { label: 'Territory', short: 'Tiles', icon: 'improvement-pasture', note: 'Tiles owned at the end of each turn' },
  population: { label: 'Population', short: 'Population', icon: 'title-most-populous', note: 'Population of all cities' },
  production: { label: 'Production', short: 'Production', icon: 'yield-production', note: 'Production made by all cities each turn' },
  science: { label: 'Science', short: 'Science', icon: 'yield-science', note: 'Science produced each turn' },
  techs: { label: 'Technologies', short: 'Technologies', icon: 'title-most-advanced', note: 'Technologies known at the end of each turn' },
  gold: { label: 'Gold', short: 'Gold', icon: 'yield-gold', note: 'Gold in the treasury at the end of each turn' },
  army: { label: 'Army points', short: 'Army points', icon: 'title-strongest-army', note: 'Army points at the end of each turn' },
};
/** The "Empires over time" chart's choices, in the order its switcher lists them. */
export const GROWTH_METRICS: Metric[] = ['cities', 'territory', 'population', 'production', 'science', 'techs', 'gold', 'army'];

/** The chart's choices this record can draw. */
export function growthMetrics(history: GameHistory): Metric[] {
  return GROWTH_METRICS.filter((m) => history.empires.some((e) => (e?.[m]?.length ?? 0) > 0));
}

export interface ReportEmpire {
  id: PlayerId;
  team: TeamId;
  faction: Faction;
  name: string;
  label: string;
  ink: string;
  mine: boolean;
  winner: boolean;
  alive: boolean;
  fell?: number;
  /** Not met yet: only its line on the race chart is shown, under no name. */
  unmet?: boolean;
}

export interface EraBand {
  era: number;
  name: string;
  turn: number;
  by: PlayerId | null;
}

export type LaneKind = 'war' | 'capture';
export interface Marker {
  turn: number;
  lane: LaneKind;
  icon: string;
  text: string;
  who: PlayerId | null;
  mine: boolean;
}

type Tone = 'mine' | 'against' | 'neutral';
export interface TimelineEntry {
  turn: number;
  kind: Chronicle['kind'];
  icon: string;
  text: string;
  who: PlayerId[];
  tone: Tone;
  yours: boolean;
  major: boolean;
  size: number;
}

export interface StoryEntry {
  turn: number;
  icon: string;
  text: string;
  tone: Tone;
  mark: string;
}

export interface StatRow {
  empire: ReportEmpire;
  score: number;
  vp: number;
  peakVp: number;
  cities: number;
  peakCities: number;
  population: number;
  science: number;
  production: number;
  techs: number;
  peakArmy: number;
  founded: number;
  captured: number;
  lost: number;
  wars: number;
}

export interface PostGame {
  firstTurn: number;
  lastTurn: number;
  scored: boolean;
  decidedOnScore: boolean;
  empires: ReportEmpire[];
  target: number | null;
  eras: EraBand[];
  markers: Marker[];
  timeline: TimelineEntry[];
  story: StoryEntry[];
  stats: StatRow[];
  partial: boolean;
  neutral: boolean;
}

type RustStatRow = Pick<StatRow, 'score' | 'vp' | 'cities' | 'population' | 'science' | 'production' | 'techs' | 'founded' | 'captured' | 'lost' | 'wars'> & {
  empire_id: PlayerId; peak_vp: number; peak_cities: number; peak_army: number;
};

type RustGameReport = Pick<PostGame, 'target' | 'partial' | 'neutral' | 'empires' | 'eras' | 'markers' | 'timeline' | 'story'> & {
  first_turn: number; last_turn: number; scored: boolean; decided_on_score: boolean; stats: RustStatRow[];
};

/** One series of one empire, cut short after it fell (a fallen empire's line ends where it died). */
export function seriesOf(history: GameHistory, metric: Metric, id: PlayerId): number[] {
  return history.empires[id]?.[metric] ?? [];
}

/**
 * What the race chart plots: the score when it decides the game and every empire has one for every recorded turn,
 * otherwise VP. A missing score is never drawn as 0.
 */
export function raceMetric(pg: PostGame, history: GameHistory): 'score' | 'vp' {
  const turns = pg.lastTurn - pg.firstTurn + 1;
  return pg.decidedOnScore && turns > 0 && pg.empires.every((e) => seriesOf(history, 'score', e.id).length === turns) ? 'score' : 'vp';
}

/** The last index of a series to draw: an eliminated empire's line stops at the turn it fell. */
export function drawnLength(pg: PostGame, history: GameHistory, id: PlayerId): number {
  const n = seriesOf(history, 'vp', id).length;
  const e = pg.empires.find((x) => x.id === id);
  return e?.fell !== undefined ? Math.max(0, Math.min(n, e.fell - history.first_turn + 1)) : n;
}

/** True when `view` carries a non-empty recorded history suitable for building a post-game report. */
export function hasPostGame(view: PlayerView | null | undefined): boolean {
  const h = view?.history;
  return Boolean(h && h.empires.length && h.empires[0]?.vp.length);
}

export function postGame(view: PlayerView, { neutral = false }: { neutral?: boolean } = {}): PostGame | null {
  if (!hasPostGame(view)) return null;
  const h = view.history!;
  // The engine's own report is the finished game's: during play the record in the view is all there is.
  const precomputed = view.finished ? precomputedReportFor(view, neutral) : null;
  let raw: RustGameReport | null;
  if (precomputed !== null) {
    raw = JSON.parse(precomputed) as RustGameReport | null;
  } else {
    const live = view.finished ? liveReportEngineFor(view) : null;
    if (live?.engine.player_game_report) {
      raw = JSON.parse(live.engine.player_game_report(live.player, neutral, true)) as RustGameReport | null;
    } else {
      // Fallback for online guests, replays, deferred views without a precomputed perspective, and
      // standalone views without a live `WasmGame`: send only the narrow `PostGameInput` subset
      // (omitting map tiles, units, cities, replay deltas, and unused chart series) and request
      // compact output.
      const input = {
        me: view.me,
        team: view.team,
        finished: view.finished,
        winner: view.winner ?? null,
        players: view.players.map((p) => ({
          id: p.id,
          name: p.name,
          faction: p.faction,
          team: p.team,
          alive: p.alive,
          ...(p.score?.length ? { score: p.score } : {}),
        })),
        standings: (view.standings ?? []).map((s) => ({ members: s.members, target: s.target })),
        history: {
          first_turn: h.first_turn,
          empires: h.empires.map((e) => ({
            vp: e.vp,
            cities: e.cities,
            population: e.population,
            science: e.science,
            army: e.army,
            techs: e.techs,
            ...(e.era?.length ? { era: e.era } : {}),
            ...(e.production?.length ? { production: e.production } : {}),
          })),
          ...(h.chronicle?.length ? { chronicle: h.chronicle } : {}),
        },
      };
      raw = clientCall<RustGameReport | null>(
        input,
        neutral ? { m: 'game_report', neutral: true, compact: true } : { m: 'game_report', compact: true },
      );
    }
  }
  if (!raw) return null;
  const empires = raw.empires.map((e) => ({ ...e, ink: playerInk(e.id) }));
  const byId = new Map(empires.map((e) => [e.id, e]));
  return {
    firstTurn: raw.first_turn,
    lastTurn: raw.last_turn,
    scored: raw.scored,
    decidedOnScore: raw.decided_on_score,
    empires,
    target: raw.target,
    eras: raw.eras,
    markers: raw.markers,
    timeline: raw.timeline,
    story: raw.story,
    stats: raw.stats.map((s) => ({
      empire: byId.get(s.empire_id)!,
      score: s.score,
      vp: s.vp,
      peakVp: s.peak_vp,
      cities: s.cities,
      peakCities: s.peak_cities,
      population: s.population,
      science: s.science,
      production: s.production,
      techs: s.techs,
      peakArmy: s.peak_army,
      founded: s.founded,
      captured: s.captured,
      lost: s.lost,
      wars: s.wars,
    })),
    partial: raw.partial,
    neutral: raw.neutral,
  };
}

/** Whether there is a line to draw: two turns played, so two points on it. */
export function hasCharts(view: PlayerView): boolean {
  return (view.history?.empires[0]?.vp.length ?? 0) > 1;
}

/**
 * The charts during play: the report over the record so far, with every empire you have not met unnamed. Its events
 * (whose cities are not named) only feed the statistics.
 */
export function liveCharts(view: PlayerView, { neutral = false }: { neutral?: boolean } = {}): PostGame | null {
  const pg = hasCharts(view) ? postGame(view, { neutral }) : null;
  if (!pg) return null;
  const hidden = neutral ? new Set<PlayerId>() : unmetSeats(view);
  const empires = pg.empires.map((e) => (hidden.has(e.id) ? { ...e, name: NOT_MET, label: NOT_MET, ink: UNMET_INK, unmet: true } : e));
  // The empires you know first, each group in the report's order.
  empires.sort((a, b) => Number(!!a.unmet) - Number(!!b.unmet));
  return { ...pg, empires, stats: pg.stats.filter((r) => !hidden.has(r.empire.id)), markers: [], timeline: [], story: [] };
}
const NOT_MET = 'Not met yet';
const UNMET_INK = '#9a8f7c';

/** Era of a turn: the last band begun at or before it (1 = the first era). */
export function eraAt(bands: EraBand[], turn: number): number {
  let era = 1;
  for (const b of bands) if (b.turn <= turn) era = b.era;
  return era;
}

/** The chronicle grouped by era, newest era last, for the timeline's headings. */
export function timelineByEra(pg: PostGame, entries: TimelineEntry[]): { era: number; name: string; from: number; to: number; entries: TimelineEntry[] }[] {
  const groups = new Map<number, TimelineEntry[]>();
  for (const t of entries) {
    const era = eraAt(pg.eras, t.turn);
    if (!groups.has(era)) groups.set(era, []);
    groups.get(era)!.push(t);
  }
  const start = (era: number) => (era === 1 ? pg.firstTurn : pg.eras.find((b) => b.era === era)?.turn ?? pg.firstTurn);
  const eras = [...groups.keys()].sort((a, b) => a - b);
  return eras.map((era) => {
    const next = pg.eras.find((b) => b.era > era);
    return { era, name: ERA_NAMES[era - 1] ?? `Era ${era}`, from: start(era), to: next ? next.turn - 1 : pg.lastTurn, entries: groups.get(era)! };
  });
}
