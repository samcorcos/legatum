import { accountStatusBad, accountStatusLabel, savesListLine, shownSync } from './accountFlow';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import {
  accountsEnabled,
  adoptCloudRevision,
  deleteAccount,
  deleteCloudSave,
  downloadCloudSave,
  findImportableLocalSave,
  getAccountSession,
  getAccountSnapshot,
  getCampaignOwner,
  importLocalSaveToAccount,
  refreshCloudSaves,
  requestSignInCode,
  resetAccountStateForTest,
  retryPendingUploads,
  setAccountsUrlForTest,
  setCampaignOwner,
  signOut,
  subscribeAccount,
  syncAfterSignIn,
  unsentTurn,
  uploadCloudSave,
  verifySignInCode,
} from './accounts';
import { LEGACY_AUTOSAVE_KEY, listAutosaves, listCampaignTurns, resetAutosaveStoreForTests, writeAutosave } from './autosaveStore';
import { IDBFactory } from 'fake-indexeddb';

const makeStorage = () => {
  const map = new Map<string, string>();
  return {
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => { map.set(k, v); },
    removeItem: (k: string) => { map.delete(k); },
    clear: () => { map.clear(); },
    key: (i: number) => Array.from(map.keys())[i] ?? null,
    get length() { return map.size; },
  } as Storage;
};

