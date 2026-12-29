// Faction-specific gameplay and UI checks: Sparta healing & Iron Guard rank, Celtic city sack,
// Switzerland interest & tolls, Mongol horse discount & Keshig forecast, and legacy Sakoku.
import { mkdir } from 'node:fs/promises';
import { join } from 'node:path';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { MELEE_VS_MOUNTED_LABEL } from '../src/combat';
import { thresholdsFor } from '../src/promotion';
import { captureOrdersFixture } from '../src/test/captureOrdersFixture';
import { coreFixture } from '../src/test/coreFixture';
import { sakokuCoreSave, sakokuRivalCoreSave } from '../src/test/goalActionsFixture';
import { keshigFixture } from '../src/test/keshigFixture';
import { promotionFixture } from '../src/test/promotionFixture';
import { test, expect } from './fixtures';
import { disableHints, openGame } from './autosave';
import { setMapSeed } from './mapSeed';
import { openRivals } from './rivalsDrawer';
import { revealSidebar } from './sidebarAssertions';
import { expectRaceWhole, meetEveryone } from './tour/helpers';
import { endPlanning } from './turnActions';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { camera: { zoom: number }; redraw(): void; toScreen(hex: Hex): { x: number; y: number } } };
const DESKTOP_SIZES = [{ name: '1000x600', width: 1000, height: 600 }, { name: '1440x900', width: 1440, height: 900 }] as const;

test.describe('Sparta', () => {
  const healSetup = promotionFixture();
  healSetup.fixture.players[0].faction = 'Sparta';
  healSetup.fixture.units.find((unit) => unit.id === healSetup.pikeman)!.hp = 40;
  // A wounded enemy, so the attack is a certain lone kill (#2303: unit kills no longer heal Spartans).
  healSetup.fixture.units.find((unit) => unit.id === healSetup.enemy)!.hp = 15;

  async function selectUnit(page: Page, id: number) {
    await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
      s.select({ kind: 'unit', id });
      s.jumpTo(view.units.find((u) => u.id === id)!.pos);
    }, id);
  }

  async function unitPoint(page: Page, id: number) {
    await expect.poll(() => page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
      const p = (window as unknown as GameWindow).legatumMap.toScreen(view.units.find((u) => u.id === id)!.pos);
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      return Math.max(0, -p.x, p.x - b.width, -p.y, p.y - b.height);
    }, id)).toBe(0);
    return page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
      const p = (window as unknown as GameWindow).legatumMap.toScreen(view.units.find((u) => u.id === id)!.pos);
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      return { x: p.x + b.left, y: p.y + b.top };
    }, id);
  }

  for (const size of DESKTOP_SIZES) {
    test(`Sparta Fortify heals at the normal rate and unit kills do not heal at ${size.width}x${size.height}`, async ({ page }, testInfo) => {
      await openGame(page, coreFixture(healSetup.fixture), { turn: 2, names: ['Explorer'] });
      await page.setViewportSize(size);
      await selectUnit(page, healSetup.pikeman);
      const heal = page.locator('.unit-panel button.act', { hasText: /^Fortify/ });
      await expect(heal).toBeVisible();
      await expect(heal).toBeEnabled();
      await expect(page.locator('.unit-panel .act-reason', { hasText: 'No healing' })).toHaveCount(0);
      await expect(page.locator('.unit-panel .up-hints')).toContainText('heal up to 10 health');
      await page.screenshot({ path: testInfo.outputPath(`sparta-heal-${size.width}x${size.height}.png`), animations: 'disabled' });

      await page.mouse.move(5, size.height / 2);
      const at = await unitPoint(page, healSetup.enemy);
      await page.mouse.move(at.x, at.y);
      const card = page.locator('.forecast');
      await expect(card).toBeVisible();
      await expect(card.getByTestId('forecast-attacker-hp')).toBeVisible();
      await expect(card.getByTestId('forecast-attacker-hp')).toHaveText('Health 40 → 27');
      const outcome = card.getByTestId('forecast-outcome');
      await expect(outcome).toBeVisible();
      await expect(outcome).not.toContainText('heals');
      await page.screenshot({ path: testInfo.outputPath(`sparta-forecast-${size.width}x${size.height}.png`), animations: 'disabled' });

      await page.mouse.move(5, size.height / 2);
      await selectUnit(page, healSetup.pikeman);
      await page.keyboard.press('f');
      await expect.poll(() => page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        return s.orders[s.seat].filter((o) => o.type === 'SleepUnit').length;
      })).toBe(1);
    });
  }

  test('Spartan Veteran shows its crest, six-part insignia and rank at desktop sizes', async ({ page }, testInfo) => {
    const veteranSetup = promotionFixture();
    veteranSetup.fixture.players[0].faction = 'Sparta';
    veteranSetup.fixture.units.find((unit) => unit.id === veteranSetup.pikeman)!.xp = thresholdsFor('Sparta')[5];
    await openGame(page, coreFixture(veteranSetup.fixture), { turn: 2, names: ['Explorer'] });

    for (const size of [{ width: 1000, height: 600 }, { width: 1280, height: 800 }, { width: 1440, height: 900 }]) {
      await page.setViewportSize(size);
      await selectUnit(page, veteranSetup.pikeman);
      const rank = page.locator('.unit-panel .up-rank');
      await expect(rank).toContainText('Spartan Veteran');
      await expect(rank).toContainText('Level 6 · +60%');
      await expect(rank.locator('.rank-insignia')).toHaveAttribute('aria-label', 'Spartan Veteran, level 6');
      await expect(rank.locator('.promo-pips')).toHaveCount(0);
      await expect(rank.locator('.rank-insignia g')).toHaveCount(6);
      await expect(rank.locator('.rank-insignia path[d="M9 21 L12 16 L15 21"]')).toHaveCount(2);
      const box = await rank.boundingBox();
      expect(box).not.toBeNull();
      expect(box!.x + box!.width).toBeLessThanOrEqual(size.width);
      await page.screenshot({ path: testInfo.outputPath(`iron-guard-${size.width}x${size.height}.png`), animations: 'disabled' });
    }
  });
});

