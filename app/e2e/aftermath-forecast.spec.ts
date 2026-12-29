// The attack forecast covers the aftermath (p881 horseman, 2026-10-11), in the real app on the
// WASM core, built from the user's own turn-29 situation: the Horseman's charge on the fortified
// Archer shows what waits on the Archer's tile, says it assumes fortification, and fits at the
// user's laptop size (1000x600) and at 1440x900.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { classBonusStrength } from '../src/combat';
import { unitStatsFor } from '../src/data';
import { assaultFixture } from '../src/test/assaultFixture';
import { refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { laterAttackFixture } from '../src/test/laterAttackFixture';
import { p881Scene, type P881Variant } from '../src/test/p881Scene';
import { siegeFixture } from '../src/test/siegeFixture';
import { aim, hexPoint as tourHexPoint, loadFixture } from './tour/helpers';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const shots = path.resolve('../.progress/art/aftermath');

async function open(page: Page, variant: P881Variant) {
  const scene = p881Scene(variant);
  await openGame(page, coreFixture(scene.fixture), { turn: 29, names: ['Sam'], waitTurn: /\d+/ });
  await mkdir(shots, { recursive: true });
  return scene;
}

async function selectUnit(page: Page, id: number) {
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), id);
}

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

/** Hover the tile until the forecast card shows (a hover can land while the camera still glides). */
async function hoverForecast(page: Page, hex: Hex) {
  const card = page.locator('.forecast');
  await expect.poll(async () => {
    const at = await hexPoint(page, hex);
    await page.mouse.move(at.x + 3, at.y + 3);
    await page.mouse.move(at.x, at.y, { steps: 3 });
    return card.isVisible();
  }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
  await page.waitForTimeout(250);
  return card;
}

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`turn 29: the card names the walls, says it assumes fortification, and fits at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    const scene = await open(page, 'fog');
    await selectUnit(page, scene.horseman);
    const card = await hoverForecast(page, scene.archerTile);
    const after = page.getByTestId('forecast-aftermath');
    await expect(after).toContainText("If it destroys the Archer");
    await expect(after).toContainText("Nara's walls (−");
    await expect(after).toContainText('Units you cannot see in Nara are not counted.');
    await expect(after).toHaveAttribute('data-risk', 'Exposed');
    await expect(page.getByTestId('forecast-fortify')).toContainText('This assumes the Archer stays fortified (+6 strength). If it fires first, it loses that bonus, and then you destroy it.');
    // The forecast still says 0% to kill, as the user saw, and now says why and what changes.
    await expect(card).toContainText('0%');
    const box = (await card.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    expect(await card.evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
    // The aftermath and the assumption are not the quiet notes that short windows hide.
    await expect(after).toBeVisible();
    await expect(page.getByTestId('forecast-fortify')).toBeVisible();
    await page.mouse.move(2, height - 2);
    await hoverForecast(page, scene.archerTile);
    await page.screenshot({ path: path.join(shots, `turn29-${width}.png`) });
  });

  test(`with the garrison in sight the severe aftermath leads the card at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    const scene = await open(page, 'seen');
    await selectUnit(page, scene.horseman);
    const card = await hoverForecast(page, scene.archerTile);
    const after = page.getByTestId('forecast-aftermath');
    // Severe: two Spearmen can reach the tile (Likely lost on exact combat, rules 103).
    await expect(after).toHaveAttribute('data-risk', 'Likely lost');
    await expect(after).toContainText('2 Spearmen');
    await expect(after).toContainText(`+${classBonusStrength(unitStatsFor('India', 'Spearman').strength)} vs mounted`);
    // Directly under the header, above the two sides.
    const head = (await card.locator('.forecast-head').boundingBox())!, line = (await after.boundingBox())!, sides = (await card.locator('.forecast-sides').boundingBox())!;
    expect(line.y).toBeGreaterThanOrEqual(head.y + head.height - 1);
    expect(line.y + line.height).toBeLessThanOrEqual(sides.y + 1);
    const box = (await card.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    expect(await card.evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
    await page.screenshot({ path: path.join(shots, `seen-${width}.png`) });
  });
}

