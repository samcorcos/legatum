// World Ages are how you win, so they are always in view (legatum-ui "era objectives are always visible with progress"):
// the Age cards in the sidebar with their price and your own numbers, the Pay plate, and the ledger (before any Age begins, and once one has). The numbers that need a long game are staged render-only
// on the live view with `withV2`. Set ERA_OBJ_SHOTS to a folder to keep screenshots at both laptop sizes.
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import type { useGame } from '../src/store';
import { withV2, withWorldAges, type V2Options } from '../src/test/vpV2Fixture';
import { setMapSeed } from './mapSeed';

type GameWindow = Window & { legatum: typeof useGame };

const SIZES = [{ width: 1000, height: 600 }, { width: 1440, height: 900 }];
const shots = process.env.ERA_OBJ_SHOTS;

async function start(page: Page) {
  await page.addInitScript(() => {
    if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** Stage the v2 numbers on the live view (render only): your era, what you scored, your progress. */
async function stage(page: Page, options: V2Options) {
  const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
  const view = withV2(base, options);
  await page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) }); }, view);
  await expect(page.getByTestId('era-hud')).toBeVisible();
}

async function shot(page: Page, name: string, size: { width: number }) {
  await page.mouse.move(4, 300);
  await page.waitForTimeout(300);
  if (shots) await page.screenshot({ path: join(shots, `${name}-${size.width}.png`) });
}

