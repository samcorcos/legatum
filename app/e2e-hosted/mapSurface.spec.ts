// Run against dist under the hosted headers. Set LEGATUM_WEB_MAP=1 for the build and for this run to test 3D; an
// ordinary build must hold none of it.
import { existsSync, readFileSync } from 'node:fs';
import { extname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, type Page } from '@playwright/test';
import { openLateRace } from '../e2e/lateRaceSave';
import { setMapSeed } from '../e2e/mapSeed';
import { dismissInterstitials, endPlanning, skipOpeningFilm } from '../e2e/turnActions';
import { E2E_RELAY, flatMap, skipPeopleIntro, testWithFailingRequests } from '../e2e/fixtures';
import { startOnline } from '../e2e/startOnline';
import { newestAutosave } from '../e2e/autosave';
import { lastBridgeFixture } from '../src/test/lastBridgeFixture';
import { assaultFixture } from '../src/test/assaultFixture';
import { coreFixture } from '../src/test/coreFixture';
import { holdFixture } from '../src/test/vpHoldFixture';
import type { useGame } from '../src/store';
import { mapFactionColor } from '../src/map/style';
import { FACTIONS } from '../src/data';
import type { Rect } from '../src/map/compass';
import type { Hex, Order } from '../src/types';
import { refsIn, resolveRef } from '../../tools/release/check-dist-refs-lib.mjs';
import { clearOverlays } from './clearOverlays';
import { hasLinuxHardwareGpu, LINUX_HARDWARE_GPU_ARGS, mergeChromiumArgs } from '../e2e/chromiumGpu';
import { planTurn } from './soloMatch';
import { guestConnection, hostLastStand, lawfulCities, takeLastCity } from './onlineViews';
import { takeTurns } from './firstFrameTurn';
import { monitorSurface } from './surfaceMonitor';
// @ts-expect-error plain .mjs helper without types
import { startStaticServer } from './serve.mjs';

/** What a town's pennants wear, by its owner's people. */
const PENNANTS = Object.fromEntries(FACTIONS.map((f) => [f, [1, 3, 5].map((i) => parseInt(mapFactionColor(f).slice(i, i + 2), 16))]));

type MapDevice = {
  destroy(): void;
  createShaderModule(d: { code: string }): unknown;
  pushErrorScope(filter: 'validation'): void;
  popErrorScope(): Promise<unknown>;
  queue: { submit(buffers: []): void };
};

type Host = Window & {
  legatum: typeof useGame;
  legatumMap: {
    redraw(): void;
    toScreen(h: Hex): { x: number; y: number };
    place: { prices?: { tile: Hex; price: number }[] } | null;
    banners: { city: number; rect: Rect; cover: Rect; parts: Rect[]; far: boolean }[];
    readonly visibleCamera: { x: number; y: number; zoom: number };
    camera: { x: number; y: number; zoom: number; table?: { lean: number; turn: number } };
  };
  loseMapDevice?: () => void;
  mapDevice?: MapDevice;
  breakShaders?: boolean;
  holdGpu(priorWork?: Promise<void>): Promise<number>;
  releaseGpu(): void;
  beforeLanding?: () => Promise<void>;
  afterLanding?: () => void;
  landing?: { waiting: number; mode?: string };
  uploads: { perspective: string; me: number; matches: boolean }[];
};
// Every test stands alone, so they may run side by side (LEGATUM_HOSTED_WORKERS), each worker with a server of its own.
const test = testWithFailingRequests.extend<{}, { site: string }>({
  site: [async ({}, use) => {
    const server = await startStaticServer(0, fileURLToPath(new URL('../dist', import.meta.url)));
    await use(server.url);
    await server.close();
  }, { scope: 'worker' }],
  baseURL: async ({ site }, use) => { await use(site); },
});
test.describe.configure({ mode: 'parallel' });
// Headless Chromium offers no WebGPU adapter by itself, and its software one loses the device on the second frame shown.
// The 3D tests need a real GPU: a Mac's, a Linux host with /dev/dri/renderD128, or another machine with LEGATUM_WEBGPU=1.
const software = process.env.LEGATUM_SOFTWARE === '1';
const linuxGpu = hasLinuxHardwareGpu();
const gpu = !software && (process.platform === 'darwin' || linuxGpu || process.env.LEGATUM_WEBGPU === '1');
test.use({
  launchOptions: async ({ browserName, launchOptions }, use) => {
    if (browserName === 'chromium' && built && !software) {
      if (process.platform === 'darwin') {
        await use({ ...launchOptions, args: mergeChromiumArgs(launchOptions.args, ['--use-angle=metal', '--ignore-gpu-blocklist']) });
        return;
      }
      if (process.platform === 'linux' && (linuxGpu || process.env.LEGATUM_WEBGPU === '1')) {
        await use({ ...launchOptions, args: mergeChromiumArgs(launchOptions.args, LINUX_HARDWARE_GPU_ARGS) });
        return;
      }
    }
    await use(launchOptions);
  },
});
// Only what this build's own page leads to: a deploy's assets folder also holds files kept for older builds.
const dist = new URL('../dist/', import.meta.url);
const own = new Set(['index.html']);
for (const file of own) {
  const path = new URL(file, dist);
  if (!/\.(html|m?js|css)$/.test(file) || !existsSync(path)) continue;
  for (const ref of refsIn(readFileSync(path, 'utf8'), extname(file)) as string[]) {
    if (!/^([a-z][a-z0-9+.-]*:|\/\/|#|%)/i.test(ref)) own.add(resolveRef(ref, file.startsWith('assets/') ? 'assets/' : ''));
  }
}
const parts = [...own].map(f => f.slice('assets/'.length)).filter(f => /^(mapSurface|legatum_map)/.test(f));
const built = process.env.LEGATUM_WEB_MAP === '1';
const part = (name: RegExp) => '/assets/' + parts.find(f => name.test(f));
const modulePath = part(/^legatum_map-.*\.js$/), binaryPath = part(/^legatum_map_bg-.*\.wasm$/);
const desktops = [{ width: 1440, height: 900 }, { width: 1000, height: 600 }];
const map = (page: Page) => page.locator('canvas.map-canvas');
const surface = (page: Page) => page.locator('canvas[data-map-surface="3d"]');
const requestMode = (page: Page, mode: '2d' | '3d') =>
  page.evaluate((detail) => window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail })), mode);

/** Why and when (UTC) each page's 3D map closed by itself. A test that waited for it logs this only once it gives up. */
const closed = new WeakMap<Page, string[]>();

async function mode(page: Page, expected: '2d' | '3d') {
  try { await expect(map(page)).toHaveAttribute('data-map-mode', expected, { timeout: 45_000 }); }
  catch (error) {
    if (expected === '3d') console.log(closed.get(page)?.join('\n') || '3D did not open, and the map logged no reason.');
    throw error;
  }
  if (expected === '3d') await expect(surface(page)).toBeVisible();
  else await expect(surface(page)).toBeHidden();
}

/** The player has chosen 2D, unless the test saves something else or passes `chosen` false. */
async function watch(page: Page, baseURL: string, chosen = true) {
  if (chosen) await page.addInitScript(flatMap);
  const requests: string[] = [], errors: string[] = [], reasons: string[] = [];
  closed.set(page, reasons);
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', m => {
    if (m.text().startsWith('3D map: back to 2D.')) reasons.push(`${new Date().toISOString().slice(11, 23)} ${m.text()}`);
    if (/GPUValidationError|Error while parsing WGSL|No available adapters|uncaptured WebGPU error/i.test(m.text())) errors.push(m.text());
  });
  page.on('request', (req) => {
    const path = new URL(req.url()).pathname;
    if (/\/(mapSurface|legatum_map|map-gpu\/)/.test(path)) requests.push(path);
  });
  // No uploads, telemetry or remote movie downloads from test matches.
  await page.route('**/*', route => [new URL(baseURL).origin, E2E_RELAY].includes(new URL(route.request().url()).origin)
    ? route.continue() : route.abort('internetdisconnected'));
  await page.addInitScript(() => {
    Object.assign(globalThis, { __legatumAdvisorEnabled: false });
    document.addEventListener('securitypolicyviolation', e => {
      if (/\/(legatum_map|map-gpu\/)/.test(e.blockedURI) || e.blockedURI.startsWith('blob')) throw Error(e.blockedURI);
    });
  });
  if (built && gpu) await takeTurns(page, new URL(modulePath, baseURL));
  return { requests, errors };
}

async function generated(page: Page, enabled: boolean) {
  await page.addInitScript(skipPeopleIntro);
  await page.goto(enabled ? '/?map3d=1' : '/');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await clearOverlays(page);
}

const savedChoice = (page: Page) => page.evaluate(() => localStorage.getItem('legatum.map-view.v1'));

async function mapSettings(page: Page) {
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Settings', exact: true });
  await expect(dialog).toBeVisible();
  return dialog.getByRole('group', { name: 'Map view' });
}

async function zoom(page: Page) {
  const scale = () => page.evaluate(() => (window as unknown as Host).legatumMap.camera.zoom);
  const initial = await scale();
  await map(page).hover();
  await page.mouse.wheel(0, initial > 1 ? 240 : -240);
  await expect.poll(scale).not.toBe(initial);
}

const snapshotOnline = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as Host).legatum.getState(), v = s.views![s.seat];
  return { me: v.me, turn: v.turn, fog: v.tiles.map(t => t.visible ? 2 : t.explored ? 1 : 0) };
});

/** A save as the title and Load from file read it. */
const saveFile = (game: string, turn: number) => JSON.stringify({
  format: 'legatum-save', version: 1, client: 'wasm', turn, names: ['Explorer'], savedAt: new Date().toISOString(), game,
});

async function resume(page: Page, game: string, turn: number) {
  await page.addInitScript(save => localStorage.setItem('legatum.autosave.v1', save), saveFile(game, turn));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click({ timeout: 15_000 });
  await expect(page.getByTestId('turn-number')).toHaveText(String(turn), { timeout: 60_000 });
  await clearOverlays(page);
}

