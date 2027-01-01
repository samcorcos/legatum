// Whose last free city fell this turn, kept in this browser for an online game: its save is on the host's side.
import type { PlayerId, TeamId } from './types';

const MEMORY = 'legatum.impose.v1';
/** Reads it back after a reload on the same turn. With `teams`, keeps them first. */
export function onlineImposable(gameId: string | null, player: PlayerId, turn: number, teams?: TeamId[]): TeamId[] {
  const key = `${gameId}:${player}:${turn}`;
  try {
    if (teams?.length) localStorage.setItem(MEMORY, JSON.stringify({ key, teams }));
    const kept = JSON.parse(localStorage.getItem(MEMORY) ?? 'null') as { key?: unknown; teams?: unknown } | null;
    return gameId && kept?.key === key && Array.isArray(kept.teams) ? kept.teams as TeamId[] : [];
  } catch { return teams ?? []; }
}
