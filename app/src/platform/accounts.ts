import { useSyncExternalStore } from 'react';
import { listAutosaves, type AutosaveDraft, type AutosaveRecord } from './autosaveStore';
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
const CAMPAIGN_OWNERS_STORAGE = 'legatum.owners.v1';
const PENDING_REWINDS_STORAGE = 'legatum.pendingRewinds.v1';
const MAX_TRACKED_OWNERS = 200;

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
  revision?: number;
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
  pendingCount: number;
}

interface PendingUpload {
  draft: AutosaveDraft;
  rewind: boolean;
  accountId: string;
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
      return {
        token: parsed.token,
        account: { id: parsed.account.id, email: parsed.account.email, createdAt: parsed.account.createdAt },
      };
    }
    return null;
  } catch {
    return null;
  }
}

function readCampaignOwners(): Record<string, string> {
  try {
    const raw = localGet(CAMPAIGN_OWNERS_STORAGE);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
    const out: Record<string, string> = {};
    for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
      if (typeof v === 'string' && v.length > 0) out[k] = v;
    }
    return out;
  } catch {
    return {};
  }
}

function readPendingRewinds(): Set<string> {
  try {
    const raw = localGet(PENDING_REWINDS_STORAGE);
    if (!raw) return new Set();
    const parsed = JSON.parse(raw) as unknown;
    return new Set(Array.isArray(parsed) ? parsed.filter((x): x is string => typeof x === 'string') : []);
  } catch {
    return new Set();
  }
}

function writePendingRewinds(set: Set<string>): void {
  const arr = Array.from(set).slice(-MAX_TRACKED_OWNERS);
  if (arr.length === 0) safeRemoveItem('local', PENDING_REWINDS_STORAGE);
  else localSet(PENDING_REWINDS_STORAGE, JSON.stringify(arr));
}

function markCampaignRewindPending(campaignId: string): void {
  const set = readPendingRewinds();
  set.add(campaignId);
  writePendingRewinds(set);
}

function clearCampaignRewindPending(campaignId: string): void {
  const set = readPendingRewinds();
  if (set.delete(campaignId)) writePendingRewinds(set);
}

export function getCampaignOwner(campaignId: string): string | null {
  return readCampaignOwners()[campaignId] ?? null;
}

export function setCampaignOwner(campaignId: string, accountId: string): void {
  const owners = readCampaignOwners();
  delete owners[campaignId];
  owners[campaignId] = accountId;
  const entries = Object.entries(owners).slice(-MAX_TRACKED_OWNERS);
  localSet(CAMPAIGN_OWNERS_STORAGE, JSON.stringify(Object.fromEntries(entries)));
}

export function clearCampaignOwner(campaignId: string): void {
  const owners = readCampaignOwners();
  if (campaignId in owners) {
    delete owners[campaignId];
    localSet(CAMPAIGN_OWNERS_STORAGE, JSON.stringify(owners));
  }
}

/** Claim ownership of a newly created campaign when signed in. */
export function claimNewCampaignIfSignedIn(campaignId: string): void {
  const session = snapshot.session;
  if (session && accountsEnabled()) {
    setCampaignOwner(campaignId, session.account.id);
  }
}

let sessionGeneration = 0;
let uploadChain: Promise<void> = Promise.resolve();
const pendingUploads = new Map<string, PendingUpload>();

let snapshot: AccountSnapshot = {
  session: readStoredSession(),
  syncState: 'idle',
  cloudSaves: [],
  loadingSaves: false,
  pendingCount: 0,
};

const listeners = new Set<() => void>();

function updateSnapshot(patch: Partial<AccountSnapshot>): void {
  snapshot = { ...snapshot, ...patch };
  for (const listener of listeners) listener();
}

function isCurrentSession(gen: number, accountId: string): boolean {
  return gen === sessionGeneration && snapshot.session?.account.id === accountId;
}

