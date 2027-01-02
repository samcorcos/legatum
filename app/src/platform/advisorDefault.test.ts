// @vitest-environment happy-dom
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import {
  getAccountSession, getAccountSnapshot, refreshAccount, refreshCloudSaves, resetAccountStateForTest,
  saveAdvisorDefault, setAccountsUrlForTest, signOut, verifySignInCode,
} from './accounts';

const key = 'legatum.account.v1';
const base = 'https://account.invalid';
const request = vi.fn<typeof fetch>();
const record = (id: string, advisorEnabled?: boolean) => ({
  token: 'test-' + id, account: { id, email: id + '@example.invalid', advisorEnabled },
});
function otherTab(id: string, enabled?: boolean) {
  localStorage.setItem(key, JSON.stringify(record(id, enabled)));
  window.dispatchEvent(new StorageEvent('storage', { key }));
}

beforeEach(() => {
  localStorage.clear();
  setAccountsUrlForTest(base);
  resetAccountStateForTest();
  vi.stubGlobal('fetch', request.mockReset());
});
afterEach(() => {
  vi.unstubAllGlobals();
  setAccountsUrlForTest(null);
});

it('gets the default on sign-in, keeps it offline and forgets it on sign-out', async () => {
  request.mockResolvedValueOnce(Response.json(record('a', false))).mockImplementation(async () => Response.json({ saves: [] }));
  expect((await verifySignInCode('a@example.invalid', '123456')).ok).toBe(true);
  expect(getAccountSnapshot().advisorEnabled).toBe(false);
  await vi.waitFor(() => expect(getAccountSnapshot().loadingSaves).toBe(false));
  resetAccountStateForTest();
  request.mockRejectedValueOnce(new TypeError('offline'));
  await refreshAccount();
  expect(getAccountSnapshot().advisorEnabled).toBe(false);
  await signOut();
  expect(getAccountSnapshot().advisorEnabled).toBeUndefined();
  request.mockClear();
  await refreshAccount();
  await saveAdvisorDefault(false);
  expect(request).not.toHaveBeenCalled();
});

it('waits for a server that supports the preference and only remembers confirmed writes', async () => {
  localStorage.setItem(key, JSON.stringify(record('a')));
  resetAccountStateForTest();
  request.mockResolvedValueOnce(Response.json(record('a')));
  await refreshAccount();
  expect(getAccountSnapshot().advisorEnabled).toBeUndefined();
  await saveAdvisorDefault(false);
  expect(request).toHaveBeenCalledTimes(1);
  request.mockResolvedValueOnce(Response.json(record('a', true)));
  await refreshAccount();
  expect(request).toHaveBeenCalledWith(base + '/v1/account', { headers: { Authorization: 'Bearer test-a' } });
  expect(getAccountSnapshot().advisorEnabled).toBe(true);
  request.mockRejectedValueOnce(new TypeError('offline'));
  await saveAdvisorDefault(false);
  expect(getAccountSnapshot()).toMatchObject({ advisorEnabled: true, advisorSaveFailed: true, savingAdvisor: false });
  request.mockResolvedValueOnce(Response.json({ advisorEnabled: false }));
  await saveAdvisorDefault(false);
  expect(request).toHaveBeenLastCalledWith(base + '/v1/account/preferences', {
    method: 'PUT', headers: { Authorization: 'Bearer test-a', 'Content-Type': 'application/json' },
    body: JSON.stringify({ advisorEnabled: false }),
  });
  expect(getAccountSnapshot()).toMatchObject({ advisorEnabled: false, advisorSaveFailed: false });
  resetAccountStateForTest();
  expect(getAccountSnapshot().advisorEnabled).toBe(false);
});

it('keeps the session and cloud saves when this tab or another changes the default during a refresh', async () => {
  otherTab('a', true);
  request.mockResolvedValueOnce(Response.json({ saves: [{ campaignId: 'game' }] }));
  await refreshCloudSaves();
  const { session, cloudSaves } = getAccountSnapshot();
  for (const here of [true, false]) {
    const next = !getAccountSnapshot().advisorEnabled;
    let finish!: (response: Response) => void;
    request.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
    const refresh = refreshAccount();
    if (here) {
      request.mockResolvedValueOnce(Response.json({ advisorEnabled: next }));
      await saveAdvisorDefault(next);
    } else otherTab('a', next);
    finish(Response.json(record('a', !next)));
    await refresh;
    expect(getAccountSession()).toBe(session);
    expect(getAccountSnapshot().cloudSaves).toBe(cloudSaves);
    expect(getAccountSnapshot().advisorEnabled).toBe(next);
  }
});

it('keeps the confirmed choice and pending save when an older tab rewrites the same session', async () => {
  otherTab('a', false);
  otherTab('a');
  expect(getAccountSnapshot().advisorEnabled).toBe(false);
  request.mockResolvedValueOnce(Response.json({ advisorEnabled: true }));
  const pending = saveAdvisorDefault(true);
  otherTab('a');
  expect(getAccountSnapshot().savingAdvisor).toBe(true);
  await pending;
  expect(getAccountSnapshot()).toMatchObject({ advisorEnabled: true, savingAdvisor: false });
  expect(JSON.parse(localStorage.getItem(key)!)).toEqual(record('a', true));
});