for (const size of SIZES) {
  test.describe(`World Ages at ${size.width}x${size.height}`, () => {
    test.use({ viewport: size });

    test('World Age cards and hidden next Age', async ({ page }) => {
      await start(page);
      // `withV2` stages three cards in the Age (a real game draws one), so the ledger lists three.
      await stage(page, { era: 2, scored: [] });
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum;
        const s = store.getState();
        const v = structuredClone(s.views![s.seat]);
        v.eras = v.eras.filter(e => e.era === 2);
        v.objective_progress = v.objective_progress.filter(p => p.era === 2);
        store.setState({ views: s.views!.map((x, i) => i === s.seat ? v : x) });
      });
      const race = page.getByRole('region', { name: 'Victory race', exact: true });
      await expect(race).toContainText('The next card is revealed when any empire enters the Medieval era');
      await race.getByRole('button', { name: 'Score ledger', exact: true }).click();
      const sheet = page.getByTestId('objective-sheet');
      await expect(sheet).not.toContainText('Age III: Medieval');
      const era = sheet.locator('.sl-row[data-row="era-2"] button');
      if (await era.getAttribute('aria-expanded') === 'false') await era.click();
      await expect(sheet.locator('#sl-detail-era-2 .vh-obj')).toHaveCount(3);
      await expect(sheet.locator('#sl-detail-era-2')).toContainText('Pay 450 Gold.');
      await expect(sheet.locator('#sl-detail-era-2')).toContainText('300 of 450 Gold');
      await shot(page, 'objective-deck', size);
    });

    test('World Ages: a card you can pay sits in the sidebar with one Pay button, the top bar says a point is ready, and Pay opens the plate', async ({ page }) => {
      await start(page);
      const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]); });
      const view = withWorldAges(base);
      await page.evaluate((v) => { const store = (window as unknown as GameWindow).legatum, s = store.getState(); store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) }); }, view);
      const cards = page.getByRole('complementary', { name: 'Empire sidebar' }).locator('.sidebar-objective');
      await cards.scrollIntoViewIfNeeded();
      const card = cards.getByTestId('age-card');
      await expect(card).toHaveAttribute('data-status', 'ready');
      await expect(card).toContainText('Classical Age · 1 VP');
      await expect(card.locator('.agc-name')).toHaveText('Tribute');
      await expect(card).toContainText('Next Age: 600 Gold');
      await expect(cards.getByTestId('age-card-pay')).toHaveCount(1);
      await expect(cards.getByTestId('age-card-tab')).toContainText('Triumph');
      // The call is in view at every size without scrolling: the top bar's chip.
      const chip = page.getByTestId('point-ready');
      await expect(chip).toContainText('+1 VP available');
      const box = (await chip.boundingBox())!;
      expect(box.x).toBeGreaterThanOrEqual(0);
      expect(box.x + box.width).toBeLessThanOrEqual(size.width);
      await shot(page, 'age-card-ready', size);
      await cards.getByTestId('age-card-pay').click();
      const plate = page.getByTestId('age-pay');
      await expect(plate).toBeVisible();
      await expect(plate).toContainText('Pay the Tribute?');
      await expect(plate.getByTestId('age-pay-risk')).toContainText('Rivals will see this.');
      // The whole plate, with both buttons, fits the window.
      const pb = (await plate.boundingBox())!;
      expect(pb.y).toBeGreaterThanOrEqual(0);
      expect(pb.y + pb.height).toBeLessThanOrEqual(size.height);
      await shot(page, 'age-pay-plate', size);
      await page.keyboard.press('Escape');
      await expect(plate).toHaveCount(0);
      await chip.click();
      await expect(page.getByTestId('age-pay')).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(plate).toHaveCount(0);

      const triumph = view.objective_progress.find((p) => p.era === 3)!;
      Object.assign(triumph, { ready: true, current: 1, blocker: null });
      await page.evaluate((v) => {
        const store = (window as unknown as GameWindow).legatum;
        const state = store.getState();
        store.setState({ views: state.views!.map((x, i) => i === state.seat ? v : x) });
      }, view);
      // One card can be paid a turn: the chip still says +1 VP and why.
      await expect(chip).toContainText('+1 VP available');
      await expect(chip).toHaveAccessibleName(/\+1\sVP available: pay the Tribute \(1 VP\)\. Pay one Age card per turn\./);
      const multiple = (await chip.boundingBox())!;
      expect(multiple.x).toBeGreaterThanOrEqual(0);
      expect(multiple.x + multiple.width).toBeLessThanOrEqual(size.width);
      await shot(page, 'age-cards-ready', size);
      await chip.click();
      await expect(plate).toContainText('Pay the Tribute?');
    });

    test('one card face up with your own count; every card of the Age is in the ledger', async ({ page }) => {
      await start(page);
      await stage(page, { era: 2, scored: [], progress: { '2:0': [300, 450], '2:1': [0, 1], '2:2': [0, 1] } });
      const hud = page.getByTestId('era-hud');
      await expect(hud.getByTestId('age-card')).toHaveCount(1);
      // A card you cannot pay yet is still named in view without scrolling: the top bar's quiet chip.
      await expect(page.getByTestId('age-card-chip')).toBeInViewport();
      // The newest open Age is face up; an older card is a tab that turns it up, with your own count on it.
      await hud.getByTestId('age-card-tab').filter({ hasText: 'Tribute' }).click();
      await expect(hud.getByTestId('age-card')).toHaveCount(1);
      await expect(hud.getByTestId('age-card').locator('.agc-name')).toHaveText('Tribute');
      await expect(hud).toContainText('300 of 450 Gold');
      await page.getByRole('region', { name: 'Victory race', exact: true }).getByRole('button', { name: 'Score ledger', exact: true }).click();
      await expect(page.getByTestId('objective-sheet')).toBeVisible();
      const era = page.locator('.sl-row[data-row="era-2"] button');
      if (await era.getAttribute('aria-expanded') === 'false') await era.click();
      await expect(page.locator('#sl-detail-era-2 .vh-obj')).toHaveCount(3);
      await shot(page, 'objective-ledger', size);
    });

    test('World Age cards in the ledger state their price in plain words and scope the capture exception', async ({ page }) => {
      await start(page);
      await stage(page, { era: 2, scored: [] });
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum;
        const s = store.getState();
        const v = structuredClone(s.views![s.seat]);
        v.eras = v.eras!.filter((e) => e.era === 2 || e.era === 3);
        v.eras[0].objectives = [{ slot: 0, family: 'Fight', name: 'Breach', vp: 1, text: 'Breach: capture a city with Walls', target: 1, price: { price: 'Captures', cities: 1 }, objective: { kind: 'Breach' } }];
        // gate-allow: mock engine text in page.evaluate; test-only ageCardFixture.ts moved to app/src/test/
        v.eras[1].objectives = [{ slot: 0, family: 'Pay', name: 'Tribute', vp: 1, text: 'Tribute: pay 450 Gold', target: 450, price: { price: 'Gold', amount: 450 }, next_price: { price: 'Gold', amount: 600 }, objective: { kind: 'Tribute' } }];
        for (const e of v.eras) e.scored_by = [];
        v.objective_progress = [
          { era: 2, slot: 0, current: 0, target: 1, entered: true, era_scored: false, ready: false },
          // gate-allow: mock engine text in page.evaluate; test-only ageCardFixture.ts moved to app/src/test/
          { era: 3, slot: 0, current: 300, target: 450, entered: true, era_scored: false, ready: false, blocker: 'The Tribute costs 450 Gold; you have 300' },
        ];
        store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
      });
      await page.getByRole('region', { name: 'Victory race', exact: true }).getByRole('button', { name: 'Score ledger', exact: true }).click();
      const sheet = page.getByTestId('objective-sheet');
      const openEra = async (era: number) => {
        const row = sheet.locator(`.sl-row[data-row="era-${era}"] button`);
        if (await row.getAttribute('aria-expanded') === 'false') await row.click();
        return sheet.locator(`#sl-detail-era-${era}`);
      };
      const tribute = await openEra(3);
      await expect(tribute).toContainText('Pay 450 Gold.');
      await expect(tribute).toContainText('300 of 450 Gold');
      await expect(tribute).toContainText('Next Age: 600 Gold');
      await expect(tribute).not.toContainText('never count');
      const breach = await openEra(2);
      await expect(breach).toContainText('Pay this card’s price to take its VP. It never expires, but the price rises each time a new Age begins.');
      await expect(breach).toContainText('Humble the mighty and Breach are not paid: the captures score by themselves, and capitals and wonder cities never count.');
      await expect(breach).toContainText('0 of 1 capture');
    });
  });
}

