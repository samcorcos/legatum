// Blitz scoring as the view reports it (docs/design/decisions/2026-12/18-blitz-mode.md): every empire carries a list of
// [part, how many, points], an empire's score is the sum of the points, a team's the sum over its members. Presentation
// only: the engine decides every number. Since issue 2401 Blitz is won on VP and the score breaks a tie; `isScoreGame` is
// true only for the Blitz games before that, which the highest score won.
import { RULES } from './data';
import { unmetTeam } from './empires';
import type { PlayerPublic, PlayerView, ScorePart } from './types';
import { buildTracks, type TeamTrack } from './vp';

export const SCORE_PARTS: readonly ScorePart[] = ['Cities', 'Buildings', 'Technologies', 'Citizens', 'Vp'];

/** Blitz: a short VP race, where the score only breaks a tie on the last turn. */
export const isBlitz = (view: Pick<PlayerView, 'rule_experiments'>): boolean => !!view.rule_experiments?.city_vp;

/** A game the highest score wins: a Blitz game from before the VP race (an old save or recording). */
export const isScoreGame = (view: Pick<PlayerView, 'players'> & Partial<Pick<PlayerView, 'rule_experiments'>>): boolean =>
  !view.rule_experiments?.city_vp && view.players.some((p) => !!p.score?.length);

/** A game short enough to count its turns out loud (Blitz, old or new). */
export const isShortGame = (view: Pick<PlayerView, 'players' | 'rule_experiments'>): boolean => isBlitz(view) || isScoreGame(view);

export const playerScore = (p: Pick<PlayerPublic, 'score'>): number => (p.score ?? []).reduce((sum, [, , points]) => sum + points, 0);

/** A score game's turn counter turns to the warning colour for its last 5 turns (turn 36 of 40 on). */
export const LAST_TURNS_WARNING = 5;

/** The turn the game ends on in a score game (a Blitz game's limit, from the rules file). */
export const scoreTurnLimit = (): number => RULES.blitz.turnLimit;

const WORDS: Record<ScorePart, [string, string]> = {
  Cities: ['city', 'cities'], Buildings: ['building', 'buildings'], Technologies: ['technology', 'technologies'],
  Citizens: ['population', 'population'], Vp: ['VP', 'VP'],
};
/** "4 cities", "1 building", "19 population", "1 VP". */
export const partLabel = (part: ScorePart, n: number): string => `${n} ${WORDS[part][n === 1 ? 0 : 1]}`;

/** The VP sheet's name: a score game's sheet shows VP, not score, so it is not called the Score ledger. */
export const ledgerName = (view: Parameters<typeof isScoreGame>[0]): string => (isScoreGame(view) ? 'VP ledger' : 'Score ledger');

export interface ScoreLine { part: ScorePart; count: number; points: number; label: string }
export interface ScoreRow {
  team: number;
  label: string;
  members: PlayerPublic[];
  isMine: boolean;
  alive: boolean;
  /** A rival this seat has not met: its numbers are public, its name and faces are not. */
  unmet: boolean;
  score: number;
  vp: number;
  citizens: number;
  /** 1-based, ties share a rank. */
  rank: number;
  /** The five parts summed over the team, in the engine's order. */
  lines: ScoreLine[];
}

/** One part as a line reads: "4 cities: 400". */
export const partText = (l: Pick<ScoreLine, 'label' | 'points'>): string => `${l.label}: ${thousands(l.points)}`;
/** The parts a score is made of, "4 cities: 400 · 19 population: 190 · 1 VP: 100"; a part with none is left out ("" when all are). */
export const scoreBreakdownText = (lines: Pick<ScoreLine, 'label' | 'points' | 'count'>[]): string => lines.filter((l) => l.count > 0).map(partText).join(' · ');

/** One line per part for a set of empires (a team's members are summed). */
export function scoreLines(members: Pick<PlayerPublic, 'score'>[]): ScoreLine[] {
  return SCORE_PARTS.map((part) => {
    let count = 0, points = 0;
    for (const m of members) for (const [p, n, pts] of m.score ?? []) if (p === part) { count += n; points += pts; }
    return { part, count, points, label: partLabel(part, count) };
  });
}

/**
 * Teams ranked best first by score (the engine's tie-break: more VP, then more citizens); an eliminated team is last.
 * Team grouping, names and "mine" come from the VP tracks.
 */
