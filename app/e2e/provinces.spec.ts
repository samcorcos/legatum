// Provinces (issue #4107) on the real engine: five cities you run, a province whose governor builds, its focus,
// the Settler's preview, the Forge question, the offer of a city to run by hand, and an occupied city.
// PROVINCES_SHOTS=<dir> keeps the pictures.
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { type Page, type TestInfo } from '@playwright/test';
import { fromOffset, tileIndex, within } from '../src/hex';
import { TECHS, TECH_ERA } from '../src/data';
import { coreFixture } from '../src/test/coreFixture';
import { createState, FixtureClient, makeStandardSetup, refreshVision, spawnUnit, blankMap } from '../src/test/fixtureEngine';
import { openGame } from './autosave';
import { expect, test } from './fixtures';
import { dismissInterstitials, endPlanning } from './turnActions';
import type { GameWindow } from './tour/helpers';
import { closePanel, panel as sections } from './sections';

const SHOTS = process.env.PROVINCES_SHOTS;
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
const TURN = 60;
const HAND: [number, number][] = [[3, 4], [3, 9], [3, 14], [9, 4], [8, 14]];
const GOVERNED: [number, number][] = [[14, 6], [14, 11]];
const TAKEN: [number, number] = [28, 9];

/** Rome with five cities of its own, two governed ones (each on Iron, ready for a Forge) and one it occupies. */
function provincesSave(era = 2) {
  const setup = makeStandardSetup('99123', 'Rome', 'Byzantium', 'Ada', 'Rival');
  setup.width = 40; setup.height = 20;
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: i === 0, faction: (['Rome', 'Byzantium'] as const)[i]! }));
  const s = createState(setup);
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  blankMap(s, 'Ocean'); s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let row = 1; row <= 18; row++) for (let col = 1; col <= 38; col++) s.terrain[row * s.width + col] = 'Plains';
  s.resource = s.terrain.map(() => null);
  for (const p of s.players) { p.explored.fill(1); p.gold = 2000; p.techs = TECHS.filter((t) => TECH_ERA[t] <= era); }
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
  // Iron for a Forge in each governed city: governors ask only when it is there.
  f.players[0]!.stock = { Iron: 20 };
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
  refreshVision(f);
  const save = (own: object) => {
    Object.assign(f.players[0]!, { provinces: own });
    return coreFixture(f).replace(new RegExp(`("id":${taken.id},"owner":0,"founder":1)`), '$1,"occupied_from":1');
  };
  const province = (cities: number[]) => ({ provinces: [{ id: 0, name: 'Gallia Narbonensis', focus: 'Balanced', cities }], next_id: 1 });
  const game = save({ hand_run: hand, ...province(governed) });
  // One hand-run city went for good: the fifth joins the governed two, and its place is on offer.
  const offer = save({ hand_run: hand.slice(0, 4), ...province([hand[4]!, ...governed].sort((a, b) => a - b)), offer: true });
  // Border variant: place Byzantium's remembered land 3 tiles east of governed[1] while at War
  // (without Forge Iron or a Fortify mission taking over) so the governor picks Castrum and says why.
  const c1 = f.cities.find((x) => x.id === governed[1]!)!;
  const rivalTile = tileIndex({ q: c1.pos.q + 3, r: c1.pos.r }, f.width, f.height);
  f.owner[rivalTile] = 1;
  f.players[0]!.stock = {};
  refreshVision(f);
  const borderWalls = save({ hand_run: hand, ...province(governed) });
  return {
    game,
    offer,
    borderWalls,
    hand, governed, taken: taken.id, near: near.id, far: far.id,
  };
}

