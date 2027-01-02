import { IDBFactory } from 'fake-indexeddb';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';

vi.mock('../remote', () => ({ rememberedSeat: () => null }));

const ID = 'web-1795310626069-619872b4c1b6c000-89f1f0f11637b000';
const recording = (id = ID) => JSON.stringify({ metadata: { game_id: id, turn_count: 5, finished_at: null }, tape: { turns: [] } });

beforeEach(() => {
  vi.resetModules();
  vi.stubGlobal('indexedDB', new IDBFactory());
  vi.stubEnv('VITE_LEGATUM_GAMES_URL', 'https://games.example/');
});
afterEach(() => { vi.restoreAllMocks(); vi.unstubAllEnvs(); vi.unstubAllGlobals(); });

const gunzip = (body: Blob) => new Response(body.stream().pipeThrough(new DecompressionStream('gzip'))).text();

it('the hosted build uploads each history gzipped and then drops its local copy', async () => {
  const fetch = vi.fn().mockResolvedValue(new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);
  const archive = await import('./archive');
  await archive.recordGameHistory(recording());
  expect(fetch).toHaveBeenCalledOnce();
  const [url, init] = fetch.mock.calls[0] as [string, RequestInit];
  expect(url).toBe(`https://games.example/v1/games/${ID}`);
  expect(init.method).toBe('PUT');
  expect(await gunzip(init.body as Blob)).toBe(recording());
  fetch.mockClear();
  await archive.retryGameHistory();
  expect(fetch).not.toHaveBeenCalled();
});

it('sends one random upload key per game, the same for every checkpoint of that game', async () => {
  const fetch = vi.fn().mockImplementation(async () => new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);
  const kept = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); } });
  const { uploadGameHistory, uploadKey } = await import('./gameUpload');
  const other = 'web-1795310626070-0000000000000001-0000000000000002';
  await uploadGameHistory(recording());
  await uploadGameHistory(recording());
  await uploadGameHistory(recording(other));
  const keys = fetch.mock.calls.map(([, init]) => ((init as RequestInit).headers as Record<string, string>)['X-Upload-Key']);
  expect(keys[0]).toMatch(/^[0-9a-f]{32}$/);
  expect(keys[1]).toBe(keys[0]);
  expect(keys[2]).toMatch(/^[0-9a-f]{32}$/);
  expect(keys[2]).not.toBe(keys[0]);
  expect(uploadKey(ID)).toBe(keys[0]);
});

it('a game that is still uploading keeps its key however many newer games start', async () => {
  const kept = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); } });
  const { uploadKey } = await import('./gameUpload');
  const game = (n: number) => `web-${1795310626070 + n}-${n.toString(16).padStart(16, '0')}-0000000000000000`;
  const first = uploadKey(ID);
  for (let n = 1; n <= 300; n++) {
    uploadKey(game(n));
    // The long game's checkpoint every 50 new games.
    if (n % 50 === 0) expect(uploadKey(ID)).toBe(first);
  }
});

it('a kept key is still sent when the browser storage is full', async () => {
  const kept = new Map<string, string>();
  const storage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); } };
  vi.stubGlobal('localStorage', storage);
  const { uploadKey } = await import('./gameUpload');
  const first = uploadKey(ID);
  storage.setItem = () => { throw new Error('QuotaExceededError'); };
  expect(uploadKey(ID)).toBe(first);
  expect(uploadKey('web-1795310626070-0000000000000001-0000000000000002')).toBeNull();
});

it('uploads without a key where the browser keeps no storage, and drops a game locked to another key', async () => {
  const fetch = vi.fn().mockResolvedValue(new Response('{}', { status: 409 }));
  vi.stubGlobal('fetch', fetch);
  vi.stubGlobal('localStorage', { getItem: () => { throw new Error('blocked'); }, setItem: () => { throw new Error('blocked'); } });
  const { uploadGameHistory } = await import('./gameUpload');
  expect(await uploadGameHistory(recording())).toBe(true);
  expect(((fetch.mock.calls[0] as [string, RequestInit])[1].headers as Record<string, string>)['X-Upload-Key']).toBeUndefined();
});