// The turn-30 retreat: the user's first step went sideways along the enemy screen and a Spearman
// caught the unit leaving. A move ordered now takes a first step known enemies cannot strike.
for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`turn 30: ordering the retreat takes a safe first step at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    const scene = await open(page, 'retreat');
    await selectUnit(page, scene.horseman);
    // Beside the user's own target (17,11), which the unit panel covers at 1000x600; the plain route starts the same way.
    const target = { q: 18, r: 10 };
    const at = await hexPoint(page, target);
    await page.mouse.move(at.x + 2, at.y + 2);
    await page.mouse.move(at.x, at.y, { steps: 3 });
    // A safe route exists with the same turns, so there is nothing to warn about.
    await expect(page.getByTestId('route-warning')).toHaveCount(0);
    await page.waitForTimeout(250);
    await page.screenshot({ path: path.join(shots, `retreat-preview-${width}.png`) });
    // The selection camera can finish gliding while the screenshot is captured.
    const clickAt = await hexPoint(page, target);
    await page.mouse.click(clickAt.x, clickAt.y, { button: 'right' });
    const order = await page.evaluate((unit) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].find((o) => 'unit' in o && o.unit === unit) ?? null;
    }, scene.horseman);
    expect(order).toMatchObject({ type: 'MoveUnitPath', to: target });
    const route = (order as unknown as { path: Hex[] }).path;
    // The user's route began (18,13): a Spearman at Nara reaches it in one step. The safe one does not.
    expect(route[0]).not.toEqual({ q: 18, r: 13 });
    expect(route.at(-1)).toEqual(target);
    expect(route.length).toBeLessThanOrEqual(4);
  });
}

// The attack forecast claims no fight for a melee attack that lands only on a later turn (#1551).
test.describe('later-turn attack forecast', () => {
  const setup = laterAttackFixture();
  const laterShots = process.env.LEGATUM_SHOTS ?? path.resolve('test-results/later-attack-forecast');

  for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
    test(`a far attacker's card says no attack this turn; an adjacent one keeps the fight (${size.width})`, async ({ page }) => {
      await page.setViewportSize(size);
      await openGame(page, coreFixture(setup.fixture), { turn: 18, names: ['Player 1'] });
      const hoverTarget = async (unit: number) => {
        await selectUnit(page, unit);
        await hoverForecast(page, setup.target);
      };
      await hoverTarget(setup.far);
      await expect(page.getByTestId('forecast-headline')).toHaveText('No attack this turn');
      await expect(page.getByTestId('forecast-outcome')).toHaveText('Your Spearman reaches the enemy Spearman next turn and attacks then. This turn it only moves.');
      await expect(page.locator('.forecast-sides')).toHaveCount(0);
      await page.screenshot({ path: path.join(laterShots, `far-${size.width}.png`) });
      await page.mouse.move(5, 5);
      await hoverTarget(setup.near);
      await expect(page.getByTestId('forecast-headline')).not.toHaveText('No attack this turn');
      await expect(page.locator('.forecast-sides')).toHaveCount(1);
      await page.screenshot({ path: path.join(laterShots, `near-${size.width}.png`) });
    });
  }
});

