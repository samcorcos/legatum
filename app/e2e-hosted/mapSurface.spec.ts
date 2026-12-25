// Run against dist under the hosted headers. Set LEGATUM_WEB_MAP=1 for the build and for this run to test 3D; an
// ordinary build must hold none of it.
import { existsSync, readFileSync } from 'node:fs';
import { extname } from 'node:path';
import { test, expect, type Page } from '@playwright/test';
import { skipPeopleIntro } from '../e2e/fixtures';
import { openLateRace } from '../e2e/lateRaceSave';
import { setMapSeed } from '../e2e/mapSeed';
import { endPlanning } from '../e2e/turnActions';
import { assaultFixture } from '../src/test/assaultFixture';
import { coreFixture } from '../src/test/coreFixture';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { refsIn, resolveRef } from '../../tools/release/check-dist-refs-lib.mjs';
import { clearOverlays } from './clearOverlays';

type Host = Window & {
  legatum: typeof useGame;
  legatumMap: { redraw(): void; toScreen(h: Hex): { x: number; y: number }; banners: unknown[]; camera: { x: number; y: number; zoom: number } };
  loseMapDevice?: () => void;
  uploads: { perspective: string; me: number; matches: boolean }[];
};
// The Mac headless shell otherwise reports no WebGPU adapter even on Apple Silicon.
test.use({
  launchOptions: async ({ browserName, launchOptions }, use) => {
    await use(browserName === 'chromium' && process.platform === 'darwin' && built
      ? { ...launchOptions, args: [...(launchOptions.args ?? []), '--use-angle=metal', '--ignore-gpu-blocklist'] }
      : launchOptions);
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
const map = (page: Page) => page.locator('canvas.map-canvas');
const surface = (page: Page) => page.locator('canvas[data-map-surface="3d"]');
const requestMode = (page: Page, mode: '2d' | '3d') =>
  page.evaluate((detail) => window.dispatchEvent(new CustomEvent('legatum-map-mode', { detail })), mode);

async function mode(page: Page, expected: '2d' | '3d') {
  await expect(map(page)).toHaveAttribute('data-map-mode', expected, { timeout: 45_000 });
  if (expected === '3d') await expect(surface(page)).toBeVisible();
  else await expect(surface(page)).toBeHidden();
}

async function watch(page: Page, baseURL: string) {
  const requests: string[] = [], errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  page.on('console', m => {
    if (/GPUValidationError|Error while parsing WGSL|No available adapters|uncaptured WebGPU error/i.test(m.text())) errors.push(m.text());
  });
  page.on('request', (req) => {
    const path = new URL(req.url()).pathname;
    if (/\/(mapSurface|legatum_map)/.test(path)) requests.push(path);
  });
  // No uploads, telemetry or remote movie downloads from test matches.
  await page.route('**/*', route => new URL(route.request().url()).origin === new URL(baseURL).origin
    ? route.continue() : route.abort('internetdisconnected'));
  await page.addInitScript(() => {
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    document.addEventListener('securitypolicyviolation', e => {
      if (e.blockedURI.includes('/legatum_map') || e.blockedURI.startsWith('blob')) throw Error(e.blockedURI);
    });
  });
  return { requests, errors };
}

async function generated(page: Page, enabled: boolean) {
  await page.goto(enabled ? '/?map3d=1' : '/');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  const intro = page.getByTestId('people-intro'), film = page.getByTestId('opening-cinematic');
  await expect(film.or(intro)).toBeVisible();
  if (await film.isVisible()) await film.getByRole('button', { name: /^Skip/ }).click();
  await intro.getByRole('button', { name: /^Begin/ }).click();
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

const snapshot = (page: Page) => page.evaluate(() => {
  const w = window as unknown as Host, m = w.legatumMap, s = w.legatum.getState(), v = s.views![s.seat];
  return {
    seat: s.seat, turn: v.turn, hash: s.client!.hash!(), orders: s.orders, selection: s.selection,
    camera: m.camera, banners: m.banners, fog: v.tiles.map(t => t.visible ? 2 : t.explored ? 1 : 0),
    anchors: [...v.cities, ...v.units].map(p => m.toScreen(p.pos)),
  };
});

test('the site holds the 3D map only when it was built with it', () => {
  expect(parts).toHaveLength(built ? 3 : 0);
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

test.describe('optional Rust map surface', () => {
  test.beforeEach(({ browserName }) => {
    test.skip(!built || browserName !== 'chromium', 'Requires a build with 3D and Chromium');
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
      if (current === '2d') expect(requests).toEqual([]);
      const choice = group.getByRole('button', { name: target.toUpperCase() });
      await choice.click();
      await expect(choice).toHaveAttribute('aria-pressed', 'true');
      await page.getByRole('button', { name: 'Close settings' }).click();
      await mode(page, target);
      expect(await snapshot(page)).toEqual(before);
    }
    expect(requests).toContain(modulePath);
    expect(requests).toContain(binaryPath);
    await expect(surface(page)).toHaveCount(0);
    await zoom(page);
    expect(errors).toEqual([]);
  });

  test.describe('on a phone', () => {
    test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true });

    test('neither Settings, the address nor a saved choice offers 3D', async ({ page, baseURL }) => {
      const { requests, errors } = await watch(page, baseURL!);
      await page.addInitScript(skipPeopleIntro);
      await page.addInitScript(() => localStorage.setItem('legatum.map-view.v1', '3d'));
      await page.goto('/?map3d=1');
      await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
      await setMapSeed(page, '424242');
      await page.getByRole('button', { name: /^Start game/ }).tap();
      await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
      await page.evaluate(() => (window as unknown as Host).legatum.getState().select(null));
      await page.getByTestId('menu-medallion').tap();
      await page.getByTestId('menu-settings').tap();
      await expect(page.getByText('Music', { exact: true }).first()).toBeVisible();
      await expect(page.getByText('Map view')).toHaveCount(0);
      await mode(page, '2d');
      expect(requests).toEqual([]);
      expect(errors).toEqual([]);
    });
  });

  test('the query flag starts the generated map and device loss preserves play', async ({ page, baseURL }) => {
    const { requests, errors } = await watch(page, baseURL!);
    await page.addInitScript(() => {
      // Let the actual WebGPU implementation resolve the device, then exercise its loss callback.
      const proto = (window as unknown as { GPUAdapter: { prototype: { requestDevice(...args: unknown[]): Promise<{ destroy(): void }> } } }).GPUAdapter.prototype;
      const request = proto.requestDevice;
      proto.requestDevice = async function (...args) {
        const device = await request.apply(this, args);
        (window as unknown as Host).loseMapDevice = () => device.destroy();
        return device;
      };
    });
    await generated(page, true);
    await mode(page, '3d');
    expect(requests).toContain(modulePath);
    const center = () => page.evaluate(() => (window as unknown as Host).legatumMap.camera.x);
    const initial = await center();
    await page.mouse.move(720, 450);
    await page.mouse.down();
    await page.mouse.move(840, 480, { steps: 10 });
    await page.mouse.up();
    await expect.poll(center).not.toBe(initial);
    await expect.poll(async () => { const x = await center(); await page.waitForTimeout(100); return x === await center(); }).toBe(true);
    const before = await snapshot(page);
    await page.evaluate(() => (window as unknown as Host).loseMapDevice!());
    await expect(map(page)).toHaveAttribute('data-map-status', 'failed');
    await mode(page, '2d');
    expect(await snapshot(page)).toEqual(before);
    await requestMode(page, '3d');
    await mode(page, '3d');
    expect(await snapshot(page)).toEqual(before);
    await zoom(page);
    expect(errors).toEqual([]);
  });

  test('slow GPU completion coalesces redraws and a stuck queue returns to 2D', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    await generated(page, true);
    await mode(page, '3d');
    await page.evaluate(() => localStorage.setItem('legatum.map-view.v1', '3d'));
    const before = await snapshot(page);
    // Delay notifications only. Actual draws, GPU work and the animation
    // loop still execute. Verify the submission count independently.
    const sample = await page.evaluate(async () => {
      type Queue = { submit(...args: unknown[]): void; onSubmittedWorkDone(): Promise<void> };
      const w = window as unknown as Host & { GPUQueue: { prototype: Queue } };
      const q = w.GPUQueue.prototype;
      const submit = q.submit, done = q.onSubmittedWorkDone;
      let count = 0, release!: () => void;
      const hold = new Promise<void>(resolve => { release = resolve; });
      q.submit = function (...args) { count++; return submit.apply(this, args); };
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
    expect(await snapshot(page)).toEqual(before);
    expect(errors).toEqual([]);
  });

  // Settings offers another try, and a browser may remember a failed import. So block each file of the 3D map in turn.
  for (const file of [...parts, undefined]) {
    test((file?.replace(/-.*\./, '.') ?? 'no GPU') + ' failure restores the late game in 2D', async ({ page, baseURL }) => {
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

  test('cancel an in-flight import and preserve fog, selection and anchors across retries', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    let resume!: () => void;
    const held = new Promise<void>(resolve => { resume = resolve; });
    await page.route('**' + modulePath, async route => { await held; await route.continue(); });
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
    const before = await snapshot(page);
    expect(new Set(before.fog).size).toBe(3);
    for (const target of ['3d', '2d', '3d', '2d'] as const) {
      await requestMode(page, target);
      await mode(page, target);
      expect(await snapshot(page)).toEqual(before);
    }
    expect(errors).toEqual([]);
  });

  test('a perspective change drops the previous map, even when both views belong to player zero', async ({ page, baseURL }) => {
    const { errors } = await watch(page, baseURL!);
    await page.addInitScript(skipPeopleIntro);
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
        const update = WebMap.prototype.update;
        WebMap.prototype.update = function (json) {
          const s = window.legatum.getState();
          window.uploads.push({ perspective: String(s.observer.perspective),
            me: JSON.parse(json).me, matches: json === JSON.stringify(s.views[s.seat]) });
          return update.call(this, json);
        };`;
      await route.fulfill({ response, body: monitor });
    });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    await page.getByLabel('Seat 1 type').selectOption('ai');
    await page.getByRole('button', { name: /Watch AI vs AI/i }).click();
    const perspective = page.getByTestId('obs-perspective');
    await expect(perspective).toHaveValue('god', { timeout: 60_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0);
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
    expect(await uploads()).toEqual([{ perspective: '1', me: 1, matches: true }]);
    const first = await snapshot(page);
    expect(first.fog).not.toEqual(full.fog);
    for (const next of ['god', '0', '1']) {
      const previous = await surface(page).elementHandle();
      await perspective.selectOption(next);
      // Check before the next paint rather than waiting for a replacement to arrive.
      expect(await previous!.evaluate(node => new Promise<boolean>(resolve =>
        requestAnimationFrame(() => resolve(node.isConnected))))).toBe(false);
      await mode(page, '3d');
      await expect(surface(page)).toHaveCount(1);
      const log = await uploads();
      expect(log.at(-1)).toEqual({ perspective: next, me: Number(next === 'god' ? 0 : next), matches: true });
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

  test('the same attack has the same forecast, order and next-turn hash', async ({ browser, baseURL }) => {
    const { fixture, open } = assaultFixture();
    // The test fixture normally has three human seats. Continue it as solo.
    fixture.players.forEach(p => { p.isHuman = p.id === 0; });
    fixture.setup.players.forEach((p, i) => { p.is_human = i === 0; });
    const game = coreFixture(fixture);
    async function attack(target: '2d' | '3d') {
      const page = await browser.newPage({ baseURL, viewport: { width: 1000, height: 600 } });
      try {
        const { errors } = await watch(page, baseURL!);
        await page.addInitScript(game => localStorage.setItem('legatum.autosave.v1', JSON.stringify({
          format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Explorer'], savedAt: new Date().toISOString(), game,
        })), game);
        await page.goto('/?client=wasm');
        await page.getByRole('button', { name: /^Continue/ }).click({ timeout: 15_000 });
        await expect(page.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
        await clearOverlays(page);
        await requestMode(page, target);
        await mode(page, target);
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
        // is far enough from every edge for the camera to center it exactly.
        await expect.poll(async () => page.evaluate(h => {
          const p = (window as unknown as Host).legatumMap.toScreen(h);
          const rect = document.querySelector('[data-game-map]')!.getBoundingClientRect();
          return Math.hypot(p.x - rect.width / 2, p.y - rect.height / 2);
        }, pos)).toBeLessThan(0.001);
        const at = await screen(pos);
        await page.mouse.click(at.x, at.y);
        await expect.poll(async () => (await snapshot(page)).selection).toEqual({ kind: 'unit', id: open.first });
        const city = await screen(open.pos);
        await page.mouse.move(city.x, city.y, { steps: 3 });
        const card = page.getByTestId('forecast-assault');
        await expect(card).toContainText('The whole fight at');
        const forecast = await card.innerText();
        await page.mouse.click(city.x, city.y, { button: 'right' });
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
        return { forecast, city, orders: queued.orders, hash, fog };
      } finally {
        await page.close();
      }
    }
    const flat = await attack('2d');
    expect(await attack('3d')).toEqual(flat);
  });
});
