import type { PlayerPublic } from './types';

/** The level recorded in the game setup, including saves made before the view exposed it. */
export function aiLevel(player: Pick<PlayerPublic, 'is_human' | 'difficulty' | 'search' | 'experimental'>): string | null {
  if (player.is_human) return null;
  if (player.difficulty === 'Hard' && player.search) return 'Training';
  if (player.difficulty === 'Hard' && player.experimental) return 'Hard (experimental)';
  return player.difficulty ?? 'Normal';
}

/**
 * The level to print beside an AI empire, or null when every AI in the game plays the same level: the lobby set it
 * once, so repeating "AI · Hard" under every empire says nothing. A game with mixed levels names each one.
 */
export function shownAiLevel(
  player: Pick<PlayerPublic, 'is_human' | 'difficulty' | 'search' | 'experimental'>,
  players: readonly Pick<PlayerPublic, 'is_human' | 'difficulty' | 'search' | 'experimental'>[],
): string | null {
  const level = aiLevel(player);
  if (level === null) return null;
  const levels = new Set(players.map(aiLevel).filter((l): l is string => l !== null));
  return levels.size > 1 ? level : null;
}
