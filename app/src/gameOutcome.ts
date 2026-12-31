// The words of the end of a game: who won and how, where you finished, and the title over it all. Drawn by
// the end reveal (`ui/GameOver.tsx`). Presentation only: every fact comes from the view and its standings.
import { FACTION_INFO } from './data';
import { pluralName, upperFirst } from './plural';
import { withThe } from './resources';
import type { PlayerId, PlayerPublic, PlayerView } from './types';
import { ordinal } from './score';
import type { TeamTrack } from './vp';
import { turnsWord } from './victoryHold';

const lastStanding = (winner: TeamTrack, tracks: TeamTrack[]) => tracks.every((t) => t === winner || !t.alive);
const byLastCapital = (gameWon?: string) => gameWon !== undefined && /\bholds the last capital\b/.test(gameWon);

/** The final standings: the winner first however it won, then the rest as ranked. Without a winner, as ranked. */
export function winnerFirst<T extends { team: number }>(rows: T[], winner: { team: number } | null): T[] {
  return winner ? [...rows.filter((r) => r.team === winner.team), ...rows.filter((r) => r.team !== winner.team)] : rows;
}

/** A team's place in those standings: the winner is 1st, and the rest stand behind it, ties sharing a place. */
function finalPlace(rows: { team: number; rank: number }[], winner: { team: number } | null, row: { team: number; rank: number }): number {
  if (!winner) return row.rank;
  return row.team === winner.team ? 1 : 2 + rows.filter((r) => r.team !== winner.team && r.rank < row.rank).length;
}

/** How the game was won: the last team standing, the last original capital, holding the VP target, or the most VP at the turn limit. */
export function winReason(winner: TeamTrack, tracks: TeamTrack[], holdTurns: number, gameWon?: string, neutral = false): string {
  const you = winner.members.length > 1 ? 'Your team' : 'You';
  const mine = !neutral && winner.isMine;
  const name = mine ? you : upperFirst(withThe(winner.label));
  const plural = mine ? you === 'You' : pluralName(winner.label);
  if (lastStanding(winner, tracks)) {
    return `${name} ${plural ? 'are' : 'is'} the last empire standing.`;
  }
  if (byLastCapital(gameWon)) {
    return `${name} won. Every rival's original capital has been taken.`;
  }
  // The GameWon event's own reason says whether a hold completed ("X held 10 of 10 VP for 10 turns");
  // a loaded save has no event, so a team at its target is taken to have held it.
  const held = gameWon === undefined ? winner.vp >= winner.target : /\bheld \d+ of \d+ VP for \d+ turns?\b/.test(gameWon);
  const passedOver = tracks.some((t) => t !== winner && t.alive && !t.fought && t.vp >= winner.vp);
  if (held) return `${name} held the ${winner.target} VP target for ${turnsWord(holdTurns)}.`;
  return `${name} had the most VP at the turn limit${passedOver ? ' among teams that had fought a rival' : ''}.`;
}

/** The most VP of a living team that has fought a rival (only those can win). */
const bestFought = (tracks: TeamTrack[]) => Math.max(...tracks.filter((t) => t.alive && t.fought).map((t) => t.vp));

/** Why nobody won: a team that never fought a rival cannot win. */
function drawReason(tracks: TeamTrack[]): string {
  const living = tracks.filter((t) => t.alive), last = living[0];
  if (!last) return 'No team prevailed.';
  if (living.some((t) => !t.fought && t.vp >= bestFought(tracks))) {
    if (living.length === 1) return 'The last empire standing never fought a rival, so nobody wins.';
    return living.some((t) => t.fought) ? 'The leaders among teams that had fought a rival tied, so nobody wins.'
      : 'No surviving team had fought a rival by the turn limit, so nobody wins.';
  }
  return 'No team prevailed.';
}

/** A game the players ended themselves; it may have been won before "One more turn". */
function endedReason(winner: TeamTrack | null, neutral: boolean): string {
  if (!winner) return 'The game was ended before anyone won.';
  if (neutral || !winner.isMine) return `${upperFirst(withThe(winner.label))} won this game, then play went on.`;
  return `${winner.members.length > 1 ? 'Your team' : 'You'} won this game, then played on.`;
}

export type OutcomeTone = 'victory' | 'lost' | 'fallen' | 'draw';

export interface Outcome {
  /** "Victory", "Defeat", "Draw", "Game ended", or in an observer game "Sparta wins". */
  title: string;
  /** The ribbon over the hero: the winner's name, "Victor: Sparta", "Fallen" or "No victor". */
  ribbon: string;
  /** How the game was won, or how your empire fell; null when neither is known. */
  reason: string | null;
  /** For a loss: where you finished and the gap ("You finished 2nd, 1 VP short."). */
  finish: string | null;
  /** "Turn 203", or "Eliminated on turn 140". */
  kicker: string;
  tone: OutcomeTone;
  /** Whoever the moment is about: the winner's leaders, or your own when you have fallen or nobody won. */
  hero: PlayerPublic[];
  winner: TeamTrack | null;
  /** Your own team's track (none for an observer). */
  mine: TeamTrack | undefined;
  won: boolean;
  draw: boolean;
}

/** The core's own words for the win: this turn's GameWon event, else the finished game's chronicle (a loaded save). */
export function gameWonReason(view: PlayerView, reportWon?: string): string | undefined {
  if (reportWon !== undefined) return reportWon;
  const won = view.finished ? view.history?.chronicle?.find((c) => c.kind === 'Won') : undefined;
  return won && won.kind === 'Won' ? won.reason : undefined;
}

