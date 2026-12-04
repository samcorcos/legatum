import path from 'node:path';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import { TECHS } from '../src/data';
import { loadFixture, selectThing } from './tour/helpers';
const OUT = '/tmp/claude-0/-home-user/a09ee6db-467a-5d25-b206-1790738896c2/scratchpad/shots';
const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 390, height: 844 }];
for (const [label, cut] of [['modern', 'all'], ['early', 'Gunpowder']] as const) for (const size of SIZES) {
  test(`${label} ${size.width}`, async ({ page }) => {
    await page.setViewportSize(size);
    const state = researchFixture('India');
    const city = state.cities.find((c) => c.owner === 0 && c.isCapital)!;
    city.buildings = [];
    state.players[0].techs = cut === 'all' ? [...TECHS] : TECHS.slice(0, TECHS.indexOf(cut) + 1);
    await loadFixture(page, coreFixture(state), 2);
    await selectThing(page, 'city', city.id);
    const panel = page.locator('.city-panel');
    await page.waitForTimeout(500);
    const sel = page.locator('.city-panel select');
    if (await sel.count()) {
      const opts = await sel.first().locator('option').allTextContents();
      console.log(`OPTS ${label} ${size.width}:\n` + opts.join('\n'));
    }
    const h = await panel.evaluate((el) => el.scrollHeight);
    const ch = await panel.evaluate((el) => el.clientHeight);
    let i = 0;
    for (let y = 0; y < h && i < 14; y += Math.max(200, ch - 120), i++) {
      await panel.evaluate((el, y) => { el.scrollTop = y; }, y);
      await page.mouse.move(size.width - 5, size.height - 5);
      await page.waitForTimeout(150);
      await page.screenshot({ path: path.join(OUT, `${label}-${size.width}-${String(i).padStart(2,'0')}.png`) });
    }
    const labels = await panel.locator('[data-testid="class-label"]').evaluateAll((ns) => ns.map((n) => `${n.closest('[data-item]')?.getAttribute('data-item')}=${n.textContent}`));
    console.log(`LABELS ${label} ${size.width}: ${labels.join(' | ')}`);
    const better = await panel.locator('.unit-better').allTextContents();
    console.log(`BETTER ${label} ${size.width}: ${better.join(' | ')}`);
    const unav = await panel.locator('.production-choice.unavailable[data-item^="u:"]').evaluateAll((ns) => ns.map((n) => n.textContent));
    console.log(`UNAV ${label} ${size.width}: ${unav.join(' | ')}`);
    for (const u of ['Tank', 'Infantry', 'Fighter', 'Musketman', 'Arquebusier']) {
      const card = panel.locator(`.production-choice[data-item="u:${u}"] .prod`).first();
      if (await card.count() && size.width > 900) {
        await card.scrollIntoViewIfNeeded();
        await card.hover();
        await page.waitForTimeout(500);
        const tip = page.locator('[role="tooltip"]:not([hidden])');
        console.log(`TIP ${u} ${size.width}: ${(await tip.allTextContents()).join(' // ')}`);
        await page.screenshot({ path: path.join(OUT, `${label}-${size.width}-tip-${u}.png`) });
      }
    }
  });
}