test.describe('Celts', () => {
  test('a Celtic capture reports the sack and Gold carried off', async ({ page }) => {
    const { state, attackers } = captureOrdersFixture();
    state.players[0].faction = 'Celts';
    await openGame(page, coreFixture(state), { turn: 1, names: ['Player 1'] });
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), attackers[0]);
    const forecast = page.locator('.forecast');
    await expect.poll(async () => {
      const point = await page.evaluate((target) => {
        const p = (window as unknown as GameWindow).legatumMap.toScreen(target);
        const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: p.x + b.left, y: p.y + b.top };
      }, state.cities[0].pos);
      await page.mouse.move(point.x, point.y);
      return forecast.isVisible();
    }).toBe(true);
    await expect(forecast.getByTestId('forecast-sack')).toHaveText('The city burns for +180 Gold (60 per population).');
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('2');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true }));
    const report = page.getByRole('complementary', { name: 'Turn report' });
    await expect(report).toContainText('sacked');
    await expect(report).toContainText(/carried off \d+ Gold/);
    const event = await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { report?: { events: { type: string; sack_gold?: number }[][] } } } }).legatum.getState();
      return s.report?.events.flat().find((e) => e.type === 'CityRazed' && e.sack_gold !== undefined)?.sack_gold ?? null;
    });
    expect(event).toBe(180);
  });
});

test.describe('Switzerland', () => {
  const shots = process.env.SWISS_SHOTS;
  const SENTENCE = 'Each city earns +1 Gold for every 2 population. Every 100 Gold in your treasury earns +1 Gold a turn in interest.';

  async function chooseSwitzerland(page: Page) {
    await disableHints(page);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await expect(stage).toBeVisible();
    await page.getByRole('option', { name: 'Switzerland' }).click();
    return stage;
  }

  for (const size of DESKTOP_SIZES) {
    test.describe(`Switzerland's income at ${size.width}x${size.height}`, () => {
      test.use({ viewport: size });

      test('the faction sheet says tolls and interest in plain words, with no maximum, and fits whole', async ({ page }) => {
        const stage = await chooseSwitzerland(page);
        const sheet = stage.getByTestId('faction-sheet');
        await expect(sheet.locator('.fs-sheet-name')).toContainText('Switzerland');
        await expect(sheet).toContainText(SENTENCE);
        await expect(sheet).toContainText('Swiss units cross Mountains at the same movement cost as Hills.');
        await expect(sheet).not.toContainText(/complete pair|up to \+5|max 5|Gold held adds/i);
        expect(await sheet.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
        await page.mouse.move(size.width - 2, size.height - 2);
        await page.waitForTimeout(500);
        if (shots) await page.screenshot({ path: join(shots, `swiss-sheet-${size.width}.png`) });
      });

      test('the Gold breakdown lists interest as its own line', async ({ page }) => {
        const stage = await chooseSwitzerland(page);
        await page.keyboard.press('Enter');
        await expect(stage).toBeHidden();
        await setMapSeed(page, '424242');
        await page.getByRole('button', { name: /^Start game/ }).click();
        await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
        await expect(page.locator('.loading-screen')).toHaveCount(0);
        await page.evaluate(() => {
          const store = (window as unknown as GameWindow).legatum, s = store.getState();
          const v = structuredClone(s.views![s.seat]);
          v.economy.gold = 1_400;
          v.economy.gold_per_turn = { total: v.economy.gold_per_turn.total + 14, parts: [...v.economy.gold_per_turn.parts.filter(([label]) => label !== 'Switzerland: interest'), ['Switzerland: interest', 14]] };
          store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
        });
        await page.locator('.gold-stat').click();
        const tip = page.locator('.tip-bubble').filter({ hasText: 'Switzerland: interest' }).first();
        await expect(tip).toBeVisible();
        await expect(tip).not.toContainText(/treasury interest/i);
        const row = tip.locator('tr, .bd-row, li, div').filter({ hasText: /^Switzerland: interest/ }).first();
        await expect(row).toContainText('14');
        await page.waitForTimeout(450);
        if (shots) await page.screenshot({ path: join(shots, `swiss-gold-breakdown-${size.width}.png`) });
      });
    });
  }

  test('How to Play uses the same words', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^How to Play/ }).click();
    const guide = page.getByRole('dialog', { name: 'How to Play', exact: true });
    await expect(guide).toBeVisible();
    const chapters = guide.getByRole('navigation', { name: 'How to Play chapters' }).getByRole('button');
    for (const label of ['Cities & research', 'The peoples']) {
      await chapters.filter({ hasText: label }).click();
      await expect(guide).toContainText(SENTENCE);
      await expect(guide).not.toContainText(/up to 5 Gold interest|one per 100 Gold held|complete pair|max 5/);
    }
  });
});