function setSession(next: AccountSession | null): void {
  sessionGeneration++;
  pendingUploads.clear();
  if (next) {
    localSet(SESSION_KEY, JSON.stringify(next));
  } else {
    safeRemoveItem('local', SESSION_KEY);
  }
  updateSnapshot({
    session: next,
    pendingCount: 0,
    ...(next ? { cloudSaves: [], syncState: 'idle', loadingSaves: false } : { cloudSaves: [], syncState: 'idle', loadingSaves: false }),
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
  sessionGeneration++;
  pendingUploads.clear();
  uploadChain = Promise.resolve();
  updateSnapshot({
    session: readStoredSession(),
    syncState: 'idle',
    cloudSaves: [],
    loadingSaves: false,
    pendingCount: 0,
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
    // Refresh cloud saves and push only local saves already owned by this account.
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
  const gen = sessionGeneration;
  try {
    const resp = await fetch(`${base}/v1/account`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (!isCurrentSession(gen, current.account.id)) return { ok: false, error: 'Your session changed.' };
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

async function gzipText(text: string): Promise<Uint8Array | null> {
  if (typeof CompressionStream === 'undefined') return null;
  try {
    const stream = new Blob([text]).stream().pipeThrough(new CompressionStream('gzip'));
    return new Uint8Array(await new Response(stream).arrayBuffer());
  } catch {
    return null;
  }
}

function asciiHeader(raw: string | undefined): string | null {
  if (!raw) return null;
  const cleaned = raw.replace(/[^\x20-\x7e]/g, '').trim().slice(0, 120);
  return cleaned || null;
}

async function performUpload(
  draft: AutosaveDraft,
  rewind: boolean,
  current: AccountSession,
  gen: number,
): Promise<boolean> {
  const base = accountsUrl();
  if (!base || !isCurrentSession(gen, current.account.id)) return false;

  updateSnapshot({ syncState: 'syncing' });
  try {
    const gz = await gzipText(draft.text);
    const faction = asciiHeader(draft.faction);
    const headers: Record<string, string> = {
      Authorization: `Bearer ${current.token}`,
      'Content-Type': 'application/json',
      ...(faction ? { 'X-Save-Faction': faction } : {}),
      ...(rewind ? { 'X-Save-Rewind': '1' } : {}),
      ...(gz ? { 'Content-Encoding': 'gzip' } : {}),
    };
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(draft.campaign)}`, {
      method: 'PUT',
      headers,
      body: gz ? (gz as unknown as BodyInit) : draft.text,
    });
    if (!isCurrentSession(gen, current.account.id)) return false;
    if (resp.status === 401) {
      setSession(null);
      return false;
    }
    if (resp.status === 409) {
      const data = (await resp.json().catch(() => ({}))) as { reason?: string; save?: CloudSaveSummary };
      if (!isCurrentSession(gen, current.account.id)) return false;
      if (data.reason === 'stale') {
        // Server genuinely holds a newer turn/revision; only clear if no newer draft was queued while in flight.
        if (pendingUploads.get(draft.campaign)?.draft === draft) {
          pendingUploads.delete(draft.campaign);
          clearCampaignRewindPending(draft.campaign);
        }
        const nextSaves = data.save
          ? [data.save, ...snapshot.cloudSaves.filter((s) => s.campaignId !== data.save!.campaignId)].slice(0, 10)
          : snapshot.cloudSaves;
        updateSnapshot({
          cloudSaves: nextSaves,
          pendingCount: pendingUploads.size,
          syncState: pendingUploads.size > 0 ? 'offline' : 'synced',
        });
        return true;
      }
      // Unresolved conflict (not stale): keep pending for retry if still the latest draft.
      if (!pendingUploads.has(draft.campaign) || pendingUploads.get(draft.campaign)?.draft === draft) {
        pendingUploads.set(draft.campaign, { draft, rewind, accountId: current.account.id });
      }
      updateSnapshot({ pendingCount: pendingUploads.size, syncState: 'offline' });
      return false;
    }
    if (!resp.ok) {
      if (!pendingUploads.has(draft.campaign) || pendingUploads.get(draft.campaign)?.draft === draft) {
        pendingUploads.set(draft.campaign, { draft, rewind, accountId: current.account.id });
      }
      updateSnapshot({ pendingCount: pendingUploads.size, syncState: 'offline' });
      return false;
    }
    const data = (await resp.json().catch(() => ({}))) as { save?: CloudSaveSummary };
    if (!isCurrentSession(gen, current.account.id)) return false;
    // Only clear the pending entry and persistent rewind marker if no newer draft replaced it while in flight.
    if (pendingUploads.get(draft.campaign)?.draft === draft) {
      pendingUploads.delete(draft.campaign);
      clearCampaignRewindPending(draft.campaign);
    }
    const nextSaves = data.save
      ? [data.save, ...snapshot.cloudSaves.filter((s) => s.campaignId !== data.save!.campaignId)].slice(0, 10)
      : snapshot.cloudSaves;
    updateSnapshot({
      cloudSaves: nextSaves,
      pendingCount: pendingUploads.size,
      syncState: pendingUploads.size > 0 ? 'offline' : 'synced',
    });
    return true;
  } catch {
    if (isCurrentSession(gen, current.account.id)) {
      if (!pendingUploads.has(draft.campaign) || pendingUploads.get(draft.campaign)?.draft === draft) {
        pendingUploads.set(draft.campaign, { draft, rewind, accountId: current.account.id });
      }
      updateSnapshot({ pendingCount: pendingUploads.size, syncState: 'offline' });
    }
    return false;
  }
}

export function uploadCloudSave(
  draft: AutosaveDraft,
  options: { rewind?: boolean; forceClaim?: boolean } = {},
): Promise<boolean> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return Promise.resolve(false);

  const owner = getCampaignOwner(draft.campaign);
  if (owner && owner !== current.account.id) {
    // Campaign belongs to a different account on this shared device; never upload it to this account.
    return Promise.resolve(false);
  }
  if (!owner && !options.forceClaim) {
    // Unowned local save requires explicit import before syncing.
    return Promise.resolve(false);
  }
  if (!owner && options.forceClaim) {
    setCampaignOwner(draft.campaign, current.account.id);
  }

  const gen = sessionGeneration;
  const prior = pendingUploads.get(draft.campaign);
  // Preserve rewind intent across subsequent offline turns and reloads until the server acknowledges.
  const rewind = !!options.rewind || !!prior?.rewind || readPendingRewinds().has(draft.campaign);
  if (rewind) markCampaignRewindPending(draft.campaign);

  // Record as pending immediately so a later turn replaces any queued older turn for the same campaign.
  pendingUploads.set(draft.campaign, { draft, rewind, accountId: current.account.id });
  updateSnapshot({ pendingCount: pendingUploads.size });

  const run = uploadChain.then(async () => {
    if (!isCurrentSession(gen, current.account.id)) return false;
    const latest = pendingUploads.get(draft.campaign);
    if (!latest || latest.draft !== draft) {
      // A newer turn for this campaign superseded this queued upload.
      return true;
    }
    return performUpload(draft, latest.rewind, current, gen);
  });
  uploadChain = run.then(() => undefined, () => undefined);
  return run;
}

export function retryPendingUploads(): Promise<void> {
  const current = snapshot.session;
  if (!current || !accountsEnabled() || pendingUploads.size === 0) return Promise.resolve();
  const gen = sessionGeneration;
  // Serialize retries on the same uploadChain as normal writes so they never overlap.
  const run = uploadChain.then(async () => {
    if (!isCurrentSession(gen, current.account.id)) return;
    const entries = Array.from(pendingUploads.values()).filter((p) => p.accountId === current.account.id);
    for (const entry of entries) {
      if (!isCurrentSession(gen, current.account.id)) return;
      const latest = pendingUploads.get(entry.draft.campaign);
      if (!latest || latest.draft !== entry.draft) continue;
      await performUpload(latest.draft, latest.rewind, current, gen);
    }
  });
  uploadChain = run.then(() => undefined, () => undefined);
  return run;
}

async function restorePendingRewindsFromLocal(current: AccountSession, gen: number): Promise<void> {
  const rewinds = readPendingRewinds();
  if (rewinds.size === 0) return;
  try {
    const local = await listAutosaves();
    if (!isCurrentSession(gen, current.account.id)) return;
    for (const campaignId of rewinds) {
      if (pendingUploads.has(campaignId)) continue;
      if (getCampaignOwner(campaignId) !== current.account.id) continue;
      const match = local.find((r) => r.campaign === campaignId);
      if (match) {
        pendingUploads.set(campaignId, {
          draft: {
            campaign: match.campaign,
            turn: match.turn,
            savedAt: match.savedAt,
            label: match.label,
            faction: match.faction,
            text: match.text,
          },
          rewind: true,
          accountId: current.account.id,
        });
      }
    }
    if (pendingUploads.size > 0) {
      updateSnapshot({ pendingCount: pendingUploads.size });
    }
  } catch {
    // Ignore local IndexedDB errors; persistent rewind markers remain intact.
  }
}

export async function refreshCloudSaves(): Promise<CloudSaveSummary[] | null> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return null;
  const gen = sessionGeneration;
  updateSnapshot({ loadingSaves: true });

  // Restore any persisted offline rewinds from local autosaves so a page reload never reports "synced" prematurely.
  await restorePendingRewindsFromLocal(current, gen);
  if (!isCurrentSession(gen, current.account.id)) return null;

  // Retry any failed uploads first so a list refresh never masks an unsynced turn.
  if (pendingUploads.size > 0) {
    await retryPendingUploads();
    if (!isCurrentSession(gen, current.account.id)) return null;
  }

  try {
    const resp = await fetch(`${base}/v1/saves`, {
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (!isCurrentSession(gen, current.account.id)) return null;
    if (resp.status === 401) {
      setSession(null);
      return null;
    }
    if (!resp.ok) {
      updateSnapshot({ loadingSaves: false, syncState: 'offline' });
      return null;
    }
    const data = (await resp.json()) as { saves?: CloudSaveSummary[] };
    // Re-check session generation AFTER reading the body so an account switch between headers and body never leaks saves.
    if (!isCurrentSession(gen, current.account.id)) return null;
    const saves = Array.isArray(data.saves) ? data.saves : [];
    const hasUnresolvedRewind = Array.from(readPendingRewinds()).some(
      (cid) => getCampaignOwner(cid) === current.account.id,
    );
    updateSnapshot({
      cloudSaves: saves,
      loadingSaves: false,
      syncState: pendingUploads.size > 0 || hasUnresolvedRewind ? 'offline' : 'synced',
    });
    return saves;
  } catch {
    if (isCurrentSession(gen, current.account.id)) {
      updateSnapshot({ loadingSaves: false, syncState: 'offline' });
    }
    return null;
  }
}

export async function downloadCloudSave(campaignId: string): Promise<string | null> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return null;
  const gen = sessionGeneration;
  try {
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(campaignId)}`, {
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (!isCurrentSession(gen, current.account.id)) return null;
    if (resp.status === 401) {
      setSession(null);
      return null;
    }
    if (!resp.ok) return null;
    const text = await resp.text();
    if (!isCurrentSession(gen, current.account.id)) return null;
    return text;
  } catch {
    if (isCurrentSession(gen, current.account.id)) {
      updateSnapshot({ syncState: 'offline' });
    }
    return null;
  }
}

export async function deleteCloudSave(campaignId: string): Promise<boolean> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return false;
  const gen = sessionGeneration;
  try {
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(campaignId)}`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (!isCurrentSession(gen, current.account.id)) return false;
    if (resp.status === 401) {
      setSession(null);
      return false;
    }
    if (!resp.ok) return false;
    pendingUploads.delete(campaignId);
    // Clear local ownership & pending rewind so signing out and back in never recreates a deleted cloud campaign.
    clearCampaignOwner(campaignId);
    clearCampaignRewindPending(campaignId);
    updateSnapshot({
      cloudSaves: snapshot.cloudSaves.filter((s) => s.campaignId !== campaignId),
      pendingCount: pendingUploads.size,
    });
    return true;
  } catch {
    return false;
  }
}

/** Return the newest unowned local autosave on this device, if any, for explicit user import. */
export async function findImportableLocalSave(): Promise<AutosaveRecord | null> {
  try {
    const local = await listAutosaves();
    const newest = local[0];
    if (!newest) return null;
    return getCampaignOwner(newest.campaign) === null ? newest : null;
  } catch {
    return null;
  }
}

/** Explicitly claim an unowned local autosave for the signed-in account and upload it. */
export async function importLocalSaveToAccount(record: AutosaveRecord): Promise<boolean> {
  return uploadCloudSave(
    {
      campaign: record.campaign,
      turn: record.turn,
      savedAt: record.savedAt,
      label: record.label,
      faction: record.faction,
      text: record.text,
    },
    { forceClaim: true },
  );
}

/**
 * After signing in, fetch cloud saves and push the newest local autosave ONLY if it is already
 * owned by this exact account (never auto-uploading another account's or an unowned local save).
 */
export async function syncAfterSignIn(): Promise<void> {
  const current = snapshot.session;
  if (!current) return;
  const gen = sessionGeneration;
  const cloud = await refreshCloudSaves();
  if (!cloud || !isCurrentSession(gen, current.account.id)) return;
  try {
    const local = await listAutosaves();
    const newestLocal = local[0];
    if (!newestLocal) return;
    if (getCampaignOwner(newestLocal.campaign) !== current.account.id) return;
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
