// Walls-only city strike, in the real app on the WASM core: walls drawn on the map, the city
// panel says whether a city can fire, and attack forecasts show city fire only for walled cities.
import type { Page } from '@playwright/test';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame, openSaveFile, seedGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { spawnUnit } from '../src/test/fixtureEngine';
import { distance, fromOffset, hexEq, neighbors, toOffset } from '../src/hex';

type GameWindow = Window & { legatum: typeof useGame; legatumMap: { toScreen(hex: Hex): { x: number; y: number } } };
const setup = wallsFixture();
// One human seat: a save with more than one opens hosting on Continue, not the game.
for (const player of setup.fixture.players.slice(1)) { player.isHuman = false; setup.fixture.setup.players[player.id].is_human = false; }
const shots = path.resolve('../.progress/art/walls');
// An unescorted Byzantine Settler beside your Spearman near Berea: capturing it has no attack card,
// so the move preview must still name Berea's shot.
const spear = setup.fixture.units.find((u) => u.id === setup.nearWalled)!;
const berea = setup.fixture.cities.find((c) => c.id === setup.walled)!;
const prey = neighbors(spear.pos).find((h) => !hexEq(h, berea.pos) && distance(h, berea.pos) === 2
  && setup.fixture.terrain[toOffset(h)[1] * setup.fixture.width + toOffset(h)[0]] === 'Plains'
  && !setup.fixture.units.some((u) => hexEq(u.pos, h)) && !setup.fixture.cities.some((c) => hexEq(c.pos, h)))!;
spawnUnit(setup.fixture, berea.owner, 'Settler', prey, false);

async function selectCity(page: Page, id: number) {
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), id);
}

async function selectUnit(page: Page, id: number) {
  await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), id);
}

/** Screen point of a city once the camera has finished gliding to the selection. */
async function cityPoint(page: Page, id: number) {
  const at = () => page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat];
    const p = (window as unknown as GameWindow).legatumMap.toScreen(view.cities.find((c) => c.id === id)!.pos);
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
  }, id);
  let last = await at();
  await expect.poll(async () => { const now = await at(); const still = now.x === last.x && now.y === last.y; last = now; return still; }).toBe(true);
  return last;
}

/** Hover a city until its attack forecast shows: a hover can land while the camera still glides
 * to the new selection, on the tile beside the city. */