it('keeps the game queued while offline and sends it on the next try', async () => {
  const fetch = vi.fn().mockRejectedValueOnce(new TypeError('offline')).mockResolvedValue(new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);
  const archive = await import('./archive');
  await archive.recordGameHistory(recording());
  await archive.retryGameHistory();
  expect(fetch).toHaveBeenCalledTimes(2);
  fetch.mockClear();
  await archive.retryGameHistory();
  expect(fetch).not.toHaveBeenCalled();
});

it('exports a queued Astra recording without its upload marker and sends only the ordinary game after reload', async () => {
  const taggedId = 'web-1795310626070-0000000000000001-0000000000000002';
  const fetch = vi.fn().mockRejectedValue(new TypeError('offline'));
  vi.stubGlobal('fetch', fetch);
  const { ASTRA_PLAYTEST, historyToRecord } = await import('./gameUpload');
  const tagged = historyToRecord({ archive: () => recording(taggedId) }, [], [], null, ASTRA_PLAYTEST);
  expect(JSON.parse(tagged).playtest).toBe('astra');
  const archive = await import('./archive');
  await archive.recordGameHistory(recording());
  await archive.recordGameHistory(tagged);
  expect(fetch.mock.calls.map(([url]) => url)).toEqual([
    `https://games.example/v1/games/${ID}`,
    `https://games.example/v1/games/${ID}`,
  ]);

  const blobs: Blob[] = [];
  vi.spyOn(URL, 'createObjectURL').mockImplementation((blob) => { blobs.push(blob as Blob); return 'blob:history'; });
  vi.stubGlobal('document', { createElement: () => ({ click: vi.fn() }) });
  await archive.exportRetainedHistories();
  const exports = (await Promise.all(blobs.map(gunzip))).map((json) => JSON.parse(json));
  expect(exports).toEqual([JSON.parse(recording()), JSON.parse(recording(taggedId))]);

  fetch.mockReset().mockImplementation(async () => new Response('{}', { status: 200 }));
  vi.resetModules();
  const reloaded = await import('./archive');
  await reloaded.retryGameHistory();
  expect(fetch).toHaveBeenCalledOnce();
  const [url, init] = fetch.mock.calls[0] as [string, RequestInit];
  expect(url).toBe(`https://games.example/v1/games/${ID}`);
  expect(await gunzip(init.body as Blob)).toBe(recording());
  await reloaded.retryGameHistory();
  expect(fetch).toHaveBeenCalledOnce();
  blobs.length = 0;
  await reloaded.exportRetainedHistories();
  expect(blobs).toHaveLength(0);
});

it('a refused record is not retried forever', async () => {
  const fetch = vi.fn().mockResolvedValue(new Response('{}', { status: 422 }));
  vi.stubGlobal('fetch', fetch);
  const archive = await import('./archive');
  await archive.recordGameHistory(recording());
  fetch.mockClear();
  await archive.retryGameHistory();
  expect(fetch).not.toHaveBeenCalled();
});

it('records the name-free history when uploads are on, the full one otherwise', async () => {
  const client = { archive: () => 'full', publicArchive: () => 'public' };
  expect((await import('./gameUpload')).historyToRecord(client)).toBe('public');
  vi.stubEnv('VITE_LEGATUM_GAMES_URL', '');
  vi.resetModules();
  expect((await import('./gameUpload')).historyToRecord(client)).toBe('full');
});

it('a site missing from the allow-list keeps its games queued', async () => {
  const fetch = vi.fn().mockResolvedValue(new Response('{}', { status: 403 }));
  vi.stubGlobal('fetch', fetch);
  const archive = await import('./archive');
  await archive.recordGameHistory(recording());
  fetch.mockClear();
  await archive.retryGameHistory();
  expect(fetch).toHaveBeenCalledOnce();
});

