// The top bar at its most crowded: Iron and Coal revealed, a five-digit treasury, and either
// "Choose a technology" or the treasury warning. No two cells (or their visible text) may overlap,
// nothing may spill out of the bar, and on desktop the research text stays whole at 1440.
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { test, expect } from './fixtures';
import { openGame, openSaveFile } from './autosave';
import { improvementCity } from '../src/test/improvementsFixture';
import { coreFixture } from '../src/test/coreFixture';
import { createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { stockRow } from '../src/test/stockFixture';

const SHOTS = process.env.LEGATUM_SHOTS;
type GameWindow = Window & { legatum: typeof useGame };

async function crowdedTopBar(page: Page, touch: boolean) {
  const fixture = improvementCity({ techs: ['IronWorking'] });
  fixture.players[0].gold = 12345;
  fixture.players[0].research = null;
  fixture.players[0].research_queue = [];
  await openGame(page, coreFixture(fixture), { turn: 12, names: ['Explorer'], tap: touch });
  // The most chips there can be, all nine materials, with long figures and Iron blocking an order. Staged in the view (render only).
  await stageStockpiles(page);
  await expect(page.locator('.supply-stat')).toHaveCount(9);
  await expect(page.locator('.supply-stat .supply-resource-icon')).toHaveCount(9);
  await expect(page.getByTestId('supply-Iron')).toHaveText('4');
  await expect(page.getByTestId('supply-Coal')).toHaveText('128');
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

/** Stage nine stockpiles in the Industrial era, and a refused order short of Iron, in the local view (render only, no orders). */
async function stageStockpiles(page: Page, count = 9) {
  await page.evaluate((stockpiles) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat];
    const views = [...s.views!], errors = [...s.errors];
    // The Industrial era (4, 0-based) emphasizes Coal; all revealed resources remain accessible.
    views[s.seat] = { ...v, research: { ...v.research, era: 4 }, stockpiles };
    // gate-allow: the core's stockpile wording
    errors[s.seat] = [{ index: 0, message: 'Needs 10 Iron: you have 4. +5 a turn, ready in 2 turns.' } as (typeof errors)[number][number]];
    store.setState({ views, errors });
  }, [
    stockRow('Iron', 4, { income: [['Iron near Home', 3], ['Iron near Away, with a Mine', 3], ['Forge in Home', -1]] }),
    stockRow('Niter', 33, { income: 3 }), stockRow('Coal', 128, { income: 12 }), stockRow('Oil', 110, { aside: 10, income: 6 }), stockRow('Silicon', 45, { income: 3 }),
    stockRow('Steel', 120, { income: 3 }), stockRow('Munitions', 60, { income: 4 }), stockRow('Machines', 30, { income: 2 }), stockRow('Microchips', 14, { income: 2 }),
  ].slice(0, count));
}

/** Stage the treasury warning in the local view (render only, no orders). */
async function stageTreasuryWarning(page: Page) {
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat];
    const views = [...s.views!];
    views[s.seat] = { ...v, economy: { ...v.economy, bankruptcy: { gold: { total: -12, parts: [['Treasury', 45], ['Income', -57]] }, disband: null }, gold: 45, gold_per_turn: { total: -57, parts: [['Upkeep', -57]] } } };
    store.setState({ views });
  });
}

/** Stage an online game's connection in the local store (render only), with or without the treasury warning. */
async function stageOnline(page: Page, conn: 'open' | 'reconnecting', warned: boolean, turn: number) {
  await page.evaluate(({ conn, warned, turn }) => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const client = Object.create(s.client!, { kind: { value: 'remote' } }) as typeof s.client;
    const views = s.views!.map((v, i) => (i === s.seat ? { ...v, turn, turn_limit: 300, ...(warned ? {} : { economy: { ...v.economy, bankruptcy: null } }) } : v));
    store.setState({ client, views, net: { status: { is_local: false, seats: [] } as unknown as NonNullable<typeof s.net>['status'], mySeat: s.seat, seats: [], conn } });
  }, { conn, warned, turn });
}

