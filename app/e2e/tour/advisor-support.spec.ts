// Supported defence in the advisor (ui/advisorTips.ts supportTip, defenderTip): the support tip at a city three enemy
// Spearmen can strike, with a Spearman beside it, from the AI's plan; and the second-defender tip when only the garrison holds.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { openGame } from '../autosave';
import { coreFixture } from '../../src/test/coreFixture';
import { citiesFixture } from '../../src/test/citiesFixture';
import { SIZES, selectThing, shot, type GameWindow } from './helpers';
import type { PlayerView, UnitView } from '../../src/types';
import { setMapSeed } from '../mapSeed';

const KNOWN = { enabled: true, seen: ['welcome', 'report', 'howToWin'], practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 } };

async function start(page: Page) {
  await page.addInitScript((k) => { if (!sessionStorage.getItem('seeded')) { localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(k)); sessionStorage.setItem('seeded', '1'); } }, KNOWN);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
  const stage = page.locator('dialog[data-testid="faction-stage"][open]');
  await stage.locator('[role=option][data-faction="Switzerland"]').click();
  await page.keyboard.press('Escape');
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** War with a rival whose Spearmen stand east of the capital; a Spearman garrison, and a supporter west of it unless `alone`. */
async function siege(page: Page, alone: boolean, rich = false) {
  return page.evaluate(([alone, rich]) => {
    const g = (window as unknown as GameWindow).legatum;
    const s = g.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    v.turn = 30;
    v.stockpiles = [];
    const city = v.cities.find((c) => c.owner === v.me)!;
    const rival = v.players.find((p) => p.id !== v.me && p.team !== v.team)!;
    v.diplomacy.relations = [{ ...v.diplomacy.relations[0], a: v.team, b: rival.team, state: 'War', declarers: [rival.team] }];
    const base = v.units.find((u) => u.owner === v.me && u.military) ?? v.units.find((u) => u.owner === v.me)!;
    v.units = v.units.filter((u) => u.owner !== v.me || !u.military);
    // Axial neighbours: E, NE, NW, W, SW, SE.
    const dirs = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]];
    const at = (d: number, k = 1) => ({ q: city.pos.q + dirs[d][0] * k, r: city.pos.r + dirs[d][1] * k });
    const unit = (id: number, owner: number, pos: { q: number; r: number }): UnitView => ({ ...base, id, owner, kind: 'Spearman', military: true, ranged: 0, range: 0, hp: 100, pos, goto: null, path: [], moves_left: 1, max_moves: 2, standing_order: null, needs_orders: false, occupation_lock: null, acted: false } as UnitView);
    v.units.push(unit(9001, v.me, city.pos));
    if (!alone) v.units.push(unit(9002, v.me, at(3)));
    const enemy = alone ? [at(0, 2), at(1, 2)] : [at(0), at(1), at(5)];
    enemy.forEach((p, i) => v.units.push(unit(9100 + i, rival.id, p)));
    // The AI answers a lone garrison with an Archer when it can; this staging is the melee case.
    if (alone) {
      city.detail = city.detail && { ...city.detail, options: city.detail.options.filter((o) => o.item.kind !== 'Unit' || o.item.unit !== 'Archer') };
    }
    // Enough Gold that the AI's plan buys the defender instead of building it.
    if (rich) {
      v.economy.gold = 600;
      city.detail = city.detail && { ...city.detail, options: city.detail.options.map((o) => (o.buy_cost != null ? { ...o, buy_block: undefined, buy_blocker: null } : o)) };
    }
    g.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    s.select(null);
    return { city: city.id, name: city.name };
  }, [alone, rich] as const);
}

/** His speech tail stays off This Turn, whose alert is about the same city. */
const expectTailClear = (page: Page) => expect.poll(() => page.evaluate(() => {
  const tail = document.querySelector('.advisor-tail path')?.getBoundingClientRect(), panel = document.querySelector('.turn-details')?.getBoundingClientRect();
  return !!tail?.width && !!panel?.width && tail.right > panel.left && tail.left < panel.right && tail.bottom > panel.top && tail.top < panel.bottom;
})).toBe(false);

