import type { PlayerPublic } from './types';

/** The level recorded in the game setup, including saves made before the view exposed it. */
export function aiLevel(player: Pick<PlayerPublic, 'is_human' | 'difficulty' | 'search' | 'experimental'>): string | null {
  if (player.is_human) return null;
  if (player.difficulty === 'Hard' && player.search) return 'Training';
  if (player.difficulty === 'Hard' && player.experimental) return 'Hard (experimental)';
  return player.difficulty ?? 'Normal';
}
