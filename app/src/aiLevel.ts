import { LEVEL_LABEL } from './lobby';
import type { PlayerPublic } from './types';

/** The on-screen name of the level recorded in the game setup, including saves made before the view exposed it. */
export function aiLevel(player: Pick<PlayerPublic, 'is_human' | 'difficulty' | 'search'>): string | null {
  if (player.is_human) return null;
  if (player.difficulty === 'Hard' && player.search) return 'Training';
  return LEVEL_LABEL[player.difficulty ?? 'Normal'];
}

/**
 * The level to print beside an AI empire, or null when every AI in the game plays the same level: the lobby set it
 * once, so repeating "AI · Normal" under every empire says nothing. A game with mixed levels names each one.
 */
export function shownAiLevel(
  player: Pick<PlayerPublic, 'is_human' | 'difficulty' | 'search'>,
  players: readonly Pick<PlayerPublic, 'is_human' | 'difficulty' | 'search' | 'unmet'>[],
): string | null {
  const level = aiLevel(player);
  if (level === null) return null;
  // An online guest is not told the level of an empire it has not met.
  const levels = new Set(players.filter((p) => !p.unmet).map(aiLevel).filter((l): l is string => l !== null));
  return levels.size > 1 ? level : null;
}