it('historyToRecord adds live_feedback only for uploads and only when there are notes', async () => {
  const { historyToRecord } = await import('./gameUpload');
  const client = { archive: () => recording(), publicArchive: () => recording() };
  const notes = [{ turn: 3, ts: '2026-12-15T00:00:00.000Z', text: 'Archers feel slow here' }];
  expect(JSON.parse(historyToRecord(client, notes)).live_feedback).toEqual(notes);
  expect(historyToRecord(client, [])).toBe(recording());
  vi.stubEnv('VITE_LEGATUM_GAMES_URL', '');
  vi.resetModules();
  const local = await import('./gameUpload');
  expect(local.historyToRecord(client, notes)).toBe(recording());
});

it('historyToRecord adds rewinds beside live_feedback, only for uploads and only when there are some', async () => {
  const { historyToRecord } = await import('./gameUpload');
  const client = { archive: () => recording(), publicArchive: () => recording() };
  const rewinds = [{ at: '2026-11-22T19:10:00.000Z', from_turn: 42, to_turn: 39 }];
  const note = { turn: 3, ts: '2026-12-15T00:00:00.000Z', text: 'Rewinding this turn' };
  const both = JSON.parse(historyToRecord(client, [note], rewinds));
  expect(both.rewinds).toEqual(rewinds);
  expect(both.live_feedback).toEqual([note]);
  const only = JSON.parse(historyToRecord(client, [], rewinds));
  expect(only.rewinds).toEqual(rewinds);
  expect(only).not.toHaveProperty('live_feedback');
  vi.stubEnv('VITE_LEGATUM_GAMES_URL', '');
  vi.resetModules();
  expect((await import('./gameUpload')).historyToRecord(client, [], rewinds)).toBe(recording());
});

it('exporting a retained history strips live_feedback, rewinds, and perf (the engine refuses unknown keys)', async () => {
  const { historyToRecord } = await import('./gameUpload');
  const perf = { v: 1 as const, load: { wasmMs: 120 }, turns: {}, env: { renderer: '2d' as const, dpr: 1 } };
  const json = historyToRecord({ archive: () => recording() }, [{ turn: 1, ts: '2026-12-15T00:00:00.000Z', text: 'Test note' }], [{ at: '2026-11-22T19:10:00.000Z', from_turn: 4, to_turn: 2 }], perf);
  expect(json).toContain('live_feedback');
  expect(json).toContain('rewinds');
  expect(json).toContain('"perf"');
  let blob: Blob | null = null;
  vi.stubGlobal('CompressionStream', undefined);
  vi.spyOn(URL, 'createObjectURL').mockImplementation((b) => { blob = b as Blob; return 'blob:x'; });
  vi.stubGlobal('document', { createElement: () => ({ click: () => {} }) });
  const archive = await import('./archive');
  await archive.exportGameHistory(json);
  const exported = JSON.parse(await (blob as unknown as Blob).text());
  expect(exported).not.toHaveProperty('live_feedback');
  expect(exported).not.toHaveProperty('rewinds');
  expect(exported).not.toHaveProperty('perf');
});

it('historyToRecord attaches perf only when uploads are on and perf is provided', async () => {
  const { historyToRecord } = await import('./gameUpload');
  const client = { archive: () => recording(), publicArchive: () => recording() };
  const perf = { v: 1 as const, load: { titleMs: 420, wasmMs: 180 }, turns: {}, env: { renderer: '2d' as const, dpr: 2 } };
  expect(JSON.parse(historyToRecord(client, [], [], perf)).perf).toEqual(perf);
  expect(historyToRecord(client, [], [], null)).toBe(recording());
  vi.stubEnv('VITE_LEGATUM_GAMES_URL', '');
  vi.resetModules();
  expect((await import('./gameUpload')).historyToRecord(client, [], [], perf)).toBe(recording());
});

