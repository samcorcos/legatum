// The Settle lens shows every legal city site on an absolute five-band scale (user, 2026-10-11, playtest 8.8.1),
// with the relative top-three markers on top. The busy art-review map (eight empires, borders, fog, wonders and
// resources) is the stage; the real WASM core scores it. Shots: SETTLE_SHOTS=<dir>, default test-results/settle-lens.
import type { Page } from '@playwright/test';
import { expect, test } from './devServer';
import { openGame } from './autosave';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import { coreFixture } from '../src/test/coreFixture';
import { mapArtFixture } from '../src/test/mapArtFixture';
import { settleLensFixture } from '../src/test/settleLensFixture';
import { moveCost } from '../src/data';
import { distance, tileIndex, within } from '../src/hex';
import { lensRadio, overlayBox, showMapOptions } from './overlayHelpers';
import { expectGameTurn } from './tour/helpers';
import { expectAllInView } from './layoutAudit';

type Tile = { index: number; band?: string; rank?: number };
type MapWindow = Window & { legatum: typeof useGame; legatumMap: { camera: { zoom: number }; redraw(): void; lensTiles: Tile[]; toScreen(h: { q: number; r: number }): { x: number; y: number } } };
const out = process.env.SETTLE_SHOTS ? path.resolve(process.env.SETTLE_SHOTS) : path.resolve('test-results/settle-lens');
const BANDS = ['Poor', 'Fair', 'Good', 'Great', 'Exceptional'];

const { rich, indiaThreeHexSite, ...setup } = settleLensFixture();

/** The same scene with the Settler four tiles off the rich site, so Best spot is not its own tile
 * and the site inspector offers "Preview move to this site". */
function settlerAwayFixture() {
  const away = settleLensFixture(), f = away.fixture, centre = away.rich;
  const at = within(centre, 4).find((h) => {
    const i = tileIndex(h, f.width, f.height);
    return distance(h, centre) === 4 && i >= 0 && moveCost(f.terrain[i]) !== null && !f.wonder?.[i]
      && f.owner[i] < 0 && !f.units.some((u) => distance(u.pos, h) === 0);
  })!;
  f.units.find((u) => u.id === away.settler)!.pos = at;
  return { ...away, settlerAt: at };
}