for (const size of [{ width: 960, height: 600 }, { width: 800, height: 600 }]) {
  test.describe(`Narrow desktop Age objective at ${size.width}x${size.height}`, () => {
    test.use({ viewport: size });

    test('clicking the top-bar Age chip keeps the full Age card readable inside .sidebar-scroll alongside leader ribbon and turn dock', async ({ page }) => {
      await start(page);
      await stage(page, { era: 2, scored: [], progress: { '2:0': [300, 450], '2:1': [0, 1], '2:2': [0, 1] } });

      const chip = page.getByTestId('age-card-chip');
      await expect(chip).toBeVisible();
      await chip.click();
      await page.mouse.move(4, 300);

      const scroll = page.locator('.right-sidebar .sidebar-scroll');
      const card = page.getByTestId('era-hud').getByTestId('age-card');
      await expect(card).toBeVisible();

      const scrollBox = (await scroll.boundingBox())!;
      const cardBox = (await card.boundingBox())!;
      // Previously @media (max-width: 960px) clamped .vp to height: 100px, leaving ~38px for .sidebar-scroll.
      expect(scrollBox.height).toBeGreaterThanOrEqual(cardBox.height);
      expect(cardBox.y).toBeGreaterThanOrEqual(scrollBox.y - 1);
      expect(cardBox.y + cardBox.height).toBeLessThanOrEqual(scrollBox.y + scrollBox.height + 1);

      // Heading, reward/age line, and progress/rules are all visible inside the card.
      await expect(card.locator('.agc-name')).toBeVisible();
      await expect(card.locator('.agc-rule')).toBeVisible();

      // Leader ribbon and Turn Action dock remain visible and inside the viewport.
      const ribbon = page.getByTestId('leader-ribbon-toggle');
      const turnCta = page.locator('.right-sidebar .turn-action-dock .cta');
      await expect(ribbon).toBeVisible();
      await expect(turnCta).toBeVisible();
      const ribbonBox = (await ribbon.boundingBox())!;
      const turnBox = (await turnCta.boundingBox())!;
      expect(ribbonBox.y).toBeGreaterThanOrEqual(0);
      expect(turnBox.y + turnBox.height).toBeLessThanOrEqual(size.height);
      expect(scrollBox.y + scrollBox.height).toBeLessThanOrEqual(turnBox.y + 1);

      // Opening the Leader Ribbon Rivals popover keeps its header (.vhc-head) visible at <= 960px.
      await ribbon.click();
      const popover = page.getByTestId('leader-ribbon-popover');
      await expect(popover).toBeVisible();
      await expect(popover.locator('.lr-popover-head')).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(popover).toHaveCount(0);
    });
  });
}

