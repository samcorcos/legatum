// City panel density (astra full review 2026-10-31 §3 rank 2; legatum-ui "build lists are dense"): header, status
// and queue took most of the height at 1000x600, leaving about one complete production choice. Counts the complete
// choices whose rectangles sit inside the scroll area (under the sticky head), as the panel opens and after one scroll
// that brings the "Choose what ... builds" title under the head.
import { mkdir } from 'node:fs/promises';
import type { Locator, Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame, seedGame } from './autosave';
import { endPlanning } from './turnActions';
import { AUTOMATION_NO_CHOICE } from '../src/automation';
import { beginWonder } from '../src/test/fixtureEngine';
import { coreFixture } from '../src/test/coreFixture';
import { citiesFixture } from '../src/test/citiesFixture';
import { improvementCity } from '../src/test/improvementsFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { TECHS } from '../src/data';
import { loadFixture, stageHallReport } from './tour/helpers';

type GameWindow = Window & { legatum: typeof useGame };
const SIZES = [{ width: 1000, height: 600 }, { width: 1280, height: 800 }, { width: 1440, height: 900 }];
const shotDir = process.env.LEGATUM_SHOT_DIR ?? 'test-results';
const MIN_COMPLETE_CHOICES = { 1000: 3, 1280: 5, 1440: 4 } as const;

async function openCity(page: Page, size: { width: number; height: number }, busy: boolean, options: { hp?: number; wealthy?: boolean } = {}) {
  const setup = wallsFixture();
  for (const player of setup.fixture.players.slice(1)) { player.isHuman = false; setup.fixture.setup.players[player.id].is_human = false; }
  const own = setup.fixture.cities.find((c) => c.id === setup.own)!;
  setup.fixture.players[0].techs = TECHS.filter((t) => ['Irrigation', 'BronzeWorking', 'Masonry', 'Writing', 'Currency'].includes(t));
  Object.assign(own, busy
    ? { population: 4, hp: 140, producing: { kind: 'Unit', unit: 'Spearman' }, prod: 12, productionBanked: [],
      productionQueue: [{ kind: 'Building', building: 'Granary' }, { kind: 'Building', building: 'Workshop' }, { kind: 'Building', building: 'Library' }, { kind: 'Unit', unit: 'Settler' }] }
    : { population: 4, producing: null, prod: 0, productionQueue: [], productionBanked: [] });
  if (options.hp !== undefined) own.hp = options.hp;
  if (options.wealthy) {
    setup.fixture.players[0].gold = 12_345;
    own.buildings.push('Market', 'Bank', 'StockExchange');
  }
  setup.fixture.turn = 2;
  const game = coreFixture(setup.fixture);
  await seedGame(page, game, { turn: 2 });
  await page.setViewportSize(size);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('2');
  await page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    s.set({ techOpen: false });
    s.select({ kind: 'city', id }, true);
  }, setup.own);
  const panel = page.locator('.city-panel');
  await expect(panel).toBeVisible();
  await page.mouse.move(size.width / 2, 2);
  return panel;
}

/** Complete production choices inside the scroll area under the sticky head, and where the first one starts. */
const completeChoices = (panel: Locator) => panel.evaluate((el) => {
  const scroller = el as HTMLElement, box = scroller.getBoundingClientRect();
  const head = scroller.querySelector('.cp-head')!.getBoundingClientRect();
  const cards = [...scroller.querySelectorAll<HTMLElement>('.production-choice')].map((c) => c.getBoundingClientRect());
  const complete = cards.filter((r) => r.top >= head.bottom - 0.5 && r.bottom <= box.bottom + 0.5 && r.bottom <= window.innerHeight).length;
  return { complete, scrollTop: Math.round(scroller.scrollTop), headH: Math.round(head.height), firstCardTop: Math.round(cards[0]?.top ?? -1), panelTop: Math.round(box.top), panelBottom: Math.round(box.bottom) };
});

const showPicker = (panel: Locator) => panel.evaluate((el) => {
  const scroller = el as HTMLElement, head = scroller.querySelector('.cp-head')!.getBoundingClientRect();
  scroller.scrollTop += scroller.querySelector('.cp-choose-title')!.getBoundingClientRect().top - head.bottom - 4;
});