test.describe('Mongols', () => {
  test('the Mongol faction sheet reflects the horse discount and no Medieval Siege restriction', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await page.getByRole('option', { name: 'Mongols' }).click();
    const sheet = stage.getByTestId('faction-sheet');
    await expect(sheet).not.toContainText('buy no Siege before the Medieval era');
    await expect(sheet).not.toContainText('capture a city with a Workshop');
    await expect(sheet).toContainText('Horse-mounted units cost 33% less Production and Gold.');
    await expect(sheet).toContainText('You never build or upgrade Walls');
    await expect(sheet.locator('.pc').first()).toContainText('109');
  });

  for (const size of DESKTOP_SIZES) {
    test(`Keshig forecast shows the charge card with the shot option and explains out-of-range targets at ${size.width}x${size.height}`, async ({ page }) => {
      test.setTimeout(120_000);
      const fx = keshigFixture();
      await page.setViewportSize(size);
      await openGame(page, coreFixture(fx.fixture), { turn: 60, names: ['Temujin', 'Pericles'], fonts: true });
      await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }), fx.keshig);
      const hoverOn = async (h: Hex, wanted: string) => {
        await page.evaluate((c) => { const w = window as unknown as GameWindow; w.legatumMap.camera.zoom = 1.0; w.legatum.getState().jumpTo(c); w.legatumMap.redraw(); }, fx.centre);
        const b = await page.locator('[data-game-map]').boundingBox();
        await expect.poll(() => page.evaluate((c) => {
          const m = (window as unknown as GameWindow).legatumMap;
          const r = document.querySelector('[data-game-map]')!.getBoundingClientRect();
          const q = m.toScreen(c);
          return Math.hypot(q.x - r.width / 2, q.y - r.height / 2) < 6;
        }, fx.centre), { timeout: 8000 }).toBe(true).catch(() => undefined);
        await expect.poll(async () => {
          const p = await page.evaluate((hex) => (window as unknown as GameWindow).legatumMap.toScreen(hex), h);
          await page.mouse.move(b!.x + p.x + 3, b!.y + p.y + 3);
          await page.mouse.move(b!.x + p.x, b!.y + p.y, { steps: 3 });
          return page.locator(wanted).isVisible();
        }, { intervals: [400, 800, 1000, 2000] }).toBe(true);
      };
      await hoverOn(fx.spearmanAt, '[data-testid="forecast-shot-alt"]');
      const card = page.locator('.forecast').filter({ has: page.getByTestId('forecast-shot-alt') });
      await expect(card.locator('.forecast-kind')).toContainText('Right-click');
      await expect(page.getByTestId('forecast-shot-alt')).toContainText('R, then click');
      await expect(card.locator('.forecast-sides')).toBeVisible();
      await expect(card.locator('.forecast-bd')).toContainText(`${MELEE_VS_MOUNTED_LABEL}`);
      const box = (await card.boundingBox())!;
      expect(box.y, 'inside the window, top').toBeGreaterThanOrEqual(0);
      expect(box.y + box.height, 'inside the window, bottom').toBeLessThanOrEqual(size.height + 0.5);
      expect(await card.evaluate((el) => el.scrollHeight - el.clientHeight), 'the card is not cut off').toBeLessThanOrEqual(1);
      await hoverOn(fx.archerAt, '[data-testid="forecast-shot-why"]');
      await expect(page.getByTestId('forecast-shot-why')).toContainText('No shot from here');
      await expect(page.getByTestId('forecast-shot-why')).toContainText('Right-click to charge it');
      await page.mouse.move(size.width - 2, size.height - 2);
      await expect(page.locator('.unit-panel').getByRole('button', { name: /Ranged Attack/ })).toBeVisible();
      await expect(page.locator('.unit-panel').getByRole('button', { name: /Move or attack/ })).toBeVisible();
    });
  }
});

