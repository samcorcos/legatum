// Research takeover regression coverage replaces the removed alternate-era view and shortcut suites.
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { dismissInterstitials, endPlanning } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import type { useGame } from '../src/store';
import type { TechId } from '../src/types';

type GameWindow = Window & { legatum: typeof useGame };
const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 390, height: 844 }];
const out = fileURLToPath(new URL('../test-results/research-tree/', import.meta.url));
const KNOWN: TechId[] = ['Irrigation', 'BronzeWorking', 'Masonry', 'Currency', 'Writing', 'Mathematics', 'Engineering', 'IronWorking', 'CodeOfLaws', 'Philosophy', 'Feudalism', 'Education', 'CropRotation'];

async function load(page: Page, known: TechId[] = KNOWN) {
  const f = researchFixture('Switzerland');
  f.players[0].techs = [...known];
  f.players[0].science = 60;
  f.players[1].techs = [...known, 'Chivalry'];
  f.players[0].research = null as never;
  f.players[0].research_queue = [] as never;
  for (const c of f.cities) c.population = 6;
  const game = coreFixture(f);
  await page.addInitScript(({ game }) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    // The default view: no remembered choice.
  }, { game });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await dismissInterstitials(page);
  await page.locator('.topbar .research-chip').click();
  await expect(page.locator('dialog.tech-modal')).toBeVisible();
}

const plan = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState();
  const orders = s.orders[s.seat];
  const q = orders.findLast((x) => x.type === 'SetResearchQueue');
  const g = orders.findLast((x) => x.type === 'SetResearchGoal');
  return { queue: q?.type === 'SetResearchQueue' ? q.techs : [], goal: g?.type === 'SetResearchGoal' ? g.tech : undefined };
});

async function shot(page: Page, size: { width: number; height: number }, name: string) {
  await page.mouse.move(size.width - 2, size.height - 2);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(500);
  await mkdir(`${out}${size.width}x${size.height}/`, { recursive: true });
  await page.screenshot({ path: `${out}${size.width}x${size.height}/${name}.png`, animations: 'disabled' });
}

for (const size of SIZES) {
  test(`research takeover and committed queue at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(120_000);
    await page.setViewportSize(size);
    await load(page, []);
    const panel = page.locator('dialog.tech-modal');
    const tree = page.getByTestId('tech-tree');
    // gate-allow: negative assertion proves the obsolete view toggle is absent.
    await expect(page.getByRole('group', { name: 'Research view' })).toHaveCount(0);
    expect(await panel.boundingBox()).toEqual({ x: 0, y: 0, ...size });
    await expect(tree.locator('.tree-node')).toHaveCount(45);
    const node = (id: string) => tree.locator(`.tree-node[data-tech="${id}"]`);
    await expect(node('Irrigation')).toBeInViewport({ ratio: .98 });
    // Readable branch cards keep their size; the tree scrolls vertically on a short laptop window.
    await shot(page, size, '01-choose');
    await node('Masonry').click();
    expect((await plan(page)).queue).toEqual([]);
    await expect(page.getByRole('button', { name: 'Research Masonry', exact: true })).toBeInViewport();
    await page.getByRole('button', { name: 'Research Masonry', exact: true }).click();
    await node('Writing').click();
    await page.getByTestId('tree-queue').click();
    expect((await plan(page)).queue).toEqual(['Masonry', 'Writing']);
    await expect(node('Masonry').getByTestId('tree-order-badge')).toHaveText('1');
    await expect(node('Writing').getByTestId('tree-order-badge')).toHaveText('2');
    await expect(node('Masonry').locator('[role="progressbar"]')).toBeVisible();
    await shot(page, size, '02-queue');
    await node('Gunpowder').click();
    await expect(page.getByTestId('tree-ask')).toContainText('not queued yet');
    expect((await plan(page)).queue).toEqual(['Masonry', 'Writing']);
    await expect(node('Gunpowder').getByTestId('tree-order-badge')).toHaveCount(0);
    await shot(page, size, '03-preview');
    await page.getByTestId('tree-ask-queue').click();
    const queued = (await plan(page)).queue;
    expect(queued.at(-1)).toBe('Gunpowder');
    for (const [i, tech] of queued.entries()) await expect(node(tech).getByTestId('tree-order-badge')).toHaveText(String(i + 1));
    await shot(page, size, '04-path-queued');
    await node('Writing').click();
    await page.getByRole('button', { name: 'Remove Writing from the queue' }).click();
    expect((await plan(page)).queue).not.toContain('Gunpowder');
    await page.keyboard.press('Escape');
    await expect(panel).toHaveCount(0);
    await expect(page.locator('[data-game-map]')).toBeFocused();
    await page.locator('.topbar .research-chip').click();
    await expect(node('Irrigation')).toBeInViewport();
    await page.keyboard.press('Escape');
    if (size.width < 700) return; // The shared turn helper targets desktop controls; all takeover assertions above also run on mobile.
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('3', { timeout: 20_000 });
    await dismissInterstitials(page);
  });
}

for (const size of SIZES.filter((s) => s.width >= 1000)) {
  test(`strategic screens occupy the full viewport at ${size.width}`, async ({ page }) => {
    await page.setViewportSize(size); await load(page); await page.keyboard.press('Escape');
    for (const [state, selector, name] of [['citiesOpen', 'dialog.co-sheet', 'cities'], ['vpExpanded', 'dialog.vh-sheet', 'victory'], ['diplomacyOpen', 'dialog.diplomacy-takeover', 'diplomacy']] as const) {
      await page.evaluate((key) => (window as unknown as GameWindow).legatum.setState({ [key]: true }), state);
      const surface = page.locator(selector); await expect(surface).toBeVisible();
      expect(await surface.boundingBox()).toEqual({ x: 0, y: 0, ...size });
      await shot(page, size, `05-${name}`);
      await page.keyboard.press('Escape'); await expect(surface).toHaveCount(0);
    }
  });
}
