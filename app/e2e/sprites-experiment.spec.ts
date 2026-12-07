// Live running-game visual QA & benchmark harness for the opt-in Spearman spritesheet experiment (#1042).
// Compares static miniature baseline vs. painterly HD (no base), pixel-art (no base), and stone-base-on
// in fresh isolated browser contexts at 1000x600 and 1440x900, keeping idle and move/attack runs distinct.
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type { Browser, Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { endPlanning } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';

interface UnitAnimStats {
  sheetsLoaded: number;
  decodedBytes: number;
  loadedSheets: string[];
  drawnCycles: { idle: number; move: number; attack: number };
  contactFrameDrawn: boolean;
}

type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap?: { toScreen(hex: Hex): { x: number; y: number }; centerOn?(hex: Hex, zoom?: number): void };
  __legatumUnitAnimStats?: () => UnitAnimStats;
};

const OUT_DIR = process.env.LEGATUM_SPRITES_QA_DIR || path.resolve('../.progress/art/sprites-qa');

function buildSpearmanScene(stageOrders = false) {
  const { fixture: s } = siegeFixture();
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };
  // Crowded 18-unit Spearman arena around the player's capital/front so every variant compares the exact same scene.
  const offsets: [number, number, number][] = [
    // Owner 0 (player) Spearmen
    [0, 1, 0], [1, 0, 0], [1, 1, 0], [-1, 1, 0], [0, 2, 0], [-1, 2, 0], [2, 0, 0], [2, 1, 0], [-2, 1, 0],
    // Owner 1 (enemy) Spearmen nearby for clash + crowded 18-unit scene
    [2, -1, 1], [1, -1, 1], [0, -1, 1], [-1, 0, 1], [3, 0, 1], [3, 1, 1], [2, 2, 1], [1, 2, 1], [-2, 2, 1],
  ];
  const spawned: ReturnType<typeof spawnUnit>[] = [];
  for (const [dq, dr, owner] of offsets) {
    spawned.push(spawnUnit(s, owner, 'Spearman', { q: center.q + dq, r: center.r + dr }, false));
  }
  if (stageOrders) {
    // Stage repeatable player SE move, SW move, and melee attacks onto adjacent enemy Spearmen.
    const moverSW = spawned[8]; // [-2, 1] -> [-3, 1] (SW)
    moverSW.goto = { q: center.q - 3, r: center.r + 1 };
    const moverSE = spawned[4]; // [0, 2] -> [0, 3] (SE)
    moverSE.goto = { q: center.q, r: center.r + 3 };
    const attackerA = spawned[6]; // [2, 0] -> [3, 0] (SE melee clash)
    attackerA.goto = { q: center.q + 3, r: center.r };
    const attackerB = spawned[1]; // [1, 0] -> [1, -1] (melee clash)
    attackerB.goto = { q: center.q + 1, r: center.r - 1 };
  }
  refreshVision(s);
  return { fixture: coreFixture(s), center };
}

async function openIsolatedScene(
  browser: Browser,
  serverURL: string,
  fixture: ReturnType<typeof coreFixture>,
  query: string,
  viewport: { width: number; height: number },
  reducedMotion: 'no-preference' | 'reduce',
  expectedMinSheets: number,
) {
  const context = await browser.newContext({ viewport, reducedMotion });
  const page = await context.newPage();
  await page.emulateMedia({ reducedMotion });
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({
      format: 'legatum-save', version: 1, client: 'wasm', turn: 15,
      names: ['Sam'], savedAt: new Date().toISOString(), game,
    }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, fixture);

  const t0 = Date.now();
  await page.goto(`${serverURL}/?client=wasm${query}`);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText(/\d+/);
  const coldLoadMs = Date.now() - t0;

  let sheetReadyMs = 0;
  if (expectedMinSheets > 0) {
    const tReady0 = Date.now();
    await page.waitForFunction(
      (min) => ((window as unknown as GameWindow).__legatumUnitAnimStats?.().sheetsLoaded ?? 0) >= min,
      expectedMinSheets,
      { timeout: 10_000 },
    );
    sheetReadyMs = Date.now() - tReady0;
  } else {
    // Give the initial map frame a moment to paint so any accidental sheet fetch would show up.
    await page.waitForTimeout(250);
  }
  return { context, page, coldLoadMs, sheetReadyMs };
}