export function teamScores(view: Pick<PlayerView, 'standings' | 'players' | 'team' | 'diplomacy'>, opts: { neutral?: boolean; tracks?: TeamTrack[] } = {}): ScoreRow[] {
  const tracks = opts.tracks ?? buildTracks(view, { neutral: opts.neutral });
  const rows: ScoreRow[] = tracks.map((t) => {
    const lines = scoreLines(t.members);
    const at = (part: ScorePart) => lines.find((l) => l.part === part)!.count;
    return { team: t.team, label: t.label, members: t.members, isMine: t.isMine, alive: t.alive, unmet: !opts.neutral && unmetTeam(view, t.team),
      score: lines.reduce((s, l) => s + l.points, 0), vp: t.vp, citizens: at('Citizens'), rank: 0, lines };
  });
  rows.sort((a, b) => Number(b.alive) - Number(a.alive) || b.score - a.score || b.vp - a.vp || b.citizens - a.citizens || a.team - b.team);
  let rank = 0;
  rows.forEach((r, i) => {
    const prev = rows[i - 1];
    if (!prev || prev.alive !== r.alive || prev.score !== r.score || prev.vp !== r.vp || prev.citizens !== r.citizens) rank = i + 1;
    r.rank = rank;
  });
  return rows;
}

/** Rows (anything with a team) in the order of the score table; a team the table lacks goes last. */
export function inScoreOrder<T extends { team: number }>(rows: T[], scores: Pick<ScoreRow, 'team'>[]): T[] {
  const at = (r: T) => { const i = scores.findIndex((s) => s.team === r.team); return i < 0 ? scores.length : i; };
  return rows.map((r, i) => ({ r, i })).sort((a, b) => at(a.r) - at(b.r) || a.i - b.i).map((x) => x.r);
}

export const myScoreRow = (rows: ScoreRow[]): ScoreRow | undefined => rows.find((r) => r.isMine);

const ORDINALS = ['th', 'st', 'nd', 'rd'];
export const ordinal = (n: number): string => `${n}${n % 100 >= 11 && n % 100 <= 13 ? 'th' : ORDINALS[n % 10] ?? 'th'}`;
export const thousands = (n: number): string => n.toLocaleString('en-US');

/** "1,240 · 2nd" for the chip. */
export const scoreChip = (row: Pick<ScoreRow, 'score' | 'rank'>): string => `${thousands(row.score)} · ${ordinal(row.rank)}`;

/** How Blitz works, short enough for a card (the lobby's Victory card, the phone lobby). Every number is from the rules file. */
export function blitzCardLines(): string[] {
  const b = RULES.blitz;
  return [
    '+1 VP for each rival city you hold, each world wonder and each Age card you pay.',
    'Move a unit into a ruin and it becomes your city.',
    `Builds cost ${b.productionPercent}% of the usual price. A new Age card opens every ${b.ageTurns} turns.`,
  ];
}

/** The whole Blitz rule, for the Guide. */
export function blitzRuleLines(): string[] {
  const b = RULES.blitz, s = b.score;
  return [
    `The first team to reach its VP target wins at once: ${b.vpTarget} VP for one empire, +${b.vpTarget} for each teammate. If nobody does by the end of turn ${b.turnLimit}, the team with the most VP wins.`,
    'Each city you take from a rival is worth 1 VP while you hold it, whoever founded it first. You lose the VP if you lose the city. The Celts burn most cities they take, so only original capitals score for them.',
    'Move a unit into a ruin and it becomes your city. If a city can’t stand there, you get the usual ruin reward.',
    `Units, buildings and wonders cost ${b.productionPercent}% of the usual price, research ${b.techCostPercent}%, and cities need ${b.growthPercent}% of the usual Food to grow.`,
    `A new Age card opens every ${b.ageTurns} turns, whatever anyone has researched. There are no faction goals.`,
    `If VP tie on the last turn, the higher score wins: ${s.Cities} per city, ${s.Buildings} per building, ${s.Technologies} per technology, ${s.Citizens} per population and ${s.Vp} per VP.`,
    'Taking every rival capital wins at once, as in a standard game.',
    'When the game ends, win or lose, One more turn lets you play on.',
  ];
}
