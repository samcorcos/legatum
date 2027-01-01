// Screen tour, the amounts shown before a choice (#4879): a site for a city, a natural wonder, and technologies that add a percentage.
// Shots land in test-results/screen-tour/<size>/real-amounts/.
import type { Locator } from '@playwright/test';
import { expect, test } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { WONDER_CARDS, crowdedSite, realAmounts, wonderCard } from '../../src/test/realAmountsFixture';
import { SIZES, aim, loadFixture, parkMouse, selectThing, shot } from './helpers';

test.describe.configure({ mode: 'parallel' });

/** The card covers no part of `other`. */
async function keepsOff(card: Locator, other: Locator) {
  const [a, b] = [(await card.boundingBox())!, (await other.boundingBox())!];
  expect(a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height, JSON.stringify([a, b])).toBe(false);
}

const setup = realAmounts(), crowded = crowdedSite();
for (const size of SIZES) test.describe(`screen tour ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('a site says what the network adds and what corruption takes', async ({ page }) => {
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await selectThing(page, 'unit', setup.settler);
    const card = page.locator('.settlement-card');
    await aim(page, setup.near, card);
    await expect(card.locator('[data-settle-line="network"]')).toContainText(/within 5 tiles: \+1 /);
    await expect(card).toBeInViewport({ ratio: 1 });
    await shot(page, size, '01-site-in-the-network');
    await parkMouse(page);
    await aim(page, setup.far, card);
    await expect(card.locator('[data-settle-line="corruption"]')).toHaveText(/^Corruption \d+ tiles from the capital: −.+ at first$/);
    // At the laptop size each amount keeps to one line.
    if (size.width === 1000) expect(await card.locator('[data-settle-line="corruption"]').evaluate((el) => el.getBoundingClientRect().height)).toBeLessThan(24);
    await expect(card.getByTestId('settle-wonders')).toContainText(/: \+25% Food \(\+\d+ at first\)/);
    await expect(card).toBeInViewport({ ratio: 1 });
    await shot(page, size, '02-site-far-away-with-a-wonder');
  });

  test('a site with every line at once is whole', async ({ page }) => {
    await loadFixture(page, coreFixture(crowded.fixture), 2);
    await selectThing(page, 'unit', crowded.settler);
    const card = page.locator('.settlement-card');
    await aim(page, crowded.site, card);
    for (const line of ['land', 'resources', 'network', 'corruption', 'foreign', 'unknown', 'risk']) await expect(card.locator(`[data-settle-line="${line}"]`), line).toBeVisible();
    await expect(card.getByTestId('settle-wonders').locator('li')).toHaveCount(2);
    await expect(card.getByTestId('settle-joins')).toBeVisible();
    await expect(card).toBeInViewport({ ratio: 1 });
    // Nothing is cut off inside the card: no part runs past its edges, and no text is wider than its box.
    expect(await card.evaluate((el) => {
      const box = el.getBoundingClientRect();
      return [el, ...el.querySelectorAll('*')].filter((x) => { const r = x.getBoundingClientRect(); return !x.matches('.sr-only, .sr-only *') && (r.bottom > box.bottom + 1 || r.right > box.right + 1); }).map((x) => x.textContent)
        .concat(el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1 ? ['the card scrolls'] : []);
    })).toEqual([]);
    // The Settler may found a city where it stands: the card keeps off that button.
    const button = page.locator('.unit-panel').getByRole('button', { name: /^Found City/ });
    await expect(button).toBeEnabled();
    await keepsOff(card, button);
    await shot(page, size, '06-site-with-every-line');
  });

  test('a natural wonder says which city would gain what', async ({ page }) => {
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await page.evaluate((hex) => (window as unknown as { legatum: { getState(): { select(x: null): void; jumpTo(h: unknown): void } } }).legatum.getState().jumpTo(hex), setup.wonder);
    const card = page.locator('.tilecard');
    await aim(page, setup.wonder, card);
    await expect(card.getByTestId('wonder-owner')).toHaveText(/ would get \+\d+ Food from it each turn\.$/);
    await expect(card).toBeInViewport({ ratio: 1 });
    await keepsOff(card, page.locator('.unit-panel'));
    await shot(page, size, '03-wonder-tile');
  });

  for (const [i, kind] of WONDER_CARDS.entries()) test(`a natural wonder's card keeps off the Settler's panel and its buttons: ${kind.kind}`, async ({ page }) => {
    const { fixture, settler, tile } = wonderCard(kind);
    await loadFixture(page, coreFixture(fixture), 2);
    await selectThing(page, 'unit', settler);
    await page.evaluate((hex) => (window as unknown as { legatum: { getState(): { jumpTo(h: unknown): void } } }).legatum.getState().jumpTo(hex), tile);
    const card = page.locator('.tilecard');
    await aim(page, tile, card);
    await expect(card.getByTestId('wonder-owner')).toHaveText(kind.says);
    await expect(card).toBeInViewport({ ratio: 1 });
    await shot(page, size, `07-wonder-card-${i + 1}`);
    const panel = page.locator('.unit-panel');
    await expect(panel.getByRole('button', { name: /^Found City/ })).toBeEnabled();
    await keepsOff(card, panel);
  });

  test('a percentage technology says what it adds with today’s cities', async ({ page }) => {
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await page.locator('.topbar .research-chip').click();
    for (const [tech, text, name] of [['ScientificMethod', 'Science', '04-scientific-method'], ['RecursiveAi', 'Production', '05-recursive-ai']] as const) {
      const node = page.locator(`dialog.tech-modal[open] .tree-node[data-tech="${tech}"]`);
      await node.scrollIntoViewIfNeeded();
      await node.click();
      const today = page.locator(`.tree-inspector[data-tech="${tech}"]`).getByTestId('effect-today');
      await expect(today).toHaveText(new RegExp(`^\\+\\d+ ${text} a turn with today’s cities$`));
      await expect(today).toBeInViewport({ ratio: 1 });
      await page.mouse.move(2, 2);
      // #5270: a fourth line of gains is cut by 2 px at 1000x600.
      await shot(page, size, name, /cut by .*span\.tn-benefits/);
    }
  });
});