// A forecast aimed where its usual width can't clear the selected unit's card (#2539).
test.describe('forecast clears unit card', () => {
  test.use({ viewport: { width: 1000, height: 600 } });
  const clearShots = process.env.LEGATUM_SHOTS ?? path.resolve('test-results/forecast-clears-card');

  async function openNoFilm(page: Page, game: string) {
    await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
    await openGame(page, game, { turn: 18, waitTurn: false });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
  }

  async function sweep(page: Page, unit: number, target: Hex, name: string) {
    await selectUnit(page, unit);
    await page.waitForTimeout(900);
    const seen: { x: number; width: number; share: number; cut: boolean; spill: string[]; text: string }[] = [];
    for (let dr = -1; dr <= 0; dr++) for (let dq = -4; dq <= 1; dq++) {
      await page.mouse.move(5, 5);
      await page.evaluate((h) => (window as unknown as GameWindow).legatum.getState().jumpTo(h), { q: target.q + dq, r: target.r + dr });
      await page.waitForTimeout(450);
      const at = await page.evaluate((h) => {
        const p = (window as unknown as GameWindow).legatumMap.toScreen(h), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: p.x + b.left, y: p.y + b.top };
      }, target);
      if (at.x < 540 || at.x > 740 || at.y < 150 || at.y > 430) continue;
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y);
      await expect(page.locator('.forecast')).toBeVisible();
      await page.waitForTimeout(200);
      const got = await page.evaluate(() => {
        const el = document.querySelector<HTMLElement>('.forecast')!, f = el.getBoundingClientRect(), c = document.querySelector('.unit-panel')!.getBoundingClientRect();
        const w = Math.max(0, Math.min(f.right, c.right) - Math.max(f.left, c.left)), h = Math.max(0, Math.min(f.bottom, c.bottom) - Math.max(f.top, c.top));
        const spill = [...el.querySelectorAll<HTMLElement>('*')].filter((n) => { const b = n.getBoundingClientRect(); return b.width > 0 && (b.right > f.right - 1 || b.left < f.left + 1) && !n.children.length && !!n.textContent?.trim(); }).map((n) => n.textContent!.trim());
        return { width: Math.round(f.width), share: w * h / (c.width * c.height), cut: el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1, spill, text: el.innerText };
      });
      seen.push({ x: Math.round(at.x), ...got });
      await page.screenshot({ path: path.join(clearShots, `${name}-${Math.round(at.x)}.png`) });
    }
    expect(seen.length).toBeGreaterThan(2);
    return seen;
  }

  test('a Spearman aimed at a Spearman: the forecast leaves most of the unit card in view', async ({ page }) => {
    const setup = laterAttackFixture();
    await openNoFilm(page, coreFixture(setup.fixture));
    const seen = await sweep(page, setup.near, setup.target, 'field');
    for (const s of seen) {
      expect(s.share, `target at x ${s.x}`).toBeLessThan(0.25);
      expect(s.cut).toBe(false);
      expect(s.spill).toEqual([]);
    }
    expect(seen.some((s) => s.width === 300)).toBe(true);
  });

  for (const [kind, faction] of [['Spearman', undefined], ['Spearman', 'Switzerland'], ['Archer', 'Switzerland']] as const) test(`${kind} aimed at a walled, garrisoned city${faction ? ' of the Swiss' : ''}: the forecast is narrow and whole`, async ({ page }) => {
    const setup = siegeFixture({ approach: true });
    const f = setup.fixture;
    const foe = f.cities.find((c) => c.id === setup.walled)!;
    foe.name = 'Thessalonica';
    spawnUnit(f, foe.owner, 'Spearman', foe.pos, false);
    const own = spawnUnit(f, 0, kind, { q: foe.pos.q - 1, r: foe.pos.r }, false);
    refreshVision(f);
    await openNoFilm(page, coreFixture(f));
    if (faction) await page.evaluate(([owner, faction]) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.set({ views: s.views!.map((v, i) => i !== s.seat ? v : { ...v, players: v.players.map((p) => p.id === owner ? { ...p, faction } : p) }) });
    }, [foe.owner, faction] as const);
    const seen = await sweep(page, own.id, foe.pos, `${faction ? 'swiss' : 'walls'}-${kind}`);
    for (const s of seen) {
      if (faction) expect(s.text).toMatch(/Alpine Redoubt/i);
      expect(s.share, `target at x ${s.x}`).toBeLessThan(0.25);
      expect(s.cut, `target at x ${s.x}, ${s.width} px wide`).toBe(false);
      expect(s.spill).toEqual([]);
    }
    expect(seen.some((s) => s.width === 300)).toBe(true);
  });
});

