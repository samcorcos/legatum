import { useSyncExternalStore } from 'react';
import { dropKeptTurn, gamesKeptHere, listAutosaves, listNewestTurns, readAutosaveRecord, type AutosaveDraft, type AutosaveRecord, type AutosaveTurn } from './autosaveStore';
import { localGet, localSet, safeRemoveItem, sessionGet, sessionRemove, sessionSet } from './storage';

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
/** Games removed from their account on another device while turns here were unsent, with that account. */
const REMOVED_ELSEWHERE_STORAGE = 'legatum.removedElsewhere.v1';
const PENDING_SYNC_STORAGE = 'legatum.pendingSync.v1';
const CLOUD_REVISIONS_STORAGE = 'legatum.revisions.v1';
const RECORD_REVISIONS_STORAGE = 'legatum.recordRevisions.v1';
const MAX_TRACKED_OWNERS = 200;

const ENV_ACCOUNTS_URL = String(import.meta.env?.VITE_LEGATUM_ACCOUNTS_URL ?? '').replace(/\/+$/, '');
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
  deletion?: Deletion;
  session: AccountSession | null;
  /** Only the server can grant this. Undefined while a restored session awaits confirmation. */
  liveFeedbackAllowed?: boolean;
  /** Last confirmed default for new games. Older account servers omit it. */
  advisorEnabled?: boolean;
  savingAdvisor?: boolean;
  advisorSaveFailed?: boolean;
  syncState: SyncState;
  cloudSaves: CloudSaveSummary[];
  /** How the last try to read the list went: null before the first. Unless `loaded`, an empty `cloudSaves` does not
   *  mean there are none. Only the next try changes it: an upload that works says nothing about the list. */
  lastList: null | 'loaded' | 'refused' | 'unreached';
  /** Whether the server answered the last try to sync. When it did, `syncState: 'offline'` means something is still
   *  unsynced, not that this device is offline (`shownSync` in `accountFlow.ts` turns this into words). */
  answered: boolean;
  loadingSaves: boolean;
  pendingCount: number;
}

interface SupersededPendingMarker {
  turn: number;
  savedAt: string;
  rewind: boolean;
}

interface PendingUpload {
  draft: AutosaveDraft;
  rewind: boolean;
  baseRevision: number | null;
  accountId: string;
  persisted: boolean;
  supersededMarker?: SupersededPendingMarker;
}

interface UncertainWrite {
  draft: AutosaveDraft;
  rewind: boolean;
  baseRevision: number | null;
  accountId: string;
  predecessorHash?: string | null;
  persisted: boolean;
}

// The account dialog uses session identity to track its work. Keep the preference alongside it
// in the snapshot, even though the Worker and the saved record carry it on the account.
type AccountRecord = AccountInfo & { advisorEnabled?: unknown; liveFeedbackAllowed?: unknown };
function sessionData(token: string, { id, email, createdAt, advisorEnabled }: AccountRecord) {
  return {
    session: { token, account: { id, email, createdAt } },
    advisorEnabled: typeof advisorEnabled === 'boolean' ? advisorEnabled : undefined,
  };
}

function storeSession({ token, account }: AccountSession, advisorEnabled?: boolean) {
  localSet(SESSION_KEY, JSON.stringify({ token, account: { ...account, advisorEnabled } }));
}