async function hoverForecast(page: Page, id: number, shown: ReturnType<Page['locator']>) {
  await expect.poll(async () => {
    const at = await cityPoint(page, id);
    await page.mouse.move(at.x + 3, at.y + 3);
    await page.mouse.move(at.x, at.y, { steps: 3 });
    return shown.isVisible();
  }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
}

test.describe('Walls', () => {
test.beforeEach(async ({ page }) => {
  await openGame(page, coreFixture(setup.fixture), { turn: 2, names: ['Explorer'] });
  await mkdir(shots, { recursive: true });
});

test('the city panel says which cities can fire, naming the Alpine Redoubt', async ({ page }) => {
  const fire = page.getByTestId('city-fire');
  await selectCity(page, setup.walled);
  await expect(fire).toHaveText('Walls: fires at units within 2 tiles');
  await selectCity(page, setup.open);
  await expect(fire).toHaveText("No Walls: can't fire");
  await selectCity(page, setup.bastion);
  await expect(fire).toHaveText('Alpine Redoubt: fires at units within 2 tiles');
  await selectCity(page, setup.own);
  await expect(fire).toHaveText('Walls: fires at units within 2 tiles');
});

test('attack forecasts show city fire only for walled cities', async ({ page }) => {
  await selectUnit(page, setup.nearOpen);
  const card = page.locator('.forecast');
  await hoverForecast(page, setup.open, page.getByTestId('forecast-no-city-fire'));
  await expect(page.getByTestId('forecast-no-city-fire')).toContainText('cannot fire back: it has no standing Walls');
  await expect(card).not.toContainText('will fire back');
  await page.screenshot({ path: path.join(shots, 'forecast-unwalled-1440.png') });

  await selectUnit(page, setup.nearWalled);
  await hoverForecast(page, setup.walled, page.getByTestId('forecast-city-fire'));
  await expect(page.getByTestId('forecast-city-fire')).toContainText('fires first');
  await expect(page.getByTestId('forecast-no-city-fire')).toHaveCount(0);
  await page.screenshot({ path: path.join(shots, 'forecast-walled-1440.png') });
});

// Playtest-6 H1: the walls' shot was a grey footnote while the headline said "100 → 63". The
// headline HP result counts every consequence, city fire included, and the card fits at 1000x600.
for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`the walled-city forecast headline includes the city's shot at ${width}×${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await selectUnit(page, setup.nearWalled);
    const card = page.locator('.forecast');
    await hoverForecast(page, setup.walled, page.getByTestId('forecast-city-fire'));
    // "100 → 20 HP" with "−37 city fire, −43 attack" under it: the headline is the sum.
    const attackerHp = page.getByTestId('forecast-attacker-hp');
    const hp = [0, Number((await attackerHp.innerText()).match(/(\d+)\s*→/)![1]), Number(await attackerHp.getAttribute('data-after'))];
    const split = (await card.locator('.fside-split').innerText()).match(/−(\d+) city fire, −(\d+) attack/)!.map(Number);
    expect(split[1]).toBeGreaterThan(0);
    expect(hp[2]).toBe(hp[1] - split[1] - split[2]);
    // The red risk row sits above the strength tables, not among the footnotes. (The odds row is
    // absent here: breakable Walls leave neither side a chance to be destroyed in one attack.)
    const risk = (await page.getByTestId('forecast-city-fire').boundingBox())!, tables = (await card.locator('.forecast-bd').boundingBox())!;
    expect(risk.y).toBeLessThan(tables.y);
    // The whole card is inside the window.
    await page.waitForTimeout(200);
    const box = (await card.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    expect(await card.evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
  });
}

for (const [name, width, height] of [['1440', 1440, 900], ['1000', 1000, 600]] as const) {
  test(`walls are drawn on the map at ${name}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await selectCity(page, setup.walled);
    await cityPoint(page, setup.walled);
    await expect(page.getByTestId('city-fire').first()).toBeVisible();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await page.screenshot({ path: path.join(shots, `walls-${name}.png`) });
    // The Switzerland' Alpine Redoubt is drawn as a star fort.
    await selectCity(page, setup.bastion);
    await cityPoint(page, setup.bastion);
    await page.screenshot({ path: path.join(shots, `bastion-${name}.png`) });
  });
}

