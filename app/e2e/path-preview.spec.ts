import { revealSidebar } from './sidebarAssertions';
import { newestAutosave, newestGameState, openGame, seedGame } from './autosave';
import { endPlanning } from './turnActions';
// Playtest-6.2 "The Last Bridge" plus related pathing, auto-explore, found-city, and capture order cleanup.
import type { Page } from '@playwright/test';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex, Order } from '../src/types';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { CAPTURE_AT, captureOrdersFixture } from '../src/test/captureOrdersFixture';
import { explorationCoreSave, explorationFixture } from '../src/test/explorationFixture';
import { lastBridgeFixture } from '../src/test/lastBridgeFixture';
import { pathDetourFixture } from '../src/test/pathDetourFixture';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const setup = lastBridgeFixture();
const shots = process.env.LEGATUM_SHOTS ?? path.resolve('../.progress/art/pathfinding');
const label = process.env.LEGATUM_SHOT_LABEL ?? 'after';

async function selectUnit(page: Page, id: number) {
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), id);
}

/** Screen point of a hex once the camera has finished gliding to the selection. */
async function hexPoint(page: Page, hex: Hex) {
  const at = () => page.evaluate((hex) => {
    const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
  }, hex);
  let last = await at();
  await expect.poll(async () => { const now = await at(); const still = now.x === last.x && now.y === last.y; last = now; return still; }).toBe(true);
  return last;
}

async function hoverUntil(page: Page, hex: Hex, shown: ReturnType<Page['locator']>) {
  await expect.poll(async () => {
    const at = await hexPoint(page, hex);
    await page.mouse.move(at.x + 3, at.y + 3);
    await page.mouse.move(at.x, at.y, { steps: 3 });
    return shown.isVisible();
  }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
}

const orders = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState();
  return s.orders[s.seat] as Order[];
});