describe('platform/accounts', () => {
  const originalFetch = globalThis.fetch;
  const originalLocalStorage = globalThis.localStorage;

  beforeEach(() => {
    Object.defineProperty(globalThis, 'localStorage', { value: makeStorage(), configurable: true, writable: true });
    setAccountsUrlForTest('https://accounts.playlegatum.com');
    resetAccountStateForTest();
  });

  afterEach(() => {
    globalThis.fetch = originalFetch;
    Object.defineProperty(globalThis, 'localStorage', { value: originalLocalStorage, configurable: true, writable: true });
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
    vi.restoreAllMocks();
  });

  it('disables accounts cleanly when URL is empty', async () => {
    setAccountsUrlForTest('');
    expect(accountsEnabled()).toBe(false);
    const res = await requestSignInCode('sam@example.com');
    expect(res.ok).toBe(false);
  });

  it('requests a code, verifies it, persists the session, and signs out', async () => {
    const calls: Array<{ url: string; method: string }> = [];
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      calls.push({ url, method });
      if (url.endsWith('/v1/auth/request-code')) {
        return new Response(JSON.stringify({ ok: true, dev_code: '482910' }), { status: 200 });
      }
      if (url.endsWith('/v1/auth/verify-code')) {
        return new Response(JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-1', email: 'sam@example.com' } }), { status: 200 });
      }
      if (url.endsWith('/v1/saves')) {
        return new Response(JSON.stringify({ saves: [] }), { status: 200 });
      }
      if (url.endsWith('/v1/auth/sign-out')) {
        return new Response(JSON.stringify({ ok: true }), { status: 200 });
      }
      return new Response('not found', { status: 404 });
    }) as unknown as typeof fetch;

    const req = await requestSignInCode('sam@example.com');
    expect(req).toEqual({ ok: true, devCode: '482910' });

    const ver = await verifySignInCode('sam@example.com', '482 910');
    expect(ver.ok).toBe(true);
    expect(getAccountSession()?.account.email).toBe('sam@example.com');

    await signOut();
    expect(getAccountSession()).toBeNull();
    expect(calls.some((c) => c.url.endsWith('/v1/auth/sign-out') && c.method === 'POST')).toBe(true);
  });

  it('uploads, lists, downloads, deletes cloud saves, and degrades offline without throwing', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'b'.repeat(64), account: { id: 'acc-2', email: 'player@example.com' } }),
    );
    resetAccountStateForTest();

    globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      if (url.endsWith('/v1/saves/camp-9') && method === 'PUT') {
        return new Response(
          JSON.stringify({
            save: {
              campaignId: 'camp-9',
              revision: 1,
              turn: 12,
              savedAt: '2026-12-13T12:00:00.000Z',
              label: 'Sam',
              faction: 'Rome',
              rulesVersion: 148,
              sizeBytes: 512,
              updatedAt: 1797163200000,
            },
          }),
          { status: 200 },
        );
      }
      if (url.endsWith('/v1/saves/camp-9') && method === 'GET') {
        return new Response('{"version":1,"turn":12,"game":"{}"}', { status: 200 });
      }
      if (url.endsWith('/v1/saves/camp-9') && method === 'DELETE') {
        return new Response(JSON.stringify({ ok: true }), { status: 200 });
      }
      if (url.endsWith('/v1/account') && method === 'DELETE') {
        return new Response(JSON.stringify({ ok: true }), { status: 200 });
      }
      return new Response('err', { status: 500 });
    }) as unknown as typeof fetch;

    setCampaignOwner('camp-9', 'acc-2');
    const uploaded = await uploadCloudSave({
      campaign: 'camp-9',
      turn: 12,
      savedAt: '2026-12-13T12:00:00.000Z',
      label: '王',
      faction: 'Rome',
      text: '{"version":1,"turn":12,"names":["王"],"game":"{}"}',
    });
    expect(uploaded).toBe(true);
    expect(getAccountSnapshot().cloudSaves).toHaveLength(1);
    expect(getAccountSnapshot().syncState).toBe('synced');

    expect(await downloadCloudSave('camp-9')).toBe('{"version":1,"turn":12,"game":"{}"}');
    expect(await deleteCloudSave('camp-9')).toBe(true);
    expect(getAccountSnapshot().cloudSaves).toHaveLength(0);

    // The server lists by upload time; every list here is last played first.
    const listed = (campaignId: string, savedAt: string) => ({ campaignId, turn: 3, savedAt, label: 'Sam', rulesVersion: 148, sizeBytes: 9, updatedAt: 1 });
    globalThis.fetch = vi.fn(async () => Response.json({ saves: [
      listed('played-first', '2026-12-13T09:00:00.000Z'), listed('played-last', '2026-12-13T12:00:00.000Z'),
    ] })) as unknown as typeof fetch;
    expect((await refreshCloudSaves())?.map((s) => s.campaignId)).toEqual(['played-last', 'played-first']);

    // Network outage sets syncState to offline without throwing or clearing the session.
    globalThis.fetch = vi.fn(async () => { throw new TypeError('offline'); }) as unknown as typeof fetch;
    expect(await refreshCloudSaves()).toBeNull();
    expect(getAccountSnapshot().syncState).toBe('offline');
    expect(getAccountSession()?.account.email).toBe('player@example.com');

    // Account deletion clears the session.
    globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ ok: true }), { status: 200 })) as unknown as typeof fetch;
    expect(await deleteAccount()).toEqual({ ok: true });
    expect(getAccountSession()).toBeNull();
  });

  it('gives up a synced game that stops arriving, but not one that is only slow', async () => {
    globalThis.localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'c'.repeat(64), account: { id: 'acc-1', email: 'player@example.com' } }));
    resetAccountStateForTest();
    vi.useFakeTimers();
    try {
      let send!: ReadableStreamDefaultController<Uint8Array>;
      let answers = false;
      globalThis.fetch = vi.fn((_url: RequestInfo | URL, init?: RequestInit) => new Promise<Response>((resolve, reject) => {
        init!.signal!.addEventListener('abort', () => { reject(init!.signal!.reason); if (answers) send.error(init!.signal!.reason); });
        if (answers) resolve(new Response(new ReadableStream<Uint8Array>({ start: (c) => { send = c; } })));
      })) as unknown as typeof fetch;
      let got: string | null | undefined;
      const start = () => { got = undefined; void downloadCloudSave('camp-9').then((text) => { got = text; }); };

      // No answer at all.
      start();
      await vi.advanceTimersByTimeAsync(29_000);
      expect(got).toBeUndefined();
      await vi.advanceTimersByTimeAsync(1_000);
      expect(got).toBeNull();

      // Slow, but always coming: a character split between two pieces is still whole.
      answers = true;
      start();
      const bytes = new TextEncoder().encode('{"label":"Zoë"}');
      for (const piece of [bytes.slice(0, 13), bytes.slice(13)]) {
        await vi.advanceTimersByTimeAsync(20_000);
        send.enqueue(piece);
      }
      await vi.advanceTimersByTimeAsync(20_000);
      expect(got).toBeUndefined();
      send.close();
      await vi.advanceTimersByTimeAsync(0);
      expect(got).toBe('{"label":"Zoë"}');

      // Stops halfway.
      start();
      await vi.advanceTimersByTimeAsync(0);
      send.enqueue(bytes.slice(0, 5));
      await vi.advanceTimersByTimeAsync(30_000);
      expect(got).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it('keeps failed uploads pending, retries on refresh, and enforces account ownership + session isolation', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-A', 'acc-A');
    setCampaignOwner('camp-other', 'acc-B');

    // Another account's or unowned campaign is never auto-uploaded without forceClaim.
    globalThis.fetch = vi.fn(async () => new Response(JSON.stringify({ ok: true }), { status: 200 })) as unknown as typeof fetch;
    expect(await uploadCloudSave({
      campaign: 'camp-other',
      turn: 5,
      savedAt: '2026-12-13T12:00:00.000Z',
      label: 'B',
      text: '{"version":1,"turn":5,"game":"{}"}',
    })).toBe(false);
    expect(await uploadCloudSave({
      campaign: 'camp-unowned',
      turn: 5,
      savedAt: '2026-12-13T12:00:00.000Z',
      label: 'Local',
      text: '{"version":1,"turn":5,"game":"{}"}',
    })).toBe(false);
    expect(getCampaignOwner('camp-unowned')).toBeNull();

    // Failed upload stays pending; list refresh retries it before marking synced.
    let failPut = true;
    let putCalls = 0;
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      if (url.endsWith('/v1/saves/camp-A') && method === 'PUT') {
        putCalls++;
        if (failPut) return new Response('err', { status: 503 });
        return new Response(
          JSON.stringify({
            save: {
              campaignId: 'camp-A',
              revision: 1,
              turn: 6,
              savedAt: '2026-12-13T12:05:00.000Z',
              label: 'A',
              rulesVersion: 148,
              sizeBytes: 200,
              updatedAt: 1797163500000,
            },
          }),
          { status: 200 },
        );
      }
      if (url.endsWith('/v1/saves') && method === 'GET') {
        return new Response(JSON.stringify({ saves: [] }), { status: 200 });
      }
      return new Response('ok', { status: 200 });
    }) as unknown as typeof fetch;

    expect(await uploadCloudSave({
      campaign: 'camp-A',
      turn: 6,
      savedAt: '2026-12-13T12:05:00.000Z',
      label: 'A',
      text: '{"version":1,"turn":6,"game":"{}"}',
    })).toBe(false);
    expect(getAccountSnapshot().pendingCount).toBe(1);
    expect(getAccountSnapshot().syncState).toBe('offline');

    // Refresh while PUT still fails must NOT report synced.
    await refreshCloudSaves();
    expect(putCalls).toBe(2);
    expect(getAccountSnapshot().pendingCount).toBe(1);
    expect(getAccountSnapshot().syncState).toBe('offline');

    // Once PUT succeeds, refresh clears pending and reports synced.
    failPut = false;
    await refreshCloudSaves();
    expect(putCalls).toBe(3);
    expect(getAccountSnapshot().pendingCount).toBe(0);
    expect(getAccountSnapshot().syncState).toBe('synced');

    // Stale in-flight list response from account A is ignored after sign-out / account B sign-in.
    let resolveStale!: (r: Response) => void;
    globalThis.fetch = vi.fn((input: RequestInfo | URL) => {
      if (String(input).endsWith('/v1/saves')) {
        return new Promise<Response>((resolve) => { resolveStale = resolve; });
      }
      return Promise.resolve(new Response(JSON.stringify({ ok: true }), { status: 200 }));
    }) as unknown as typeof fetch;
    const inflightA = refreshCloudSaves();
    await vi.waitFor(() => expect(typeof resolveStale).toBe('function'));
    await signOut();
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'e'.repeat(64), account: { id: 'acc-B', email: 'b@example.com' } }),
    );
    resetAccountStateForTest();
    resolveStale(
      new Response(
        JSON.stringify({
          saves: [{ campaignId: 'camp-A', turn: 6, savedAt: '2026-12-13T12:05:00.000Z', label: 'A', rulesVersion: 148, sizeBytes: 200, updatedAt: 1 }],
        }),
        { status: 200 },
      ),
    );
    await inflightA;
    expect(getAccountSession()?.account.id).toBe('acc-B');
    expect(getAccountSnapshot().cloudSaves).toHaveLength(0);
  });

  it('tells an upload the server refused from one that never reached it', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-A', 'acc-A');
    const upload = (turn: number) => uploadCloudSave({
      campaign: 'camp-A', turn, savedAt: `2026-12-13T12:0${turn}:00.000Z`, label: 'A', text: JSON.stringify({ turn }),
    });

    globalThis.fetch = vi.fn(async () => new Response('busy', { status: 503 })) as unknown as typeof fetch;
    expect(await upload(5)).toBe(false);
    expect(shownSync(getAccountSnapshot())).toBe('unsent');

    globalThis.fetch = vi.fn(async () => { throw new Error('Network offline'); }) as unknown as typeof fetch;
    expect(await upload(6)).toBe(false);
    expect(shownSync(getAccountSnapshot())).toBe('offline');

    // The list loads, but the game is still refused: this device is not offline.
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => (
      init?.method === 'PUT' ? new Response('busy', { status: 503 }) : Response.json({ saves: [] })
    )) as unknown as typeof fetch;
    await refreshCloudSaves();
    expect(shownSync(getAccountSnapshot())).toBe('unsent');
    expect(accountStatusLabel(getAccountSnapshot(), false)).toBe('Could not sync');
    expect(accountStatusBad(getAccountSnapshot())).toBe(true);
    // The Account page gives the next step, over an empty list or a full one, and keeps it up while Refresh retries.
    const refused = getAccountSnapshot();
    expect(savesListLine(refused, false, 'Click')).toBe('Some turns are not synced yet. Click Refresh to try again.');
    expect(savesListLine({ ...refused, cloudSaves: [{ campaignId: 'camp-B' }] as typeof refused.cloudSaves }, true, 'Tap')).toBe('Some turns are not synced yet. Tap Refresh to try again.');
    expect(savesListLine({ ...refused, loadingSaves: true, syncState: 'syncing' }, false, 'Click')).toBe('Some turns are not synced yet. Click Refresh to try again.');
    // Offline is not "could not sync": no such line, and none flashes up while a retry runs.
    expect(savesListLine({ ...refused, answered: false }, false, 'Click')).toBe('No synced games yet. Your games sync after each turn.');
    expect(savesListLine({ ...refused, answered: false, loadingSaves: true, syncState: 'syncing' }, true, 'Click')).toBeNull();

    // The list can't be reached, then a later upload is refused: the page says what the menus say, with a next step.
    const stale = { ...refused, lastList: 'unreached' as const, cloudSaves: [{ campaignId: 'camp-B' }] as typeof refused.cloudSaves };
    expect(shownSync(stale)).toBe('unsent');
    expect(accountStatusLabel(stale, false)).toBe('Could not sync');
    expect(savesListLine(stale, false, 'Click')).toBe('This list may be out of date. Click Refresh to try again.');
    // With every game sent, an unreachable list is still "Could not refresh".
    expect(accountStatusLabel({ ...stale, syncState: 'synced' }, false)).toBe('Could not refresh');
  });

  it('keeps and uploads turn 6 after an overlapping turn 5 succeeds or fails', async () => {
    for (const olderStatus of [200, 503]) {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-A', 'acc-A');

      let unblock!: () => void;
      const delayed = new Promise<void>((r) => { unblock = r; });
      let calls = 0;
      globalThis.fetch = vi.fn(async () => {
        if (++calls === 1) {
          await delayed;
          return new Response(
            JSON.stringify(olderStatus === 200 ? { ok: true, save: { campaignId: 'camp-A', revision: 1, turn: 5, savedAt: '2026-12-13T12:00:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 } } : { ok: false }),
            { status: olderStatus },
          );
        }
        return new Response(
          JSON.stringify({ ok: true, save: { campaignId: 'camp-A', revision: calls, turn: 6, savedAt: '2026-12-13T12:00:06Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: calls } }),
          { status: 200 },
        );
      }) as unknown as typeof fetch;

      const save = (turn: number) =>
        uploadCloudSave({
          campaign: 'camp-A',
          turn,
          savedAt: new Date(1797163200000 + turn * 1000).toISOString(),
          label: 'A',
          faction: 'Rome',
          text: JSON.stringify({ turn }),
        });

      const early = save(5);
      await vi.waitFor(() => expect(calls).toBe(1));
      const late = save(6);
      unblock();
      const [r5, r6] = await Promise.all([early, late]);
      expect(r5).toBe(olderStatus === 200);
      expect(r6).toBe(true);
      // When turn 5 returned 503 (uncertain), turn 6 reconciles turn 5 first (3 calls) before uploading turn 6.
      expect(calls).toBe(olderStatus === 200 ? 2 : 3);
      expect(getAccountSnapshot().pendingCount).toBe(0);
      expect(getAccountSnapshot().syncState).toBe('synced');
    }
  });

  it('preserves rewind intent across offline turns and reloads, and only treats stale 409 as superseded', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-rw', 'acc-A');

    // Rewind 20 -> 5 fails while offline.
    globalThis.fetch = vi.fn(async () => new Response('offline', { status: 503 })) as unknown as typeof fetch;
    expect(await uploadCloudSave({
      campaign: 'camp-rw',
      turn: 5,
      savedAt: '2026-12-13T12:05:00.000Z',
      label: 'A',
      text: '{"turn":5}',
    }, { rewind: true })).toBe(false);

    // Simulate a page reload before playing turn 6.
    resetAccountStateForTest();

    // Non-stale 409 stays pending and offline.
    let seenRewindHeader: string | null = null;
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      seenRewindHeader = h['X-Save-Rewind'] ?? null;
      return new Response(JSON.stringify({ error: 'conflict' }), { status: 409 });
    }) as unknown as typeof fetch;

    expect(await uploadCloudSave({
      campaign: 'camp-rw',
      turn: 6,
      savedAt: '2026-12-13T12:06:00.000Z',
      label: 'A',
      text: '{"turn":6}',
    })).toBe(false);
    expect(seenRewindHeader).toBe('1');
    expect(getAccountSnapshot().pendingCount).toBe(1);
    expect(getAccountSnapshot().syncState).toBe('offline');

    // Once server accepts (200), rewind intent clears on subsequent normal turns.
    let rwRev = 0;
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      seenRewindHeader = h['X-Save-Rewind'] ?? null;
      rwRev++;
      return new Response(
        JSON.stringify({ ok: true, save: { campaignId: 'camp-rw', revision: rwRev, turn: 6, savedAt: '2026-12-13T12:06:30Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: rwRev } }),
        { status: 200 },
      );
    }) as unknown as typeof fetch;
    expect(await uploadCloudSave({
      campaign: 'camp-rw',
      turn: 6,
      savedAt: '2026-12-13T12:06:30.000Z',
      label: 'A',
      text: '{"turn":6}',
    })).toBe(true);
    expect(seenRewindHeader).toBe('1');

    expect(await uploadCloudSave({
      campaign: 'camp-rw',
      turn: 7,
      savedAt: '2026-12-13T12:07:00.000Z',
      label: 'A',
      text: '{"turn":7}',
    })).toBe(true);
    expect(seenRewindHeader).toBeNull();
  });

  it('ignores response body from account A when account B signs in between headers and body', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();

    let resolveBody!: (v: unknown) => void;
    const fakeResp = {
      ok: true,
      status: 200,
      json: () => new Promise((r) => { resolveBody = r; }),
    } as unknown as Response;
    globalThis.fetch = vi.fn(async () => fakeResp) as unknown as typeof fetch;

    const reqA = refreshCloudSaves();
    await vi.waitFor(() => expect(typeof resolveBody).toBe('function'));

    // Switch to account B while A's JSON body is still pending.
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'b'.repeat(64), account: { id: 'acc-B', email: 'b@example.com' } }),
    );
    resetAccountStateForTest();

    resolveBody({
      saves: [{ campaignId: 'camp-A-secret', turn: 9, savedAt: '2026-12-13T12:00:00.000Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 }],
    });
    await reqA;

    expect(getAccountSession()?.account.id).toBe('acc-B');
    expect(getAccountSnapshot().cloudSaves).toHaveLength(0);
  });

  it('restores pending offline rewind on reload refresh and does not recreate a deleted cloud campaign on re-login', async () => {
    const origIdb = globalThis.indexedDB;
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    try {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-rel', 'acc-A');

      // Local autosave holds rewound turn 5; initial offline rewind upload fails.
      await writeAutosave({
        campaign: 'camp-rel',
        turn: 5,
        savedAt: '2026-12-13T12:05:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"version":1,"turn":5,"game":"{}"}',
      });
      globalThis.fetch = vi.fn(async () => new Response('offline', { status: 503 })) as unknown as typeof fetch;
      expect(await uploadCloudSave({
        campaign: 'camp-rel',
        turn: 5,
        savedAt: '2026-12-13T12:05:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"version":1,"turn":5,"game":"{}"}',
      }, { rewind: true })).toBe(false);

      // Simulate reload and immediately call refreshCloudSaves (as TitleScreen does).
      resetAccountStateForTest();
      let putRewindHeader: string | null = null;
      let putCount = 0;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        const method = init?.method ?? 'GET';
        if (url.endsWith('/v1/saves/camp-rel') && method === 'PUT') {
          putCount++;
          const h = (init?.headers ?? {}) as Record<string, string>;
          putRewindHeader = h['X-Save-Rewind'] ?? null;
          return new Response(
            JSON.stringify({ ok: true, save: { campaignId: 'camp-rel', revision: 2, turn: 5, savedAt: '2026-12-13T12:05:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 2 } }),
            { status: 200 },
          );
        }
        if (url.endsWith('/v1/saves') && method === 'GET') {
          return new Response(JSON.stringify({ saves: [] }), { status: 200 });
        }
        return new Response(JSON.stringify({ ok: true }), { status: 200 });
      }) as unknown as typeof fetch;

      await refreshCloudSaves();
      expect(putCount).toBe(1);
      expect(putRewindHeader).toBe('1');
      expect(getAccountSnapshot().syncState).toBe('synced');

      // Delete the cloud campaign, sign out, and sign back in: syncAfterSignIn must NOT recreate it.
      expect(await deleteCloudSave('camp-rel')).toBe(true);
      expect(getCampaignOwner('camp-rel')).toBeNull();
      await signOut();
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();

      putCount = 0;
      await syncAfterSignIn();
      expect(putCount).toBe(0);
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  for (const outcome of ['refused', 'failed', 'dropped', 'accepted'] as const) {
    it(`a deleted cloud save stays deleted when an upload on its way is ${outcome}`, async () => {
      let onServer = true;
      let settle!: () => void;
      const held = new Promise<void>((done) => { settle = done; });
      let puts = 0;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        if (String(input).endsWith('/v1/auth/verify-code')) return Response.json({ token: 'a'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } });
        if (init?.method === 'DELETE') { onServer = false; return Response.json({ ok: true }); }
        if (init?.method !== 'PUT') return Response.json({ saves: [] });
        puts++;
        await held;
        if (outcome === 'refused') return Response.json({ reason: 'conflict' }, { status: 409 });
        if (outcome === 'failed') return new Response(null, { status: 503 });
        if (outcome === 'dropped') throw new TypeError('network');
        onServer = true;
        return Response.json({ save: { campaignId: 'camp-del', revision: 2, turn: 5, savedAt: '2026-12-13T12:05:00Z' } });
      }) as unknown as typeof fetch;
      expect((await verifySignInCode('a@example.com', '123456')).ok).toBe(true);
      await vi.waitFor(() => expect(getAccountSnapshot().syncState).toBe('synced'));
      setCampaignOwner('camp-del', 'acc-A');

      const uploading = uploadCloudSave({ campaign: 'camp-del', turn: 5, savedAt: '2026-12-13T12:05:00Z', label: 'A', text: '{"turn":5}' });
      await vi.waitFor(() => expect(puts).toBe(1));
      const deleting = deleteCloudSave('camp-del');
      await new Promise((done) => setTimeout(done, 5));
      settle();
      await uploading;
      expect(await deleting).toBe(true);
      await retryPendingUploads();

      expect(onServer).toBe(false);
      expect(puts).toBe(1);
      expect(getAccountSnapshot().pendingCount).toBe(0);
      expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();
    });
  }

  it('retries ordinary autosaves after reload and clears marker once server catches up', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-ord', 'acc-A');

    globalThis.fetch = vi.fn(async () => new Response('offline', { status: 503 })) as unknown as typeof fetch;
    const draft = { campaign: 'camp-ord', turn: 6, savedAt: '2026-12-13T12:06:00Z', label: 'A', text: '{"turn":6}' };
    expect(await uploadCloudSave(draft)).toBe(false);

    // Reload without IndexedDB draft: server still on turn 5 -> client must NOT report synced.
    resetAccountStateForTest();
    const methods: string[] = [];
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      methods.push(init?.method ?? 'GET');
      return new Response(
        JSON.stringify({ saves: [{ campaignId: 'camp-ord', turn: 5, savedAt: '2026-12-13T12:05:00Z' }] }),
        { status: 200 },
      );
    }) as unknown as typeof fetch;
    await refreshCloudSaves();
    expect(methods.includes('PUT') || getAccountSnapshot().syncState !== 'synced').toBe(true);

    // Once server has >= turn 6 (even if local draft was pruned), marker clears so it does not stay offline forever.
    globalThis.fetch = vi.fn(async () =>
      new Response(
        JSON.stringify({ saves: [{ campaignId: 'camp-ord', turn: 6, savedAt: '2026-12-13T12:06:00Z' }] }),
        { status: 200 },
      ),
    ) as unknown as typeof fetch;
    await refreshCloudSaves();
    expect(getAccountSnapshot().syncState).toBe('synced');
  });

  it('keeps progress pending on device clock disagreement', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-clk', 'acc-A');
    globalThis.fetch = vi.fn(async () =>
      new Response(
        JSON.stringify({ reason: 'stale', save: { campaignId: 'camp-clk', turn: 5, savedAt: '2026-12-13T12:05:00Z' } }),
        { status: 409 },
      ),
    ) as unknown as typeof fetch;
    const result = await uploadCloudSave({
      campaign: 'camp-clk',
      turn: 6,
      savedAt: '2026-12-13T12:04:00Z',
      label: 'A',
      text: '{"turn":6}',
    });
    expect(result).toBe(false);
    expect(getAccountSnapshot().pendingCount).toBe(1);
    expect(getAccountSnapshot().syncState).not.toBe('synced');
  });

  it('never promotes conflict revision to a loaded base and preserves ownership on delete 409', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-base', 'acc-A');

    const seenBases: Array<string | null> = [];
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      seenBases.push(h['X-Save-Base-Revision'] ?? null);
      return new Response(
        JSON.stringify({ reason: 'stale', save: { campaignId: 'camp-base', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z' } }),
        { status: 409 },
      );
    }) as unknown as typeof fetch;

    await uploadCloudSave({ campaign: 'camp-base', turn: 6, savedAt: '2026-12-13T12:16:00Z', label: 'A', text: '{"turn":6}' });
    await uploadCloudSave({ campaign: 'camp-base', turn: 7, savedAt: '2026-12-13T12:17:00Z', label: 'A', text: '{"turn":7}' });
    expect(seenBases).toEqual([null, null]);

    // DELETE returning 409 keeps ownership and refreshes the surviving cloud save.
    let listCalled = false;
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      const url = String(input);
      const method = init?.method ?? 'GET';
      if (url.endsWith('/v1/saves/camp-base') && method === 'DELETE') {
        return new Response(JSON.stringify({ error: 'conflict', reason: 'conflict' }), { status: 409 });
      }
      if (url.endsWith('/v1/saves') && method === 'GET') {
        listCalled = true;
        return new Response(
          JSON.stringify({ saves: [{ campaignId: 'camp-base', revision: 2, turn: 11, savedAt: '2026-12-13T12:18:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 2 }] }),
          { status: 200 },
        );
      }
      return new Response(JSON.stringify({ ok: true }), { status: 200 });
    }) as unknown as typeof fetch;

    expect(await deleteCloudSave('camp-base')).toBe(false);
    expect(getCampaignOwner('camp-base')).toBe('acc-A');
    await vi.waitFor(() => expect(listCalled).toBe(true));
    expect(getAccountSnapshot().cloudSaves[0]?.campaignId).toBe('camp-base');
  });

  it('keeps base revision isolated per tab so a second tab cannot silently overwrite another tab rewind', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    vi.resetModules();
    const tabB = await import('./accounts');
    vi.resetModules();
    const tabA = await import('./accounts');

    tabB.setAccountsUrlForTest('https://accounts.playlegatum.com');
    tabA.setAccountsUrlForTest('https://accounts.playlegatum.com');
    tabB.resetAccountStateForTest();
    tabA.resetAccountStateForTest();
    tabB.setCampaignOwner('camp-tabs', 'acc-A');

    const observedBases: Array<string | null> = [];
    let rev = 0;
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      observedBases.push(h['X-Save-Base-Revision'] ?? null);
      rev++;
      return new Response(
        JSON.stringify({
          save: {
            campaignId: 'camp-tabs',
            revision: rev,
            turn: rev === 2 ? 5 : 20,
            savedAt: '2026-12-13T12:10:00Z',
            label: 'A',
            rulesVersion: 148,
            sizeBytes: 100,
            updatedAt: rev,
          },
        }),
        { status: 200 },
      );
    }) as unknown as typeof fetch;

    // Tab B uploads turn 20 -> rev 1.
    await tabB.uploadCloudSave({ campaign: 'camp-tabs', turn: 20, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":20}' });
    // Tab A loads/rewinds to turn 5 on rev 1 -> rev 2.
    tabA.setKnownCloudRevision('camp-tabs', 1);
    await tabA.uploadCloudSave({ campaign: 'camp-tabs', turn: 5, savedAt: '2026-12-13T12:12:00Z', label: 'A', text: '{"turn":5}' }, { rewind: true });
    // Tab B never loaded Tab A's rewind; its turn 21 must still send base "1" (not Tab A's "2").
    await tabB.uploadCloudSave({ campaign: 'camp-tabs', turn: 21, savedAt: '2026-12-13T12:13:00Z', label: 'A', text: '{"turn":21}' });

    expect(observedBases).toEqual([null, '1', '1']);
  });

  it('keeps a tab\'s base revision when another tab signs out and back in, so it still cannot overwrite a rewind', async () => {
    const session = JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } });
    const target = new EventTarget();
    vi.stubGlobal('window', target);
    try {
      globalThis.localStorage.setItem('legatum.account.v1', session);
      vi.resetModules();
      const tabB = await import('./accounts');
      tabB.setAccountsUrlForTest('https://accounts.playlegatum.com');
      tabB.setCampaignOwner('camp-tabs', 'acc-A');
      const bases: Array<string | null> = [];
      globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method !== 'PUT') return Response.json({ saves: [] });
        bases.push((init.headers as Record<string, string>)['X-Save-Base-Revision'] ?? null);
        return Response.json({ save: {
          campaignId: 'camp-tabs', revision: 1, turn: 20, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1,
        } });
      }) as unknown as typeof fetch;
      const otherTab = (value: string | null) => {
        if (value) globalThis.localStorage.setItem('legatum.account.v1', value); else globalThis.localStorage.removeItem('legatum.account.v1');
        target.dispatchEvent(Object.assign(new Event('storage'), { key: 'legatum.account.v1' }));
      };
      await tabB.uploadCloudSave({ campaign: 'camp-tabs', turn: 20, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":20}' });
      // The other tab rewinds the game to revision 2, then signs out and back in.
      globalThis.localStorage.setItem('legatum.revisions.v1', JSON.stringify({ 'camp-tabs': 2 }));
      globalThis.localStorage.setItem('legatum.recordRevisions.v1', JSON.stringify({
        'camp-tabs:5': { campaignId: 'camp-tabs', turn: 5, savedAt: '2026-12-13T12:12:00Z', revision: 2 },
      }));
      otherTab(null);
      expect(tabB.getAccountSession()).toBeNull();
      otherTab(session.replace(/d{64}/, 'e'.repeat(64)));
      expect(tabB.getAccountSession()?.token).toBe('e'.repeat(64));
      await tabB.uploadCloudSave({ campaign: 'camp-tabs', turn: 21, savedAt: '2026-12-13T12:13:00Z', label: 'A', text: '{"turn":21}' });
      expect(bases).toEqual([null, '1']);
      // A game now owned by another account does not start from this one's revision.
      tabB.setCampaignOwner('camp-tabs', 'acc-B');
      expect(tabB.getTabLoadedRevision('camp-tabs')).toBeNull();
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('keeps a sign-in from another tab when an older code check finishes later, and ends the older one', async () => {
    const target = new EventTarget();
    vi.stubGlobal('window', target);
    try {
      vi.resetModules();
      const tab = await import('./accounts');
      tab.setAccountsUrlForTest('https://accounts.playlegatum.com');
      let answer!: (r: Response) => void;
      const ended: string[] = [];
      globalThis.fetch = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
        if (String(input).endsWith('/verify-code')) return new Promise<Response>((r) => { answer = r; });
        if (String(input).endsWith('/sign-out')) ended.push((init!.headers as Record<string, string>).Authorization);
        return Promise.resolve(Response.json({ saves: [] }));
      }) as unknown as typeof fetch;
      const older = tab.verifySignInCode('b@example.com', '123456');
      globalThis.localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }));
      target.dispatchEvent(Object.assign(new Event('storage'), { key: 'legatum.account.v1' }));
      answer(Response.json({ token: 'b'.repeat(64), account: { id: 'acc-B', email: 'b@example.com' } }));
      expect((await older).ok).toBe(false);
      expect(tab.getAccountSession()?.account.id).toBe('acc-A');
      expect(globalThis.localStorage.getItem('legatum.account.v1')).toContain('acc-A');
      expect(ended).toEqual([`Bearer ${'b'.repeat(64)}`]);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('retains acknowledged base revision across a clean reload before refreshing cloud list', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    vi.resetModules();
    const beforeReload = await import('./accounts');
    beforeReload.setAccountsUrlForTest('https://accounts.playlegatum.com');
    beforeReload.resetAccountStateForTest();
    beforeReload.setCampaignOwner('camp-reload', 'acc-A');

    globalThis.fetch = vi.fn(async () =>
      new Response(
        JSON.stringify({
          save: { campaignId: 'camp-reload', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 },
        }),
        { status: 200 },
      ),
    ) as unknown as typeof fetch;

    expect(
      await beforeReload.uploadCloudSave({
        campaign: 'camp-reload',
        turn: 10,
        savedAt: '2026-12-13T12:10:00Z',
        label: 'A',
        text: '{"turn":10}',
      }),
    ).toBe(true);

    // Clean reload (module reset with same localStorage and session) before refreshing cloud list.
    vi.resetModules();
    const afterReload = await import('./accounts');
    afterReload.setAccountsUrlForTest('https://accounts.playlegatum.com');
    afterReload.resetAccountStateForTest();

    let seenBase: string | null = null;
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      seenBase = h['X-Save-Base-Revision'] ?? null;
      return new Response(
        JSON.stringify({
          save: { campaignId: 'camp-reload', revision: 2, turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 2 },
        }),
        { status: 200 },
      );
    }) as unknown as typeof fetch;

    await afterReload.uploadCloudSave({
      campaign: 'camp-reload',
      turn: 12,
      savedAt: '2026-12-13T12:12:00Z',
      label: 'A',
      text: '{"turn":12}',
    });
    expect(seenBase).toBe('1');
  });

  it('reconciles an uncertain lost-ack predecessor before sending its successor turn 12', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-pred', 'acc-A');

    // Turn 10 -> rev 1.
    globalThis.fetch = vi.fn(async () =>
      new Response(
        JSON.stringify({
          save: { campaignId: 'camp-pred', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 },
        }),
        { status: 200 },
      ),
    ) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-pred', turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":10}' })).toBe(true);

    // Turn 11 commits on server as rev 2, but client loses the response (network error).
    globalThis.fetch = vi.fn(async () => { throw new TypeError('connection dropped'); }) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-pred', turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', text: '{"turn":11}' })).toBe(false);

    // Before retrying turn 11 manually, player saves turn 12.
    // Server simulates idempotent replay for turn 11 on base 1 -> 200 rev 2, and accepts turn 12 on base 2 -> 200 rev 3.
    const seen: Array<{ base: string | null; turn: number }> = [];
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      const base = h['X-Save-Base-Revision'] ?? null;
      let text: string;
      if (init?.body instanceof Uint8Array) {
        const ds = new Blob([init.body as unknown as BlobPart]).stream().pipeThrough(new DecompressionStream('gzip'));
        text = await new Response(ds).text();
      } else {
        text = String(init?.body ?? '');
      }
      const turn = JSON.parse(text).turn as number;
      seen.push({ base, turn });
      if (turn === 11 && base === '1') {
        return new Response(
          JSON.stringify({ save: { campaignId: 'camp-pred', revision: 2, turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 2 } }),
          { status: 200 },
        );
      }
      if (turn === 12 && base === '2') {
        return new Response(
          JSON.stringify({ save: { campaignId: 'camp-pred', revision: 3, turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 3 } }),
          { status: 200 },
        );
      }
      return new Response(JSON.stringify({ reason: 'conflict' }), { status: 409 });
    }) as unknown as typeof fetch;

    expect(await uploadCloudSave({ campaign: 'camp-pred', turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', text: '{"turn":12}' })).toBe(true);
    expect(seen).toEqual([
      { base: '1', turn: 11 },
      { base: '2', turn: 12 },
    ]);
    expect(getAccountSnapshot().pendingCount).toBe(0);
    expect(getAccountSnapshot().syncState).toBe('synced');
  });

  it('reconciles uncertain predecessor after a second outage via retryPendingUploads and when turn 12 queues before turn 11 drops', async () => {
    const decodeTurn = async (init?: RequestInit): Promise<number> => {
      if (init?.body instanceof Uint8Array) {
        const ds = new Blob([init.body as unknown as BlobPart]).stream().pipeThrough(new DecompressionStream('gzip'));
        return JSON.parse(await new Response(ds).text()).turn as number;
      }
      return JSON.parse(String(init?.body ?? '{}')).turn as number;
    };

    // Case A: Turn 11 lost ack -> Turn 12 queued while STILL offline (replay of 11 also fails) -> restore connectivity -> retryPendingUploads.
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-out2', 'acc-A');

    globalThis.fetch = vi.fn(async () =>
      new Response(JSON.stringify({ save: { campaignId: 'camp-out2', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 } }), { status: 200 }),
    ) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-out2', turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":10}' })).toBe(true);

    // Outage: both turn 11 and turn 12's replay of 11 drop.
    globalThis.fetch = vi.fn(async () => { throw new TypeError('offline'); }) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-out2', turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', text: '{"turn":11}' })).toBe(false);
    expect(await uploadCloudSave({ campaign: 'camp-out2', turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', text: '{"turn":12}' })).toBe(false);

    // Restore connectivity: retryPendingUploads MUST replay 11 on base 1 (recover rev 2), then 12 on base 2 (rev 3).
    const seenA: Array<{ base: string | null; turn: number }> = [];
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      const base = h['X-Save-Base-Revision'] ?? null;
      const turn = await decodeTurn(init);
      seenA.push({ base, turn });
      if (turn === 11 && base === '1') {
        return new Response(JSON.stringify({ save: { campaignId: 'camp-out2', revision: 2, turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 2 } }), { status: 200 });
      }
      if (turn === 12 && base === '2') {
        return new Response(JSON.stringify({ save: { campaignId: 'camp-out2', revision: 3, turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 3 } }), { status: 200 });
      }
      return new Response(JSON.stringify({ reason: 'conflict' }), { status: 409 });
    }) as unknown as typeof fetch;

    await retryPendingUploads();
    expect(seenA).toEqual([
      { base: '1', turn: 11 },
      { base: '2', turn: 12 },
    ]);
    expect(getAccountSnapshot().syncState).toBe('synced');

    // Case B: Turn 12 queues BEFORE Turn 11's response is lost.
    resetAccountStateForTest();
    setCampaignOwner('camp-overlap-drop', 'acc-A');
    globalThis.fetch = vi.fn(async () =>
      new Response(JSON.stringify({ save: { campaignId: 'camp-overlap-drop', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 } }), { status: 200 }),
    ) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-overlap-drop', turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":10}' })).toBe(true);

    let fail11!: () => void;
    let firstStarted = false;
    const seenB: Array<{ base: string | null; turn: number }> = [];
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      const base = h['X-Save-Base-Revision'] ?? null;
      const turn = await decodeTurn(init);
      if (!firstStarted && turn === 11) {
        firstStarted = true;
        await new Promise<void>((_res, rej) => { fail11 = () => rej(new TypeError('dropped')); });
      }
      seenB.push({ base, turn });
      if (turn === 11 && base === '1') {
        return new Response(JSON.stringify({ save: { campaignId: 'camp-overlap-drop', revision: 2, turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 2 } }), { status: 200 });
      }
      if (turn === 12 && base === '2') {
        return new Response(JSON.stringify({ save: { campaignId: 'camp-overlap-drop', revision: 3, turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 3 } }), { status: 200 });
      }
      return new Response(JSON.stringify({ reason: 'conflict' }), { status: 409 });
    }) as unknown as typeof fetch;

    const p11 = uploadCloudSave({ campaign: 'camp-overlap-drop', turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', text: '{"turn":11}' });
    await vi.waitFor(() => expect(firstStarted).toBe(true));
    // Queue turn 12 BEFORE turn 11 drops.
    const p12 = uploadCloudSave({ campaign: 'camp-overlap-drop', turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', text: '{"turn":12}' });
    fail11();
    expect(await p11).toBe(false);
    expect(await p12).toBe(true);
    expect(seenB).toEqual([
      { base: '1', turn: 11 },
      { base: '2', turn: 12 },
    ]);
    expect(getAccountSnapshot().syncState).toBe('synced');
  });

  it('treats truncated 200 responses as uncertain and reconciles evicted predecessors via SHA-256 digest after reload', async () => {
    const decodeTurn = async (init?: RequestInit): Promise<number> => {
      if (init?.body instanceof Uint8Array) {
        const ds = new Blob([init.body as unknown as BlobPart]).stream().pipeThrough(new DecompressionStream('gzip'));
        return JSON.parse(await new Response(ds).text()).turn as number;
      }
      return JSON.parse(String(init?.body ?? '{}')).turn as number;
    };

    // Part 1: Truncated 200 response ("{") on turn 11.
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-trunc', 'acc-A');

    globalThis.fetch = vi.fn(async () =>
      new Response(JSON.stringify({ save: { campaignId: 'camp-trunc', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 } }), { status: 200 }),
    ) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-trunc', turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":10}' })).toBe(true);

    // Return HTTP 200 with truncated JSON "{".
    globalThis.fetch = vi.fn(async () => new Response('{', { status: 200 })) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-trunc', turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', text: '{"turn":11}' })).toBe(false);
    expect(getAccountSnapshot().pendingCount).toBe(1);
    expect(getAccountSnapshot().syncState).toBe('offline');

    // Submitting turn 12 replays 11 on base 1 (recover rev 2), then sends 12 on base 2 (rev 3).
    const seen: Array<{ base: string | null; turn: number }> = [];
    globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
      const h = (init?.headers ?? {}) as Record<string, string>;
      const base = h['X-Save-Base-Revision'] ?? null;
      const turn = await decodeTurn(init);
      seen.push({ base, turn });
      if (turn === 11 && base === '1') {
        return new Response(JSON.stringify({ save: { campaignId: 'camp-trunc', revision: 2, turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 2 } }), { status: 200 });
      }
      if (turn === 12 && base === '2') {
        return new Response(JSON.stringify({ save: { campaignId: 'camp-trunc', revision: 3, turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 3 } }), { status: 200 });
      }
      return new Response(JSON.stringify({ reason: 'conflict' }), { status: 409 });
    }) as unknown as typeof fetch;

    expect(await uploadCloudSave({ campaign: 'camp-trunc', turn: 12, savedAt: '2026-12-13T12:12:00Z', label: 'A', text: '{"turn":12}' })).toBe(true);
    expect(seen).toEqual([
      { base: '1', turn: 11 },
      { base: '2', turn: 12 },
    ]);
    expect(getAccountSnapshot().syncState).toBe('synced');

    // Part 2: Reload after turn 11 was evicted from rolling IndexedDB (only turn 22 remains locally).
    const origIdb = globalThis.indexedDB;
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    try {
      resetAccountStateForTest();
      setCampaignOwner('camp-evict', 'acc-A');

      globalThis.fetch = vi.fn(async () =>
        new Response(JSON.stringify({ save: { campaignId: 'camp-evict', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 } }), { status: 200 }),
      ) as unknown as typeof fetch;
      expect(await uploadCloudSave({ campaign: 'camp-evict', turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":10}' })).toBe(true);

      // Turn 11 drops; its SHA-256 digest is persisted in pendingSync.
      const t11Text = '{"turn":11,"evicted":true}';
      globalThis.fetch = vi.fn(async () => { throw new TypeError('offline'); }) as unknown as typeof fetch;
      expect(await uploadCloudSave({ campaign: 'camp-evict', turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', text: t11Text })).toBe(false);

      // Ten+ offline turns later, turn 11 is evicted from IndexedDB and only turn 22 remains locally.
      await writeAutosave({
        campaign: 'camp-evict',
        turn: 22,
        savedAt: '2026-12-13T12:22:00Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":22}',
      });
      expect(await uploadCloudSave({ campaign: 'camp-evict', turn: 22, savedAt: '2026-12-13T12:22:00Z', label: 'A', text: '{"turn":22}' })).toBe(false);

      // Reload: turn 11 is NOT in IndexedDB, only turn 22 is.
      resetAccountStateForTest();
      const expectedDigestBuf = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(t11Text)));
      const expectedHash = Array.from(expectedDigestBuf, (b) => b.toString(16).padStart(2, '0')).join('');

      const attempts: Array<{ base: string | null; predHash: string | null }> = [];
      let failFirstPut = true;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v1/saves/camp-evict') && init?.method === 'PUT') {
          const h = (init?.headers ?? {}) as Record<string, string>;
          const predHash = h['X-Save-Predecessor-Hash'] ?? null;
          const base = h['X-Save-Base-Revision'] ?? null;
          attempts.push({ base, predHash });
          if (failFirstPut) {
            failFirstPut = false;
            throw new TypeError('interrupted before commit');
          }
          if (base === '1' && predHash === expectedHash) {
            return new Response(JSON.stringify({ save: { campaignId: 'camp-evict', revision: 3, turn: 22, savedAt: '2026-12-13T12:22:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 3 } }), { status: 200 });
          }
          return new Response(JSON.stringify({ reason: 'conflict' }), { status: 409 });
        }
        return new Response(JSON.stringify({ saves: [] }), { status: 200 });
      }) as unknown as typeof fetch;

      await refreshCloudSaves();
      expect(getAccountSnapshot().syncState).toBe('offline');
      await retryPendingUploads();
      expect(attempts).toEqual([
        { base: '1', predHash: expectedHash },
        { base: '1', predHash: expectedHash },
      ]);
      expect(getAccountSnapshot().syncState).toBe('synced');

      // Part 3: Same evicted-predecessor recovery, except the player plays turn 23 after the interrupted turn 22 retry.
      resetAccountStateForTest();
      vi.stubGlobal('indexedDB', new IDBFactory());
      resetAutosaveStoreForTests();
      setCampaignOwner('camp-evict-q', 'acc-A');

      globalThis.fetch = vi.fn(async () =>
        new Response(JSON.stringify({ save: { campaignId: 'camp-evict-q', revision: 1, turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 1 } }), { status: 200 }),
      ) as unknown as typeof fetch;
      expect(await uploadCloudSave({ campaign: 'camp-evict-q', turn: 10, savedAt: '2026-12-13T12:10:00Z', label: 'A', text: '{"turn":10}' })).toBe(true);

      globalThis.fetch = vi.fn(async () => { throw new TypeError('offline'); }) as unknown as typeof fetch;
      expect(await uploadCloudSave({ campaign: 'camp-evict-q', turn: 11, savedAt: '2026-12-13T12:11:00Z', label: 'A', text: t11Text })).toBe(false);

      await writeAutosave({
        campaign: 'camp-evict-q',
        turn: 22,
        savedAt: '2026-12-13T12:22:00Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":22}',
      });
      expect(await uploadCloudSave({ campaign: 'camp-evict-q', turn: 22, savedAt: '2026-12-13T12:22:00Z', label: 'A', text: '{"turn":22}' })).toBe(false);

      // Reload: turn 11 is evicted from IndexedDB, only turn 22 remains.
      resetAccountStateForTest();
      const queuedAttempts: Array<{ base: string | null; predHash: string | null }> = [];
      let observedPersistedUncertainTurn: number | undefined;
      let observedPersistedUncertainHash: string | undefined;
      let failQueuedFirstPut = true;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v1/saves/camp-evict-q') && init?.method === 'PUT') {
          const h = (init?.headers ?? {}) as Record<string, string>;
          const predHash = h['X-Save-Predecessor-Hash'] ?? null;
          const base = h['X-Save-Base-Revision'] ?? null;
          queuedAttempts.push({ base, predHash });
          if (failQueuedFirstPut) {
            failQueuedFirstPut = false;
            throw new TypeError('interrupted before commit');
          }
          if (queuedAttempts.length === 2) {
            // While turn 22 is being retried ahead of queued turn 23, pendingSync must still keep turn 11's metadata with turn 11's hash.
            const pendingRaw = localStorage.getItem('legatum.pendingSync.v1');
            const pendingMap = pendingRaw ? (JSON.parse(pendingRaw) as Record<string, { uncertainTurn?: number; uncertainHash?: string }>) : {};
            observedPersistedUncertainTurn = pendingMap['camp-evict-q']?.uncertainTurn;
            observedPersistedUncertainHash = pendingMap['camp-evict-q']?.uncertainHash;
          }
          if (base === '1' && predHash === expectedHash) {
            return new Response(JSON.stringify({ save: { campaignId: 'camp-evict-q', revision: 3, turn: 22, savedAt: '2026-12-13T12:22:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 3 } }), { status: 200 });
          }
          if (base === '3' && predHash === null) {
            return new Response(JSON.stringify({ save: { campaignId: 'camp-evict-q', revision: 4, turn: 23, savedAt: '2026-12-13T12:23:00Z', label: 'A', rulesVersion: 148, sizeBytes: 100, updatedAt: 4 } }), { status: 200 });
          }
          return new Response(JSON.stringify({ reason: 'conflict' }), { status: 409 });
        }
        return new Response(JSON.stringify({ saves: [] }), { status: 200 });
      }) as unknown as typeof fetch;

      await refreshCloudSaves();
      expect(getAccountSnapshot().syncState).toBe('offline');
      expect(
        await uploadCloudSave({
          campaign: 'camp-evict-q',
          turn: 23,
          savedAt: '2026-12-13T12:23:00Z',
          label: 'A',
          text: '{"turn":23}',
        }),
      ).toBe(true);
      expect(observedPersistedUncertainTurn).toBe(11);
      expect(observedPersistedUncertainHash).toBe(expectedHash);
      expect(queuedAttempts).toEqual([
        { base: '1', predHash: expectedHash },
        { base: '1', predHash: expectedHash },
        { base: '3', predHash: null },
      ]);
      expect(getAccountSnapshot().syncState).toBe('synced');
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  describe('going back a turn', () => {
    const campaign = 'camp-back';
    const account = { id: 'acc-A', email: 'a@example.com' };
    const originalIdb = globalThis.indexedDB;
    const at = (minute: number) => `2026-12-13T12:${String(minute).padStart(2, '0')}:00.000Z`;
    const turnDraft = (turn: number, minute: number) => ({
      campaign, turn, savedAt: at(minute), label: 'A', faction: 'Rome', text: JSON.stringify({ version: 1, turn, savedAt: at(minute), game: '{}' }),
    });
    type Server = { save: { campaignId: string; revision: number; turn: number; savedAt: string } | null; puts: { turn: number; rewind: boolean; base: number | null; status: number }[] };

    /** The upload rules of infra/accounts `handlePutSave`, for one campaign. */
    const serve = (): Server => {
      const server: Server = { save: null, puts: [] };
      vi.stubGlobal('CompressionStream', undefined); // Plain bodies, so the stub can read them.
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v1/auth/verify-code')) return Response.json({ token: 'a'.repeat(64), account });
        if (init?.method !== 'PUT') return Response.json({ saves: server.save ? [server.save] : [] });
        const h = init.headers as Record<string, string>;
        const { turn, savedAt } = JSON.parse(String(init.body)) as { turn: number; savedAt: string };
        const rewind = h['X-Save-Rewind'] === '1';
        const base = h['X-Save-Base-Revision'] ? Number(h['X-Save-Base-Revision']) : null;
        const old = server.save;
        const reason = !old ? null
          : base !== null ? (base !== old.revision ? 'conflict' : !rewind && turn < old.turn ? 'stale' : null)
            : Date.parse(savedAt) < Date.parse(old.savedAt) || (!rewind && turn < old.turn) ? 'stale' : null;
        server.puts.push({ turn, rewind, base, status: reason ? 409 : 200 });
        if (reason) return Response.json({ reason, save: old }, { status: 409 });
        server.save = { campaignId: campaign, revision: (old?.revision ?? 0) + 1, turn, savedAt };
        return Response.json({ save: server.save });
      }) as unknown as typeof fetch;
      return server;
    };
    const signIn = async () => {
      expect((await verifySignInCode(account.email, '123456')).ok).toBe(true);
      await vi.waitFor(() => expect(['synced', 'offline']).toContain(getAccountSnapshot().syncState));
    };
    const play = async (turn: number, minute: number, rewind = false) => {
      await writeAutosave(turnDraft(turn, minute));
      return uploadCloudSave(turnDraft(turn, minute), { rewind });
    };

    beforeEach(() => {
      vi.stubGlobal('indexedDB', new IDBFactory());
      resetAutosaveStoreForTests();
    });
    afterEach(() => {
      vi.unstubAllGlobals();
      Object.defineProperty(globalThis, 'indexedDB', { value: originalIdb, configurable: true, writable: true });
    });

    for (const [name, first] of [['only turn 50 was synced', 50], ['every turn from 38 was synced', 38]] as const) {
      for (const reload of [false, true]) {
        it(`signed out${reload ? ', then reloading' : ''}, is sent as a rewind after sign-in when ${name}`, async () => {
          const server = serve();
          await signIn();
          setCampaignOwner(campaign, account.id);
          for (let t = first; t <= 50; t++) expect(await play(t, t - 38)).toBe(true);
          const synced = server.save!.revision;

          await signOut();
          server.puts.length = 0;
          await play(40, 20, true);
          if (reload) resetAccountStateForTest();
          for (let t = 41; t <= 45; t++) await play(t, t - 20);
          expect(server.puts).toEqual([]);

          await signIn();
          expect(server.puts).toEqual([{ turn: 45, rewind: true, base: synced, status: 200 }]);
          expect(server.save!.turn).toBe(45);
          expect(getAccountSnapshot().syncState).toBe('synced');
        });
      }
    }

    it('from the title after a reload, goes back from the newest synced turn', async () => {
      const server = serve();
      await signIn();
      setCampaignOwner(campaign, account.id);
      for (let t = 38; t <= 50; t++) await play(t, t - 38);
      resetAccountStateForTest();
      expect(await play(40, 20, true)).toBe(true);
      expect(server.save!.turn).toBe(40);
    });

    it('after a reload, two synced turns saved in the same millisecond use the later revision', async () => {
      const server = serve();
      await signIn();
      setCampaignOwner(campaign, account.id);
      await play(50, 5);
      await play(40, 5, true);
      resetAccountStateForTest();
      server.puts.length = 0;
      await uploadCloudSave(turnDraft(51, 6));
      expect(server.puts).toEqual([{ turn: 51, rewind: false, base: 2, status: 200 }]);
    });

    it("opening the cloud's copy drops an unsettled upload this device left behind", async () => {
      const server = serve();
      await signIn();
      setCampaignOwner(campaign, account.id);
      await play(10, 10);
      const online = globalThis.fetch;
      globalThis.fetch = vi.fn(async () => new Response(null, { status: 503 })) as unknown as typeof fetch;
      expect(await play(11, 11)).toBe(false);
      globalThis.fetch = online;
      server.save = { campaignId: campaign, revision: 5, turn: 14, savedAt: at(14) };

      adoptCloudRevision(campaign, 5);
      server.puts.length = 0;
      expect(await play(14, 15)).toBe(true);
      expect(server.puts).toEqual([{ turn: 14, rewind: false, base: 5, status: 200 }]);
      expect(getAccountSnapshot().syncState).toBe('synced');
    });

    for (const outcome of ['fails', 'lands'] as const) {
      it(`opening the cloud's copy keeps its revision when an upload on its way ${outcome} afterwards`, async () => {
        const server = serve();
        await signIn();
        setCampaignOwner(campaign, account.id);
        await play(10, 10);
        const online = globalThis.fetch;
        let settle!: () => void;
        const held = new Promise<void>((done) => { settle = done; });
        const sending = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
          await held;
          return outcome === 'fails' ? new Response(null, { status: 503 }) : online(input, init);
        });
        globalThis.fetch = sending as unknown as typeof fetch;
        const before = play(11, 11);
        await vi.waitFor(() => expect(sending).toHaveBeenCalledTimes(1));

        const adopted = server.save!.revision;
        adoptCloudRevision(campaign, adopted);
        globalThis.fetch = online;
        server.puts.length = 0;
        const after = uploadCloudSave(turnDraft(10, 12));
        settle();
        await before;
        // A later save that landed on the server is refused, never overwritten by the older copy.
        expect(await after).toBe(outcome === 'fails');
        expect(server.puts.at(-1)).toEqual({ turn: 10, rewind: false, base: adopted, status: outcome === 'fails' ? 200 : 409 });
        expect(server.save!.turn).toBe(outcome === 'fails' ? 10 : 11);
      });
    }

    it('notes no ordinary turn while signed out', async () => {
      serve();
      setCampaignOwner(campaign, account.id);
      await play(12, 12);
      expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();
    });

    it('keeps a turn pending when the server holds a later one', async () => {
      const server = serve();
      await signIn();
      setCampaignOwner(campaign, account.id);
      server.save = { campaignId: campaign, revision: 7, turn: 50, savedAt: at(1) };
      expect(await play(45, 20)).toBe(false);
      expect(getAccountSnapshot().pendingCount).toBe(1);
      expect(getAccountSnapshot().syncState).toBe('offline');
      expect(server.save.turn).toBe(50);
    });
  });

  describe('a game with turns the account has not had, when another game starts', () => {
    const originalIdb = globalThis.indexedDB;
    const accounts = { 'a@example.com': 'acc-A', 'b@example.com': 'acc-B' } as Record<string, string>;
    const at = (minute: number) => `2026-12-13T12:${String(minute).padStart(2, '0')}:00.000Z`;
    const turnOf = (campaign: string, turn: number, minute: number) => ({
      campaign, turn, savedAt: at(minute), label: 'A', faction: 'Rome', text: JSON.stringify({ version: 1, turn, savedAt: at(minute), game: '{}' }),
    });
    let net: { online: boolean; listDown: boolean; deleted: Set<string>; saves: Map<string, { campaignId: string; revision: number; turn: number; savedAt: string }>; puts: string[]; bodies: string[] };

    beforeEach(() => {
      vi.stubGlobal('indexedDB', new IDBFactory());
      resetAutosaveStoreForTests();
      net = { online: true, listDown: false, deleted: new Set(), saves: new Map(), puts: [], bodies: [] };
      let who = '';
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v1/auth/sign-out')) return Response.json({ ok: true });
        if (!net.online) throw new TypeError('offline');
        if (url.endsWith('/v1/auth/verify-code')) {
          who = (JSON.parse(String(init!.body)) as { email: string }).email;
          return Response.json({ token: 'a'.repeat(64), account: { id: accounts[who], email: who } });
        }
        const campaignId = decodeURIComponent(url.split('/').at(-1)!);
        if (init?.method === 'DELETE') { net.saves.delete(campaignId); return Response.json({ ok: true }); }
        if (init?.method !== 'PUT' && net.listDown) return new Response(null, { status: 503 });
        if (init?.method !== 'PUT') return Response.json({ saves: who === 'a@example.com' ? [...net.saves.values()] : [] });
        const text = await new Response(new Blob([init.body as BlobPart]).stream().pipeThrough(new DecompressionStream('gzip'))).text();
        const { turn, savedAt } = JSON.parse(text) as { turn: number; savedAt: string };
        const old = net.saves.get(campaignId), base = (init.headers as Record<string, string>)['X-Save-Base-Revision'];
        if (!old && base && net.deleted.has(campaignId)) return Response.json({ reason: 'deleted' }, { status: 409 });
        if (old && base && Number(base) !== old.revision) return Response.json({ reason: 'conflict', save: old }, { status: 409 });
        const save = { campaignId, revision: (net.saves.get(campaignId)?.revision ?? 0) + 1, turn, savedAt };
        net.puts.push(`${who[0]}:${campaignId}:${turn}`);
        net.bodies.push(text);
        net.saves.set(campaignId, save);
        return Response.json({ save });
      }) as unknown as typeof fetch;
    });
    afterEach(() => {
      vi.unstubAllGlobals();
      Object.defineProperty(globalThis, 'indexedDB', { value: originalIdb, configurable: true, writable: true });
    });

    const signIn = async (email = 'a@example.com') => {
      expect((await verifySignInCode(email, '123456')).ok).toBe(true);
      await vi.waitFor(() => expect(['synced', 'offline']).toContain(getAccountSnapshot().syncState));
    };
    /** One turn as store.ts saves it: kept here, then sent. */
    const play = async (campaign: string, turn: number, minute: number) => {
      const kept = writeAutosave(turnOf(campaign, turn, minute), unsentTurn);
      const sent = await uploadCloudSave(turnOf(campaign, turn, minute));
      await kept;
      return sent;
    };
    /** Signed in, game X synced to turn 5, then turns 6 to 8 with no connection. */
    const playXOffline = async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      setCampaignOwner('game-y', 'acc-A');
      expect(await play('game-x', 5, 5)).toBe(true);
      net.online = false;
      net.puts.length = 0;
      for (const turn of [6, 7, 8]) expect(await play('game-x', turn, turn)).toBe(false);
    };
    const keptOfX = async () => (await listCampaignTurns('game-x')).map((t) => t.turn);

    it('offers just the newest turn of one unowned campaign for explicit sync', async () => {
      await signIn();
      await writeAutosave(turnOf('local', 1, 1));
      await writeAutosave(turnOf('local', 2, 2));
      expect(await findImportableLocalSave()).toMatchObject({ campaign: 'local', turn: 2 });
      expect(getCampaignOwner('local')).toBeNull();
      expect(net.puts).toEqual([]);
    });

    it('does not offer an older unowned legacy game behind a newer owned campaign', async () => {
      await signIn();
      setCampaignOwner('new', 'acc-A');
      await writeAutosave(turnOf('new', 1, 2));
      localStorage.setItem(LEGACY_AUTOSAVE_KEY, turnOf('old', 7, 1).text);
      expect((await listAutosaves()).map((r) => r.campaign)).toEqual(['new', 'legacy']);
      expect(await findImportableLocalSave()).toBeNull();
      expect(getCampaignOwner('legacy')).toBeNull();
      expect(net.puts).toEqual([]);
    });

    it('sends them after a reload, then keeps nothing of the old game', async () => {
      await playXOffline();
      await play('game-y', 1, 20);
      expect(await keptOfX()).toEqual([8]);
      // Continue and the crash screen still see the new game only.
      expect((await listAutosaves()).map((r) => r.id)).toEqual(['game-y:1']);

      resetAccountStateForTest();
      net.online = true;
      await refreshCloudSaves();
      expect(net.puts.sort()).toEqual(['a:game-x:8', 'a:game-y:1']);
      expect(net.bodies).toContain(turnOf('game-x', 8, 8).text);
      expect(getAccountSnapshot().syncState).toBe('synced');

      expect(await keptOfX()).toEqual([]);
    });

    it('stops saying a turn is not synced once no save of that game is left here to send', async () => {
      await playXOffline();
      resetAccountStateForTest();
      net.online = true;

      // The saves cannot be read: nobody knows whether the turn is still here, so it stays unsynced.
      const saves = globalThis.indexedDB;
      vi.stubGlobal('indexedDB', undefined);
      await refreshCloudSaves();
      expect(getAccountSnapshot().syncState).toBe('offline');
      expect(localStorage.getItem('legatum.pendingSync.v1')).toContain('game-x');

      // Read, and the turn is still here: it is sent as before.
      vi.stubGlobal('indexedDB', saves);
      await refreshCloudSaves();
      expect(net.puts.at(-1)).toBe('a:game-x:8');
      expect(getAccountSnapshot().syncState).toBe('synced');

      // The browser cleared the saves but not the note about them: Refresh has nothing to send, and says so.
      net.online = false;
      expect(await play('game-x', 9, 9)).toBe(false);
      resetAccountStateForTest();
      net.online = true;
      vi.stubGlobal('indexedDB', new IDBFactory());
      await refreshCloudSaves();
      expect(getAccountSnapshot().syncState).toBe('synced');
      expect(localStorage.getItem('legatum.pendingSync.v1')).toBeNull();
      expect(net.saves.get('game-x')?.turn).toBe(8);
    });

    it('sends them after signing out and in again, never under another account', async () => {
      await playXOffline();
      await signOut();
      net.online = true;
      await signIn('b@example.com');
      setCampaignOwner('game-b', 'acc-B');
      expect(await play('game-b', 1, 20)).toBe(true);
      expect(net.puts).toEqual(['b:game-b:1']);
      expect(await keptOfX()).toEqual([8]);

      await signOut();
      net.puts.length = 0;
      await signIn();
      await vi.waitFor(() => expect(net.puts).toEqual(['a:game-x:8']));
    });

    it('sends turns played while signed out', async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      await play('game-x', 5, 5);
      await signOut();
      await play('game-x', 6, 6);
      await play('game-local', 1, 20); // A game no account owns.
      await play('game-other', 1, 21);
      expect(await keptOfX()).toEqual([6]);
      expect(await listCampaignTurns('game-local')).toEqual([]);

      net.puts.length = 0;
      await signIn();
      await vi.waitFor(() => expect(net.puts).toEqual(['a:game-x:6']));
    });

    it('keeps them when the first sync after sign-in fails, and sends them at the next refresh', async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      setCampaignOwner('game-y', 'acc-A');
      await play('game-x', 5, 5);
      await signOut();
      await play('game-x', 6, 6);
      net.listDown = true;
      net.puts.length = 0;
      await signIn();
      await play('game-y', 1, 20);
      expect(await keptOfX()).toEqual([6]);
      net.listDown = false;
      await refreshCloudSaves();
      expect(net.puts).toEqual(['a:game-y:1', 'a:game-x:6']);
    });

    it('keeps the highest turn, not the latest time, when the clock goes back', async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      setCampaignOwner('game-y', 'acc-A');
      await play('game-x', 10, 30);
      await signOut();
      await play('game-x', 11, 29);
      await play('game-y', 1, 20);
      expect(await keptOfX()).toEqual([11]);
      expect((await listAutosaves()).map((r) => r.id)).toEqual(['game-y:1']);

      resetAccountStateForTest();
      net.puts.length = 0;
      await signIn();
      await vi.waitFor(() => expect(net.puts.sort()).toEqual(['a:game-x:11', 'a:game-y:1']));
      expect(net.bodies).toContain(turnOf('game-x', 11, 29).text);
      await refreshCloudSaves();
      expect(await keptOfX()).toEqual([]);
    });

    it('sends against the latest revision when the clock went back between two synced turns', async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      await play('game-x', 9, 40);
      await play('game-x', 10, 10);
      await signOut();
      await play('game-x', 11, 11);
      await play('game-local', 1, 20);
      await signIn();
      await vi.waitFor(() => expect(net.saves.get('game-x')!.turn).toBe(11));
    });

    it('keeps syncing a game the server dropped and made again', async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      for (let turn = 1; turn <= 5; turn++) await play('game-x', turn, turn);
      net.saves.delete('game-x');
      resetAccountStateForTest();
      expect(await play('game-x', 6, 6)).toBe(true);
      expect(net.saves.get('game-x')!.revision).toBe(1);
      await signOut();
      await play('game-x', 7, 7);
      await signIn();
      await vi.waitFor(() => expect(net.saves.get('game-x')!.turn).toBe(7));
      expect(await play('game-x', 8, 8)).toBe(true);
      expect(getAccountSnapshot().syncState).toBe('synced');
    });

    it('never clears the turns of the game being played, its last two stepped back from', async () => {
      await signIn();
      setCampaignOwner('game-y', 'acc-A');
      for (let turn = 1; turn <= 8; turn++) await play('game-y', turn, turn);
      localStorage.setItem('legatum.autosave.skipped.v1', JSON.stringify(['game-y:8', 'game-y:7']));
      await refreshCloudSaves();
      await refreshCloudSaves();
      expect((await listCampaignTurns('game-y')).map((t) => t.turn)).toEqual([6, 5, 4, 3, 2, 1]);
    });

    it('sends a waiting turn after a reload when the clock went back', async () => {
      await playXOffline();
      await play('game-x', 9, 4);
      await play('game-y', 1, 3);
      expect(await keptOfX()).toEqual([9]);
      resetAccountStateForTest();
      net.online = true;
      await refreshCloudSaves();
      expect(net.puts.sort()).toEqual(['a:game-x:9', 'a:game-y:1']);
      expect((await listAutosaves()).map((r) => r.id)).toEqual(['game-y:1']);
      expect(await keptOfX()).toEqual([]);
    });

    it('lets go of them once another device has taken the game further', async () => {
      await playXOffline();
      await play('game-y', 1, 20);
      net.online = true;
      net.saves.set('game-x', { campaignId: 'game-x', revision: 4, turn: 12, savedAt: at(30) });
      resetAccountStateForTest();
      await refreshCloudSaves();
      expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', pendingCount: 0 });
      expect(await keptOfX()).toEqual([]);
      expect(net.saves.get('game-x')!.turn).toBe(12);
    });

    it('does not bring back a sent game that another device deleted', async () => {
      await playXOffline();
      await play('game-y', 1, 20);
      net.online = true;
      resetAccountStateForTest();
      await refreshCloudSaves();
      net.saves.delete('game-x');
      net.puts.length = 0;
      await signOut();
      await signIn();
      await refreshCloudSaves();
      expect(net.puts).toEqual([]);
      expect(net.saves.has('game-x')).toBe(false);
    });

    it('stops syncing a game removed on another device, keeps it here, and syncs it again when asked', async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      expect(await play('game-x', 5, 5)).toBe(true);
      net.saves.delete('game-x');
      net.deleted.add('game-x');

      expect(await play('game-x', 6, 6)).toBe(false);
      expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', pendingCount: 0, cloudSaves: [] });
      // Later turns, a reload and a refresh send nothing.
      const sent = vi.mocked(globalThis.fetch).mock.calls.filter(([, init]) => init?.method === 'PUT').length;
      expect(await play('game-x', 7, 7)).toBe(false);
      resetAccountStateForTest();
      await syncAfterSignIn();
      expect(vi.mocked(globalThis.fetch).mock.calls.filter(([, init]) => init?.method === 'PUT')).toHaveLength(sent);
      expect(net.saves.has('game-x')).toBe(false);

      const here = await findImportableLocalSave();
      expect(here).toMatchObject({ campaign: 'game-x', turn: 7 });
      expect(await importLocalSaveToAccount(here!)).toBe(true);
      expect(net.saves.get('game-x')).toMatchObject({ turn: 7, revision: 1 });
      expect(await play('game-x', 8, 8)).toBe(true);
    });

    /** Game X, its synced copy removed on another device, has turn 8 here that was never sent; game Y is being played. */
    const removeXElsewhere = async () => {
      await playXOffline();
      await play('game-y', 1, 20);
      net.online = true;
      net.saves.delete('game-x');
      net.deleted.add('game-x');
      resetAccountStateForTest();
      await refreshCloudSaves();
      expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', pendingCount: 0 });
      expect(net.puts).toEqual(['a:game-y:1']);
    };

    it('keeps the unsent turn of an older game removed on another device, and syncs it when asked', async () => {
      await removeXElsewhere();
      await play('game-y', 2, 21);
      resetAccountStateForTest();
      await refreshCloudSaves();
      expect(await keptOfX()).toEqual([8]);
      expect(net.puts).toEqual(['a:game-y:1', 'a:game-y:2']); // Never sent on its own.

      const offer = await findImportableLocalSave();
      expect(offer).toMatchObject({ campaign: 'game-x', turn: 8, text: turnOf('game-x', 8, 8).text });
      expect(await importLocalSaveToAccount(offer!)).toBe(true);
      expect(net.saves.get('game-x')).toMatchObject({ turn: 8, revision: 1 });
      expect(await findImportableLocalSave()).toBeNull();
      await refreshCloudSaves();
      expect(await keptOfX()).toEqual([]);
    });

    it('offers such a turn to its own account only, and drops it with the account', async () => {
      await removeXElsewhere();
      // Game Y, the newest here, is removed elsewhere too.
      net.saves.delete('game-y');
      net.deleted.add('game-y');
      expect(await play('game-y', 2, 21)).toBe(false);
      expect(await findImportableLocalSave()).toMatchObject({ campaign: 'game-y', turn: 2 });
      await signOut();
      await signIn('b@example.com');
      expect(await findImportableLocalSave()).toBeNull();
      setCampaignOwner('game-b', 'acc-B');
      await play('game-b', 1, 30);
      expect(await findImportableLocalSave()).toBeNull();
      expect(await keptOfX()).toEqual([8]);

      await signOut();
      await signIn();
      expect(['game-x', 'game-y']).toContain((await findImportableLocalSave())?.campaign);
      expect(await deleteAccount()).toEqual({ ok: true });
      await play('game-b', 2, 31);
      expect(await keptOfX()).toEqual([]);
    });

    it('stops offering such a turn once the player removes the game here', async () => {
      await removeXElsewhere();
      net.saves.set('game-x', { campaignId: 'game-x', revision: 1, turn: 3, savedAt: at(3) });
      await refreshCloudSaves();
      expect(await keptOfX()).toEqual([8]);
      expect(await deleteCloudSave('game-x')).toBe(true);
      expect(await findImportableLocalSave()).toBeNull();
    });

    it('drops such a turn once another device has synced the game as far again', async () => {
      await removeXElsewhere();
      net.saves.set('game-x', { campaignId: 'game-x', revision: 1, turn: 9, savedAt: at(40) });
      await refreshCloudSaves();
      expect(await keptOfX()).toEqual([]);
      expect(await findImportableLocalSave()).toBeNull();
    });

    it('drops a synced game as before, and one whose account or cloud copy is deleted', async () => {
      await signIn();
      setCampaignOwner('game-x', 'acc-A');
      setCampaignOwner('game-y', 'acc-A');
      await play('game-x', 5, 5);
      await play('game-y', 1, 20);
      expect(await keptOfX()).toEqual([]);

      await play('game-x', 6, 21);
      net.online = false;
      await play('game-x', 7, 22);
      await play('game-y', 2, 23);
      expect(await keptOfX()).toEqual([7]);
      net.online = true;
      expect(await deleteCloudSave('game-x')).toBe(true);
      resetAccountStateForTest();
      net.puts.length = 0;
      await syncAfterSignIn();
      expect(net.puts).toEqual(['a:game-y:2']);
      await play('game-y', 3, 24);
      expect(await keptOfX()).toEqual([]);

      net.online = false;
      await play('game-y', 4, 25);
      net.online = true;
      expect(await deleteAccount()).toEqual({ ok: true });
      await play('game-local', 1, 30);
      expect(await listCampaignTurns('game-y')).toEqual([]);
    });
  });

  it('unties the games here when the account is deleted, even if a refresh was signed out before the answer came', async () => {
    globalThis.localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'e'.repeat(64), account: { id: 'acc-1', email: 'a@example.com' } }));
    resetAccountStateForTest();
    setCampaignOwner('mine', 'acc-1');
    setCampaignOwner('theirs', 'acc-2');
    let answer!: () => void;
    const deleted = new Promise<void>((r) => { answer = r; });
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method !== 'DELETE') return Response.json({ error: 'unauthorized' }, { status: 401 });
      await deleted;
      return Response.json({ ok: true });
    }) as unknown as typeof fetch;
    const deletion = deleteAccount();
    await refreshCloudSaves();
    expect(getAccountSnapshot().session).toBeNull();
    expect(getCampaignOwner('mine')).toBe('acc-1');
    // Signed in as someone else by then: that session stays.
    globalThis.localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'f'.repeat(64), account: { id: 'acc-2', email: 'b@example.com' } }));
    resetAccountStateForTest();
    answer();
    expect(await deletion).toEqual({ ok: true });
    expect(getCampaignOwner('mine')).toBeNull();
    expect(getCampaignOwner('theirs')).toBe('acc-2');
    expect(getAccountSnapshot().session?.account.id).toBe('acc-2');
  });

  it('drops the game uploaded longest ago past ten, as the server does, not the one played longest ago', async () => {
    globalThis.localStorage.setItem('legatum.account.v1', JSON.stringify({ token: 'e'.repeat(64), account: { id: 'acc-1', email: 'a@example.com' } }));
    resetAccountStateForTest();
    setCampaignOwner('new', 'acc-1');
    const save = (campaignId: string, day: number, updatedAt: number) =>
      ({ campaignId, revision: 1, turn: 5, savedAt: `2026-12-${10 + day}T12:00:00.000Z`, label: 'A', rulesVersion: 148, sizeBytes: 9, updatedAt });
    // "late" was played first but uploaded last; "first-up" was played later but uploaded first.
    const saves = [save('late', 0, 900), save('first-up', 9, 1), ...Array.from({ length: 8 }, (_, i) => save(`g${i}`, i + 1, 100 + i))];
    globalThis.fetch = vi.fn(async (_url: RequestInfo | URL, init?: RequestInit) =>
      Response.json(init?.method === 'PUT' ? { save: save('new', 10, 1000) } : { saves })) as unknown as typeof fetch;
    await refreshCloudSaves();
    expect(await uploadCloudSave({ campaign: 'new', turn: 5, savedAt: '2026-12-20T12:00:00.000Z', label: 'A', text: '{}' })).toBe(true);
    const kept = getAccountSnapshot().cloudSaves.map((s) => s.campaignId);
    expect(kept).toHaveLength(10);
    expect(kept).toContain('late');
    expect(kept).not.toContain('first-up');
  });

  it('reconciles orphan uncertainWrites entries without a matching pendingUploads entry via retryPendingUploads and refreshCloudSaves', async () => {
    const origIdb = globalThis.indexedDB;
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    try {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-orphan', 'acc-A');

      // Seed turn 11 in IndexedDB and mark it skipped so listNewestTurns/listAutosaves omit it while readAutosaveText still reads it.
      await writeAutosave({
        campaign: 'camp-orphan',
        turn: 11,
        savedAt: '2026-12-13T12:11:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":11}',
      });
      globalThis.localStorage.setItem('legatum.autosave.skipped.v1', JSON.stringify(['camp-orphan:11']));
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-orphan': {
            accountId: 'acc-A',
            turn: 11,
            savedAt: '2026-12-13T12:11:00.000Z',
            rewind: false,
            baseRevision: 1,
            uncertainTurn: 11,
            uncertainSavedAt: '2026-12-13T12:11:00.000Z',
            uncertainRewind: false,
            uncertainBaseRevision: 1,
          },
        }),
      );

      // First refresh fails the PUT so the orphan uncertain write remains in memory; then retryPendingUploads reconciles it.
      let failPut = true;
      const putBases: Array<string | null> = [];
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v1/saves/camp-orphan') && init?.method === 'PUT') {
          const h = (init?.headers ?? {}) as Record<string, string>;
          putBases.push(h['X-Save-Base-Revision'] ?? null);
          if (failPut) return new Response('busy', { status: 503 });
          return Response.json({
            save: {
              campaignId: 'camp-orphan',
              revision: 2,
              turn: 11,
              savedAt: '2026-12-13T12:11:00.000Z',
              label: 'A',
              rulesVersion: 148,
              sizeBytes: 12,
              updatedAt: 2,
            },
          });
        }
        return Response.json({ saves: [] });
      }) as unknown as typeof fetch;

      await refreshCloudSaves();
      expect(putBases).toEqual(['1']);
      expect(getAccountSnapshot().syncState).toBe('offline');
      expect(getAccountSnapshot().pendingCount).toBe(1);

      // Reload again into the exact orphan-uncertain state (in uncertainWrites without pendingUploads) and recover via refreshCloudSaves.
      resetAccountStateForTest();
      failPut = false;
      await refreshCloudSaves();
      expect(putBases).toEqual(['1', '1']);
      expect(getAccountSnapshot().syncState).toBe('synced');
      expect(getAccountSnapshot().pendingCount).toBe(0);
      expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  it('serializes refreshCloudSaves sync-state updates with uploadChain so an in-flight upload is not overwritten to synced', async () => {
    for (const putOutcome of ['fail', 'succeed'] as const) {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-race', 'acc-A');

      let resolveGet!: (r: Response) => void;
      let resolvePut!: (r: Response) => void;
      let getStarted = false;
      let putStarted = false;
      globalThis.fetch = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === 'PUT' && String(input).endsWith('/v1/saves/camp-race')) {
          putStarted = true;
          return new Promise<Response>((r) => { resolvePut = r; });
        }
        getStarted = true;
        return new Promise<Response>((r) => { resolveGet = r; });
      }) as unknown as typeof fetch;

      // Start refresh (GET in-flight), then start an upload while GET is still pending.
      const refreshing = refreshCloudSaves();
      await vi.waitFor(() => expect(getStarted).toBe(true));

      const uploading = uploadCloudSave({
        campaign: 'camp-race',
        turn: 4,
        savedAt: '2026-12-13T12:04:00.000Z',
        label: 'A',
        text: '{"turn":4}',
      });
      await vi.waitFor(() => expect(putStarted).toBe(true));
      expect(getAccountSnapshot().syncState).toBe('syncing');

      // GET completes BEFORE PUT finishes: syncState must stay 'syncing', never overwritten to 'synced' or 'offline'.
      resolveGet(Response.json({ saves: [] }));
      await new Promise((r) => setTimeout(r, 10));
      expect(getAccountSnapshot().syncState).toBe('syncing');

      // Now settle PUT and confirm both promises finish with the authoritative post-upload syncState.
      if (putOutcome === 'fail') {
        resolvePut(new Response('busy', { status: 503 }));
      } else {
        resolvePut(Response.json({
          save: {
            campaignId: 'camp-race',
            revision: 1,
            turn: 4,
            savedAt: '2026-12-13T12:04:00.000Z',
            label: 'A',
            rulesVersion: 148,
            sizeBytes: 12,
            updatedAt: 1,
          },
        }));
      }
      const [uploaded, saves] = await Promise.all([uploading, refreshing]);
      expect(uploaded).toBe(putOutcome === 'succeed');
      expect(getAccountSnapshot().syncState).toBe(putOutcome === 'succeed' ? 'synced' : 'offline');
      expect(getAccountSnapshot().loadingSaves).toBe(false);
      if (putOutcome === 'succeed') {
        expect(saves?.map((s) => s.campaignId)).toContain('camp-race');
      }
    }
  });

  it('recomputes syncState in deleteCloudSave when deleting pending saves clears or preserves offline state', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-1', 'acc-A');
    setCampaignOwner('camp-2', 'acc-A');

    // Both saves fail to upload -> offline with 2 pending.
    globalThis.fetch = vi.fn(async () => new Response('busy', { status: 503 })) as unknown as typeof fetch;
    expect(await uploadCloudSave({ campaign: 'camp-1', turn: 3, savedAt: '2026-12-13T12:03:00.000Z', label: 'A', text: '{"turn":3}' })).toBe(false);
    expect(await uploadCloudSave({ campaign: 'camp-2', turn: 5, savedAt: '2026-12-13T12:05:00.000Z', label: 'A', text: '{"turn":5}' })).toBe(false);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', pendingCount: 2 });

    // Deleting camp-1 leaves camp-2 pending -> still offline with 1 pending.
    globalThis.fetch = vi.fn(async () => Response.json({ ok: true })) as unknown as typeof fetch;
    expect(await deleteCloudSave('camp-1')).toBe(true);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', pendingCount: 1 });

    // Deleting camp-2 clears the last pending/uncertain write -> immediately recomputes to synced.
    expect(await deleteCloudSave('camp-2')).toBe(true);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', pendingCount: 0, answered: true });
  });

  it('does not re-upload a deleted save or reused turn slot when restorePendingSyncFromLocal reads finish late', async () => {
    const origIdb = globalThis.indexedDB;
    const baseIdb = new IDBFactory();
    vi.stubGlobal('indexedDB', baseIdb);
    resetAutosaveStoreForTests();
    try {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-del-race', 'acc-A');

      await writeAutosave({
        campaign: 'camp-del-race',
        turn: 11,
        savedAt: '2026-12-13T12:11:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":11}',
      });
      globalThis.localStorage.setItem('legatum.autosave.skipped.v1', JSON.stringify(['camp-del-race:11']));
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-del-race': {
            accountId: 'acc-A',
            turn: 11,
            savedAt: '2026-12-13T12:11:00.000Z',
            rewind: false,
            baseRevision: 1,
            uncertainTurn: 11,
            uncertainSavedAt: '2026-12-13T12:11:00.000Z',
            uncertainRewind: false,
            uncertainBaseRevision: 1,
          },
        }),
      );

      // Pause the 3rd IndexedDB open (readAutosaveRecord for camp-del-race:11 after listAutosaves and listNewestTurns).
      let openCount = 0;
      let releaseRead!: () => void;
      let readPaused = false;
      const wrappedIdb = {
        open(name: string, version?: number) {
          openCount++;
          const req = baseIdb.open(name, version);
          if (openCount === 3) {
            const proxy = new Proxy(req, {
              set(target, prop, value, receiver) {
                if (prop === 'onsuccess' && typeof value === 'function') {
                  return Reflect.set(
                    target,
                    prop,
                    (ev: Event) => {
                      readPaused = true;
                      releaseRead = () => (value as (e: Event) => void).call(target, ev);
                    },
                    receiver,
                  );
                }
                return Reflect.set(target, prop, value, receiver);
              },
            });
            return proxy;
          }
          return req;
        },
      } as unknown as IDBFactory;
      vi.stubGlobal('indexedDB', wrappedIdb);

      const puts: string[] = [];
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (init?.method === 'PUT') {
          puts.push(url);
          return Response.json({
            save: { campaignId: 'camp-del-race', revision: 2, turn: 11, savedAt: '2026-12-13T12:11:00.000Z', label: 'A', rulesVersion: 148, sizeBytes: 12, updatedAt: 2 },
          });
        }
        if (init?.method === 'DELETE') {
          return Response.json({ ok: true });
        }
        return Response.json({ saves: [] });
      }) as unknown as typeof fetch;

      const refreshing = refreshCloudSaves();
      await vi.waitFor(() => expect(readPaused).toBe(true));

      // Delete succeeds while the IDB read for the uncertain write is paused.
      expect(await deleteCloudSave('camp-del-race')).toBe(true);
      expect(getCampaignOwner('camp-del-race')).toBeNull();
      expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();

      // Resume the deferred IDB read and finish refresh: no PUT may be issued.
      releaseRead();
      await refreshing;
      expect(puts).toEqual([]);
      expect(getAccountSnapshot()).toMatchObject({ pendingCount: 0, syncState: 'synced' });

      // Part 2: A visible reused campaign/turn slot whose turn/savedAt no longer matches the pending identity
      // must not be replayed as uncertain OR uploaded with turn 12's rewind flag and base revision.
      vi.stubGlobal('indexedDB', new IDBFactory());
      resetAutosaveStoreForTests();
      resetAccountStateForTest();
      setCampaignOwner('camp-reuse', 'acc-A');
      await writeAutosave({
        campaign: 'camp-reuse',
        turn: 11,
        savedAt: '2026-12-13T12:11:55.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":11,"reused":true}',
      });
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-reuse': {
            accountId: 'acc-A',
            turn: 12,
            savedAt: '2026-12-13T12:12:00.000Z',
            rewind: true,
            baseRevision: 1,
            uncertainTurn: 11,
            uncertainSavedAt: '2026-12-13T12:11:00.000Z',
            uncertainRewind: false,
            uncertainBaseRevision: 1,
          },
        }),
      );
      await refreshCloudSaves();
      expect(puts).toEqual([]);
      expect(getAccountSnapshot().syncState).toBe('offline');
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  it('preserves a distinct persisted successor and rewind intent across a failed-then-successful orphan uncertain replay', async () => {
    const origIdb = globalThis.indexedDB;
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    try {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-orphan-succ', 'acc-A');

      // Seed orphan uncertain turn 11 (skipped from newest/list so it loads only into uncertainWrites),
      // while pendingSync records a separate persisted rewind successor (turn 12, rewind: true).
      await writeAutosave({
        campaign: 'camp-orphan-succ',
        turn: 11,
        savedAt: '2026-12-13T12:11:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":11,"old":true}',
      });
      globalThis.localStorage.setItem('legatum.autosave.skipped.v1', JSON.stringify(['camp-orphan-succ:11']));
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-orphan-succ': {
            accountId: 'acc-A',
            turn: 12,
            savedAt: '2026-12-13T12:12:00.000Z',
            rewind: true,
            baseRevision: 1,
            uncertainTurn: 11,
            uncertainSavedAt: '2026-12-13T12:11:00.000Z',
            uncertainRewind: false,
            uncertainBaseRevision: 1,
          },
        }),
      );

      let failPut = true;
      let putCount = 0;
      let serverSave: Record<string, unknown> | null = null;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        if (String(input).endsWith('/v1/saves/camp-orphan-succ') && init?.method === 'PUT') {
          putCount++;
          if (failPut) return new Response('busy', { status: 503 });
          serverSave = {
            campaignId: 'camp-orphan-succ',
            revision: 2,
            turn: 11,
            savedAt: '2026-12-13T12:11:00.000Z',
            label: 'A',
            rulesVersion: 148,
            sizeBytes: 24,
            updatedAt: 2,
          };
          return Response.json({ save: serverSave });
        }
        return Response.json({ saves: serverSave ? [serverSave] : [] });
      }) as unknown as typeof fetch;

      // First replay fails (503) — orphan must NOT be promoted into pendingUploads to wipe the successor later.
      await refreshCloudSaves();
      expect(putCount).toBe(1);
      expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', pendingCount: 1 });

      // Without resetting state, retry succeeds: clears only the reconciled uncertainty fields, preserving turn 12 rewind.
      failPut = false;
      await retryPendingUploads();
      expect(putCount).toBe(2);
      const persisted = JSON.parse(globalThis.localStorage.getItem('legatum.pendingSync.v1') ?? '{}') as Record<string, Record<string, unknown>>;
      expect(persisted['camp-orphan-succ']).toEqual({
        accountId: 'acc-A',
        turn: 12,
        savedAt: '2026-12-13T12:12:00.000Z',
        rewind: true,
        baseRevision: 1,
      });
      expect(getAccountSnapshot().syncState).toBe('offline');

      // Same-turn different savedAt must also NOT be cleared by an older orphan at the same turn,
      // even when the full refresh GET returns the just-acknowledged 12:11:00 turn-11 save.
      resetAccountStateForTest();
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-orphan-succ': {
            accountId: 'acc-A',
            turn: 11,
            savedAt: '2026-12-13T12:11:45.000Z',
            rewind: false,
            baseRevision: 1,
            uncertainTurn: 11,
            uncertainSavedAt: '2026-12-13T12:11:00.000Z',
            uncertainRewind: false,
            uncertainBaseRevision: 1,
          },
        }),
      );
      await refreshCloudSaves();
      const persistedSameTurn = JSON.parse(globalThis.localStorage.getItem('legatum.pendingSync.v1') ?? '{}') as Record<string, Record<string, unknown>>;
      expect(persistedSameTurn['camp-orphan-succ']).toEqual({
        accountId: 'acc-A',
        turn: 11,
        savedAt: '2026-12-13T12:11:45.000Z',
        rewind: false,
        baseRevision: 1,
      });
      expect(getAccountSnapshot().syncState).toBe('offline');

      // Kept-game cleanup must also NOT drop a compacted kept turn at the same turn with a different savedAt.
      vi.stubGlobal('indexedDB', new IDBFactory());
      resetAutosaveStoreForTests();
      resetAccountStateForTest();
      setCampaignOwner('camp-kept-same', 'acc-A');
      setCampaignOwner('camp-other', 'acc-A');
      await writeAutosave({
        campaign: 'camp-kept-same',
        turn: 11,
        savedAt: '2026-12-13T12:11:45.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":11,"successor":true}',
      }, unsentTurn);
      await writeAutosave({
        campaign: 'camp-other',
        turn: 1,
        savedAt: '2026-12-13T12:12:00.000Z',
        label: 'B',
        faction: 'Carthage',
        text: '{"turn":1}',
      }, unsentTurn);
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-kept-same': {
            accountId: 'acc-A',
            turn: 11,
            savedAt: '2026-12-13T12:11:45.000Z',
            rewind: false,
            baseRevision: 1,
          },
        }),
      );
      globalThis.fetch = vi.fn(async (_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === 'PUT') return new Response('busy', { status: 503 });
        return Response.json({
          saves: [{
            campaignId: 'camp-kept-same',
            revision: 2,
            turn: 11,
            savedAt: '2026-12-13T12:11:00.000Z',
            label: 'A',
            rulesVersion: 148,
            sizeBytes: 24,
            updatedAt: 2,
          }],
        });
      }) as unknown as typeof fetch;
      await refreshCloudSaves();
      expect((await listCampaignTurns('camp-kept-same')).map((t) => t.savedAt)).toEqual(['2026-12-13T12:11:45.000Z']);
      const keptPending = JSON.parse(globalThis.localStorage.getItem('legatum.pendingSync.v1') ?? '{}') as Record<string, Record<string, unknown>>;
      expect(keptPending['camp-kept-same']).toMatchObject({
        accountId: 'acc-A',
        turn: 11,
        savedAt: '2026-12-13T12:11:45.000Z',
      });
      expect(getAccountSnapshot().syncState).toBe('offline');
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  it('settles syncState when the final queued uploadChain task skips work after retryPendingUploads or 409 deleted', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );

    // Case 1: PUT in flight + retryPendingUploads queued -> PUT succeeds -> retry finds maps empty -> must settle to synced.
    resetAccountStateForTest();
    setCampaignOwner('camp-drain-1', 'acc-A');
    let resolvePut1!: (r: Response) => void;
    let put1Started = false;
    globalThis.fetch = vi.fn(() => {
      put1Started = true;
      return new Promise<Response>((r) => { resolvePut1 = r; });
    }) as unknown as typeof fetch;

    const uploading1 = uploadCloudSave({
      campaign: 'camp-drain-1',
      turn: 4,
      savedAt: '2026-12-13T12:04:00.000Z',
      label: 'A',
      text: '{"turn":4}',
    });
    await vi.waitFor(() => expect(put1Started).toBe(true));
    const retrying = retryPendingUploads();
    resolvePut1(Response.json({
      save: { campaignId: 'camp-drain-1', revision: 1, turn: 4, savedAt: '2026-12-13T12:04:00.000Z', label: 'A', rulesVersion: 148, sizeBytes: 12, updatedAt: 1 },
    }));
    await Promise.all([uploading1, retrying]);
    expect(getAccountSnapshot()).toMatchObject({ pendingCount: 0, syncState: 'synced' });

    // Case 2: PUT1 in flight + successor PUT2 queued -> PUT1 gets 409 deleted (clears PUT2) -> must settle to synced.
    resetAccountStateForTest();
    setCampaignOwner('camp-drain-2', 'acc-A');
    let resolvePut2!: (r: Response) => void;
    let put2Started = false;
    globalThis.fetch = vi.fn(() => {
      put2Started = true;
      return new Promise<Response>((r) => { resolvePut2 = r; });
    }) as unknown as typeof fetch;

    const first = uploadCloudSave({
      campaign: 'camp-drain-2',
      turn: 5,
      savedAt: '2026-12-13T12:05:00.000Z',
      label: 'A',
      text: '{"turn":5}',
    });
    await vi.waitFor(() => expect(put2Started).toBe(true));
    const successor = uploadCloudSave({
      campaign: 'camp-drain-2',
      turn: 6,
      savedAt: '2026-12-13T12:06:00.000Z',
      label: 'A',
      text: '{"turn":6}',
    });
    resolvePut2(Response.json({ reason: 'deleted' }, { status: 409 }));
    await Promise.all([first, successor]);
    expect(getAccountSnapshot()).toMatchObject({ pendingCount: 0, syncState: 'synced' });
  });

  it('reconciles late GET responses so they never override a newer completed PUT or DELETE', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );

    // Case 1: GET starts -> PUT completes -> old empty GET returns.
    resetAccountStateForTest();
    setCampaignOwner('camp-put-late', 'acc-A');
    const savedPut = {
      campaignId: 'camp-put-late',
      revision: 1,
      turn: 4,
      savedAt: '2026-12-13T12:04:00.000Z',
      label: 'A',
      rulesVersion: 148,
      sizeBytes: 12,
      updatedAt: 10,
    };
    let resolveGet1!: (r: Response) => void;
    let get1Started = false;
    globalThis.fetch = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'PUT' && String(input).endsWith('/v1/saves/camp-put-late')) {
        return Promise.resolve(Response.json({ save: savedPut }));
      }
      get1Started = true;
      return new Promise<Response>((r) => { resolveGet1 = r; });
    }) as unknown as typeof fetch;

    const refresh1 = refreshCloudSaves();
    await vi.waitFor(() => expect(get1Started).toBe(true));
    expect(await uploadCloudSave({
      campaign: 'camp-put-late',
      turn: 4,
      savedAt: '2026-12-13T12:04:00.000Z',
      label: 'A',
      text: '{"turn":4}',
    })).toBe(true);
    expect(getAccountSnapshot().cloudSaves.map((s) => s.campaignId)).toEqual(['camp-put-late']);

    resolveGet1(Response.json({ saves: [] }));
    const savesAfterPut = await refresh1;
    expect(savesAfterPut?.map((s) => s.campaignId)).toEqual(['camp-put-late']);
    expect(getAccountSnapshot().cloudSaves.map((s) => s.campaignId)).toEqual(['camp-put-late']);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', loadingSaves: false });

    // Case 2: GET starts -> DELETE completes -> pre-delete GET returns.
    resetAccountStateForTest();
    setCampaignOwner('camp-del-late', 'acc-A');
    const savedDel = {
      campaignId: 'camp-del-late',
      revision: 1,
      turn: 7,
      savedAt: '2026-12-13T12:07:00.000Z',
      label: 'A',
      rulesVersion: 148,
      sizeBytes: 12,
      updatedAt: 20,
    };
    let getCall = 0;
    let resolveGet2!: (r: Response) => void;
    let get2Started = false;
    globalThis.fetch = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE' && String(input).endsWith('/v1/saves/camp-del-late')) {
        return Promise.resolve(Response.json({ ok: true }));
      }
      getCall++;
      if (getCall === 1) return Promise.resolve(Response.json({ saves: [savedDel] }));
      get2Started = true;
      return new Promise<Response>((r) => { resolveGet2 = r; });
    }) as unknown as typeof fetch;

    await refreshCloudSaves();
    expect(getAccountSnapshot().cloudSaves.map((s) => s.campaignId)).toEqual(['camp-del-late']);

    const refresh2 = refreshCloudSaves();
    await vi.waitFor(() => expect(get2Started).toBe(true));
    expect(await deleteCloudSave('camp-del-late')).toBe(true);
    expect(getAccountSnapshot().cloudSaves).toEqual([]);

    resolveGet2(Response.json({ saves: [savedDel] }));
    const savesAfterDel = await refresh2;
    expect(savesAfterDel).toEqual([]);
    expect(getAccountSnapshot().cloudSaves).toEqual([]);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', loadingSaves: false });
  });

  it('does not repopulate the next session queue or pendingSync when switching accounts during a deferred digest', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'a'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-digest', 'acc-A');

    let resolveDigest!: (buf: ArrayBuffer) => void;
    let digestStarted = false;
    const digestSpy = vi.spyOn(globalThis.crypto.subtle, 'digest').mockImplementation(() => {
      digestStarted = true;
      return new Promise<ArrayBuffer>((r) => { resolveDigest = r; });
    });

    try {
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        const url = String(input);
        if (url.endsWith('/v1/saves/camp-digest') && init?.method === 'PUT') {
          return new Response('busy', { status: 503 });
        }
        if (url.endsWith('/v1/auth/sign-out')) return Response.json({ ok: true });
        if (url.endsWith('/v1/auth/verify-code')) {
          return Response.json({ token: 'b'.repeat(64), account: { id: 'acc-B', email: 'b@example.com' } });
        }
        return Response.json({ saves: [] });
      }) as unknown as typeof fetch;

      const failedUpload = uploadCloudSave({
        campaign: 'camp-digest',
        turn: 5,
        savedAt: '2026-12-13T12:05:00.000Z',
        label: 'A',
        text: '{"turn":5}',
      });
      await vi.waitFor(() => expect(digestStarted).toBe(true));

      // Switch accounts while SHA-256 hashing is still pending, and clear old marker to prove stale continuation won't rewrite it.
      await signOut();
      globalThis.localStorage.removeItem('legatum.pendingSync.v1');
      const verified = await verifySignInCode('b@example.com', '123456');
      expect(verified.ok).toBe(true);
      await vi.waitFor(() => expect(getAccountSnapshot().syncState).toBe('synced'));

      // Now resolve the deferred digest from Account A's failed upload.
      resolveDigest(new Uint8Array(32).buffer);
      expect(await failedUpload).toBe(false);

      expect(getAccountSession()?.account.id).toBe('acc-B');
      expect(getAccountSnapshot()).toMatchObject({ pendingCount: 0, syncState: 'synced' });
      expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();
    } finally {
      digestSpy.mockRestore();
    }
  });

  it('updates answered connectivity on failed DELETE outcomes in both directions while keeping pending work and 409 refresh', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-conn', 'acc-A');

    // Direction 1: network-failed PUT (answered: false -> Offline), then HTTP 503 DELETE (answered: true -> Could not sync).
    globalThis.fetch = vi.fn(async () => { throw new TypeError('Failed to fetch'); }) as unknown as typeof fetch;
    expect(await uploadCloudSave({
      campaign: 'camp-conn',
      turn: 3,
      savedAt: '2026-12-13T12:03:00.000Z',
      label: 'A',
      text: '{"turn":3}',
    })).toBe(false);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', answered: false, pendingCount: 1 });
    expect(shownSync(getAccountSnapshot())).toBe('offline');

    globalThis.fetch = vi.fn(async () => new Response('busy', { status: 503 })) as unknown as typeof fetch;
    expect(await deleteCloudSave('camp-conn')).toBe(false);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', answered: true, pendingCount: 1 });
    expect(shownSync(getAccountSnapshot())).toBe('unsent');

    // Direction 2: from answered: true (HTTP failure), transport-failed DELETE sets answered: false -> Offline, retaining pending work.
    globalThis.fetch = vi.fn(async () => { throw new TypeError('Failed to fetch'); }) as unknown as typeof fetch;
    expect(await deleteCloudSave('camp-conn')).toBe(false);
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', answered: false, pendingCount: 1 });
    expect(shownSync(getAccountSnapshot())).toBe('offline');

    // 409 DELETE marks answered: true, retains pending work, and triggers refreshCloudSaves.
    let getCount = 0;
    globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      if (init?.method === 'DELETE') return Response.json({ reason: 'conflict' }, { status: 409 });
      if (init?.method === 'PUT') return new Response('busy', { status: 503 });
      if (String(input).endsWith('/v1/saves')) {
        getCount++;
        return Response.json({ saves: [] });
      }
      return Response.json({});
    }) as unknown as typeof fetch;
    expect(await deleteCloudSave('camp-conn')).toBe(false);
    await vi.waitFor(() => expect(getCount).toBe(1));
    expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', answered: true, pendingCount: 1 });
  });

  it('carries evicted predecessor proof for a same-turn successor at another savedAt through retry and settles', async () => {
    const origIdb = globalThis.indexedDB;
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    try {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-same-turn-evict', 'acc-A');

      // Turn 10 committed at revision 1.
      globalThis.fetch = vi.fn(async () =>
        Response.json({
          save: {
            campaignId: 'camp-same-turn-evict',
            revision: 1,
            turn: 10,
            savedAt: '2026-12-13T12:10:00.000Z',
            label: 'A',
            rulesVersion: 148,
            sizeBytes: 20,
            updatedAt: 1,
          },
        }),
      ) as unknown as typeof fetch;
      expect(await uploadCloudSave({
        campaign: 'camp-same-turn-evict',
        turn: 10,
        savedAt: '2026-12-13T12:10:00.000Z',
        label: 'A',
        text: '{"turn":10}',
      })).toBe(true);

      // Turn 11 A commits on the server at revision 2 from base 1, but its reply is lost.
      const textA = '{"turn":11,"variant":"A"}';
      const draftA = {
        campaign: 'camp-same-turn-evict',
        turn: 11,
        savedAt: '2026-12-13T12:11:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: textA,
      };
      await writeAutosave(draftA);
      globalThis.fetch = vi.fn(async () => { throw new TypeError('reply lost after commit'); }) as unknown as typeof fetch;
      expect(await uploadCloudSave(draftA)).toBe(false);

      // Before reload, turn 11 B replaces the same IndexedDB slot at a new savedAt.
      const draftB = {
        campaign: 'camp-same-turn-evict',
        turn: 11,
        savedAt: '2026-12-13T12:11:45.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":11,"variant":"B"}',
      };
      await writeAutosave(draftB);
      expect(await uploadCloudSave(draftB)).toBe(false);

      // Reload: IDB only holds turn 11 B; pendingSync holds B with A's persisted hash.
      resetAccountStateForTest();
      const digestBuf = new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(textA)));
      const expectedHashA = Array.from(digestBuf, (b) => b.toString(16).padStart(2, '0')).join('');

      const attempts: Array<{ base: string | null; predHash: string | null }> = [];
      let failFirstRetry = true;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        if (String(input).endsWith('/v1/saves/camp-same-turn-evict') && init?.method === 'PUT') {
          const h = (init?.headers ?? {}) as Record<string, string>;
          const base = h['X-Save-Base-Revision'] ?? null;
          const predHash = h['X-Save-Predecessor-Hash'] ?? null;
          attempts.push({ base, predHash });
          if (failFirstRetry) {
            failFirstRetry = false;
            return new Response('busy', { status: 503 });
          }
          if (base === '1' && predHash === expectedHashA) {
            return Response.json({
              save: {
                campaignId: 'camp-same-turn-evict',
                revision: 3,
                turn: 11,
                savedAt: '2026-12-13T12:11:45.000Z',
                label: 'A',
                rulesVersion: 148,
                sizeBytes: 25,
                updatedAt: 3,
              },
            });
          }
          return Response.json({ reason: 'conflict' }, { status: 409 });
        }
        return Response.json({
          saves: [{
            campaignId: 'camp-same-turn-evict',
            revision: 2,
            turn: 11,
            savedAt: '2026-12-13T12:11:00.000Z',
            label: 'A',
            rulesVersion: 148,
            sizeBytes: 25,
            updatedAt: 2,
          }],
        });
      }) as unknown as typeof fetch;

      await refreshCloudSaves();
      expect(getAccountSnapshot()).toMatchObject({ syncState: 'offline', pendingCount: 1 });
      await retryPendingUploads();

      expect(attempts).toEqual([
        { base: '1', predHash: expectedHashA },
        { base: '1', predHash: expectedHashA },
      ]);
      expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', pendingCount: 0 });
      expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  it('keeps the re-imported rev-1 row when a late pre-delete GET returns obsolete rev-8', async () => {
    const origIdb = globalThis.indexedDB;
    vi.stubGlobal('indexedDB', new IDBFactory());
    resetAutosaveStoreForTests();
    try {
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-reimport', 'acc-A');

      const oldRev8 = {
        campaignId: 'camp-reimport',
        revision: 8,
        turn: 20,
        savedAt: '2026-12-13T12:20:00.000Z',
        label: 'A',
        rulesVersion: 148,
        sizeBytes: 30,
        updatedAt: 80,
      };
      const newRev1 = {
        campaignId: 'camp-reimport',
        revision: 1,
        turn: 18,
        savedAt: '2026-12-13T12:18:00.000Z',
        label: 'A',
        rulesVersion: 148,
        sizeBytes: 28,
        updatedAt: 90,
      };

      let getCall = 0;
      let resolveLateGet!: (r: Response) => void;
      let lateGetStarted = false;
      globalThis.fetch = vi.fn((input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === 'DELETE' && String(input).endsWith('/v1/saves/camp-reimport')) {
          return Promise.resolve(Response.json({ ok: true }));
        }
        if (init?.method === 'PUT' && String(input).endsWith('/v1/saves/camp-reimport')) {
          return Promise.resolve(Response.json({ save: newRev1 }));
        }
        getCall++;
        if (getCall === 1) return Promise.resolve(Response.json({ saves: [oldRev8] }));
        lateGetStarted = true;
        return new Promise<Response>((r) => { resolveLateGet = r; });
      }) as unknown as typeof fetch;

      await refreshCloudSaves();
      expect(getAccountSnapshot().cloudSaves).toEqual([oldRev8]);

      // Start GET while server still holds rev 8, then DELETE C and explicitly re-import C at rev 1 before GET resolves.
      const refreshing = refreshCloudSaves();
      await vi.waitFor(() => expect(lateGetStarted).toBe(true));

      expect(await deleteCloudSave('camp-reimport')).toBe(true);
      expect(await importLocalSaveToAccount({
        id: 'camp-reimport:18',
        campaign: 'camp-reimport',
        turn: 18,
        savedAt: '2026-12-13T12:18:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":18}',
      })).toBe(true);
      expect(getAccountSnapshot().cloudSaves).toEqual([newRev1]);

      // Seed a compacted kept turn at turn 19 before the late GET resolves: if obsolete turn-20 rev-8
      // were published before settleKeptGames/pruning, turn 19 would be falsely dropped.
      setCampaignOwner('camp-active', 'acc-A');
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-reimport': {
            accountId: 'acc-A',
            turn: 19,
            savedAt: '2026-12-13T12:19:00.000Z',
            rewind: false,
            baseRevision: 1,
          },
        }),
      );
      await writeAutosave({
        campaign: 'camp-reimport',
        turn: 19,
        savedAt: '2026-12-13T12:19:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":19}',
      }, unsentTurn);
      await writeAutosave({
        campaign: 'camp-active',
        turn: 1,
        savedAt: '2026-12-13T12:21:00.000Z',
        label: 'B',
        faction: 'Carthage',
        text: '{"turn":1}',
      }, unsentTurn);

      // Observe every snapshot update after re-import: obsolete rev-8 must never reappear even transiently before pruning.
      const seenRevs: Array<number | undefined> = [];
      const unsub = subscribeAccount(() => {
        const entry = getAccountSnapshot().cloudSaves.find((s) => s.campaignId === 'camp-reimport');
        if (entry) seenRevs.push(entry.revision);
      });
      try {
        resolveLateGet(Response.json({ saves: [oldRev8] }));
        const returned = await refreshing;
        expect(returned).toEqual([newRev1]);
        expect(getAccountSnapshot().cloudSaves).toEqual([newRev1]);
        expect(seenRevs).not.toContain(8);
        expect(seenRevs.every((r) => r === 1)).toBe(true);
        expect((await listCampaignTurns('camp-reimport')).map((t) => t.turn)).toEqual([19]);
      } finally {
        unsub();
      }
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  it('does not drop a live upload or report false Synced when persisting pendingSync throws QuotaExceededError', async () => {
    globalThis.localStorage.setItem(
      'legatum.account.v1',
      JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
    );
    resetAccountStateForTest();
    setCampaignOwner('camp-quota', 'acc-A');
    setCampaignOwner('camp-quota-ok', 'acc-A');
    expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();

    const origSetItem = globalThis.localStorage.setItem.bind(globalThis.localStorage);
    const setItemSpy = vi.spyOn(globalThis.localStorage, 'setItem').mockImplementation((key: string, value: string) => {
      if (key === 'legatum.pendingSync.v1') {
        throw new DOMException('Quota exceeded', 'QuotaExceededError');
      }
      origSetItem(key, value);
    });

    try {
      // Sub-case 1: Network fails -> live draft must attempt PUT, remain pending/retryable, and never settle to synced.
      let failPut = true;
      let putCount = 0;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        if (String(input).endsWith('/v1/saves/camp-quota') && init?.method === 'PUT') {
          putCount++;
          if (failPut) return new Response('busy', { status: 503 });
          return Response.json({
            save: {
              campaignId: 'camp-quota',
              revision: 1,
              turn: 5,
              savedAt: '2026-12-13T12:05:00.000Z',
              label: 'A',
              rulesVersion: 148,
              sizeBytes: 12,
              updatedAt: 1,
            },
          });
        }
        return Response.json({ saves: [] });
      }) as unknown as typeof fetch;

      expect(await uploadCloudSave({
        campaign: 'camp-quota',
        turn: 5,
        savedAt: '2026-12-13T12:05:00.000Z',
        label: 'A',
        text: '{"turn":5}',
      })).toBe(false);
      expect(putCount).toBe(1);
      expect(getAccountSnapshot()).toMatchObject({ pendingCount: 1, syncState: 'offline' });

      // Refresh while server is still failing retries the live draft and still never claims synced.
      await refreshCloudSaves();
      expect(putCount).toBe(2);
      expect(getAccountSnapshot()).toMatchObject({ pendingCount: 1, syncState: 'offline' });

      // Once server recovers, retry succeeds and settles to synced.
      failPut = false;
      await retryPendingUploads();
      expect(putCount).toBe(3);
      expect(getAccountSnapshot()).toMatchObject({ pendingCount: 0, syncState: 'synced' });

      // Sub-case 2: Network succeeds on the first try even when pendingSync persistence fails -> must send a real PUT.
      let okPuts = 0;
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        if (String(input).endsWith('/v1/saves/camp-quota-ok') && init?.method === 'PUT') {
          okPuts++;
          return Response.json({
            save: {
              campaignId: 'camp-quota-ok',
              revision: 1,
              turn: 2,
              savedAt: '2026-12-13T12:02:00.000Z',
              label: 'A',
              rulesVersion: 148,
              sizeBytes: 12,
              updatedAt: 2,
            },
          });
        }
        return Response.json({ saves: [] });
      }) as unknown as typeof fetch;

      expect(await uploadCloudSave({
        campaign: 'camp-quota-ok',
        turn: 2,
        savedAt: '2026-12-13T12:02:00.000Z',
        label: 'A',
        text: '{"turn":2}',
      })).toBe(true);
      expect(okPuts).toBe(1);
      expect(getAccountSnapshot()).toMatchObject({ pendingCount: 0, syncState: 'synced' });
    } finally {
      setItemSpy.mockRestore();
    }
  });

  it('syncAfterSignIn refuses reused local slots that do not match live pendingSync while still uploading intentional later unsent progress', async () => {
    const origIdb = globalThis.indexedDB;
    try {
      const pendingRewindEntry = {
        accountId: 'acc-A',
        turn: 12,
        savedAt: '2026-12-13T12:12:00.000Z',
        rewind: true,
        baseRevision: 1,
        uncertainTurn: 11,
        uncertainSavedAt: '2026-12-13T12:11:00.000Z',
        uncertainRewind: false,
        uncertainBaseRevision: 1,
      };

      // Case 1 & 2: Visible reused turn-11 slot with (a) empty GET list and (b) cloud turn 20 rev 1 with earlier savedAt.
      for (const cloudSaves of [
        [],
        [{
          campaignId: 'camp-reuse-signin',
          revision: 1,
          turn: 20,
          savedAt: '2026-12-13T12:10:00.000Z',
          label: 'A',
          rulesVersion: 148,
          sizeBytes: 24,
          updatedAt: 1,
        }],
      ]) {
        vi.stubGlobal('indexedDB', new IDBFactory());
        resetAutosaveStoreForTests();
        globalThis.localStorage.clear();
        globalThis.localStorage.setItem(
          'legatum.account.v1',
          JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
        );
        resetAccountStateForTest();
        setCampaignOwner('camp-reuse-signin', 'acc-A');
        await writeAutosave({
          campaign: 'camp-reuse-signin',
          turn: 11,
          savedAt: '2026-12-13T12:11:55.000Z',
          label: 'A',
          faction: 'Rome',
          text: '{"turn":11,"reused":true}',
        });
        globalThis.localStorage.setItem(
          'legatum.pendingSync.v1',
          JSON.stringify({ 'camp-reuse-signin': pendingRewindEntry }),
        );

        const puts: string[] = [];
        globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
          if (init?.method === 'PUT') {
            puts.push(String(input));
            return Response.json({
              save: {
                campaignId: 'camp-reuse-signin',
                revision: 2,
                turn: 11,
                savedAt: '2026-12-13T12:11:55.000Z',
                label: 'A',
                rulesVersion: 148,
                sizeBytes: 24,
                updatedAt: 2,
              },
            });
          }
          return Response.json({ saves: cloudSaves });
        }) as unknown as typeof fetch;

        await syncAfterSignIn();
        expect(puts).toEqual([]);
        const persisted = JSON.parse(globalThis.localStorage.getItem('legatum.pendingSync.v1') ?? '{}') as Record<string, unknown>;
        expect(persisted['camp-reuse-signin']).toEqual(pendingRewindEntry);
        expect(getAccountSnapshot().syncState).toBe('offline');
      }

      // Case 3: Intentional later unsent progress (turn 13 > pending turn 12 rewind) still uploads with rewind & baseRevision.
      vi.stubGlobal('indexedDB', new IDBFactory());
      resetAutosaveStoreForTests();
      globalThis.localStorage.clear();
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-later-signin', 'acc-A');
      await writeAutosave({
        campaign: 'camp-later-signin',
        turn: 13,
        savedAt: '2026-12-13T12:13:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":13,"afterRewind":true}',
      });
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-later-signin': {
            accountId: 'acc-A',
            turn: 12,
            savedAt: '2026-12-13T12:12:00.000Z',
            rewind: true,
            baseRevision: 1,
          },
        }),
      );

      let serverSave = {
        campaignId: 'camp-later-signin',
        revision: 1,
        turn: 20,
        savedAt: '2026-12-13T12:10:00.000Z',
        label: 'A',
        rulesVersion: 148,
        sizeBytes: 24,
        updatedAt: 1,
      };
      const putHeaders: Array<{ rewind: string | null; base: string | null }> = [];
      globalThis.fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
        if (String(input).endsWith('/v1/saves/camp-later-signin') && init?.method === 'PUT') {
          const h = (init?.headers ?? {}) as Record<string, string>;
          putHeaders.push({
            rewind: h['X-Save-Rewind'] ?? null,
            base: h['X-Save-Base-Revision'] ?? null,
          });
          serverSave = {
            campaignId: 'camp-later-signin',
            revision: 2,
            turn: 13,
            savedAt: '2026-12-13T12:13:00.000Z',
            label: 'A',
            rulesVersion: 148,
            sizeBytes: 30,
            updatedAt: 2,
          };
          return Response.json({ save: serverSave });
        }
        return Response.json({ saves: [serverSave] });
      }) as unknown as typeof fetch;

      await syncAfterSignIn();
      expect(putHeaders).toEqual([{ rewind: '1', base: '1' }]);
      expect(globalThis.localStorage.getItem('legatum.pendingSync.v1')).toBeNull();
      expect(getAccountSnapshot()).toMatchObject({ syncState: 'synced', pendingCount: 0 });
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });

  it('does not clear a newer cross-tab rewind marker when an older rewind upload is acknowledged', async () => {
    const origIdb = globalThis.indexedDB;
    try {
      // Sub-case 1: Direct turn-12 rewind PUT is in flight while another tab records a turn-10 rewind in pendingSync.
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-cross-tab', 'acc-A');

      let resolvePut!: (r: Response) => void;
      let putStarted = false;
      globalThis.fetch = vi.fn((_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === 'PUT') {
          putStarted = true;
          return new Promise<Response>((r) => { resolvePut = r; });
        }
        return Promise.resolve(Response.json({ saves: [] }));
      }) as unknown as typeof fetch;

      const uploadPromise = uploadCloudSave(
        {
          campaign: 'camp-cross-tab',
          turn: 12,
          savedAt: '2026-12-13T12:12:00.000Z',
          label: 'A',
          faction: 'Rome',
          text: '{"turn":12}',
        },
        { rewind: true },
      );
      await vi.waitFor(() => expect(putStarted).toBe(true));

      // Another tab records a newer turn-10 rewind for the same account & campaign while offline.
      const otherTabMarker = {
        accountId: 'acc-A',
        turn: 10,
        savedAt: '2026-12-13T12:10:00.000Z',
        rewind: true,
        baseRevision: 1,
      };
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({ 'camp-cross-tab': otherTabMarker }),
      );

      // Acknowledge the older turn-12 rewind PUT.
      resolvePut(Response.json({
        save: {
          campaignId: 'camp-cross-tab',
          revision: 2,
          turn: 12,
          savedAt: '2026-12-13T12:12:00.000Z',
          label: 'A',
          rulesVersion: 148,
          sizeBytes: 12,
          updatedAt: 2,
        },
      }));
      expect(await uploadPromise).toBe(true);

      const persisted = JSON.parse(globalThis.localStorage.getItem('legatum.pendingSync.v1') ?? '{}') as Record<string, unknown>;
      expect(persisted['camp-cross-tab']).toEqual(otherTabMarker);
      expect(getAccountSnapshot().syncState).toBe('offline');

      // Sub-case 2: Restored later turn-13 upload (selected to supersede persisted turn-12 rewind) also must not
      // clear a turn-10 rewind written by another tab while the turn-13 PUT is in flight.
      vi.stubGlobal('indexedDB', new IDBFactory());
      resetAutosaveStoreForTests();
      globalThis.localStorage.clear();
      globalThis.localStorage.setItem(
        'legatum.account.v1',
        JSON.stringify({ token: 'd'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } }),
      );
      resetAccountStateForTest();
      setCampaignOwner('camp-cross-tab-restore', 'acc-A');
      await writeAutosave({
        campaign: 'camp-cross-tab-restore',
        turn: 13,
        savedAt: '2026-12-13T12:13:00.000Z',
        label: 'A',
        faction: 'Rome',
        text: '{"turn":13}',
      });
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({
          'camp-cross-tab-restore': {
            accountId: 'acc-A',
            turn: 12,
            savedAt: '2026-12-13T12:12:00.000Z',
            rewind: true,
            baseRevision: 1,
          },
        }),
      );

      let resolveRestoredPut!: (r: Response) => void;
      let restoredPutStarted = false;
      const serverTurn13 = {
        campaignId: 'camp-cross-tab-restore',
        revision: 2,
        turn: 13,
        savedAt: '2026-12-13T12:13:00.000Z',
        label: 'A',
        rulesVersion: 148,
        sizeBytes: 12,
        updatedAt: 2,
      };
      globalThis.fetch = vi.fn((_input: RequestInfo | URL, init?: RequestInit) => {
        if (init?.method === 'PUT') {
          restoredPutStarted = true;
          return new Promise<Response>((r) => { resolveRestoredPut = r; });
        }
        return Promise.resolve(Response.json({ saves: [serverTurn13] }));
      }) as unknown as typeof fetch;

      const refreshing = refreshCloudSaves();
      await vi.waitFor(() => expect(restoredPutStarted).toBe(true));

      const otherTabRestoreMarker = {
        accountId: 'acc-A',
        turn: 10,
        savedAt: '2026-12-13T12:10:00.000Z',
        rewind: true,
        baseRevision: 1,
      };
      globalThis.localStorage.setItem(
        'legatum.pendingSync.v1',
        JSON.stringify({ 'camp-cross-tab-restore': otherTabRestoreMarker }),
      );

      resolveRestoredPut(Response.json({ save: serverTurn13 }));
      await refreshing;

      const persistedAfterRestore = JSON.parse(globalThis.localStorage.getItem('legatum.pendingSync.v1') ?? '{}') as Record<string, unknown>;
      expect(persistedAfterRestore['camp-cross-tab-restore']).toEqual(otherTabRestoreMarker);
      expect(getAccountSnapshot().syncState).toBe('offline');
    } finally {
      Object.defineProperty(globalThis, 'indexedDB', { value: origIdb, configurable: true, writable: true });
    }
  });
});