// A walled city shoots before anyone moves (#1577): a move away still takes the shot where the
// unit stands, so the move preview names it like the attack card does.
for (const [name, width, height] of [['1440', 1440, 900], ['1000', 1000, 600]] as const) {
  test(`the move preview names the walled city's shot before the move at ${name}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await selectUnit(page, setup.nearWalled);
    await cityPoint(page, setup.walled);
    const warning = page.getByTestId('route-warning');
    await expect.poll(async () => {
      const at = await page.evaluate((hex) => {
        const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
        const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
      }, setup.retreat);
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y, { steps: 3 });
      return warning.isVisible();
    }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
    await expect(warning).toContainText(/^Berea fires at this unit before anyone moves \(−\d+ health\)\./);
    await page.waitForTimeout(400); // the tile card fades in
    await page.screenshot({ path: path.join(shots, `move-preview-city-fire-${name}.png`) });
    // Capturing the Settler: no attack card, so the route line keeps Berea's shot.
    await expect.poll(async () => {
      const at = await page.evaluate((hex) => {
        const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
        const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
      }, prey);
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y, { steps: 3 });
      return (await warning.isVisible()) && /Berea fires at this unit before anyone moves/.test(await warning.innerText());
    }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
    await expect(page.locator('.forecast')).toHaveCount(0);
    await page.waitForTimeout(400);
    await page.screenshot({ path: path.join(shots, `move-preview-city-fire-capture-${name}.png`) });
    // Attacking the city: its card already counts the shot, so the route line does not repeat it.
    await hoverForecast(page, setup.walled, page.getByTestId('forecast-city-fire'));
    await expect(page.locator('.forecast')).not.toContainText('before anyone moves');
  });
}

// A shot that destroys the unit (#1620): the unit card says so in place of the heal forecasts, and the
// move preview drops its path line. The hover card never covers the unit panel at 1000x600.
test.describe('lethal city shot', () => {
  test.use({ hasTouch: true });
for (const [name, width, height] of [['1440', 1440, 900], ['1000', 1000, 600]] as const) {
  test(`a lethal city shot shows on the unit card and drops the path line at ${name}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    // The same board with the Spearman at 20 health: Berea's shot destroys it.
    const weak = structuredClone(setup.fixture);
    weak.units.find((u) => u.id === setup.nearWalled)!.hp = 20;
    await seedGame(page, coreFixture(weak), { turn: 2, names: ['Explorer'], hints: 'keep' });
    await page.reload();
    await page.getByRole('button', { name: /^Continue/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('2');
    await selectUnit(page, setup.nearWalled);
    await cityPoint(page, setup.walled);
    const card = page.getByTestId('unit-city-fire');
    await expect(card).toContainText(/Berea destroys this unit before anyone moves/);
    await expect(page.getByText(/Rest here: heal/)).toHaveCount(0);
    const toTile = async (hex: Hex) => page.evaluate((hex) => {
      const p = (window as unknown as GameWindow).legatumMap.toScreen(hex);
      const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
      return { x: Math.round(p.x + b.left), y: Math.round(p.y + b.top) };
    }, hex);
    const warning = page.getByTestId('route-warning');
    await expect.poll(async () => {
      const at = await toTile(setup.retreat);
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y, { steps: 3 });
      return warning.isVisible();
    }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
    await page.waitForTimeout(400);
    const panel = await page.locator('.unit-panel').first().boundingBox();
    const hover = await warning.locator('xpath=ancestor::*[contains(@class,"tilecard") or contains(@class,"forecast")][1]').boundingBox();
    if (panel && hover) {
      const overlap = hover.x < panel.x + panel.width && hover.x + hover.width > panel.x && hover.y < panel.y + panel.height && hover.y + hover.height > panel.y;
      expect(overlap).toBe(false);
    }
    await page.screenshot({ path: path.join(shots, `lethal-hover-${name}.png`) });
    // The tap preview card (touch): the first tap previews, a second would confirm.
    const dest = await toTile(setup.retreat);
    await page.touchscreen.tap(dest.x, dest.y);
    await page.waitForTimeout(400);
    await expect(page.locator('.map-touch-card')).toContainText('destroys this unit before anyone moves');
    await expect(page.locator('.map-touch-card')).not.toContainText('turn path');
    // No order saves it: the map omits the Confirm button (#1632 item 19), and no detour or arrival line is promised (#1632).
    await expect(page.locator('.map-touch-card .confirm-order')).toHaveCount(0);
    await expect(page.locator('.map-touch-card')).not.toContainText(/tap this tile again|longer route|waits behind/);
    await page.screenshot({ path: path.join(shots, `lethal-preview-${name}.png`) });
    await page.mouse.move(5, height - 5);
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(shots, `lethal-unit-card-${name}.png`) });
  });
}

  // A move into your own threatened, empty city: a unit the city fire destroys before it moves never
  // gets there, so neither hover nor tap promises it becomes the garrison (#1632 item 9). A unit that
  // survives the shot still gets the note.
  for (const [label, hp, doomed] of [['doomed', 20, true], ['surviving', 100, false]] as const) {
    test(`a ${label} unit's move into your threatened empty city ${doomed ? 'promises no garrison' : 'gives its arrival turn (a multi-turn route promises no garrison)'}`, async ({ page }) => {
      const board = structuredClone(setup.fixture);
      board.units.find((u) => u.id === setup.nearWalled)!.hp = hp;
      // A rival Spearman beside your city, which stands empty.
      const own = board.cities.find((c) => c.id === setup.own)!;
      spawnUnit(board, berea.owner, 'Spearman', neighbors(own.pos).find((h) => !board.units.some((u) => hexEq(u.pos, h))
        && board.terrain[toOffset(h)[1] * board.width + toOffset(h)[0]] === 'Plains')!, false);
      await seedGame(page, coreFixture(board), { turn: 2, names: ['Explorer'], hints: 'keep' });
      await page.reload();
      await page.getByRole('button', { name: /^Continue/ }).click();
      await expect(page.getByTestId('turn-number')).toHaveText('2');
      await selectUnit(page, setup.nearWalled);
      const lethal = page.getByTestId('unit-city-fire');
      if (doomed) await expect(lethal).toContainText(/Berea destroys this unit before anyone moves/);
      const note = page.getByTestId('reinforcement-note');
      // Hover: the tile card appears over your city.
      const tile = page.locator('.tilecard');
      await expect.poll(async () => {
        const at = await cityPoint(page, setup.own);
        await page.mouse.move(at.x + 3, at.y + 3);
        await page.mouse.move(at.x, at.y, { steps: 3 });
        return tile.isVisible();
      }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
      await page.waitForTimeout(300);
      if (doomed) await expect(note).toHaveCount(0);
      else await expect(note).toContainText(/reaches \S+ in \d+ turns\. Until then the city has no garrison\./);
      await page.screenshot({ path: path.join(shots, `reinforce-${label}-hover.png`) });
      // Tap: the move preview card.
      await page.mouse.move(5, 5);
      const at = await cityPoint(page, setup.own);
      await page.touchscreen.tap(at.x, at.y);
      const card = page.locator('.map-touch-card');
      await expect(card).toBeVisible();
      if (doomed) {
        await expect(card).toContainText('destroys this unit before anyone moves');
        await expect(card.getByTestId('reinforcement-note')).toHaveCount(0);
      } else {
        // The card's path line gives the turn count once; the note doesn't repeat it (#1651).
        expect((await card.innerText()).match(/\d+ turn path/g)?.length).toBe(1);
        const tapNote = card.getByTestId('reinforcement-note');
        await expect(tapNote).toContainText(/doesn't reach \S+ this turn\. Until it does, the city has no garrison\./);
        await expect(tapNote).not.toContainText(/\d+ turns?/);
      }
      await page.screenshot({ path: path.join(shots, `reinforce-${label}-preview.png`) });
    });
  }

  // A two-turn attack on the city that shoots it: no arrival is promised, and the
  // lethal shot is named once (no attack card counts it this turn).
  for (const [name, width, height] of [['1440', 1440, 900], ['1000', 1000, 600]] as const) {
    test(`a doomed unit's later attack on the shooter promises no arrival at ${name}`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      // A 20-health Spearman two tiles from Berea whose route to it takes two turns.
      const weak = structuredClone(setup.fixture);
      const u = spawnUnit(weak, 0, 'Spearman', fromOffset(8, 6), false);
      u.hp = 20;
      await seedGame(page, coreFixture(weak), { turn: 2, names: ['Explorer'], hints: 'keep' });
      await page.reload();
      await page.getByRole('button', { name: /^Continue/ }).click();
      await expect(page.getByTestId('turn-number')).toHaveText('2');
      await selectUnit(page, u.id);
      const headline = page.getByTestId('forecast-headline');
      await hoverForecast(page, setup.walled, headline);
      await expect(headline).toHaveText(/No attack this turn/);
      await expect(page.locator('.forecast')).not.toContainText(/reaches|attacks then/);
      await expect(page.locator('.forecast')).toContainText('Berea destroys this unit before anyone moves');
      expect((await page.locator('.forecast').innerText()).match(/destroys this unit/g)?.length).toBe(1);
      await page.screenshot({ path: path.join(shots, `doomed-later-attack-hover-${name}.png`) });
      const at = await cityPoint(page, setup.walled);
      await page.mouse.move(5, height - 5);
      await page.touchscreen.tap(at.x, at.y);
      const card = page.locator('.map-touch-card');
      await expect(card).toContainText('No attack this turn');
      // A unit city fire destroys before anyone moves gets no Confirm button (#1632 item 19).
      await expect(card.locator('.confirm-order')).toHaveCount(0);
      // ...and the title promises no attack either (#1632 item 17).
      await expect(card.locator('.map-touch-head b')).toHaveText('Move toward Berea');
      await expect(card).not.toContainText(/reaches|attacks then|turn path/);
      expect((await card.innerText()).match(/destroys this unit/g)?.length).toBe(1);
      await page.screenshot({ path: path.join(shots, `doomed-later-attack-preview-${name}.png`) });
    });
  }
});
});