for (const size of SIZES) test.describe(`city panel density ${size.width}x${size.height}`, () => {
  for (const busy of [true, false]) test(`${busy ? 'a busy city (queue, healing)' : 'an idle city'}: several complete production choices show`, async ({ page }) => {
    const panel = await openCity(page, size, busy);
    await page.waitForTimeout(500);
    const tag = busy ? 'busy' : 'idle';
    await page.screenshot({ path: `${shotDir}/city-${tag}-${size.width}x${size.height}.png`, animations: 'disabled' });
    const first = await completeChoices(panel);
    await showPicker(panel);
    await page.waitForTimeout(200);
    await page.screenshot({ path: `${shotDir}/city-${tag}-scrolled-${size.width}x${size.height}.png`, animations: 'disabled' });
    const scrolled = await completeChoices(panel);
    console.log(`DENSITY ${tag} ${size.width}x${size.height} at-open=${JSON.stringify(first)} picker-under-head=${JSON.stringify(scrolled)}`);
    const need = MIN_COMPLETE_CHOICES[size.width as 1000 | 1280 | 1440];
    expect(scrolled.complete).toBeGreaterThanOrEqual(need);
    if (!busy) expect(first.complete).toBeGreaterThanOrEqual(size.width === 1280 ? 3 : need);
  });

  test('a wealthy idle city keeps the spend and Automate controls on one row', async ({ page }) => {
    const panel = await openCity(page, size, false, { wealthy: true });
    const economy = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const { gold, gold_per_turn: income } = s.views![s.seat].economy;
      return { gold, income: income.total };
    });
    expect(economy.gold).toBe(12_345);
    expect(economy.income).toBeGreaterThanOrEqual(10);
    await panel.getByRole('button', { name: /^Automate / }).click();
    await expect(panel.locator('.cp-choose-title')).toHaveText(/^Automate: .+ next$|^Automate picks at Ready$/);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await showPicker(panel);
    const sameRow = await panel.locator('.cp-buyline').evaluate((row) => {
      const spend = row.querySelector('.purchase-status')!.getBoundingClientRect();
      const automation = row.querySelector('.cp-automation-inline')!.getBoundingClientRect();
      return automation.left >= spend.right && automation.top < spend.bottom && spend.top < automation.bottom;
    });
    expect(sameRow).toBe(true);
    expect((await completeChoices(panel)).complete).toBeGreaterThanOrEqual(MIN_COMPLETE_CHOICES[size.width as 1000 | 1280 | 1440]);

    const buy = panel.getByRole('button', { name: /^Buy Scout for / });
    await buy.click();
    const bought = panel.locator('.btn-buy.active');
    await expect(bought).toHaveAccessibleName('Cancel buying Scout');
    const fits = await bought.evaluate((button) => {
      const chip = button.querySelector('.cost-chip')!.getBoundingClientRect();
      const bounds = button.getBoundingClientRect();
      return button.scrollWidth === button.clientWidth && chip.left >= bounds.left && chip.right <= bounds.right;
    });
    expect(fits).toBe(true);
  });
});

for (const size of SIZES) test(`a damaged idle city keeps its healing line on screen under the head as the panel opens at ${size.width}x${size.height}`, async ({ page }) => {
  const panel = await openCity(page, size, false, { hp: 120 });
  await page.waitForTimeout(500);
  await page.screenshot({ path: `${shotDir}/city-idle-damaged-${size.width}x${size.height}.png`, animations: 'disabled' });
  const rects = await panel.evaluate((el) => {
    const r = (q: string) => el.querySelector(q)!.getBoundingClientRect();
    return { head: r('.cp-head').bottom, heal: r('[data-testid="city-heal"]'), panel: el.getBoundingClientRect().bottom };
  });
  expect(rects.heal.top).toBeGreaterThanOrEqual(rects.head - 0.5);
  expect(rects.heal.bottom).toBeLessThanOrEqual(rects.panel);
  await expect(page.getByTestId('city-heal')).toContainText('+20 a turn');
});

