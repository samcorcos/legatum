// The iPhone app's native engine (issue 2280) plays a game in a page with no WebAssembly at all, the way Lockdown
// Mode leaves the app's web view. The page gets the iPhone shell's mark and a `prompt()` that answers engine requests
// synchronously, as the iPhone shell's EngineBridge.swift did until issue 2611; behind it runs the real native engine
// (crates/native, its stdio binary) instead of the phone. The game must start, run turns, keep the game and continue
// it after a reload, all through the native engine.
//   cargo build --release -p legatum-native && scripts/build-web.sh && cd app && npm run e2e:hosted -- native-engine
import { spawn, type ChildProcessWithoutNullStreams } from 'node:child_process';
import { existsSync } from 'node:fs';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';
import { expect, test } from '@playwright/test';
import { setMapSeed } from '../e2e/mapSeed';
import { endPlanning } from '../e2e/turnActions';
import { clearOverlays } from './clearOverlays';

const ENGINE_PATH = '/__native-engine';
const binary = process.env.LEGATUM_NATIVE_ENGINE
  ?? fileURLToPath(new URL('../../target/release/legatum-engine-stdio', import.meta.url));

let engine: ChildProcessWithoutNullStreams | null = null;
let ask: (request: string) => Promise<string> = async () => { throw new Error('no engine'); };
let calls = 0;

test.beforeAll(() => {
  if (!existsSync(binary)) return;
  engine = spawn(binary, [], { stdio: ['pipe', 'pipe', 'pipe'] });
  const answers = createInterface({ input: engine.stdout });
  const waiting: ((line: string) => void)[] = [];
  answers.on('line', (line) => waiting.shift()?.(line));
  // One request at a time, as the page's synchronous prompt() sends them.
  let queue = Promise.resolve('');
  ask = (request) => (queue = queue.then(() => new Promise<string>((done) => {
    calls++;
    waiting.push(done);
    engine!.stdin.write(`${request}\n`);
  })));
});

test.afterAll(() => { engine?.kill(); });

test('with no WebAssembly, the native engine plays turns and the game continues after a reload', async ({ page, baseURL }) => {
  // Skipped where nobody built the engine; CI names it in LEGATUM_NATIVE_ENGINE, and then a missing binary fails.
  if (process.env.LEGATUM_NATIVE_ENGINE) expect(existsSync(binary), `no native engine at ${binary}`).toBe(true);
  test.skip(!existsSync(binary), `no native engine at ${binary}: run cargo build --release -p legatum-native`);
  test.setTimeout(240_000);
  const origin = new URL(baseURL!).origin;
  const problems: string[] = [];
  // Every game the page made (the handles `new` and `load` answered).
  const handles: number[] = [];
  // Off-site requests fail, as on a plane: the films fall back to their cards. The engine's stand-in answers at
  // ENGINE_PATH on the page's own address (the site's content security policy allows only that).
  await page.route('**/*', async (route) => {
    const url = new URL(route.request().url());
    if (url.origin === origin && url.pathname === ENGINE_PATH) {
      const request = route.request().postData() ?? '';
      const answer = await ask(request);
      const m = (JSON.parse(request) as { m?: string }).m;
      if (m === 'new' || m === 'load') handles.push((JSON.parse(answer) as { v: number }).v);
      return route.fulfill({ status: 200, contentType: 'application/json', body: answer });
    }
    if (url.origin === origin || url.protocol === 'data:' || url.protocol === 'blob:') return route.continue();
    return route.abort('internetdisconnected');
  });
  page.on('pageerror', (error) => { problems.push(`uncaught: ${error.message}`); console.log('pageerror', error.stack); });
  await page.addInitScript((url) => {
    // Lockdown Mode: no WebAssembly in the page.
    Object.defineProperty(window, 'WebAssembly', { value: undefined, configurable: true, writable: true });
    // The iPhone shell: its mark, and prompt() answered synchronously by the native engine.
    const w = window as unknown as { legatumNativeEngine: number; prompt: (text?: string) => string | null };
    w.legatumNativeEngine = 1;
    const prefix = 'legatum-engine:';
    w.prompt = (text?: string) => {
      if (!text?.startsWith(prefix)) return null;
      const xhr = new XMLHttpRequest();
      xhr.open('POST', url, false);
      xhr.send(text.slice(prefix.length));
      return xhr.responseText;
    };
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, ENGINE_PATH);

  await page.goto('/');
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible({ timeout: 60_000 });
  expect(await page.evaluate(() => typeof WebAssembly)).toBe('undefined');
  // Lockdown Mode's slow-engine notice does not apply to native turns.
  await expect(page.getByText('Turns may take longer')).toHaveCount(0);
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('radiogroup', { name: 'AI level', exact: true }).getByRole('radio', { name: /^Easy/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  const counter = page.getByTestId('turn-number');
  await expect(counter).toHaveText('1', { timeout: 60_000 });
  const opening = page.getByTestId('opening-cinematic');
  if (await opening.isVisible()) await opening.getByRole('button', { name: /^Skip/ }).click().catch(() => {});

  for (let turn = 1; turn <= 3; turn++) {
    await clearOverlays(page);
    await endPlanning(page);
    await expect(counter).toHaveText(String(turn + 1), { timeout: 60_000 });
  }
  expect(calls).toBeGreaterThan(10);

  // The autosave holds turn 4; after a reload, Continue opens it through the native engine's load.
  await expect.poll(() => page.evaluate(() => new Promise<number>((done) => {
    const open = indexedDB.open('legatum-autosave-v1');
    open.onsuccess = () => {
      const db = open.result;
      if (!db.objectStoreNames.contains('saves')) { done(0); return; }
      const all = db.transaction('saves').objectStore('saves').getAll();
      all.onsuccess = () => done(Math.max(0, ...all.result.map((r: { turn?: number }) => r.turn ?? 0)));
      all.onerror = () => done(0);
    };
    open.onerror = () => done(0);
  })), { timeout: 30_000 }).toBe(4);
  const before = calls;
  // The reload frees nothing itself, as when WebKit restarts a crashed page: the new page's first call must drop
  // the old page's games, or each restart would keep another whole game in the phone's memory.
  const oldGames = [...handles];
  expect(oldGames.length).toBeGreaterThan(0);
  await page.reload();
  await page.getByRole('button', { name: /^Continue/ }).click({ timeout: 60_000 });
  await expect(counter).toHaveText('4', { timeout: 60_000 });
  expect(calls).toBeGreaterThan(before);
  for (const h of oldGames) {
    expect(JSON.parse(await ask(JSON.stringify({ m: 'turn', h }))), `old game ${h}`).toMatchObject({ ok: false });
  }
  // The restored game plays on.
  await clearOverlays(page);
  await endPlanning(page);
  await expect(counter).toHaveText('5', { timeout: 60_000 });
  expect(problems).toEqual([]);
});
