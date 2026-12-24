// Signing in and the account's synced games: the steps both the desktop dialog (ui/AccountDialog.tsx) and the phone
// page (mobile/pages/AccountPage.tsx) take. No markup here: each side draws the same state its own way.
import { useEffect, useRef, useState, type RefObject } from 'react';
import { FACTION_INFO, factionName } from '../data';
import type { SaveFile } from '../store';
import type { Faction } from '../types';
import {
  deleteAccount,
  deleteCloudSave,
  findImportableLocalSave,
  getAccountSession,
  importLocalSaveToAccount,
  refreshCloudSaves,
  requestSignInCode,
  signOut as endSession,
  useAccount,
  verifySignInCode,
  type AccountSnapshot,
  type CloudSaveSummary,
  type SyncState,
} from './accounts';
import type { AutosaveRecord } from './autosaveStore';
import { resumeCloudSave as openCloudSave } from './cloudResume';

/** A synced game's peoples ("Rome & Egypt", "Rome, Egypt +2"), or its label when it names none. */
export function cloudPeoplesLabel(save: Pick<CloudSaveSummary, 'faction' | 'label'>): string {
  const peoples = (save.faction ?? '').split(' & ').filter((f): f is Faction => f in FACTION_INFO);
  if (peoples.length > 0) {
    const names = peoples.map(factionName);
    return names.length > 2 ? `${names.slice(0, 2).join(', ')} +${names.length - 2}` : names.join(' & ');
  }
  return save.label || 'Saved game';
}

/** A synced game's first people, for its leader's portrait (null when it names none). */
export function cloudSaveFaction(save: Pick<CloudSaveSummary, 'faction'>): Faction | null {
  return (save.faction ?? '').split(' & ').find((f): f is Faction => f in FACTION_INFO) ?? null;
}

/** The day a game was saved: "Today", "Yesterday", "16 Dec", or "16 Dec 2025" in another year. */
export function savedDay(iso: string, now: Date = new Date()): string {
  const at = new Date(iso);
  if (Number.isNaN(at.getTime())) return '';
  const day = (d: Date) => new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
  const days = Math.round((day(now) - day(at)) / 86_400_000);
  if (days === 0) return 'Today';
  if (days === 1) return 'Yesterday';
  return at.toLocaleDateString('en-GB', at.getFullYear() === now.getFullYear() ? { day: 'numeric', month: 'short' } : { day: 'numeric', month: 'short', year: 'numeric' });
}

/** What a label says about syncing. "Offline" would be false once the server has answered: then 'refused' when it did
 *  not give the list of games, or 'unsent' when it did not take a game. */
export type ShownSync = SyncState | 'refused' | 'unsent';
export function shownSync({ answered, lastList, syncState }: Pick<AccountSnapshot, 'answered' | 'lastList' | 'syncState'>): ShownSync {
  if (syncState !== 'offline' || !answered) return syncState;
  return lastList === 'refused' ? 'refused' : 'unsent';
}

/** How syncing is going. `waiting`: a game on this device is in no account yet, so "Synced" would be false. */
export function syncStatusLabel(sync: ShownSync, waiting = false): string {
  if (sync === 'refused') return 'Could not refresh';
  if (sync === 'unsent') return 'Could not sync';
  if (sync === 'offline') return 'Offline';
  // Idle is the moment before the first answer: nothing is known to be synced yet.
  if (sync !== 'synced') return 'Syncing…';
  return waiting ? '1 game not synced' : 'Synced';
}

/** The same on Settings' Account row, where a game that is kept says so in words. */
export function settingsSyncLine(sync: ShownSync, waiting: boolean): string {
  const status = syncStatusLabel(sync === 'idle' ? 'synced' : sync, waiting);
  return status === 'Synced' ? 'Your games are kept across devices' : status;
}

/** The same on the Account page itself, which also says when the list there could not be refreshed. */
export function accountStatusLabel(account: Pick<AccountSnapshot, 'answered' | 'lastList' | 'loadingSaves' | 'syncState'>, waiting: boolean): string {
  if (account.loadingSaves) return 'Syncing…';
  const sync = shownSync(account);
  // A game the server did not take is the worse news, and what the menus say: it wins over a list that is only old.
  return syncStatusLabel(refreshFailed(account) && sync !== 'offline' && sync !== 'unsent' ? 'refused' : sync, waiting);
}

/** Whether that label is bad news, and so red: the words and the colour follow the same state. */
export function accountStatusBad(account: Pick<AccountSnapshot, 'lastList' | 'loadingSaves' | 'syncState'>): boolean {
  return !account.loadingSaves && (account.syncState === 'offline' || refreshFailed(account));
}

function refreshFailed({ lastList }: Pick<AccountSnapshot, 'lastList'>): boolean {
  return lastList === 'refused' || lastList === 'unreached';
}

/** What to say over the synced games: why none is listed ("none yet" only when the last try to load the list worked),
 *  that the ones listed are from before a refresh that failed, or the next step when the list is current but the
 *  server did not take a game ("Could not sync"). Those lines stay up during a retry, so no row moves. */
export function savesListLine(
  account: Pick<AccountSnapshot, 'answered' | 'cloudSaves' | 'lastList' | 'loadingSaves' | 'pendingCount' | 'syncState'>,
  waiting: boolean,
  press: 'Tap' | 'Click',
): string | null {
  // Refresh sends the waiting turns again before it asks for the list, so it is the next step here too.
  const unsent = shownSync(account) === 'unsent' || (account.loadingSaves && account.answered && account.pendingCount > 0);
  if (account.lastList === 'loaded' && unsent) return `Some turns are not synced yet. ${press} Refresh to try again.`;
  if (account.cloudSaves.length > 0) return refreshFailed(account) ? `This list may be out of date. ${press} Refresh to try again.` : null;
  // A game on this device waiting to sync says enough: no "none yet" over it.
  if (account.lastList === 'loaded') return waiting ? null : 'No synced games yet. Your games sync after each turn.';
  return account.loadingSaves || account.lastList === null ? 'Looking for synced games…' : `Could not load your synced games. ${press} Refresh to try again.`;
}

