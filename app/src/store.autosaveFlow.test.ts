// @vitest-environment happy-dom
import type { Window as HappyWindow } from 'happy-dom';
import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { coopVsAiSetup } from './gameSetup';
import { approveFeedback, forgetFeedbackAccount } from './test/feedbackAccount';
import { FixtureClient } from './test/fixtureEngine';
import { onlineSaveFile, parseAutosave, useGame } from './store';
import { setProductionQueue } from './orders';
import { autosavesSettled, listAutosaves, listCampaignTurns, readPendingOrders, resetAutosaveStoreForTests, writePendingOrders } from './platform/autosaveStore';
import * as archive from './platform/archive';
import { resetAccountStateForTest, setAccountsUrlForTest, setCampaignOwner, setKnownCloudRevision, syncAfterSignIn, verifySignInCode } from './platform/accounts';
import { resumeCloudSave } from './platform/cloudResume';

vi.mock('./client', async (orig) => ({
  ...(await orig<typeof import('./client')>()),
  createClient: async () => new FixtureClient(),
}));

class MemoryStorage {
  items = new Map<string, string>();
  failWrites = false;
  getItem = (k: string) => this.items.get(k) ?? null;
  setItem = (k: string, v: string) => { if (this.failWrites) throw new Error('Quota exceeded'); this.items.set(k, v); };
  removeItem = (k: string) => { this.items.delete(k); };
}
const viewport = (window as unknown as HappyWindow).happyDOM;
const initialWidth = window.innerWidth;
let local: MemoryStorage;

