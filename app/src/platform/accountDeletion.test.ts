// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

const session = (id: string) => JSON.stringify({ token: 'test-token', account: { id, email: 'player@example.invalid' } });
const request = vi.fn<typeof fetch>();
const reply = (status: number) => Response.json({ saves: [] }, { status });

async function reload() {
  vi.resetModules();
  const store = await import('./accounts');
  store.setAccountsUrlForTest('https://account.invalid');
  return store;
}

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  localStorage.setItem('legatum.account.v1', session('one'));
  vi.stubGlobal('fetch', request.mockReset().mockResolvedValue(reply(401)));
});
afterEach(() => { vi.unstubAllGlobals(); });

it.each([200, 401])('reload during DELETE then list %i, even after an intervening successful list', async status => {
  const store = await reload();
  request.mockImplementationOnce(() => new Promise<Response>(() => {})).mockResolvedValueOnce(reply(200));
  void store.deleteAccount();
  await store.refreshCloudSaves();
  const reopened = await reload();
  expect(reopened.getAccountSnapshot().deletion?.kind).toBe('uncertain');
  request.mockResolvedValueOnce(reply(status));
  await reopened.refreshCloudSaves();
  expect((await reload()).getAccountSnapshot().deletion?.kind).toBe(status === 401 ? 'notice' : undefined);
  expect(request.mock.calls.map(([, init]) => init?.method ?? 'GET')).toEqual(['DELETE', 'GET', 'GET']);
});

it.each([false, true])('a definite refusal restores earlier doubt (%s)', async earlier => {
  const store = await reload();
  if (earlier) {
    request.mockRejectedValueOnce(new TypeError('network'));
    await store.deleteAccount();
  }
  request.mockResolvedValueOnce(reply(403));
  await store.deleteAccount();
  expect((await reload()).getAccountSnapshot().deletion?.kind).toBe(earlier ? 'uncertain' : undefined);
});

it.each(['list', 'upload', 'download', 'remove', 'delete'])('closed Account remembers a %s 401 across reloads', async path => {
  const store = await reload();
  store.setCampaignOwner('game', 'one');
  request.mockResolvedValueOnce(reply(500));
  await store.deleteAccount();
  const next = await reload();
  switch (path) {
    case 'list': await next.refreshCloudSaves(); break;
    case 'upload': await next.uploadCloudSave({ campaign: 'game', turn: 1, savedAt: '2026-12-01T00:00:00Z', faction: 'Rome', label: 'Player', text: '{}' }); break;
    case 'download': await next.downloadCloudSave('game'); break;
    case 'remove': await next.deleteCloudSave('game'); break;
    case 'delete': await next.deleteAccount(); break;
  }
  expect(next.getAccountSession()).toBeNull();
  const again = await reload();
  expect(again.getCampaignOwner('game')).toBe('one');
  expect(again.getAccountSnapshot().deletion?.kind).toBe('notice');
  await again.signOut();
  expect((await reload()).getAccountSnapshot().deletion).toBeUndefined();
});

it.each([false, true])('another tab signs out or changes account (switch=%s)', async change => {
  const store = await reload();
  request.mockResolvedValueOnce(reply(500));
  await store.deleteAccount();
  if (change) localStorage.setItem('legatum.account.v1', session('two'));
  else localStorage.removeItem('legatum.account.v1');
  expect((await reload()).getAccountSnapshot().deletion).toBeUndefined();
});

it.each([false, true])('late confirmation clears only its own notice (switch=%s)', async change => {
  const store = await reload();
  store.setCampaignOwner('game', 'one');
  let finish!: (response: Response) => void;
  request.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  const pending = store.deleteAccount();
  await store.refreshCloudSaves();
  expect(store.getAccountSnapshot().deletion?.kind).toBe('notice');
  expect(store.getCampaignOwner('game')).toBe('one');
  if (change) {
    request.mockResolvedValueOnce(Response.json(JSON.parse(session('two')))).mockResolvedValueOnce(reply(200));
    await store.verifySignInCode('player@example.invalid', '123456');
    expect(store.getAccountSnapshot().deletion).toBeUndefined();
    request.mockResolvedValue(reply(500));
    await store.deleteAccount();
  }
  finish(reply(200));
  await pending;
  expect(store.getCampaignOwner('game')).toBeNull();
  expect((await reload()).getAccountSnapshot().deletion?.id).toBe(change ? 'two' : undefined);
});

it('keeps doubt in memory with blocked storage', async () => {
  vi.stubGlobal('sessionStorage', undefined);
  const store = await reload();
  request.mockRejectedValueOnce(new TypeError('network'));
  await store.deleteAccount();
  await store.refreshCloudSaves();
  expect(store.getAccountSnapshot().deletion?.kind).toBe('notice');
});

it('a malformed list cannot settle a deletion after reload', async () => {
  const store = await reload();
  request.mockRejectedValueOnce(new Error('offline'));
  await store.deleteAccount();
  const reopened = await reload();
  request.mockResolvedValueOnce(Response.json({}));
  await reopened.refreshCloudSaves();
  expect(reopened.getAccountSnapshot().lastList).toBe('refused');
  expect((await reload()).getAccountSnapshot().deletion?.kind).toBe('uncertain');
});

it.each([
  [401, false], [401, true],
  [403, false], [403, true],
] as const)('a late %i after a list 401 preserves only earlier doubt (%s)', async (status, earlier) => {
  const store = await reload();
  if (earlier) {
    request.mockRejectedValueOnce(new Error('offline'));
    await store.deleteAccount();
  }
  let finish!: (response: Response) => void;
  request.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  const pending = store.deleteAccount();
  await store.refreshCloudSaves();
  expect(store.getAccountSnapshot().deletion?.kind).toBe('notice');
  finish(reply(status));
  await pending;
  expect(store.getAccountSnapshot().deletion?.kind).toBe(earlier ? 'notice' : undefined);
  expect((await reload()).getAccountSnapshot().deletion?.kind).toBe(earlier ? 'notice' : undefined);
});

it.each([200, 401, 403])('a late %i leaves a later sign-in’s notice intact even for the same account', async status => {
  const store = await reload();
  let finish!: (response: Response) => void;
  request.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  const pending = store.deleteAccount();
  await store.refreshCloudSaves();
  request.mockResolvedValueOnce(Response.json(JSON.parse(session('one')))).mockResolvedValueOnce(reply(200));
  await store.verifySignInCode('player@example.invalid', '123456');
  await vi.waitFor(() => expect(store.getAccountSnapshot().lastList).toBe('loaded'));
  request.mockRejectedValueOnce(new Error('offline'));
  await store.deleteAccount();
  await store.refreshCloudSaves();
  const notice = store.getAccountSnapshot().deletion;
  expect(notice?.kind).toBe('notice');
  finish(reply(status));
  await pending;
  expect(store.getAccountSnapshot().deletion).toBe(notice);
  expect((await reload()).getAccountSnapshot().deletion?.kind).toBe('notice');
});