async function open(page: Page, advisor = false, fixture = setup.fixture) {
  await openGame(page, coreFixture(fixture), { turn: 12, hints: advisor, waitTurn: false, waitLoaded: false });
  await expectGameTurn(page, 12);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** Select the Settler (the lens turns on by itself), centre it and set the zoom. */
async function frameSettler(page: Page, zoom: number, unit: { id: number; at: { q: number; r: number } } = { id: setup.settler!, at: setup.settlerAt! }) {
  await page.evaluate(({ id, at, zoom }) => {
    const w = window as unknown as MapWindow;
    const s = w.legatum.getState();
    s.set({ techOpen: false });
    s.select({ kind: 'unit', id });
    s.jumpTo(at);
    w.legatumMap.camera.zoom = zoom;
    w.legatumMap.redraw();
  }, { id: unit.id, at: unit.at, zoom });
  await page.waitForTimeout(600);
}

async function park(page: Page) { await page.mouse.move(2, 2); await page.waitForTimeout(250); }
async function shot(page: Page, size: string, name: string) {
  await park(page);
  await mkdir(`${out}/${size}`, { recursive: true });
  await page.screenshot({ path: `${out}/${size}/${name}.png`, animations: 'disabled' });
  await expectAllInView(page, name);
}
/** The legend says "Hover a tile for why": the answer must not open underneath it. */
const expectClearOfLegend = async (page: Page) => {
  const card = (await page.locator('.settlement-card').boundingBox())!;
  for (const [selector, name] of [['.lens-legend', 'legend'], ['.panel.minimap', 'minimap']]) {
    const b = (await page.locator(selector).boundingBox())!;
    expect(card.x + card.width <= b.x || card.x >= b.x + b.width
      || card.y + card.height <= b.y || card.y >= b.y + b.height, `the site card is clear of the ${name}`).toBe(true);
  }
};
const hoverHex = async (page: Page, hex: { q: number; r: number }) => {
  const at = await page.evaluate((hex) => {
    const map = document.querySelector('[data-game-map]')!;
    const p = (window as unknown as MapWindow).legatumMap.toScreen(hex), b = map.getBoundingClientRect();
    const x = b.left + p.x, y = b.top + p.y;
    return { x, y, hitsMap: document.elementFromPoint(x, y) === map };
  }, hex);
  expect(at.hitsMap, `the map receives the pointer at tile ${hex.q},${hex.r}`).toBe(true);
  await page.mouse.move(at.x - 4, at.y - 4); await page.mouse.move(at.x, at.y);
  await page.waitForTimeout(900);
};

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test.describe(`${width}x${height}`, () => {
    test.use({ viewport: { width, height } });
    test('Settle tints every legal site by an absolute band, with a legend and top-three markers', async ({ page }) => {
      test.setTimeout(120_000);
      const size = `${width}x${height}`;
      await open(page);
      await frameSettler(page, 0.9);
      // The legend: five bands, in order, each with its colour, and the fixed-scale promise.
      await expect(page.locator('.settle-scale [data-settle-band]')).toHaveText(BANDS.map((b) => new RegExp(`^${b}`)));
      await expect(page.locator('.settle-legend')).toContainText('Better places to found a city are darker green');
      await expect(page.locator('.settle-legend')).not.toContainText('greener');
      // No dots and no numbers: the swatches are one green from faint to deep, each with its name.
      await expect(page.locator('.settle-pips, [data-testid="settle-floor"]')).toHaveCount(0);
      await expect(page.locator('.settle-scale')).not.toContainText(/\d/);
      const swatches = await page.locator('.settle-scale .settle-swatch').evaluateAll((els) => els.map((el) => getComputedStyle(el).backgroundColor.match(/[\d.]+/g)!.slice(0, 3).map(Number)));
      expect(swatches).toHaveLength(5);
      const lightness = swatches.map(([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b);
      for (let i = 0; i < 4; i++) expect(lightness[i], `${BANDS[i]} is lighter than ${BANDS[i + 1]}`).toBeGreaterThan(lightness[i + 1]);
      for (const [r, g, b] of swatches) expect(g, 'every swatch is green').toBeGreaterThan(Math.max(r, b));
      // The key for the top three sits under the scale, in the same words as the marks on the map.
      await expect(page.getByTestId('settle-top-key')).toContainText('Top three');
      // The map lens and the core's inspected site blocker agree on every legal tile.
      const verdict = await page.evaluate(async () => {
        const w = window as unknown as MapWindow;
        const view = w.legatum.getState().views![0];
        const path = '/src/settlement.ts';
        const { knownLegalSite } = await import(/* @vite-ignore */ path) as typeof import('../src/settlement');
        const hexAt = (i: number) => ({ q: i % view.width - Math.floor(Math.floor(i / view.width) / 2), r: Math.floor(i / view.width) });
        const legal = view.tiles.map((_, i) => i).filter((i) => knownLegalSite(view, hexAt(i)));
        const tinted = w.legatumMap.lensTiles.filter((t) => t.band).map((t) => t.index).sort((a, b) => a - b);
        const tiles = w.legatumMap.lensTiles;
        return { legal, tinted, bands: [...new Set(tiles.map((t) => t.band))], ranks: tiles.filter((t) => t.rank).map((t) => t.rank).sort(), hasMapRiskMark: tiles.some((t) => 'risk' in t) };
      });
      expect(verdict.legal.length).toBeGreaterThan(100);
      expect(verdict.tinted).toEqual(verdict.legal);
      expect(verdict.bands.length).toBeGreaterThanOrEqual(3);
      expect(rich, 'the staged rich site found open land').not.toBeNull();
      expect(verdict.bands).toContain('Exceptional');
      expect(verdict.ranks).toEqual([1, 2, 3]);
      expect(verdict.hasMapRiskMark).toBe(false);
      // The taller legend must not squeeze the Settler's primary action out of view (the unit panel yields height to the dock).
      const found = await page.evaluate(() => {
        const b = [...document.querySelectorAll<HTMLButtonElement>('.unit-panel button')].find((x) => /^Found City/.test(x.textContent ?? ''))!;
        const r = b.getBoundingClientRect(), hit = (x: number, y: number) => b.contains(document.elementFromPoint(x, y));
        const d = document.querySelector('.map-lenses')!.getBoundingClientRect();
        return { whole: hit(r.left + r.width / 2, r.top + 2) && hit(r.left + r.width / 2, r.bottom - 2), overlapsDock: r.left < d.right && r.right > d.left && r.top < d.bottom && r.bottom > d.top };
      });
      expect(found.whole, 'Found City is fully visible').toBe(true);
      expect(found.overlapsDock).toBe(false);
      await shot(page, size, '01-settle-near');
      // Hover a tinted tile: a plain sentence leads, the key numbers follow, and the arithmetic stays behind Details.
      const site = await page.evaluate(() => {
        const w = window as unknown as MapWindow;
        const view = w.legatum.getState().views![0];
        const t = w.legatumMap.lensTiles.find((t) => t.band && !t.rank)!;
        return { q: t.index % view.width - Math.floor(Math.floor(t.index / view.width) / 2), r: Math.floor(t.index / view.width) };
      });
      await frameSettler(page, 0.9);
      await page.evaluate((hex) => (window as unknown as MapWindow).legatum.getState().jumpTo(hex), site);
      await page.waitForTimeout(500);
      await hoverHex(page, site);
      const card = page.locator('.settlement-card');
      await expect(card).toBeVisible();
      await expect(card).toContainText(/^(Poor|Fair|Good|Great|Exceptional) spot for a city: /);
      await expect(card).toContainText('Nearby land: ');
      await expect(card).not.toContainText(/points|outer ring|×|quality|\bhex/i);
      await expect(card.locator('[data-settle-route]')).toBeVisible();
      await expect(card).not.toContainText('greener');
      const box = await card.boundingBox();
      expect(box!.x).toBeGreaterThanOrEqual(0); expect(box!.x + box!.width).toBeLessThanOrEqual(width);
      expect(box!.y).toBeGreaterThanOrEqual(0); expect(box!.y + box!.height).toBeLessThanOrEqual(height);
      await expectClearOfLegend(page);
      await mkdir(`${out}/${size}`, { recursive: true });
      await page.screenshot({ path: `${out}/${size}/02-hover-site.png` });
      await expectAllInView(page, '02-hover-site');
      // The staged rich site: the top band, a wonder and strategic resources, in plain numbers.
      await page.evaluate((hex) => (window as unknown as MapWindow).legatum.getState().jumpTo(hex), rich!);
      await page.waitForTimeout(500);
      await hoverHex(page, rich!);
      await expect(card).toContainText(/^Exceptional spot for a city( \(unconfirmed\))?: /);
      await expect(card).toContainText(/Uluru 1 tile away: \+25% Gold \(\+1 at first\)/);
      await expect(card).toContainText(/Mount Fuji 2 tiles away: the owning city gets \+25% /);
      await expectClearOfLegend(page);
      await page.screenshot({ path: `${out}/${size}/02b-hover-exceptional.png` });
      await expectAllInView(page, '02b-hover-exceptional');
      // The click-through keeps the same plain lead and puts every weight and point behind a Details toggle.
      await showMapOptions(page);
      const bestSite = page.getByRole('button', { name: 'Inspect best spot', exact: true });
      await bestSite.focus();
      await expect(bestSite).toBeFocused();
      await bestSite.click();
      const inspector = page.getByLabel('Settlement suitability').last();
      await expect(inspector.locator('[data-settle-band]')).toContainText('spot for a city');
      await expect.poll(() => inspector.evaluate((el) => {
        const card = el.closest('.map-touch-card')!.getBoundingClientRect();
        const legend = document.querySelector('.minimap .lens-legend')!.getBoundingClientRect();
        return card.right <= legend.left || card.left >= legend.right || card.bottom <= legend.top || card.top >= legend.bottom;
      }), { message: 'the ranked site inspector clears the Settle legend' }).toBe(true);
      // A short laptop window (#1541): the card keeps room for its explanation and its button.
      const inspectorCard = await inspector.evaluate((el) => el.closest('.map-touch-card')!.getBoundingClientRect().toJSON());
      expect(inspectorCard.height, 'the site inspector is tall enough to read').toBeGreaterThanOrEqual(160);
      const details = inspector.locator('.settlement-breakdown');
      await expect(details.locator('summary')).toHaveText('Details');
      expect(await details.evaluate((el) => (el as HTMLDetailsElement).open)).toBe(false);
      expect((await inspector.locator('[data-settle-band], .settlement-reasons, .settlement-route').allTextContents()).join(' ')).not.toMatch(/outer ring|×|points/);
      await shot(page, size, '02c-inspect-closed');
      await details.locator('summary').click();
      await expect(inspector).toContainText('Site quality:');
      await shot(page, size, '02d-inspect-details');
      await page.getByRole('button', { name: 'Close tile actions' }).click();
      // An illegal land tile says why: a tile beside a city is too close.
      const near = await page.evaluate(() => {
        const w = window as unknown as MapWindow;
        const view = w.legatum.getState().views![0];
        const city = view.cities.find((c) => c.owner === view.me)!;
        return { q: city.pos.q + 1, r: city.pos.r };
      });
      await page.evaluate((hex) => (window as unknown as MapWindow).legatum.getState().jumpTo(hex), near);
      await page.waitForTimeout(500);
      await hoverHex(page, near);
      await expect(page.getByTestId('tile-note')).toContainText(/^Cannot settle here: Too close to .+; cities must be at least 3 tiles apart/);
      await page.screenshot({ path: `${out}/${size}/03-hover-illegal.png` });
      await expectAllInView(page, '03-hover-illegal');
      expect(indiaThreeHexSite).not.toBeNull();
      await page.evaluate((hex) => (window as unknown as MapWindow).legatum.getState().jumpTo(hex), indiaThreeHexSite!);
      await page.waitForTimeout(500);
      await hoverHex(page, indiaThreeHexSite!);
      await expect(page.locator('.settlement-card')).toBeVisible();
      await expect(page.getByTestId('tile-note')).toHaveCount(0);
      // Zoomed out the tint stays.
      await frameSettler(page, 0.45);
      await shot(page, size, '04-settle-out');
      await frameSettler(page, 1.5);
      await shot(page, size, '05-settle-close');
      // The legend and the top-three buttons still fit at this window size.
      const dock = await page.locator('.map-lenses').boundingBox();
      expect(dock!.y + dock!.height).toBeLessThanOrEqual(height);
      expect(dock!.y).toBeGreaterThan(0);
      await expect(page.locator('[data-settle-rank]')).toHaveText(['Best spot', '#2', '#3']);
    });
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) for (const advisor of [true, false]) test.describe(`site inspector at ${width}x${height} (#1541), advisor ${advisor ? 'on' : 'off'}`, () => {
  test.use({ viewport: { width, height } });
  test('Best spot away from the Settler keeps a readable card with its Preview button in view', async ({ page }) => {
    const away = settlerAwayFixture();
    await open(page, advisor, away.fixture);
    await frameSettler(page, 1, { id: away.settler!, at: away.settlerAt });
    await expect(page.locator('.advisor-card')).toHaveCount(advisor ? 1 : 0);
    await showMapOptions(page);
    await page.getByRole('button', { name: 'Inspect best spot', exact: true }).click();
    const inspector = page.getByLabel('Settlement suitability').last();
    await expect(inspector.locator('[data-settle-band]')).toBeVisible();
    const best = await page.evaluate(() => {
      const w = window as unknown as MapWindow;
      const tile = w.legatumMap.lensTiles.find((t) => t.rank === 1)!;
      const width = w.legatum.getState().views![0].width;
      const col = tile.index % width, row = Math.floor(tile.index / width);
      return { q: col - (row - (row & 1)) / 2, r: row };
    });
    expect(distance(best, away.settlerAt), 'Best spot is not the Settler\'s own tile').toBeGreaterThan(0);
    await expect.poll(() => inspector.evaluate((el) => Math.round(el.closest('.map-touch-card')!.getBoundingClientRect().height)),
      { message: 'the site inspector is tall enough to read' }).toBeGreaterThanOrEqual(160);
    // The action shows without scrolling the page or the card: it is in the window, inside the card's
    // unscrolled box, and it is what the pointer hits at both its top and bottom edge.
    const preview = page.getByRole('button', { name: 'Preview move to this site' });
    await expect(preview).toBeVisible();
    await expect(preview).toBeInViewport({ ratio: 1 });
    const shown = await preview.evaluate((b) => {
      const card = b.closest('.map-touch-card')!, c = card.getBoundingClientRect(), r = b.getBoundingClientRect();
      const hit = (y: number) => b.contains(document.elementFromPoint(r.left + r.width / 2, y));
      return { scrolled: card.scrollTop, inside: r.top >= c.top && r.bottom <= c.bottom, hits: hit(r.top + 2) && hit(r.bottom - 2) };
    });
    expect(shown, 'Preview move is visible without scrolling').toEqual({ scrolled: 0, inside: true, hits: true });
    const clear = await inspector.evaluate((el) => {
      const card = el.closest('.map-touch-card')!.getBoundingClientRect();
      return [...document.querySelectorAll('.topbar, .advisor-card, .unit-panel, .minimap .lens-legend, .seatbar > *')].every((o) => {
        const b = o.getBoundingClientRect();
        return b.height === 0 || card.right <= b.left || card.left >= b.right || card.bottom <= b.top || card.top >= b.bottom;
      });
    });
    expect(clear, 'the site inspector covers none of the top bar, advisor, unit panel, legend or seat bar').toBe(true);
    const overHex = await page.evaluate((hex) => {
      const w = window as unknown as MapWindow;
      const map = document.querySelector('[data-game-map]')!.getBoundingClientRect(), p = w.legatumMap.toScreen(hex);
      const card = document.querySelector('.map-touch-card')!.getBoundingClientRect();
      const x = map.left + p.x, y = map.top + p.y;
      return x > card.left && x < card.right && y > card.top && y < card.bottom;
    }, best);
    expect(overHex, 'the site inspector leaves the Best spot tile in view').toBe(false);
    await shot(page, `${width}x${height}`, `06-inspect-preview-advisor-${advisor ? 'on' : 'off'}`);
    // Opening Details scrolls the explanation inside the card; the action stays put and in view.
    await inspector.locator('.settlement-breakdown summary').click();
    await expect(inspector).toContainText('Site quality:');
    await expect.poll(() => inspector.locator('.settlement-score').evaluate((el) => {
      const foot = document.querySelector('.settle-preview')!.getBoundingClientRect(), r = el.getBoundingClientRect();
      return r.top >= el.closest('.map-touch-card')!.getBoundingClientRect().top && r.bottom <= foot.top;
    }), { message: 'the first line of Details shows as soon as it opens' }).toBe(true);
    await expect(preview).toBeInViewport({ ratio: 1 });
    const pinned = await preview.evaluate((b) => {
      const r = b.getBoundingClientRect(), x = r.left + r.width / 2, foot = b.parentElement!;
      const card = b.closest('.map-touch-card')!.getBoundingClientRect();
      // Nothing scrolled shows in the strip between the button and the card's bottom edge.
      return { hit: b.contains(document.elementFromPoint(x, r.top + r.height / 2)), below: document.elementFromPoint(x, (r.bottom + card.bottom) / 2) === foot };
    });
    expect(pinned, 'Preview move stays in view, with no text showing under it, with Details open').toEqual({ hit: true, below: true });
    await shot(page, `${width}x${height}`, `06b-inspect-details-advisor-${advisor ? 'on' : 'off'}`);
  });
});

// A touch tablet has no room beside most tiles, so the card takes the centre slot or a clear band (#2462).
test.describe('site inspector on a 1024x768 touch tablet', () => {
  test.use({ viewport: { width: 1024, height: 768 }, hasTouch: true });
  test('Best spot, #2 and #3 each open a card clear of their own tile', async ({ page }) => {
    const away = settlerAwayFixture();
    await open(page, false, away.fixture);
    await frameSettler(page, 1, { id: away.settler!, at: away.settlerAt });
    for (const [rank, name] of [[1, 'Inspect best spot'], [2, 'Inspect recommended site 2'], [3, 'Inspect recommended site 3']] as const) {
      await showMapOptions(page);
      await page.getByRole('button', { name, exact: true }).click();
      await expect(page.getByLabel('Settlement suitability').last().locator('[data-settle-band]')).toBeVisible();
      await page.waitForTimeout(600);
      const at = await page.evaluate((rank) => {
        const w = window as unknown as MapWindow;
        const tile = w.legatumMap.lensTiles.find((t) => t.rank === rank)!;
        const width = w.legatum.getState().views![0].width;
        const col = tile.index % width, row = Math.floor(tile.index / width);
        const map = document.querySelector('[data-game-map]')!.getBoundingClientRect(), p = w.legatumMap.toScreen({ q: col - (row - (row & 1)) / 2, r: row });
        const card = document.querySelector('.map-touch-card')!.getBoundingClientRect();
        const x = map.left + p.x, y = map.top + p.y;
        return { over: x > card.left && x < card.right && y > card.top && y < card.bottom, height: Math.round(card.height) };
      }, rank);
      expect(at.over, `the site card leaves tile ${name} in view`).toBe(false);
      expect(at.height, 'the site card is tall enough to read').toBeGreaterThanOrEqual(160);
      await shot(page, '1024x768-touch', `07-inspect-rank-${rank}`);
    }
  });
});

test.describe('hidden-city founding gap', () => {
  test.use({ viewport: { width: 1000, height: 600 } });
  test('removes a newly blocked explored site from the Settle lens and gives its anonymous tile-card reason', async ({ page }) => {
    test.setTimeout(120_000);
    await open(page);
    await frameSettler(page, 0.9);
    const target = rich!;
    await page.evaluate((hex) => (window as unknown as MapWindow).legatum.getState().jumpTo(hex), target);
    await page.waitForTimeout(500);
    await hoverHex(page, target);
    await expect(page.locator('.settlement-card')).toBeVisible();
    const index = await page.evaluate((hex) => {
      const w = window as unknown as MapWindow;
      const state = w.legatum.getState();
      const view = state.views![0];
      const index = hex.r * view.width + hex.q + Math.floor(hex.r / 2);
      state.set({ views: [{ ...view, city_gap_blocked: [...(view.city_gap_blocked ?? []), hex] }, ...state.views!.slice(1)] });
      return index;
    }, target);
    await expect.poll(() => page.evaluate((i) => (window as unknown as MapWindow).legatumMap.lensTiles.some((t) => t.index === i && !!t.band), index)).toBe(false);
    await hoverHex(page, target);
    await expect(page.locator('.settlement-card')).toHaveCount(0);
    await expect(page.getByTestId('tile-note')).toHaveText('Too close to another city to found one here');
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test.describe(`map overlays ${size.width}x${size.height}`, () => {
    test.use({ viewport: size });
    test('Yields stacks over Default and Settle and survives reload', async ({ page }) => {
      const game = coreFixture(mapArtFixture().fixture);
      await openGame(page, game, { turn: 12, names: ['Player'] });
      for (let i = 0; i < 4 && await page.locator('.moment-card:not(.losses-card)').first().isVisible(); i++) await page.keyboard.press('Escape');
      await showMapOptions(page);
      await expect(page.locator('.lens-bar button')).toHaveText(['Default', 'Settle', 'YieldsY', 'PinsN']);
      await expect(overlayBox(page, 'Yields')).not.toBeChecked();
      await overlayBox(page, 'Yields').click();
      await expect(overlayBox(page, 'Yields')).toHaveAttribute('title', /One icon per point/);
      for (const lens of ['Settle', 'Default']) {
        await showMapOptions(page);
        await lensRadio(page, lens).click();
        await showMapOptions(page);
        await expect(overlayBox(page, 'Yields')).toBeChecked();
        // The Settler is still selected: the bar stays in either lens, without the minimap (#4928).
        await expect(page.locator('.unit-panel[data-unit-kind="Settler"]')).toBeVisible();
        await expect(page.getByTestId('minimap-canvas')).toBeHidden();
        await shot(page, `${size.width}x${size.height}`, `settler-selected-${lens.toLowerCase()}`);
      }
      await page.reload();
      await page.getByRole('button', { name: /^Continue/ }).click();
      await expect(page.getByTestId('turn-number')).toHaveText('12');
      for (let i = 0; i < 4 && await page.locator('.moment-card:not(.losses-card)').first().isVisible(); i++) await page.keyboard.press('Escape');
      await showMapOptions(page);
      await expect(overlayBox(page, 'Yields')).toBeChecked();
      expect(await page.evaluate(() => JSON.parse(localStorage.getItem('legatum.map-overlays.v1')!))).toEqual({ yields: true });
      await overlayBox(page, 'Yields').click();
      await expect(overlayBox(page, 'Yields')).not.toBeChecked();
    });
  });
}

test.describe('map overlays 800x600', () => {
  test.use({ viewport: { width: 800, height: 600 } });
  test('a rival’s notice covers neither a selected Settler’s lens bar, nor the Settle key, nor its card', async ({ page }) => {
    await open(page);
    await frameSettler(page, 0.9);
    for (const lens of ['Settle', 'Default'] as const) for (const kind of ['era', 'point'] as const) {
      await lensRadio(page, lens).click();
      await page.evaluate(({ kind, hash }) => {
        const s = (window as unknown as MapWindow).legatum.getState(), v = s.views![s.seat]!, player = v.players.find((p) => p.team !== v.team)!.id;
        const event = kind === 'era' ? { type: 'EraEntered' as const, player, era: 2, first: false } : { type: 'MissionCompleted' as const, player, chapter: 1, route: 1, vp: 1, name: 'Gergovia', city: 1 };
        // Each turn's notices show once: a later turn each time.
        s.set({ report: { turn: v.turn + hash, hash: `${hash}`, lines: s.views!.map(() => []), events: s.views!.map(() => [event as never]) }, reportOpen: false });
      }, { kind, hash: (lens === 'Settle' ? 0 : 2) + (kind === 'era' ? 0 : 1) });
      const notice = page.getByTestId(`${kind}-notice`);
      await expect(notice).toBeVisible();
      await expect.poll(async () => {
        const foot = (await notice.boundingBox())!, dock = (await page.locator('.minimap').boundingBox())!, card = (await page.locator('.unit-panel').boundingBox())!;
        return { aboveLens: foot.y + foot.height <= dock.y, clearOfCard: foot.y >= card.y + card.height || foot.x >= card.x + card.width };
      }, { message: `${kind} notice, ${lens} lens` }).toEqual({ aboveLens: true, clearOfCard: true });
      if (lens === 'Settle') await page.getByRole('button', { name: 'Inspect best spot' }).click({ trial: true });
      await shot(page, '800x600', `settler-selected-${lens.toLowerCase()}-${kind}-notice`);
      await notice.getByRole('button', { name: 'Dismiss' }).click();
      await expect(notice).toBeHidden();
    }
  });
});
