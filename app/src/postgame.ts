// The post-game report's model: the core's recorded history (`PlayerView.history`, present only once a game is
// finished) arranged for the charts, the timeline and the statistics table. Presentation only: every number is
// one the core recorded; this file only picks, sums, ranks and words them.
import { cardName, cardVp } from './ageCards';
import { gameWonReason } from './gameOutcome';
import { victorySuffix } from './victoryReason';
import { ageName, ERA_NAMES, eraWords, FACTION_GOAL, itemName, theName } from './data';
import { empireNameOf } from './empires';
import { playerInk } from './theme';
import { WONDER_INFO } from './wonders';
import { pluralPeople, upperFirst } from './plural';
import { withThe } from './resources';
import { isScoreGame, playerScore } from './score';
import type { Chronicle, Faction, GameHistory, PlayerId, PlayerView, TeamId } from './types';

export type Metric = 'vp' | 'cities' | 'territory' | 'population' | 'production' | 'science' | 'techs' | 'gold' | 'army';

export const METRICS: Record<Metric, { label: string; short: string; icon: string; note: string }> = {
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

/** Whether the record holds a series at all: a game recorded before Production and Territory were kept has none. */
export function recorded(history: GameHistory, metric: Metric): boolean {
  return history.empires.some((e) => (e?.[metric]?.length ?? 0) > 0);
}

/** The chart's choices this record can draw. */
export function growthMetrics(history: GameHistory): Metric[] {
  return GROWTH_METRICS.filter((m) => recorded(history, m));
}

export interface ReportEmpire {
  id: PlayerId;
  team: TeamId;
  faction: Faction;
  /** The empire's name as every surface writes it ("Switzerland", or "Switzerland · AI 5" for a twin). */
  name: string;
  /** "You" for the viewer, else the name. */
  label: string;
  /** Parchment-safe seat ink for lines and marks. */
  ink: string;
  mine: boolean;
  winner: boolean;
  alive: boolean;
  /** The turn the empire fell, if it did. */
  fell?: number;
}

export interface EraBand {
  /** 1-based era (2 Classical .. 9 Future). */
  era: number;
  name: string;
  /** The turn the first empire entered it. */
  turn: number;
  by: PlayerId | null;
}

export type LaneKind = 'war' | 'capture';
export interface Marker {
  turn: number;
  lane: LaneKind;
  icon: string;
  text: string;
  /** Whose mark it is (its colour). */
  who: PlayerId | null;
  mine: boolean;
}

type Tone = 'mine' | 'against' | 'neutral';
export interface TimelineEntry {
  turn: number;
  kind: Chronicle['kind'];
  icon: string;
  text: string;
  /** Empires the line is about (their portraits lead the line). */
  who: PlayerId[];
  tone: Tone;
  /** Involves the viewer (or the viewer's team). */
  yours: boolean;
  /** A turning point of the whole game (shown in "Your story" even when it is not yours). */
  major: boolean;
  /** How big a moment it is: 0 the ending and the hold that won it, 1 what you won and lost, 2 your wars and the world's turning points, 3 the rest. */
  size: number;
}

/** The phone report's "Your story" is at most this many lines. */
const STORY = 8;

/**
 * "Your story" on the phone: the game's biggest moments about you or the whole game, in turn order. Among moments of one
 * size the first of each kind comes before any second (the first city taken before the fifth), then the earlier turn.
 */
export function storyOf(timeline: TimelineEntry[]): TimelineEntry[] {
  const seen = new Map<string, number>();
  return timeline.filter((t) => t.yours || t.major).map((entry, at) => {
    const kind = `${entry.kind} ${entry.tone}`, nth = seen.get(kind) ?? 0;
    seen.set(kind, nth + 1);
    return { entry, at, nth };
  }).sort((a, b) => a.entry.size - b.entry.size || a.nth - b.nth || a.at - b.at)
    .slice(0, STORY).sort((a, b) => a.at - b.at).map(({ entry }) => entry);
}

function sizeOf(c: Chronicle, yours: boolean, fellYou: boolean): number {
  if (c.kind === 'Won' || c.kind === 'Drawn' || fellYou) return 0;
  if (c.kind === 'Captured' || (c.kind === 'Razed' && !c.ordered) || c.kind === 'Objective' || MAJOR.has(c.kind)) return yours ? 1 : 2;
  return c.kind === 'War' || (c.kind === 'Era' && c.first) ? 2 : 3;
}

const MAJOR = new Set<Chronicle['kind']>(['Won', 'Drawn', 'Eliminated', 'HoldStarted', 'HoldBroken', 'GreatWork', 'Goal']);

export interface StatRow {
  empire: ReportEmpire;
  /** The final score (0 unless the game was decided on score). */
  score: number;
  vp: number;
  peakVp: number;
  cities: number;
  peakCities: number;
  population: number;
  /** Science produced over the whole game. */
  science: number;
  /** Production made over the whole game (0 when the record has none). */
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
  /** A score game (Blitz): empires rank by final score. */
  scored: boolean;
  /** The score decided it: false when a score game ended early (a VP hold, the last capital or the last team standing). */
  decidedOnScore: boolean;
  /** Ordered: winners first, then by final score in a score game, then by final VP, then (in a score game) by population, then seat. */
  empires: ReportEmpire[];
  /** The VP target the chart draws: null when the score decided the game, or when a team is more than one empire (its target means nothing over single empires' lines). */
  target: number | null;
  eras: EraBand[];
  markers: Marker[];
  timeline: TimelineEntry[];
  stats: StatRow[];
  /** Whether the record starts mid-game (a save from before history was kept). */
  partial: boolean;
  /** True in AI-vs-AI observer games where no seat is "You". */
  neutral: boolean;
}


/** One series of one empire, cut short after it fell (a fallen empire's line ends where it died). */
export function seriesOf(history: GameHistory, metric: Metric, id: PlayerId): number[] {
  return history.empires[id]?.[metric] ?? [];
}

/** The last index of a series to draw: an eliminated empire's line stops at the turn it fell. */
export function drawnLength(pg: PostGame, history: GameHistory, id: PlayerId): number {
  const n = seriesOf(history, 'vp', id).length;
  const e = pg.empires.find((x) => x.id === id);
  return e?.fell !== undefined ? Math.max(0, Math.min(n, e.fell - history.first_turn + 1)) : n;
}

export function postGame(view: PlayerView, { neutral = false }: { neutral?: boolean } = {}): PostGame | null {
  const h = view.history;
  if (!h || !h.empires.length || !h.empires[0]?.vp.length) return null;
  const n = h.empires[0].vp.length;
  const lastTurn = h.first_turn + n - 1;
  const chronicle = h.chronicle ?? [];
  const myTeam = view.team;
  const fell = new Map<PlayerId, number>();
  for (const c of chronicle) if (c.kind === 'Eliminated' && !fell.has(c.player)) fell.set(c.player, c.turn);
  const last = (id: PlayerId, m: Metric) => seriesOf(h, m, id).at(-1) ?? 0;
  const scored = isScoreGame(view);
  const decidedOnScore = scored && / has the highest score \(/.test(gameWonReason(view) ?? ' has the highest score (');
  const scores = new Map(view.players.map((p) => [p.id, playerScore(p)]));
  const empires: ReportEmpire[] = view.players.map((p) => {
    const name = empireNameOf([p], view.players);
    return {
      id: p.id, team: p.team, faction: p.faction, name,
      label: !neutral && p.id === view.me ? 'You' : name,
      ink: playerInk(p.id), mine: !neutral && p.team === myTeam, winner: view.winner !== null && p.team === view.winner,
      alive: p.alive, ...(fell.has(p.id) || !p.alive ? { fell: fell.get(p.id) ?? lastTurn } : {}),
    };
  });
  empires.sort((a, b) => Number(b.winner) - Number(a.winner) || scores.get(b.id)! - scores.get(a.id)! || last(b.id, 'vp') - last(a.id, 'vp') || (scored ? last(b.id, 'population') - last(a.id, 'population') : 0) || Number(b.alive) - Number(a.alive) || a.id - b.id);
  const byId = new Map(empires.map((e) => [e.id, e]));
  // Names as they stand in the middle of a sentence ("the Mongols"); the finished line is capitalised.
  const nameOf = (id: PlayerId | null | undefined) => id === null || id === undefined ? 'Nobody' : id >= 255 ? 'Barbarians' : withThe(byId.get(id)?.label ?? `Empire ${id + 1}`);
  const teamName = (team: TeamId) => {
    const members = view.players.filter((p) => p.team === team);
    if (!neutral && team === myTeam) return members.length > 1 ? 'Your team' : 'You';
    return withThe(empireNameOf(members, view.players) || `Team ${team}`);
  };
  const targets = new Set(view.standings.map((s) => s.target));
  const eras = eraBands(h, chronicle);
  // How a game won by a hold was won: the last hold its winner started is as big as the win.
  const won = chronicle.find((c) => c.kind === 'Won');
  const hold = won?.kind === 'Won' && / VP for \d+ turns?$/.test(won.reason) ? chronicle.findLast((c) => c.kind === 'HoldStarted' && c.team === won.team) : undefined;
  const markers: Marker[] = [];
  const timeline = chronicle.flatMap((c) => {
    const told = timelineEntry(c, view, nameOf, teamName, neutral);
    const t = told && { ...told, text: upperFirst(told.text) };
    markers.push(...marker(c, t?.text ?? '', view, neutral));
    return t ? [{ ...t, major: MAJOR.has(c.kind) || (c.kind === 'Era' && c.first), size: c === hold ? 0 : sizeOf(c, t.yours, !neutral && c.kind === 'Eliminated' && c.player === view.me) }] : [];
  });
  return {
    firstTurn: h.first_turn, lastTurn, scored, decidedOnScore, empires,
    target: !decidedOnScore && targets.size === 1 && view.standings.every((s) => s.members.length === 1) ? [...targets][0] : null,
    eras, markers, timeline,
    stats: empires.map((e) => statRow(e, h, chronicle, scores.get(e.id)!)),
    partial: h.first_turn > 1,
    neutral,
  };
}

/** The turn report's words for how the game was won, with the target held in place of "11 of 10 VP". */
const howWon = (reason: string) => victorySuffix(reason).replace(/ holding \d+ of (\d+) VP /, ' holding the $1 VP target ');

/** The turn the first empire entered each era: from the era series, else the chronicle. */
export function eraBands(h: GameHistory, chronicle: Chronicle[]): EraBand[] {
  const bands = new Map<number, EraBand>();
  h.empires.forEach((e, id) => e.era?.forEach((era, i) => {
    const turn = h.first_turn + i;
    for (let x = 2; x <= era; x++) if (!bands.has(x) || bands.get(x)!.turn > turn) bands.set(x, { era: x, name: ERA_NAMES[x - 1] ?? `Era ${x}`, turn, by: id });
  }));
  for (const c of chronicle) {
    if (c.kind !== 'Era' || bands.has(c.era)) continue;
    bands.set(c.era, { era: c.era, name: ERA_NAMES[c.era - 1] ?? `Era ${c.era}`, turn: c.turn, by: c.player });
  }
  return [...bands.values()].sort((a, b) => a.era - b.era);
}

function timelineEntry(c: Chronicle, view: PlayerView, nameOf: (id: PlayerId | null | undefined) => string, teamName: (t: TeamId) => string, neutral: boolean): Omit<TimelineEntry, 'major' | 'size'> | null {
  const team = (id: PlayerId | null | undefined) => (id === null || id === undefined ? null : view.players.find((p) => p.id === id)?.team ?? null);
  const yoursP = (...ids: (PlayerId | null | undefined)[]) => !neutral && ids.some((id) => team(id) === view.team);
  const base = { turn: c.turn, kind: c.kind };
  switch (c.kind) {
    case 'Founded':
      return { ...base, icon: 'emblem-founded', text: `${nameOf(c.player)} founded ${c.city}`, who: [c.player], tone: yoursP(c.player) ? 'mine' : 'neutral', yours: yoursP(c.player) };
    case 'Captured': {
      const lost = yoursP(c.from) && !yoursP(c.by);
      const text = lost ? `${nameOf(c.by)} captured ${c.city} from ${c.from === view.me ? 'you' : nameOf(c.from)}` : `${nameOf(c.by)} captured ${c.city} from ${nameOf(c.from)}`;
      return { ...base, icon: 'emblem-captured', text, who: [c.by, c.from].filter((x) => x < 255), tone: lost ? 'against' : yoursP(c.by) ? 'mine' : 'neutral', yours: yoursP(c.by, c.from) };
    }
    case 'Razed': {
      const lost = yoursP(c.from) && !yoursP(c.by);
      // A teammate's lost city is theirs, not yours.
      const own = !neutral && c.from === view.me;
      return { ...base, icon: 'ui-alert', text: c.bombed ? `${nameOf(c.by)} bombarded ${c.city} to ruins${own ? ' (one of your cities)' : ` (a city of ${nameOf(c.from)})`}` : c.ordered ? `${nameOf(c.by)} razed ${c.city}` : `${nameOf(c.by)} sacked ${c.city}${own ? ', one of your cities' : `, a city of ${nameOf(c.from)}`}`, who: [c.by, c.from].filter((x) => x < 255), tone: lost ? 'against' : yoursP(c.by) ? 'mine' : 'neutral', yours: yoursP(c.by, c.from) };
    }
    case 'War': {
      const declarer = c.by ?? null;
      const other = declarer === c.a ? c.b : declarer === c.b ? c.a : null;
      const onYou = !neutral && other === view.team;
      const text = declarer !== null && other !== null
        ? `${teamName(declarer)} declared war on ${onYou ? (teamName(other) === 'You' ? 'you' : 'your team') : teamName(other)}`
        : `War between ${teamName(c.a)} and ${teamName(c.b) === 'You' ? 'you' : teamName(c.b)}`;
      const yours = !neutral && (c.a === view.team || c.b === view.team);
      return { ...base, icon: 'unit-spearman', text: text.replace(/^War between You and/, 'War between you and'), who: leaders(view, [c.a, c.b]), tone: yours ? (declarer === view.team ? 'mine' : 'against') : 'neutral', yours };
    }
    case 'Peace': {
      const yours = !neutral && (c.a === view.team || c.b === view.team);
      const [x, y] = !neutral && c.b === view.team ? [c.b, c.a] : [c.a, c.b];
      const text = !neutral && x === view.team ? `${teamName(x)} made peace with ${teamName(y)}` : `Peace between ${teamName(x)} and ${teamName(y)}`;
      return { ...base, icon: 'treaty-peace', text, who: leaders(view, [c.a, c.b]), tone: yours ? 'mine' : 'neutral', yours };
    }
    case 'Era': {
      const name = ERA_NAMES[c.era - 1] ?? `era ${c.era}`;
      return { ...base, icon: 'emblem-tech', text: `${nameOf(c.player)} entered the ${eraWords(name)}${c.first ? ' first' : ''}`, who: [c.player], tone: yoursP(c.player) ? 'mine' : 'neutral', yours: yoursP(c.player) };
    }
    case 'GreatWork':
      return { ...base, icon: 'emblem-greatwork', text: `${nameOf(c.player)} completed ${theName(itemName({ kind: 'Building', building: c.building }))} in ${c.city} (+1 VP)`, who: [c.player], tone: yoursP(c.player) ? 'mine' : 'neutral', yours: yoursP(c.player) };
    case 'Wonder':
      return { ...base, icon: 'emblem-ruin', text: `${nameOf(c.player)} discovered ${WONDER_INFO[c.wonder]?.name ?? c.wonder}`, who: [c.player], tone: yoursP(c.player) ? 'mine' : 'neutral', yours: yoursP(c.player) };
    case 'Objective': {
      const name = ERA_NAMES[c.era - 1] ?? `era ${c.era}`;
      return { ...base, icon: 'emblem-milestone', text: `${nameOf(c.player)} scored the ${ageName(name)} with ${cardName(c.objective)} (+${cardVp(c.era)} VP)`, who: [c.player], tone: yoursP(c.player) ? 'mine' : 'neutral', yours: yoursP(c.player) };
    }
    case 'Goal': {
      const faction = view.players.find((p) => p.id === c.player)?.faction;
      const name = nameOf(c.player);
      const whose = name === 'You' ? 'your' : pluralPeople(name) ? 'their' : 'its';
      return { ...base, icon: 'emblem-milestone', text: `${name} completed ${whose} goal${faction ? `: ${FACTION_GOAL[faction].name}` : ''}`, who: [c.player], tone: yoursP(c.player) ? 'mine' : 'neutral', yours: yoursP(c.player) };
    }
    case 'Eliminated': {
      const name = nameOf(c.player);
      return { ...base, icon: 'ui-cross', text: name === 'You' ? 'Your empire fell' : `${name} ${pluralPeople(name) ? 'were' : 'was'} eliminated`, who: [c.player], tone: yoursP(c.player) ? 'against' : 'neutral', yours: yoursP(c.player) };
    }
    case 'HoldStarted': {
      const name = teamName(c.team);
      return { ...base, icon: 'vp', text: `${name} reached the VP target and started holding it`, who: leaders(view, [c.team]), tone: neutral ? 'neutral' : c.team === view.team ? 'mine' : 'against', yours: !neutral && c.team === view.team };
    }
    case 'HoldBroken': {
      const name = teamName(c.team);
      const members = view.players.filter((p) => p.team === c.team);
      // A holder with every empire gone lost its hold to that, whatever its VP.
      const gone = members.length > 0 && members.every((p) => view.history?.chronicle?.some((e) => e.kind === 'Eliminated' && e.player === p.id && e.turn <= c.turn));
      const how = !gone ? `${name} fell below the VP target` : name === 'You' ? 'Your empire fell' : `${name} ${(name !== 'Your team' && members.length > 1) || pluralPeople(name) ? 'were' : 'was'} eliminated`;
      return { ...base, icon: 'vp', text: `${how}, so the hold ended`, who: leaders(view, [c.team]), tone: !neutral && c.team === view.team ? 'against' : 'neutral', yours: !neutral && c.team === view.team };
    }
    case 'Won':
      return { ...base, icon: 'emblem-milestone', text: `${teamName(c.team)} won${howWon(c.reason)}`, who: leaders(view, [c.team]), tone: neutral ? 'neutral' : c.team === view.team ? 'mine' : 'against', yours: !neutral };
    case 'Drawn':
      return { ...base, icon: 'emblem-milestone', text: 'The game ended in a draw', who: [], tone: 'neutral', yours: !neutral };
    default:
      return null;
  }
}

const leaders = (view: PlayerView, teams: TeamId[]): PlayerId[] => teams.flatMap((t) => view.players.filter((p) => p.team === t).slice(0, 1).map((p) => p.id));

/** The VP chart's event lanes: wars declared, cities captured or sacked, in the timeline's words. */
function marker(c: Chronicle, told: string, view: PlayerView, neutral: boolean): Marker[] {
  const text = `Turn ${c.turn}: ${told}`;
  const team = (id: PlayerId | null | undefined) => (id === null || id === undefined ? null : view.players.find((p) => p.id === id)?.team ?? null);
  if (c.kind === 'War') {
    const by = c.by ?? c.a;
    const who = view.players.find((p) => p.team === by)?.id ?? null;
    return [{ turn: c.turn, lane: 'war', icon: 'unit-spearman', text, who, mine: !neutral && (c.a === view.team || c.b === view.team) }];
  }
  if (c.kind === 'Captured' || c.kind === 'Razed') {
    return [{ turn: c.turn, lane: 'capture', icon: c.kind === 'Captured' ? 'emblem-captured' : 'ui-alert', text, who: c.by < 255 ? c.by : null, mine: !neutral && (team(c.by) === view.team || team(c.from) === view.team) }];
  }
  return [];
}

function statRow(e: ReportEmpire, h: GameHistory, chronicle: Chronicle[], score: number): StatRow {
  const s = h.empires[e.id];
  const max = (xs: number[] | undefined) => (xs?.length ? Math.max(...xs) : 0);
  const team = e.team;
  let founded = 0, captured = 0, lost = 0, wars = 0;
  for (const c of chronicle) {
    if (c.kind === 'Founded' && c.player === e.id) founded++;
    // A city blown up by bombardment (rules 141) was lost, never taken.
    if ((c.kind === 'Captured' || (c.kind === 'Razed' && !c.ordered && !c.bombed)) && c.by === e.id) captured++;
    // A city razed on its owner's order was not lost to anyone.
    if ((c.kind === 'Captured' || (c.kind === 'Razed' && !c.ordered)) && c.from === e.id) lost++;
    if (c.kind === 'War' && (c.a === team || c.b === team)) wars++;
  }
  return {
    empire: e, score,
    vp: s?.vp.at(-1) ?? 0, peakVp: max(s?.vp),
    cities: s?.cities.at(-1) ?? 0, peakCities: max(s?.cities),
    population: s?.population.at(-1) ?? 0,
    science: s?.science.reduce((a, b) => a + b, 0) ?? 0,
    production: s?.production?.reduce((a, b) => a + b, 0) ?? 0,
    techs: s?.techs.at(-1) ?? 0,
    peakArmy: max(s?.army),
    founded, captured, lost, wars,
  };
}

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
