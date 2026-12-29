// Signing in and the account's synced games: the steps both the desktop dialog (ui/AccountDialog.tsx) and the phone
// page (mobile/pages/AccountPage.tsx) take. No markup here: each side draws the same state its own way.
import { useEffect, useRef, useState, type RefObject } from 'react';
import { FACTION_INFO, factionName } from '../data';
import type { SaveFile } from '../store';
import type { Faction } from '../types';
import {
  DELETE_UNCONFIRMED,
  MAYBE_DELETED,
  dismissDeletionNotice,
  deleteAccount,
  deleteCloudSave,
  findImportableLocalSave,
  getAccountSession,
  getAccountSnapshot,
  importLocalSaveToAccount,
  refreshCloudSaves,
  requestSignInCode,
  signOut as endSession,
  useAccount,
  verifySignInCode,
  type AccountSession,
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
export function syncStatusLabel(sync: ShownSync, waiting = false, checking = false): string {
  if (sync === 'refused') return 'Could not refresh';
  if (sync === 'unsent') return 'Could not sync';
  if (sync === 'offline') return 'Offline';
  // Idle is the moment before the first answer: nothing is known to be synced yet.
  if (checking || sync !== 'synced') return 'Syncing…';
  return waiting ? '1 game not synced' : 'Synced';
}

/** The same on Settings' Account row, where a game that is kept says so in words. */
export function settingsSyncLine(sync: ShownSync, waiting: boolean, checking = false): string {
  const status = syncStatusLabel(sync === 'idle' ? 'synced' : sync, waiting, checking);
  return status === 'Synced' ? 'Your games are kept across devices' : status;
}

/** The same on the Account page itself, which also says when the list there could not be refreshed. */
export function accountStatusLabel(account: Pick<AccountSnapshot, 'answered' | 'lastList' | 'loadingSaves' | 'syncState'> & { checkingLocal?: boolean }, waiting: boolean): string {
  if (account.loadingSaves) return 'Syncing…';
  const sync = shownSync(account);
  // A game the server did not take is the worse news, and what the menus say: it wins over a list that is only old.
  return syncStatusLabel(refreshFailed(account) && sync !== 'offline' && sync !== 'unsent' ? 'refused' : sync, waiting, account.checkingLocal);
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
  // Check on entry and after successful syncs. A failed Sync must keep the offer and its retry button.
  const list = syncState === 'synced' && !loadingSaves ? cloudSaves : null;
  const [found, setFound] = useState<{ session: AccountSession; list: typeof list; record: AutosaveRecord | null } | null>(null);
  const current = found?.session === session ? found : null;
  const checking = !!session && (!current || (list !== null && list !== current.list));

  useEffect(() => {
    if (!session) {
      setFound(null);
      return;
    }
    if (!checking) return;
    let live = true;
    void findImportableLocalSave().then((record) => {
      if (live) setFound({ session, list, record });
    });
    return () => { live = false; };
  }, [session, list, checking]);

  const setGame = (record: AutosaveRecord | null) => {
    setFound(session ? { session, list, record } : null);
  };
  return { game: current?.record ?? null, setGame, checking };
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

export type AccountFlowPhase =
  | { kind: 'signedOutEmail'; error: string | null }
  | { kind: 'sendingCode' }
  | { kind: 'signedOutCode'; devCode: string | null; error: string | null }
  | { kind: 'verifyingCode'; devCode: string | null }
  | { kind: 'signedIn'; error: string | null }
  | { kind: 'confirmDeleteAccount'; error: string | null }
  | { kind: 'resumingSave'; campaignId: string }
  | { kind: 'importingSave' }
  | { kind: 'removingSave'; campaignId: string }
  | { kind: 'deletingAccount'; fromConfirm: boolean };

type InFlightActionKind =
  | 'sendingCode'
  | 'verifyingCode'
  | 'resumingSave'
  | 'importingSave'
  | 'removingSave'
  | 'deletingAccount';

const UNEXPECTED_ERROR = 'Something went wrong. Try again in a moment.';

function defaultPhaseForSession(session: AccountSession | null): AccountFlowPhase {
  return session ? { kind: 'signedIn', error: null } : { kind: 'signedOutEmail', error: null };
}

/** True while a form submission or account/save mutation is in flight (blocks Sign out and refocuses when done). */
export function isFlowBusy(phase: AccountFlowPhase): boolean {
  return (
    phase.kind === 'sendingCode' ||
    phase.kind === 'verifyingCode' ||
    phase.kind === 'importingSave' ||
    phase.kind === 'removingSave' ||
    phase.kind === 'deletingAccount'
  );
}

/** True while any async account action (including resuming a cloud save) is in flight. */
export function isFlowMutating(phase: AccountFlowPhase): boolean {
  return isFlowBusy(phase) || phase.kind === 'resumingSave';
}

/** False while any async action is in flight so Escape / Done / Back cannot close the dialog mid-request. */
export function canCloseAccountFlow(phase: AccountFlowPhase): boolean {
  return !isFlowMutating(phase);
}

/** False while a refresh or any async account mutation is in flight so manual Refresh cannot race or retry writes mid-action. */
export function canRefreshAccountFlow(phase: AccountFlowPhase, loadingSaves: boolean): boolean {
  return !loadingSaves && !isFlowMutating(phase);
}

interface ActiveAction {
  kind: InFlightActionKind;
  token: number;
  session: AccountSession | null;
}

/** The sign-in steps, the synced games and what each action does. `onClose` puts the account away once a game opens. */
export function useAccountFlow({ onClose, onHostSave }: { onClose: () => void; onHostSave?: (save: SaveFile) => void }) {
  const account = useAccount();
  const { session } = account;
  const [flowState, setFlowState] = useState<{ session: AccountSession | null; phase: AccountFlowPhase }>(() => ({
    session,
    phase: defaultPhaseForSession(session),
  }));
  const [email, setEmail] = useState('');
  const [code, setCode] = useState('');
  const { game: importable, setGame: setImportable, checking: checkingLocal } = useUnsyncedGame();
  // Synchronous session-bound lock + generation token so conflicting async mutations are mutually excluded,
  // external session loss releases the lock immediately, and stale completions never clobber a new flow.
  const activeAction = useRef<ActiveAction | null>(null);
  const flowToken = useRef(0);
  // The synced game being opened. Signing out here forgets it, so its download, ending later, says nothing.
  const opening = useRef<CloudSaveSummary | null>(null);

  const liveLock = (liveSession: AccountSession | null): ActiveAction | null =>
    activeAction.current && activeAction.current.session === liveSession ? activeAction.current : null;
  const releaseLock = (token: number) => {
    if (activeAction.current?.token === token) activeAction.current = null;
  };

  // Release any lock from an ended session synchronously before handlers can observe it.
  if (activeAction.current && activeAction.current.session !== session) {
    activeAction.current = null;
  }

  // Project synchronously against the live session so signed-out views cannot flash signed-in state or importable UI.
  let phase: AccountFlowPhase = flowState.session === session ? flowState.phase : defaultPhaseForSession(session);
  const [refreshed, setRefreshed] = useState<AccountSession | null>(null);
  const notice = account.deletion?.kind === 'notice' ? account.deletion : undefined;
  const showing = useRef(false);
  useEffect(() => {
    showing.current = true;
    return () => {
      showing.current = false;
      // Strict Mode immediately mounts effects again on first open.
      if (notice) queueMicrotask(() => { if (!showing.current) dismissDeletionNotice(notice); });
    };
  }, [notice]);

  if (notice && phase.kind === 'signedOutEmail' && !phase.error) {
    phase = { ...phase, error: MAYBE_DELETED };
  } else if (account.deletion?.kind === 'uncertain' &&
    (phase.kind === 'confirmDeleteAccount' ||
      (phase.kind === 'signedIn' && refreshed === session && !account.loadingSaves)) && !phase.error) {
    phase = { ...phase, error: DELETE_UNCONFIRMED };
  }
  const phaseRef = useRef(phase);
  phaseRef.current = phase;

  // External session changes drop stale locks and reset phase; signed-in loads saves and signed-out clears the code.
  useEffect(() => {
    setFlowState((prev) => (prev.session === session ? prev : { session, phase: defaultPhaseForSession(session) }));
    if (activeAction.current && activeAction.current.session !== session) {
      activeAction.current = null;
    }
    if (session) {
      void refreshCloudSaves().then(() => {
        if (getAccountSession() === session) setRefreshed(session);
      });
    } else setCode('');
  }, [session]); // eslint-disable-line react-hooks/exhaustive-deps

  const sendCode = async () => {
    if (getAccountSession() !== null || liveLock(null) !== null) return;
    const token = ++flowToken.current;
    if (!email.trim()) {
      setFlowState({ session: null, phase: { kind: 'signedOutEmail', error: EMAIL_MISSING } });
      return;
    }
    activeAction.current = { kind: 'sendingCode', token, session: null };
    setFlowState({ session: null, phase: { kind: 'sendingCode' } });
    let nextPhase: AccountFlowPhase = { kind: 'signedOutEmail', error: UNEXPECTED_ERROR };
    try {
      const res = await requestSignInCode(email);
      nextPhase = res.ok
        ? { kind: 'signedOutCode', devCode: res.devCode ?? null, error: null }
        : { kind: 'signedOutEmail', error: res.error };
    } catch {
      nextPhase = { kind: 'signedOutEmail', error: UNEXPECTED_ERROR };
    } finally {
      releaseLock(token);
      if (flowToken.current === token && getAccountSession() === null) {
        setFlowState({ session: null, phase: nextPhase });
      }
    }
  };

  const submitCode = async () => {
    if (getAccountSession() !== null || liveLock(null) !== null) return;
    const token = ++flowToken.current;
    const currentPhase = phaseRef.current;
    const currentDevCode = currentPhase.kind === 'signedOutCode' ? currentPhase.devCode : null;
    const cleaned = signInCode(code);
    if (!cleaned) {
      setFlowState({ session: null, phase: { kind: 'signedOutCode', devCode: currentDevCode, error: CODE_INVALID } });
      return;
    }
    activeAction.current = { kind: 'verifyingCode', token, session: null };
    setFlowState({ session: null, phase: { kind: 'verifyingCode', devCode: currentDevCode } });
    let nextSession: AccountSession | null = null;
    let nextPhase: AccountFlowPhase = { kind: 'signedOutCode', devCode: currentDevCode, error: UNEXPECTED_ERROR };
    try {
      const res = await verifySignInCode(email, cleaned);
      if (res.ok) {
        setCode('');
        nextSession = res.session;
        nextPhase = { kind: 'signedIn', error: null };
      } else {
        nextPhase = { kind: 'signedOutCode', devCode: currentDevCode, error: res.error };
      }
    } catch {
      nextPhase = { kind: 'signedOutCode', devCode: currentDevCode, error: UNEXPECTED_ERROR };
    } finally {
      releaseLock(token);
      if (flowToken.current === token) {
        const liveSession = getAccountSession();
        if (liveSession) {
          setFlowState({ session: liveSession, phase: { kind: 'signedIn', error: null } });
        } else {
          setFlowState({ session: nextSession, phase: nextPhase });
        }
      }
    }
  };

  const changeEmail = () => {
    if (getAccountSession() !== null || liveLock(null) !== null) return;
    flowToken.current++;
    setCode('');
    setFlowState({ session: null, phase: { kind: 'signedOutEmail', error: null } });
  };

  const promptDeleteAccount = () => {
    const liveSession = getAccountSession();
    if (!liveSession || liveLock(liveSession) !== null) return;
    flowToken.current++;
    setFlowState({ session: liveSession, phase: { kind: 'confirmDeleteAccount', error: null } });
  };

  const cancelDeleteAccount = () => {
    const liveSession = getAccountSession();
    if (!liveSession || liveLock(liveSession) !== null) return;
    flowToken.current++;
    setFlowState({ session: liveSession, phase: { kind: 'signedIn', error: null } });
  };

  const resume = async (summary: CloudSaveSummary) => {
    const startedSession = getAccountSession();
    if (!startedSession || liveLock(startedSession) !== null) return;
    const token = ++flowToken.current;
    activeAction.current = { kind: 'resumingSave', token, session: startedSession };
    opening.current = summary;
    setFlowState({ session: startedSession, phase: { kind: 'resumingSave', campaignId: summary.campaignId } });
    let result: { ok: true } | { ok: false; error: string; signedOut?: 'player' | 'server' } = {
      ok: false,
      error: UNEXPECTED_ERROR,
    };
    try {
      result = await openCloudSave(summary, {
        onHostSave: onHostSave ? (save) => { onClose(); onHostSave(save); } : undefined,
      });
    } catch {
      result = { ok: false, error: UNEXPECTED_ERROR };
    } finally {
      releaseLock(token);
      if (flowToken.current === token) {
        const staleAfterSignOut = !result.ok && opening.current !== summary;
        if (!staleAfterSignOut) {
          const liveSession = getAccountSession();
          if (result.ok) {
            setFlowState({ session: liveSession, phase: defaultPhaseForSession(liveSession) });
            onClose();
          } else if (result.signedOut === 'player') {
            if (liveSession === startedSession) {
              setFlowState({ session: liveSession, phase: { kind: 'signedIn', error: null } });
            }
          } else if (liveSession === startedSession) {
            setFlowState({ session: liveSession, phase: { kind: 'signedIn', error: result.error } });
          } else if (!liveSession && result.signedOut === 'server') {
            setFlowState({ session: null, phase: { kind: 'signedOutEmail', error: getAccountSnapshot().deletion ? null : result.error } });
          }
        }
      }
    }
  };

  const signOut = () => {
    // Allow Sign out during idle, delete-confirm, or a stalled download; exclude conflicting mutations.
    const lock = liveLock(getAccountSession());
    if (lock !== null && lock.kind !== 'resumingSave') return;
    flowToken.current++;
    activeAction.current = null;
    opening.current = null;
    setCode('');
    setImportable(null);
    setFlowState({ session: null, phase: { kind: 'signedOutEmail', error: null } });
    void endSession();
  };

  const importLocal = async () => {
    const startedSession = getAccountSession();
    if (!startedSession || !importable || liveLock(startedSession) !== null) return;
    const token = ++flowToken.current;
    activeAction.current = { kind: 'importingSave', token, session: startedSession };
    setFlowState({ session: startedSession, phase: { kind: 'importingSave' } });
    let ok = false;
    try {
      ok = await importLocalSaveToAccount(importable);
    } catch {
      ok = false;
    } finally {
      releaseLock(token);
      if (flowToken.current === token) {
        const liveSession = getAccountSession();
        if (ok && liveSession === startedSession) setImportable(null);
        if (liveSession === startedSession) {
          setFlowState({ session: liveSession, phase: { kind: 'signedIn', error: ok ? null : SYNC_FAILED } });
        }
      }
    }
  };

  const removeSave = async (id: string) => {
    const startedSession = getAccountSession();
    if (!startedSession || liveLock(startedSession) !== null) return;
    const token = ++flowToken.current;
    activeAction.current = { kind: 'removingSave', token, session: startedSession };
    setFlowState({ session: startedSession, phase: { kind: 'removingSave', campaignId: id } });
    let ok = false;
    try {
      ok = await deleteCloudSave(id);
    } catch {
      ok = false;
    } finally {
      releaseLock(token);
      if (flowToken.current === token) {
        const liveSession = getAccountSession();
        // Signed out instead (an expired session): the sign-in page shows, and nothing there is about this game.
        if (liveSession === startedSession) {
          setFlowState({ session: liveSession, phase: { kind: 'signedIn', error: ok ? null : REMOVE_FAILED } });
        }
      }
    }
    // Which game here is in no account can change with a removal, and the page only looks again by itself while
    // syncing works. Only a removal looks here: after a failed Sync the game keeps its button.
    const { syncState, loadingSaves } = getAccountSnapshot();
    if (!ok || (syncState === 'synced' && !loadingSaves)) return;
    const unsynced = await findImportableLocalSave();
    if (getAccountSession() === startedSession && (unsynced || importable?.campaign === id)) setImportable(unsynced);
  };

  /** True once the account is gone. */
  const removeAccount = async (): Promise<boolean> => {
    const startedSession = getAccountSession();
    if (!startedSession || liveLock(startedSession) !== null) return false;
    const fromConfirm = phaseRef.current.kind === 'confirmDeleteAccount';
    const token = ++flowToken.current;
    activeAction.current = { kind: 'deletingAccount', token, session: startedSession };
    setFlowState({ session: startedSession, phase: { kind: 'deletingAccount', fromConfirm } });
    let res: { ok: true } | { ok: false; error: string; signedOut?: 'server' } = { ok: false, error: UNEXPECTED_ERROR };
    try {
      res = await deleteAccount();
    } catch {
      res = { ok: false, error: UNEXPECTED_ERROR };
    } finally {
      releaseLock(token);
      if (flowToken.current === token) {
        const liveSession = getAccountSession();
        if (res.ok) {
          opening.current = null;
          setCode('');
          setImportable(null);
          setFlowState({ session: liveSession, phase: defaultPhaseForSession(liveSession) });
        } else if (liveSession === startedSession) {
          const error = res.error === DELETE_UNCONFIRMED ? null : res.error;
          setFlowState({
            session: liveSession,
            phase: fromConfirm ? { kind: 'confirmDeleteAccount', error } : { kind: 'signedIn', error },
          });
        } else if (!liveSession && res.signedOut === 'server') {
          setFlowState({ session: null, phase: { kind: 'signedOutEmail', error: res.error === MAYBE_DELETED ? null : res.error } });
        }
      }
    }
    return res.ok;
  };

  const step: 'email' | 'code' = phase.kind === 'signedOutCode' || phase.kind === 'verifyingCode' ? 'code' : 'email';
  const devCode = phase.kind === 'signedOutCode' || phase.kind === 'verifyingCode' ? phase.devCode : null;
  const busy = isFlowBusy(phase);
  const resumingId = phase.kind === 'resumingSave' ? phase.campaignId : null;
  const importing = phase.kind === 'importingSave';
  const error = 'error' in phase ? phase.error : null;

  return {
    ...account,
    phase,
    canClose: canCloseAccountFlow(phase),
    step,
    email,
    setEmail,
    code,
    setCode,
    devCode,
    busy,
    resumingId,
    checkingLocal,
    importable: session ? importable : null,
    importing,
    error,
    sendCode,
    submitCode,
    changeEmail,
    promptDeleteAccount,
    cancelDeleteAccount,
    resume,
    signOut,
    importLocal,
    removeSave,
    removeAccount,
  };
}