it('captures the record after each of the first five turns, then every fifth', async () => {
  const { isHistoryCheckpoint } = await import('./gameUpload');
  const turns = Array.from({ length: 22 }, (_, i) => i).filter(isHistoryCheckpoint);
  expect(turns).toEqual([0, 1, 2, 3, 4, 5, 10, 15, 20]);
});

it('historyToRecord gives earlier unfinished loads to one game and keeps them in its later checkpoints', async () => {
  const data = new Map<string, string>([['legatum.bootPrior.v2', JSON.stringify({ stuckLoads: 0, stuckStarts: 1, crashes: 0, lastPhase: 'starting' })]]);
  vi.stubGlobal('localStorage', { getItem: (k: string) => data.get(k) ?? null, setItem: (k: string, v: string) => data.set(k, v), removeItem: (k: string) => data.delete(k) });
  const { historyToRecord } = await import('./gameUpload');
  const perf = { v: 1 as const, load: {}, turns: {}, env: { renderer: '2d' as const, dpr: 1 } };
  const client = { archive: () => recording(), publicArchive: () => recording() };
  const prior = { stuckLoads: 0, stuckStarts: 1, crashes: 0, lastPhase: 'starting' };
  expect(JSON.parse(historyToRecord(client, [], [], perf)).perf.prior).toEqual(prior);
  expect(JSON.parse(historyToRecord(client, [], [], perf)).perf.prior).toEqual(prior);
  const other = { archive: () => recording('web-1795310626070-619872b4c1b6c000-89f1f0f11637b001'), publicArchive: () => recording('web-1795310626070-619872b4c1b6c000-89f1f0f11637b001') };
  expect(JSON.parse(historyToRecord(other, [], [], perf)).perf).not.toHaveProperty('prior');
});

const browserStorage = () => {
  const kept = new Map<string, string>();
  vi.stubGlobal('localStorage', { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); }, removeItem: (k: string) => { kept.delete(k); } });
};

it('sends the questions asked in this game with its record, and keeps none of them in the local copy', async () => {
  browserStorage();
  const fetch = vi.fn().mockRejectedValueOnce(new TypeError('offline')).mockImplementation(async () => new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);
  const { noteAsked, forgetTyped, saveChoice } = await import('./askedQuestions');
  saveChoice(true);
  noteAsked(ID, { turn: 3, id: 'advice', about: 'tip:war' });
  noteAsked(ID, { turn: 4, text: 'what beats walls?', answer: 'unknown' });
  noteAsked('web-another', { turn: 9, id: 'gold' });
  const archive = await import('./archive');
  const sent = async (call: number) => JSON.parse(await gunzip((fetch.mock.calls[call] as [string, RequestInit])[1].body as Blob));
  await archive.recordGameHistory(recording());
  expect((await sent(0)).questions).toEqual([
    { turn: 3, id: 'advice', about: 'tip:war', ts: expect.any(String) }, { turn: 4, text: 'what beats walls?', answer: 'unknown', ts: expect.any(String) }]);
  // Taken back while the record waits to be sent again: the words are not in it.
  forgetTyped();
  await archive.retryGameHistory();
  expect((await sent(1)).questions).toEqual([{ turn: 3, id: 'advice', about: 'tip:war', ts: expect.any(String) }]);
});

