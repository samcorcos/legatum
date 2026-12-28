// Shared game identity for once-per-game film tracking across local campaigns and online sessions.
// Local games change `currentCampaign()` on start/load; online games keep the same local autosave
// campaign id across joins and replacement games on the same socket, so they are scoped by `client.gameId`.
import type { GameClient } from '../client';
import { currentCampaign, useGame } from '../store';

type RemoteLike = GameClient & { gameId?: string | null };

/** Pure helper returning a stable scope key for the given client and local campaign id. */
export function filmScopeOf(client: GameClient | null | undefined, campaign = currentCampaign()): string {
  if (client?.kind === 'remote') {
    const gameId = (client as RemoteLike).gameId;
    if (gameId) return `remote:${gameId}`;
  }
  return `local:${campaign}`;
}

/** Current film scope from store state: `remote:<gameId>` for online games, `local:<campaign>` for local ones. */
export function currentFilmScope(): string {
  return filmScopeOf(useGame.getState().client);
}

/** Reactive film scope hook; also subscribes to `views` so a new online `gameId` on the same socket re-renders. */
export function useFilmScope(): string {
  const client = useGame((s) => s.client);
  useGame((s) => s.views);
  return filmScopeOf(client);
}