/** An AI game watched from God view, paused. */
async function observe(page: Page) {
  await page.addInitScript(skipPeopleIntro);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByLabel('Seat 1 type').selectOption('ai');
  await page.getByRole('button', { name: /Watch AI vs AI/i }).click();
  await expect(page.getByTestId('obs-perspective')).toHaveValue('god', { timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** `mapDevice` in the page, and `loseMapDevice()`: the real WebGPU device is destroyed, so its own loss callback runs. */
const losableDevice = (page: Page) => page.addInitScript(() => {
  const proto = (window as unknown as { GPUAdapter: { prototype: { requestDevice(...args: unknown[]): Promise<MapDevice> } } }).GPUAdapter.prototype;
  const request = proto.requestDevice;
  proto.requestDevice = async function (...args) {
    const device = await request.apply(this, args);
    Object.assign(window, { mapDevice: device, loseMapDevice: () => device.destroy() });
    return device;
  };
});

/**
 * `holdGpu()` in the page: wait for optional prior work, holding only new completions until `releaseGpu()`.
 * Resolves with the frames then waiting: two is
 * the renderer's limit, so the next changed frame has nowhere to go. `beforeLanding` runs between the engine's reply to
 * End turn and the app receiving it, `afterLanding` as the new turn is published.
 */
const holdable = (page: Page) => page.addInitScript(() => {
  const w = window as unknown as Host & { GPUQueue: { prototype: { onSubmittedWorkDone(): Promise<void> } } };
  w.holdGpu = async priorWork => {
    const q = w.GPUQueue.prototype, done = q.onSubmittedWorkDone;
    let waiting = 0;
    const hold = new Promise<void>(resolve => { w.releaseGpu = () => { q.onSubmittedWorkDone = done; resolve(); }; });
    q.onSubmittedWorkDone = async function () { waiting++; await done.call(this); await hold; };
    if (priorWork) {
      // Keep the renderer's five-second stall limit even if the paused map is otherwise idle.
      let timer: number | undefined;
      const stalled = new Promise<never>((_, reject) => {
        timer = window.setTimeout(() => reject(new Error('Earlier GPU frames did not finish')), 5000);
      });
      try { await Promise.race([priorWork, stalled]); } finally { clearTimeout(timer); }
    }
    const s = w.legatum.getState(), own = s.views![s.seat].units.find(u => u.owner === s.views![s.seat].me);
    for (let i = 0; i < 240 && waiting < 2; i++) {
      // A changed selection takes the slot an unchanged frame leaves free.
      if (s.spectator.watching || !own) w.legatumMap.camera.x += i % 2 ? -1 : 1;
      else if (!s.observer.active) w.legatum.getState().select(i % 2 ? null : { kind: 'unit', id: own.id });
      w.legatumMap.redraw();
      await new Promise(resolve => requestAnimationFrame(resolve));
    }
    return waiting;
  };
  const reply = Object.getOwnPropertyDescriptor(Worker.prototype, 'onmessage')!;
  Object.defineProperty(Worker.prototype, 'onmessage', {
    ...reply,
    set(this: Worker, receive: (e: MessageEvent) => void) {
      reply.set!.call(this, async (e: MessageEvent) => {
        const turn = !!e.data?.result?.viewsJson;
        if (turn && w.beforeLanding) {
          await w.beforeLanding();
          // Hand it over as a worker does, in a task of its own, not inside the frame the hold ended in.
          await new Promise(resolve => setTimeout(resolve));
        }
        // The app reads the reply over several frames: the turn lands when its views are published.
        if (turn && w.afterLanding) {
          const stop = w.legatum.subscribe((now, was) => { if (now.views !== was.views) { stop(); w.afterLanding?.(); } });
        }
        receive.call(this, e);
      });
    },
  });
});

/** Order the Scout next door, onto the free land tile with the most unknown ground around it: the next turn moves the fog. */
const sendScout = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as Host).legatum.getState(), v = s.views![s.seat];
  const at = (h: Hex) => v.tiles[h.r * v.width + Math.floor(h.r / 2) + h.q];
  const near = (h: Hex, n: number) => {
    const out: Hex[] = [];
    for (let q = -n; q <= n; q++) for (let r = Math.max(-n, -q - n); r <= Math.min(n, -q + n); r++) out.push({ q: h.q + q, r: h.r + r });
    return out;
  };
  const scout = v.units.find(u => u.owner === v.me && u.kind === 'Scout')!;
  const free = near(scout.pos, 1).filter(h => at(h)?.explored && !['Coast', 'Ocean', 'Mountains'].includes(at(h).terrain!)
    && !v.units.some(u => u.pos.q === h.q && u.pos.r === h.r));
  const unknown = (h: Hex) => near(h, 3).filter(n => at(n) && !at(n).explored).length;
  const to = free.sort((a, b) => unknown(b) - unknown(a))[0]!;
  s.editOrders(o => [...o, { type: 'MoveUnit', unit: scout.id, to }]);
});

async function endTurn(page: Page, next: number) {
  await clearOverlays(page);
  await endPlanning(page);
  await expect(page.getByTestId('turn-number')).toHaveText(String(next), { timeout: 60_000 });
}

const snapshot = (page: Page) => page.evaluate(() => {
  const w = window as unknown as Host, m = w.legatumMap, s = w.legatum.getState(), v = s.views![s.seat];
  return {
    seat: s.seat, turn: v.turn, hash: s.client!.hash!(), orders: s.orders, selection: s.selection,
    camera: m.camera, banners: m.banners, fog: v.tiles.map(t => t.visible ? 2 : t.explored ? 1 : 0),
    anchors: [...v.cities, ...v.units].map(p => m.toScreen(p.pos)),
  };
});

/** The state without its places on the screen, which the leaned table has of its own. A panel that changes size has the map look again whether the unit in hand is clear of it, which can move the camera by a rounding error. */
const game = ({ camera: { x, y, zoom }, banners: _, anchors: __, ...rest }: Awaited<ReturnType<typeof snapshot>>) => ({ ...rest, camera: { x: +x.toFixed(6), y: +y.toFixed(6), zoom } });