/** Overlaps between top bar cells, by box and by visible text (clipped by overflow-hiding ancestors). */
function topBarProblems(page: Page) {
  return page.evaluate(() => {
    const bar = document.querySelector<HTMLElement>('.topbar')!;
    const bb = bar.getBoundingClientRect();
    type Box = { l: number; r: number; t: number; b: number };
    const cells = [...bar.querySelectorAll<HTMLElement>('.brand, .tb-stats > :not(.supplies):not(.research-slot), .materials-button, .supply-stat, .research-chip, .tb-right > *')]
      .filter((e) => e.getClientRects().length > 0);
    const texts = (cell: HTMLElement) => {
      const out: Box[] = [];
      const walker = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        if (!n.textContent?.trim()) continue;
        const range = document.createRange();
        range.selectNodeContents(n);
        for (const r of range.getClientRects()) {
          let box: Box | null = { l: r.left, r: r.right, t: r.top, b: r.bottom };
          for (let a = n.parentElement; a && a !== bar.parentElement; a = a.parentElement) {
            const cs = getComputedStyle(a);
            if (cs.display === 'none' || cs.visibility === 'hidden') { box = null; break; }
            if (cs.overflowX !== 'visible') { const ar = a.getBoundingClientRect(); box.l = Math.max(box.l, ar.left); box.r = Math.min(box.r, ar.right); }
          }
          if (box && box.r - box.l > 0.5) out.push(box);
        }
      }
      return out;
    };
    const name = (e: Element) => `${e.className} "${e.textContent?.trim().slice(0, 24)}"`;
    const data = cells.map((e) => { const b = e.getBoundingClientRect(); return { n: name(e), box: { l: b.left, r: b.right, t: b.top, b: b.bottom }, texts: texts(e) }; });
    const overlaps = (a: Box, b: Box) => Math.min(a.r, b.r) - Math.max(a.l, b.l) > 1 && Math.min(a.b, b.b) - Math.max(a.t, b.t) > 1;
    const problems = new Set<string>();
    for (const d of data) {
      if (d.box.l < bb.left - 1 || d.box.r > bb.right + 1 || d.box.t < bb.top - 1 || d.box.b > bb.bottom + 1) problems.add(`outside the bar: ${d.n}`);
    }
    for (let i = 0; i < data.length; i++) for (let j = i + 1; j < data.length; j++) {
      const a = data[i], b = data[j];
      if (overlaps(a.box, b.box)) problems.add(`cells overlap: ${a.n} × ${b.n}`);
      if (a.texts.some((ta) => b.texts.some((tb) => overlaps(ta, tb)))) problems.add(`text overlaps: ${a.n} × ${b.n}`);
    }
    return [...problems];
  });
}

/** Research text shown in full (no ellipsis) in the desktop research cell. */
function researchTruncated(page: Page) {
  return page.locator('.topbar').evaluate((bar) => [...bar.querySelectorAll<HTMLElement>('.research-chip b, .research-chip-plan > span')]
    .some((e) => e.scrollWidth > e.clientWidth));
}

