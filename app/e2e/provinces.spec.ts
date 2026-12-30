// Provinces (Beta, issue #4107) on the real engine: five cities you run, a province whose governor builds, its focus,
// the Settler's preview, the Forge question, the offer of a city to run by hand, and an occupied city.
// PROVINCES_SHOTS=<dir> keeps the pictures.
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { devices, type Page, type TestInfo } from '@playwright/test';
import { fromOffset, tileIndex, within } from '../src/hex';
import { TECHS, TECH_ERA } from '../src/data';
import { coreFixture } from '../src/test/coreFixture';
import { createState, FixtureClient, makeStandardSetup, refreshVision, spawnUnit } from '../src/test/fixtureEngine';
import { openGame } from './autosave';
import { expect, test } from './fixtures';
import { dismissInterstitials, endPlanning } from './turnActions';
import type { GameWindow } from './tour/helpers';

const SHOTS = process.env.PROVINCES_SHOTS;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
const TURN = 60;
const HAND: [number, number][] = [[3, 4], [3, 9], [3, 14], [8, 4], [8, 14]];
const GOVERNED: [number, number][] = [[14, 6], [14, 11]];
const TAKEN: [number, number] = [28, 9];

/** Rome with five cities of its own, two governed ones (each on Iron, ready for a Forge) and one it occupies. */
function provincesSave() {
  const setup = makeStandardSetup('99123', 'Rome', 'Byzantium', 'Ada', 'Rival');
  setup.width = 40; setup.height = 20;
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0, faction: (['Rome', 'Byzantium'] as const)[i]! }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  s.terrain.fill('Ocean'); s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let row = 1; row <= 18; row++) for (let col = 1; col <= 38; col++) s.terrain[row * s.width + col] = 'Plains';
  s.resource = s.terrain.map(() => null);
  for (const p of s.players) { p.explored.fill(1); p.gold = 500; p.techs = TECHS.filter((t) => TECH_ERA[t] <= 2); }
  for (const [col, row] of [...HAND, ...GOVERNED]) spawnUnit(s, 0, 'Settler', fromOffset(col, row), false);
  // The first city founded is the capital, which nobody can raze.
  for (const [col, row] of [[35, 9], TAKEN] as const) spawnUnit(s, 1, 'Settler', fromOffset(col, row), false);
  refreshVision(s);
  const client = new FixtureClient();
  client.load(JSON.stringify(s));
  client.endTurn(Object.fromEntries([0, 1].map((p) => [p, s.units.filter((u) => u.owner === p).map((u) => ({ type: 'FoundCity' as const, unit: u.id }))])));
  const f = client.debugState();
  const cityAt = ([col, row]: readonly [number, number]) => { const h = fromOffset(col, row); return f.cities.find((c) => c.pos.q === h.q && c.pos.r === h.r)!; };
  const hand = HAND.map((at) => cityAt(at).id), governed = GOVERNED.map((at) => cityAt(at).id), taken = cityAt(TAKEN);
  f.turn = TURN;
  for (const c of f.cities) { c.population = 5; c.food = 0; c.producing = hand.includes(c.id) ? { kind: 'Unit', unit: 'Spearman' } : null; c.buildings = ['Granary', 'Workshop', 'Library']; }
  // Two rings of land each, so neighbours share a border.
  for (const c of f.cities) for (const h of within(c.pos, 2)) {
    const i = tileIndex(h, f.width, f.height);
    if (i >= 0 && f.owner[i]! < 0 && f.terrain[i] !== 'Ocean') { f.owner[i] = c.owner; f.tileCity[i] = c.id; }
  }
  for (const id of governed) {
    const c = f.cities.find((x) => x.id === id)!, iron = tileIndex({ q: c.pos.q + 1, r: c.pos.r }, f.width, f.height);
    f.resource![iron] = 'Iron'; (f.improved ??= f.terrain.map(() => 0) as never)[iron] = 1 as never;
  }
  taken.owner = 0; taken.buildings = [];
  for (let i = 0; i < f.tileCity.length; i++) if (f.tileCity[i] === taken.id) f.owner[i] = 0;
  spawnUnit(f, 0, 'Spearman', taken.pos, false);
  const near = spawnUnit(f, 0, 'Settler', fromOffset(19, 8), false), far = spawnUnit(f, 0, 'Settler', fromOffset(22, 16), false);
  for (const r of f.diplomacy!.relations) r.state = 'War';
  f.setup.rule_experiments = { ...f.setup.rule_experiments, provinces: true, limited_wars: true };
  refreshVision(f);
  const save = (own: object) => coreFixture(f)
    .replace(new RegExp(`("id":${taken.id},"owner":0,"founder":1)`), '$1,"occupied_from":1')
    // The game's own player list follows the map; the setup has one too.
    .replace(/("map":\{.*?"players":\[\{)/s, `$1"provinces":${JSON.stringify(own)},`);
  const province = (cities: number[]) => ({ provinces: [{ id: 0, name: 'Gallia Narbonensis', focus: 'Balanced', cities }], next_id: 1 });
  return {
    game: save({ hand_run: hand, ...province(governed) }),
    // One hand-run city went for good: the fifth joins the governed two, and its place is on offer.
    offer: save({ hand_run: hand.slice(0, 4), ...province([hand[4]!, ...governed].sort((a, b) => a - b)), offer: true }),
    hand, governed, taken: taken.id, near: near.id, far: far.id,
  };
}

const fix = provincesSave();
const select = (page: Page, kind: 'city' | 'unit', id: number) => page.evaluate(({ kind, id }) => (window as unknown as GameWindow).legatum.getState().select({ kind, id }, true), { kind, id });
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat] ?? []; });
const detail = (page: Page, id: number) => page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.cities.find((c) => c.id === id)!.detail!; }, id);
async function shot(page: Page, info: TestInfo, name: string) {
  await page.evaluate(() => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r))));
  await page.waitForTimeout(SHOTS ? 1200 : 0);
  await page.screenshot({ path: SHOTS ? join(SHOTS, `${name}.png`) : info.outputPath(`${name}.png`) });
}
async function endTurn(page: Page, turn: number) {
  await endPlanning(page);
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.busy ? 0 : s.views?.[s.seat]?.turn; }), { timeout: 30_000 }).toBe(turn);
  await dismissInterstitials(page);
}

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  const tag = `${size.width}x${size.height}`;
  test(`a governor builds, asks for a Forge and takes a focus (${tag})`, async ({ page }, info) => {
    test.setTimeout(120_000);
    await page.setViewportSize(size);
    await openGame(page, fix.game, { turn: TURN });
    const prompts = page.getByTestId('province-prompts');

    // Two cities ask; one Iron each is there. A yes puts the Forge ahead of the governor's build, a no is an order too.
    await expect(prompts.getByTestId('forge-ask')).toHaveCount(2);
    await shot(page, info, `forge-${tag}`);
    await prompts.getByRole('button', { name: /^No Forge in/ }).first().click();
    await prompts.getByRole('button', { name: /^No Forge in/ }).first().click();
    await expect(prompts).toHaveCount(0);
    expect((await orders(page)).map((o) => o.type)).toEqual(['DeclineForge', 'DeclineForge']);

    // The Settler's line names the province it would join, or the new one.
    for (const [id, line] of [[fix.near, 'Joins Gallia Narbonensis. Its governor will choose what to build.'], [fix.far, /^Starts a new province, .+\. Its governor/]] as const) {
      await select(page, 'unit', id);
      await expect(page.getByTestId('found-city-joins')).toHaveText(line);
    }
    await shot(page, info, `settler-${tag}`);

    await page.keyboard.press('Escape');
    await endTurn(page, TURN + 1);
    const id = fix.governed[0]!;
    const before = await detail(page, id);
    expect(before.governed).toBe(true);
    await expect(prompts).toHaveCount(0);

    // The province city: its name, who chose the build, a normal build list, and no Automate.
    await select(page, 'city', id);
    const panel = page.locator('.city-panel');
    await expect(panel).toContainText('Gallia Narbonensis');
    await expect(panel).toContainText('The governor chose this: +10% Production.');
    await expect(panel.locator('.production-choose-block')).toBeVisible();
    await expect(panel.getByText('Automate')).toHaveCount(0);
    await shot(page, info, `city-${tag}`);
    await panel.getByTestId('province-focus').getByRole('radio', { name: 'Industry' }).click();
    expect(await orders(page)).toEqual([{ type: 'SetProvinceFocus', province: 0, focus: 'Industry' }]);

    // The Cities screen: your own first, then the province with the same focus.
    await page.keyboard.press('c');
    const cities = page.getByTestId('cities-overview');
    await expect(cities).toContainText('Run by you');
    await expect(cities.getByRole('radio', { name: 'Industry' })).toBeChecked();
    await expect(cities.getByText('Automate')).toHaveCount(0);
    await shot(page, info, `cities-${tag}`);
    await page.keyboard.press('Escape');
    await expect(cities).toHaveCount(0);

    // An occupied city waits for Peace: no build list and no Raze.
    await select(page, 'city', fix.taken);
    await expect(page.getByTestId('occupied-city-card')).toBeVisible();
    await expect(page.getByTestId('city-raze')).toHaveCount(0);
    await shot(page, info, `occupied-${tag}`);
  });

  test(`a lost place is offered to a neighbouring province city (${tag})`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await openGame(page, fix.offer, { turn: TURN });
    const offer = page.getByTestId('run-by-hand-offer');
    // One question at a time: the Forges first.
    await expect(page.getByTestId('forge-ask').first()).toBeVisible();
    await expect(offer).toHaveCount(0);
    for (let n = await page.getByTestId('forge-ask').count(); n > 0; n--) await page.getByRole('button', { name: /^No Forge in/ }).first().click();
    await expect(offer.getByTestId('replacement').first()).toBeVisible();
    // The line about the last answer never covers the card.
    const [card, line] = [await page.getByTestId('province-prompts').boundingBox(), await page.locator('.decision-notice').boundingBox()];
    expect(line!.y).toBeGreaterThanOrEqual(card!.y + card!.height);
    await shot(page, info, `offer-${tag}`);
    await offer.getByRole('button', { name: /^No, / }).click();
    await expect(offer).toHaveCount(0);
    expect(await orders(page)).toContainEqual({ type: 'RunByHand', city: null });
    // The choice stays on the Cities screen.
    await page.keyboard.press('c');
    const cities = page.getByTestId('cities-overview');
    await cities.getByTestId('replacement').first().getByRole('button').click();
    await expect(cities.getByTestId('run-by-hand-chosen')).toContainText('from next turn');
    await shot(page, info, `offer-cities-${tag}`);
  });
}

