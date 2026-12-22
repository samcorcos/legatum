import { mkdir } from 'node:fs/promises';
import { resolve } from 'node:path';
import { test, expect } from './fixtures';
import { RULES, TECHS, TECH_ERA, eraTechs } from '../src/data';
import type { TechId } from '../src/types';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';

const sizes = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];
const eras = ['ancient', 'classical', 'medieval', 'renaissance', 'industrial', 'machine-age', 'world-war', 'modern', 'future'];
const shots = process.env.TECH_CARD_SHOTS ?? 'test-results/benefit-ledger';

for (const size of sizes) for (const [era, name] of eras.entries()) {
  test(`${name} benefit ledger at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(90_000);
    await page.setViewportSize(size);
    const f = researchFixture('India');
    // Every earlier technology, and enough of this era's openers that two technologies are on offer.
    const known = new Set(TECHS.filter((t) => TECH_ERA[t] < era));
    const prerequisites = (t: TechId) => (RULES.techs as unknown as Record<TechId, { prerequisites?: TechId[] }>)[t].prerequisites ?? [];
    const open = () => TECHS.filter((t) => TECH_ERA[t] === era && !known.has(t) && prerequisites(t).every((p) => known.has(p)));
    while (open().length < 2) known.add(open()[0]);
    f.players[0].techs = [...known];
    f.players[0].research = null as never;
    f.players[0].research_queue = [];
    const game = coreFixture(f);
    await page.addInitScript((game) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: '2026-10-26T12:00:00Z', game }));
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, game);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    await page.locator('.topbar .research-chip').click();
    const dialog = page.locator('dialog.tech-modal');
    // The research screen loads on first open: wait for it rather than counting at once.
    await expect(dialog.locator('.tree-node.available').first()).toBeVisible();
    await expect(dialog.locator('.benefit-ledger')).toHaveCount(1);
    // A click starts a technology and Return on a focused card switches to it, before the walk below inspects the era.
    const [first, second] = await dialog.locator('.tree-node.available').evaluateAll(nodes => nodes.slice(0, 2).map(node => (node as HTMLElement).dataset.tech!));
    expect(first).toBeTruthy(); expect(second).toBeTruthy();
    await dialog.locator(`.tree-node[data-tech="${first}"]`).click();
    await dialog.locator(`.tree-node[data-tech="${second}"]`).focus();
    await page.keyboard.press('Enter');
    await expect(dialog.locator('.tree-inspector')).toHaveAttribute('data-tech', second);
    await expect(dialog.locator(`.tree-node[data-tech="${second}"]`).getByTestId('tree-order-badge')).toHaveText('1');
    for (const tech of eraTechs(era)) {
      const node = dialog.locator(`.tree-node[data-tech="${tech}"]`);
      await node.scrollIntoViewIfNeeded();
      await expect(node).toBeInViewport({ ratio: .98 });
      await node.click();
      const ledger = dialog.locator('.tree-inspector .benefit-ledger');
      expect(await ledger.locator('.era-unlock').count()).toBeGreaterThan(0);
      const clipped = await ledger.locator('.era-unlock-label, .era-unlock-gain').evaluateAll((els) => els.filter((el) => el.scrollWidth > el.clientWidth + 1).map((el) => el.textContent));
      expect(clipped, `${tech}: full benefit labels and unit sublines`).toEqual([]);
      for (const art of await ledger.locator('img').all()) {
        await expect(art).toHaveJSProperty('complete', true);
        expect(await art.evaluate((el: HTMLImageElement) => el.naturalWidth)).toBeGreaterThan(0);
      }
      if (tech === 'Feudalism') await expect(ledger).toContainText('From Phalangite');
      if (tech === 'Guilds') await expect(ledger).toContainText('Grand Canal');
      if (tech === 'Education') await expect(ledger).toContainText('University');
      if (tech === 'StealthTechnology') {
        await expect(ledger).toContainText('Stealth Bomber'); await expect(ledger).toContainText('Stealth Fighter');
        await expect(ledger).toContainText('From Jet Fighter'); await expect(ledger).toContainText('Hangars hold 3 aircraft');
      }
    }
    await mkdir(resolve(shots), { recursive: true });
    await page.screenshot({ path: resolve(shots, `after-${name}-${size.width}x${size.height}.png`), animations: 'disabled' });
  });
}