test.describe('optional Rust map surface', () => {
  test.beforeEach(({ browserName }, { tags }) => {
    test.skip(!built, 'Requires a build with 3D');
    test.skip(!gpu && !tags.includes('@no-gpu'), 'Needs a real GPU');
    test.skip(browserName !== 'chromium', 'Requires Chromium');
  });

  // Each transition runs twice. The control leaves the old picture up on purpose, and the same checks must report it.
  function transition(name: string, run: (page: Page, swap: () => Promise<void>, kept: boolean) => Promise<void>, motion = false) {
    for (const kept of [false, true]) test(name + (kept ? ' (control: the old picture is kept, and reported)' : ''), async ({ page, baseURL }) => {
      const { errors } = await watch(page, baseURL!);
      if (!motion) await page.emulateMedia({ reducedMotion: 'reduce' });
      const audit = await monitorSurface(page, modulePath);
      await run(page, async () => { if (kept) await audit.freeze(); }, kept);
      await audit.verdict(kept);
      expect(errors).toEqual([]);
    });
  }

  // Tagged @long-match so CI runs this ~90 s full-match parity test alone with a single
  // worker, without GPU contention from a sibling browser; local runs include it as usual.
  test('a match won in 3D plays out the same in 2D from the same orders', { tag: '@long-match' }, async ({ browser, baseURL }) => {
    test.setTimeout(900_000);
    type Turn = { turn: number; hash: string; fog: number[]; orders: Order[] };
    async function match(view: '2d' | '3d', script?: Turn[]) {
      const page = await browser.newPage({ baseURL, viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' });
      const { requests, errors } = await watch(page, baseURL!);
      const audit = await monitorSurface(page, modulePath);
      await page.addInitScript(skipPeopleIntro);
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: /^Single Player/ }).click();
      await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
      await page.getByRole('radiogroup', { name: 'AI level', exact: true }).getByRole('radio', { name: /^Easy/ }).click();
      await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
      const picker = page.locator('dialog[data-testid="faction-stage"][open]');
      await picker.getByRole('option', { name: /Germany/ }).click();
      await picker.getByTestId('faction-confirm').click();
      await setMapSeed(page, '424286');
      // The lobby has no short game, so shorten the one it starts: 40 turns, with a head start that lets the player
      // finish a mission in time and win on VP. The rivals are fixed: which ones Random draws changes with the roster.
      await page.evaluate(() => {
        const store = (window as unknown as Host).legatum, start = store.getState().startGame;
        const factions = ['Germany', 'Byzantium', 'Celts', 'Aztecs'] as const;
        store.setState({ startGame: (setup, options) => start({ ...setup, turn_limit: 40,
          players: setup.players.map((p, i) => ({ ...p, faction: factions[i] })),
          rule_experiments: { ...setup.rule_experiments, start_settlers: 3, tech_cost_percent: 50 } }, options) });
      });
      await page.getByRole('button', { name: /^Start game/ }).click();
      await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
      await clearOverlays(page);
      const choose = async (next: '2d' | '3d') => {
        const group = await mapSettings(page);
        await group.getByRole('button', { name: next.toUpperCase(), exact: true }).click();
        await page.getByRole('dialog', { name: 'Settings', exact: true }).getByRole('button', { name: 'Close settings' }).click();
        await mode(page, next);
      };
      if (view === '3d') await choose('3d');
      const line: Turn[] = [];
      for (let turn = 1; turn <= 41; turn++) {
        await mode(page, view);
        const { hash, fog } = await snapshot(page);
        const over = await page.evaluate(() => { const v = (window as unknown as Host).legatum.getState().views![0]; return v.finished ? v.winner === v.team : null; });
        if (over !== null) {
          line.push({ turn, hash, fog, orders: [] });
          expect(over, 'the player won').toBe(true);
          break;
        }
        const orders = script
          ? await page.evaluate(o => { (window as unknown as Host).legatum.getState().editOrders(() => o); return o; }, script[turn - 1].orders)
          : await page.evaluate(planTurn);
        expect(await page.evaluate(() => { const s = (window as unknown as Host).legatum.getState(); return s.errors[s.seat]; })).toEqual([]);
        line.push({ turn, hash, fog, orders });
        if (view === '3d' && turn % 10 === 1) {
          // There and back with a turn's orders waiting.
          await clearOverlays(page);
          const waiting = await snapshot(page);
          for (const next of ['2d', '3d'] as const) {
            await choose(next);
            const { hash, orders, fog } = await snapshot(page);
            expect({ hash, orders, fog }).toEqual({ hash: waiting.hash, orders: waiting.orders, fog: waiting.fog });
          }
        }
        if (turn === 20) {
          // Reload the tab: the autosave carries on with the same map view.
          await expect.poll(async () => (await newestAutosave(page))?.turn).toBe(20);
          await page.reload();
          await page.getByRole('button', { name: /^Continue/ }).click();
          await expect(page.getByTestId('turn-number')).toHaveText('20', { timeout: 60_000 });
          await clearOverlays(page);
          await mode(page, view);
          expect((await snapshot(page)).hash).toBe(hash);
          await page.evaluate(o => (window as unknown as Host).legatum.getState().editOrders(() => o), orders);
        }
        await page.evaluate(() => (window as unknown as Host).legatum.getState().toggleReady());
        await page.waitForFunction(t => {
          const s = (window as unknown as Host).legatum.getState(), v = s.views?.[0];
          return !s.busy && !!v && (v.turn > t || v.finished);
        }, turn, { timeout: 60_000 });
      }
      await expect(page.locator('dialog.gameover.won')).toBeVisible();
      if (view === '3d') await audit.verdict(false);
      else expect(requests).toEqual([]);
      expect(errors).toEqual([]);
      await page.close();
      return line;
    }
    const played = await match('3d');
    test.info().annotations.push({ type: 'won', description: `turn ${played.at(-1)!.turn}, hash ${played.at(-1)!.hash}` });
    const replay = await match('2d', played);
    expect(replay).toEqual(played);
    console.log('Germany 424286, matching 3D and 2D turn hashes:', played.map(t => [t.turn, t.hash]));
  });

  // Ordered for CI's two-job map-3d split (job 1 runs @long-match then shard 1/3; job 2 runs shards 2/3, 3/3 and online)
  // with longest tests first inside each shard so both jobs and both workers per shard finish together.
  // The store retains a finished animation. Both this solo turn and its replay run at 1×.
  async function waitForFightEnd(page: Page, replay: boolean) {
    await expect.poll(() => page.evaluate(() => {
      const anim = (window as unknown as Host).legatum.getState().anim;
      const queue = anim?.plan?.queue;
      if (!anim || !queue) return null;
      return {
        replay: !!queue.replay, skipped: !!queue.skipped,
        rate: anim.rate, ended: queue.end > 0 && performance.now() - anim.start >= queue.end,
      };
    }), { timeout: 30_000 }).toEqual({ replay, skipped: false, rate: 1, ended: true });
    await expect(page.getByTestId('fight-strip')).toHaveCount(0);
  }

  for (const viewport of desktops) test(`the same attack has the same forecast, order and next-turn hash at ${viewport.width}×${viewport.height}`, async ({ browser, baseURL }) => {
    const { fixture, open } = assaultFixture();
    // The test fixture normally has three human seats. Continue it as solo.
    fixture.players.forEach(p => { p.isHuman = p.id === 0; });
    fixture.setup.players.forEach((p, i) => { p.is_human = i === 0; });
    // Both rivals' offers of Peace are already on the table. An empire can't make a second offer while one is open, so no
    // new one can open over the fight's report, whatever the AI decides.
    const rivals = [1, 2], diplomacy = fixture.diplomacy!;
    diplomacy.proposals = rivals.map(from => ({
      id: ++diplomacy.next_proposal_id, kind: 'Peace', from, to: 0, proposer: from, created_turn: 2, respond_by: 4,
      relation_version: diplomacy.relations.find(r => r.a === 0 && r.b === from)!.version, consents: [from],
    }));
    const game = coreFixture(fixture);
    async function attack(target: '2d' | '3d') {
      const page = await browser.newPage({ baseURL, viewport, reducedMotion: 'no-preference' });
      try {
        const { errors } = await watch(page, baseURL!);
        await page.goto('/?client=wasm');
        const chooser = page.waitForEvent('filechooser');
        await page.getByRole('button', { name: /^Load Game/ }).click();
        await (await chooser).setFiles({ name: 'assault.legatum', mimeType: 'application/json', buffer: Buffer.from(saveFile(game, 2)) });
        await expect(page.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
        const talks = page.getByTestId('peace-talks');
        for (const rival of ['Byzantium', 'Switzerland']) {
          await expect(talks).toHaveAttribute('aria-label', new RegExp(rival));
          await talks.getByRole('button', { name: 'Close', exact: true }).click();
        }
        await expect(talks).toHaveCount(0);
        await clearOverlays(page);
        await requestMode(page, target);
        await mode(page, target);
        // Compare the map's territory picker with the prices in the imported city's own view.
        const prices = await page.evaluate(() => {
          const s = (window as unknown as Host).legatum.getState(), v = s.views![s.seat];
          const city = v.cities.find(c => c.owner === v.me && c.detail && !c.detail.buy_tile_blocker && c.detail.buyable_tiles.length)!;
          s.select({ kind: 'city', id: city.id });
          s.set({ place: { city: city.id, building: null, intent: 'tile', pick: null } });
          return city.detail!.buyable_tiles.map(({ tile, price }) => ({ tile, price }));
        });
        expect(prices.length).toBeGreaterThan(0);
        await expect.poll(() => page.evaluate(() => (window as unknown as Host).legatumMap.place?.prices?.map(({ tile, price }) => ({ tile, price })))).toEqual(prices);
        await page.evaluate(() => (window as unknown as Host).legatum.getState().set({ place: null }));
        const pos = await page.evaluate(id => {
          const s = (window as unknown as Host).legatum.getState();
          const at = s.views![s.seat].units.find(u => u.id === id)!.pos;
          s.select(null);
          s.jumpTo(at);
          return at;
        }, open.first);
        const screen = (hex: Hex) => page.evaluate(h => {
          const p = (window as unknown as Host).legatumMap.toScreen(h);
          const rect = document.querySelector('[data-game-map]')!.getBoundingClientRect();
          return { x: p.x + rect.left, y: p.y + rect.top };
        }, hex);
        // Two reads can agree before the jump starts. This fixture's unit
        // is far enough from every edge for the camera to center it exactly, give or take the height of its ground in 3D.
        // The glide's last frames are already within a thousandth of a pixel, so wait for the stop itself.
        await expect.poll(async () => page.evaluate(h => {
          const p = (window as unknown as Host).legatumMap.toScreen(h);
          const rect = document.querySelector('[data-game-map]')!.getBoundingClientRect();
          return Math.hypot(p.x - rect.width / 2, p.y - rect.height / 2);
        }, pos)).toBeLessThan(target === '2d' ? 1e-9 : 40);
        await expect.poll(async () => { const p = await screen(pos); await page.waitForTimeout(100); return JSON.stringify(p) === JSON.stringify(await screen(pos)); }).toBe(true);
        const at = await screen(pos);
        await page.mouse.click(at.x, at.y);
        await expect.poll(async () => (await snapshot(page)).selection).toEqual({ kind: 'unit', id: open.first });
        await expect.poll(async () => { const p = await screen(open.pos); await page.waitForTimeout(100); return JSON.stringify(p) === JSON.stringify(await screen(open.pos)); }).toBe(true);
        const city = await screen(open.pos);
        await page.mouse.move(city.x, city.y, { steps: 3 });
        const card = page.getByTestId('forecast-assault');
        await expect(card).toContainText('The whole fight at');
        const forecast = await card.innerText();
        const clickAt = await screen(open.pos);
        await page.mouse.click(clickAt.x, clickAt.y, { button: 'right' });
        await expect.poll(async () => (await snapshot(page)).orders[0]).toContainEqual(
          expect.objectContaining({ type: 'MoveUnit', unit: open.first, to: open.pos }),
        );
        const queued = await snapshot(page);
        if (target === '3d') {
          for (const next of ['2d', '3d'] as const) {
            await requestMode(page, next);
            await mode(page, next);
            expect((await snapshot(page)).orders).toEqual(queued.orders);
          }
        }
        await clearOverlays(page);
        await endPlanning(page);
        await expect(page.getByTestId('turn-number')).toHaveText('3', { timeout: 60_000 });
        await mode(page, target);
        const { hash, fog } = await snapshot(page);
        expect(hash).toMatch(/^\d+$/);
        expect(hash).not.toBe(queued.hash);
        expect(errors).toEqual([]);
        await waitForFightEnd(page, false);
        // The first meeting can appear a frame after the fights.
        await expect(page.locator('[data-testid="moment-film"], [data-testid="meeting-takeover"]').first()).toBeVisible();
        await dismissInterstitials(page);
        await clearOverlays(page);
        await page.keyboard.press('l');
        const panel = page.getByRole('complementary', { name: 'Turn report' });
        const notices = panel.locator('.report-group:is([data-category="combat"], [data-category="losses"]) .rline-main');
        await expect(notices.first()).toBeVisible();
        const messages = await notices.allInnerTexts();
        await panel.getByRole('button', { name: 'Close report' }).click();
        const report = await page.evaluate(async at => {
          const store = (window as unknown as Host).legatum, s = store.getState();
          const started = s.replayFight(at), anim = store.getState().anim, queue = anim?.plan?.queue;
          // The replay lasts about a second, and a page can go longer than that without a frame (#4490). So its end waits
          // until a frame finds the strip up. The replay then starts over at its own length.
          let visible = false;
          if (started && anim && queue?.replay) {
            const end = queue.end, giveUp = performance.now() + 20_000;
            queue.end = 60_000;
            while (!visible && store.getState().anim === anim && performance.now() < giveUp) {
              await new Promise(requestAnimationFrame);
              const strip = document.querySelector('[data-testid="fight-strip"]');
              visible = !!strip?.checkVisibility({ visibilityProperty: true }) && strip.clientWidth > 0 && strip.clientHeight > 0;
            }
            queue.end = end;
            // A replay that something else ended or replaced is not started again: that is a failure.
            visible &&= store.getState().anim === anim;
            if (visible) store.setState({ anim: { ...anim, start: performance.now() } });
          }
          return { lines: s.report!.lines[s.seat], events: s.report!.events[s.seat], replay: started && queue?.replay, visible };
        }, open.pos);
        expect(report.lines.length).toBeGreaterThan(0);
        expect(report.replay).toBe(true);
        expect(report.visible).toBe(true);
        await waitForFightEnd(page, true);
        await mode(page, target);
        expect(errors).toEqual([]);
        expect((await snapshot(page)).hash).toBe(hash);
        console.log(target, viewport, 'imported assault hashes', queued.hash, hash);
        return { prices, forecast, orders: queued.orders, hash, fog, report, messages };
      } finally {
        await page.close();
      }
    }
    const flat = await attack('2d');
    expect(await attack('3d')).toEqual(flat);
  });

  test('Settings switches the live map to 3D, remembers it and returns to 2D', async ({ page, baseURL }) => {
    const { requests, errors } = await watch(page, baseURL!);
    for (const target of ['3d', '2d'] as const) {
      // Continue the same save in a fresh document to exercise the saved choice on the second pass.
      await openLateRace(page);
      await clearOverlays(page);
      const current = target === '3d' ? '2d' : '3d';
      await mode(page, current);
      const before = await snapshot(page);
      const group = await mapSettings(page);
      await expect(group.getByRole('button', { name: current.toUpperCase() })).toHaveAttribute('aria-pressed', 'true');
      const quality = page.getByRole('group', { name: 'Graphics quality' });
      if (current === '2d') {
        expect(requests).toEqual([]);
        await expect(quality).toHaveCount(0);
      } else {
        await expect(quality.getByRole('button', { name: 'Low' })).toHaveAttribute('aria-pressed', 'true');
      }
      const choice = group.getByRole('button', { name: target.toUpperCase() });
      await choice.click();
      await expect(choice).toHaveAttribute('aria-pressed', 'true');
      if (target === '3d') {
        await expect(page.getByText('Choose Low if the map runs slowly. It shows less detail.')).toBeVisible();
        await expect(quality.getByRole('button', { name: 'High' })).toHaveAttribute('aria-pressed', 'true');
        await quality.getByRole('button', { name: 'Low' }).click();
      } else {
        await expect(quality).toHaveCount(0);
      }
      await page.getByRole('button', { name: 'Close settings' }).click();
      await mode(page, target);
      expect(game(await snapshot(page))).toEqual(game(before));
    }
    expect(requests).toContain(modulePath);
    expect(requests).toContain(binaryPath);
    await expect(surface(page)).toHaveCount(0);
    await zoom(page);
    expect(errors).toEqual([]);
  });

  transition('an empire that falls goes on to watch, seat by seat', async (page, swap, kept) => {
    const fallen = holdFixture({ teams: [0, 1, 2], noSettler: [1] });
    fallen.players.forEach(p => { p.isHuman = p.id === 1; });
    fallen.setup.players.forEach((p, i) => { p.is_human = i === 1; });
    await resume(page, coreFixture(fallen), 1);
    await requestMode(page, '3d');
    await mode(page, '3d');
    const alive = await snapshot(page);
    await endPlanning(page);
    const watching = page.getByRole('button', { name: 'Watch the rest of the game', exact: true });
    await expect(watching).toBeVisible({ timeout: 60_000 });
    await swap();
    await watching.click();
    const perspective = page.getByTestId('spectator-perspective');
    await expect(perspective).toHaveValue('god');
    if (kept) return;
    await mode(page, '3d');
    const god = await snapshot(page);
    expect(god.fog).not.toEqual(alive.fog);
    for (const next of ['0', '2', 'god']) {
      await perspective.selectOption(next);
      await mode(page, '3d');
      if (next === 'god') expect((await snapshot(page)).fog).toEqual(god.fog);
      else expect((await snapshot(page)).fog).not.toEqual(god.fog);
    }
  });

  // A picture the browser refuses to draw must not stay up: Chrome only says so later, on the device.
  for (const when of ['while 3D opens', 'long after']) test(`a shader refused ${when} gives way to 2D once, and the game goes on`, async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!), backs: string[] = [];
    page.on('console', m => { if (m.text().startsWith('3D map: back to 2D.')) backs.push(m.text()); });
    await losableDevice(page);
    const opening = when === 'while 3D opens';
    await page.addInitScript((broken) => {
      type Shaders = { createShaderModule(d: { code: string }): unknown };
      const w = window as unknown as Host & { GPUDevice: { prototype: Shaders } }, make = w.GPUDevice.prototype.createShaderModule;
      w.breakShaders = broken;
      w.GPUDevice.prototype.createShaderModule = function (d) { return make.call(this, w.breakShaders ? { ...d, code: d.code + '\nbroken' } : d); };
    }, opening);
    await generated(page, true);
    if (!opening) {
      await mode(page, '3d');
      // Neither a warning nor an error that someone was waiting for ends it.
      await page.evaluate(async () => {
        const device = (window as unknown as Host).mapDevice!;
        device.createShaderModule({ code: 'fn f() -> i32 { return 1; return 2; }' });
        device.pushErrorScope('validation');
        device.createShaderModule({ code: 'broken' });
        if (!await device.popErrorScope()) throw Error('The broken shader was accepted');
      });
      await page.waitForTimeout(500);
      await mode(page, '3d');
      await page.evaluate(() => {
        const device = (window as unknown as Host).mapDevice!;
        for (let i = 0; i < 3; i++) device.createShaderModule({ code: 'broken' });
        // A still view submits nothing, and Chrome may sit on the errors until something is submitted.
        device.queue.submit([]);
      });
    }
    await expect(map(page)).toHaveAttribute('data-map-status', 'failed');
    await mode(page, '2d');
    const note = page.locator('.map-stopped');
    await expect(note).toHaveText(opening ? "The 3D map couldn't start. You can try again in Settings." : 'The 3D map stopped. You can try again in Settings.');
    await expect(note).toBeEmpty({ timeout: 12_000 });
    await sendScout(page);
    await endTurn(page, 2);
    await mode(page, '2d');
    await expect(note).toBeEmpty();
    expect(backs).toHaveLength(1);
    const group = await mapSettings(page), dialog = page.getByRole('dialog', { name: 'Settings', exact: true });
    await expect(dialog.getByRole('status')).toHaveText(/^The 3D map (couldn't start|stopped)\. /);
    // The player may ask again, and gets 3D once the browser takes the shaders.
    await page.evaluate(() => { (window as unknown as Host).breakShaders = false; });
    await group.getByRole('button', { name: '3D' }).click();
    await page.getByRole('button', { name: 'Close settings' }).click();
    await mode(page, '3d');
    await endTurn(page, 3);
    await mode(page, '3d');
    expect(backs).toHaveLength(1);
    expect(errors.filter(e => !/WGSL|ShaderModule|Pipeline/.test(e))).toEqual([]);
  });

  transition('a video being recorded never holds another perspective', async (page, swap, kept) => {
    await observe(page);
    await requestMode(page, '3d');
    await mode(page, '3d');
    await page.getByTestId('obs-record').click();
    await expect(map(page)).toHaveAttribute('data-map-recording', '');
    const recorded = () => page.evaluate(() => (window as unknown as { mapAudit: { recorded: number } }).mapAudit.recorded);
    await expect.poll(recorded).toBeGreaterThan(0);
    await swap();
    for (const next of kept ? ['1'] : ['1', '0', 'god']) {
      const count = await recorded();
      await page.getByTestId('obs-perspective').selectOption(next);
      if (kept) continue;
      await mode(page, '3d');
      await expect.poll(recorded).toBeGreaterThan(count);
    }
    if (kept) await expect.poll(() => page.evaluate(() => (window as unknown as { mapAudit: { stale: string[] } }).mapAudit.stale
      .some(s => s.startsWith('recording')))).toBe(true);
  });

  transition('a perspective change while the GPU is held shows nothing of the last view', async (page, swap, kept) => {
    const warnings: string[] = [];
    page.on('console', m => { if (m.text().startsWith('3D map: back to 2D.')) warnings.push(m.text()); });
    await holdable(page);
    await observe(page);
    await requestMode(page, '3d');
    await mode(page, '3d');
    const god = await snapshot(page);
    for (const next of ['1', '0', 'god']) {
      await map(page).evaluate(async () => {
        const layer = document.querySelector<HTMLCanvasElement>('canvas[data-map-surface="3d"]');
        if (!layer) throw new Error('No active 3D surface');
        // The new perspective can already have both slots in use. Fence those submissions before
        // installing the hold, but install it synchronously so no later submission escapes it.
        type Context = { getConfiguration(): { device: { queue: { onSubmittedWorkDone(): Promise<void> } } } };
        const gpu = layer.getContext('webgpu') as unknown as Context;
        const prior = gpu.getConfiguration().device.queue.onSubmittedWorkDone();
        const count = await (window as unknown as Host).holdGpu(prior);
        if (!layer.isConnected) throw new Error('3D surface retired while filling the GPU queue');
        if (count !== 2) throw new Error(`Held ${count} of 2 frames`);
      }).catch(async error => {
        const status = await map(page).evaluate(el => [el.dataset.mapMode, el.dataset.mapStatus].join('/'));
        throw new Error(`Before switching to ${next} (${status}): ${error.message} ${warnings.join(' ')}`);
      });
      await swap();
      await page.getByTestId('obs-perspective').evaluate((el: HTMLSelectElement, value) => {
        el.value = value;
        el.dispatchEvent(new Event('change', { bubbles: true }));
        return new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
      }, next);
      await page.evaluate(() => (window as unknown as Host).releaseGpu());
      if (kept) return;
      await mode(page, '3d');
      const state = await snapshot(page);
      expect(state.hash).toBe(god.hash);
      if (next === 'god') expect(state.fog).toEqual(god.fog);
      else expect(state.fog).not.toEqual(god.fog);
    }
  });

  test('cancel an in-flight import and preserve fog, selection and anchors across retries', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    let resume!: () => void;
    const held = new Promise<void>(resolve => { resume = resolve; });
    await page.route('**' + modulePath, async route => { await held; await route.fallback(); });
    await openLateRace(page);
    await clearOverlays(page);
    const incoming = page.waitForRequest('**' + modulePath);
    await requestMode(page, '3d');
    await incoming;
    await expect(map(page)).toHaveAttribute('data-map-status', 'loading');
    await requestMode(page, '2d');
    const done = page.waitForResponse('**' + modulePath);
    resume();
    await (await done).finished();
    await expect(map(page)).toHaveAttribute('data-map-status', 'off');
    await mode(page, '2d');
    await page.evaluate(() => {
      const s = (window as unknown as Host).legatum.getState(), v = s.views![s.seat];
      s.select({ kind: 'city', id: v.cities.find(c => c.owner === v.me)!.id });
    });
    await expect(page.locator('.city-panel')).toBeVisible();
    const before = await snapshot(page);
    expect(new Set(before.fog).size).toBe(3);

    for (const target of ['3d', '2d', '3d', '2d'] as const) {
      await requestMode(page, target);
      await mode(page, target);
      if (target === '2d') {
        // Retirement removes the GPU layer immediately. The next painted frame publishes its banner geometry.
        await page.evaluate(() => new Promise<void>(resolve => requestAnimationFrame(() => resolve())));
      }
      if (target === '2d') expect(await snapshot(page)).toEqual(before);
      else expect(game(await snapshot(page))).toEqual(game(before));
    }
    expect(errors).toEqual([]);
  });

  for (const viewport of desktops) test(`tile edges, keys, lenses and the minimap answer the same in 2D and 3D at ${viewport.width}×${viewport.height}`, async ({ page, baseURL }) => {
    await page.setViewportSize(viewport);
    const { errors } = await watch(page, baseURL!);
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await openLateRace(page);
    await clearOverlays(page);
    // One of the player's units alone on open ground, so a pick just past any edge is not this unit.
    const unit = await page.evaluate(() => {
      const s = (window as unknown as Host).legatum.getState(), v = s.views![s.seat];
      const same = (a: Hex, b: Hex) => a.q === b.q && a.r === b.r;
      const u = v.units.find(u => u.owner === v.me && !v.cities.some(c => same(c.pos, u.pos)) && !v.units.some(o => o.id !== u.id && same(o.pos, u.pos)))!;
      return { id: u.id, pos: u.pos };
    });
    const center = async () => {
      await page.evaluate(at => { const s = (window as unknown as Host).legatum.getState(); s.select(null); s.jumpTo(at); }, unit.pos);
      await expect.poll(() => page.evaluate(h => {
        const p = (window as unknown as Host).legatumMap.toScreen(h), r = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return Math.hypot(p.x - r.width / 2, p.y - r.height / 2);
      }, unit.pos)).toBeLessThan(40);
      await expect.poll(async () => { const a = await camera(); await page.waitForTimeout(100); return JSON.stringify(a) === JSON.stringify(await camera()); }).toBe(true);
    };
    const selection = () => page.evaluate(() => (window as unknown as Host).legatum.getState().selection);
    const camera = () => page.evaluate(() => { const { x, y } = (window as unknown as Host).legatumMap.camera; return { x: Math.round(x), y: Math.round(y) }; });
    async function hands() {
      await center();
      // Just inside, then just outside, the middle of each of the six edges, wherever the ground there shows.
      const picks: boolean[][] = [];
      for (const [q, r] of [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]]) {
        const row: boolean[] = [];
        for (const t of [0.48, 0.52]) {
          // Picking St. Gallen can move the camera to reveal its banner. Clear the selection
          // and project each point anew once the displayed map has caught up.
          await page.evaluate(async () => {
            (window as unknown as Host).legatum.getState().select(null);
            await new Promise(requestAnimationFrame);
          });
          const point = await page.waitForFunction(h => {
            const m = (window as unknown as Host).legatumMap, { x, y, zoom } = m.visibleCamera;
            if (m.camera.x !== x || m.camera.y !== y || m.camera.zoom !== zoom) return null;
            const p = m.toScreen(h), box = document.querySelector('[data-game-map]')!.getBoundingClientRect();
            return { x: box.left + p.x, y: box.top + p.y };
          }, { q: unit.pos.q + q * t, r: unit.pos.r + r * t });
          const { x, y } = (await point.jsonValue())!;
          await page.mouse.click(x, y);
          const got = await selection();
          row.push(got?.kind === 'unit' && got.id === unit.id);
        }
        picks.push(row);
      }
      await center();
      await map(page).focus();
      const still = await camera();
      await page.keyboard.press('ArrowRight', { delay: 200 });
      await expect.poll(async () => (await camera()).x).toBeGreaterThan(still.x);
      const lenses: Record<string, unknown> = {};
      const radios = page.getByRole('radiogroup', { name: 'Map lens' }).getByRole('radio');
      const yields = page.locator('[data-overlay="yields"]');
      await yields.click();
      await expect(yields).toBeChecked();
      await yields.click();
      await expect(yields).not.toBeChecked();
      expect(await radios.count()).toBeGreaterThanOrEqual(2);
      for (let i = await radios.count() - 1; i >= 0; i--) {
        const lens = radios.nth(i);
        await lens.click();
        await expect(lens).toBeChecked();
        lenses[await lens.innerText()] = await page.evaluate(() => (window as unknown as { legatumMap: { lensTiles?: unknown[] } }).legatumMap.lensTiles?.length ?? 0);
      }
      const minimap = page.getByTestId('minimap-canvas'), box = (await minimap.boundingBox())!;
      await minimap.click({ position: { x: box.width * 0.3, y: box.height * 0.4 } });
      await expect.poll(async () => { const a = await camera(); await page.waitForTimeout(100); return JSON.stringify(a) === JSON.stringify(await camera()); }).toBe(true);
      return { picks, lenses, jumped: await camera() };
    }
    const coverage = await page.evaluate(() => {
      const s = (window as unknown as Host).legatum.getState(), v = s.views![s.seat];
      const unique = (values: unknown[]) => [...new Set(values.filter(x => x != null))].sort();
      return {
        terrain: unique(v.tiles.map(t => t.terrain)), improvements: unique(v.tiles.map(t => t.improvement?.kind)),
        resources: unique(v.tiles.map(t => t.resource)), eras: unique(v.players.map(p => p.era)),
        factions: unique(v.players.map(p => p.faction)), units: unique(v.units.map(u => u.kind)),
      };
    });
    for (const values of Object.values(coverage)) expect(values.length).toBeGreaterThan(0);
    console.log('Turn 203 save contents in the player view');
    console.table(coverage);
    const flat = await hands();
    expect(flat.picks).toEqual(Array(6).fill([true, false]));
    await requestMode(page, '3d');
    await mode(page, '3d');
    expect(await hands()).toEqual(flat);
    await mode(page, '3d');
    // The table's own buttons, pressed where they stand on the screen.
    const stance = () => page.evaluate(() => { const { lean, turn } = (window as unknown as Host).legatumMap.camera.table!; return [lean, turn]; });
    for (const [name, lean, turn] of [['Turn right', 50, -30], ['View from the side', 40, -30], ['Turn left', 40, 0], ['View from above', 50, 0], ['Turn left', 50, 30]] as const) {
      await page.getByRole('button', { name, exact: true }).click();
      await expect.poll(stance).toEqual([lean, turn]);
    }
    await page.getByRole('button', { name: 'Reset view', exact: true }).click();
    await expect.poll(stance).toEqual([50, 0]);
    expect(errors).toEqual([]);
  });

  test('the side panels say the same and keep their size in 2D and 3D', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    const panels = () => page.evaluate(() => ['.sidebar-scroll', '.turn-details', '.turn-action-dock'].map(s => {
      const el = document.querySelector<HTMLElement>('.right-sidebar ' + s)!, { x, y, width, height } = el.getBoundingClientRect();
      return { s, x, y, width, height, text: el.innerText };
    }));
    await openLateRace(page);
    await clearOverlays(page);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    for (const size of desktops) {
      await page.setViewportSize(size);
      await requestMode(page, '2d');
      await mode(page, '2d');
      const painted = await panels();
      expect(painted.every(p => p.text)).toBe(true);
      await requestMode(page, '3d');
      await mode(page, '3d');
      expect(await panels()).toEqual(painted);
    }
    expect(errors).toEqual([]);
  });

  test('slow GPU completion coalesces redraws and a stuck queue returns to 2D', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    await generated(page, true);
    await mode(page, '3d');
    await page.evaluate(() => localStorage.setItem('legatum.map-view.v1', '3d'));
    const before = await snapshot(page);
    // Delay notifications only. Actual draws, GPU work and the animation
    // loop still execute. Count the frames drawn independently.
    const sample = await page.evaluate(async () => {
      type Queue = { onSubmittedWorkDone(): Promise<void> };
      type Context = { getCurrentTexture(): unknown };
      const w = window as unknown as Host & { GPUQueue: { prototype: Queue }; GPUCanvasContext: { prototype: Context } };
      const q = w.GPUQueue.prototype, screen = w.GPUCanvasContext.prototype;
      const frame = screen.getCurrentTexture, done = q.onSubmittedWorkDone;
      let count = 0, release!: () => void;
      const hold = new Promise<void>(resolve => { release = resolve; });
      screen.getCurrentTexture = function () { count++; return frame.call(this); };
      q.onSubmittedWorkDone = async function () { await done.call(this); await hold; };
      const layer = document.querySelector('[data-map-surface="3d"]')!;
      const tick = () => new Promise<void>(resolve => {
        w.legatumMap.redraw();
        requestAnimationFrame(() => resolve());
      });
      for (let i = 0; i < 10; i++) await tick();
      const held = count, connected = layer.isConnected;
      release();
      for (let i = 0; i < 10 && count === held; i++) await tick();
      const resumed = count > held && layer.isConnected;
      q.onSubmittedWorkDone = () => new Promise<void>(() => {});
      for (let i = 0; i < 6; i++) await tick();
      return { held, connected, resumed };
    });
    expect(sample).toEqual({ held: 2, connected: true, resumed: true });
    await expect(map(page)).toHaveAttribute('data-map-status', 'failed');
    await mode(page, '2d');
    expect(await savedChoice(page)).toBe('3d');
    expect(game(await snapshot(page))).toEqual(game(before));
    expect(errors).toEqual([]);
  });

  for (const viewport of desktops) test(`the query flag starts the generated map and device loss preserves play at ${viewport.width}×${viewport.height}`, async ({ page, baseURL }) => {
    await page.setViewportSize(viewport);
    const { requests, errors } = await watch(page, baseURL!);
    await losableDevice(page);
    await generated(page, true);
    await mode(page, '3d');
    expect(requests).toContain(modulePath);
    const center = () => page.evaluate(() => (window as unknown as Host).legatumMap.camera.x);
    const initial = await center();
    await page.mouse.move(viewport.width / 2, viewport.height / 2);
    await page.mouse.down();
    await page.mouse.move(viewport.width / 2 + 120, viewport.height / 2 + 30, { steps: 10 });
    await page.mouse.up();
    await expect.poll(center).not.toBe(initial);
    const before = await snapshot(page);
    // Loss restores the last frame shown. The final drag request can sit unchanged behind a busy GPU.
    const { x, y, zoom: scale } = before.camera;
    await expect.poll(() => page.evaluate(() => (window as unknown as Host).legatumMap.visibleCamera))
      .toEqual({ x, y, zoom: scale });
    await page.evaluate(() => (window as unknown as Host).loseMapDevice!());
    await expect(map(page)).toHaveAttribute('data-map-status', 'failed');
    await mode(page, '2d');
    // The minimap loses its table controls, then gains them again. Check beyond
    // the selection reveal delay (420 ms) and glide (300 ms) on each side.
    await page.waitForTimeout(800);
    expect(game(await snapshot(page))).toEqual(game(before));
    await requestMode(page, '3d');
    await mode(page, '3d');
    await page.waitForTimeout(800);
    expect(game(await snapshot(page))).toEqual(game(before));
    await zoom(page);
    expect(errors).toEqual([]);
  });

  // The page drops the whole picture when a packet is refused: the upload tests below.
  test('the renderer shows fog, forgets land that is taken away, and refuses a bad packet', async ({ page, baseURL }) => {
    const { errors, requests } = await watch(page, baseURL!);
    await page.goto('/');
    const result = await page.evaluate(async ({ url, wasm }) => {
      const module = await import(url);
      await module.default({ module_or_path: new Request(wasm) });
      const canvas = document.createElement('canvas'), copy = document.createElement('canvas');
      const w = canvas.width = copy.width = 192, h = canvas.height = copy.height = 128;
      document.body.append(canvas);
      const ctx = copy.getContext('2d', { willReadFrequently: true })!;
      const renderer = await module.open_map(canvas, () => {}, false);
      await (window as unknown as { mapTurn(map: object): Promise<void> }).mapTurn(renderer);
      const draw = async () => {
        for (let attempt = 0; attempt < 120; attempt++) {
          await new Promise(requestAnimationFrame);
          renderer.set_view(0, 0, 2, 90, 0, w, h);
          if (!renderer.draw_view(w, h, 0) || renderer.painting()) continue;
          ctx.drawImage(canvas, 0, 0);
          return ctx.getImageData(0, 0, w, h).data;
        }
        throw new Error('No submitted frame');
      };
      const equal = (a: Uint8ClampedArray, b: Uint8ClampedArray) => a.every((v, i) => v === b[i]);
      const upload = (tile: unknown) => renderer.update(JSON.stringify({ format: 8, seat: 0, size: [1, 1], tiles: [tile] }));
      try {
        upload(null);
        const blank = await draw();
        upload(['Grassland', true, 0]);
        const visible = await draw();
        upload(['Grassland', false, 0]);
        const hidden = await draw();
        upload(null);
        const forgotten = equal(blank, await draw());
        renderer.update(JSON.stringify({ format: 8, seat: 0, size: [128, 128], tiles: Array(128 * 128).fill(null) }));
        if (!equal(blank, await draw())) throw Error('Expected legal maximum map to be unexplored');
        // Exact tile counts distinguish the axis limit from a length mismatch.
        const long = [[129, 1], [1, 129]].map(size => JSON.stringify({ format: 8, seat: 0, size, tiles: Array(129).fill(null) }));
        const bad = ['{', '{"format":8,"seat":0,"size":[1,1],"tiles":[["Grassland",true,64]]}', '{"format":8,"seat":0,"size":[1,1],"tiles":[null],"units":[]}', ...long];
        for (const json of bad) {
          let refused: unknown;
          try { renderer.update(json); }
          catch (error) { refused = error; }
          if (typeof refused !== 'string' || !refused || (long.includes(json) && refused !== 'Invalid map size')) throw new Error('Not refused: ' + json.slice(0, 80));
        }
        upload(['Grassland', true, 0]);
        return { visible: !equal(visible, blank), fog: !equal(hidden, visible) && !equal(hidden, blank),
          forgotten, restored: equal(visible, await draw()) };
      } finally {
        renderer.free();
        canvas.remove();
      }
    }, { url: modulePath, wasm: binaryPath });
    expect(requests).toContain(modulePath);
    expect(result).toEqual({ visible: true, fog: true, forgotten: true, restored: true });
    expect(errors).toEqual([]);
  });

  test('a perspective change drops the previous map, even when both views belong to player zero', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    // Observe the actual JSON sent to Rust. Keep the original module, WASM and rendering calls.
    let release!: () => void;
    const pending = new Promise<void>(resolve => { release = resolve; });
    await page.route('**' + modulePath, async route => {
      const response = await route.fetch();
      await pending;
      // The built file may rename the class inside; its export keeps the name.
      const original = JSON.stringify(modulePath + '?original');
      const monitor = `
        export * from ${original};
        export { default } from ${original};
        import { WebMap } from ${original};
        window.uploads = [];
        for (const method of ['update', 'update_cities']) {
          const upload = WebMap.prototype[method];
          WebMap.prototype[method] = function (...args) {
            const s = window.legatum.getState();
            const v = s.views[s.seat], wonders = [], resources = [];
            const drawn = new Set(['Stone', 'Copper', 'Iron', 'Coal', 'Niter', 'Silicon']);
            const tiles = v.tiles.map((t, i) => {
              if (!t.explored) return null;
              if (t.wonder) wonders.push([i, t.wonder]);
              if (t.resource && drawn.has(t.resource)) resources.push([i, t.resource]);
              return [t.terrain, t.visible, [0, 5, 4, 3, 2, 1].reduce((all, side, d) => (t.river ?? 0) >> d & 1 ? all | 1 << side : all, 0)];
            });
            // Compare the entire wire value so even extra fields or duplicate keys fail.
            const expected = { format: 8, seat: v.me, size: [v.width, v.height], tiles, ...(wonders.length ? { wonders } : {}), ...(resources.length ? { resources } : {}) };
            let matches = args.length === 1;
            if (method === 'update_cities') {
              // This paused observer has no replay reservations. Only cities on
              // explored ground may supply the ten public placement fields.
              const sites = [];
              for (const c of v.cities) {
                const i = c.pos.r * v.width + Math.floor(c.pos.r / 2) + c.pos.q;
                const t = v.tiles[i];
                if (!t?.explored) continue;
                const p = v.players.find(player => player.id === c.owner);
                const tier = c.population >= 13 ? 3 : c.population >= 8 ? 2 : c.population >= 4 ? 1 : 0;
                const walls = !c.walls ? (c.walls_building ? 5 : 0)
                  : p.faction === 'Switzerland' ? 4 : Math.min(4, Math.max(1, c.walls_level ?? 1));
                const hurt = 1 - c.hp / c.max_hp, burnt = hurt >= 1 ? 4 : hurt > .5 ? 3 : hurt > .35 ? 2 : hurt > .02 ? 1 : 0;
                sites.push([i, c.id, tier, p.era, p.faction, walls, walls ? (t.road ?? 0) & 63 : 0, burnt, ${JSON.stringify(PENNANTS)}[p.faction], Math.min(255, c.population)]);
              }
              sites.sort((a, b) => a[0] - b[0]);
              matches &&= args[0] === JSON.stringify([v.me, sites]);
            } else {
              matches &&= args[0] === JSON.stringify(expected);
            }
            window.uploads.push({ perspective: String(s.observer.perspective), me: method === 'update' ? JSON.parse(args[0]).seat : JSON.parse(args[0])[0], matches });
            return upload.apply(this, args);
          };
        }`;
      await route.fulfill({ response, body: monitor });
    });
    await observe(page);
    const perspective = page.getByTestId('obs-perspective');
    const full = await snapshot(page);
    const incoming = page.waitForRequest('**' + modulePath);
    await requestMode(page, '3d');
    await incoming;
    await perspective.selectOption('1');
    await expect(map(page)).toHaveAttribute('data-map-status', 'loading');
    await expect(surface(page)).toHaveCount(0);
    release();
    await mode(page, '3d');
    const uploads = () => page.evaluate(() => (window as unknown as Host).uploads);
    expect(await uploads()).toEqual(Array(2).fill({ perspective: '1', me: 1, matches: true }));
    const first = await snapshot(page);
    expect(first.fog).not.toEqual(full.fog);
    for (const next of ['god', '0', '1']) {
      const count = (await uploads()).length;
      const previous = await surface(page).elementHandle();
      await perspective.selectOption(next);
      // Check before the next paint rather than waiting for a replacement to arrive.
      expect(await previous!.evaluate(node => new Promise<boolean>(resolve =>
        requestAnimationFrame(() => resolve(node.isConnected))))).toBe(false);
      await mode(page, '3d');
      await expect(surface(page)).toHaveCount(1);
      const log = await uploads();
      expect(log.length).toBeGreaterThan(count);
      for (const row of log.slice(count)) {
        expect(row).toEqual({ perspective: next, me: Number(next === 'god' ? 0 : next), matches: true });
      }
      expect(log.every(row => row.matches)).toBe(true);
      const state = await snapshot(page);
      expect(state.hash).toBe(full.hash);
      if (next === 'god') expect(state.fog).toEqual(full.fog);
      if (next === '0') {
        expect(state.fog).not.toEqual(full.fog);
        expect(state.fog).not.toEqual(first.fog);
      }
      if (next === '1') expect(state.fog).toEqual(first.fog);
    }
    expect(errors).toEqual([]);
  });

  // The Last Bridge has one free approach. Both maps must send the Spearman by that exact route.
  for (const viewport of desktops) test(`Last Bridge path in 2D and 3D at ${viewport.width}×${viewport.height}`, async ({ page, baseURL }) => {
    await page.setViewportSize(viewport);
    const { errors } = await watch(page, baseURL!);
    const { fixture, attackers, cityPos, free, rightmost } = lastBridgeFixture();
    fixture.players.forEach(p => { p.isHuman = p.id === 0; });
    fixture.setup.players.forEach((p, i) => { p.is_human = i === 0; });
    await resume(page, coreFixture(fixture), 2);
    for (const target of ['2d', '3d'] as const) {
      await requestMode(page, target);
      await mode(page, target);
      await page.evaluate(({ attackers, cityPos, rightmost }) => {
        const s = (window as unknown as Host).legatum.getState();
        s.editOrders(() => attackers.map(unit => ({ type: 'MoveUnit' as const, unit, to: cityPos })));
        s.select({ kind: 'unit', id: rightmost }, true);
      }, { attackers, cityPos, rightmost });
      // Where the city shows, once the picture has caught up with the camera. The 3D map can hold its last picture while
      // the camera glides to the selected unit, so a picture that stands still is not enough.
      const point = () => page.evaluate(async h => {
        for (let i = 0; i < 2; i++) await new Promise(resolve => requestAnimationFrame(resolve));
        const m = (window as unknown as Host).legatumMap, { x, y, zoom } = m.visibleCamera;
        if (m.camera.x !== x || m.camera.y !== y || m.camera.zoom !== zoom) return null;
        const p = m.toScreen(h);
        const canvas = document.querySelector('[data-game-map]')!, box = canvas.getBoundingClientRect();
        const at = { x: box.left + p.x, y: box.top + p.y };
        // Moving the mouse over the unit panel would cancel the glide that uncovers the city.
        return document.elementFromPoint(at.x, at.y) === canvas ? at : null;
      }, cityPos);
      let at = { x: 0, y: 0 };
      await expect.poll(async () => {
        const aim = await point();
        if (!aim) return false;
        await page.mouse.move(aim.x + 12, aim.y + 12);
        await page.mouse.move(aim.x, aim.y);
        await page.waitForTimeout(100);
        const next = await point();
        if (next?.x !== aim.x || next.y !== aim.y) return false;
        at = aim;
        return page.locator('.forecast').isVisible();
      }).toBe(true);
      await expect(page.getByTestId('route-warning')).toHaveCount(0);
      await page.mouse.click(at.x, at.y, { button: 'right' });
      await expect.poll(async () => (await snapshot(page)).orders[0]).toContainEqual(
        { type: 'MoveUnitPath', unit: rightmost, to: cityPos, path: [free, cityPos] });
      await mode(page, target);
      await page.mouse.move(4, 20);
    }
    expect(errors).toEqual([]);
  });

  test('a late game asks nothing of the GPU before 3D, and leaves 2D exactly as it was', async ({ page, baseURL }) => {
    const { requests, errors } = await watch(page, baseURL!);
    await openLateRace(page);
    await clearOverlays(page);
    await mode(page, '2d');
    expect(requests).toEqual([]);
    const before = await snapshot(page);
    expect([before.turn, before.seat]).toEqual([203, 0]);
    await requestMode(page, '3d');
    await mode(page, '3d');
    await requestMode(page, '2d');
    await mode(page, '2d');
    // Leaving 3D repaints the flat map and its banners before the page reports 2D.
    expect(await snapshot(page)).toEqual(before);
    expect(errors).toEqual([]);
  });

  for (const fault of ['terrain', 'cities', 'oversize'] as const) {
    test('an active 3D map retires before paint on rejected upload and retries the current view - ' + fault, async ({ page, baseURL }) => {
      const { errors, requests } = await watch(page, baseURL!);
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await generated(page, false);
      const order = await page.evaluate(() => {
        const s = (window as unknown as Host).legatum.getState(), v = s.views![s.seat];
        const tech = v.research.available.find(t => t.tech !== v.research.current)!.tech;
        const next = { type: 'SetResearch' as const, tech };
        if (s.client!.validate(v.me, [next]).length) throw Error('Expected legal research');
        s.editOrders(() => [next]);
        return next;
      });
      await requestMode(page, '3d');
      await mode(page, '3d');
      expect(requests).toContain(modulePath);
      await page.evaluate(() => localStorage.setItem('legatum.map-view.v1', '3d'));
      const before = await snapshot(page);
      expect(before.orders[before.seat]).toEqual([order]);

      await page.evaluate(async ({ url, fault, pennants }) => {
        const proto = (await import(url)).WebMap.prototype;
        const store = (window as unknown as Host).legatum, s = store.getState();
        const views = [...s.views!], v = views[s.seat], fresh = s.client!.view(v.me);
        if (fresh.tiles === v.tiles || JSON.stringify(fresh) !== JSON.stringify(v)) throw Error('Expected fresh seat projection');
        const drawn = new Set(['Stone', 'Copper', 'Iron', 'Coal', 'Niter', 'Silicon']);
        const wonders: [number, string][] = [];
        const resources: [number, string][] = [];
        const tiles = v.tiles.map((t, i) => {
          if (!t.explored) return null;
          if (t.wonder) wonders.push([i, t.wonder]);
          if (t.resource && drawn.has(t.resource)) resources.push([i, t.resource]);
          return [t.terrain, t.visible, [0, 5, 4, 3, 2, 1].reduce((all, side, d) => ((t.river ?? 0) >> d & 1 ? all | 1 << side : all), 0)];
        });
        const packet = { format: 8, seat: v.me, size: [v.width, v.height], tiles, ...(wonders.length ? { wonders } : {}), ...(resources.length ? { resources } : {}) };
        // No replay holds in this stationary opening. Use the same public fields as the perspective probe.
        const sites: [number, number, number, number, string, number, number, number, number[], number][] = [];
        for (const c of v.cities) {
          const i = c.pos.r * v.width + Math.floor(c.pos.r / 2) + c.pos.q;
          const t = v.tiles[i];
          if (!t?.explored) continue;
          const p = v.players.find(player => player.id === c.owner)!;
          const tier = c.population >= 13 ? 3 : c.population >= 8 ? 2 : c.population >= 4 ? 1 : 0;
          const walls = !c.walls ? (c.walls_building ? 5 : 0)
            : p.faction === 'Switzerland' ? 4 : Math.min(4, Math.max(1, c.walls_level ?? 1));
          const hurt = 1 - c.hp / c.max_hp, burnt = hurt >= 1 ? 4 : hurt > .5 ? 3 : hurt > .35 ? 2 : hurt > .02 ? 1 : 0;
          sites.push([i, c.id, tier, p.era, p.faction, walls, walls ? (t.road ?? 0) & 63 : 0, burnt, pennants[p.faction]!, Math.min(255, c.population)]);
        }
        sites.sort((a, b) => a[0] - b[0]);
        if (!sites.length) throw Error('Expected visible capital');
        const expected = { update: JSON.stringify(packet), update_cities: JSON.stringify([v.me, sites]) };
        const old = document.querySelector('canvas[data-map-surface="3d"]')!;
        const canvas = document.querySelector<HTMLCanvasElement>('canvas.map-canvas')!;
        const retired = () => !old.isConnected && canvas.dataset.mapMode === '2d' && canvas.dataset.mapStatus === 'failed';
        const audit = { active: false, rejected: false, beforePaint: false, nextFrame: false,
          reattached: false, attempts: 0, restored: false };
        Reflect.set(window, 'uploadAudit', audit);
        new MutationObserver(records => {
          for (const record of records) record.addedNodes.forEach(node => {
            if (node.contains(old)) audit.reattached = true;
          });
        }).observe(document.documentElement, { childList: true, subtree: true });
        const method = fault === 'cities' ? 'update_cities' : 'update', upload = proto[method];
        // A packet the renderer already holds is not sent again. Draw a view with another river and a bigger capital first, so the engine's own is news.
        let stood = false;
        proto[method] = function (json: string) { upload.call(this, json); stood = json !== expected[method]; };
        const river = v.tiles.findIndex(t => t.explored), other = [...views];
        other[s.seat] = { ...v, tiles: v.tiles.map((t, i) => i === river ? { ...t, river: (t.river ?? 0) ^ 1 } : t), cities: v.cities.map(c => ({ ...c, population: c.population + 8 })) };
        s.set({ views: other });
        while (!stood) {
          (window as unknown as Host).legatumMap.redraw();
          await new Promise(resolve => requestAnimationFrame(resolve));
        }
        let failed: unknown;
        proto[method] = function (json: string) {
          const current = store.getState().views![s.seat] === fresh && json === expected[method] && arguments.length === 1;
          if (++audit.attempts === 1) {
            failed = this;
            audit.active = current && old.isConnected && canvas.dataset.mapStatus === 'active' && canvas.dataset.mapMode === '3d';
            // Preserve all original indices and natural wonders. Only the width is out of bounds.
            const invalid = fault === 'oversize'
              ? JSON.stringify({ ...packet, size: [129, v.height], tiles: [...tiles, ...Array((129 - v.width) * v.height).fill(null)] })
              : fault === 'cities' ? '[' : '{';
            try { return upload.call(this, invalid); }
            catch (error) {
              audit.rejected = typeof error === 'string' && (fault === 'oversize'
                ? error === 'Invalid map size' : /EOF while parsing/.test(error));
              queueMicrotask(() => { audit.beforePaint = retired(); });
              requestAnimationFrame(() => { audit.nextFrame = retired(); });
              throw error;
            }
          }
          upload.call(this, json);
          audit.restored = current && this !== failed && !old.isConnected;
        };
        // A full GPU holds the picture and sends nothing. Publish once it is free.
        let live: { busy(): boolean } | undefined;
        const draw = proto.draw_view;
        proto.draw_view = function (...args: unknown[]) { live = this; return draw.apply(this, args); };
        while (!live || live.busy()) {
          (window as unknown as Host).legatumMap.redraw();
          await new Promise(resolve => requestAnimationFrame(resolve));
        }
        proto.draw_view = draw;
        // Re-publish the engine's own immutable projection. Seat, game, camera and orders stay put.
        views[s.seat] = fresh;
        s.set({ views });
      }, { url: modulePath, fault, pennants: PENNANTS });
      await expect(map(page)).toHaveAttribute('data-map-status', 'failed');
      await mode(page, '2d');
      await expect(surface(page)).toHaveCount(0);
      const audit = () => page.evaluate(() => Reflect.get(window, 'uploadAudit'));
      const failure = { active: true, rejected: true, beforePaint: true, nextFrame: true,
        reattached: false, attempts: 1, restored: false };
      await expect.poll(audit).toEqual(failure);
      expect(game(await snapshot(page))).toEqual(game(before));
      expect(await savedChoice(page)).toBe('3d');
      await requestMode(page, '3d');
      await mode(page, '3d');
      await expect(surface(page)).toHaveCount(1);
      expect(game(await snapshot(page))).toEqual(game(before));
      await zoom(page);
      await mode(page, '3d');
      expect(await audit()).toEqual({ ...failure, attempts: 2, restored: true });
      expect(errors).toEqual([]);
    });
  }

  transition('the device is lost while a turn plays', async (page, swap, kept) => {
    await losableDevice(page);
    await generated(page, true);
    await mode(page, '3d');
    await sendScout(page);
    const playing = page.evaluate(() => new Promise<boolean>(resolve => {
      const w = window as unknown as Host;
      const stop = w.legatum.subscribe(s => {
        if (!s.anim) return;
        stop();
        // Lose it a few frames in, with the Scout between two tiles.
        setTimeout(() => { resolve(!!w.legatum.getState().anim); w.loseMapDevice!(); }, 100);
      });
    }));
    await swap();
    await endTurn(page, 2);
    expect(await playing).toBe(true);
    await expect(map(page)).toHaveAttribute('data-map-status', 'failed');
    if (!kept) await mode(page, '2d');
    // The game goes on in 2D, and the player can ask for 3D again.
    await sendScout(page);
    await endTurn(page, 3);
  }, true);

  transition('loading another game with 3D on shows nothing of the last one', async (page, swap, kept) => {
    const { fixture } = assaultFixture();
    fixture.players.forEach(p => { p.isHuman = p.id === 0; });
    fixture.setup.players.forEach((p, i) => { p.is_human = i === 0; });
    await generated(page, true);
    await mode(page, '3d');
    const before = await snapshot(page);
    await page.getByRole('button', { name: 'Menu', exact: true }).click();
    const chooser = page.waitForEvent('filechooser');
    await swap();
    await page.getByRole('button', { name: /^Load from file/ }).click();
    await (await chooser).setFiles({ name: 'other.legatum', mimeType: 'application/json', buffer: Buffer.from(saveFile(coreFixture(fixture), 2)) });
    await page.getByTestId('replace-game').getByRole('button', { name: 'Load the file' }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
    if (kept) return;
    await mode(page, '3d');
    expect((await snapshot(page)).hash).not.toBe(before.hash);
  });

  // A picture with see-through colour is shown differently from browser to browser.
  test('the 3D picture is opaque', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    await page.addInitScript(() => {
      type Gpu = { canvas: HTMLCanvasElement; configure(c: { alphaMode?: string }): void };
      const gpu = (window as unknown as { GPUCanvasContext: { prototype: Gpu } }).GPUCanvasContext.prototype, configure = gpu.configure;
      gpu.configure = function (c) { this.canvas.dataset.alpha = c.alphaMode ?? 'opaque'; configure.call(this, c); };
    });
    await openLateRace(page);
    await clearOverlays(page);
    await requestMode(page, '3d');
    await mode(page, '3d');
    await expect(surface(page)).toHaveAttribute('data-alpha', 'opaque');
    expect(errors).toEqual([]);
  });

  test('a visitor who has chosen nothing plays in 3D, and 2D chosen in Settings lasts', async ({ page, baseURL }) => {
    const { requests, errors } = await watch(page, baseURL!, false);
    // Exercise the real opening sequence here. The other generated cases skip it.
    // CI disables runner traces for the large map suite, so retain just a failed first start.
    const trace = test.info().project.use.trace === 'off';
    if (trace) await page.context().tracing.start({ screenshots: true, snapshots: true });
    try {
      // Leave time before the test deadline to save the trace while the context is still open.
      await test.step('cold start', async () => {
        await page.goto('/?client=wasm');
        await page.getByRole('button', { name: /^Single Player/ }).click();
        await setMapSeed(page, '424242');
        await page.getByRole('button', { name: /^Start game/ }).click();
        await skipOpeningFilm(page);
        await page.getByTestId('people-intro').getByRole('button', { name: /^Begin/ }).click();
        await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
        await clearOverlays(page);
        await mode(page, '3d');
      }, { timeout: 120_000 });
    } catch (error) {
      if (trace) await page.context().tracing.stop({ path: test.info().outputPath('fresh-start.zip') });
      throw error;
    }
    if (trace) await page.context().tracing.stop();
    expect(requests).toContain(modulePath);
    expect(await savedChoice(page)).toBeNull();
    await (await mapSettings(page)).getByRole('button', { name: '2D' }).click();
    await page.getByRole('button', { name: 'Close settings' }).click();
    await mode(page, '2d');
    expect(await savedChoice(page)).toBe('2d');
    await expect.poll(async () => (await newestAutosave(page))?.turn).toBe(1);
    requests.length = 0;
    await page.reload();
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    await clearOverlays(page);
    await mode(page, '2d');
    expect(requests).toEqual([]);
    expect(errors).toEqual([]);
  });

  test("the title screen's Settings chooses 3D for the next game", async ({ page, baseURL }) => {
    const { requests, errors } = await watch(page, baseURL!);
    await page.goto('/');
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await page.getByRole('group', { name: 'Map view' }).getByRole('button', { name: '3D' }).click();
    expect(await savedChoice(page)).toBe('3d');
    expect(requests).toEqual([]);
    await generated(page, false);
    await mode(page, '3d');
    expect(errors).toEqual([]);
  });

  test('async pre-compiled pipeline descriptors match what open_map and the first draws create', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    await page.addInitScript(() => {
      type BglEntry = {
        binding: number;
        visibility: number;
        buffer?: { type?: string; hasDynamicOffset?: boolean; minBindingSize?: number };
        texture?: { sampleType?: string; viewDimension?: string; multisampled?: boolean };
        sampler?: { type?: string };
      };
      type PipeDesc = {
        layout: unknown;
        vertex: {
          entryPoint?: string;
          buffers?: Array<{
            arrayStride: number;
            stepMode?: string;
            attributes: Array<{ shaderLocation: number; offset: number; format: string }>;
          } | null>;
        };
        primitive?: { topology?: string; frontFace?: string; cullMode?: string };
        depthStencil?: { format: string; depthWriteEnabled?: boolean; depthCompare?: string };
        multisample?: { count?: number };
        fragment?: {
          entryPoint?: string;
          targets: Array<{ format: string; blend?: unknown; writeMask?: number } | null>;
        };
      };
      const proto = (window as unknown as {
        GPUDevice: {
          prototype: {
            createBindGroupLayout(d: { entries: Iterable<BglEntry> }): object;
            createPipelineLayout(d: { bindGroupLayouts: Iterable<object | null> }): object;
            createRenderPipelineAsync(d: PipeDesc): Promise<unknown>;
            createRenderPipeline(d: PipeDesc): unknown;
          };
        };
      }).GPUDevice.prototype;

      const bgls = new WeakMap<object, unknown[]>();
      const pls = new WeakMap<object, unknown[]>();
      const normEntry = (e: BglEntry) => {
        const out: Record<string, unknown> = { binding: e.binding, visibility: e.visibility };
        if (e.buffer) out.buffer = { type: e.buffer.type ?? 'uniform', hasDynamicOffset: !!e.buffer.hasDynamicOffset, minBindingSize: e.buffer.minBindingSize ?? 0 };
        if (e.texture) out.texture = { sampleType: e.texture.sampleType ?? 'float', viewDimension: e.texture.viewDimension ?? '2d', multisampled: !!e.texture.multisampled };
        if (e.sampler) out.sampler = { type: e.sampler.type ?? 'filtering' };
        return out;
      };
      const normPipe = (d: PipeDesc) => {
        const baseKey = `${d.vertex.entryPoint ?? ''}/${d.fragment?.entryPoint ?? ''}`;
        const targetFormats = d.fragment ? [...d.fragment.targets].map(t => t?.format ?? 'none').join(',') : '';
        // `whole/halve` is built for both `rgba8unorm` and `rgba8unorm-srgb`; keep both entries distinct.
        // `growing/growing_color` too, for its two steps: the depth alone, then the colour over it.
        const step = [...(d.fragment?.targets ?? [])].some(t => t?.writeMask === 0) ? 'depth' : 'colour';
        const key = baseKey === 'whole/halve' ? `${baseKey}:${targetFormats}` : baseKey === 'growing/growing_color' ? `${baseKey}:${step}` : baseKey;
        return {
          key,
          layout: d.layout === 'auto' ? 'auto' : (pls.get(d.layout as object) ?? 'unknown'),
          buffers: [...(d.vertex.buffers ?? [])].map(b => b && ({
            arrayStride: b.arrayStride,
            stepMode: b.stepMode ?? 'vertex',
            attributes: [...b.attributes].map(a => ({ shaderLocation: a.shaderLocation, offset: a.offset, format: a.format }))
              .sort((x, y) => x.shaderLocation - y.shaderLocation),
          })),
          primitive: {
            topology: d.primitive?.topology ?? 'triangle-list',
            frontFace: d.primitive?.frontFace ?? 'ccw',
            cullMode: d.primitive?.cullMode ?? 'none',
          },
          depthStencil: d.depthStencil ? {
            format: d.depthStencil.format,
            depthWriteEnabled: !!d.depthStencil.depthWriteEnabled,
            depthCompare: d.depthStencil.depthCompare ?? 'always',
          } : null,
          multisample: { count: d.multisample?.count ?? 1 },
          targets: d.fragment ? [...d.fragment.targets].map(t => t && ({
            format: t.format,
            blend: t.blend ?? null,
            writeMask: t.writeMask ?? 0xf,
          })) : null,
        };
      };

      const recorded = { asyncPipes: {} as Record<string, ReturnType<typeof normPipe>>, syncPipes: {} as Record<string, ReturnType<typeof normPipe>> };
      (window as unknown as { __pipeAudit: typeof recorded }).__pipeAudit = recorded;

      const origBgl = proto.createBindGroupLayout;
      proto.createBindGroupLayout = function (d) {
        const res = origBgl.call(this, d);
        bgls.set(res, [...d.entries].map(normEntry).sort((a, b) => (a.binding as number) - (b.binding as number)));
        return res;
      };
      const origPl = proto.createPipelineLayout;
      proto.createPipelineLayout = function (d) {
        const res = origPl.call(this, d);
        pls.set(res, [...d.bindGroupLayouts].map(g => (g ? bgls.get(g) ?? 'unknown' : null)));
        return res;
      };
      const origAsync = proto.createRenderPipelineAsync;
      proto.createRenderPipelineAsync = function (d) {
        const n = normPipe(d);
        recorded.asyncPipes[n.key] = n;
        return origAsync.call(this, d);
      };
      const origSync = proto.createRenderPipeline;
      proto.createRenderPipeline = function (d) {
        const n = normPipe(d);
        recorded.syncPipes[n.key] = n;
        return origSync.call(this, d);
      };
    });

    await generated(page, true);
    await mode(page, '3d');
    // Wait until turn-1 model packs finish installing and drawing so still + bending_simply are created.
    await expect(page.locator('.map-starting:not(.map-stopped)')).toHaveCount(0, { timeout: 30_000 });

    const expectedAsync = [
      'page/paint_page',
      'page/paint_page_and_crops',
      'ground/ground_color',
      'ground_sun/',
      'skirt/veil_color',
      'floor_of_fog/veil_color',
      'still/solid_color',
      'still_sun/',
      'still/town_color',
      'bending_simply/solid_color',
      'bending_simply_sun/',
      'whole/gathered',
      'whole/spread',
      'whole/halve:rgba8unorm',
      'whole/halve:rgba8unorm-srgb',
      'whole/lines',
      'whole/contact',
      'whole/calm',
      'whole/laid',
      'stretch/plain',
    ];
    // The finer copies' follow in the background, and the map asks for them once it is painted.
    const closeUps = [
      'growing_still/growing_color',
      'growing_still_sun/',
      'growing_simply/growing_color',
      'growing/growing_color:depth',
      'growing/growing_color:colour',
    ];
    const audited = () => page.evaluate(() => (window as unknown as {
      __pipeAudit: { asyncPipes: Record<string, Record<string, unknown>>; syncPipes: Record<string, Record<string, unknown>> };
    }).__pipeAudit);
    await expect.poll(async () => {
      const { asyncPipes, syncPipes } = await audited();
      return closeUps.filter((k) => !asyncPipes[k] || !syncPipes[k]);
    }, { timeout: 30_000 }).toEqual([]);
    const audit = await audited();
    expectedAsync.push(...closeUps);
    expect(Object.keys(audit.asyncPipes).sort()).toEqual([...expectedAsync].sort());
    for (const key of expectedAsync) {
      expect(audit.asyncPipes[key]!.layout, `${key} must use an explicit layout`).not.toBe('auto');
      expect(audit.asyncPipes[key]!.layout, `${key} layout resolved`).not.toBe('unknown');
    }
    const mustHitOnTurn1 = expectedAsync.filter(k => k !== 'still/town_color');
    for (const key of mustHitOnTurn1) {
      expect(audit.syncPipes[key], `${key} created on turn 1`).toBeDefined();
      expect(audit.asyncPipes[key], `${key} pre-compiled descriptor matches live wgpu descriptor`).toEqual(audit.syncPipes[key]);
    }
    // `still/town_color` only draws for tall late-era towns, but shares the exact layout, buffers, depth, MSAA and targets of `still/solid_color`.
    expect({ ...audit.asyncPipes['still/town_color'], key: '' }).toEqual({ ...audit.syncPipes['still/solid_color'], key: '' });
    expect(errors).toEqual([]);
  });

  transition('a turn that moves the fog lands while the GPU is held', async (page, swap, kept) => {
    await holdable(page);
    await generated(page, true);
    await mode(page, '3d');
    const before = await snapshot(page);
    await sendScout(page);
    await page.evaluate(() => {
      const w = window as unknown as Host;
      w.beforeLanding = async () => { w.landing = { waiting: await w.holdGpu() }; };
      w.afterLanding = () => requestAnimationFrame(() => requestAnimationFrame(() => {
        w.landing!.mode = document.querySelector<HTMLElement>('canvas.map-canvas')!.dataset.mapMode;
        w.releaseGpu();
        w.beforeLanding = w.afterLanding = undefined;
      }));
    });
    await swap();
    await endTurn(page, 2);
    await expect.poll(() => page.evaluate(() => (window as unknown as Host).landing?.mode)).toBeTruthy();
    // With both slots taken the player's own last picture stays up, marks and all, until one is free. It never drops to 2D.
    if (!kept) expect(await page.evaluate(() => (window as unknown as Host).landing)).toEqual({ waiting: 2, mode: '3d' });
    expect((await snapshot(page)).fog).not.toEqual(before.fog);
    if (!kept) await mode(page, '3d');
  });

  // Settings offers another try, and a browser may remember a failed import. So block each file of the 3D map in turn.
  for (const file of [...parts, undefined]) {
    test((file?.replace(/-.*\./, '.') ?? 'no GPU') + ' failure restores the late game in 2D', { tag: file ? [] : '@no-gpu' }, async ({ page, baseURL }) => {
      const { requests, errors } = await watch(page, baseURL!);
      const warnings: string[] = [];
      page.on('console', m => { if (m.text().startsWith('3D map: back to 2D.')) warnings.push(m.type()); });
      if (file) await page.route('**/assets/' + file, route => route.abort('failed'));
      else await page.addInitScript(() => Reflect.deleteProperty(Navigator.prototype, 'gpu'));
      await openLateRace(page);
      await clearOverlays(page);
      const before = await snapshot(page);
      await page.evaluate(() => localStorage.setItem('legatum.map-view.v1', '3d'));
      await requestMode(page, '3d');
      await expect(map(page)).toHaveAttribute('data-map-status', 'failed');
      await mode(page, '2d');
      if (file) expect(requests).toContain('/assets/' + file);
      else expect(requests.filter(p => p.includes('legatum_map'))).toEqual([]);
      expect(await snapshot(page)).toEqual(before);
      await zoom(page);
      expect(warnings).toEqual(['warning']);
      expect(await savedChoice(page)).toBe('3d');
      if (file) {
        // Settings says it failed, and choosing 3D there tries again.
        await page.unroute('**/assets/' + file);
        const group = await mapSettings(page);
        await expect(page.getByRole('dialog', { name: 'Settings', exact: true }).getByRole('status')).toHaveText("The 3D map couldn't start. Choose 3D to try again.");
        await group.getByRole('button', { name: '3D' }).click();
        await page.getByRole('button', { name: 'Close settings' }).click();
        await mode(page, '3d');
      }
      expect(errors).toEqual([]);
    });
  }

  test.describe('online', () => {
    // An ordinary hosted build talks to the live relay, which no test may use.
    test.describe.configure({ mode: 'default' }); // One Wrangler process owns the loopback port.
    test.skip(!!process.env.LEGATUM_E2E_RELAY, 'These cases start their own local relay');
    test.skip(!readFileSync(new URL('../dist/_headers', import.meta.url), 'utf8').includes(E2E_RELAY), `Needs a build for ${E2E_RELAY}`);

    // Keep both slots occupied until the new view has had a chance to paint.
    async function busyGuest(guest: Page, audit: Awaited<ReturnType<typeof monitorSurface>>, frozen: boolean) {
      expect(await guest.evaluate(() => (window as unknown as Host).holdGpu())).toBe(2);
      const before = await audit.read();
      if (frozen) await audit.freeze();
      return async () => {
        await guest.evaluate(() => new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => {
          (window as unknown as Host).releaseGpu();
          resolve();
        }))));
        if (!frozen) {
          await expect.poll(async () => (await audit.read()).draws).toBeGreaterThan(before.draws);
          await mode(guest, '3d');
        }
      };
    }

    for (const kept of [false, true]) test('a guest who drops out and comes back sees only its own new turn' + (kept ? ' (control: the old picture is kept, and reported)' : ''), async ({ page: guest, browser, baseURL, relay: _relay }) => {
      const { errors } = await watch(guest, baseURL!);
      await guest.emulateMedia({ reducedMotion: 'reduce' });
      const audit = await monitorSurface(guest, modulePath);
      const connection = await guestConnection(guest);
      await holdable(guest);
      const context = await browser.newContext({ baseURL, viewport: { width: 1440, height: 900 }, reducedMotion: 'reduce' });
      const host = await context.newPage();
      await watch(host, baseURL!);
      for (const p of [host, guest]) await p.addInitScript(skipPeopleIntro);
      await startOnline(host, guest);
      for (const p of [host, guest]) await clearOverlays(p);
      await requestMode(guest, '3d');
      await mode(guest, '3d');
      const before = await snapshotOnline(guest), hostBefore = await snapshotOnline(host);
      expect(before.me).toBe(1);
      expect(before.fog).not.toEqual(hostBefore.fog);
      // Cut the line after the guest is Ready: the turn it comes back to is one it never saw land.
      await sendScout(guest);
      await endPlanning(guest);
      await expect(host.getByTestId('online-seat-1')).toContainText(/ready/i);
      await connection.check(host, 'playing');
      connection.disconnect();
      await endPlanning(host);
      await expect(host.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
      expect((await snapshotOnline(guest)).turn).toBe(1);
      const release = await busyGuest(guest, audit, kept);
      connection.reconnect();
      await expect(guest.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
      await release();
      await connection.check(host, 'playing');
      const back = await snapshotOnline(guest);
      expect(back.me).toBe(1);
      expect(back.fog).not.toEqual(before.fog);
      await audit.verdict(kept);
      if (!kept) {
        await mode(guest, '3d');
        // Closing the tab and taking the seat again starts a new page: nothing but the guest's own view may reach it.
        await guest.reload();
        await expect(guest.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
        await clearOverlays(guest);
        await requestMode(guest, '3d');
        await mode(guest, '3d');
        await connection.check(host, 'playing');
        expect((await snapshotOnline(guest)).fog).toEqual(back.fog);
        await audit.verdict(false);
      }
      expect(errors).toEqual([]);
      await context.close();
    });

    for (const freeze of ['none', 'elimination', 'seat change']) test(`a guest loses its last city and watches another seat (${freeze === 'none' ? 'live' : 'control: stale ' + freeze})`, async ({ page: guest, browser, baseURL, relay: _relay }) => {
      const host = await browser.newPage({ baseURL, reducedMotion: 'reduce' });
      try {
        const { errors } = await watch(guest, baseURL!);
        await watch(host, baseURL!);
        await guest.emulateMedia({ reducedMotion: 'reduce' });
        const audit = await monitorSurface(guest, modulePath);
        const connection = await guestConnection(guest);
        await holdable(guest);
        await hostLastStand(host, guest);
        const alive = await connection.check(host, 'playing');
        expect(alive.players[1].alive).toBe(true);
        // An army already holds the guest's last city. It stays the guest's by law until this turn's Peace gives it away.
        const lawful = lawfulCities(alive, 1);
        expect(lawful).toHaveLength(1);
        expect(lawful[0].owner).not.toBe(1);
        // It joins on the city it stands to lose, with the way out in words (#4422).
        await expect(guest.getByTestId('last-city-alert')).toContainText(`keep ${lawful[0].name}`);
        expect(await guest.evaluate(() => (window as unknown as Host).legatum.getState().focus?.hex)).toEqual(lawful[0].pos);
        await requestMode(guest, '3d');
        await mode(guest, '3d');
        await guest.evaluate(() => (window as unknown as Host).legatum.getState().toggleReady());
        await expect(host.getByTestId('online-seat-1')).toContainText(/ready/i);
        const release = await busyGuest(guest, audit, freeze === 'elimination');
        await takeLastCity(host, lawful[0].id);
        expect(await host.evaluate(() => { const s = (window as unknown as Host).legatum.getState(); return s.errors[s.seat]; })).toEqual([]);
        await host.evaluate(() => (window as unknown as Host).legatum.getState().toggleReady());
        const perspective = guest.getByTestId('spectator-perspective');
        await expect(perspective).toHaveValue('god');
        await release();
        const god = await connection.check(host, 'god');
        const hostView = await snapshotOnline(host);
        expect(hostView.me).toBe(0);
        expect(hostView.fog).toContain(0);
        expect(god.turn).toBe(alive.turn + 1);
        // Only the guest has fallen, and it is told so.
        expect(god.players.filter(p => !p.alive).map(p => p.id)).toEqual([1]);
        expect(await guest.evaluate(() => { const s = (window as unknown as Host).legatum.getState(); return s.report?.events[s.seat]; }))
          .toContainEqual(expect.objectContaining({ type: 'PlayerEliminated', player: 1 }));
        expect(lawfulCities(god, 1)).toEqual([]);
        expect(god.finished).toBe(false);
        await audit.verdict(freeze === 'elimination');
        expect(errors).toEqual([]);
        if (freeze === 'elimination') return;
        await guest.getByRole('button', { name: 'Watch the rest of the game' }).click();
        for (const next of [0, 2, 'god'] as const) {
          await mode(guest, '3d');
          const resume = await busyGuest(guest, audit, freeze === 'seat change');
          await perspective.selectOption(String(next));
          await expect(perspective).toHaveValue(String(next));
          await resume();
          const view = await connection.check(host, next);
          expect(view.me).toBe(next === 'god' ? 1 : next);
          if (next !== 'god') expect(view.tiles.some(t => !t.explored)).toBe(true);
          if (next === 0) expect((await snapshotOnline(guest)).fog).toEqual(hostView.fog);
          await audit.verdict(freeze === 'seat change');
          expect(errors).toEqual([]);
          if (freeze === 'seat change') return;
        }
      } finally { await host.close(); }
    });
  });
});

for (const scenario of ['generated', 'continued']) {
  test('2D ' + scenario + ' match loads no GPU map resources', async ({ page, baseURL }) => {
    const { requests, errors } = await watch(page, baseURL!);
    // Without 3D in the build, asking for it in the address does nothing.
    if (scenario === 'generated') await generated(page, !built);
    else { await openLateRace(page); await clearOverlays(page); }
    await expect(map(page)).toBeVisible();
    await zoom(page);
    if (!built && scenario === 'generated') await expect(await mapSettings(page)).toHaveCount(0);
    await expect(surface(page)).toHaveCount(0);
    expect(requests).toEqual([]);
    expect(errors).toEqual([]);
  });
}

test('the site holds the 3D map only when it was built with it', () => {
  expect(parts).toHaveLength(built ? 3 : 0);
});