const park = (page: Page, h: number) => page.mouse.move(5, h / 2);

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`advisor support ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('support a city three enemies can strike', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    const { city } = await siege(page, false);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="tip:support:${city}"]`);
    await expect(card).toBeVisible({ timeout: 20_000 });
    await park(page, size.height);
    await shot(page, size, '01-support-tip');
    await expectTailClear(page);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id: 9002 }));
    await expect(card).toContainText('Step 2 of 2');
    await park(page, size.height);
    await shot(page, size, '02-support-step-2');
    await expectTailClear(page);
    // Hovering the city with the Spearman selected: the tile card says what support does.
    const p = await page.evaluate((id) => { const g = window as unknown as GameWindow; const s = g.legatum.getState(); const c = s.views![s.seat].cities.find((x) => x.id === id)!; return g.legatumMap.toScreen(c.pos); }, city);
    await page.mouse.move(p.x, p.y);
    await expect(page.getByText(/^Support .*: your .* stays beside it/).first()).toBeVisible();
    await shot(page, size, '03-support-hover');
  });

  test('add a defender beside a city only its garrison holds', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    const { city } = await siege(page, true);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="tip:defender:${city}"]`);
    await expect(card).toBeVisible({ timeout: 20_000 });
    await park(page, size.height);
    await shot(page, size, '04-defender-tip');
    await expectTailClear(page);
  });

  test('buy a defender for a city only its garrison holds', async ({ page }) => {
    test.setTimeout(120_000);
    await start(page);
    // The view's treasury is staged, the engine's is not: let the engine's check pass so the ringed Buy button is live.
    await page.evaluate(() => { const c = ((window as unknown as GameWindow).legatum.getState() as unknown as { client: { validate(...a: unknown[]): unknown[] } }).client; c.validate = () => []; });
    const { city } = await siege(page, true, true);
    const card = page.locator(`[data-testid="advisor"][data-advisor-id="tip:defender:${city}"]`);
    await expect(card).toBeVisible({ timeout: 20_000 });
    await park(page, size.height);
    await shot(page, size, '05-buy-defender-tip');
    await expectTailClear(page);
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }), city);
    await expect(card).toContainText('Step 2 of 2');
    await park(page, size.height);
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await shot(page, size, '06-buy-defender-step-2');
    await expectTailClear(page);
  });

  test('established city automation is explained and its real toggle is highlighted', async ({ page }) => {
    test.setTimeout(90_000);
    const state = citiesFixture();
    state.turn = 80;
    const city = state.cities.find((c) => c.owner === 0 && c.population >= 4)!;
    await openGame(page, coreFixture(state), {
      turn: 80, timeout: 60_000, waitLoaded: false,
      hints: { enabled: true, seen: ['welcome', 'report', 'howToWin'], practice: {}, tips: {} },
    });
    await selectThing(page, 'city', city.id);
    const card = page.locator('[data-testid="advisor"][data-advisor-id="cityAutomation"]');
    const toggle = page.getByRole('button', { name: `Automate ${city.name}`, exact: true });
    await expect(card).toBeVisible();
    await expect(card).toContainText('tile improvements');
    await expect(card).toContainText('Click Automate');
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    await shot(page, size, '01-automate-lesson');
    const cardBox = await card.boundingBox(), buttonBox = await toggle.boundingBox();
    expect(cardBox).toBeTruthy(); expect(buttonBox).toBeTruthy();
    if (cardBox && buttonBox) expect(cardBox.x < buttonBox.x + buttonBox.width && cardBox.x + cardBox.width > buttonBox.x
      && cardBox.y < buttonBox.y + buttonBox.height && cardBox.y + cardBox.height > buttonBox.y, 'advisor does not cover Automate').toBe(false);
    await toggle.click();
    await expect(toggle).toHaveAttribute('aria-pressed', 'true');
    await expect(card).toHaveCount(0);
    await toggle.click();
    await expect(toggle).toHaveAttribute('aria-pressed', 'false');
    await expect(card).toHaveCount(0);
    await shot(page, size, '02-learned-once');
  });
});
