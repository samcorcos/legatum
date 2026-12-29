// What the game menu says about how the open game is kept and synced. No JSX.

export type SyncState = 'syncing' | 'offline' | 'refused' | string;

/** The menu's line for a watched AI vs AI game, in the Guide's words. */
export const WATCHED_LINE = 'Not saved automatically';

/** The menu's line for a game on this device: how it is kept. `owned`: the open game is one the signed-in account syncs. */
export function keptLine(signedIn: boolean, owned: boolean, sync: SyncState): string {
  if (!signedIn) return 'Saved each turn';
  if (!owned) return 'Saved each turn · not synced';
  // 'refused' and 'unsent' (the server answered) are not offline, and may be about another game: the plain line.
  if (sync === 'offline') return 'Saved each turn · offline';
  // "Synced" only once a sync has worked: signed in but idle has synced nothing yet.
  return sync === 'synced' ? 'Saved and synced each turn' : 'Saved each turn';
}

/** The account row: Sign in, or Account with how syncing is going. Not "Synced" while the open game is in no account (`owned`, as in `keptLine`). */
export function accountRow(signedIn: boolean, owned: boolean, sync: SyncState): { label: string; sub: string | null } {
  if (!signedIn) return { label: 'Sign in', sub: null };
  return { label: 'Account', sub: sync === 'syncing' ? 'Syncing…' : sync === 'offline' ? 'Offline' : sync === 'refused' ? 'Could not refresh' : sync === 'unsent' ? 'Could not sync' : owned && sync === 'synced' ? 'Synced' : null };
}