/**
 * The turn to show: a finished game's is the one its win or draw is recorded on (the view has already moved to the next),
 * on the end plate, the report and the map alike.
 */
export function endTurn(view: PlayerView): number {
  if (!view.finished || view.continued_after_victory) return view.turn;
  const end = view.history?.chronicle?.find((c) => c.kind === 'Won' || c.kind === 'Drawn');
  return end?.turn ?? Math.min(view.turn, view.turn_limit ?? view.turn);
}

/**
 * The end of the game for the seat looking at it. `defeated`: the seat's empire fell while the game goes on.
 * `eliminationTurn` and `eliminationRank` are only those recorded at the actual elimination (never inferred later).
 */
export function outcomeFor(view: PlayerView, tracks: TeamTrack[], { myId, defeated, observer, holdTurns, gameWon, eliminationTurn, eliminationRank, fell = null }: {
  myId: PlayerId | null; defeated: boolean; observer: boolean; holdTurns: number; gameWon?: string;
  eliminationTurn?: number; eliminationRank?: { rank: number; tied: boolean };
  /** Why the viewer's empire fell this turn, when a Peace took its last city (`fellAtPeace`). */
  fell?: string | null;
}): Outcome {
  const winner = tracks.find((t) => t.team === view.winner) ?? null;
  const myTeam = myId !== null ? view.players.find((p) => p.id === myId)?.team ?? view.team : view.team;
  const won = !observer && !defeated && view.winner === myTeam;
  const draw = !defeated && view.finished && view.winner === null;
  const mine = observer ? undefined : tracks.find((t) => myId !== null ? t.members.some((m) => m.id === myId) : t.isMine);
  const hero: PlayerPublic[] = defeated || !winner ? (mine?.members ?? tracks[0]?.members ?? []).slice(0, 3) : winner.members.slice(0, 3);
  const heroTitle = hero.map((m) => FACTION_INFO[m.faction].name).join(' & ');
  const ribbon = defeated ? 'Fallen'
    : observer ? (winner ? 'Game complete' : 'No victor')
    : winner ? (won ? heroTitle : `Victor: ${heroTitle}`) : 'No victor';
  const ended = !defeated && !!view.ended_early;
  const title = defeated ? 'Defeat'
    : ended ? 'Game ended'
    : observer ? (draw ? 'Draw' : winner ? `${upperFirst(withThe(heroTitle))} ${pluralName(heroTitle) ? 'win' : 'wins'}` : 'Game over')
    : won ? 'Victory' : draw ? 'Draw' : 'Defeat';
  const how = defeated ? null : ended ? endedReason(winner, observer) : winner ? winReason(winner, tracks, holdTurns, gameWon, observer) : drawReason(tracks);
  const reason = [won ? null : fell, how].filter(Boolean).join(' ') || null;
  const tone: OutcomeTone = defeated ? 'fallen' : ended ? 'draw' : observer ? (draw ? 'draw' : 'victory') : won ? 'victory' : draw ? 'draw' : 'lost';
  // A loss says where you finished and by how much, so a close defeat reads as a story.
  const you = mine && mine.members.length > 1 ? 'Your team' : 'You';
  const placeOf = (rows: { team: number; rank: number }[], row: { team: number; rank: number }) => {
    const tied = rows.some((r) => r.team !== winner?.team && r.team !== row.team && r.rank === row.rank);
    return `${tied ? 'tied for ' : ''}${ordinal(finalPlace(rows, winner, row))}`;
  };
  // The gap only means something when VP decided the game, and only toward the same target.
  const counted = !!winner && !lastStanding(winner, tracks) && !byLastCapital(gameWon);
  const finish = !observer && mine
    ? (tone === 'lost' && winner
        ? `${you} finished ${placeOf(tracks, mine)}${counted && winner.target === mine.target && winner.vp > mine.vp ? `, ${winner.vp - mine.vp} VP short` : ''}.${counted && !mine.fought && mine.vp >= winner.vp ? ` ${you} never fought a rival, so ${you === 'You' ? 'you' : 'it'} could not win.` : ''}`
        : defeated && eliminationRank
          ? `${you} stood ${eliminationRank.tied ? 'tied for ' : ''}${ordinal(eliminationRank.rank)} at elimination.`
          : draw && !ended && mine.alive && !mine.fought && mine.vp > 0 && mine.vp >= bestFought(tracks)
            ? `${you} had ${mine.vp} VP but never fought a rival, so ${you === 'You' ? 'you' : 'it'} could not win.`
          : null)
    : null;
  const kicker = defeated && eliminationTurn !== undefined ? `Eliminated on turn ${eliminationTurn}` : `Turn ${endTurn(view)}`;
  return { title, ribbon, reason, finish, kicker, tone, hero, winner, mine, won, draw };
}

/**
 * Whether "One more turn" is offered after a victory: once per game; on this device only for a lone human whose team
 * won; online only for the host, who continues for everyone whichever living human's team won.
 */
export function canKeepPlaying(view: PlayerView, client: { kind: string; continueAfterVictory?: unknown } | null, { observer, won, eliminated, hosting }: {
  observer: boolean; won: boolean; eliminated: boolean; hosting: boolean;
}): boolean {
  if (observer || !view.finished || view.continued_after_victory) return false;
  if (client?.kind === 'wasm') return typeof client.continueAfterVictory === 'function' && won && !eliminated && view.players.filter((p) => p.is_human).length === 1;
  return client?.kind === 'remote' && hosting && view.players.some((p) => p.is_human && p.alive && p.team === view.winner);
}