it('sends no words the player took back while the record was being compressed, or that the browser would not let go', async () => {
  browserStorage();
  const fetch = vi.fn(async () => new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);
  const { noteAsked, forgetTyped, saveChoice } = await import('./askedQuestions');
  saveChoice(true);
  noteAsked(ID, { turn: 3, id: 'gold' });
  noteAsked(ID, { turn: 4, text: 'SENTINEL', answer: 'claude', reply: 'SENTINEL' });
  const real = CompressionStream;
  let withdraw = () => { saveChoice(false); forgetTyped(); };
  const compressions = vi.fn();
  vi.stubGlobal('CompressionStream', function (format: CompressionFormat) { compressions(); withdraw(); withdraw = () => {}; return new real(format); });
  const { uploadGameHistory } = await import('./gameUpload');
  const sent = async (call: number) => gunzip((fetch.mock.calls[call] as unknown as [string, RequestInit])[1].body as Blob);
  expect(await uploadGameHistory(recording())).toBe(true);
  expect(compressions).toHaveBeenCalledTimes(2);
  expect(fetch).toHaveBeenCalledOnce();
  expect(JSON.parse(await sent(0)).questions).toMatchObject([{ id: 'gold' }]);

  // The words are still stored, as another tab or an older visit may leave them, but the yes is gone.
  localStorage.setItem('legatum.asked.v1', JSON.stringify([[ID, [{ turn: 4, ts: '2026-12-30', text: 'SENTINEL', answer: 'claude' }]]]));
  await uploadGameHistory(recording());
  expect(await sent(1)).not.toContain('SENTINEL');
});

it('holds a no the browser would not store, and never brings the words back once it can', async () => {
  const kept = new Map<string, string>();
  let blocked = false;
  const guard = <T,>(run: () => T): T => { if (blocked) throw new DOMException('', 'SecurityError'); return run(); };
  vi.stubGlobal('localStorage', { getItem: (k: string) => guard(() => kept.get(k) ?? null), setItem: (k: string, v: string) => guard(() => { kept.set(k, v); }), removeItem: (k: string) => guard(() => { kept.delete(k); }) });
  const { askedIn, noteAsked, forgetTyped, saveChoice, savedChoice, noWaits } = await import('./askedQuestions');
  expect(saveChoice(true)).toBe(true);
  noteAsked(ID, { turn: 4, text: 'SENTINEL', answer: 'claude' });
  noteAsked(ID, { turn: 4, id: 'gold' });
  blocked = true;
  expect(saveChoice(false)).toBe(false);
  forgetTyped();
  expect([savedChoice(), noWaits(), askedIn(ID)]).toEqual([false, true, []]);
  blocked = false;
  expect(kept.get('legatum.askClaude')).toBe('kept');
  // A new yes does not bring back what the no took.
  expect(savedChoice()).toBe(false);
  expect(kept.get('legatum.askClaude')).toBe('off');
  expect(noWaits()).toBe(false);
  saveChoice(true);
  expect(askedIn(ID)).toMatchObject([{ id: 'gold' }]);
  expect([...kept.values()].join()).not.toContain('SENTINEL');
});

it('finishes removing the words before it says a no is stored, so a later visit cannot bring them back', async () => {
  const kept = new Map<string, string>();
  let blocked: (name: string) => boolean = () => false;
  const guard = <T,>(name: string, run: () => T): T => { if (blocked(name)) throw new DOMException('', 'SecurityError'); return run(); };
  vi.stubGlobal('localStorage', { getItem: (k: string) => guard(k, () => kept.get(k) ?? null), setItem: (k: string, v: string) => guard(k, () => { kept.set(k, v); }), removeItem: (k: string) => guard(k, () => { kept.delete(k); }) });
  const visit = async () => { vi.resetModules(); return import('./askedQuestions'); };
  let page = await visit();
  page.saveChoice(true);
  page.noteAsked(ID, { turn: 4, text: 'SENTINEL', answer: 'claude' });
  blocked = () => true;
  expect(page.saveChoice(false)).toBe(false);
  blocked = () => false;
  expect(page.savedChoice()).toBe(false);
  expect(page.noWaits()).toBe(false);
  expect(kept.get('legatum.asked.v1')).not.toContain('SENTINEL');
  // The no is stored but the words are stuck, and the page closes: the no still waits, and a yes on a later visit takes them first.
  page = await visit();
  page.saveChoice(true);
  page.noteAsked(ID, { turn: 4, text: 'SENTINEL', answer: 'claude' });
  blocked = (name) => name.includes('asked');
  expect(page.saveChoice(false)).toBe(false);
  expect(page.noWaits()).toBe(true);
  page = await visit();
  expect(page.savedChoice()).toBe(false);
  expect(page.saveChoice(true)).toBe(false);
  expect(page.savedChoice()).toBe(false);
  blocked = () => false;
  page = await visit();
  expect(page.saveChoice(true)).toBe(true);
  expect(page.askedIn(ID)).toEqual([]);
  expect([...kept.values()].join()).not.toContain('SENTINEL');
});