test.describe('city yields visible', () => {
  const yieldsShots = '../docs/sim-results/ui/city-yields-visible';
  for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }] as const) test.describe(`city yields ${size.width}x${size.height}`, () => {
    test.use({ viewport: size });

    for (const [name, population] of [['new-city', 1], ['large-city', 6]] as const) {
      test(`${name}: totals, next tile, build rate, and comparison are visible`, async ({ page }) => {
        const fixture = citiesFixture();
        const city = fixture.cities.find((c) => c.owner === 0 && c.name === (population === 1 ? 'Geneva' : 'Basel'))!;
        if (population === 1) {
          city.population = 1;
          city.producing = { kind: 'Unit', unit: 'Spearman' };
        } else {
          city.population = 6;
          city.buildings.push('Granary');
          city.producing = { kind: 'Unit', unit: 'Spearman' };
        }
        await openGame(page, coreFixture(fixture), { turn: 2 });
        await page.evaluate((id) => {
          const s = (window as unknown as GameWindow).legatum.getState();
          s.set({ techOpen: false });
          s.select({ kind: 'city', id }, true);
        }, city.id);

        const panel = page.locator('.city-panel');
        await expect(panel).toContainText(city.name);
        const yields = panel.getByTestId('city-yields');
        await expect(yields).toBeInViewport({ ratio: 1 });
        await expect(yields.locator('.cp-yield')).toHaveCount(4);
        await expect(yields.locator('.cp-yield-l')).toHaveText(['Food', 'Production', 'Gold', 'Science']);
        await expect(panel.locator('.cp-economy')).not.toHaveAttribute('open', '');
        if (population === 1) await expect(panel.getByTestId('city-growth').locator('.pbar-foot-left')).toContainText('Next tile');
        await expect(panel.getByTestId('city-production')).toContainText(/\+\d+ Production\/turn/);
        const compare = panel.getByRole('button', { name: 'Compare cities C' });
        await expect(compare).toBeInViewport({ ratio: 1 });
        await page.evaluate(() => document.fonts.ready.then(() => undefined));
        await page.mouse.move(5, size.height / 2);
        await mkdir(yieldsShots, { recursive: true });
        await page.screenshot({ path: `${yieldsShots}/${name}-${size.width}x${size.height}.png`, animations: 'disabled' });
        await compare.click();
        await expect(page.getByTestId('cities-overview')).toBeVisible();
        await expect(page.getByTestId('cities-overview').getByRole('columnheader', { name: 'Production' })).toHaveAttribute('aria-sort', 'descending');
      });
    }
  });
});