// One build, one name (#2152) and the tile card's Walls row (#2148), on the Swiss turn-203 save.
test.describe('walls one name', () => {
  const nameShots = path.resolve('../.progress/ui/walls-one-name');

  async function openSwiss(page: Page, phone = false) {
    await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz', { phone, waitTurn: 203, timeout: 90_000 });
    await mkdir(nameShots, { recursive: true });
  }

  const bern = (page: Page) => page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
    const city = v.cities.find((c) => c.owner === v.me && c.name === 'Bern');
    return city ? { id: city.id, producing: city.detail?.producing?.kind === 'Building' && city.detail.producing.building === 'UpgradeWalls' } : null;
  });

  const buildUpgrade = (page: Page, id: number) => page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.editOrders((orders) => [...orders.filter((o) => !(o.type === 'SetProduction' && o.city === id)), { type: 'SetProduction', city: id, item: { kind: 'Building', building: 'UpgradeWalls' } }]);
  }, id);

  for (const size of [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const) {
    test.describe(`phone ${size.width}x${size.height}`, () => {
      test.use({ viewport: size, hasTouch: true, isMobile: true });

      test('the Swiss Walls upgrade has one name on the strip card, the now row and the detail', async ({ page }) => {
        await openSwiss(page, true);
        const city = await bern(page);
        expect(city, 'Bern, the Swiss city queueing a Walls upgrade').not.toBeNull();
        await selectCity(page, city!.id);
        const tray = page.getByTestId('city-tray');
        await expect(tray).toBeVisible();
        await expect(tray).not.toContainText('Upgrade Walls');
        const card = page.locator('[data-testid="build-card"][data-item*="UpgradeWalls"]');
        await expect(page.getByTestId('city-now')).toContainText('Upgrade Alpine Redoubt');
        await page.evaluate(() => document.fonts.ready);
        await page.waitForTimeout(300);
        for (const line of await page.locator('[data-testid="city-now"] .m-now-name > *').all())
          expect(await line.evaluate((el) => {
            const range = document.createRange(); range.selectNodeContents(el);
            return range.getBoundingClientRect().width <= el.getBoundingClientRect().width;
          }), await line.textContent() ?? '').toBe(true);
        await expect(card).toHaveCount(0);
        await page.screenshot({ path: `${nameShots}/tray-${size.width}.png` });
        await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().editOrders((orders) => [
          ...orders.filter((o) => !((o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === id)),
          { type: 'SetProductionQueue', city: id, queue: [{ kind: 'Building', building: 'UpgradeWalls' }, { kind: 'Building', building: 'UpgradeWalls' }] },
        ]), city!.id);
        const nextLine = page.getByTestId('city-now-next');
        await expect(nextLine).toContainText(/then Upgrade Alpine Redoubt$|1 more queued$/);
        await page.waitForTimeout(100);
        expect(await nextLine.evaluate((el) => {
          const range = document.createRange(); range.selectNodeContents(el);
          return range.getBoundingClientRect().width <= el.getBoundingClientRect().width;
        }), await nextLine.textContent() ?? '').toBe(true);
        await expect(card).toHaveCount(0);
        await page.screenshot({ path: `${nameShots}/tray-two-upgrades-${size.width}.png` });
        await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().editOrders((orders) => [
          ...orders.filter((o) => !((o.type === 'SetProduction' || o.type === 'SetProductionQueue') && o.city === id)),
          { type: 'SetProductionQueue', city: id, queue: [{ kind: 'Building', building: 'Forge' }, { kind: 'Building', building: 'UpgradeWalls' }] },
        ]), city!.id);
        await expect(card.locator('b')).toHaveText('Upgrade Alpine Redoubt');
        expect(await card.locator('b').evaluate((el) => el.scrollHeight <= el.clientHeight + 1)).toBe(true);
        await expect(tray).not.toContainText('Upgrade Walls');
        await expect(page.getByTestId('city-now-next')).not.toContainText('Alpine Redoubt');
        await card.scrollIntoViewIfNeeded();
        await page.screenshot({ path: `${nameShots}/tray-queued-${size.width}.png` });
        await card.first().click();
        const detail = page.locator('.m-build');
        await expect(detail.first()).toBeVisible();
        await expect(detail.first()).toContainText('Upgrade Alpine Redoubt');
        await expect(detail.first()).not.toContainText('Upgrade Walls');
        const title = detail.first().locator('.m-th h2');
        expect(await title.evaluate((el) => el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1 && parseFloat(getComputedStyle(el).fontSize) >= 12)).toBe(true);
        await expect(page.getByTestId('build-effect')).toContainText('Alpine Redoubt health');
        await page.screenshot({ path: `${nameShots}/detail-${size.width}.png` });
        await page.getByTestId('build-detail-back').click();
        await page.getByTestId('city-tray-page').click();
        await expect(page.getByTestId('city-defence-line')).toHaveText(/^Alpine Redoubt \d+$/);
        await page.getByTestId('city-defence-line').scrollIntoViewIfNeeded();
        await page.screenshot({ path: `${nameShots}/page-defence-${size.width}.png` });
      });
    });
  }

  for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }] as const) {
    test.describe(`desktop ${size.width}x${size.height}`, () => {
      test.use({ viewport: size });

      test('the city panel names the Swiss upgrade once, and the tile card names the Alpine Redoubt', async ({ page }) => {
        await openSwiss(page);
        const city = await bern(page);
        expect(city).not.toBeNull();
        await selectCity(page, city!.id);
        if (!city!.producing) await buildUpgrade(page, city!.id);
        const panel = page.locator('.city-panel');
        await expect(panel).toContainText('Upgrade Alpine Redoubt');
        await expect(panel).not.toContainText('Upgrade Walls');
        await expect(panel).toContainText(/Upgrade Alpine Redoubt (starts|resumes) at \d+\/\d+/);
        await expect(page.getByTestId('city-walls-label')).toHaveText('Alpine Redoubt');
        await page.screenshot({ path: `${nameShots}/panel-${size.width}.png` });
        const at = await page.evaluate((id) => {
          const w = window as unknown as GameWindow, s = w.legatum.getState(), v = s.views![s.seat];
          return w.legatumMap.toScreen(v.cities.find((c) => c.id === id)!.pos);
        }, city!.id);
        await page.mouse.move(at.x, at.y);
        const walls = page.getByTestId('tile-walls');
        await expect(walls).toHaveText(/^Alpine Redoubt [IVX]+ · \d+ of \d+/);
        expect(await walls.evaluate((el) => el.getBoundingClientRect().height < parseFloat(getComputedStyle(el).lineHeight) * 1.5 + 4)).toBe(true);
        await page.screenshot({ path: `${nameShots}/tile-${size.width}.png` });
      });
    });
  }
});