it.each(['save', 'refresh'])('ignores a late %s after changing accounts', async action => {
  otherTab('a', true);
  let finish!: (response: Response) => void;
  request.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  const pending = action === 'save' ? saveAdvisorDefault(false) : refreshAccount();
  expect(getAccountSnapshot().savingAdvisor).toBe(action === 'save');
  otherTab('b', true);
  finish(Response.json(action === 'save' ? { advisorEnabled: false } : record('a', false)));
  await pending;
  expect(getAccountSnapshot()).toMatchObject({ advisorEnabled: true, advisorSaveFailed: false, savingAdvisor: false });
  expect(JSON.parse(localStorage.getItem(key)!)).toEqual(record('b', true));
});

it('does not clear a newer sign-in when a refusal arrives before the storage event', async () => {
  otherTab('a', true);
  request.mockResolvedValueOnce(new Response(null, { status: 401 }));
  const pending = saveAdvisorDefault(false);
  localStorage.setItem(key, JSON.stringify(record('b', false)));
  await pending;
  expect(getAccountSession()?.account.id).toBe('b');
  expect(getAccountSnapshot().advisorEnabled).toBe(false);
  expect(JSON.parse(localStorage.getItem(key)!)).toEqual(record('b', false));
});

it('accepts a grant only from the current account service and never persists it', async () => {
  const grant = { token: 'test-a', account: { ...record('a', true).account, liveFeedbackAllowed: true } };
  request.mockResolvedValueOnce(Response.json(grant)).mockImplementation(async () => Response.json({ saves: [] }));
  expect((await verifySignInCode('a@example.invalid', '123456')).ok).toBe(true);
  expect(getAccountSnapshot().liveFeedbackAllowed).toBe(true);
  expect(localStorage.getItem(key)).not.toContain('liveFeedbackAllowed');
  await vi.waitFor(() => expect(getAccountSnapshot().loadingSaves).toBe(false));
  request.mockRejectedValueOnce(new TypeError('offline'));
  await refreshAccount();
  expect(getAccountSnapshot().liveFeedbackAllowed).toBe(true);
  localStorage.setItem(key, JSON.stringify(grant));
  resetAccountStateForTest();
  expect(getAccountSnapshot().liveFeedbackAllowed).toBeUndefined();
  for (const account of [record('a').account, { ...grant.account, liveFeedbackAllowed: 'true' }, { ...grant.account, id: 'b' }]) {
    request.mockResolvedValueOnce(Response.json({ account }));
    await refreshAccount();
    expect(getAccountSnapshot().liveFeedbackAllowed).toBe(false);
  }
  request.mockResolvedValueOnce(Response.json({ account: { ...record('b').account, liveFeedbackAllowed: true } }));
  otherTab('b');
  await vi.waitFor(() => expect(getAccountSnapshot().liveFeedbackAllowed).toBe(true));
  request.mockResolvedValueOnce(new Response(null, { status: 401 }));
  await refreshAccount();
  expect(getAccountSnapshot().session).toBeNull();
  expect(getAccountSnapshot().liveFeedbackAllowed).toBeUndefined();
});

it('keeps the permission answer when an advisor write overlaps it and ignores earlier sessions', async () => {
  localStorage.setItem(key, JSON.stringify(record('a', true)));
  resetAccountStateForTest();
  let finish!: (response: Response) => void;
  const delayed = () => {
    request.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
    return refreshAccount();
  };
  const yes = () => Response.json({ account: { ...record('a', true).account, liveFeedbackAllowed: true } });
  const first = delayed();
  request.mockResolvedValueOnce(Response.json({ advisorEnabled: false }));
  await saveAdvisorDefault(false);
  finish(yes());
  await first;
  expect(getAccountSnapshot()).toMatchObject({ liveFeedbackAllowed: true, advisorEnabled: false });
  const second = delayed();
  request.mockResolvedValueOnce(Response.json(record('b', true)));
  otherTab('b');
  finish(yes());
  await second;
  await vi.waitFor(() => expect(getAccountSnapshot().liveFeedbackAllowed).toBe(false));
});

it.each([true, false])('uses the newest answered permission check when Continue overlaps startup (offline %s)', async offline => {
  localStorage.setItem(key, JSON.stringify(record('a', true)));
  resetAccountStateForTest();
  let finish!: (response: Response) => void;
  request.mockImplementationOnce(() => new Promise(resolve => { finish = resolve; }));
  const startup = refreshAccount();
  if (offline) request.mockRejectedValueOnce(new TypeError('offline'));
  else request.mockResolvedValueOnce(Response.json({ account: { ...record('a').account, liveFeedbackAllowed: false } }));
  await refreshAccount();
  finish(Response.json({ account: { ...record('a').account, liveFeedbackAllowed: true } }));
  await startup;
  expect(getAccountSnapshot().liveFeedbackAllowed).toBe(offline);
});