test.describe('city banner in view', () => {
  type MapWindow = GameWindow & { legatumMap: {
    toScreen(hex: Hex): { x: number; y: number }; camera: { x: number; y: number; zoom: number }; redraw(): void;
    banners: { city: number; cover: { x: number; y: number; w: number; h: number } }[];
  } };

  const coveredBy = (page: Page, id: number) => page.evaluate((id) => {
    const map = (window as unknown as MapWindow).legatumMap, o = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const { cover } = map.banners.find((b) => b.city === id)!;
    const left = cover.x + o.left, top = cover.y + o.top, right = left + cover.w, bottom = top + cover.h;
    const panels = [...document.querySelectorAll('.game .moment-lane, .game .report, .game .vp, .topbar, .left-dock > *, .seatbar > *, .minimap, .map-lenses')];
    const out = panels.filter((el) => {
      const b = el.getBoundingClientRect();
      return b.width && b.height && left < b.right && right > b.left && top < b.bottom && bottom > b.top;
    }).map((el) => el.className);
    return left < 0 || top < 0 || right > innerWidth || bottom > innerHeight ? [...out, 'window edge'] : out;
  }, id);

  const placeCity = (page: Page, hex: Hex, at: { x: number; y: number }) => page.evaluate(({ hex, at }) => {
    const map = (window as unknown as MapWindow).legatumMap;
    const p = map.toScreen(hex), o = document.querySelector('[data-game-map]')!.getBoundingClientRect(), zoom = map.camera.zoom;
    map.camera.x += (p.x + o.left - at.x * innerWidth) / zoom;
    map.camera.y += (p.y + o.top - at.y * innerHeight) / zoom;
    map.redraw();
  }, { hex, at });

  const STARTS = [0.35, 0.6, 0.85].flatMap((x) => [0.3, 0.65].map((y) => ({ x, y })));

  for (const [width, height] of [[1000, 600], [1440, 900]]) test.describe(`a city brought into view at ${width}×${height}`, () => {
    test.use({ viewport: { width, height } });

    async function start(page: Page) {
      const setup = siegeFixture({ fresh: true, alarms: 2 });
      setup.fixture.cities.find((c) => c.id === setup.own)!.name = 'Constantinople';
      await loadFixture(page, coreFixture(setup.fixture), 2);
      const pos = setup.fixture.cities.find((c) => c.id === setup.own)!.pos;
      return { id: setup.own, pos };
    }

    test('selecting it leaves its banner clear of the panels, siege alerts included', async ({ page }, info) => {
      const { id, pos } = await start(page);
      await expect(page.locator('.siege-card').first()).toBeVisible();
      const covered: string[] = [];
      for (const zoom of [0.6, 1.2, 2]) for (const at of STARTS) {
        await page.evaluate((zoom) => { (window as unknown as MapWindow).legatumMap.camera.zoom = zoom; }, zoom);
        await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
        await expect(page.locator('.city-panel')).toHaveCount(0);
        await placeCity(page, pos, at);
        await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }), id);
        await expect(page.locator('.city-panel')).toBeVisible();
        await page.waitForTimeout(900);
        const by = await coveredBy(page, id);
        if (by.length) covered.push(`zoom ${zoom} from ${at.x},${at.y}: ${by.join(' + ')}`);
        if (at.x === 0.85) await page.screenshot({ path: info.outputPath(`select-${zoom}-${at.y}.png`), animations: 'disabled' });
      }
      expect(covered).toEqual([]);
    });

    test('a legendary moment there leaves its banner clear of the card and the panels', async ({ page }, info) => {
      const { id, pos } = await start(page);
      const covered: string[] = [];
      for (const at of STARTS.filter((s) => s.y === 0.3)) {
        await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ report: null, focus: null, reportOpen: false }));
        await expect(page.locator('.moment-card')).toHaveCount(0);
        await placeCity(page, pos, at);
        await stageHallReport(page, [{ type: 'ProductionCompleted', city: id, owner: 0, item: { kind: 'Building', building: 'HighlandParkFordPlant' } }]);
        await expect(page.locator('.moment-card')).toBeVisible();
        await page.waitForTimeout(900);
        const by = await coveredBy(page, id);
        if (by.length) covered.push(`from ${at.x},${at.y}: ${by.join(' + ')}`);
        await page.screenshot({ path: info.outputPath(`legendary-${at.x}.png`), animations: 'disabled' });
      }
      expect(covered).toEqual([]);
    });
  });
});

