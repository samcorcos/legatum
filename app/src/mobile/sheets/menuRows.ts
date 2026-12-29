// Which rows the phone menu sheet shows (docs/design/phone-native/02-spec.md, section 13), kept to the same rules as
// the desktop menu (ui/GameMenu.tsx) so nothing it offers is lost on a phone.

export type MenuRowId =
  | 'pause' | 'settings' | 'liveFeedback' | 'account' | 'ask' | 'guide' | 'feedback' | 'research' | 'cities' | 'earlier' | 'save' | 'saveHosted' | 'listed' | 'more'
  | 'exit' | 'leave' | 'end' | 'close';
/** Rows that sit under the quiet More row: rarely used, still one tap away. */
export type MoreRowId = 'load' | 'history';
/** The older dialogs a row opens (increment 8 rebuilds them as pages). */
export type MenuDialog = 'settings' | 'account' | 'earlier' | 'feedback';
export type SyncState = 'syncing' | 'offline' | 'refused' | string;

export interface MenuContext {
  /** The game's client: on this device (`wasm`) or online (`remote`). */
  kind: 'wasm' | 'remote' | undefined;
  /** This device hosts the online game. */
  hostHere: boolean;
  /** The game is over: there is nothing left to end. */
  finished?: boolean;
  turn: number | undefined;
  /** Watching every empire at once: no Cities of your own, and Research is reached from here. */
  godView: boolean;
  /** Watching an AI vs AI game: it is not saved, so it has no earlier turns. */
  watching?: boolean;
  /** You play this game, so its questions can be asked. */
  ask?: boolean;
  /** Accounts exist in this build (sign in to sync saves). */
  accounts: boolean;
  /** A hosted game listed under a public name. */
  listed: boolean;
  /** The game state's fingerprint is known (shown under More, for troubleshooting). */
  hash: boolean;
  /** An online game this player can pause or resume (pause.ts::canPause). */
  pause?: boolean;
  /** This build can post feedback (sendFeedback.ts). */
  feedback?: boolean;
  /** Opt-in voice narration is available (your own game or one you host, with Web Speech API support). */
  liveFeedback?: boolean;
}

export function menuRows(c: MenuContext): { rows: MenuRowId[]; more: MoreRowId[] } {
  const local = c.kind !== 'remote';
  const more: MoreRowId[] = [];
  if (local) more.push('load');
  if (c.kind === 'wasm') more.push('history');
  const rows: MenuRowId[] = c.pause ? ['pause', 'settings'] : ['settings'];
  if (c.liveFeedback) rows.push('liveFeedback');
  if (c.accounts) rows.push('account');
  if (c.ask) rows.push('ask');
  rows.push('guide');
  if (c.feedback) rows.push('feedback');
  rows.push(c.godView ? 'research' : 'cities');
  // Going back is for games on this screen only: an online game's host would rewind everyone.
  if (c.kind === 'wasm' && !c.watching && c.turn !== undefined && c.turn > 1) rows.push('earlier');
  if (local) rows.push('save');
  if (!local && c.hostHere) rows.push('saveHosted');
  if (!local && c.hostHere && c.listed) rows.push('listed');
  if (more.length || c.hash) rows.push('more');
  // A host leaves by ending the game for everyone; once it is over, by closing it.
  if (local && !c.watching && !c.finished) rows.push('end');
  rows.push(local ? 'exit' : !c.hostHere ? 'leave' : c.finished ? 'close' : 'end');
  return { rows, more };
}

/** The head's last line for an online game. `connection`: how it stands, from `connectionWord`. */
export const onlineLine = (connection: string, hostHere: boolean): string =>
  `${connection} · ${hostHere ? 'you host it: keep the game open' : 'the host keeps the game'}`;

/** The head's last line for a watched AI vs AI game, in the Guide's words. */
export const WATCHED_LINE = 'Not saved automatically';

/** The head's last line for a game on this device: how it is kept. `owned`: the open game is one the signed-in account syncs. */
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