test.describe('phone', () => {
  const { defaultBrowserType: _, ...phone } = devices['iPhone 13']!;
  for (const width of [390, 320]) {
    test(`the governor's questions, the Cities list and a province city (${width})`, async ({ browser }, info) => {
      const context = await browser.newContext({ ...phone, viewport: { width, height: width === 390 ? 664 : 568 } });
      await context.addInitScript(() => { try { localStorage.setItem('legatum.intro.v1', 'off'); localStorage.setItem('legatum.map-view.v1', '2d'); } catch { /* about:blank */ } });
      const page = await context.newPage();
      await openGame(page, fix.offer, { turn: TURN, phone: true });
      const prompts = page.getByTestId('province-prompts');
      await expect(prompts.getByTestId('forge-ask').first()).toBeVisible();
      await shot(page, info, `phone-forge-${width}`);
      for (let n = await prompts.getByTestId('forge-ask').count(); n > 0; n--) await prompts.getByRole('button', { name: /^No Forge in/ }).first().tap();
      await expect(prompts.getByTestId('replacement').first()).toBeVisible();
      await shot(page, info, `phone-offer-${width}`);
      await prompts.getByRole('button', { name: 'Close until next turn' }).tap();
      await expect(prompts).toHaveCount(0);
      await select(page, 'unit', fix.near);
      await expect(page.getByTestId('found-city-joins')).toHaveText('Joins Gallia Narbonensis. Its governor will choose what to build.');
      await shot(page, info, `phone-settler-${width}`);

      await page.evaluate((id) => { (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true); }, fix.governed[0]!);
      await expect(page.locator('.m-tray')).toBeVisible();
      await shot(page, info, `phone-tray-${width}`);
      await page.getByTestId('city-tray-page').tap();
      await page.getByTestId('city-province').getByRole('radio', { name: 'Food' }).tap();
      expect(await orders(page)).toContainEqual({ type: 'SetProvinceFocus', province: 0, focus: 'Food' });
      await shot(page, info, `phone-city-${width}`);
      await page.keyboard.press('Escape');
      await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); s.select(null); s.set({ citiesOpen: true }); });
      const list = page.getByTestId('empire-list');
      await expect(list.getByTestId('list-replacements')).toBeVisible();
      await expect(list.getByRole('radio', { name: 'Food' })).toBeChecked();
      await list.getByRole('radio', { name: 'Food' }).scrollIntoViewIfNeeded();
      await shot(page, info, `phone-cities-${width}`);
      expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
      await context.close();
    });
  }
});
