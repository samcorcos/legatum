// Safe browser storage helpers: guard reads, writes, and removals against QuotaExceededError,
// SecurityError, and disabled/private-mode storage so callers degrade cleanly instead of throwing.

export type StorageKind = 'local' | 'session';

export interface StorageWriteResult {
  ok: boolean;
  quotaExceeded: boolean;
}

let quotaExceededHits = 0;

/** True when `error` is a browser storage quota error (standard DOMException or legacy code). */
export function isQuotaExceededError(error: unknown): boolean {
  if (!error || typeof error !== 'object') return false;
  const e = error as { name?: unknown; code?: unknown };
  return (
    e.name === 'QuotaExceededError' ||
    e.name === 'NS_ERROR_DOM_QUOTA_REACHED' ||
    e.code === 22 ||
    e.code === 1014
  );
}

/** Number of storage writes that hit a browser quota limit in this session (for diagnostics/tests). */
export function storageQuotaExceededCount(): number {
  return quotaExceededHits;
}

/** Test seam: reset the session quota-exceeded counter. */
export function resetStorageStatsForTests(): void {
  quotaExceededHits = 0;
}

function getStorage(kind: StorageKind): Storage | null {
  try {
    const store = kind === 'local' ? globalThis.localStorage : globalThis.sessionStorage;
    return store ?? null;
  } catch {
    return null;
  }
}

/** Read a string value from `localStorage` or `sessionStorage`, returning `null` if missing or blocked. */
export function safeGetItem(kind: StorageKind, key: string): string | null {
  const store = getStorage(kind);
  if (!store) return null;
  try {
    return store.getItem(key);
  } catch {
    return null;
  }
}

/** Write a string value to `localStorage` or `sessionStorage`, catching QuotaExceededError and SecurityError. */
export function safeSetItem(kind: StorageKind, key: string, value: string): StorageWriteResult {
  const store = getStorage(kind);
  if (!store) return { ok: false, quotaExceeded: false };
  try {
    store.setItem(key, value);
    return { ok: true, quotaExceeded: false };
  } catch (error) {
    const quotaExceeded = isQuotaExceededError(error);
    if (quotaExceeded) quotaExceededHits++;
    return { ok: false, quotaExceeded };
  }
}

/** Remove a key from `localStorage` or `sessionStorage`, returning `false` when blocked or unavailable. */
export function safeRemoveItem(kind: StorageKind, key: string): boolean {
  const store = getStorage(kind);
  if (!store) return false;
  try {
    store.removeItem(key);
    return true;
  } catch {
    return false;
  }
}

export const localGet = (key: string): string | null => safeGetItem('local', key);
export const localSet = (key: string, value: string): StorageWriteResult => safeSetItem('local', key, value);
export const localRemove = (key: string): boolean => safeRemoveItem('local', key);

export const sessionGet = (key: string): string | null => safeGetItem('session', key);
export const sessionSet = (key: string, value: string): StorageWriteResult => safeSetItem('session', key, value);
export const sessionRemove = (key: string): boolean => safeRemoveItem('session', key);