/** The six digits of a sign-in code as typed (spaces dropped), or null when it is not six digits. */
export function signInCode(typed: string): string | null {
  const cleaned = typed.replace(/\s+/g, '');
  return /^\d{6}$/.test(cleaned) ? cleaned : null;
}

export const EMAIL_MISSING = 'Enter your email address.';
export const CODE_INVALID = 'Enter the 6-digit code from your email.';
export const REMOVE_FAILED = 'Could not remove this synced game. Try again in a moment.';
export const SYNC_FAILED = 'Could not sync this game right now. Try again in a moment.';

/** The game on this device that the signed-in account does not have, for the Account page to offer and Settings to count. */
export function useUnsyncedGame() {
  const { session, syncState, loadingSaves, cloudSaves } = useAccount();
  const [game, setGame] = useState<AutosaveRecord | null>(null);
  const account = session?.account.id;

  useEffect(() => {
    if (!account) {
      setGame(null);
      return;
    }
    let live = true;
    void findImportableLocalSave().then((found) => { if (live) setGame(found); });
    return () => { live = false; };
  }, [account]);

  // Looked for again once syncing succeeds, and after each refresh or removal: an upload can learn that this device's
  // game was removed from the account, and a refresh or a × can settle the game offered here.
  // Never while syncing fails, so a game whose Sync failed keeps its button.
  const synced = syncState === 'synced' && !loadingSaves;
  useEffect(() => {
    if (!account || !synced) return;
    let live = true;
    void findImportableLocalSave().then((found) => { if (live) setGame(found); });
    return () => { live = false; };
  }, [account, synced, cloudSaves]);

  return [game, setGame] as const;
}

/** A busy button is disabled, and a finished step's field goes: either way the browser drops the keyboard's focus.
 *  When the wait ends, it goes to `target`, the control that stays. */
export function useFocusAfterWait(busy: boolean, target: RefObject<HTMLElement | null>) {
  const waited = useRef(false);
  useEffect(() => {
    if (waited.current && !busy && document.activeElement === document.body) target.current?.focus({ preventScroll: true });
    waited.current = busy;
  }, [busy, target]);
}

/** The sign-in steps, the synced games and what each action does. `onClose` puts the account away once a game opens. */
export function useAccountFlow({ onClose, onHostSave }: { onClose: () => void; onHostSave?: (save: SaveFile) => void }) {
  const account = useAccount();
  const { session } = account;
  const [step, setStep] = useState<'email' | 'code'>('email');
  const [email, setEmail] = useState('');
  const [code, setCode] = useState('');
  const [devCode, setDevCode] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [resumingId, setResumingId] = useState<string | null>(null);
  // The synced game being opened. Signing out here forgets it, so its download, ending later, says nothing.
  const opening = useRef<CloudSaveSummary | null>(null);
  const [importable, setImportable] = useUnsyncedGame();
  const [importing, setImporting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // Signed out while a game was downloading: nothing here waits for it any more, so Back works at once.
  useEffect(() => { if (session) void refreshCloudSaves(); else setResumingId(null); }, [session?.account.id]); // eslint-disable-line react-hooks/exhaustive-deps

  const sendCode = async () => {
    if (!email.trim()) return setError(EMAIL_MISSING);
    setBusy(true);
    setError(null);
    const res = await requestSignInCode(email);
    setBusy(false);
    if (!res.ok) return setError(res.error);
    setDevCode(res.devCode ?? null);
    setStep('code');
  };

  const submitCode = async () => {
    const cleaned = signInCode(code);
    if (!cleaned) return setError(CODE_INVALID);
    setBusy(true);
    setError(null);
    const res = await verifySignInCode(email, cleaned);
    setBusy(false);
    if (!res.ok) return setError(res.error);
    setCode('');
    setDevCode(null);
    setStep('email');
  };

  const changeEmail = () => { setStep('email'); setCode(''); setError(null); };

  const resume = async (summary: CloudSaveSummary) => {
    opening.current = summary;
    setResumingId(summary.campaignId);
    setError(null);
    const result = await openCloudSave(summary, {
      onHostSave: onHostSave ? (save) => { onClose(); onHostSave(save); } : undefined,
    });
    if (!result.ok && opening.current !== summary) return;
    setResumingId(null);
    if (result.ok) onClose();
    else if (result.signedOut !== 'player') setError(result.error);
  };

  const signOut = () => { opening.current = null; void endSession(); };

  const importLocal = async () => {
    if (!importable) return;
    setImporting(true);
    setError(null);
    const ok = await importLocalSaveToAccount(importable);
    setImporting(false);
    if (ok) setImportable(null);
    else setError(SYNC_FAILED);
  };

  const removeSave = async (id: string) => {
    setError(null);
    // Signed out instead (an expired session): the sign-in page shows, and nothing there is about this game.
    if (!await deleteCloudSave(id) && getAccountSession()) setError(REMOVE_FAILED);
  };

  /** True once the account is gone. */
  const removeAccount = async (): Promise<boolean> => {
    setBusy(true);
    setError(null);
    const res = await deleteAccount();
    setBusy(false);
    if (!res.ok) { setError(res.error); return false; }
    opening.current = null;
    return true;
  };

  return {
    ...account, step, email, setEmail, code, setCode, devCode, busy, resumingId, importable, importing, error,
    sendCode, submitCode, changeEmail, resume, signOut, importLocal, removeSave, removeAccount,
  };
}