async function measureFrameTimes(page: Page, frames = 45): Promise<{ avgMs: number; p95Ms: number; stats: UnitAnimStats }> {
  return page.evaluate(async (count) => {
    const deltas: number[] = [];
    await new Promise<void>((resolve) => {
      let prev = performance.now();
      let n = 0;
      const tick = (now: number) => {
        deltas.push(now - prev);
        prev = now;
        n++;
        if (n >= count) resolve();
        else requestAnimationFrame(tick);
      };
      requestAnimationFrame(tick);
    });
    deltas.sort((a, b) => a - b);
    const avgMs = deltas.reduce((s, v) => s + v, 0) / Math.max(1, deltas.length);
    const p95Ms = deltas[Math.min(deltas.length - 1, Math.floor(deltas.length * 0.95))] ?? avgMs;
    const stats = (window as unknown as GameWindow).__legatumUnitAnimStats?.() ?? {
      sheetsLoaded: 0,
      decodedBytes: 0,
      loadedSheets: [],
      drawnCycles: { idle: 0, move: 0, attack: 0 },
      contactFrameDrawn: false,
    };
    return { avgMs: Number(avgMs.toFixed(2)), p95Ms: Number(p95Ms.toFixed(2)), stats };
  }, frames);
}

test('captures isolated cold-load Spearman comparisons, fallbacks, and live move/attack assertions', async ({ browser, serverURL }) => {
  test.setTimeout(180_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: idleFixture } = buildSpearmanScene(false);
  const { fixture: motionFixture } = buildSpearmanScene(true);
  const report: Record<string, unknown> = {};

  const variants: { name: string; query: string; expectedMinSheets: number }[] = [
    { name: 'static', query: '', expectedMinSheets: 0 },
    { name: 'painterly-idle', query: '&sprites=painterly&spritesIdle=1', expectedMinSheets: 1 },
    { name: 'pixel-idle', query: '&sprites=pixel&spritesIdle=1', expectedMinSheets: 1 },
    { name: 'base-idle', query: '&sprites=base&spritesIdle=1', expectedMinSheets: 1 },
  ];

  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  for (const vp of viewports) {
    for (const v of variants) {
      const { context, page, coldLoadMs, sheetReadyMs } = await openIsolatedScene(
        browser, serverURL, idleFixture, v.query, { width: vp.width, height: vp.height }, 'no-preference', v.expectedMinSheets,
      );
      try {
        const perf = await measureFrameTimes(page, 45);
        if (v.name === 'static') {
          expect(perf.stats.sheetsLoaded).toBe(0);
          expect(perf.stats.decodedBytes).toBe(0);
          expect(perf.stats.drawnCycles).toEqual({ idle: 0, move: 0, attack: 0 });
        } else {
          expect(perf.stats.sheetsLoaded).toBeGreaterThanOrEqual(1);
          expect(perf.stats.drawnCycles.idle).toBeGreaterThan(0);
        }
        await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-${v.name}.png`) });
        report[`${vp.label}:${v.name}`] = { coldLoadMs, sheetReadyMs, ...perf };
      } finally {
        await context.close();
      }
    }
  }

  // Verify reduced-motion fallback in its own isolated context loads zero animated sheets.
  {
    const { context, page, coldLoadMs } = await openIsolatedScene(
      browser, serverURL, idleFixture, '&sprites=painterly&spritesIdle=1', { width: 1440, height: 900 }, 'reduce', 0,
    );
    try {
      const perf = await measureFrameTimes(page, 20);
      expect(perf.stats.sheetsLoaded).toBe(0);
      expect(perf.stats.drawnCycles).toEqual({ idle: 0, move: 0, attack: 0 });
      await page.screenshot({ path: path.join(OUT_DIR, '1440x900-reduced-motion.png') });
      report['1440x900:reduced-motion'] = { coldLoadMs, ...perf };
    } finally {
      await context.close();
    }
  }

  // Distinct move + attack live playback verification (idle OFF) in a fresh no-preference context.
  {
    const { context, page, coldLoadMs } = await openIsolatedScene(
      browser, serverURL, motionFixture, '&sprites=painterly', { width: 1440, height: 900 }, 'no-preference', 0,
    );
    try {
      // Before ending turn with idle OFF, zero sheets should be loaded yet.
      const beforeStats = await page.evaluate(() => (window as unknown as GameWindow).__legatumUnitAnimStats?.());
      expect(beforeStats?.sheetsLoaded ?? 0).toBe(0);

      await endPlanning(page);
      for (let i = 0; i < 14; i++) {
        await page.screenshot({ path: path.join(OUT_DIR, `motion-${String(i).padStart(2, '0')}.png`) });
        await page.waitForTimeout(80);
      }
      const motionPerf = await measureFrameTimes(page, 30);
      expect(motionPerf.stats.loadedSheets).toContain('painterly|spearman-move-sheet.webp');
      expect(motionPerf.stats.loadedSheets).toContain('painterly|spearman-attack-sheet.webp');
      expect(motionPerf.stats.loadedSheets).not.toContain('painterly|spearman-idle-sheet.webp');
      expect(motionPerf.stats.drawnCycles.move).toBeGreaterThan(0);
      expect(motionPerf.stats.drawnCycles.attack).toBeGreaterThan(0);
      expect(motionPerf.stats.contactFrameDrawn).toBe(true);
      report['1440x900:painterly-motion'] = { coldLoadMs, ...motionPerf };
    } finally {
      await context.close();
    }
  }

  await writeFile(path.join(OUT_DIR, 'benchmark.json'), JSON.stringify(report, null, 2));
});

test('renders and animates Keshig (Mongols Cataphract) and Field Cannon in painterly mode at 1000x600 and 1440x900', async ({ browser, serverURL }) => {
  test.setTimeout(120_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: s } = siegeFixture();
  s.players[0].faction = 'Mongols';
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };
  const k1 = spawnUnit(s, 0, 'Cataphract', { q: center.q + 1, r: center.r }, false);
  const k2 = spawnUnit(s, 0, 'Cataphract', { q: center.q, r: center.r + 1 }, false);
  const fc1 = spawnUnit(s, 0, 'FieldCannon', { q: center.q - 1, r: center.r + 1 }, false);
  const fc2 = spawnUnit(s, 0, 'FieldCannon', { q: center.q + 1, r: center.r + 1 }, false);
  spawnUnit(s, 1, 'Spearman', { q: center.q + 2, r: center.r }, false);
  spawnUnit(s, 1, 'Spearman', { q: center.q - 2, r: center.r + 1 }, false);
  k1.goto = { q: center.q + 2, r: center.r };
  k2.goto = { q: center.q, r: center.r + 2 };
  fc1.goto = { q: center.q - 2, r: center.r + 1 };
  fc2.goto = { q: center.q + 2, r: center.r + 1 };
  refreshVision(s);
  const fixture = coreFixture(s);

  for (const vp of [{ label: '1000x600', width: 1000, height: 600 }, { label: '1440x900', width: 1440, height: 900 }]) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=1', { width: vp.width, height: vp.height }, 'no-preference', 2,
    );
    try {
      const perf = await measureFrameTimes(page, 30);
      expect(perf.stats.loadedSheets).toContain('painterly|keshig-idle-sheet.webp');
      expect(perf.stats.loadedSheets).toContain('painterly|field-cannon-idle-sheet.webp');
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-keshig-cannon-painterly.png`) });
    } finally {
      await context.close();
    }
  }

  // Verify live move + attack playback for Keshig & Field Cannon with idle OFF.
  {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly', { width: 1440, height: 900 }, 'no-preference', 0,
    );
    try {
      await endPlanning(page);
      await page.waitForTimeout(900);
      const motion = await measureFrameTimes(page, 30);
      expect(motion.stats.loadedSheets).toContain('painterly|keshig-move-sheet.webp');
      expect(motion.stats.loadedSheets).toContain('painterly|field-cannon-move-sheet.webp');
      expect(motion.stats.drawnCycles.move).toBeGreaterThan(0);
      expect(motion.stats.drawnCycles.attack).toBeGreaterThan(0);
    } finally {
      await context.close();
    }
  }
});