// Tallest strike and countdown forecasts fit inside 1000x600 and tablet touch cards (#2539, #2696).
test.describe('strike card height', () => {
  for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
    test(`a Jet Bomber's forecast on a walled, garrisoned city fits at ${size.width}x${size.height}`, async ({ page }) => {
      await page.setViewportSize(size);
      const setup = siegeFixture({ approach: true });
      const f = setup.fixture;
      f.players[0].techs.push('Flight', 'AirPower', 'JetEngines');
      const foe = f.cities.find((c) => c.id === setup.walled)!;
      foe.name = 'Thessalonica';
      foe.hp = 150;
      spawnUnit(f, foe.owner, 'Spearman', foe.pos, false);
      refreshVision(f);
      const aircraft = JSON.stringify([{ id: 900, kind: 'JetBomber', city: setup.own, hp: 60 }]);
      const game = coreFixture(f).replace(/"next_unit_id":\d+/, '"next_unit_id":910').replace(/^\{/, `{"aircraft":${aircraft},`);
      await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
      await openGame(page, game, { turn: 2 });

      await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ techOpen: false }); s.select({ kind: 'air', id: 900 }, true); });
      await page.getByTestId('air-wing').getByRole('button', { name: /^Strike/ }).click();
      const card = page.locator('.forecast');
      await expect.poll(async () => {
        const at = await page.evaluate((id) => {
          const w = window as unknown as GameWindow;
          const s = w.legatum.getState();
          const p = w.legatumMap.toScreen(s.views![s.seat].cities.find((c) => c.id === id)!.pos);
          const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
          return { x: p.x + b.left, y: p.y + b.top };
        }, foe.id);
        await page.mouse.move(at.x + 3, at.y + 3);
        await page.mouse.move(at.x, at.y, { steps: 3 });
        return card.isVisible();
      }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);

      await expect(card).toContainText('Spearman garrison');
      await expect(card).toContainText("Thessalonica's Walls lose");
      await page.waitForTimeout(200);
      const out = 'test-results/strike-card-height';
      await mkdir(out, { recursive: true });
      await page.screenshot({ path: `${out}/${size.width}.png` });
      const fit = await card.evaluate((el) => ({ content: el.scrollHeight, room: el.clientHeight }));
      expect(fit.content).toBeLessThanOrEqual(fit.room + 1);
    });
  }

  async function holdCountdown(page: Page, id: number) {
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      const views = structuredClone(s.views!), view = views[s.seat]!;
      const city = view.cities.find((c) => c.id === id)!;
      const rival = view.players.find((p) => p.id === city.owner)!;
      const standing = view.standings.find((x) => x.members.includes(rival.id))!;
      rival.faction = 'Switzerland';
      view.players.find((p) => p.id === view.me)!.faction = 'Switzerland';
      Object.assign(city, { original_capital: true, original_capital_of: view.players.find((p) => p.id !== rival.id && p.id !== view.me)?.id ?? rival.id });
      rival.vp_sources = [[{ kind: 'CapitalTaken', capital: city.id }, 1], [{ kind: 'Mission', chapter: 1, route: 1 }, standing.target - 1]];
      Object.assign(standing, { vp: standing.target, victory_hold: { turns_held: 5, turns_needed: 10 } });
      store.setState({ views });
    }, id);
  }

  for (const [label, key, attacks] of [['two attacks on an open capital', 'open', 2], ['four attacks on a walled capital', 'walled', 4]] as const) {
    test(`the forecast on a capital that holds a rival’s countdown fits at 1000x600, ${label}`, async ({ page }) => {
      await page.setViewportSize({ width: 1000, height: 600 });
      const setup = assaultFixture(true), f = setup.fixture, target = setup[key];
      f.cities.find((c) => c.id === target.city)!.name = 'Thessalonica';
      await loadFixture(page, coreFixture(f), 2);
      await holdCountdown(page, target.city);
      const others = key === 'walled' ? [setup.walled.second, ...setup.walled.more] : [target.second];
      await page.evaluate(({ others, first, to }) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.editOrders((o) => [...o, ...others.map((unit) => ({ type: 'MoveUnit' as const, unit, to }))]);
        s.select({ kind: 'unit', id: first }, true);
      }, { others, first: target.first, to: target.pos });
      const card = page.locator('.forecast');
      await aim(page, target.pos, card);
      await expect(card.getByTestId('forecast-hold')).toContainText('Their countdown resets');
      await expect(card.getByTestId('forecast-capital-vp')).toBeVisible();
      await expect(card.getByTestId('forecast-assault')).toContainText(`${attacks} attacks this turn`);
      await page.waitForTimeout(200);
      await mkdir('test-results/strike-card-height', { recursive: true });
      await page.screenshot({ path: `test-results/strike-card-height/countdown-${key}-1000.png` });
      const fit = await card.evaluate((el) => ({ content: el.scrollHeight, room: el.clientHeight }));
      expect(fit.content).toBeLessThanOrEqual(fit.room + 1);
    });
  }

  test.describe('touch', () => {
    test.use({ hasTouch: true });
    test("the countdown line fits the tablet's card at 1024x768", async ({ page }) => {
      await page.setViewportSize({ width: 1024, height: 768 });
      const { fixture: f, walled } = assaultFixture(true);
      f.cities.find((c) => c.id === walled.city)!.name = 'Thessalonica';
      await loadFixture(page, coreFixture(f), 2);
      await holdCountdown(page, walled.city);
      await selectUnit(page, walled.first);
      const card = page.locator('.map-touch-card'), hold = card.getByTestId('forecast-summary').getByTestId('forecast-hold');
      const at = await tourHexPoint(page, walled.pos);
      await page.touchscreen.tap(at.x, at.y);
      await expect(hold).toContainText('Their countdown resets');
      await mkdir('test-results/strike-card-height', { recursive: true });
      await page.screenshot({ path: 'test-results/strike-card-height/countdown-touch-1024x768.png' });
      expect(await card.evaluate((el) => el.scrollWidth - el.clientWidth), 'px past the right edge').toBeLessThanOrEqual(0);
      const [line, foot] = [(await hold.boundingBox())!, (await card.locator('.touch-card-foot').boundingBox())!];
      expect(line.y + line.height, 'bottom of the countdown line, above Confirm').toBeLessThanOrEqual(foot.y);
    });
  });
});
