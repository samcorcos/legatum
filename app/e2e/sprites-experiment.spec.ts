// Live running-game visual QA & benchmark harness for the opt-in Spearman spritesheet experiment (#1042).
// Compares static miniature baseline vs. painterly HD (no base), pixel-art (no base), and stone-base-on
// on the exact same seeded map at 1000x600 and 1440x900, including a crowded 18-unit scene and live turn playback.
import { mkdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { endPlanning } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';

type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap?: { toScreen(hex: Hex): { x: number; y: number }; centerOn?(hex: Hex, zoom?: number): void };
  __legatumUnitAnimStats?: () => { sheetsLoaded: number; decodedBytes: number };
};

const OUT_DIR = process.env.LEGATUM_SPRITES_QA_DIR || path.resolve('../.progress/art/sprites-qa');

function buildSpearmanScene() {
  const { fixture: s } = siegeFixture();
  // Keep a clean Spearman arena around the player's capital/front so every unit on screen is easy to compare.
  const center = s.cities[0]?.pos ?? { q: 6, r: 6 };
  const offsets: [number, number, number][] = [
    // Owner 0 (player) Spearmen
    [0, 1, 0], [1, 0, 0], [1, 1, 0], [-1, 1, 0], [0, 2, 0], [-1, 2, 0], [2, 0, 0], [2, 1, 0], [-2, 1, 0],
    // Owner 1 (enemy) Spearmen nearby for clash + crowded 18-unit scene
    [2, -1, 1], [1, -1, 1], [0, -1, 1], [-1, 0, 1], [3, 0, 1], [3, 1, 1], [2, 2, 1], [1, 2, 1], [-2, 2, 1],
  ];
  for (const [dq, dr, owner] of offsets) {
    spawnUnit(s, owner, 'Spearman', { q: center.q + dq, r: center.r + dr }, false);
  }
  refreshVision(s);
  return { fixture: coreFixture(s), center };
}

async function openScene(
  page: Page,
  fixture: ReturnType<typeof coreFixture>,
  query: string,
  viewport: { width: number; height: number },
  reducedMotion = false,
) {
  await page.setViewportSize(viewport);
  if (reducedMotion) await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.addInitScript((game) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({
      format: 'legatum-save', version: 1, client: 'wasm', turn: 15,
      names: ['Sam'], savedAt: new Date().toISOString(), game,
    }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, fixture);

  const t0 = Date.now();
  await page.goto(`/?client=wasm${query}`);
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText(/\d+/);
  // Allow canvas & lazy sprite sheets to decode and settle.
  await page.waitForTimeout(700);
  const coldLoadMs = Date.now() - t0;
  return { coldLoadMs };
}

async function measureFrameTimes(page: Page, frames = 45): Promise<{ avgMs: number; p95Ms: number; stats: { sheetsLoaded: number; decodedBytes: number } }> {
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
    const stats = (window as unknown as GameWindow).__legatumUnitAnimStats?.() ?? { sheetsLoaded: 0, decodedBytes: 0 };
    return { avgMs: Number(avgMs.toFixed(2)), p95Ms: Number(p95Ms.toFixed(2)), stats };
  }, frames);
}

test('captures side-by-side Spearman experiment screenshots, fallbacks, and perf deltas', async ({ page }) => {
  test.setTimeout(120_000);
  await mkdir(OUT_DIR, { recursive: true });
  const { fixture } = buildSpearmanScene();
  const report: Record<string, unknown> = {};

  const variants: { name: string; query: string }[] = [
    { name: 'static', query: '' },
    { name: 'painterly', query: '&sprites=painterly&spritesIdle=1' },
    { name: 'pixel', query: '&sprites=pixel&spritesIdle=1' },
    { name: 'base', query: '&sprites=base&spritesIdle=1' },
  ];

  const viewports = [
    { label: '1000x600', width: 1000, height: 600 },
    { label: '1440x900', width: 1440, height: 900 },
  ];

  for (const vp of viewports) {
    for (const v of variants) {
      const { coldLoadMs } = await openScene(page, fixture, v.query, { width: vp.width, height: vp.height });
      const perf = await measureFrameTimes(page, 45);
      // Verify default static mode loads ZERO animated sprite sheets.
      if (v.name === 'static') {
        expect(perf.stats.sheetsLoaded).toBe(0);
      }
      await page.screenshot({ path: path.join(OUT_DIR, `${vp.label}-${v.name}.png`) });
      report[`${vp.label}:${v.name}`] = { coldLoadMs, ...perf };
    }
  }

  // Verify reduced-motion fallback renders cleanly without errors.
  await openScene(page, fixture, '&sprites=painterly&spritesIdle=1', { width: 1440, height: 900 }, true);
  await page.screenshot({ path: path.join(OUT_DIR, '1440x900-reduced-motion.png') });

  // Capture a short burst of live turn playback frames for painterly move/attack motion review.
  await openScene(page, fixture, '&sprites=painterly&spritesIdle=1', { width: 1440, height: 900 }, false);
  await endPlanning(page);
  for (let i = 0; i < 12; i++) {
    await page.screenshot({ path: path.join(OUT_DIR, `motion-${String(i).padStart(2, '0')}.png`) });
    await page.waitForTimeout(90);
  }

  await writeFile(path.join(OUT_DIR, 'benchmark.json'), JSON.stringify(report, null, 2));
});
