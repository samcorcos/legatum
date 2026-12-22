// The words of the end of a game: who won and how, where you finished, and the title over it all. Shared by the
// desktop reveal (`ui/GameOver.tsx`) and the phone's end plate (`mobile/moments/EndGamePlate.tsx`): one wording,
// never two. Presentation only: every fact comes from the view and its standings.
import { FACTION_INFO } from './data';
import { pluralPeople } from './plural';
import type { PlayerId, PlayerPublic, PlayerView } from './types';
import { isBlitz, isScoreGame, ordinal, scoreTurnLimit, thousands, type ScoreRow } from './score';
import type { TeamTrack } from './vp';
import { turnsWord } from './victoryHold';

/** How the game was won: the last team standing, the last original capital, holding the VP target, or the most VP at the turn limit. */
export function winReason(winner: TeamTrack, tracks: TeamTrack[], holdTurns: number, gameWon?: string, neutral = false, turnLimit?: number | null, scoreGame = false): string {
  const you = winner.members.length > 1 ? 'Your team' : 'You';
  const name = !neutral && winner.isMine ? you : winner.label;
  if (tracks.every((t) => t === winner || !t.alive)) {
    const plural = name === 'You' || name.includes(' & ') || pluralPeople(name);
    return `${name} ${plural ? 'are' : 'is'} the last empire standing.`;
  }
  if (gameWon !== undefined && /\bholds the last capital\b/.test(gameWon)) {
    const plural = name === 'You' || name.includes(' & ') || pluralPeople(name);
    return `${name} ${plural ? 'hold' : 'holds'} the last original capital: every rival's has been taken or destroyed.`;
  }
  // A score game (Blitz) ends on the highest score, which the engine's reason names.
  if (gameWon === undefined ? scoreGame : /\bhas the highest score \(/.test(gameWon)) return `${name} had the highest score after turn ${turnLimit ?? scoreTurnLimit()}.`;
  // Blitz: reaching the target wins at once, and a tie on the last turn goes to the higher score.
  if (gameWon !== undefined && /\breached \d+ of \d+ VP\b/.test(gameWon)) return `${name} reached ${winner.target} VP first.`;
  const tie = gameWon?.match(/\bwins the tie on (\d+) VP with a score of (\d+)/);
  if (tie) return `${name} won the tie on ${tie[1]} VP with the higher score: ${thousands(Number(tie[2]))}.`;
  if (gameWon === undefined && holdTurns <= 1 && winner.vp >= winner.target) return `${name} reached ${winner.target} VP first.`;
  // The GameWon event's own reason says whether a hold completed ("X held 10 of 10 VP for 10 turns");
  // a loaded save has no event, so a team at its target is taken to have held it.
  const held = gameWon === undefined ? winner.vp >= winner.target : /\bheld \d+ of \d+ VP for \d+ turns?\b/.test(gameWon);
  if (held) return `${name} held the ${winner.target} VP target for ${turnsWord(holdTurns)}.`;
  return `${name} had the most VP at the turn limit.`;
}

export type OutcomeTone = 'victory' | 'lost' | 'fallen' | 'draw';

export interface Outcome {
  /** "Victory", "Defeat", "Draw", or in an observer game "Sparta wins". */
  title: string;
  /** The ribbon over the hero: the winner's name, "Victor: Sparta", "Fallen" or "No victor". */
  ribbon: string;
  /** How the game was won, or null for an empire that fell while the game goes on. */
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
 * The end of the game for the seat looking at it. `defeated`: the seat's empire fell while the game goes on.
 * `eliminationTurn` and `eliminationRank` are only those recorded at the actual elimination (never inferred later).
 */
export function outcomeFor(view: PlayerView, tracks: TeamTrack[], { myId, defeated, observer, holdTurns, gameWon, eliminationTurn, eliminationRank, scores }: {
  myId: PlayerId | null; defeated: boolean; observer: boolean; holdTurns: number; gameWon?: string;
  /** A score game (Blitz): teams ranked by score, which replaces the VP ranking in a loss's "finished" line. */
  scores?: ScoreRow[] | null;
  eliminationTurn?: number; eliminationRank?: { rank: number; tied: boolean };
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
  const title = defeated ? 'Defeat'
    : observer ? (draw ? 'Draw' : winner ? `${heroTitle} wins` : 'Game over')
    : won ? 'Victory' : draw ? 'Draw' : 'Defeat';
  const reason = defeated ? null : winner ? winReason(winner, tracks, holdTurns, gameWon, observer, view.turn_limit, isScoreGame(view)) : 'No team prevailed.';
  const tone: OutcomeTone = defeated ? 'fallen' : observer ? (draw ? 'draw' : 'victory') : won ? 'victory' : draw ? 'draw' : 'lost';
  // A loss says where you finished and by how much, so a close defeat reads as a story.
  // Score breaks a Blitz tie, so two teams level on VP still finish in order.
  const tiedWithMine = !!mine && !isBlitz(view) && tracks.some((t) => t.team !== mine.team && t.vp === mine.vp);
  const you = mine && mine.members.length > 1 ? 'Your team' : 'You';
  const myScore = scores && mine ? scores.find((r) => r.team === mine.team) : undefined;
  const winScore = scores && winner ? scores.find((r) => r.team === winner.team) : undefined;
  const finish = !observer && mine
    ? (tone === 'lost' && winner && myScore && winScore
        ? `${you} finished ${scores!.some((r) => r.team !== myScore.team && r.rank === myScore.rank) ? 'tied for ' : ''}${ordinal(myScore.rank)}${winScore.score > myScore.score ? `, ${thousands(winScore.score - myScore.score)} ${winScore.score - myScore.score === 1 ? 'point' : 'points'} short` : ''}.`
      : tone === 'lost' && winner
        ? `${you} finished ${tiedWithMine ? 'tied for ' : ''}${ordinal(mine.rank)}${winner.vp > mine.vp ? `, ${winner.vp - mine.vp} VP short` : ''}.`
        : defeated && eliminationRank
          ? `${you} stood ${eliminationRank.tied ? 'tied for ' : ''}${ordinal(eliminationRank.rank)} at elimination.`
          : null)
    : null;
  const kicker = defeated && eliminationTurn !== undefined ? `Eliminated on turn ${eliminationTurn}` : `Turn ${Math.min(view.turn, view.turn_limit ?? view.turn)}`;
  return { title, ribbon, reason, finish, kicker, tone, hero, winner, mine, won, draw };
}

/**
 * Whether "One more turn" is offered after a victory: once per game; on this device only for a lone human whose team
 * won, or in Blitz whoever won (a short game can always run on); online only for the host, who continues for everyone
 * whichever living human's team won (Blitz: whoever won).
 */
export function canKeepPlaying(view: PlayerView, client: { kind: string; continueAfterVictory?: unknown } | null, { observer, won, eliminated, hosting }: {
  observer: boolean; won: boolean; eliminated: boolean; hosting: boolean;
}): boolean {
  if (observer || !view.finished || view.continued_after_victory) return false;
  if (client?.kind === 'wasm') return typeof client.continueAfterVictory === 'function' && (won || isBlitz(view)) && !eliminated && view.players.filter((p) => p.is_human).length === 1;
  return client?.kind === 'remote' && hosting && view.players.some((p) => p.is_human && p.alive && (isBlitz(view) || p.team === view.winner));
}