const fix = provincesSave(), industrial = provincesSave(3);
const select = (page: Page, kind: 'city' | 'unit', id: number) => page.evaluate(({ kind, id }) => (window as unknown as GameWindow).legatum.getState().select({ kind, id }, true), { kind, id });
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat] ?? []; });
const detail = (page: Page, id: number) => page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.cities.find((c) => c.id === id)!.detail!; }, id);
async function checkNotice(page: Page) {
  const notice = page.locator('.decision-notice');
  await expect(notice).toBeInViewport({ ratio: 1 });
  const line = (await notice.boundingBox())!;
  for (const selector of ['.pv-prompts', '.lens-legend', '.unit-panel', '.minimap']) {
    const box = (await page.locator(selector).boundingBox())!;
    expect(line.x + line.width <= box.x || line.x >= box.x + box.width ||
      line.y + line.height <= box.y || line.y >= box.y + box.height, `Undo clears ${selector}`).toBe(true);
  }
}
/** Every decision but the governors' questions, so that Return goes to those next. */
const toQuestions = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), view = s.views![s.seat]!;
  s.select(null);
  s.editOrders((list) => [...list, ...view.units.filter((u) => u.owner === view.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id })), { type: 'SetResearch' as const, tech: view.research.available[0]!.tech }]);
});
const answers = async (page: Page) => (await orders(page)).map((o) => o.type).filter((type) => type !== 'SkipUnit' && type !== 'SetResearch');
const opened = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.selection?.kind === 'city' ? s.selection.id : null; });
/** An answer counts only once the question has been up for a moment (`governorAnswer.ts::ASK_PAUSE_MS`). */
const PAUSE = 800;
async function sayNo(page: Page) {
  await page.waitForTimeout(PAUSE);
  await page.getByTestId('forge-ask').getByRole('button', { name: 'No Forge here' }).click();
}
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
    // Two cities ask, with Iron for both. Each is a stop in the Return queue that opens on its build list.
    const ask = page.getByTestId('forge-ask');
    await toQuestions(page);
    await expect(page.getByTestId('turn-action-dock').locator('.cta')).toContainText('Answer governor');
    await shot(page, info, `queue-${tag}`);
    // Tapping Return to run through the queue opens the first and never spends the Iron.
    for (let i = 0; i < 6; i++) await page.keyboard.press('Enter');
    // Nor does going on to hold it on the question's own focused button, for well over the pause.
    await ask.getByRole('button', { name: 'Build Forge' }).focus();
    for (let i = 0; i < 25; i++) { await page.keyboard.down('Enter'); await page.waitForTimeout(40); }
    await page.keyboard.up('Enter');
    expect(await answers(page)).toEqual([]);
    await expect(ask).toBeInViewport({ ratio: 1 });
    expect(await answers(page)).toEqual([]);
    const first = await opened(page);
    await shot(page, info, `forge-focus-${tag}`);
    // Scrolled out of view, the question comes back before Return can answer it.
    await page.locator('[data-game-map]').focus();
    await shot(page, info, `forge-${tag}`);
    await page.locator('.city-panel').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await expect(ask).not.toBeInViewport();
    await page.waitForTimeout(PAUSE);
    await page.keyboard.press('Enter');
    await expect(ask.locator('.prod')).toBeInViewport({ ratio: 1 });
    expect(await answers(page)).toEqual([]);
    // The same from the focused button.
    await ask.getByRole('button', { name: 'Build Forge' }).focus();
    await page.locator('.city-panel').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await expect(ask).not.toBeInViewport();
    await page.waitForTimeout(PAUSE);
    await page.keyboard.press('Enter');
    await expect(ask.locator('.prod')).toBeInViewport({ ratio: 1 });
    expect(await answers(page)).toEqual([]);
    await page.locator('[data-game-map]').focus();
    // After a pause the same key builds it and goes on to the next city; Z takes it back.
    await page.waitForTimeout(PAUSE);
    await page.keyboard.press('Enter');
    await expect.poll(() => opened(page)).not.toBe(first);
    expect(await answers(page)).toEqual(['SetProductionQueue']);
    await expect(ask.locator('.prod')).toBeInViewport({ ratio: 1 });
    await expect(page.locator('.decision-notice')).toBeInViewport({ ratio: 1 });
    await shot(page, info, `one-answer-${tag}`);
    await page.keyboard.press('z');
    expect(await answers(page)).toEqual([]);
    // The city taken back is a stop again. A double click low on Build answers once, though its Buy may land under it.
    await page.waitForTimeout(PAUSE);
    const row = (await ask.locator('.prod').boundingBox())!;
    await expect(ask.getByRole('button', { name: /^Buy Forge/ })).toBeEnabled();
    await page.mouse.dblclick(row.x + 60, row.y + row.height - 3);
    await expect.poll(() => opened(page)).toBe(first);
    expect(await answers(page)).toEqual(['SetProductionQueue']);
    await page.keyboard.press('z');
    expect(await answers(page)).toEqual([]);
    // A no moves on too.
    await page.waitForTimeout(PAUSE);
    await sayNo(page);
    await expect.poll(() => opened(page)).not.toBe(first);
    await sayNo(page);
    await expect(ask).toHaveCount(0);
    expect(await answers(page)).toEqual(['DeclineForge', 'DeclineForge']);
    await expect(page.getByTestId('turn-action-dock').locator('.cta')).toContainText('End turn');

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
    await expect(ask).toHaveCount(0);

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

    // The Cities section: your own first, then the province with the same focus.
    await page.keyboard.press('c');
    const cities = sections(page);
    await expect(cities).toContainText('Run by you');
    await cities.getByRole('button', { name: /^Industry first/ }).click();
    await expect(cities.getByRole('radio', { name: 'Industry' })).toBeChecked();
    await expect(cities.getByText('Automate')).toHaveCount(0);
    await shot(page, info, `cities-${tag}`);
    await closePanel(page);

    // An occupied city waits for Peace: no build list, but it can be razed.
    await select(page, 'city', fix.taken);
    await expect(page.getByTestId('occupied-city-card')).toBeVisible();
    await expect(page.getByTestId('city-raze')).toBeVisible();
    await shot(page, info, `occupied-${tag}`);
  });

  test(`from the Industrial era a city you run joins a province and comes back (${tag})`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await openGame(page, industrial.game, { turn: TURN });
    const asks = page.getByRole('button', { name: /^No Forge in/ });
    for (let n = await page.getByTestId('forge-ask').count(); n > 0; n--) await asks.first().click();
    const id = industrial.hand[3]!, panel = page.locator('.city-panel');
    // A city too far from the province names the new one it would start, inside the panel.
    await select(page, 'city', industrial.hand[2]!);
    const join = panel.getByTestId('join-province');
    await expect(join).toContainText('Start a new province, ');
    for (const name of [null, 'Lower Rhenish–Westphalian Circle']) {
      if (name) await join.evaluate((el, n) => { el.textContent = `Start a new province, ${n}`; }, name);
      expect(await join.evaluate((el) => el.scrollWidth <= el.clientWidth && el.getBoundingClientRect().right <= el.parentElement!.getBoundingClientRect().right + 1)).toBe(true);
      await shot(page, info, `${name ? 'long-name' : 'new-province'}-${tag}`);
    }
    await select(page, 'city', id);
    await expect(panel.getByTestId('city-give')).toContainText('Join Gallia Narbonensis');
    await shot(page, info, `give-${tag}`);
    await panel.getByTestId('join-province').click();
    await expect(panel.getByTestId('city-runner-chosen')).toBeVisible();
    expect(await orders(page)).toContainEqual({ type: 'JoinProvince', city: id });
    await shot(page, info, `given-${tag}`);
    // Its place is free for a province city in the same turn. Keeping the first city, from its panel or the turn's list, undoes both.
    const other = industrial.governed[1]!, moves = async () => (await orders(page)).filter((o) => o.type === 'JoinProvince' || o.type === 'RunByHand');
    const both = [{ type: 'JoinProvince', city: id }, { type: 'RunByHand', city: other }], notice = page.locator('.decision-notice');
    await select(page, 'city', other);
    await shot(page, info, `swap-${tag}`);
    await panel.getByTestId('run-city-yourself').click();
    expect(await moves()).toEqual(both);
    await select(page, 'city', id);
    await panel.getByTestId('city-runner-chosen').getByRole('button', { name: 'Undo' }).click();
    expect(await moves()).toEqual([]);
    await expect(notice).toContainText('stays in its province.');
    await expect(notice).toBeInViewport({ ratio: 1 });
    await shot(page, info, `swap-undone-${tag}`);
    await page.keyboard.press('z');
    expect(await moves()).toEqual(both);
    await page.keyboard.press('Escape');
    await page.getByText(/^Turn details/).click();
    await page.getByRole('button', { name: /Pending orders/ }).click();
    await page.getByRole('button', { name: /^Cancel .*: join a province$/ }).click();
    expect(await moves()).toEqual([]);
    await expect(notice).toContainText('stays in its province.');
    await shot(page, info, `swap-cancelled-${tag}`);
    await select(page, 'city', id);
    await panel.getByTestId('join-province').click();
    await page.keyboard.press('Escape');
    await endTurn(page, TURN + 1);
    expect((await detail(page, id)).province).toBe(0);
    await select(page, 'city', id);
    await expect(panel.getByTestId('run-city-yourself')).toBeVisible();
    await shot(page, info, `take-back-${tag}`);
    await panel.getByTestId('run-city-yourself').click();
    expect(await orders(page)).toContainEqual({ type: 'RunByHand', city: id });
    await page.keyboard.press('Escape');
    await endTurn(page, TURN + 2);
    expect((await detail(page, id)).province).toBeUndefined();
  });

  test(`a lost place is offered to a neighbouring province city (${tag})`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await openGame(page, fix.offer, { turn: TURN });
    const offer = page.getByTestId('run-by-hand-offer');
    // One question at a time: the Forges first.
    await toQuestions(page);
    await expect(offer).toHaveCount(0);
    await page.keyboard.press('Enter');
    for (let n = 0; n < 6 && await page.getByTestId('forge-ask').count(); n++) await sayNo(page);
    await expect(offer.getByTestId('replacement').first()).toBeVisible();
    await select(page, 'unit', fix.near);
    await checkNotice(page);
    await shot(page, info, `offer-${tag}`);
    await offer.getByRole('button', { name: /^No, / }).click();
    await expect(offer).toHaveCount(0);
    expect(await orders(page)).toContainEqual({ type: 'RunByHand', city: null });
    // The choice stays in the Cities section.
    await page.keyboard.press('c');
    const cities = sections(page);
    await cities.getByText('You can run one more city yourself').click();
    await cities.getByTestId('replacement').first().getByRole('button').click();
    await expect(cities.getByTestId('run-by-hand-chosen')).toContainText('from next turn');
    await shot(page, info, `offer-cities-${tag}`);
  });

  test(`a border province city builds Walls and says why (${tag})`, async ({ page }, info) => {
    await page.setViewportSize(size);
    await openGame(page, fix.borderWalls, { turn: TURN });
    await endTurn(page, TURN + 1);
    await select(page, 'city', fix.governed[1]!);
    const panel = page.locator('.city-panel');
    await expect(panel.getByTestId('now-governed')).toContainText('The governor chose this: +10% Production.');
    await expect(panel.getByTestId('now-governed-reason')).toContainText('Castrum: Byzantium’s land is within 4 tiles.');
    await shot(page, info, `border-walls-${tag}`);
  });
}
