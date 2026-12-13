import { useSyncExternalStore } from 'react';
import { listAutosaves, type AutosaveDraft } from './autosaveStore';
import { localGet, localSet, safeRemoveItem } from './storage';

/**
 * Optional Legatum accounts & cross-device cloud saves client (infra/accounts).
 *
 * scripts/build-web.sh bakes the Worker URL in as VITE_LEGATUM_ACCOUNTS_URL; builds without it
 * leave the feature cleanly hidden and make no network calls.
 *
 * Offline & outage resilience: every network call fails softly and never blocks local or online play.
 */

const SESSION_KEY = 'legatum.account.v1';

const ENV_ACCOUNTS_URL = String(import.meta.env.VITE_LEGATUM_ACCOUNTS_URL ?? '').replace(/\/+$/, '');
let accountsUrlOverride: string | null = null;

export const accountsUrl = (): string => (accountsUrlOverride !== null ? accountsUrlOverride : ENV_ACCOUNTS_URL);
export const accountsEnabled = (): boolean => accountsUrl() !== '';

/** Test hook to override or disable the accounts Worker URL in unit tests. */
export function setAccountsUrlForTest(url: string | null): void {
  accountsUrlOverride = url === null ? null : url.replace(/\/+$/, '');
}

export interface AccountInfo {
  id: string;
  email: string;
  createdAt?: string;
}

export interface AccountSession {
  token: string;
  account: AccountInfo;
}

export interface CloudSaveSummary {
  campaignId: string;
  turn: number;
  savedAt: string;
  label: string;
  faction?: string;
  rulesVersion: number;
  sizeBytes: number;
  updatedAt: number;
}

export type SyncState = 'idle' | 'syncing' | 'synced' | 'offline';

export interface AccountSnapshot {
  session: AccountSession | null;
  syncState: SyncState;
  cloudSaves: CloudSaveSummary[];
  loadingSaves: boolean;
}

function readStoredSession(): AccountSession | null {
  try {
    const raw = localGet(SESSION_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<AccountSession> | null;
    if (
      parsed &&
      typeof parsed.token === 'string' &&
      parsed.token.length > 0 &&
      parsed.account &&
      typeof parsed.account.id === 'string' &&
      typeof parsed.account.email === 'string'
    ) {
      return { token: parsed.token, account: { id: parsed.account.id, email: parsed.account.email, createdAt: parsed.account.createdAt } };
    }
    return null;
  } catch {
    return null;
  }
}

let snapshot: AccountSnapshot = {
  session: readStoredSession(),
  syncState: 'idle',
  cloudSaves: [],
  loadingSaves: false,
};

const listeners = new Set<() => void>();

function updateSnapshot(patch: Partial<AccountSnapshot>): void {
  snapshot = { ...snapshot, ...patch };
  for (const listener of listeners) listener();
}

function setSession(next: AccountSession | null): void {
  if (next) {
    localSet(SESSION_KEY, JSON.stringify(next));
  } else {
    safeRemoveItem('local', SESSION_KEY);
  }
  updateSnapshot({
    session: next,
    ...(next ? {} : { cloudSaves: [], syncState: 'idle', loadingSaves: false }),
  });
}

export function getAccountSnapshot(): AccountSnapshot {
  return snapshot;
}

export function getAccountSession(): AccountSession | null {
  return snapshot.session;
}

/** Reset in-memory state from localStorage (for tests). */
export function resetAccountStateForTest(): void {
  updateSnapshot({
    session: readStoredSession(),
    syncState: 'idle',
    cloudSaves: [],
    loadingSaves: false,
  });
}

export function subscribeAccount(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useAccount(): AccountSnapshot {
  return useSyncExternalStore(subscribeAccount, getAccountSnapshot, getAccountSnapshot);
}

async function readErrorMessage(resp: Response, fallback: string): Promise<string> {
  try {
    const data = (await resp.json()) as { error?: unknown };
    if (typeof data?.error === 'string' && data.error.trim()) return data.error;
  } catch {
    // ignore non-JSON error bodies
  }
  return fallback;
}

export async function requestSignInCode(
  email: string,
): Promise<{ ok: true; devCode?: string } | { ok: false; error: string }> {
  const base = accountsUrl();
  if (!base) return { ok: false, error: 'Accounts are not enabled in this build.' };
  try {
    const resp = await fetch(`${base}/v1/auth/request-code`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: email.trim() }),
    });
    if (!resp.ok) {
      return { ok: false, error: await readErrorMessage(resp, 'Could not send a sign-in code. Try again.') };
    }
    const data = (await resp.json()) as { ok?: boolean; dev_code?: string };
    return { ok: true, ...(typeof data.dev_code === 'string' ? { devCode: data.dev_code } : {}) };
  } catch {
    return { ok: false, error: 'Could not reach the accounts service. Check your connection and try again.' };
  }
}

export async function verifySignInCode(
  email: string,
  code: string,
): Promise<{ ok: true; session: AccountSession } | { ok: false; error: string }> {
  const base = accountsUrl();
  if (!base) return { ok: false, error: 'Accounts are not enabled in this build.' };
  try {
    const resp = await fetch(`${base}/v1/auth/verify-code`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: email.trim(), code: code.replace(/\s+/g, '') }),
    });
    if (!resp.ok) {
      return { ok: false, error: await readErrorMessage(resp, 'Could not verify that code. Try again.') };
    }
    const data = (await resp.json()) as { token?: string; account?: AccountInfo };
    if (!data.token || !data.account?.id || !data.account?.email) {
      return { ok: false, error: 'Unexpected reply from the accounts service.' };
    }
    const session: AccountSession = { token: data.token, account: data.account };
    setSession(session);
    // Refresh cloud saves and push any newer local autosave right away in the background.
    void syncAfterSignIn();
    return { ok: true, session };
  } catch {
    return { ok: false, error: 'Could not reach the accounts service. Check your connection and try again.' };
  }
}