const sizes = [
  { width: 1440, height: 900, touch: false },
  // The user's laptop: the Cities button shares the bar, and the research cell still shows its longest prompt whole.
  { width: 1000, height: 600, touch: false },
  { width: 1280, height: 800, touch: false },
  { width: 1024, height: 768, touch: false },
  // The narrowest window the game is laid out for, so the bar must already compact (#2535).
  { width: 700, height: 600, touch: false },
  // Touch tablets, whose buttons are at least 44 px wide.
  { width: 768, height: 1024, touch: true },
  { width: 820, height: 1180, touch: true },
];
for (const size of sizes) for (const look of ['atlas'] as const) test.describe(`${look} ${size.width}x${size.height}`, () => {
  test.use({ viewport: { width: size.width, height: size.height }, hasTouch: size.touch, isMobile: size.touch });
  test('top bar cells never overlap with all nine materials', async ({ page }) => {
    const errors: string[] = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await crowdedTopBar(page, size.touch);
    await expect(page.locator('.research-chip b')).toHaveText('Choose a technology');
    await expect.poll(() => topBarProblems(page)).toEqual([]);
    await expect.poll(() => researchTruncated(page)).toBe(false);
    // Iron blocks an order, so it carries the alert, never a lone name among the icons.
    const visibleNames = page.locator('.topbar .supply-name:visible');
    if (size.touch) {
      // Nine chips would be under 44 px each: one button lists them, and carries the alert (#4353).
      const button = page.locator('.materials-button');
      await expect(page.locator('.supply-stat:visible')).toHaveCount(0);
      await expect(button.locator('.supply-alert')).toBeVisible();
      const box = (await button.boundingBox())!;
      expect(Math.min(box.width, box.height), 'a finger can press it').toBeGreaterThanOrEqual(44);
      const alert = (await button.locator('.supply-alert').boundingBox())!;
      expect(alert.x >= box.x && alert.x + alert.width <= box.x + box.width, 'the alert is on the button').toBe(true);
      await button.tap();
      const rows = page.locator('.materials-list summary');
      await expect(rows).toHaveCount(9);
      for (const row of await rows.all()) expect((await row.boundingBox())!.height).toBeGreaterThanOrEqual(44);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/materials-list-${size.width}.png` });
      await rows.first().tap();
      await expect(page.locator('.materials-list [data-material="Iron"]')).toContainText('Forge in Home');
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/materials-iron-${size.width}.png` });
      await page.keyboard.press('Escape');
      await expect(page.locator('.materials-list')).toHaveCount(0);
    } else {
      await expect(page.locator('.supply-iron .supply-alert')).toBeVisible();
      const figure = (await page.getByTestId('supply-Iron').boundingBox())!, bar = (await page.locator('.topbar').boundingBox())!;
      expect(figure.y + figure.height, 'the alert never pushes the figure out of the bar').toBeLessThanOrEqual(bar.y + bar.height);
    }
    expect([0, 9]).toContain(await visibleNames.count());
    if (size.width === 1000) {
      await expect(visibleNames).toHaveCount(0);
      await page.locator('.supply-iron').hover();
      await expect(page.locator('.tip-summary').filter({ hasText: 'Iron: 4 free, +5 a turn. Click to see where it comes from.' })).toBeVisible();
      await page.mouse.move(5, size.height / 2);
    }
    if (size.width >= 1000) await expect(page.getByTestId('supply-Iron')).toBeVisible();
    // Iron and Coal read apart at a glance on a desktop bar: painted art at 24 px (8.9.4 review), and the Research chip
    // button is the first thing the bar drops (the research cell opens the same dialog).
    if (size.width >= 1000) {
      for (const mark of await page.locator('.supply-stat .supply-resource-icon').all()) {
        const box = (await mark.boundingBox())!;
        expect(box.width, 'a supply mark is at least 24 px').toBeGreaterThanOrEqual(24);
        expect(box.height).toBeGreaterThanOrEqual(24);
      }
      const names = await page.locator('.supply-stat .supply-resource-icon').evaluateAll((els) => els.map((e) => (e as HTMLImageElement).alt));
      expect(names).toEqual(['Iron', 'Niter', 'Coal', 'Oil', 'Silicon', 'Steel', 'Munitions', 'Machines', 'Microchips']);
    }

    await stageTreasuryWarning(page);
    await expect(page.locator('.topbar .gold-warning')).toContainText('Treasury −12 Gold');
    await expect.poll(() => topBarProblems(page)).toEqual([]);
    await expect.poll(() => researchTruncated(page)).toBe(false);
    // The last turns of a game add "of 300" to the turn.
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      store.setState({ views: s.views!.map((v, i) => (i === s.seat ? { ...v, turn: 276, turn_limit: 300 } : v)) });
    });
    await expect(page.getByTestId('turn-of')).toHaveText('of 300'); // the last step hides it
    await expect.poll(() => topBarProblems(page)).toEqual([]);
    await expect.poll(() => researchTruncated(page)).toBe(false);
    // An online game adds its connection: its word gives way to the coloured mark, never the research text.
    // Turns 12, 120 and 299 differ in how wide the year and the turn number are.
    for (const turn of [12, 120, 299]) for (const conn of ['open', 'reconnecting'] as const) for (const warned of [true, false]) {
      if (warned) await stageTreasuryWarning(page);
      await stageOnline(page, conn, warned, turn);
      await expect(page.getByTestId('turn-number')).toHaveText(`${turn}`);
      await expect(page.locator('.topbar .gold-warning')).toHaveCount(warned ? 1 : 0);
      await expect(page.locator('.topbar .net')).toContainText(conn === 'open' ? 'Online' : 'Reconnecting');
      if (SHOTS) await page.locator('.topbar').screenshot({ path: `${SHOTS}/topbar-online-${size.width}-${turn}-${conn}-${warned ? 'warned' : 'calm'}.png` });
      await expect.poll(() => topBarProblems(page), `turn ${turn}, ${conn}, ${warned ? 'with' : 'without'} the treasury warning`).toEqual([]);
      await expect.poll(() => researchTruncated(page), `the research text is whole on turn ${turn}, ${conn}, ${warned ? 'with' : 'without'} the warning`).toBe(false);
    }
    // At 1440, online and with the warning showing, three materials keep their names and the Cities button its word. The label "Research" goes first (#5252).
    if (size.width === 1440) {
      await stageTreasuryWarning(page);
      await stageOnline(page, 'open', true, 12);
      await stageStockpiles(page, 3);
      await expect(visibleNames).toHaveCount(3);
      await expect(page.getByTestId('cities-button').locator('.tb-label')).toBeVisible();
      await expect.poll(() => researchTruncated(page)).toBe(false);
    }
    expect(errors).toEqual([]);
  });
});