it('removes the words whatever the device clock says', async () => {
  browserStorage();
  const { askedIn, noteAsked, saveChoice } = await import('./askedQuestions');
  vi.useFakeTimers({ toFake: ['Date'], now: Date.parse('2026-12-31T10:00:02Z') });
  try {
    saveChoice(true);
    noteAsked(ID, { turn: 4, text: 'SENTINEL', answer: 'claude' });
    expect(askedIn(ID)).toHaveLength(1);
    vi.setSystemTime(Date.parse('2026-12-31T10:00:00Z'));
    expect([saveChoice(false), saveChoice(true)]).toEqual([true, true]);
    expect(askedIn(ID)).toEqual([]);
  } finally { vi.useRealTimers(); }
});

it('reads only a real yes or no, and only entries that are questions', async () => {
  browserStorage();
  const { askedIn, forgetTyped, savedChoice } = await import('./askedQuestions');
  for (const junk of ['constructor', 'on', 'chat', 'true', '']) { localStorage.setItem('legatum.askClaude', junk); expect(savedChoice()).toBeNull(); }
  localStorage.setItem('legatum.asked.v1', JSON.stringify([[ID, [null, 7, 'x', { turn: 1 }, { turn: 2, ts: 'x', id: 'gold' }]], null, [1, []]]));
  expect(() => forgetTyped()).not.toThrow();
  expect(askedIn(ID)).toEqual([{ turn: 2, ts: 'x', id: 'gold' }]);
});

it('keeps at most 200 questions a game, for the 10 games asked in last', async () => {
  browserStorage();
  const { askedIn, noteAsked } = await import('./askedQuestions');
  for (let n = 0; n < 205; n++) noteAsked('long', { turn: n, id: 'gold' });
  expect(askedIn('long')).toHaveLength(200);
  for (let n = 0; n < 10; n++) noteAsked(`g${n}`, { turn: 1, id: 'gold' });
  expect(askedIn('long')).toEqual([]);
  expect(askedIn('g0')).toHaveLength(1);
});

it('detects automated browsers from navigator.webdriver and HeadlessChrome user agents', async () => {
  const { isAutomatedBrowser } = await import('./gameUpload');
  vi.stubGlobal('navigator', { webdriver: false, userAgent: 'Mozilla/5.0 Chrome/140.0.0.0 Safari/537.36' });
  expect(isAutomatedBrowser()).toBe(false);
  vi.stubGlobal('navigator', { webdriver: true, userAgent: 'Mozilla/5.0 Chrome/140.0.0.0 Safari/537.36' });
  expect(isAutomatedBrowser()).toBe(true);
  vi.stubGlobal('navigator', { webdriver: false, userAgent: 'Mozilla/5.0 HeadlessChrome/140.0.0.0 Safari/537.36' });
  expect(isAutomatedBrowser()).toBe(true);
});

