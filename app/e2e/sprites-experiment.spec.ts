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
import { meetAll, refreshVision, spawnUnit } from '../src/test/fixtureEngine';

interface UnitAnimStats {
  sheetsLoaded: number;
  decodedBytes: number;
  loadedSheets: string[];
  drawnCycles: { idle: number; move: number; attack: number };
  drawnBySlug?: Record<string, { idle: number; move: number; attack: number }>;
  contactFrameDrawn: boolean;
  contactFrameSlugs?: string[];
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
  // Keep external cinematics from covering the map during deterministic sprite playback QA.
  await page.route('https://cinematics.playlegatum.com/**', (route) => route.abort('failed'));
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
    { name: 'static', query: '&sprites=off', expectedMinSheets: 0 },
    { name: 'painterly-idle', query: '', expectedMinSheets: 1 },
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
      browser, serverURL, motionFixture, '&sprites=painterly&spritesIdle=0', { width: 1440, height: 900 }, 'no-preference', 0,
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
  test.setTimeout(180_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: s } = siegeFixture();
  s.players[0].faction = 'Mongols';
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };
  // Keshig shooter + mover, Field Cannon shooter + mover, and enemy targets 2 tiles away for ranged fire.
  const kShooter = spawnUnit(s, 0, 'Cataphract', { q: center.q + 1, r: center.r }, false);
  const kMover = spawnUnit(s, 0, 'Cataphract', { q: center.q, r: center.r + 1 }, false);
  const fcShooter = spawnUnit(s, 0, 'FieldCannon', { q: center.q - 1, r: center.r + 1 }, false);
  const fcMover = spawnUnit(s, 0, 'FieldCannon', { q: center.q + 1, r: center.r + 1 }, false);
  const targetEast = { q: center.q + 3, r: center.r };
  const targetSouth = { q: center.q - 1, r: center.r + 3 };
  spawnUnit(s, 1, 'Spearman', targetEast, false);
  spawnUnit(s, 1, 'Spearman', targetSouth, false);
  kMover.goto = { q: center.q, r: center.r + 2 };
  fcMover.goto = { q: center.q + 2, r: center.r + 1 };
  refreshVision(s);
  const fixture = coreFixture(s);

  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  // Verify idle sheets at both required viewports.
  for (const vp of viewports) {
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

  // Verify real ranged attacks + moves + per-unit contact frames for BOTH Keshig and Field Cannon at BOTH viewports.
  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=0', { width: vp.width, height: vp.height }, 'no-preference', 0,
    );
    try {
      await page.evaluate(({ kId, fcId, tEast, tSouth, focusHex }) => {
        const w = window as unknown as GameWindow;
        w.legatumMap?.centerOn?.(focusHex);
        const g = w.legatum.getState();
        g.editOrders((o) => [
          ...o,
          { type: 'RangedAttack', unit: kId, target: tEast },
          { type: 'RangedAttack', unit: fcId, target: tSouth },
        ]);
      }, { kId: kShooter.id, fcId: fcShooter.id, tEast: targetEast, tSouth: targetSouth, focusHex: center });

      await endPlanning(page);
      await page.waitForTimeout(350);
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-keshig-cannon-motion.png`) });
      // Wait for both the ranged volley phase and the subsequent movement phase to draw all 4 sheets.
      await page.waitForFunction(() => {
        const s = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!s
          && s.loadedSheets.includes('painterly|keshig-move-sheet.webp')
          && s.loadedSheets.includes('painterly|keshig-attack-sheet.webp')
          && s.loadedSheets.includes('painterly|field-cannon-move-sheet.webp')
          && s.loadedSheets.includes('painterly|field-cannon-attack-sheet.webp')
          && (s.contactFrameSlugs?.includes('keshig') ?? false)
          && (s.contactFrameSlugs?.includes('field-cannon') ?? false);
      }, null, { timeout: 8_000 });
      const motion = await measureFrameTimes(page, 20);
      expect(motion.stats.loadedSheets).toContain('painterly|keshig-move-sheet.webp');
      expect(motion.stats.loadedSheets).toContain('painterly|keshig-attack-sheet.webp');
      expect(motion.stats.loadedSheets).toContain('painterly|field-cannon-move-sheet.webp');
      expect(motion.stats.loadedSheets).toContain('painterly|field-cannon-attack-sheet.webp');
      expect(motion.stats.drawnBySlug?.['keshig']?.move ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['keshig']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['field-cannon']?.move ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['field-cannon']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.contactFrameSlugs).toContain('keshig');
      expect(motion.stats.contactFrameSlugs).toContain('field-cannon');
    } finally {
      await context.close();
    }
  }

  // Verify melee-only Keshig charge preserves standard melee motion (does NOT play its ranged bow sheet).
  {
    const { fixture: ms } = siegeFixture();
    ms.players[0].faction = 'Mongols';
    const mc = ms.cities[0]?.pos ?? { q: 6, r: 6 };
    const kMelee = spawnUnit(ms, 0, 'Cataphract', { q: mc.q + 1, r: mc.r }, false);
    spawnUnit(ms, 1, 'Spearman', { q: mc.q + 2, r: mc.r }, false);
    kMelee.goto = { q: mc.q + 2, r: mc.r };
    refreshVision(ms);
    const { context, page } = await openIsolatedScene(
      browser, serverURL, coreFixture(ms), '&sprites=painterly&spritesIdle=0', { width: 1440, height: 900 }, 'no-preference', 0,
    );
    try {
      await endPlanning(page);
      await page.waitForTimeout(950);
      const meleeStats = await measureFrameTimes(page, 20);
      expect(meleeStats.stats.loadedSheets).not.toContain('painterly|keshig-attack-sheet.webp');
      expect(meleeStats.stats.drawnBySlug?.['keshig']?.attack ?? 0).toBe(0);
    } finally {
      await context.close();
    }
  }
});

test('renders and animates all 10 Batch 1 Ancient/Classical/Medieval units in painterly mode at 1000x600 and 1440x900', async ({ browser, serverURL }) => {
  test.setTimeout(180_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: s } = siegeFixture();
  // Germany has no Ancient/Classical/Medieval unique unit replacements, so all 10 core slugs resolve.
  s.players[0].faction = 'Germany';
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };

  // Place all 10 Batch 1 units around the capital with movement & ranged/melee attacks staged.
  const settler = spawnUnit(s, 0, 'Settler', { q: center.q - 2, r: center.r + 1 }, false);
  const scout = spawnUnit(s, 0, 'Scout', { q: center.q - 1, r: center.r + 2 }, false);
  const archer = spawnUnit(s, 0, 'Archer', { q: center.q + 1, r: center.r }, false);
  const horseman = spawnUnit(s, 0, 'Horseman', { q: center.q, r: center.r + 1 }, false);
  const phalangite = spawnUnit(s, 0, 'Phalangite', { q: center.q + 1, r: center.r + 1 }, false);
  const compArcher = spawnUnit(s, 0, 'CompositeArcher', { q: center.q - 1, r: center.r + 1 }, false);
  const cataphract = spawnUnit(s, 0, 'Cataphract', { q: center.q, r: center.r + 2 }, false);
  const pikeman = spawnUnit(s, 0, 'Pikeman', { q: center.q + 2, r: center.r }, false);
  const crossbow = spawnUnit(s, 0, 'Crossbowman', { q: center.q - 1, r: center.r }, false);
  const knight = spawnUnit(s, 0, 'Knight', { q: center.q + 1, r: center.r - 1 }, false);

  // Enemy targets for ranged volleys and melee clashes.
  const targetEast = { q: center.q + 3, r: center.r };
  const targetSouth = { q: center.q - 1, r: center.r + 3 };
  const targetWest = { q: center.q - 3, r: center.r };
  spawnUnit(s, 1, 'Spearman', targetEast, false);
  spawnUnit(s, 1, 'Spearman', targetSouth, false);
  spawnUnit(s, 1, 'Spearman', targetWest, false);
  spawnUnit(s, 1, 'Spearman', { q: center.q + 2, r: center.r - 1 }, false);

  settler.goto = { q: center.q - 2, r: center.r + 2 };
  scout.goto = { q: center.q - 1, r: center.r + 3 };
  horseman.goto = { q: center.q, r: center.r + 2 };
  phalangite.goto = { q: center.q + 2, r: center.r + 1 };
  cataphract.goto = { q: center.q + 1, r: center.r + 2 };
  pikeman.goto = { q: center.q + 3, r: center.r };
  knight.goto = { q: center.q + 2, r: center.r - 1 };

  refreshVision(s);
  const fixture = coreFixture(s);

  const expectedSlugs = [
    'settler', 'scout', 'archer', 'horseman', 'phalangite',
    'composite-archer', 'cataphract', 'pikeman', 'crossbowman', 'knight',
  ];

  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=1', { width: vp.width, height: vp.height }, 'no-preference', 1,
    );
    try {
      await page.evaluate((focusHex) => {
        (window as unknown as GameWindow).legatumMap?.centerOn?.(focusHex);
      }, center);
      await page.waitForFunction((slugs) => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st && slugs.every((sl) => st.loadedSheets.includes(`painterly|${sl}-idle-sheet.webp`));
      }, expectedSlugs, { timeout: 10_000 });
      const perf = await measureFrameTimes(page, 30);
      for (const slug of expectedSlugs) {
        expect(perf.stats.loadedSheets).toContain(`painterly|${slug}-idle-sheet.webp`);
        expect(perf.stats.drawnBySlug?.[slug]?.idle ?? 0).toBeGreaterThan(0);
      }
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch1-idle.png`) });
    } finally {
      await context.close();
    }
  }

  // Verify live ranged volleys (Archer, CompositeArcher, Crossbowman) + melee & movement at BOTH 1000x600 and 1440x900.
  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=0', { width: vp.width, height: vp.height }, 'no-preference', 0,
    );
    try {
      await page.evaluate(({ aId, caId, xbId, tE, tS, tW, focusHex }) => {
        const w = window as unknown as GameWindow;
        w.legatumMap?.centerOn?.(focusHex);
        const g = w.legatum.getState();
        g.editOrders((o) => [
          ...o,
          { type: 'RangedAttack', unit: aId, target: tE },
          { type: 'RangedAttack', unit: caId, target: tS },
          { type: 'RangedAttack', unit: xbId, target: tW },
        ]);
      }, { aId: archer.id, caId: compArcher.id, xbId: crossbow.id, tE: targetEast, tS: targetSouth, tW: targetWest, focusHex: center });

      await endPlanning(page);
      await page.waitForTimeout(350);
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch1-motion.png`) });
      await page.waitForFunction(() => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st
          && st.loadedSheets.includes('painterly|archer-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|composite-archer-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|crossbowman-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|knight-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|settler-move-sheet.webp')
          && (st.contactFrameSlugs?.includes('archer') ?? false)
          && (st.contactFrameSlugs?.includes('composite-archer') ?? false)
          && (st.contactFrameSlugs?.includes('crossbowman') ?? false);
      }, null, { timeout: 10_000 });
      const motion = await measureFrameTimes(page, 20);
      expect(motion.stats.drawnBySlug?.['archer']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['composite-archer']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['crossbowman']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['knight']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['settler']?.move ?? 0).toBeGreaterThan(0);
    } finally {
      await context.close();
    }
  }
});

test('renders and animates all 11 Batch 2 Renaissance/Industrial/Machine/Modern units in painterly mode at 1000x600 and 1440x900', async ({ browser, serverURL }) => {
  test.setTimeout(180_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: s } = siegeFixture();
  // Rome has no Renaissance-Modern unique unit replacements, so all 11 Batch 2 slugs resolve.
  s.players[0].faction = 'Rome';
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };

  const musketman = spawnUnit(s, 0, 'Musketman', { q: center.q - 2, r: center.r + 1 }, false);
  const arquebusier = spawnUnit(s, 0, 'Arquebusier', { q: center.q + 1, r: center.r }, false);
  const cuirassier = spawnUnit(s, 0, 'Cuirassier', { q: center.q, r: center.r + 1 }, false);
  const rifleman = spawnUnit(s, 0, 'Rifleman', { q: center.q - 1, r: center.r + 2 }, false);
  const cavalry = spawnUnit(s, 0, 'Cavalry', { q: center.q + 1, r: center.r + 1 }, false);
  const trench = spawnUnit(s, 0, 'TrenchInfantry', { q: center.q, r: center.r + 2 }, false);
  const howitzer = spawnUnit(s, 0, 'Howitzer', { q: center.q - 1, r: center.r + 1 }, false);
  const landship = spawnUnit(s, 0, 'EarlyTank', { q: center.q + 2, r: center.r }, false);
  const infantry = spawnUnit(s, 0, 'Infantry', { q: center.q - 2, r: center.r + 2 }, false);
  const artillery = spawnUnit(s, 0, 'Artillery', { q: center.q - 1, r: center.r }, false);
  const tank = spawnUnit(s, 0, 'Tank', { q: center.q + 1, r: center.r - 1 }, false);

  const targetEast = { q: center.q + 3, r: center.r };
  const targetSouth = { q: center.q - 1, r: center.r + 3 };
  const targetWest = { q: center.q - 3, r: center.r };
  spawnUnit(s, 1, 'Spearman', targetEast, false);
  spawnUnit(s, 1, 'Spearman', targetSouth, false);
  spawnUnit(s, 1, 'Spearman', targetWest, false);
  spawnUnit(s, 1, 'Spearman', { q: center.q + 2, r: center.r - 1 }, false);

  musketman.goto = { q: center.q - 2, r: center.r + 3 };
  cuirassier.goto = { q: center.q, r: center.r + 3 };
  rifleman.goto = { q: center.q - 1, r: center.r + 3 };
  cavalry.goto = { q: center.q + 2, r: center.r + 1 };
  trench.goto = { q: center.q + 1, r: center.r + 2 };
  landship.goto = { q: center.q + 3, r: center.r };
  infantry.goto = { q: center.q - 3, r: center.r + 2 };
  tank.goto = { q: center.q + 2, r: center.r - 1 };

  // The empires are already at war. Keep first-contact films out of the combat playback.
  meetAll(s);
  refreshVision(s);
  const fixture = coreFixture(s);

  const expectedSlugs = [
    'musketman', 'arquebusier', 'cuirassier', 'rifleman', 'cavalry',
    'trench-infantry', 'howitzer', 'landship', 'infantry', 'artillery', 'tank',
  ];

  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=1', { width: vp.width, height: vp.height }, 'no-preference', 1,
    );
    try {
      await page.evaluate((focusHex) => {
        (window as unknown as GameWindow).legatumMap?.centerOn?.(focusHex);
      }, center);
      await page.waitForFunction((slugs) => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st && slugs.every((sl) => st.loadedSheets.includes(`painterly|${sl}-idle-sheet.webp`));
      }, expectedSlugs, { timeout: 10_000 });
      const perf = await measureFrameTimes(page, 30);
      for (const slug of expectedSlugs) {
        expect(perf.stats.loadedSheets).toContain(`painterly|${slug}-idle-sheet.webp`);
        expect(perf.stats.drawnBySlug?.[slug]?.idle ?? 0).toBeGreaterThan(0);
      }
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch2-idle.png`) });
    } finally {
      await context.close();
    }
  }

  // Verify live ranged volleys (Arquebusier, Howitzer, Artillery) + melee (Tank) & movement (Musketman) at BOTH viewports.
  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=0', { width: vp.width, height: vp.height }, 'no-preference', 0,
    );
    try {
      await page.evaluate(({ arqId, howId, artId, tE, tS, tW, focusHex }) => {
        const w = window as unknown as GameWindow;
        w.legatumMap?.centerOn?.(focusHex);
        const g = w.legatum.getState();
        g.editOrders((o) => [
          ...o,
          { type: 'RangedAttack', unit: arqId, target: tE },
          { type: 'RangedAttack', unit: howId, target: tS },
          { type: 'RangedAttack', unit: artId, target: tW },
        ]);
      }, { arqId: arquebusier.id, howId: howitzer.id, artId: artillery.id, tE: targetEast, tS: targetSouth, tW: targetWest, focusHex: center });

      await endPlanning(page);
      await page.waitForTimeout(350);
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch2-motion.png`) });
      await page.waitForFunction(() => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st
          && st.loadedSheets.includes('painterly|arquebusier-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|howitzer-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|artillery-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|tank-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|musketman-move-sheet.webp')
          && (st.contactFrameSlugs?.includes('arquebusier') ?? false)
          && (st.contactFrameSlugs?.includes('howitzer') ?? false)
          && (st.contactFrameSlugs?.includes('artillery') ?? false);
      }, null, { timeout: 10_000 });
      const motion = await measureFrameTimes(page, 20);
      expect(motion.stats.drawnBySlug?.['arquebusier']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['howitzer']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['artillery']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['tank']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['musketman']?.move ?? 0).toBeGreaterThan(0);
    } finally {
      await context.close();
    }
  }
});

test('renders and animates Batch 3 & 4 Contemporary/Future core and Faction Unique units in painterly mode at 1000x600 and 1440x900', async ({ browser, serverURL }) => {
  test.setTimeout(180_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: s } = siegeFixture();
  // Assign distinct factions to players 0, 1, 2 so Contemporary/Future + representative Faction Uniques render together.
  s.players[0].faction = 'Germany'; // Tank -> panzer; all 6 Contemporary/Future core slugs resolve cleanly.
  s.players[1].faction = 'India'; // Knight -> war-elephant
  s.players[2].faction = 'Egypt'; // Archer -> chariot-archer
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };

  const mech = spawnUnit(s, 0, 'MechanisedInfantry', { q: center.q - 2, r: center.r + 1 }, false);
  const rocket = spawnUnit(s, 0, 'RocketArtillery', { q: center.q + 1, r: center.r }, false);
  const mbt = spawnUnit(s, 0, 'MainBattleTank', { q: center.q, r: center.r + 1 }, false);
  const hk = spawnUnit(s, 0, 'HunterKiller', { q: center.q - 1, r: center.r + 2 }, false);
  const drones = spawnUnit(s, 0, 'CombatDrone', { q: center.q - 1, r: center.r + 1 }, false);
  const autoArmour = spawnUnit(s, 0, 'AutonomousArmour', { q: center.q + 2, r: center.r }, false);
  const panzer = spawnUnit(s, 0, 'Tank', { q: center.q + 1, r: center.r - 1 }, false);
  // Enemy faction uniques visible beside the capital: India War Elephant + Egypt Chariot Archer.
  spawnUnit(s, 1, 'Knight', { q: center.q + 2, r: center.r - 1 }, false);
  spawnUnit(s, 2, 'Archer', { q: center.q + 1, r: center.r + 2 }, false);

  const targetEast = { q: center.q + 3, r: center.r };
  const targetSouth = { q: center.q - 1, r: center.r + 3 };
  spawnUnit(s, 1, 'Spearman', targetEast, false);
  spawnUnit(s, 1, 'Spearman', targetSouth, false);

  // March across several open tiles so the move cycle can draw after its first sheet load.
  const mechDestination = { q: center.q - 2, r: center.r + 4 };
  mech.goto = mechDestination;
  mbt.goto = { q: center.q, r: center.r + 2 };
  hk.goto = { q: center.q - 1, r: center.r + 3 };
  autoArmour.goto = { q: center.q + 3, r: center.r };
  panzer.goto = { q: center.q + 2, r: center.r - 1 };

  meetAll(s);
  refreshVision(s);
  const fixture = coreFixture(s);

  const expectedSlugs = [
    'mechanised-infantry', 'rocket-artillery', 'main-battle-tank',
    'hunter-killer', 'drone-swarm', 'autonomous-armour',
    'panzer', 'war-elephant', 'chariot-archer',
  ];

  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=1', { width: vp.width, height: vp.height }, 'no-preference', 1,
    );
    try {
      await page.evaluate((focusHex) => {
        (window as unknown as GameWindow).legatumMap?.centerOn?.(focusHex);
      }, center);
      await page.waitForFunction((slugs) => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st && slugs.every((sl) => st.loadedSheets.includes(`painterly|${sl}-idle-sheet.webp`));
      }, expectedSlugs, { timeout: 10_000 });
      const perf = await measureFrameTimes(page, 30);
      for (const slug of expectedSlugs) {
        expect(perf.stats.loadedSheets).toContain(`painterly|${slug}-idle-sheet.webp`);
        expect(perf.stats.drawnBySlug?.[slug]?.idle ?? 0).toBeGreaterThan(0);
      }
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch3-idle.png`) });
    } finally {
      await context.close();
    }
  }

  // Verify live ranged volleys (RocketArtillery, CombatDrone) + melee (Panzer) & movement (MechanisedInfantry) at BOTH viewports.
  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=0', { width: vp.width, height: vp.height }, 'no-preference', 0,
    );
    try {
      await page.evaluate(({ rId, dId, tE, tS, focusHex }) => {
        const w = window as unknown as GameWindow;
        w.legatumMap?.centerOn?.(focusHex);
        const g = w.legatum.getState();
        g.editOrders((o) => [
          ...o,
          { type: 'RangedAttack', unit: rId, target: tE },
          { type: 'RangedAttack', unit: dId, target: tS },
        ]);
      }, { rId: rocket.id, dId: drones.id, tE: targetEast, tS: targetSouth, focusHex: center });

      await endPlanning(page);
      await page.waitForTimeout(350);
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch3-motion.png`) });
      await page.waitForFunction(() => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st
          && st.loadedSheets.includes('painterly|rocket-artillery-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|drone-swarm-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|panzer-attack-sheet.webp')
          && st.loadedSheets.includes('painterly|mechanised-infantry-move-sheet.webp')
          && (st.contactFrameSlugs?.includes('rocket-artillery') ?? false)
          && (st.contactFrameSlugs?.includes('drone-swarm') ?? false);
      }, null, { timeout: 10_000 });
      const motion = await measureFrameTimes(page, 20);
      expect(motion.stats.drawnBySlug?.['rocket-artillery']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['drone-swarm']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['panzer']?.attack ?? 0).toBeGreaterThan(0);
      expect(motion.stats.drawnBySlug?.['mechanised-infantry']?.move ?? 0).toBeGreaterThan(0);
      expect(await page.evaluate((unit) => {
        const game = (window as unknown as GameWindow).legatum.getState();
        return game.views?.[game.seat]?.units.find((u) => u.id === unit)?.pos;
      }, mech.id)).toEqual(mechDestination);
    } finally {
      await context.close();
    }
  }
});

test('renders and animates all 15 Batch 5 Barbarian raiders in painterly mode at 1000x600 and 1440x900', async ({ browser, serverURL }) => {
  test.setTimeout(180_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: s } = siegeFixture();
  s.players[0].faction = 'Rome';
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };
  const BARB = 255;

  const placements: Array<[Parameters<typeof spawnUnit>[2], number, number]> = [
    ['Scout', -2, -1],
    ['Spearman', -1, -1],
    ['Archer', 0, -1],
    ['Pikeman', 1, -1],
    ['Crossbowman', 2, -1],
    ['Musketman', -2, 0],
    ['Arquebusier', -1, 0],
    ['Rifleman', 1, 0],
    ['FieldCannon', 2, 0],
    ['TrenchInfantry', -2, 1],
    ['Howitzer', -1, 1],
    ['Infantry', 0, 1],
    ['Artillery', 1, 1],
    ['MechanisedInfantry', 2, 1],
    ['RocketArtillery', 0, 2],
  ];
  for (const [kind, dq, dr] of placements) {
    spawnUnit(s, BARB, kind, { q: center.q + dq, r: center.r + dr }, false);
  }
  refreshVision(s);
  const fixture = coreFixture(s);

  const expectedSlugs = [
    // gate-allow: these slugs are sheet file names that still ship; only a hand-set scale for one of them left unitAnim.ts
    'barbarian-scout', 'barbarian-spearman', 'barbarian-archer', 'barbarian-pikeman', 'barbarian-crossbowman',
    'barbarian-musketman', 'barbarian-arquebusier', 'barbarian-rifleman', 'barbarian-field-cannon', 'barbarian-trench-infantry',
    'barbarian-howitzer', 'barbarian-infantry', 'barbarian-artillery', 'barbarian-mechanised-infantry', 'barbarian-rocket-artillery',
  ];

  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=1', { width: vp.width, height: vp.height }, 'no-preference', 1,
    );
    try {
      await page.evaluate((focusHex) => {
        (window as unknown as GameWindow).legatumMap?.centerOn?.(focusHex);
      }, center);
      await page.waitForFunction((slugs) => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st && slugs.every((sl) => st.loadedSheets.includes(`painterly|${sl}-idle-sheet.webp`));
      }, expectedSlugs, { timeout: 10_000 });
      const perf = await measureFrameTimes(page, 30);
      for (const slug of expectedSlugs) {
        expect(perf.stats.loadedSheets).toContain(`painterly|${slug}-idle-sheet.webp`);
        expect(perf.stats.drawnBySlug?.[slug]?.idle ?? 0).toBeGreaterThan(0);
      }
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch5-barbarians-idle.png`) });
    } finally {
      await context.close();
    }
  }

  // Verify live barbarian combat & movement during turn resolution at BOTH viewports.
  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=0', { width: vp.width, height: vp.height }, 'no-preference', 0,
    );
    try {
      await page.evaluate((focusHex) => {
        (window as unknown as GameWindow).legatumMap?.centerOn?.(focusHex);
      }, center);
      await endPlanning(page);
      await page.waitForTimeout(450);
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-batch5-barbarians-motion.png`) });
      await page.waitForFunction(() => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        if (!st) return false;
        const barbMoved = Object.entries(st.drawnBySlug ?? {}).some(([sl, c]) => sl.startsWith('barbarian-') && (c.move ?? 0) > 0);
        const barbAttacked = Object.entries(st.drawnBySlug ?? {}).some(([sl, c]) => sl.startsWith('barbarian-') && (c.attack ?? 0) > 0);
        return barbMoved || barbAttacked;
      }, null, { timeout: 10_000 });
      const motion = await measureFrameTimes(page, 20);
      const barbActive = Object.entries(motion.stats.drawnBySlug ?? {}).filter(([sl, c]) => sl.startsWith('barbarian-') && ((c.move ?? 0) > 0 || (c.attack ?? 0) > 0));
      expect(barbActive.length).toBeGreaterThan(0);
    } finally {
      await context.close();
    }
  }
});

test('renders and animates Russia Cossack and Inca Warak’aq in painterly mode at 1000x600 and 1440x900', async ({ browser, serverURL }) => {
  test.setTimeout(120_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture: s } = siegeFixture();
  s.players[0].faction = 'Russia'; // Cavalry -> cossack
  s.players[1].faction = 'Inca'; // Archer -> warakaq
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };

  const cossack = spawnUnit(s, 0, 'Cavalry', { q: center.q + 1, r: center.r }, false);
  spawnUnit(s, 1, 'Archer', { q: center.q + 2, r: center.r }, false);
  cossack.goto = { q: center.q + 2, r: center.r };

  refreshVision(s);
  const fixture = coreFixture(s);
  const expectedSlugs = ['cossack', 'warakaq'];
  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  for (const vp of viewports) {
    const { context, page } = await openIsolatedScene(
      browser, serverURL, fixture, '&sprites=painterly&spritesIdle=1', { width: vp.width, height: vp.height }, 'no-preference', 1,
    );
    try {
      await page.evaluate((focusHex) => {
        (window as unknown as GameWindow).legatumMap?.centerOn?.(focusHex);
      }, center);
      await page.waitForFunction((slugs) => {
        const st = (window as unknown as GameWindow).__legatumUnitAnimStats?.();
        return !!st && slugs.every((sl) => st.loadedSheets.includes(`painterly|${sl}-idle-sheet.webp`));
      }, expectedSlugs, { timeout: 10_000 });
      const perf = await measureFrameTimes(page, 25);
      for (const slug of expectedSlugs) {
        expect(perf.stats.loadedSheets).toContain(`painterly|${slug}-idle-sheet.webp`);
        expect(perf.stats.drawnBySlug?.[slug]?.idle ?? 0).toBeGreaterThan(0);
      }
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-cossack-warakaq-idle.png`) });
      await endPlanning(page);
      await page.waitForTimeout(450);
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-cossack-warakaq-motion.png`) });
    } finally {
      await context.close();
    }
  }
});