// The Guide and the advisor both say "Click Cities", so at the size most play at the word stays until the bar is truly full (#5252).
test.describe('the word Cities at 1000x600', () => {
  test.use({ viewport: { width: 1000, height: 600 } });
  const word = (page: Page) => page.getByTestId('cities-button').locator('.tb-label');
  const whole = async (page: Page) => {
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect.poll(() => topBarProblems(page)).toEqual([]);
    await expect.poll(() => researchTruncated(page)).toBe(false);
    expect((await page.locator('.topbar').boundingBox())!.height).toBe(52);
  };
  for (const [when, file] of [['turn 1', null], ['turn 20', 'p892-alliance-loop-t20'], ['turn 119, in the Medieval Age with two materials', 'sidebar-mid-t119']] as const) test(`shows on ${when}`, async ({ page }) => {
    if (file) await openSaveFile(page, `${file}.current.legatum.gz`);
    else await openGame(page, coreFixture(createState(makeStandardSetup('7', 'Russia', 'India', 'Ada', 'Bo'))), { turn: 1 });
    if (when.includes('Medieval')) {
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum, s = store.getState();
        store.setState({ views: s.views!.map((v, i) => (i === s.seat ? { ...v, research: { ...v.research, era: 2 } } : v)) });
      });
      await expect(page.getByTestId('era-chip')).toHaveAttribute('aria-label', /^Medieval/);
      await expect(page.locator('.supply-stat')).toHaveCount(2);
    }
    await whole(page);
    await expect(word(page)).toBeVisible();
    // The brand goes before the era's count: an early bar has room for it.
    if (!when.includes('Medieval')) await expect(page.locator('.era-chip-count')).toBeVisible();
  });
  test('gives way to its icon on a late save with nine materials, after the brand', async ({ page }) => {
    await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz');
    await stageStockpiles(page);
    await expect(page.locator('.supply-stat')).toHaveCount(9);
    await whole(page);
    await expect(page.locator('.topbar .brand')).toBeHidden();
    await expect(word(page)).toBeHidden();
    await expect(page.getByTestId('cities-button').locator('.icon')).toBeInViewport({ ratio: 1 });
  });
});