export async function signOut(): Promise<void> {
  const current = snapshot.session;
  const base = accountsUrl();
  setSession(null);
  if (!current || !base) return;
  try {
    await fetch(`${base}/v1/auth/sign-out`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${current.token}` },
    });
  } catch {
    // Local session is already cleared; ignore network failure on sign-out.
  }
}

export async function deleteAccount(): Promise<{ ok: true } | { ok: false; error: string }> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return { ok: false, error: 'You are not signed in.' };
  try {
    const resp = await fetch(`${base}/v1/account`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (resp.status === 401) {
      setSession(null);
      return { ok: false, error: 'Your session expired. Sign in again to delete your account.' };
    }
    if (!resp.ok) {
      return { ok: false, error: await readErrorMessage(resp, 'Could not delete your account. Try again.') };
    }
    setSession(null);
    return { ok: true };
  } catch {
    return { ok: false, error: 'Could not reach the accounts service. Check your connection and try again.' };
  }
}

export async function refreshCloudSaves(): Promise<CloudSaveSummary[] | null> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return null;
  updateSnapshot({ loadingSaves: true });
  try {
    const resp = await fetch(`${base}/v1/saves`, {
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (resp.status === 401) {
      setSession(null);
      return null;
    }
    if (!resp.ok) {
      updateSnapshot({ loadingSaves: false, syncState: 'offline' });
      return null;
    }
    const data = (await resp.json()) as { saves?: CloudSaveSummary[] };
    const saves = Array.isArray(data.saves) ? data.saves : [];
    updateSnapshot({ cloudSaves: saves, loadingSaves: false, syncState: 'synced' });
    return saves;
  } catch {
    updateSnapshot({ loadingSaves: false, syncState: 'offline' });
    return null;
  }
}

async function gzipText(text: string): Promise<Uint8Array | null> {
  if (typeof CompressionStream === 'undefined') return null;
  try {
    const stream = new Blob([text]).stream().pipeThrough(new CompressionStream('gzip'));
    return new Uint8Array(await new Response(stream).arrayBuffer());
  } catch {
    return null;
  }
}

export async function uploadCloudSave(draft: AutosaveDraft): Promise<boolean> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return false;
  updateSnapshot({ syncState: 'syncing' });
  try {
    const gz = await gzipText(draft.text);
    const headers: Record<string, string> = {
      Authorization: `Bearer ${current.token}`,
      'Content-Type': 'application/json',
      ...(draft.faction ? { 'X-Save-Faction': draft.faction } : {}),
      ...(draft.label ? { 'X-Save-Label': draft.label } : {}),
      ...(gz ? { 'Content-Encoding': 'gzip' } : {}),
    };
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(draft.campaign)}`, {
      method: 'PUT',
      headers,
      body: gz ? (gz as unknown as BodyInit) : draft.text,
    });
    if (resp.status === 401) {
      setSession(null);
      return false;
    }
    if (!resp.ok) {
      updateSnapshot({ syncState: 'offline' });
      return false;
    }
    const data = (await resp.json()) as { save?: CloudSaveSummary };
    if (data.save) {
      const next = [data.save, ...snapshot.cloudSaves.filter((s) => s.campaignId !== data.save!.campaignId)].slice(0, 10);
      updateSnapshot({ cloudSaves: next, syncState: 'synced' });
    } else {
      updateSnapshot({ syncState: 'synced' });
    }
    return true;
  } catch {
    updateSnapshot({ syncState: 'offline' });
    return false;
  }
}

export async function downloadCloudSave(campaignId: string): Promise<string | null> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return null;
  try {
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(campaignId)}`, {
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (resp.status === 401) {
      setSession(null);
      return null;
    }
    if (!resp.ok) return null;
    return await resp.text();
  } catch {
    updateSnapshot({ syncState: 'offline' });
    return null;
  }
}

export async function deleteCloudSave(campaignId: string): Promise<boolean> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return false;
  try {
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(campaignId)}`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (resp.status === 401) {
      setSession(null);
      return false;
    }
    if (!resp.ok) return false;
    updateSnapshot({ cloudSaves: snapshot.cloudSaves.filter((s) => s.campaignId !== campaignId) });
    return true;
  } catch {
    return false;
  }
}

/** After signing in, fetch cloud saves and push the newest local autosave if it is newer than the cloud copy. */
export async function syncAfterSignIn(): Promise<void> {
  const cloud = await refreshCloudSaves();
  if (!cloud) return;
  try {
    const local = await listAutosaves();
    const newestLocal = local[0];
    if (!newestLocal) return;
    const match = cloud.find((c) => c.campaignId === newestLocal.campaign);
    const localMs = Date.parse(newestLocal.savedAt) || 0;
    const cloudMs = match ? Date.parse(match.savedAt) || 0 : 0;
    if (!match || localMs > cloudMs || newestLocal.turn > match.turn) {
      await uploadCloudSave({
        campaign: newestLocal.campaign,
        turn: newestLocal.turn,
        savedAt: newestLocal.savedAt,
        label: newestLocal.label,
        faction: newestLocal.faction,
        text: newestLocal.text,
      });
    }
  } catch {
    // Ignore local IndexedDB issues in private mode.
  }
}