test.describe('Sakoku', () => {
  async function shot(page: Page, size: { name: string }, name: string) {
    await page.mouse.move(5, 300);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await page.waitForTimeout(400);
    const dir = `test-results/sakoku/${size.name}/`;
    await mkdir(dir, { recursive: true });
    await page.screenshot({ path: `${dir}${name}.png`, animations: 'disabled' });
  }

  for (const size of DESKTOP_SIZES) {
    test.describe(`Sakoku at ${size.name}`, () => {
      test.use({ viewport: { width: size.width, height: size.height } });

      test('an empire with the legacy Sakoku rule closes the country, sees its count, and the row stays whole', async ({ page }) => {
        test.setTimeout(120_000);
        const state = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { view: s.views![s.seat], orders: s.orders[s.seat] }; });
        await openGame(page, sakokuCoreSave(), { turn: 60 });
        await revealSidebar(page, 'goal');
        const row = page.locator('[data-goal-action="Sakoku"]');
        await expect(row).toBeVisible();
        await expectRaceWhole(page);
        await expect(row.getByRole('button', { name: /^Close the country/ })).toBeVisible();
        await shot(page, size, '1-open');
        await row.getByRole('button', { name: /^Close the country/ }).click();
        const dialog = page.locator('dialog[data-goal-dialog="Sakoku"][open]');
        await expect(dialog).toBeVisible();
        const box = (await dialog.boundingBox())!;
        expect(box.y).toBeGreaterThanOrEqual(0);
        expect(box.y + box.height).toBeLessThanOrEqual(size.height + 1);
        await expect(dialog.getByRole('button', { name: 'Close the country' })).toBeInViewport();
        await expect(dialog.locator('[data-testid="sakoku-blocks"] tbody th')).toHaveText(['War', 'Alliances', 'Tech diffusion', 'Foreign units']);
        await shot(page, size, '2-confirm');
        await page.keyboard.press('Enter');
        await expect(dialog).toHaveCount(0);
        await expect(row).toContainText('Ordered');
        expect((await state()).orders).toEqual([{ type: 'Action', action: { action: 'Sakoku', close: true } }]);
        await shot(page, size, '3-ordered');
        await endPlanning(page);
        await expect(page.getByTestId('turn-number')).toHaveText('61');
        await openRivals(page);
        await expect(page.locator('[data-testid="closed-chip"][data-owner="0"]')).toHaveText('1/30');
        await expectRaceWhole(page);
        await page.evaluate(() => { const g = (window as unknown as GameWindow).legatum.getState(); g.select(null); });
        await shot(page, size, '4-closed');
        await page.getByRole('button', { name: 'Close Rivals table' }).click();
        await expect(row.getByRole('button', { name: /^Reopen the country/ })).toBeVisible();
      });

      test('a rival unit inside the closed empire does not break the held vow: the count and palisade', async ({ page }) => {
        test.setTimeout(120_000);
        await openGame(page, sakokuRivalCoreSave(true), { turn: 100 });
        await meetEveryone(page);
        await openRivals(page);
        await expect(page.locator('[data-testid="closed-chip"][data-owner="1"]')).toHaveText('holding');
        await expectRaceWhole(page);
        await page.evaluate(() => {
          const g = (window as unknown as GameWindow).legatum.getState(), v = g.views![g.seat];
          const inside = v.units.filter((u) => u.owner === v.me).sort((a, b) => b.pos.q - a.pos.q)[0];
          g.select(null);
          g.jumpTo(inside.pos);
        });
        await shot(page, size, '5-rival-unit-inside');
      });

      test('a rival sees a held vow: the chip says holding', async ({ page }) => {
        test.setTimeout(120_000);
        await openGame(page, sakokuRivalCoreSave(false), { turn: 100 });
        await meetEveryone(page);
        await openRivals(page);
        await expect(page.locator('[data-testid="closed-chip"][data-owner="1"]')).toHaveText('holding');
        await expectRaceWhole(page);
        await shot(page, size, '6-rival-holding');
      });
    });
  }
});