test.describe('city automation', () => {
  for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
    test(`two automated cities each pick an economic build at ${size.width}x${size.height}`, async ({ page }) => {
      const { fixture, own, walled } = wallsFixture();
      const second = fixture.cities.find((c) => c.id === walled)!;
      second.owner = 0; second.founder = 0; second.isCapital = false;
      second.producing = null; second.productionQueue = []; second.prod = 0;
      for (let i = 0; i < fixture.tileCity.length; i++) if (fixture.tileCity[i] === walled) fixture.owner[i] = 0;
      const first = fixture.cities.find((c) => c.id === own)!;
      first.producing = null; first.productionQueue = []; first.prod = 0;
      fixture.players[0].techs.push('Writing', 'Currency');
      for (const player of fixture.players.slice(1)) { player.isHuman = false; fixture.setup.players[player.id].is_human = false; }
      for (const relation of fixture.diplomacy!.relations) relation.state = 'Peace';
      const startingTurn = fixture.turn;
      await page.setViewportSize(size);
      await openGame(page, coreFixture(fixture), { turn: startingTurn });
      for (const id of [own, walled]) {
        await page.evaluate((city) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id: city }, true), id);
        const toggle = page.getByRole('button', { name: /^Automate / });
        await toggle.click();
        await expect(toggle).toHaveAttribute('aria-pressed', 'true');
      }
      await endPlanning(page);
      await expect(page.getByTestId('turn-number')).toHaveText(String(startingTurn + 1));
      const cities = await page.evaluate((ids) => {
        const state = (window as unknown as GameWindow).legatum.getState();
        return ids.map((id) => state.views![state.seat].cities.find((city) => city.id === id)?.detail);
      }, [own, walled]);
      expect(cities[0]?.build_automation).toBe('Economy');
      expect(cities[1]?.build_automation).toBe('Economy');
      expect(cities.every((city) => city?.producing)).toBe(true);
      await endPlanning(page);
      await expect(page.getByTestId('turn-number')).toHaveText(String(startingTurn + 2));
      const queues = await page.evaluate((ids) => {
        const state = (window as unknown as GameWindow).legatum.getState();
        return ids.map((id) => state.views![state.seat].cities.find((city) => city.id === id)?.detail?.producing);
      }, [own, walled]);
      expect(queues.every(Boolean)).toBe(true);
    });
  }

  test('Ready returns an unchosen delegated city to Choose production', async ({ page }) => {
    const { fixture, own } = wallsFixture();
    const city = fixture.cities.find((c) => c.id === own)!;
    city.producing = null; city.productionQueue = []; city.prod = 0;
    for (const player of fixture.players.slice(1)) { player.isHuman = false; fixture.setup.players[player.id].is_human = false; }
    for (const relation of fixture.diplomacy!.relations) relation.state = 'Peace';
    await page.setViewportSize({ width: 1000, height: 600 });
    await openGame(page, coreFixture(fixture), { turn: fixture.turn, names: ['Explorer'] });
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), own);
    await page.getByRole('button', { name: /^Automate / }).click();
    await page.evaluate((id) => {
      const store = (window as unknown as GameWindow).legatum;
      const s = store.getState();
      const view = s.views![s.seat];
      store.setState({ views: [{ ...view, cities: view.cities.map((c) => c.id === id ? { ...c, detail: { ...c.detail!, options: c.detail!.options.filter((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman') } } : c) }] });
    }, own);
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText(String(fixture.turn));
    await expect(page.locator('.seatbar .cta.todo')).toContainText('Choose production');
    await expect(page.locator('.seatbar .cta.todo')).toContainText(AUTOMATION_NO_CHOICE);
    await expect(page.locator('.city-panel .production-warning')).toContainText('Choose this turn');
    const state = await page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return { ready: s.ready[0], focus: s.orders[0].flatMap((o) => o.type === 'SetCityAutomation' && o.city === id ? [o.focus] : [])[0] };
    }, own);
    expect(state).toEqual({ ready: false, focus: 'Economy' });
  });
});

test.describe('wonder placement', () => {
  for (const [width, height] of [[1000, 600], [1440, 900]]) test.describe(`Wonder placement at ${width}×${height}`, () => {
    test.use({ viewport: { width, height }, reducedMotion: 'reduce' });

    test('the advisor stays in one row and map banners cannot show through the HUD', async ({ page }) => {
      const fixture = improvementCity({ techs: ['Masonry', 'IronWorking'] });
      fixture.turn = 85;
      beginWonder(fixture, 0);
      await loadFixture(page, coreFixture(fixture), fixture.turn, true);
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const views = [...s.views!];
        const v = structuredClone(views[s.seat]);
        views[s.seat] = v;
        const city = v.cities.find((c) => c.detail)!;
        city.detail!.options = city.detail!.options.filter((o) => o.item.kind === 'Wonder' && o.item.building === 'MaribDam');
        s.set({ views, selection: { kind: 'city', id: city.id }, place: { city: city.id, intent: 'build', building: 'MaribDam', pick: null } });
        s.jumpTo(city.pos);
      });

      const strip = page.locator('.advisor-card.in-placement');
      const dismiss = strip.getByRole('button', { name: 'Not now' });
      await expect(strip).toContainText('Click the ringed tile.');
      await page.evaluate(() => document.fonts.ready);
      const action = (await dismiss.boundingBox())!;
      for (const part of [strip.locator(':scope > .advisor-seal'), strip.locator('.advisor-step')]) {
        const box = (await part.boundingBox())!;
        expect(Math.abs(box.y + box.height / 2 - action.y - action.height / 2)).toBeLessThan(3);
        expect(box.x + box.width).toBeLessThanOrEqual(action.x);
      }
      const bars = [page.locator('.topbar'), page.locator('.right-sidebar')];
      for (const bar of bars) await expect(bar).toHaveCSS('opacity', '1');
      await expect.poll(() => page.getByTestId('advisor-ring').evaluate(el => {
        const r = el.getBoundingClientRect();
        return document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.matches('[data-game-map]');
      })).toBe(true);
      await dismiss.click();
      await expect(strip).toHaveCount(0);
      await page.locator('.city-placement-cancel').click();
      await expect(page.getByTestId('city-placement')).toHaveCount(0);
      for (const bar of bars) await expect(bar).toHaveCSS('filter', 'none');
    });
  });
});