beforeEach(() => {
  resetAutosaveStoreForTests();
  local = new MemoryStorage();
  vi.stubGlobal('indexedDB', new IDBFactory());
  vi.stubGlobal('localStorage', local);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(async () => {
  await autosavesSettled();
  viewport.setViewport({ width: initialWidth });
  window.history.replaceState(null, '', '/');
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const start = (seed = '7') => useGame.getState().startGame(coopVsAiSetup(seed, [{ name: 'Ann', faction: 'India' }]));
const endTurn = async () => {
  const turn = useGame.getState().views![0].turn;
  await useGame.getState().toggleReady();
  await vi.waitFor(() => expect(useGame.getState().views![0].turn).toBe(turn + 1), { timeout: 10000 });
  // The autosave is written in the task after the new turn's first frame, not in End Turn's own.
  await new Promise<void>((done) => requestAnimationFrame(() => setTimeout(done, 0)));
  await autosavesSettled();
};
const orderSomething = () => {
  const view = useGame.getState().views![0];
  const city = view.cities.find((c) => c.owner === view.me)!;
  useGame.getState().editOrders((o) => setProductionQueue(o, city.id, [{ kind: 'Unit', unit: 'Spearman' }]));
};
const kept = (turn: number) => readPendingOrders(campaignOf.id, turn);
const campaignOf = { id: '' };
const campaign = async () => (campaignOf.id = (await listAutosaves())[0].campaign);
/** Pretend the page was reloaded: the store forgets the game, the stored saves stay. */
const reload = () => useGame.setState(useGame.getInitialState(), true);
const continueNewest = async () => {
  const [record] = await listAutosaves();
  await useGame.getState().continueAutosave(record, parseAutosave(record.text)!);
};

it('only restores microphone consent for the signed-in owner, including a rewind from the title', async () => {
  await start();
  await autosavesSettled();
  const [record] = await listAutosaves();
  const notes = [{ turn: 1, ts: '2027-01-02T00:00:00.000Z', text: 'Keep this note' }];
  const save = { ...parseAutosave(record.text)!, liveFeedbackEnabled: true, liveFeedbackConsented: true, liveFeedback: notes };
  vi.stubGlobal('SpeechRecognition', class {});
  try {
    await useGame.getState().continueAutosave(record, save);
    expect(useGame.getState()).toMatchObject({ liveFeedbackEnabled: false, liveFeedbackConsented: false, liveFeedback: notes });
    await approveFeedback();
    setCampaignOwner(record.campaign, 'a');
    await useGame.getState().continueAutosave(record, { ...save, liveFeedbackConsented: undefined });
    expect(useGame.getState()).toMatchObject({ liveFeedbackEnabled: true, liveFeedbackConsented: false });
    await autosavesSettled();
    expect(parseAutosave((await listAutosaves())[0].text)?.liveFeedbackConsented).toBe(false);
    for (const owner of ['b', 'a']) {
      setCampaignOwner(record.campaign, owner);
      reload();
      await useGame.getState().continueAutosave(record, save);
      const expected = { liveFeedbackEnabled: true, liveFeedbackConsented: owner === 'a', liveFeedback: notes };
      expect(useGame.getState()).toMatchObject(expected);
      await autosavesSettled();
      reload();
      await useGame.getState().rewindTo(record.campaign, save);
      expect(useGame.getState()).toMatchObject(expected);
      await autosavesSettled();
      useGame.getState().setLiveFeedbackEnabled(false);
      await useGame.getState().rewindTo(record.campaign, save);
      expect(useGame.getState()).toMatchObject({ liveFeedbackEnabled: false, liveFeedbackConsented: false, liveFeedback: notes });
      await autosavesSettled();
    }
    await useGame.getState().loadSave(save);
    expect(useGame.getState()).toMatchObject({ liveFeedbackEnabled: false, liveFeedbackConsented: false, liveFeedback: [] });
    await autosavesSettled();
  } finally { forgetFeedbackAccount(); }
});

it.each([
  ['?playtest=astra', '', 'astra'],
  ['?playtest=ASTRA', '?playtest=astra', undefined],
] as const)('keeps the upload setting from %s through Continue, rewind and file load', async (startQuery, restoredQuery, marker) => {
  const checkpoint = vi.spyOn(archive, 'recordGameHistory');
  window.history.replaceState(null, '', `/${startQuery}`);
  const starting = start();
  window.history.replaceState(null, '', `/${restoredQuery}`);
  await starting;
  await autosavesSettled();
  const [record] = await listAutosaves();
  const turnOne = parseAutosave(record.text)!;
  expect(turnOne.archivePlaytest).toBe(marker);

  reload();
  await continueNewest();
  await endTurn();
  expect(parseAutosave((await listAutosaves())[0].text)?.archivePlaytest).toBe(marker);

  await useGame.getState().rewindTo(record.campaign, turnOne);
  await autosavesSettled();
  const rewound = parseAutosave((await listAutosaves())[0].text)!;
  expect(rewound.turn).toBe(1);
  expect(rewound.archivePlaytest).toBe(marker);
  expect(rewound.rewinds).toMatchObject([{ from_turn: 2, to_turn: 1 }]);

  await useGame.getState().loadSave(turnOne, true);
  await autosavesSettled();
  const loaded = parseAutosave((await listAutosaves())[0].text)!;
  expect(loaded.archivePlaytest).toBe(marker);
  expect(onlineSaveFile(loaded.game, useGame.getState().views!)).not.toHaveProperty('archivePlaytest');
  expect(checkpoint).toHaveBeenCalledTimes(5);
  for (const [recorded] of checkpoint.mock.calls) expect(JSON.parse(recorded).playtest).toBe(marker);
  await archive.retryGameHistory();
});

it('saves each turn as its own slot and keeps the game\'s earlier turns', async () => {
  await start();
  await autosavesSettled();
  await endTurn();
  const list = await listAutosaves();
  expect(list.map((r) => [r.turn, r.label])).toEqual([[2, 'Ann'], [1, 'Ann']]);
  expect(new Set(list.map((r) => r.campaign)).size).toBe(1);
});

it('a new game replaces the old game\'s slots once its first save is in', async () => {
  await start('7');
  await autosavesSettled();
  await endTurn();
  const first = (await listAutosaves())[0].campaign;
  await start('8');
  await autosavesSettled();
  const list = await listAutosaves();
  expect(list).toHaveLength(1);
  expect(list[0].campaign).not.toBe(first);
});

it("a new game keeps the old game's newest turn while the account has not had it", async () => {
  await start();
  await endTurn();
  const [newest] = await listAutosaves();
  setCampaignOwner(newest!.campaign, 'acc-A'); // Signed out, so nothing was sent.
  await start('8');
  await autosavesSettled();
  expect((await listAutosaves()).map((r) => r.campaign)).not.toContain(newest!.campaign);
  expect((await listCampaignTurns(newest!.campaign)).map((t) => t.id)).toEqual([newest!.id]);
});

it('Continue keeps the same game\'s slots', async () => {
  await start();
  await autosavesSettled();
  await endTurn();
  const before = (await listAutosaves())[0].campaign;
  reload();
  await continueNewest();
  await endTurn();
  const { listCampaignTurns } = await import('./platform/autosaveStore');
  expect((await listCampaignTurns(before)).map((r) => r.turn)).toEqual([3, 2, 1]);
  expect((await listAutosaves()).every((r) => r.campaign === before)).toBe(true);
});

it('a failed save shows the notice once per game, and a later success takes it away', async () => {
  vi.stubGlobal('indexedDB', undefined);
  local.failWrites = true;
  await start();
  await autosavesSettled();
  expect(useGame.getState().autosaveNotice).toBe(true);
  useGame.getState().set({ autosaveNotice: false });
  await endTurn(); // fails again, same game: no second notice
  expect(useGame.getState().autosaveNotice).toBe(false);
  await start('9'); // another game: it gets its own
  await autosavesSettled();
  expect(useGame.getState().autosaveNotice).toBe(true);
  local.failWrites = false;
  await endTurn();
  expect(useGame.getState().autosaveNotice).toBe(false);
});

it('a game too big to save also shows the notice', async () => {
  await start();
  await autosavesSettled();
  useGame.getState().set({ autosaveNotice: false });
  vi.spyOn(useGame.getState().client!, 'save').mockReturnValue(' '.repeat(65 * 1024 * 1024));
  await endTurn();
  expect(useGame.getState().autosaveNotice).toBe(true);
});

it('orders entered for the turn come back on Continue', async () => {
  await start();
  await autosavesSettled();
  await campaign();
  orderSomething();
  const entered = useGame.getState().orders[0];
  expect(entered).toHaveLength(1);
  await vi.waitFor(async () => expect(await kept(1)).not.toBeNull(), { timeout: 3000 });
  reload();
  expect(useGame.getState().orders).toEqual([]);
  await continueNewest();
  expect(useGame.getState().orders[0]).toEqual(entered);
  expect(useGame.getState().errors[0]).toEqual([]);
  expect(useGame.getState().ready[0]).toBe(false);
});

it('restores pending orders atomically before entering the game screen, even when IndexedDB is slow', async () => {
  await start();
  await autosavesSettled();
  await campaign();
  orderSomething();
  const entered = useGame.getState().orders[0];
  expect(entered).toHaveLength(1);
  await vi.waitFor(async () => expect(await kept(1)).not.toBeNull(), { timeout: 3000 });

  const [record] = await listAutosaves();
  const save = parseAutosave(record.text)!;
  reload();

  // Delay the IndexedDB open() used by readPendingOrders past the 400ms keepOrdersNow debounce:
  // reproduces both the turn-number-before-orders race and the risk of keepOrdersNow wiping saved orders.
  const idb = globalThis.indexedDB;
  const origOpen = idb.open.bind(idb);
  let releaseOpen: (() => void) | null = null;
  let delayed = false;
  const openSpy = vi.spyOn(idb, 'open').mockImplementation((...args) => {
    const req = origOpen(...args);
    if (delayed) return req;
    delayed = true;
    let userHandler: ((this: IDBRequest<IDBDatabase>, ev: Event) => unknown) | null = null;
    const hold = function (this: IDBRequest<IDBDatabase>, ev: Event) {
      releaseOpen = () => { userHandler?.call(this, ev); };
    };
    Object.defineProperty(req, 'onsuccess', {
      configurable: true,
      get: () => hold,
      set: (fn) => { userHandler = fn; },
    });
    return req;
  });

  const observed: { turn: number; orders: unknown[] }[] = [];
  const unsub = useGame.subscribe((state) => {
    if (state.screen === 'game' && state.views) {
      observed.push({ turn: state.views[0].turn, orders: state.orders[0] });
    }
  });

  const resuming = useGame.getState().continueAutosave(record, save);
  await vi.waitFor(() => expect(releaseOpen).not.toBeNull(), { timeout: 3000 });
  await new Promise((r) => setTimeout(r, 500));

  // While pending orders are still being read, the game screen must not have appeared yet.
  expect(useGame.getState().screen).not.toBe('game');
  expect(useGame.getState().views).toBeNull();
  expect(observed).toEqual([]);

  openSpy.mockRestore();
  releaseOpen!();
  await resuming;
  unsub();

  // The very first game-screen state must already contain the restored orders (never a transient []).
  expect(observed.length).toBeGreaterThan(0);
  expect(observed[0].orders).toEqual(entered);
  expect(useGame.getState().orders[0]).toEqual(entered);
  expect(useGame.getState().errors[0]).toEqual([]);
  expect(useGame.getState().ready[0]).toBe(false);
  expect(await kept(1)).not.toBeNull();
});

it('silently drops the orders the engine now refuses', async () => {
  await start();
  await autosavesSettled();
  await campaign();
  orderSomething();
  await vi.waitFor(async () => expect(await kept(1)).not.toBeNull(), { timeout: 3000 });
  reload();
  vi.spyOn(FixtureClient.prototype, 'validate').mockImplementation((_p, orders) => orders.map((_, index) => ({ index, message: 'No longer possible' })));
  await continueNewest();
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState().error).toBeNull();
});

it('orders kept for another turn are not restored', async () => {
  await start();
  await autosavesSettled();
  const id = await campaign();
  await writePendingOrders({ campaign: id, turn: 5, text: JSON.stringify([[{ type: 'SetProduction' }]]) });
  reload();
  await continueNewest();
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('warns before closing only while orders sit unsaved because the browser would not keep them', async () => {
  vi.stubGlobal('indexedDB', undefined);
  local.failWrites = true;
  await start();
  await autosavesSettled();
  const closing = () => { const e = new Event('beforeunload', { cancelable: true }); window.dispatchEvent(e); return e.defaultPrevented; };
  expect(closing()).toBe(false);
  orderSomething();
  await new Promise((r) => setTimeout(r, 600));
  expect(closing()).toBe(true);
  local.failWrites = false;
  useGame.getState().editOrders(() => []); // nothing pending any more, and that write works
  await new Promise((r) => setTimeout(r, 600));
  expect(closing()).toBe(false);
});

it('Load an earlier turn opens that turn, records the rewind, and drops the turns after it', async () => {
  await start();
  await endTurn();
  await endTurn();
  await endTurn();
  const game = await campaign();
  const now = useGame.getState().views![0].turn;
  const { listCampaignTurns, readAutosaveText } = await import('./platform/autosaveStore');
  const target = (await listCampaignTurns(game)).find((t) => t.turn === now - 2)!;
  await useGame.getState().rewindTo(game, parseAutosave(await readAutosaveText(target.id))!);
  await autosavesSettled();
  expect(useGame.getState().error).toBeNull();
  expect(useGame.getState().views![0].turn).toBe(now - 2);
  expect(useGame.getState().rewinds).toMatchObject([{ from_turn: now, to_turn: now - 2 }]);
  expect((await listCampaignTurns(game)).map((t) => t.turn)).toEqual([now - 2, now - 3]);
  // The rewind is saved with the game, so a reload and a second rewind (from the title) keep the first one.
  const [newest] = await listAutosaves();
  expect(newest.campaign).toBe(game);
  expect(parseAutosave(newest.text)!.rewinds).toMatchObject([{ from_turn: now, to_turn: now - 2 }]);
  await endTurn();
  reload();
  const first = (await listCampaignTurns(game)).find((t) => t.turn === now - 3)!;
  await useGame.getState().rewindTo(game, parseAutosave(await readAutosaveText(first.id))!);
  expect(useGame.getState().rewinds).toMatchObject([{ from_turn: now, to_turn: now - 2 }, { from_turn: now - 1, to_turn: now - 3 }]);
});

it('a new game starts with no rewinds', async () => {
  useGame.setState({ rewinds: [{ at: '2026-11-22T19:10:00.000Z', from_turn: 4, to_turn: 2 }] });
  await start();
  expect(useGame.getState().rewinds).toEqual([]);
});

it("sends an opened cloud save's first upload against the revision just downloaded", async () => {
  await start();
  await autosavesSettled();
  const [record] = await listAutosaves();
  const bases: (string | undefined)[] = [];
  vi.stubGlobal('fetch', vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    const url = String(input);
    if (url.endsWith('/v1/auth/verify-code')) return Response.json({ token: 'a'.repeat(64), account: { id: 'acc-A', email: 'a@example.com' } });
    if (init?.method === 'PUT') {
      bases.push((init.headers as Record<string, string>)['X-Save-Base-Revision']);
      return Response.json({ save: { campaignId: record.campaign, revision: 6, turn: 1, savedAt: record.savedAt } });
    }
    return url.endsWith('/v1/saves') ? Response.json({ saves: [] }) : new Response(record.text);
  }));
  setAccountsUrlForTest('https://accounts.example');
  try {
    expect((await verifySignInCode('a@example.com', '123456')).ok).toBe(true);
    await syncAfterSignIn(); // Let the sync that sign-in starts finish, so the only upload is the opened save's.
    // This device last synced revision 2; another device has since taken the game to 5.
    setCampaignOwner(record.campaign, 'acc-A');
    setKnownCloudRevision(record.campaign, 2);
    const summary = { campaignId: record.campaign, revision: 5, turn: 1, savedAt: record.savedAt, label: 'Ann', rulesVersion: 1, sizeBytes: 1, updatedAt: 1 };
    expect(await resumeCloudSave(summary)).toEqual({ ok: true });
    await vi.waitFor(() => expect(bases).toEqual(['5']));
  } finally {
    setAccountsUrlForTest(null);
    resetAccountStateForTest();
  }
});

it('End game finishes the open game on its report, and keeps it finished in its autosave', async () => {
  await start();
  await autosavesSettled();
  useGame.getState().endGame();
  const s = useGame.getState();
  expect(s.error).toBeNull();
  expect(s).toMatchObject({ outcomeDismissed: false, outcomeStage: 'report' });
  expect(s.views![0]).toMatchObject({ finished: true, ended_early: true, winner: null });
  await vi.waitFor(async () => {
    await autosavesSettled();
    const [record] = await listAutosaves();
    expect(JSON.parse(parseAutosave(record!.text)!.game)).toMatchObject({ finished: true });
  });
});
