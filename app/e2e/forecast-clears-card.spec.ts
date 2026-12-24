// A forecast aimed where its usual width can't clear the selected unit's card (#2539): at 1000x600 it covered up to half of
// that card. It takes a narrower shape there, whole and readable, and keeps its usual one everywhere else.
import path from 'node:path';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { laterAttackFixture } from '../src/test/laterAttackFixture';
import { siegeFixture } from '../src/test/siegeFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const shots = process.env.LEGATUM_SHOTS ?? path.resolve('test-results/forecast-clears-card');

async function open(page: Page, game: string) {
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await page.addInitScript((g) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 18, names: ['Ada'], savedAt: new Date().toISOString(), game: g }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, game);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
}

/** Aim `unit` at `target` with the camera on each nearby tile in turn, and measure the forecast wherever the target lands mid-map. */
async function sweep(page: Page, unit: number, target: Hex, name: string) {
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), unit);
  await page.waitForTimeout(900); // the map's reveal glide settles first
  const seen: { x: number; width: number; share: number; cut: boolean; spill: string[]; text: string }[] = [];
  for (let dr = -1; dr <= 0; dr++) for (let dq = -4; dq <= 1; dq++) {
    await page.mouse.move(5, 5);
    await page.evaluate((h) => (window as unknown as GameWindow).legatum.getState().jumpTo(h), { q: target.q + dq, r: target.r + dr });
    await page.waitForTimeout(450);
    const at = await page.evaluate((h) => {
      const p = (window as unknown as GameWindow).legatumMap.toScreen(h), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      return { x: p.x + b.left, y: p.y + b.top };
    }, target);
    if (at.x < 540 || at.x > 740 || at.y < 150 || at.y > 430) continue;
    await page.mouse.move(at.x + 3, at.y + 3);
    await page.mouse.move(at.x, at.y);
    await expect(page.locator('.forecast')).toBeVisible();
    await page.waitForTimeout(200);
    const got = await page.evaluate(() => {
      const el = document.querySelector<HTMLElement>('.forecast')!, f = el.getBoundingClientRect(), c = document.querySelector('.unit-panel')!.getBoundingClientRect();
      const w = Math.max(0, Math.min(f.right, c.right) - Math.max(f.left, c.left)), h = Math.max(0, Math.min(f.bottom, c.bottom) - Math.max(f.top, c.top));
      // Text that runs past the card's edge, which clips it.
      const spill = [...el.querySelectorAll<HTMLElement>('*')].filter((n) => { const b = n.getBoundingClientRect(); return b.width > 0 && (b.right > f.right - 1 || b.left < f.left + 1) && !n.children.length && !!n.textContent?.trim(); }).map((n) => n.textContent!.trim());
      return { width: Math.round(f.width), share: w * h / (c.width * c.height), cut: el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1, spill, text: el.innerText };
    });
    seen.push({ x: Math.round(at.x), ...got });
    await page.screenshot({ path: path.join(shots, `${name}-${Math.round(at.x)}.png`) });
  }
  expect(seen.length).toBeGreaterThan(2);
  return seen;
}

test.use({ viewport: { width: 1000, height: 600 } });

test('a Spearman aimed at a Spearman: the forecast leaves most of the unit card in view', async ({ page }) => {
  const setup = laterAttackFixture();
  await open(page, coreFixture(setup.fixture));
  const seen = await sweep(page, setup.near, setup.target, 'field');
  for (const s of seen) {
    expect(s.share, `target at x ${s.x}`).toBeLessThan(0.25);
    expect(s.cut).toBe(false);
    expect(s.spill).toEqual([]);
  }
  expect(seen.some((s) => s.width === 300)).toBe(true);
});

// The Swiss name for Walls is the longest: it goes above its figures in the narrow card, which once cut them off at the edge.
for (const [kind, faction] of [['Spearman', undefined], ['Spearman', 'Switzerland'], ['Archer', 'Switzerland']] as const) test(`${kind} aimed at a walled, garrisoned city${faction ? ' of the Swiss' : ''}: the forecast is narrow and whole`, async ({ page }) => {
  const setup = siegeFixture({ approach: true });
  const f = setup.fixture;
  const foe = f.cities.find((c) => c.id === setup.walled)!;
  foe.name = 'Thessalonica';
  spawnUnit(f, foe.owner, 'Spearman', foe.pos, false);
  const own = spawnUnit(f, 0, kind, { q: foe.pos.q - 1, r: foe.pos.r }, false);
  refreshVision(f);
  await open(page, coreFixture(f));
  if (faction) await page.evaluate(([owner, faction]) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.set({ views: s.views!.map((v, i) => i !== s.seat ? v : { ...v, players: v.players.map((p) => p.id === owner ? { ...p, faction } : p) }) });
  }, [foe.owner, faction] as const);
  const seen = await sweep(page, own.id, foe.pos, `${faction ? 'swiss' : 'walls'}-${kind}`);
  for (const s of seen) {
    if (faction) expect(s.text).toMatch(/Alpine Redoubt/i);
    expect(s.share, `target at x ${s.x}`).toBeLessThan(0.25);
    expect(s.cut, `target at x ${s.x}, ${s.width} px wide`).toBe(false);
    expect(s.spill).toEqual([]);
  }
  expect(seen.some((s) => s.width === 300)).toBe(true);
});