it('suppresses uploads in automated browsers on a live build, while normal human browsers upload', async () => {
  vi.stubEnv('MODE', 'production');
  const fetch = vi.fn().mockImplementation(async () => new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);

  // Automated via WebDriver (Playwright, Puppeteer, Selenium).
  vi.stubGlobal('navigator', { webdriver: true, userAgent: 'Mozilla/5.0 Chrome/140.0.0.0 Safari/537.36' });
  vi.stubGlobal('window', { location: { hostname: 'playlegatum.com' } });
  const upload = await import('./gameUpload');
  expect(upload.uploadsGames()).toBe(false);
  expect(await upload.uploadGameHistory(recording())).toBe(false);
  expect(fetch).not.toHaveBeenCalled();

  // Automated via raw headless Chromium over CDP (webdriver false, HeadlessChrome UA).
  vi.stubGlobal('navigator', { webdriver: false, userAgent: 'Mozilla/5.0 HeadlessChrome/140.0.0.0 Safari/537.36' });
  expect(upload.uploadsGames()).toBe(false);
  expect(await upload.uploadGameHistory(recording())).toBe(false);
  expect(fetch).not.toHaveBeenCalled();

  // A record produced during an automated session is marked so a later non-automated retry still drops it,
  // and exporting strips the marker so the file stays valid for the engine.
  const tagged = upload.historyToRecord({ archive: () => recording(), publicArchive: () => 'public' });
  expect(JSON.parse(tagged).automated).toBe(true);
  const blobs: Blob[] = [];
  vi.spyOn(URL, 'createObjectURL').mockImplementation((blob) => { blobs.push(blob as Blob); return 'blob:history'; });
  vi.stubGlobal('document', { createElement: () => ({ click: vi.fn() }) });
  const archive = await import('./archive');
  await archive.exportGameHistory(tagged);
  expect(JSON.parse(await gunzip(blobs[0]))).toEqual(JSON.parse(recording()));

  // A normal human player's browser uploads normally, while still dropping any previously marked automated record.
  vi.stubGlobal('navigator', { webdriver: false, userAgent: 'Mozilla/5.0 Chrome/140.0.0.0 Safari/537.36' });
  expect(upload.uploadsGames()).toBe(true);
  expect(await upload.uploadGameHistory(tagged)).toBe(true);
  expect(fetch).not.toHaveBeenCalled();
  expect(await upload.uploadGameHistory(recording())).toBe(true);
  expect(fetch).toHaveBeenCalledOnce();
});

it('allows the hosted smoke test upload override only on loopback and only for the matching upload origin', async () => {
  vi.stubEnv('MODE', 'production');
  const fetch = vi.fn().mockImplementation(async () => new Response('{}', { status: 200 }));
  vi.stubGlobal('fetch', fetch);
  vi.stubGlobal('navigator', { webdriver: true, userAgent: 'Mozilla/5.0 HeadlessChrome/140.0.0.0 Safari/537.36' });
  const upload = await import('./gameUpload');

  try {
    // Non-loopback host: override is ignored.
    vi.stubGlobal('window', { location: { hostname: 'playlegatum.com' } });
    (globalThis as Record<string, unknown>).__legatumAllowTestUpload = 'https://games.example';
    expect(upload.uploadsGames()).toBe(false);
    expect(await upload.uploadGameHistory(recording())).toBe(false);
    expect(fetch).not.toHaveBeenCalled();

    // Loopback host with wrong origin: override is ignored.
    vi.stubGlobal('window', { location: { hostname: '127.0.0.1' } });
    (globalThis as Record<string, unknown>).__legatumAllowTestUpload = 'https://other.example';
    expect(upload.uploadsGames()).toBe(false);
    expect(await upload.uploadGameHistory(recording())).toBe(false);
    expect(fetch).not.toHaveBeenCalled();

    // Loopback host with matching origin: test upload path works.
    (globalThis as Record<string, unknown>).__legatumAllowTestUpload = 'https://games.example';
    expect(upload.uploadsGames()).toBe(true);
    expect(await upload.uploadGameHistory(recording())).toBe(true);
    expect(fetch).toHaveBeenCalledOnce();
  } finally {
    delete (globalThis as Record<string, unknown>).__legatumAllowTestUpload;
  }
});
