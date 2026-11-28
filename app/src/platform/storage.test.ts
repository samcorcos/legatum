import { afterEach, describe, expect, it, vi } from 'vitest';
import {
  isQuotaExceededError,
  localGet,
  localRemove,
  localSet,
  resetStorageStatsForTests,
  safeGetItem,
  safeRemoveItem,
  safeSetItem,
  sessionGet,
  sessionRemove,
  sessionSet,
  storageQuotaExceededCount,
} from './storage';

function makeMemoryStorage(): Storage {
  const map = new Map<string, string>();
  return {
    get length() { return map.size; },
    clear: () => map.clear(),
    getItem: (key: string) => map.get(key) ?? null,
    key: (index: number) => [...map.keys()][index] ?? null,
    removeItem: (key: string) => { map.delete(key); },
    setItem: (key: string, value: string) => { map.set(key, value); },
  };
}

describe('platform/storage', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
    resetStorageStatsForTests();
  });

  it('reads, writes, and removes values in local and session storage', () => {
    vi.stubGlobal('localStorage', makeMemoryStorage());
    vi.stubGlobal('sessionStorage', makeMemoryStorage());

    expect(localGet('k')).toBeNull();
    expect(localSet('k', 'v')).toEqual({ ok: true, quotaExceeded: false });
    expect(localGet('k')).toBe('v');
    expect(localRemove('k')).toBe(true);
    expect(localGet('k')).toBeNull();

    expect(sessionSet('sk', 'sv')).toEqual({ ok: true, quotaExceeded: false });
    expect(sessionGet('sk')).toBe('sv');
    expect(sessionRemove('sk')).toBe(true);
    expect(sessionGet('sk')).toBeNull();
  });

  it('degrades cleanly on QuotaExceededError without throwing', () => {
    const quotaErr = new DOMException('Storage quota exceeded', 'QuotaExceededError');
    vi.stubGlobal('localStorage', {
      getItem: () => null,
      setItem: () => { throw quotaErr; },
      removeItem: () => {},
    });

    expect(isQuotaExceededError(quotaErr)).toBe(true);
    expect(isQuotaExceededError({ name: 'NS_ERROR_DOM_QUOTA_REACHED' })).toBe(true);
    expect(isQuotaExceededError({ code: 22 })).toBe(true);
    expect(isQuotaExceededError(new Error('other'))).toBe(false);

    const res = localSet('big', 'x'.repeat(1024));
    expect(res).toEqual({ ok: false, quotaExceeded: true });
    expect(storageQuotaExceededCount()).toBe(1);
  });

  it('degrades cleanly on SecurityError or blocked storage getters', () => {
    const securityErr = new DOMException('Access denied', 'SecurityError');
    vi.stubGlobal('localStorage', {
      getItem: () => { throw securityErr; },
      setItem: () => { throw securityErr; },
      removeItem: () => { throw securityErr; },
    });

    expect(safeGetItem('local', 'k')).toBeNull();
    expect(safeSetItem('local', 'k', 'v')).toEqual({ ok: false, quotaExceeded: false });
    expect(safeRemoveItem('local', 'k')).toBe(false);
    expect(storageQuotaExceededCount()).toBe(0);
  });

  it('degrades cleanly when storage is undefined or getter throws', () => {
    vi.stubGlobal('localStorage', undefined);
    expect(localGet('k')).toBeNull();
    expect(localSet('k', 'v')).toEqual({ ok: false, quotaExceeded: false });
    expect(localRemove('k')).toBe(false);

    Object.defineProperty(globalThis, 'sessionStorage', {
      configurable: true,
      get() { throw new DOMException('Blocked', 'SecurityError'); },
    });
    expect(sessionGet('k')).toBeNull();
    expect(sessionSet('k', 'v')).toEqual({ ok: false, quotaExceeded: false });
    expect(sessionRemove('k')).toBe(false);
  });
});