function readStoredSession() {
  try {
    const raw = localGet(SESSION_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as { token?: string; account?: AccountRecord } | null;
    if (
      parsed &&
      typeof parsed.token === 'string' &&
      parsed.token.length > 0 &&
      parsed.account &&
      typeof parsed.account.id === 'string' &&
      typeof parsed.account.email === 'string'
    ) {
      return sessionData(parsed.token, parsed.account);
    }
    return null;
  } catch {
    return null;
  }
}

/** Campaign ids with the account each belongs (or belonged) to. */
function readAccountMap(key: string): Record<string, string> {
  try {
    const raw = localGet(key);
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

const readCampaignOwners = () => readAccountMap(CAMPAIGN_OWNERS_STORAGE);
const readRemovedElsewhere = () => readAccountMap(REMOVED_ELSEWHERE_STORAGE);

function clearRemovedElsewhere(campaignId: string): void {
  const removed = readRemovedElsewhere();
  if (!(campaignId in removed)) return;
  delete removed[campaignId];
  localSet(REMOVED_ELSEWHERE_STORAGE, JSON.stringify(removed));
}

interface PersistedPendingSync {
  accountId: string;
  turn: number;
  savedAt: string;
  rewind: boolean;
  baseRevision?: number;
  uncertainTurn?: number;
  uncertainSavedAt?: string;
  uncertainRewind?: boolean;
  uncertainBaseRevision?: number;
  uncertainHash?: string;
}

function readPendingSyncMap(): Record<string, PersistedPendingSync> {
  try {
    const raw = localGet(PENDING_SYNC_STORAGE);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
    const out: Record<string, PersistedPendingSync> = {};
    for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
      const e = v as Partial<PersistedPendingSync> | null;
      if (e && typeof e.accountId === 'string' && typeof e.turn === 'number' && typeof e.savedAt === 'string') {
        out[k] = {
          accountId: e.accountId,
          turn: e.turn,
          savedAt: e.savedAt,
          rewind: !!e.rewind,
          ...(typeof e.baseRevision === 'number' && Number.isInteger(e.baseRevision) && e.baseRevision >= 1
            ? { baseRevision: e.baseRevision }
            : {}),
          ...(typeof e.uncertainTurn === 'number' && typeof e.uncertainSavedAt === 'string'
            ? {
                uncertainTurn: e.uncertainTurn,
                uncertainSavedAt: e.uncertainSavedAt,
                uncertainRewind: !!e.uncertainRewind,
                ...(typeof e.uncertainBaseRevision === 'number' && Number.isInteger(e.uncertainBaseRevision) && e.uncertainBaseRevision >= 1
                  ? { uncertainBaseRevision: e.uncertainBaseRevision }
                  : {}),
                ...(typeof e.uncertainHash === 'string' && /^[0-9a-f]{64}$/.test(e.uncertainHash)
                  ? { uncertainHash: e.uncertainHash }
                  : {}),
              }
            : {}),
        };
      }
    }
    return out;
  } catch {
    return {};
  }
}

function writePendingSyncMap(map: Record<string, PersistedPendingSync>): boolean {
  const entries = Object.entries(map).slice(-MAX_TRACKED_OWNERS);
  if (entries.length === 0) return safeRemoveItem('local', PENDING_SYNC_STORAGE);
  return localSet(PENDING_SYNC_STORAGE, JSON.stringify(Object.fromEntries(entries))).ok;
}

function setPendingSyncEntry(campaignId: string, entry: PersistedPendingSync): boolean {
  const map = readPendingSyncMap();
  map[campaignId] = entry;
  return writePendingSyncMap(map);
}

function clearPendingSyncEntry(campaignId: string): void {
  const map = readPendingSyncMap();
  if (campaignId in map) {
    delete map[campaignId];
    writePendingSyncMap(map);
  }
}

function readCloudRevisions(): Record<string, number> {
  try {
    const raw = localGet(CLOUD_REVISIONS_STORAGE);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
    const out: Record<string, number> = {};
    for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
      if (typeof v === 'number' && Number.isInteger(v) && v >= 1) out[k] = v;
    }
    return out;
  } catch {
    return {};
  }
}

/**
 * Per-tab in-memory base revision for each campaign actually loaded or acknowledged by THIS tab.
 * Never reads another tab's revision from localStorage so a second tab cannot silently overwrite a rewind.
 * Kept through a sign-out, here or in another tab: the game being played is still at that revision. The account it was
 * read under goes with it, so a game claimed by another account later starts afresh.
 */
const loadedTabRevisions = new Map<string, { revision: number; account: string | null }>();

function holdTabRevision(campaignId: string, revision: number): void {
  loadedTabRevisions.set(campaignId, { revision, account: getCampaignOwner(campaignId) ?? snapshot.session?.account.id ?? null });
}

export function getKnownCloudRevision(campaignId: string): number | null {
  return getTabLoadedRevision(campaignId) ?? readCloudRevisions()[campaignId] ?? null;
}

export function setKnownCloudRevision(campaignId: string, revision: number): void {
  if (!Number.isInteger(revision) || revision < 1) return;
  holdTabRevision(campaignId, revision);
  const map = readCloudRevisions();
  delete map[campaignId];
  map[campaignId] = revision;
  localSet(CLOUD_REVISIONS_STORAGE, JSON.stringify(Object.fromEntries(Object.entries(map).slice(-MAX_TRACKED_OWNERS))));
}

/**
 * This tab now plays the cloud's copy of a campaign, at `revision`. Call it before that game's first autosave, which
 * uploads against this base. Whatever this device still had waiting for the campaign was left behind, so it is dropped.
 */
export function adoptCloudRevision(campaignId: string, revision: number): void {
  pendingUploads.delete(campaignId);
  uncertainWrites.delete(campaignId);
  clearPendingSyncEntry(campaignId);
  setKnownCloudRevision(campaignId, revision);
  updateSnapshot({ pendingCount: pendingCampaignCount() });
  // An upload already on its way settles later: undo what it leaves behind before this game's own upload goes.
  const gen = sessionGeneration;
  uploadChain = uploadChain.then(() => {
    if (gen !== sessionGeneration) return;
    const left = uncertainWrites.get(campaignId);
    if (left) clearUncertainWriteIfMatches(campaignId, left.draft, left.accountId, left.predecessorHash);
    setKnownCloudRevision(campaignId, revision);
  });
}

interface RecordRevisionEntry {
  campaignId: string;
  turn: number;
  savedAt: string;
  revision: number;
}

function recordRevisionKey(campaignId: string, turn: number, savedAt: string): string {
  return `${campaignId}:${turn}:${savedAt}`;
}

function readRecordRevisions(): Record<string, RecordRevisionEntry> {
  try {
    const raw = localGet(RECORD_REVISIONS_STORAGE);
    if (!raw) return {};
    const parsed = JSON.parse(raw) as unknown;
    if (!parsed || typeof parsed !== 'object' || Array.isArray(parsed)) return {};
    const out: Record<string, RecordRevisionEntry> = {};
    for (const [k, v] of Object.entries(parsed as Record<string, unknown>)) {
      const e = v as Partial<RecordRevisionEntry> | null;
      if (
        e &&
        typeof e.campaignId === 'string' &&
        typeof e.turn === 'number' &&
        typeof e.savedAt === 'string' &&
        typeof e.revision === 'number' &&
        Number.isInteger(e.revision) &&
        e.revision >= 1
      ) {
        out[k] = { campaignId: e.campaignId, turn: e.turn, savedAt: e.savedAt, revision: e.revision };
      }
    }
    return out;
  } catch {
    return {};
  }
}

export function setRecordBaseRevision(campaignId: string, turn: number, savedAt: string, revision: number): void {
  if (!Number.isInteger(revision) || revision < 1) return;
  const map = readRecordRevisions();
  const key = recordRevisionKey(campaignId, turn, savedAt);
  delete map[key];
  map[key] = { campaignId, turn, savedAt, revision };
  localSet(RECORD_REVISIONS_STORAGE, JSON.stringify(Object.fromEntries(Object.entries(map).slice(-MAX_TRACKED_OWNERS))));
}

export function getRecordBaseRevision(campaignId: string, turn: number, savedAt: string): number | null {
  return readRecordRevisions()[recordRevisionKey(campaignId, turn, savedAt)]?.revision ?? null;
}

/** Restore this tab's base revision from a specific local autosave record (e.g. on Continue after reload). */
export function restoreTabRevisionForRecord(campaignId: string, turn: number, savedAt: string): number | null {
  const rev = getRecordBaseRevision(campaignId, turn, savedAt);
  if (rev !== null) holdTabRevision(campaignId, rev);
  return rev;
}

/** Find the most recently acknowledged local record revision for a campaign on this device (for clean-reload fallback). */
function findLatestRecordRevisionForCampaign(campaignId: string, maxTurn: number): number | null {
  const entries = Object.values(readRecordRevisions()).filter(
    (e) => e.campaignId === campaignId && e.turn <= maxTurn,
  );
  if (entries.length === 0) return null;
  // The one recorded last: the device's clock can go back, and a game the server dropped starts again at revision 1.
  return entries.at(-1)!.revision;
}

export function getTabLoadedRevision(campaignId: string): number | null {
  const held = loadedTabRevisions.get(campaignId);
  const owner = getCampaignOwner(campaignId);
  return held && (!owner || !held.account || owner === held.account) ? held.revision : null;
}

export function clearKnownCloudRevision(campaignId: string): void {
  loadedTabRevisions.delete(campaignId);
  const map = readCloudRevisions();
  if (campaignId in map) {
    delete map[campaignId];
    localSet(CLOUD_REVISIONS_STORAGE, JSON.stringify(map));
  }
  const recMap = readRecordRevisions();
  let changed = false;
  for (const [k, v] of Object.entries(recMap)) {
    if (v.campaignId === campaignId) {
      delete recMap[k];
      changed = true;
    }
  }
  if (changed) localSet(RECORD_REVISIONS_STORAGE, JSON.stringify(recMap));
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
  clearRemovedElsewhere(campaignId);
}

export function clearCampaignOwner(campaignId: string): void {
  const owners = readCampaignOwners();
  if (campaignId in owners) {
    delete owners[campaignId];
    localSet(CAMPAIGN_OWNERS_STORAGE, JSON.stringify(owners));
  }
}

/** Forget that a deleted account owned any game here, so nothing is kept for it or sent to another account. */
function forgetAccountGames(accountId: string): void {
  for (const [campaignId, owner] of Object.entries(readCampaignOwners())) if (owner === accountId) clearCampaignOwner(campaignId);
  for (const [campaignId, entry] of Object.entries(readPendingSyncMap())) if (entry.accountId === accountId) clearPendingSyncEntry(campaignId);
  for (const [campaignId, account] of Object.entries(readRemovedElsewhere())) if (account === accountId) clearRemovedElsewhere(campaignId);
}

/**
 * Whether a game's newest kept turn still has to reach its owner's account, so starting another game must not drop it.
 * A turn played while signed out leaves no note, only a save the server never acknowledged. A game removed on another
 * device is kept too: only the player can say whether to sync it again (`findImportableLocalSave`).
 */
export function unsentTurn(newest: AutosaveTurn): boolean {
  if (newest.campaign in readRemovedElsewhere()) return true;
  const owner = getCampaignOwner(newest.campaign);
  if (!owner) return false;
  if (readPendingSyncMap()[newest.campaign]?.accountId === owner) return true;
  return getRecordBaseRevision(newest.campaign, newest.turn, newest.savedAt) === null;
}

/** A kept turn with its save text, ready to upload; null when the text is gone or the slot was reused. */
async function keptDraft(turn: AutosaveTurn): Promise<AutosaveDraft | null> {
  const record = await readAutosaveRecord(turn.id);
  if (!record || record.campaign !== turn.campaign || record.turn !== turn.turn || record.savedAt !== turn.savedAt) {
    return null;
  }
  const { campaign, turn: number, savedAt, label, faction, text } = record;
  return { campaign, turn: number, savedAt, label, faction, text };
}

/** Claim ownership of a newly created campaign when signed in. */
export function claimNewCampaignIfSignedIn(campaignId: string): void {
  const session = snapshot.session;
  if (session && accountsEnabled()) {
    setCampaignOwner(campaignId, session.account.id);
  }
}

let sessionGeneration = 0;
// A reload can interrupt DELETE before fetch settles. Keep only the account ID and
// whether this tab saw the server sign it out. Never persist credentials or replay a request.
type Deletion = { id: string; kind: 'pending' | 'uncertain' | 'notice' };
const DELETION_KEY = 'legatum.accountDeletion.v1';

function restoreDeletion(session: AccountSession | null): Deletion | undefined {
  const saved = sessionGet(DELETION_KEY);
  if (!saved) return;
  if (session && saved === 'attempt:' + session.account.id) return { id: session.account.id, kind: 'uncertain' };
  if (!session && saved.startsWith('notice:')) return { id: saved.slice(7), kind: 'notice' };
  // Another tab signed out or switched accounts.
  sessionRemove(DELETION_KEY);
}

function persistDeletion(deletion?: Deletion) {
  if (deletion) sessionSet(DELETION_KEY, (deletion.kind === 'notice' ? 'notice:' : 'attempt:') + deletion.id);
  else sessionRemove(DELETION_KEY);
}

function setDeletion(deletion?: Deletion) {
  persistDeletion(deletion);
  updateSnapshot({ deletion });
}

export function dismissDeletionNotice(notice: Deletion) {
  if (notice.kind === 'notice' && snapshot.deletion === notice) setDeletion();
}

let uploadChain: Promise<void> = Promise.resolve();
/** Number of upload / retry tasks currently executing or queued on `uploadChain` for this session. */
let queuedUploads = 0;
type CloudMutation =
  | { seq: number; campaignId: string; kind: 'put'; save: CloudSaveSummary }
  | { seq: number; campaignId: string; kind: 'delete' };
/** Monotonic sequence for cloud list mutations (PUT / DELETE) in this session, used to reconcile late GETs. */
let cloudMutationSeq = 0;
let listRequestSeq = 0;
let appliedListRequestSeq = 0;
let cloudMutations: CloudMutation[] = [];
const inFlightListStarts = new Map<number, number>();
const pendingUploads = new Map<string, PendingUpload>();
/** Separate from pendingUploads: tracks any in-flight write whose server outcome became uncertain (network/5xx). */
const uncertainWrites = new Map<string, UncertainWrite>();

function pruneCloudMutations(): void {
  if (inFlightListStarts.size === 0) {
    cloudMutations = [];
    return;
  }
  let oldest = Infinity;
  for (const seq of inFlightListStarts.values()) {
    if (seq < oldest) oldest = seq;
  }
  cloudMutations = cloudMutations.filter((m) => m.seq > oldest);
}

function recordCloudPut(save: CloudSaveSummary): void {
  cloudMutationSeq++;
  if (inFlightListStarts.size > 0) {
    cloudMutations.push({ seq: cloudMutationSeq, campaignId: save.campaignId, kind: 'put', save });
  }
}

function recordCloudDelete(campaignId: string): void {
  cloudMutationSeq++;
  if (inFlightListStarts.size > 0) {
    cloudMutations.push({ seq: cloudMutationSeq, campaignId, kind: 'delete' });
  }
}

function matchesPersistedDraft(
  entry: PersistedPendingSync | undefined,
  accountId: string,
  draft: AutosaveDraft,
): boolean {
  return (
    !!entry &&
    entry.accountId === accountId &&
    entry.turn === draft.turn &&
    entry.savedAt === draft.savedAt
  );
}

function matchesSupersededMarker(
  entry: PersistedPendingSync | undefined,
  accountId: string,
  marker: SupersededPendingMarker | undefined,
): boolean {
  return (
    !!entry &&
    !!marker &&
    entry.accountId === accountId &&
    entry.turn === marker.turn &&
    entry.savedAt === marker.savedAt &&
    entry.rewind === marker.rewind
  );
}

function matchesPendingCandidate(
  entry: PersistedPendingSync,
  accountId: string,
  draft: AutosaveDraft,
): boolean {
  if (entry.accountId !== accountId) return false;
  if (draft.turn === entry.turn && draft.savedAt === entry.savedAt) return true;
  // Preserve intentional later progress played after the pending marker (e.g. while signed out),
  // but never give an older or already-acknowledged record permission to upload/rewind under it.
  return draft.turn > entry.turn && getRecordBaseRevision(draft.campaign, draft.turn, draft.savedAt) === null;
}

function serverHasCaughtUp(
  serverSave: CloudSaveSummary | undefined,
  turn: number,
  savedAt: string,
): boolean {
  if (!serverSave) return false;
  if (serverSave.turn > turn) return true;
  return serverSave.turn === turn && serverSave.savedAt === savedAt;
}

function matchesPersistedUncertain(
  entry: PersistedPendingSync | undefined,
  accountId: string,
  turn: number,
  savedAt: string,
): boolean {
  return (
    !!entry &&
    entry.accountId === accountId &&
    entry.uncertainTurn === turn &&
    entry.uncertainSavedAt === savedAt
  );
}

function enqueueUploadTask<T>(
  current: AccountSession,
  gen: number,
  work: () => Promise<T>,
  fallback: T,
): Promise<T> {
  queuedUploads++;
  const run = uploadChain.then(async () => {
    try {
      if (!isCurrentSession(gen, current.account.id)) return fallback;
      return await work();
    } finally {
      if (gen === sessionGeneration) {
        queuedUploads = Math.max(0, queuedUploads - 1);
        if (queuedUploads === 0 && isCurrentSession(gen, current.account.id)) {
          const nextPending = pendingCampaignCount();
          const nextSync = computeSyncState(current.account.id);
          if (snapshot.syncState === 'syncing' || snapshot.pendingCount !== nextPending) {
            updateSnapshot({
              pendingCount: nextPending,
              syncState: nextSync,
            });
          }
        }
      }
    }
  });
  uploadChain = run.then(() => undefined, () => undefined);
  return run;
}

function pendingCampaignCount(): number {
  if (uncertainWrites.size === 0) return pendingUploads.size;
  if (pendingUploads.size === 0) return uncertainWrites.size;
  let count = pendingUploads.size;
  for (const cid of uncertainWrites.keys()) {
    if (!pendingUploads.has(cid)) count++;
  }
  return count;
}

function hasPersistedPendingForAccount(accountId: string): boolean {
  const persisted = readPendingSyncMap();
  return Object.entries(persisted).some(
    ([cid, entry]) => entry.accountId === accountId && getCampaignOwner(cid) === accountId,
  );
}

function computeSyncState(
  accountId: string,
  options: { hasUnresolvedPersisted?: boolean; hasQueuedAfter?: boolean } = {},
): SyncState {
  if (options.hasQueuedAfter) return 'syncing';
  if (
    pendingUploads.size > 0 ||
    uncertainWrites.size > 0 ||
    (options.hasUnresolvedPersisted ?? hasPersistedPendingForAccount(accountId))
  ) {
    return 'offline';
  }
  return 'synced';
}

function finishRefreshOnUploadChain(gen: number, accountId: string, apply: () => void): Promise<void> {
  const run = uploadChain.then(() => {
    if (!isCurrentSession(gen, accountId)) return;
    apply();
  });
  uploadChain = run.then(() => undefined, () => undefined);
  return run;
}

function storedAccount() {
  const stored = readStoredSession();
  const session = stored?.session ?? null;
  return { session, liveFeedbackAllowed: undefined, deletion: restoreDeletion(session), advisorEnabled: stored?.advisorEnabled, savingAdvisor: false, advisorSaveFailed: false };
}

let snapshot: AccountSnapshot = {
  ...storedAccount(),
  syncState: 'idle',
  cloudSaves: [],
  lastList: null,
  answered: true,
  loadingSaves: false,
  pendingCount: 0,
};

const listeners = new Set<() => void>();

/** When a synced game was last played. The server lists by upload time, and an old game's turn can arrive late. */
export const playedAt = (save: CloudSaveSummary): number => Date.parse(save.savedAt) || save.updatedAt;

/** The list with this save in it. Past ten games the server drops the one uploaded longest ago, so the list does too. */
function applyCloudSaveToList(saves: CloudSaveSummary[], save: CloudSaveSummary): CloudSaveSummary[] {
  return [save, ...saves.filter((s) => s.campaignId !== save.campaignId)]
    .sort((a, b) => b.updatedAt - a.updatedAt || b.turn - a.turn)
    .slice(0, 10);
}

function withCloudSave(save: CloudSaveSummary): CloudSaveSummary[] {
  return applyCloudSaveToList(snapshot.cloudSaves, save);
}

function reconcileFetchedCloudSaves(fetched: CloudSaveSummary[], sinceSeq: number): CloudSaveSummary[] {
  const newer = cloudMutations.filter((m) => m.seq > sinceSeq);
  if (newer.length === 0) return fetched;
  let result = [...fetched];
  for (const mutation of newer) {
    if (mutation.kind === 'delete') {
      result = result.filter((s) => s.campaignId !== mutation.campaignId);
    } else {
      const existing = result.find((s) => s.campaignId === mutation.campaignId);
      const fetchedRev = existing?.revision ?? 0;
      const mutRev = mutation.save.revision ?? 0;
      if (!existing || mutRev === 0 || fetchedRev <= mutRev) {
        result = applyCloudSaveToList(result, mutation.save);
      }
    }
  }
  return result;
}

function updateSnapshot(patch: Partial<AccountSnapshot>): void {
  snapshot = { ...snapshot, ...patch };
  // One order everywhere (Continue, both account lists): last played first.
  if (patch.cloudSaves) snapshot.cloudSaves = [...patch.cloudSaves].sort((a, b) => playedAt(b) - playedAt(a));
  for (const listener of listeners) listener();
}

function isCurrentSession(gen: number, accountId: string): boolean {
  return gen === sessionGeneration && snapshot.session?.account.id === accountId;
}

/** Whether the player ended the last session (Sign out, or deleting the account), not the server. */
let endedByPlayer = false;
export const playerSignedOut = (): boolean => endedByPlayer;

function setSession(next: AccountSession | null, byPlayer = false, advisorEnabled?: boolean, liveFeedbackAllowed?: boolean): void {
  endedByPlayer = byPlayer;
  sessionGeneration++;
  const deletion = !next && !byPlayer && snapshot.deletion
    ? { id: snapshot.deletion.id, kind: 'notice' as const }
    : undefined;
  persistDeletion(deletion);
  queuedUploads = 0;
  cloudMutationSeq = 0;
  listRequestSeq = 0;
  appliedListRequestSeq = 0;
  cloudMutations = [];
  inFlightListStarts.clear();
  pendingUploads.clear();
  uncertainWrites.clear();
  uploadChain = Promise.resolve();
  if (next) {
    storeSession(next, advisorEnabled);
  } else {
    safeRemoveItem('local', SESSION_KEY);
  }
  updateSnapshot({
    session: next, liveFeedbackAllowed,
    advisorEnabled, savingAdvisor: false, advisorSaveFailed: false,
    deletion,
    pendingCount: 0,
    cloudSaves: [],
    lastList: null,
    answered: true,
    syncState: 'idle',
    loadingSaves: false,
  });
}

// Another tab signed in, signed out or changed accounts: this one follows, so it neither keeps using a session that has
// ended nor goes on offering what only an account opens.
function followOtherTabs(e: StorageEvent): void {
  if (e.key !== SESSION_KEY && e.key !== null) return; // null: all storage was cleared
  followStoredSession();
}
function followStoredSession() {
  const stored = readStoredSession();
  if (stored?.session.token !== snapshot.session?.token) {
    setSession(stored?.session ?? null, true, stored?.advisorEnabled);
    if (stored) void refreshAccount();
  } else if (stored?.advisorEnabled !== undefined && stored.advisorEnabled !== snapshot.advisorEnabled) {
    // Older tabs can rewrite this session without the field. Only follow an explicit choice.
    ++advisorRequest;
    updateSnapshot({ advisorEnabled: stored.advisorEnabled, savingAdvisor: false, advisorSaveFailed: false });
  }
}
if (typeof window !== 'undefined') window.addEventListener('storage', followOtherTabs);

export function getAccountSnapshot(): AccountSnapshot {
  return snapshot;
}

export function getAccountSession(): AccountSession | null {
  return snapshot.session;
}

/** Reset in-memory state from localStorage (for tests). */
export function resetAccountStateForTest(): void {
  sessionGeneration++;
  queuedUploads = 0;
  cloudMutationSeq = 0;
  listRequestSeq = 0;
  appliedListRequestSeq = 0;
  cloudMutations = [];
  inFlightListStarts.clear();
  pendingUploads.clear();
  uncertainWrites.clear();
  loadedTabRevisions.clear();
  uploadChain = Promise.resolve();
  updateSnapshot({
    ...storedAccount(),
    syncState: 'idle',
    cloudSaves: [],
    lastList: null,
    answered: true,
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

// A preference write can supersede the advisor part of a read without discarding its permission check.
let advisorRequest = 0;
let accountRequest = 0;
// Page load and Continue can overlap. A failed request must not discard a successful answer.
let appliedAccountRequest = 0;

export async function refreshAccount(): Promise<void> {
  const { session, savingAdvisor } = snapshot;
  const base = accountsUrl();
  if (!session || !base) return;
  const request = ++accountRequest, advisor = advisorRequest, gen = sessionGeneration;
  const before = localGet(SESSION_KEY);
  try {
    const resp = await fetch(`${base}/v1/account`, { headers: { Authorization: `Bearer ${session.token}` } });
    const data = resp.ok ? await resp.json() as { account?: AccountRecord } : null;
    if (isCurrentSession(gen, session.account.id) && localGet(SESSION_KEY) !== before) followStoredSession();
    if (request < appliedAccountRequest || !isCurrentSession(gen, session.account.id)) return;
    if (resp.status === 401) return setSession(null);
    if (!resp.ok) return;
    appliedAccountRequest = request;
    const account = data?.account;
    const same = account?.id === session.account.id;
    const patch: Partial<AccountSnapshot> = { liveFeedbackAllowed: same && account.liveFeedbackAllowed === true };
    if (same && !savingAdvisor && advisor === advisorRequest && typeof account.advisorEnabled === 'boolean') {
      patch.advisorEnabled = account.advisorEnabled;
      patch.advisorSaveFailed = false;
      if (readStoredSession()?.session.token === session.token) storeSession(session, account.advisorEnabled);
    }
    updateSnapshot(patch);
  } catch { /* Offline. Keep only what was already confirmed for this session. */ }
}

export async function saveAdvisorDefault(enabled: boolean): Promise<void> {
  const { session, savingAdvisor, advisorEnabled } = snapshot;
  const base = accountsUrl();
  if (!session || !base || savingAdvisor || advisorEnabled === undefined) return;
  const gen = sessionGeneration, request = ++advisorRequest;
  const before = localGet(SESSION_KEY);
  updateSnapshot({ savingAdvisor: true, advisorSaveFailed: false });
  let resp: Response | undefined;
  let value: unknown;
  try {
    resp = await fetch(`${base}/v1/account/preferences`, {
      method: 'PUT', headers: { Authorization: `Bearer ${session.token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ advisorEnabled: enabled }),
    });
    if (resp.ok) value = (await resp.json() as { advisorEnabled?: unknown }).advisorEnabled;
  } catch { /* Offline or unreadable reply. Keep the last confirmed choice. */ }
  if (isCurrentSession(gen, session.account.id) && localGet(SESSION_KEY) !== before) followStoredSession();
  if (request !== advisorRequest || !isCurrentSession(gen, session.account.id)) return;
  if (resp?.status === 401) return setSession(null);
  if (value !== enabled) {
    updateSnapshot({ savingAdvisor: false, advisorSaveFailed: true });
    return;
  }
  if (readStoredSession()?.session.token === session.token) storeSession(session, enabled);
  updateSnapshot({ advisorEnabled: enabled, savingAdvisor: false, advisorSaveFailed: false });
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
  const gen = sessionGeneration;
  try {
    const resp = await fetch(`${base}/v1/auth/verify-code`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: email.trim(), code: code.replace(/\s+/g, '') }),
    });
    if (!resp.ok) {
      return { ok: false, error: await readErrorMessage(resp, 'Could not verify that code. Try again.') };
    }
    const data = (await resp.json()) as { token?: string; account?: AccountRecord };
    if (!data.token || !data.account?.id || !data.account?.email) {
      return { ok: false, error: 'Unexpected reply from the accounts service.' };
    }
    const { session, advisorEnabled } = sessionData(data.token, data.account);
    // Signed in from another tab while this code was being checked: that newer sign-in stands, and this one is ended.
    if (gen !== sessionGeneration) {
      void endServerSession(base, session.token);
      return { ok: false, error: 'You signed in from another tab.' };
    }
    setSession(session, false, advisorEnabled, data.account.liveFeedbackAllowed === true);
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
  setSession(null, true);
  if (!current || !base) return;
  await endServerSession(base, current.token);
}

async function endServerSession(base: string, token: string): Promise<void> {
  try {
    await fetch(`${base}/v1/auth/sign-out`, { method: 'POST', headers: { Authorization: `Bearer ${token}` } });
  } catch {
    // The session is already gone from this device; ignore network failure on sign-out.
  }
}

/** No certain answer: the account may already be deleted. */
export const DELETE_UNCONFIRMED = 'We could not confirm your account was deleted. Check your connection and try again.';
/** Signed out after such an answer: that is also what a deleted account looks like. */
export const MAYBE_DELETED = 'You have been signed out. Your account may already be deleted.';

export async function deleteAccount(): Promise<{ ok: true } | { ok: false; error: string; signedOut?: 'server' }> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return { ok: false, error: 'You are not signed in.' };
  const gen = sessionGeneration;
  const previous = snapshot.deletion;
  const id = current.account.id;
  setDeletion({ id, kind: 'pending' });
  try {
    const resp = await fetch(`${base}/v1/account`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${current.token}` },
    });
    const still = isCurrentSession(gen, current.account.id);
    // A server sign-out advances the generation once. A later login, even to
    // this same account, owns its own notice and must not be changed here.
    const ownNotice = sessionGeneration === gen + 1 &&
      snapshot.deletion?.kind === 'notice' && snapshot.deletion.id === id;
    // Deleted, even if a refresh or an upload was refused first and signed out here meanwhile.
    if (resp.ok) {
      if (still) setSession(null, true);
      else if (ownNotice) setDeletion();
      forgetAccountGames(id);
      return { ok: true };
    }
    if (!still) {
      // A refused first attempt settles only the doubt it introduced.
      if (ownNotice && !previous && resp.status >= 400 && resp.status < 500) setDeletion();
      return { ok: false, error: 'Your session changed.' };
    }
    if (resp.status === 401) {
      const error = previous ? MAYBE_DELETED : 'You were signed out. Sign in again to delete your account.';
      if (!previous) setDeletion();
      setSession(null);
      return { ok: false, error, signedOut: 'server' };
    }
    // A server error may come after the account is gone.
    if (resp.status >= 500) {
      setDeletion({ id, kind: 'uncertain' });
      return { ok: false, error: DELETE_UNCONFIRMED };
    }
    setDeletion(previous);
    return { ok: false, error: await readErrorMessage(resp, 'Could not delete your account. Try again.') };
  } catch {
    // Signed out or in as someone else meanwhile: the doubt is not about the account here now.
    if (isCurrentSession(gen, current.account.id)) setDeletion({ id, kind: 'uncertain' });
    return { ok: false, error: DELETE_UNCONFIRMED };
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

async function sha256HexClient(text: string): Promise<string | null> {
  try {
    if (!globalThis.crypto?.subtle) return null;
    const digest = new Uint8Array(await globalThis.crypto.subtle.digest('SHA-256', new TextEncoder().encode(text)));
    return Array.from(digest, (b) => b.toString(16).padStart(2, '0')).join('');
  } catch {
    return null;
  }
}

async function recordUncertainWrite(
  draft: AutosaveDraft,
  rewind: boolean,
  baseRevision: number | null,
  accountId: string,
  gen: number,
  predecessorHash?: string | null,
): Promise<boolean> {
  if (!isCurrentSession(gen, accountId) || getCampaignOwner(draft.campaign) !== accountId) {
    return false;
  }
  // Retain the earliest unresolved uncertain write for this campaign until reconciled.
  if (!uncertainWrites.has(draft.campaign)) {
    uncertainWrites.set(draft.campaign, {
      draft,
      rewind,
      baseRevision,
      accountId,
      predecessorHash: predecessorHash ?? null,
      persisted: false,
    });
  }
  const u = uncertainWrites.get(draft.campaign)!;
  const existingBefore = readPendingSyncMap()[draft.campaign];
  const existingForAccount = existingBefore?.accountId === accountId ? existingBefore : undefined;
  // If an earlier evicted predecessor's proof is already persisted (different turn or savedAt), preserve it verbatim across retries!
  if (
    existingForAccount?.uncertainHash &&
    existingForAccount.uncertainTurn !== undefined &&
    existingForAccount.uncertainSavedAt &&
    (predecessorHash === existingForAccount.uncertainHash ||
      existingForAccount.uncertainTurn !== draft.turn ||
      existingForAccount.uncertainSavedAt !== draft.savedAt)
  ) {
    const saved = setPendingSyncEntry(draft.campaign, {
      ...existingForAccount,
      accountId,
      turn: existingForAccount.turn ?? draft.turn,
      savedAt: existingForAccount.savedAt ?? draft.savedAt,
    });
    if (saved) u.persisted = true;
    return true;
  }
  const uHash = (await sha256HexClient(u.draft.text)) ?? undefined;
  // Revalidate session generation, ownership, and uncertain-write identity after async hashing before persisting.
  if (
    !isCurrentSession(gen, accountId) ||
    getCampaignOwner(draft.campaign) !== accountId ||
    uncertainWrites.get(draft.campaign) !== u
  ) {
    return false;
  }
  const latestRaw = readPendingSyncMap()[draft.campaign];
  const latestForAccount = latestRaw?.accountId === accountId ? latestRaw : undefined;
  const saved = setPendingSyncEntry(draft.campaign, {
    accountId,
    turn: latestForAccount?.turn ?? draft.turn,
    savedAt: latestForAccount?.savedAt ?? draft.savedAt,
    rewind: latestForAccount?.rewind ?? rewind,
    ...(latestForAccount?.baseRevision !== undefined ? { baseRevision: latestForAccount.baseRevision } : baseRevision !== null ? { baseRevision } : {}),
    uncertainTurn: u.draft.turn,
    uncertainSavedAt: u.draft.savedAt,
    uncertainRewind: u.rewind,
    ...(u.baseRevision !== null ? { uncertainBaseRevision: u.baseRevision } : {}),
    ...(uHash ? { uncertainHash: uHash } : {}),
  });
  if (saved) u.persisted = true;
  return true;
}

function clearUncertainWriteIfMatches(
  campaignId: string,
  draft: AutosaveDraft,
  accountId: string,
  predecessorHash?: string | null,
): void {
  const cur = uncertainWrites.get(campaignId);
  if (
    cur &&
    cur.accountId === accountId &&
    cur.draft.turn === draft.turn &&
    cur.draft.savedAt === draft.savedAt
  ) {
    uncertainWrites.delete(campaignId);
  }
  const existing = readPendingSyncMap()[campaignId];
  const matchesUncertain =
    !!existing &&
    existing.accountId === accountId &&
    existing.uncertainTurn !== undefined &&
    ((existing.uncertainTurn === draft.turn && existing.uncertainSavedAt === draft.savedAt) ||
      (!!predecessorHash && existing.uncertainHash === predecessorHash));
  if (matchesUncertain) {
    const {
      uncertainTurn: _t,
      uncertainSavedAt: _s,
      uncertainRewind: _r,
      uncertainBaseRevision: _b,
      uncertainHash: _h,
      ...rest
    } = existing;
    setPendingSyncEntry(campaignId, rest);
  }
}

/** A synced copy is gone from the account: this device's game belongs to no account again, so nothing brings the copy back. */
function forgetCloudCopy(campaignId: string): void {
  pendingUploads.delete(campaignId);
  uncertainWrites.delete(campaignId);
  clearCampaignOwner(campaignId);
  clearRemovedElsewhere(campaignId);
  clearPendingSyncEntry(campaignId);
  clearKnownCloudRevision(campaignId);
  updateSnapshot({
    cloudSaves: snapshot.cloudSaves.filter((s) => s.campaignId !== campaignId),
    pendingCount: pendingCampaignCount(),
  });
}

async function performUpload(
  draft: AutosaveDraft,
  rewind: boolean,
  baseRevision: number | null,
  current: AccountSession,
  gen: number,
  predecessorHash?: string | null,
  supersededMarker?: SupersededPendingMarker,
): Promise<boolean> {
  const base = accountsUrl();
  if (!base || !isCurrentSession(gen, current.account.id)) return false;

  updateSnapshot({ syncState: 'syncing' });
  const effectiveBase = baseRevision ?? getTabLoadedRevision(draft.campaign) ?? null;
  let answered = false;
  try {
    const gz = await gzipText(draft.text);
    if (!isCurrentSession(gen, current.account.id) || getCampaignOwner(draft.campaign) !== current.account.id) {
      return false;
    }
    const faction = asciiHeader(draft.faction);
    const headers: Record<string, string> = {
      Authorization: `Bearer ${current.token}`,
      'Content-Type': 'application/json',
      ...(faction ? { 'X-Save-Faction': faction } : {}),
      ...(rewind ? { 'X-Save-Rewind': '1' } : {}),
      ...(effectiveBase !== null ? { 'X-Save-Base-Revision': String(effectiveBase) } : {}),
      ...(predecessorHash ? { 'X-Save-Predecessor-Hash': predecessorHash } : {}),
      ...(gz ? { 'Content-Encoding': 'gzip' } : {}),
    };
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(draft.campaign)}`, {
      method: 'PUT',
      headers,
      body: gz ? (gz as unknown as BodyInit) : draft.text,
    });
    if (!isCurrentSession(gen, current.account.id)) return false;
    answered = true;
    updateSnapshot({ answered });
    if (resp.status === 401) {
      setSession(null);
      return false;
    }
    if (resp.status === 409) {
      const data = (await resp.json().catch(() => ({}))) as { reason?: string; save?: CloudSaveSummary };
      if (!isCurrentSession(gen, current.account.id)) return false;
      if (data.reason === 'deleted') {
        // Removed from the account on another device. It stays here as an unsynced game, and the Account page offers
        // to sync it.
        forgetCloudCopy(draft.campaign);
        recordCloudDelete(draft.campaign);
        localSet(REMOVED_ELSEWHERE_STORAGE, JSON.stringify({ ...readRemovedElsewhere(), [draft.campaign]: current.account.id }));
        updateSnapshot({
          syncState: computeSyncState(current.account.id, { hasQueuedAfter: queuedUploads > 1 }),
        });
        return false;
      }
      // A replayed predecessor that is stale is settled: its successor, still pending, goes next.
      // The newest draft is not: the server cannot say whether its later turn holds this device's progress.
      // Never promote conflict metadata to knownCloudRevision until the client actually loads that cloud save.
      const superseded = pendingUploads.has(draft.campaign) && pendingUploads.get(draft.campaign)?.draft !== draft;
      if (superseded && !rewind && data.reason === 'stale' && data.save && data.save.turn > draft.turn) {
        clearUncertainWriteIfMatches(draft.campaign, draft, current.account.id, predecessorHash);
        recordCloudPut(data.save);
        const nextSaves = withCloudSave(data.save);
        updateSnapshot({
          cloudSaves: nextSaves,
          pendingCount: pendingCampaignCount(),
          syncState: computeSyncState(current.account.id, { hasQueuedAfter: queuedUploads > 1 }),
        });
        return true;
      }
      // Unresolved conflict (e.g. a later turn on the server, device clock disagreement or rewind conflict): keep progress pending & visible.
      const existingPending = pendingUploads.get(draft.campaign);
      if (existingPending?.draft === draft) {
        pendingUploads.set(draft.campaign, {
          ...existingPending,
          draft,
          rewind,
          baseRevision: effectiveBase,
          accountId: current.account.id,
        });
      }
      updateSnapshot({ pendingCount: pendingCampaignCount(), syncState: 'offline' });
      return false;
    }
    if (!resp.ok) {
      // Server outcome is uncertain (5xx): always record in uncertainWrites even if a newer turn already replaced pendingUploads.
      const recorded = await recordUncertainWrite(draft, rewind, effectiveBase, current.account.id, gen, predecessorHash);
      if (!recorded || !isCurrentSession(gen, current.account.id)) return false;
      const existingPending = pendingUploads.get(draft.campaign);
      if (existingPending?.draft === draft) {
        pendingUploads.set(draft.campaign, {
          ...existingPending,
          draft,
          rewind,
          baseRevision: effectiveBase,
          accountId: current.account.id,
          persisted:
            existingPending.persisted ||
            matchesPersistedDraft(readPendingSyncMap()[draft.campaign], current.account.id, draft),
        });
      }
      updateSnapshot({ pendingCount: pendingCampaignCount(), syncState: 'offline' });
      return false;
    }
    // Require a valid JSON body with an integer save.revision before acknowledging; truncated/corrupt 200s are uncertain.
    const data = (await resp.json()) as { save?: CloudSaveSummary };
    if (!isCurrentSession(gen, current.account.id)) return false;
    const ackRev = data?.save?.revision;
    if (typeof ackRev !== 'number' || !Number.isInteger(ackRev) || ackRev < 1) {
      const recorded = await recordUncertainWrite(draft, rewind, effectiveBase, current.account.id, gen, predecessorHash);
      if (!recorded || !isCurrentSession(gen, current.account.id)) return false;
      const existingPending = pendingUploads.get(draft.campaign);
      if (existingPending?.draft === draft) {
        pendingUploads.set(draft.campaign, {
          ...existingPending,
          draft,
          rewind,
          baseRevision: effectiveBase,
          accountId: current.account.id,
          persisted:
            existingPending.persisted ||
            matchesPersistedDraft(readPendingSyncMap()[draft.campaign], current.account.id, draft),
        });
      }
      updateSnapshot({ pendingCount: pendingCampaignCount(), syncState: 'offline' });
      return false;
    }
    setKnownCloudRevision(draft.campaign, ackRev);
    setRecordBaseRevision(draft.campaign, draft.turn, draft.savedAt, ackRev);
    clearUncertainWriteIfMatches(draft.campaign, draft, current.account.id, predecessorHash);
    // Only clear the pending entry and persistent sync marker if this draft matches it, or if this upload
    // was explicitly selected to supersede that specific persisted marker and it is still unchanged.
    const pending = pendingUploads.get(draft.campaign);
    if (pending?.draft === draft) {
      pendingUploads.delete(draft.campaign);
    }
    if (!pendingUploads.has(draft.campaign)) {
      const persisted = readPendingSyncMap()[draft.campaign];
      if (
        (matchesPersistedDraft(persisted, current.account.id, draft) && (!persisted?.rewind || rewind)) ||
        matchesSupersededMarker(persisted, current.account.id, supersededMarker)
      ) {
        clearPendingSyncEntry(draft.campaign);
      }
    }
    if (data.save) recordCloudPut(data.save);
    const nextSaves = data.save
      ? withCloudSave(data.save)
      : snapshot.cloudSaves;
    updateSnapshot({
      cloudSaves: nextSaves,
      pendingCount: pendingCampaignCount(),
      syncState: computeSyncState(current.account.id, { hasQueuedAfter: queuedUploads > 1 }),
    });
    return true;
  } catch {
    if (isCurrentSession(gen, current.account.id)) {
      // Network drop or truncated JSON body: server may have committed this write — always record in uncertainWrites!
      const recorded = await recordUncertainWrite(draft, rewind, effectiveBase, current.account.id, gen, predecessorHash);
      if (!recorded || !isCurrentSession(gen, current.account.id)) return false;
      const existingPending = pendingUploads.get(draft.campaign);
      if (existingPending?.draft === draft) {
        pendingUploads.set(draft.campaign, {
          ...existingPending,
          draft,
          rewind,
          baseRevision: effectiveBase,
          accountId: current.account.id,
          persisted:
            existingPending.persisted ||
            matchesPersistedDraft(readPendingSyncMap()[draft.campaign], current.account.id, draft),
        });
      }
      updateSnapshot({ pendingCount: pendingCampaignCount(), syncState: 'offline', answered });
    }
    return false;
  }
}

/**
 * Shared reconciliation + upload path used by both uploadCloudSave and retryPendingUploads:
 * replays any uncertain predecessor write first (recovering its committed revision) before sending the latest draft,
 * or supplies the persisted SHA-256 predecessor digest if the predecessor payload was evicted from rolling IndexedDB.
 */
async function flushCampaignUpload(
  campaignId: string,
  expectedDraft: AutosaveDraft,
  current: AccountSession,
  gen: number,
): Promise<boolean> {
  if (!isCurrentSession(gen, current.account.id)) return false;
  const latest = pendingUploads.get(campaignId);
  if (!latest || latest.draft !== expectedDraft) {
    return true;
  }
  const persistedBefore = readPendingSyncMap()[campaignId];
  const ownerValid = getCampaignOwner(campaignId) === current.account.id;
  const persistedValid = latest.persisted
    ? !!persistedBefore &&
      (matchesPersistedDraft(persistedBefore, current.account.id, expectedDraft) ||
        matchesSupersededMarker(persistedBefore, current.account.id, latest.supersededMarker))
    : !persistedBefore || persistedBefore.accountId === current.account.id;
  if (!ownerValid || !persistedValid) {
    if (pendingUploads.get(campaignId)?.draft === expectedDraft) pendingUploads.delete(campaignId);
    if (uncertainWrites.get(campaignId)?.accountId === current.account.id) uncertainWrites.delete(campaignId);
    return false;
  }
  const uncertain = uncertainWrites.get(campaignId);
  const sameAsUncertain =
    !!uncertain &&
    uncertain.draft.turn === expectedDraft.turn &&
    uncertain.draft.savedAt === expectedDraft.savedAt;
  if (uncertain && uncertain.accountId === current.account.id && !sameAsUncertain) {
    const validUncertain = uncertain.persisted
      ? matchesPersistedUncertain(persistedBefore, current.account.id, uncertain.draft.turn, uncertain.draft.savedAt) ||
        (!!uncertain.predecessorHash && persistedBefore?.uncertainHash === uncertain.predecessorHash)
      : !persistedBefore || persistedBefore.accountId === current.account.id;
    if (!validUncertain) {
      if (uncertainWrites.get(campaignId) === uncertain) uncertainWrites.delete(campaignId);
    } else {
      const predOk = await performUpload(
        uncertain.draft,
        uncertain.rewind,
        uncertain.baseRevision,
        current,
        gen,
        uncertain.predecessorHash,
      );
      if (!predOk || !isCurrentSession(gen, current.account.id)) return false;
    }
  }
  const currentLatest = pendingUploads.get(campaignId);
  if (!currentLatest || currentLatest.draft !== expectedDraft) return true;
  if (getCampaignOwner(campaignId) !== current.account.id) {
    pendingUploads.delete(campaignId);
    return false;
  }
  // If an uncertain predecessor's payload was evicted from IndexedDB after reload, supply its persisted SHA-256 digest
  // (retaining that proof across retries even if the successor itself hits a network interruption).
  const persisted = readPendingSyncMap()[campaignId];
  const hasSeparateUncertainPayload =
    uncertainWrites.has(campaignId) &&
    !(
      uncertainWrites.get(campaignId)!.draft.turn === expectedDraft.turn &&
      uncertainWrites.get(campaignId)!.draft.savedAt === expectedDraft.savedAt
    );
  const evictedPredHash =
    !hasSeparateUncertainPayload &&
    persisted?.accountId === current.account.id &&
    persisted.uncertainHash &&
    persisted.uncertainTurn !== undefined &&
    persisted.uncertainSavedAt &&
    (persisted.uncertainTurn !== expectedDraft.turn ||
      persisted.uncertainSavedAt !== expectedDraft.savedAt)
      ? persisted.uncertainHash
      : null;
  const latestBase =
    getTabLoadedRevision(campaignId) ??
    (evictedPredHash ? (persisted?.uncertainBaseRevision ?? currentLatest.baseRevision) : currentLatest.baseRevision);
  return performUpload(
    expectedDraft,
    currentLatest.rewind,
    latestBase,
    current,
    gen,
    evictedPredHash,
    currentLatest.supersededMarker,
  );
}

export function uploadCloudSave(
  draft: AutosaveDraft,
  options: { rewind?: boolean; forceClaim?: boolean } = {},
): Promise<boolean> {
  if (!accountsEnabled()) return Promise.resolve(false);
  const current = snapshot.session;
  if (current && options.forceClaim && !getCampaignOwner(draft.campaign)) {
    setCampaignOwner(draft.campaign, current.account.id);
  }
  // Unowned local save requires explicit import before syncing.
  const owner = getCampaignOwner(draft.campaign);
  if (!owner) return Promise.resolve(false);

  const prior = pendingUploads.get(draft.campaign);
  const persistedPrior = readPendingSyncMap()[draft.campaign];
  // Preserve rewind intent across subsequent offline turns and reloads until the server acknowledges.
  const rewind =
    !!options.rewind ||
    !!prior?.rewind ||
    (persistedPrior?.accountId === owner && persistedPrior.rewind);
  // Bind baseRevision strictly to THIS tab's loaded/acknowledged revision (or this campaign's acknowledged record on reload).
  const persistedBase = persistedPrior?.accountId === owner ? (persistedPrior.baseRevision ?? null) : null;
  const baseRevision =
    getTabLoadedRevision(draft.campaign) ??
    prior?.baseRevision ??
    persistedBase ??
    // A rewind leaves this device's newest synced turn, whatever turn it goes back to.
    findLatestRecordRevisionForCampaign(draft.campaign, options.rewind ? Infinity : draft.turn);
  const uncertain = uncertainWrites.get(draft.campaign);
  const preservedPriorUncertain =
    persistedPrior?.accountId === owner &&
    persistedPrior.uncertainHash &&
    persistedPrior.uncertainTurn !== undefined &&
    persistedPrior.uncertainSavedAt
      ? {
          uncertainTurn: persistedPrior.uncertainTurn,
          uncertainSavedAt: persistedPrior.uncertainSavedAt,
          uncertainRewind: !!persistedPrior.uncertainRewind,
          ...(persistedPrior.uncertainBaseRevision !== undefined
            ? { uncertainBaseRevision: persistedPrior.uncertainBaseRevision }
            : {}),
          uncertainHash: persistedPrior.uncertainHash,
        }
      : null;
  const keepEvictedPrior =
    !!preservedPriorUncertain &&
    (!uncertain ||
      uncertain.predecessorHash === preservedPriorUncertain.uncertainHash ||
      preservedPriorUncertain.uncertainTurn !== uncertain.draft.turn ||
      preservedPriorUncertain.uncertainSavedAt !== uncertain.draft.savedAt);
  // Never upload another account's campaign on a shared device, nor anything while signed out. A rewind is still
  // noted for the owner, so it is sent as one after sign-in; other turns need no note (syncAfterSignIn sends them).
  const uploads = current !== null && owner === current.account.id;
  if (!uploads && !rewind) return Promise.resolve(false);
  const persisted = setPendingSyncEntry(draft.campaign, {
    accountId: owner,
    turn: draft.turn,
    savedAt: draft.savedAt,
    rewind,
    ...(baseRevision !== null ? { baseRevision } : {}),
    ...(keepEvictedPrior
      ? preservedPriorUncertain!
      : uncertain
        ? {
            uncertainTurn: uncertain.draft.turn,
            uncertainSavedAt: uncertain.draft.savedAt,
            uncertainRewind: uncertain.rewind,
            ...(uncertain.baseRevision !== null ? { uncertainBaseRevision: uncertain.baseRevision } : {}),
            ...(preservedPriorUncertain ? { uncertainHash: preservedPriorUncertain.uncertainHash } : {}),
          }
        : {}),
  });

  if (!uploads) return Promise.resolve(false);

  const supersededMarker =
    !persisted &&
    persistedPrior?.accountId === owner &&
    (persistedPrior.turn !== draft.turn || persistedPrior.savedAt !== draft.savedAt)
      ? {
          turn: persistedPrior.turn,
          savedAt: persistedPrior.savedAt,
          rewind: persistedPrior.rewind,
        }
      : undefined;

  // Record as pending immediately so a later turn replaces any queued older turn for the same campaign.
  pendingUploads.set(draft.campaign, {
    draft,
    rewind,
    baseRevision,
    accountId: current.account.id,
    persisted,
    supersededMarker,
  });
  updateSnapshot({ pendingCount: pendingCampaignCount() });

  const gen = sessionGeneration;
  return enqueueUploadTask(
    current,
    gen,
    () => flushCampaignUpload(draft.campaign, draft, current, gen),
    false,
  );
}

export function retryPendingUploads(): Promise<void> {
  const current = snapshot.session;
  if (!current || !accountsEnabled() || (pendingUploads.size === 0 && uncertainWrites.size === 0)) {
    return Promise.resolve();
  }
  const gen = sessionGeneration;
  // Serialize retries on the same uploadChain as normal writes and share flushCampaignUpload reconciliation.
  return enqueueUploadTask(
    current,
    gen,
    async () => {
      const entries = Array.from(pendingUploads.values()).filter((p) => p.accountId === current.account.id);
      for (const entry of entries) {
        if (!isCurrentSession(gen, current.account.id)) return;
        await flushCampaignUpload(entry.draft.campaign, entry.draft, current, gen);
      }
      // Also replay/reconcile any uncertain writes that have no matching pendingUploads entry so they do not stay permanently offline.
      const orphanUncertain = Array.from(uncertainWrites.entries()).filter(
        ([cid, u]) => u.accountId === current.account.id && !pendingUploads.has(cid),
      );
      for (const [cid, uncertain] of orphanUncertain) {
        if (!isCurrentSession(gen, current.account.id)) return;
        if (pendingUploads.has(cid) || uncertainWrites.get(cid) !== uncertain) continue;
        // Revalidate campaign ownership and matching persisted uncertainty before replaying an orphan write.
        const persisted = readPendingSyncMap()[cid];
        const uncertainValid = uncertain.persisted
          ? matchesPersistedUncertain(persisted, current.account.id, uncertain.draft.turn, uncertain.draft.savedAt)
          : !persisted || persisted.accountId === current.account.id;
        if (getCampaignOwner(cid) !== current.account.id || !uncertainValid) {
          if (uncertainWrites.get(cid) === uncertain) uncertainWrites.delete(cid);
          continue;
        }
        await performUpload(
          uncertain.draft,
          uncertain.rewind,
          uncertain.baseRevision,
          current,
          gen,
          uncertain.predecessorHash,
        );
      }
    },
    undefined,
  );
}

async function restorePendingSyncFromLocal(current: AccountSession, gen: number): Promise<void> {
  const persisted = readPendingSyncMap();
  const ownedEntries = Object.entries(persisted).filter(
    ([cid, entry]) => entry.accountId === current.account.id && getCampaignOwner(cid) === current.account.id,
  );
  if (ownedEntries.length === 0) return;
  try {
    const local = await listAutosaves();
    const newest = await listNewestTurns();
    if (!isCurrentSession(gen, current.account.id)) return;
    for (const [campaignId, entry] of ownedEntries) {
      if (getCampaignOwner(campaignId) !== current.account.id) continue;
      const liveBeforeUncertain = readPendingSyncMap()[campaignId];
      if (!liveBeforeUncertain || liveBeforeUncertain.accountId !== current.account.id) continue;

      // Restore any persisted uncertain predecessor turn from local IndexedDB if still retained and verified.
      if (
        entry.uncertainTurn !== undefined &&
        entry.uncertainSavedAt &&
        !uncertainWrites.has(campaignId) &&
        matchesPersistedUncertain(liveBeforeUncertain, current.account.id, entry.uncertainTurn, entry.uncertainSavedAt)
      ) {
        const uRecord = await readAutosaveRecord(`${campaignId}:${entry.uncertainTurn}`).catch(() => null);
        if (!isCurrentSession(gen, current.account.id)) return;
        const payloadMatchesIdentity =
          !!uRecord &&
          uRecord.campaign === campaignId &&
          uRecord.turn === entry.uncertainTurn &&
          uRecord.savedAt === entry.uncertainSavedAt;
        let hashMatches = true;
        if (payloadMatchesIdentity && entry.uncertainHash) {
          const actualHash = await sha256HexClient(uRecord.text);
          if (!isCurrentSession(gen, current.account.id)) return;
          if (actualHash !== null && actualHash !== entry.uncertainHash) {
            hashMatches = false;
          }
        }
        // Revalidate owner and matching persisted uncertainty after async IDB read (and optional hash).
        const liveAfterUncertain = readPendingSyncMap()[campaignId];
        if (
          payloadMatchesIdentity &&
          hashMatches &&
          !uncertainWrites.has(campaignId) &&
          getCampaignOwner(campaignId) === current.account.id &&
          matchesPersistedUncertain(liveAfterUncertain, current.account.id, entry.uncertainTurn, entry.uncertainSavedAt)
        ) {
          uncertainWrites.set(campaignId, {
            draft: {
              campaign: campaignId,
              turn: uRecord.turn,
              savedAt: uRecord.savedAt,
              label: uRecord.label || 'Saved game',
              faction: uRecord.faction,
              text: uRecord.text,
            },
            rewind: !!liveAfterUncertain.uncertainRewind,
            baseRevision: liveAfterUncertain.uncertainBaseRevision ?? null,
            accountId: current.account.id,
            persisted: true,
          });
        }
      }
      if (pendingUploads.has(campaignId)) continue;
      const liveBeforePending = readPendingSyncMap()[campaignId];
      if (
        getCampaignOwner(campaignId) !== current.account.id ||
        !liveBeforePending ||
        liveBeforePending.accountId !== current.account.id
      ) {
        continue;
      }
      const match = newest.find((r) => r.campaign === campaignId) ?? local.find((r) => r.campaign === campaignId);
      const draft = match ? await keptDraft(match) : null;
      if (!isCurrentSession(gen, current.account.id)) return;
      // Deleted from the account, or sent, or changed owner while the text was read.
      const liveAfterPending = readPendingSyncMap()[campaignId];
      if (
        getCampaignOwner(campaignId) !== current.account.id ||
        !liveAfterPending ||
        liveAfterPending.accountId !== current.account.id
      ) {
        continue;
      }
      if (
        draft &&
        !pendingUploads.has(campaignId) &&
        matchesPendingCandidate(liveAfterPending, current.account.id, draft)
      ) {
        const supersededMarker =
          draft.turn !== liveAfterPending.turn || draft.savedAt !== liveAfterPending.savedAt
            ? {
                turn: liveAfterPending.turn,
                savedAt: liveAfterPending.savedAt,
                rewind: liveAfterPending.rewind,
              }
            : undefined;
        pendingUploads.set(campaignId, {
          draft,
          rewind: liveAfterPending.rewind,
          baseRevision: liveAfterPending.baseRevision ?? null,
          accountId: current.account.id,
          persisted: true,
          supersededMarker,
        });
      }
    }
    if (pendingUploads.size > 0 || uncertainWrites.size > 0) {
      updateSnapshot({ pendingCount: pendingCampaignCount() });
    }
  } catch {
    // Ignore local IndexedDB errors; persistent markers remain intact.
  }
}

/**
 * Games kept here only because their newest turn was unsent: drop those the account no longer needs, and send the ones
 * nothing has tried to send yet (played while signed out). The game being played has its newest turn as text. A turn the
 * server has reached from another device is dropped too: nothing here can open it, so it would wait for ever.
 */
async function settleKeptGames(current: AccountSession, gen: number): Promise<void> {
  const kept = (await listNewestTurns()).filter((t) => !t.plain);
  for (const turn of kept) {
    if (!isCurrentSession(gen, current.account.id)) return;
    const removed = readRemovedElsewhere()[turn.campaign] === current.account.id;
    if (!removed && getCampaignOwner(turn.campaign) !== current.account.id) continue;
    const note = readPendingSyncMap()[turn.campaign];
    if (note?.rewind) continue;
    const onServer = snapshot.cloudSaves.find((s) => s.campaignId === turn.campaign);
    if (
      getRecordBaseRevision(turn.campaign, turn.turn, turn.savedAt) !== null ||
      serverHasCaughtUp(onServer, turn.turn, turn.savedAt)
    ) {
      if (
        !note ||
        (note.accountId === current.account.id &&
          ((note.turn === turn.turn && note.savedAt === turn.savedAt) ||
            serverHasCaughtUp(onServer, note.turn, note.savedAt)))
      ) {
        pendingUploads.delete(turn.campaign);
        uncertainWrites.delete(turn.campaign);
        clearPendingSyncEntry(turn.campaign);
      }
      clearRemovedElsewhere(turn.campaign);
      await dropKeptTurn(turn.id);
    } else if (!note && !removed) {
      const draft = await keptDraft(turn);
      if (draft && isCurrentSession(gen, current.account.id) && !readPendingSyncMap()[turn.campaign]) {
        await uploadCloudSave(draft);
      }
    }
  }
}

export async function refreshCloudSaves(): Promise<CloudSaveSummary[] | null> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return null;
  const gen = sessionGeneration;
  updateSnapshot({ loadingSaves: true });

  // Restore any persisted unacknowledged uploads (ordinary saves and rewinds) from local autosaves.
  await restorePendingSyncFromLocal(current, gen);
  if (!isCurrentSession(gen, current.account.id)) return null;

  // Retry any pending or uncertain uploads first so a list refresh never masks unsynced progress.
  if (pendingUploads.size > 0 || uncertainWrites.size > 0) {
    await retryPendingUploads();
    if (!isCurrentSession(gen, current.account.id)) return null;
  }

  const doubt = snapshot.deletion;
  const listStartSeq = cloudMutationSeq;
  const reqId = ++listRequestSeq;
  inFlightListStarts.set(reqId, listStartSeq);
  let answered = false;
  try {
    const resp = await fetch(`${base}/v1/saves`, {
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (!isCurrentSession(gen, current.account.id)) return null;
    if (resp.status === 401) {
      setSession(null);
      return null;
    }
    answered = true;
    updateSnapshot({ answered });
    if (!resp.ok) {
      await finishRefreshOnUploadChain(gen, current.account.id, () => {
        updateSnapshot({
          loadingSaves: false,
          lastList: 'refused',
          pendingCount: pendingCampaignCount(),
          syncState: queuedUploads > 0 ? 'syncing' : 'offline',
        });
      });
      return null;
    }
    const data = (await resp.json()) as { saves?: CloudSaveSummary[] };
    // Re-check session generation AFTER reading the body so an account switch between headers and body never leaks saves.
    if (!isCurrentSession(gen, current.account.id)) return null;
    if (!Array.isArray(data.saves)) {
      await finishRefreshOnUploadChain(gen, current.account.id, () => {
        updateSnapshot({
          loadingSaves: false,
          lastList: 'refused',
          pendingCount: pendingCampaignCount(),
          syncState: queuedUploads > 0 ? 'syncing' : 'offline',
        });
      });
      return null;
    }
    // Asked after that deletion got no answer, and answered: the account was still there then. A list asked for
    // earlier proves nothing.
    if (doubt?.kind === 'uncertain' && snapshot.deletion === doubt) setDeletion();
    const fetchedSaves = data.saves;
    // Reconcile newer PUT/DELETE mutations on uploadChain before publishing cloudSaves or pruning kept turns.
    await finishRefreshOnUploadChain(gen, current.account.id, () => {
      if (reqId >= appliedListRequestSeq) {
        appliedListRequestSeq = reqId;
        updateSnapshot({
          cloudSaves: reconcileFetchedCloudSaves(fetchedSaves, listStartSeq),
          lastList: 'loaded',
        });
      }
      inFlightListStarts.delete(reqId);
      pruneCloudMutations();
    });
    if (!isCurrentSession(gen, current.account.id)) return null;
    await settleKeptGames(current, gen);
    if (!isCurrentSession(gen, current.account.id)) return null;

    // Reconcile persisted pending markers whose local draft was pruned from IndexedDB:
    // clear if the server already has a later turn or this exact save (for non-rewinds), or if this device holds no
    // turn of that game, since then no refresh can ever send it. Otherwise keep offline so unresolved progress is visible.
    const keptHere = await gamesKeptHere();
    if (!isCurrentSession(gen, current.account.id)) return null;

    let finalSaves: CloudSaveSummary[] | null = null;
    await finishRefreshOnUploadChain(gen, current.account.id, () => {
      const saves = snapshot.cloudSaves;
      const persisted = readPendingSyncMap();
      let hasUnresolvedPersisted = false;
      for (const [cid, entry] of Object.entries(persisted)) {
        if (entry.accountId !== current.account.id || getCampaignOwner(cid) !== current.account.id) continue;
        const serverSave = saves.find((s) => s.campaignId === cid);
        const caughtUp = !entry.rewind && serverHasCaughtUp(serverSave, entry.turn, entry.savedAt);
        const nothingToSend = keptHere !== null && !keptHere.has(cid) && !uncertainWrites.has(cid);
        if (!pendingUploads.has(cid) && (caughtUp || nothingToSend)) {
          clearPendingSyncEntry(cid);
        } else {
          hasUnresolvedPersisted = true;
        }
      }

      updateSnapshot({
        loadingSaves: false,
        pendingCount: pendingCampaignCount(),
        syncState: computeSyncState(current.account.id, {
          hasUnresolvedPersisted,
          hasQueuedAfter: queuedUploads > 0,
        }),
      });
      finalSaves = saves;
    });
    return finalSaves;
  } catch {
    if (isCurrentSession(gen, current.account.id)) {
      await finishRefreshOnUploadChain(gen, current.account.id, () => {
        updateSnapshot({
          loadingSaves: false,
          lastList: answered ? 'refused' : 'unreached',
          pendingCount: pendingCampaignCount(),
          syncState: queuedUploads > 0 ? 'syncing' : 'offline',
          answered,
        });
      });
    }
    return null;
  } finally {
    if (gen === sessionGeneration && inFlightListStarts.has(reqId)) {
      inFlightListStarts.delete(reqId);
      pruneCloudMutations();
    }
  }
}

/** How long a synced game's download may bring nothing before it is given up. A slow one that keeps coming goes on. */
const DOWNLOAD_STALL_MS = 30_000;

export async function downloadCloudSave(campaignId: string): Promise<string | null> {
  const current = snapshot.session;
  const base = accountsUrl();
  if (!current || !base) return null;
  const gen = sessionGeneration;
  const stalled = new AbortController();
  let timer: ReturnType<typeof setTimeout> | undefined;
  const arrived = () => { clearTimeout(timer); timer = setTimeout(() => stalled.abort(), DOWNLOAD_STALL_MS); };
  try {
    arrived();
    const resp = await fetch(`${base}/v1/saves/${encodeURIComponent(campaignId)}`, {
      headers: { Authorization: `Bearer ${current.token}` },
      signal: stalled.signal,
    });
    if (!isCurrentSession(gen, current.account.id)) return null;
    if (resp.status === 401) {
      setSession(null);
      return null;
    }
    if (!resp.ok) return null;
    // Read piece by piece, so each piece restarts the wait.
    let text = '';
    const decoder = new TextDecoder();
    const reader = resp.body?.getReader();
    for (let piece = await reader?.read(); piece && !piece.done; piece = await reader!.read()) {
      arrived();
      text += decoder.decode(piece.value, { stream: true });
    }
    text += decoder.decode();
    if (!isCurrentSession(gen, current.account.id)) return null;
    return text;
  } catch {
    if (isCurrentSession(gen, current.account.id)) {
      updateSnapshot({ syncState: 'offline', answered: false });
    }
    return null;
  } finally {
    clearTimeout(timer);
  }
}

export function deleteCloudSave(campaignId: string): Promise<boolean> {
  const current = snapshot.session;
  if (!current || !accountsEnabled()) return Promise.resolve(false);
  const gen = sessionGeneration;
  // After any upload already on its way: one that landed or failed after the delete would bring the save back.
  const run = uploadChain.then(() => performDelete(campaignId, current, gen));
  uploadChain = run.then(() => undefined, () => undefined);
  return run;
}

async function performDelete(campaignId: string, current: AccountSession, gen: number): Promise<boolean> {
  if (!isCurrentSession(gen, current.account.id)) return false;
  try {
    const resp = await fetch(`${accountsUrl()}/v1/saves/${encodeURIComponent(campaignId)}`, {
      method: 'DELETE',
      headers: { Authorization: `Bearer ${current.token}` },
    });
    if (!isCurrentSession(gen, current.account.id)) return false;
    if (resp.status === 401) {
      setSession(null);
      return false;
    }
    if (resp.status === 409) {
      // A newer save was uploaded concurrently while deleting; keep ownership and refresh the cloud list.
      updateSnapshot({ answered: true });
      void refreshCloudSaves();
      return false;
    }
    if (!resp.ok) {
      updateSnapshot({ answered: true });
      return false;
    }
    forgetCloudCopy(campaignId);
    recordCloudDelete(campaignId);
    updateSnapshot({
      answered: true,
      syncState: computeSyncState(current.account.id, { hasQueuedAfter: queuedUploads > 0 }),
    });
    return true;
  } catch {
    if (isCurrentSession(gen, current.account.id)) {
      updateSnapshot({ answered: false });
    }
    return false;
  }
}

/**
 * A game on this device for the player to sync, if any: the newest one when no account owns it, else an older one of
 * this account that was removed on another device before its last turns were sent.
 */
export async function findImportableLocalSave(): Promise<AutosaveRecord | null> {
  try {
    const newest = (await listAutosaves())[0];
    const removed = readRemovedElsewhere();
    const account = snapshot.session?.account.id;
    if (newest && getCampaignOwner(newest.campaign) === null && (removed[newest.campaign] ?? account) === account) return newest;
    const kept = (await listNewestTurns()).find((t) => account !== undefined && removed[t.campaign] === account);
    const draft = kept ? await keptDraft(kept) : null;
    return kept && draft ? { ...draft, id: kept.id } : null;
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
    if (!isCurrentSession(gen, current.account.id)) return;
    const newestLocal = local[0];
    if (!newestLocal) return;
    if (getCampaignOwner(newestLocal.campaign) !== current.account.id) return;
    const draft: AutosaveDraft = {
      campaign: newestLocal.campaign,
      turn: newestLocal.turn,
      savedAt: newestLocal.savedAt,
      label: newestLocal.label,
      faction: newestLocal.faction,
      text: newestLocal.text,
    };
    const persisted = readPendingSyncMap()[newestLocal.campaign];
    if (
      persisted &&
      persisted.accountId === current.account.id &&
      !matchesPendingCandidate(persisted, current.account.id, draft)
    ) {
      return;
    }
    const match = cloud.find((c) => c.campaignId === newestLocal.campaign);
    const localMs = Date.parse(newestLocal.savedAt) || 0;
    const cloudMs = match ? Date.parse(match.savedAt) || 0 : 0;
    if (!match || localMs > cloudMs || newestLocal.turn > match.turn) {
      await uploadCloudSave(draft);
    }
  } catch {
    // Ignore local IndexedDB issues in private mode.
  }
}