test.describe('Last Bridge path preview', () => {
test.beforeEach(async ({ page }) => {
  await openGame(page, coreFixture(setup.fixture), { turn: 2, names: ['Explorer'] });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`the rightmost Spearman attacks Last Bridge from the free tile at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    // The two Spearmen beside the city attack it from where they stand.
    await page.evaluate(({ ids, to }) => (window as unknown as GameWindow).legatum.getState().editOrders(
      (o) => [...o, ...ids.map((unit) => ({ type: 'MoveUnit' as const, unit, to }))]), { ids: setup.attackers, to: setup.cityPos });
    await selectUnit(page, setup.rightmost);
    await hoverUntil(page, setup.cityPos, page.locator('.forecast'));
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(shots, `last-bridge-${label}-${size.width}.png`) });
    await expect(page.getByTestId('route-warning')).toHaveCount(0);
    const at = await hexPoint(page, setup.cityPos);
    await page.mouse.click(at.x, at.y, { button: 'right' });
    // The confirmed route, with the card out of the way: reselect it, pointer on the top bar.
    await page.mouse.move(size.width / 2, 20);
    await selectUnit(page, setup.rightmost);
    await hexPoint(page, setup.cityPos);
    await page.waitForTimeout(600);
    await page.screenshot({ path: path.join(shots, `last-bridge-${label}-confirmed-${size.width}.png`) });
    await expect.poll(async () => (await orders(page)).find((o) => 'unit' in o && o.unit === setup.rightmost)).toEqual(
      { type: 'MoveUnitPath', unit: setup.rightmost, to: setup.cityPos, path: [setup.free, setup.cityPos] });
    await revealSidebar(page, 'turn-more');
    await expect(page.getByRole('button', { name: /^Pending orders/ })).not.toContainText('issue');
  });
}

test('a route through a parked friend is clear, and one through a friend that must move out warns', async ({ page }) => {
  await page.setViewportSize({ width: 1000, height: 600 });
  await selectUnit(page, setup.behind);
  const warning = page.getByTestId('route-warning');
  // Civ 6: a unit walks through its own stationary friend and lands beyond it, so no warning.
  await hoverUntil(page, setup.passGoal, page.locator('.tilecard'));
  await expect(warning).toHaveCount(0);
  await page.waitForTimeout(400);
  await page.screenshot({ path: path.join(shots, `pass-through-${label}-1000.png`) });
  // Ordering the friend on down the pass turns it into a "may be blocked" warning.
  await page.evaluate(({ unit, to }) => (window as unknown as GameWindow).legatum.getState().editOrders(
    (o) => [...o, { type: 'MoveUnit' as const, unit, to }]), { unit: setup.parked, to: { q: setup.passGoal.q + 4, r: setup.passGoal.r } });
  await selectUnit(page, setup.behind);
  await hoverUntil(page, setup.passGoal, warning);
  await expect(warning).toHaveText('Your Spearman is in the way. This unit gets through only if it moves away first.');
});
});

test.describe('path detour, auto-explore, and unit order cleanup', () => {
  test('Tessitura attack previews and confirms the direct shared hex', async ({ page }) => {
    const detour = pathDetourFixture();
    const detourShots = process.env.LEGATUM_SHOTS ?? path.resolve('test-results/path-detour');
    await page.setViewportSize({ width: 1000, height: 600 });
    await openGame(page, coreFixture(detour.fixture), { turn: 38, names: ['Player 1'] });
    const pending: Order[] = [
      { type: 'MoveUnitPath', unit: detour.upper, to: { q: 22, r: 13 }, path: [detour.gap, { q: 22, r: 13 }] },
      { type: 'MoveUnitPath', unit: detour.left, to: { q: 22, r: 12 }, path: [{ q: 20, r: 12 }, { q: 21, r: 12 }, { q: 22, r: 12 }] },
    ];
    await page.evaluate((list) => { (window as unknown as GameWindow).legatum.getState().editOrders(() => list); }, pending);
    await selectUnit(page, detour.attacker);
    await hoverUntil(page, detour.target, page.locator('.forecast'));
    await expect(page.getByTestId('route-warning')).toHaveCount(0);
    await page.screenshot({ path: path.join(detourShots, 'tessitura-direct-1000.png') });
    const at = await hexPoint(page, detour.target);
    await page.mouse.click(at.x, at.y, { button: 'right' });
    await expect.poll(async () => (await orders(page)).find((o) => 'unit' in o && o.unit === detour.attacker))
      .toEqual({ type: 'MoveUnitPath', unit: detour.attacker, to: detour.target, path: [detour.gap, detour.target] });
    await page.evaluate(({ id, to }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((list) => list.map((o) => 'unit' in o && o.unit === id
        ? { type: 'MoveUnitPath' as const, unit: id, to, path: [{ q: 20, r: 13 }, { q: 21, r: 12 }, { q: 22, r: 12 }, { q: 22, r: 13 }, to] }
        : o));
      s.select({ kind: 'unit', id }, true);
    }, { id: detour.attacker, to: detour.target });
    await page.mouse.click(at.x, at.y, { button: 'right' });
    await expect.poll(async () => (await orders(page)).find((o) => 'unit' in o && o.unit === detour.attacker))
      .toEqual({ type: 'MoveUnitPath', unit: detour.attacker, to: detour.target, path: [detour.gap, detour.target] });
  });

  for (const viewport of [{ name: 'desktop', width: 1440, height: 1100 }]) {
    test(`Auto-explore (${viewport.name}): explores, finds a ruin, stops, and asks for orders`, async ({ browser, baseURL, watchErrors }) => {
      const context = await browser.newContext({ baseURL, viewport });
      watchErrors(context);
      await seedGame(context, explorationCoreSave(), { turn: 1, names: ['Explorer'] });
      const page = await context.newPage();
      try {
        await page.goto('/?client=wasm');
        await page.getByRole('button', { name: /^Continue/ }).click();
        const auto = page.getByRole('button', { name: /^Auto-explore/ });
        await expect(auto).toBeVisible();
        await auto.click();
        await expect(page.getByRole('button', { name: /^Stop auto-explore/ })).toHaveAttribute('aria-pressed', 'true');
        await revealSidebar(page, 'turn-more');
        await page.getByRole('button', { name: /^Pending orders/ }).click();
        await expect(page.locator('#pending-orders')).toContainText('exploring by itself');
        await revealSidebar(page, 'turn-more');
        await page.getByRole('button', { name: /^Pending orders/ }).click();
        const positions = new Set<string>(); const explored: number[] = [];
        let stopped = false, ruin = false;
        for (let turn = 2; turn <= 12; turn++) {
          const close = page.getByRole('button', { name: 'Close report', exact: true });
          if (await close.isVisible()) await close.click();
          await endPlanning(page);
          await expect(page.getByTestId('turn-number')).toHaveText(String(turn));
          if (await page.locator('.moment-card, [data-celebrate-delta]').count()) await page.keyboard.press('Escape');
          // The save is written in the task after the new turn is drawn: wait for this turn's.
          await expect.poll(async () => (await newestAutosave(page))?.turn).toBe(turn);
          const state = await newestGameState<any>(page);
          positions.add(JSON.stringify(state.units['0'].pos));
          explored.push(state.players[0].tile_memory.filter(Boolean).length);
          ruin ||= state.players[0].ruins_explored > 0;
          if (!state.units['0'].automation) {
            stopped = true;
            // This Turn names it, and a click opens the report at the reason (#4132).
            await page.getByTestId('urgent-news').getByRole('button', { name: /stopped exploring/ }).click();
            await expect(page.getByRole('complementary', { name: 'Turn report' })).toContainText('stopped auto-explore: nothing reachable left to explore. Needs orders.');
            await page.getByRole('button', { name: 'Close report', exact: true }).click();
            await expect(page.getByRole('button', { name: /^1 unit needs orders/ })).toBeVisible();
            await expect(page.getByRole('button', { name: /^Auto-explore/ })).toBeVisible();
            break;
          }
        }
        expect(stopped).toBe(true); expect(ruin).toBe(true);
        expect(positions.size).toBeGreaterThanOrEqual(3);
        expect(explored.at(-1)!).toBeGreaterThan(explored[0]);
        expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
        await page.screenshot({ path: `test-results/auto-explore-${viewport.name}.png` });
      } finally { await context.close(); }
    });
  }

  test('E toggles auto-explore on a military unit, and it moves on the next turn', async ({ browser, baseURL, watchErrors }) => {
    const context = await browser.newContext({ baseURL, viewport: { width: 1440, height: 900 } });
    watchErrors(context);
    const fixture = explorationFixture();
    fixture.units[0].kind = 'Spearman';
    await seedGame(context, explorationCoreSave(fixture), { turn: 1, names: ['Explorer'] });
    const page = await context.newPage();
    try {
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: /^Continue/ }).click();
      const auto = page.getByRole('button', { name: /^Auto-explore/ });
      await expect(auto).toBeVisible();
      await expect(page.getByRole('button', { name: /^Fortify/ })).toBeVisible();
      await expect(page.locator('.actions .act-wrap.primary')).not.toContainText('Auto-explore');
      await page.keyboard.press('e');
      await expect(page.getByRole('button', { name: /^Stop auto-explore/ })).toHaveAttribute('aria-pressed', 'true');
      await page.keyboard.press('e');
      await expect(page.getByRole('button', { name: /^Auto-explore/ })).toBeVisible();
      await page.keyboard.press('e');
      await expect(page.getByRole('button', { name: /^Stop auto-explore/ })).toBeVisible();
      const start = JSON.stringify((await newestGameState<any>(page)).units['0'].pos);
      await endPlanning(page);
      await expect(page.getByTestId('turn-number')).toHaveText('2');
      await expect.poll(async () => JSON.stringify((await newestGameState<any>(page)).units['0'].pos)).not.toBe(start);
      const after = (await newestGameState<any>(page)).units['0'];
      expect(after.kind).toBe('Spearman');
      expect(after.automation).toBe('Explore');
    } finally { await context.close(); }
  });

  test('units outside a just-captured city are ready for orders, without stale move arrows', async ({ page }) => {
    const { state, attackers } = captureOrdersFixture();
    await page.setViewportSize({ width: 1000, height: 600 });
    await openGame(page, coreFixture(state), { turn: 1, names: ['Player 1'] });
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('2');
    const mine = await page.evaluate((ids) => {
      const g = (window as unknown as GameWindow).legatum.getState();
      const view = g.views![g.seat];
      return view.units.filter((u) => ids.includes(u.id)).map((u) => ({ id: u.id, pos: u.pos, goto: u.goto, needs: u.needs_orders, lock: u.occupation_lock }));
    }, attackers);
    const inside = mine.filter((u) => u.pos.q === CAPTURE_AT.q && u.pos.r === CAPTURE_AT.r);
    expect(inside).toHaveLength(1);
    for (const u of mine) expect(u.goto, `unit ${u.id} still has an order`).toBeNull();
    expect(inside[0].lock, 'the captor is locked in the city').not.toBeNull();
    await page.locator('.seatbar').getByRole('button', { name: /^(Ready anyway|End turn|Ready\b)/ }).click();
    const dialog = page.getByRole('dialog', { name: 'End turn with decisions pending?' });
    await expect(dialog).toBeVisible();
    await expect(dialog.locator('li', { hasText: 'needs orders' })).toHaveCount(attackers.length - inside.length);
    await page.keyboard.press('Escape');
    const outside = mine.find((u) => !inside.includes(u))!;
    await selectUnit(page, outside.id);
    await expect(page.locator('.unit-panel')).toContainText('Needs orders');
    await expect(page.locator('.unit-panel')).not.toContainText('Moving to');
  });

  test.describe('found city selection', () => {
    test.use({ viewport: { width: 1000, height: 600 } });

    test('Found City clears selection before the next click on a tile shared with an escort', async ({ page }) => {
      const fixture = explorationFixture({ keepAlive: false });
      const settler = fixture.units.find((unit) => unit.owner === 0 && unit.kind === 'Settler')!;
      const escort = fixture.units.find((unit) => unit.owner === 0 && unit.kind === 'Scout')!;
      escort.pos = { ...settler.pos };
      await openGame(page, coreFixture(fixture), { turn: 1, waitTurn: false });
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).not.toBeNull();
      await selectUnit(page, settler.id);
      await page.getByRole('button', { name: /^Found City/ }).click();

      const before = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders[0]);
      expect(before).toContainEqual({ type: 'FoundCity', unit: settler.id });
      expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).toBeNull();

      const point = await page.evaluate((pos) => {
        const win = window as unknown as GameWindow & { legatumMap: { redraw(): void } };
        win.legatum.getState().jumpTo(pos);
        win.legatumMap.redraw();
        return win.legatumMap.toScreen(pos);
      }, settler.pos);
      await page.mouse.click(point.x, point.y);
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().orders[0])).toEqual(before);
    });
  });
});
