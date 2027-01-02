// Mission trees (#3430) at the four window sizes: the whole tree is there, a mission is begun in a city chosen on the
// map, a rival's tree is read only, and the turn can still end. No mission's name is written here: the engine owns them.
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import type { MissionTreeText } from '../src/missions/catalog';
import type { Event, Order, PlayerView } from '../src/types';
import { initSync, mission_trees } from '../src/wasm-pkg/legatum.js';
import { expect, test } from './fixtures';
import { readSaveFile } from './autosave';
import { active, key, LATE, missionSave, openMissionGame } from './missionSave';
import { hexPoint, posOf } from './tour/helpers';

const orders = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as { legatum: { getState(): { orders: Order[][]; seat: number } } }).legatum.getState();
  return (s.orders[s.seat] ?? []).filter((o) => o.type === 'PursueMission');
});
const sideways = (page: Page) => page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
/** Nothing in the tree is cut off: every name shows whole, and no node leaves the window. */
const cut = (page: Page) => page.locator('.ms-node').evaluateAll((nodes) => nodes.filter((n) => {
  const r = n.getBoundingClientRect(), b = n.querySelector('b')!;
  return r.left < 0 || r.right > innerWidth || b.scrollWidth > b.clientWidth + 1;
}).map((n) => n.textContent));

test('choosing a city in one game never holds the map in the next', async ({ page }) => {
  const swap = (save: string) => page.evaluate(async (save) => {
    await (window as unknown as { legatum: { getState(): { loadSave(s: unknown): Promise<void> } } }).legatum.getState().loadSave(JSON.parse(save));
  }, save);
  await openMissionGame(page);
  const choose = async () => {
    await page.getByTestId('open-missions').click();
    await page.getByTestId('mission-3-2').click();
    await page.getByTestId('mission-choose').click();
    await expect(page.getByTestId('mission-picker')).toBeVisible();
  };
  await choose();
  const id = Number(await page.locator('.ms-cities button').first().getAttribute('data-city'));
  // Another missions game does not open already choosing.
  await swap(missionSave());
  await expect(page.getByTestId('open-missions')).toBeVisible();
  await expect(page.getByTestId('mission-picker')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await choose();
  // In a save with no missions begun, the tree stays available and the map is free.
  await swap(readSaveFile('p892-race-panel-t203.current.legatum.gz'));
  await expect(page.getByTestId('open-missions')).toBeVisible();
  await expect(page.getByTestId('mission-picker')).toHaveCount(0);
  await page.keyboard.press('Escape');
  await page.evaluate((id) => {
    const s = (window as unknown as { legatum: { getState(): { views: { cities: { id: number; pos: object }[] }[]; seat: number; select(x: null): void; jumpTo(p: object): void } } }).legatum.getState();
    s.select(null);
    s.jumpTo(s.views[s.seat]!.cities.find((c) => c.id === id)!.pos);
  }, id);
  const at = await hexPoint(page, await posOf(page, 'city', id));
  const selected = () => page.evaluate(() => (window as unknown as { legatum: { getState(): { selection: object | null } } }).legatum.getState().selection);
  expect(await selected()).toBeNull();
  await page.mouse.click(at.x, at.y);
  expect(await selected()).not.toBeNull();
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`desktop ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('plan on the tree, begin in a city, read a rival’s tree', async ({ page }) => {
    await openMissionGame(page);
    await page.getByTestId('open-missions').click();
    await expect(page.locator('.ms-node')).toHaveCount(16);
    expect(await cut(page)).toEqual([]);
    // The bar is one row: the mission under way by name, one button for those that can begin, and the finish.
    expect((await page.getByTestId('mission-todo').boundingBox())!.height).toBeLessThan(60);
    await expect(page.getByTestId('mission-todo').getByRole('button')).toHaveCount(3);
    await expect(page.getByTestId('mission-todo-ready')).toHaveText(/^\d missions can begin$/);
    // It opens on a mission you can begin, whole.
    await expect(page.getByTestId('mission-3-2')).toHaveAttribute('aria-pressed', 'true');
    await expect(page.getByTestId('mission-3-2')).toBeInViewport({ ratio: 1 });
    // Under way: stopping is one labelled button, and can be taken back.
    await page.getByTestId('mission-2-2').click();
    await page.getByTestId('mission-stop').click();
    expect(await orders(page)).toMatchObject([{ chapter: 2, route: 2, city: null }]);
    await page.getByTestId('mission-cancel').click();
    expect(await orders(page)).toEqual([]);
    // What to do shows without scrolling the card, in a short window too.
    await expect(page.getByTestId('mission-card').locator('.ms-deeds li').first()).toBeInViewport({ ratio: 1 });
    // Open: one click on a city over the map gives it the mission, and the sidebar shows it under way.
    await page.getByTestId('mission-3-2').click();
    await page.getByTestId('mission-choose').click();
    await expect(page.getByTestId('mission-picker')).toBeVisible();
    await page.locator('.ms-cities button[aria-disabled="false"]').first().click();
    expect(await orders(page)).toMatchObject([{ chapter: 3, route: 2 }]);
    await expect(page.getByTestId('mission-picker')).toHaveCount(0);
    await page.getByTestId('side-mission-3-2').click();
    await expect(page.getByTestId('mission-3-2')).toHaveAttribute('data-state', 'active');
    await page.getByTestId('mission-cancel').click();
    expect(await orders(page)).toEqual([]);
    // The city itself, clicked on the map, takes the mission just as its row does.
    await page.getByTestId('mission-choose').click();
    const id = Number(await page.locator('.ms-cities button[aria-disabled="false"]').first().getAttribute('data-city'));
    const at = await hexPoint(page, await posOf(page, 'city', id));
    await page.mouse.click(at.x, at.y);
    await expect(page.getByTestId('mission-picker')).toHaveCount(0);
    expect(await orders(page)).toMatchObject([{ chapter: 3, route: 2, city: id }]);
    await page.getByTestId('side-mission-3-2').click();
    await page.getByTestId('mission-cancel').click();
    // Going to a city from the search or an answer is not a choice: it opens, and nothing begins.
    await page.getByTestId('mission-choose').click();
    await expect(page.getByTestId('mission-picker')).toBeVisible();
    await page.evaluate((id) => (window as unknown as { legatum: { getState(): { select(s: object, jump: boolean): void } } }).legatum.getState().select({ kind: 'city', id }, true), id);
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(page.getByTestId('mission-picker')).toHaveCount(0);
    expect(await orders(page)).toEqual([]);
    // An open city hides the missions card.
    await page.keyboard.press('Escape');
    await page.getByTestId('open-missions').click();
    // A rival's tree has no button to act with.
    await page.getByTestId('mission-owner-2').click();
    await expect(page.getByTestId('mission-2-1')).toBeVisible();
    await expect(page.getByTestId('mission-choose')).toHaveCount(0);
    await page.getByTestId('missions-tab-ledger').click();
    await expect(page.getByRole('heading', { name: 'Score ledger' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.locator('.seatbar .cta')).toBeEnabled();
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1280, height: 720 }, { width: 1440, height: 900 }]) {
  test(`mission card keeps first deed in view and places history cleanly at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await openMissionGame(page);
    await page.getByTestId('open-missions').click();
    await page.getByTestId('mission-2-2').click();
    const layout = await page.getByTestId('mission-card').evaluate((card) => {
      const body = card.querySelector('.ms-card-body')!.getBoundingClientRect();
      const deed = card.querySelector('.ms-deeds li')!.getBoundingClientRect();
      const deeds = card.querySelector('.ms-deeds')!.getBoundingClientRect();
      const history = card.querySelector('.ms-history')!;
      const historyRect = history.getBoundingClientRect();
      const prize = card.querySelector('.ms-prize')?.getBoundingClientRect() ?? null;
      const style = getComputedStyle(history);
      return {
        deedInBody: deed.top >= body.top - 1 && deed.bottom <= body.bottom + 1,
        historyBelowDeeds: historyRect.top >= deeds.bottom - 1,
        historyAbovePrize: prize ? historyRect.bottom <= prize.top + 1 : true,
        borderLeftWidth: style.borderLeftWidth,
        borderTopWidth: style.borderTopWidth,
      };
    });
    expect(layout.deedInBody).toBe(true);
    if (size.height < 900) {
      expect(layout.historyBelowDeeds).toBe(true);
      expect(layout.borderLeftWidth).toBe('0px');
      expect(layout.borderTopWidth).toBe('1px');
    } else {
      expect(layout.historyAbovePrize).toBe(true);
      expect(layout.borderLeftWidth).toBe('2px');
      expect(layout.borderTopWidth).toBe('0px');
    }
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/card-${size.width}x${size.height}.png` });
  });
}

// A player once built in the wrong city for 20 turns: Show city moved the map and left another city's panel open (#4029).
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) for (const reducedMotion of ['no-preference', 'reduce'] as const) test.describe(`Show city ${size.width}x${size.height} ${reducedMotion}`, () => {
  test.use({ viewport: size, reducedMotion });
  test('opens the mission’s city, whichever was open before, and picks it out on the map', async ({ page }) => {
    await openMissionGame(page);
    const selected = () => page.evaluate(() => (window as unknown as { legatum: { getState(): { selection: object | null } } }).legatum.getState().selection);
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: object, jump: boolean): void } } }).legatum.getState().select({ kind: 'city', id: 28 }, true));
    expect(await selected()).toEqual({ kind: 'city', id: 28 });
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { set(x: object): void } } }).legatum.getState().set({ vpExpanded: true }));
    await page.getByTestId('missions-tab-missions').click();
    await page.getByTestId('mission-2-2').click();
    await page.getByTestId('mission-show').click();
    expect(await selected()).toEqual({ kind: 'city', id: 35 });
    await expect(page.locator('.ms-node')).toHaveCount(0);
    const at = await hexPoint(page, await posOf(page, 'city', 35));
    expect(at.x).toBeGreaterThan(0);
    expect(at.x).toBeLessThan(size.width);
    await expect(page.getByTestId('city-mission').first()).toBeInViewport();
    if (process.env.SHOTS) for (const ms of [500, 1000, 1500, 2000, 3200]) {
      await page.waitForTimeout(ms === 500 ? 300 : 350);
      await page.screenshot({ path: `${process.env.SHOTS}/show-city-${size.width}-${reducedMotion}-${ms}.png` });
    }
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`Switzerland’s tree ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('leads to its finish, shows its prizes, and the arrow keys walk it', async ({ page }) => {
    await openMissionGame(page, { faction: 'Switzerland' });
    await page.getByTestId('open-missions').click();
    await expect(page.locator('.ms-node')).toHaveCount(16);
    // A prize shows only while it can still be won: this save has done five missions.
    await expect(page.locator('.ms-chip .ms-prize-art')).toHaveCount(11);
    expect(await cut(page)).toEqual([]);
    // The bar goes to the last mission of all, however far down it is.
    await page.getByTestId('mission-todo').locator('.ms-goal').click();
    const finish = page.getByTestId('mission-8-2'), partner = page.getByTestId('mission-8-1');
    await expect(finish).toBeInViewport({ ratio: 0.9 });
    await expect(finish).toHaveAttribute('aria-pressed', 'true');
    // It stands alone, centred and largest, under its partner.
    const [f, p, tree] = await Promise.all([finish, partner, page.locator('.ms-row.last')].map(async (l) => (await l.boundingBox())!));
    expect(f!.y).toBeGreaterThan(p!.y + p!.height);
    expect(f!.width).toBeGreaterThan(p!.width);
    expect(Math.abs(f!.x + f!.width / 2 - (tree!.x + tree!.width / 2))).toBeLessThan(3);
    await page.getByTestId('mission-7-1').click();
    await expect(page.getByTestId('mission-prize')).toBeVisible();
    await page.keyboard.press('ArrowDown');
    await expect(page.getByTestId('mission-8-1')).toBeFocused();
    await page.keyboard.press('ArrowDown');
    await expect(finish).toBeFocused();
    await page.keyboard.press('ArrowUp');
    await expect(partner).toBeFocused();
  });
});

/** The mission with the longest history of all, and its people. */
function longest() {
  initSync({ module: readFileSync(fileURLToPath(new URL('../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
  const trees = JSON.parse(mission_trees()) as MissionTreeText[];
  return trees.flatMap((t) => t.missions.map((text) => ({ faction: t.faction, text }))).reduce((a, b) => (b.text.history.length > a.text.history.length ? b : a));
}
/** Hand the game a turn in which you completed this mission. */
const complete = (page: Page, text: MissionTreeText['missions'][number]) => page.evaluate((text) => {
  const s = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[]; select(x: null): void; set(x: object): void } } }).legatum.getState();
  const v = s.views[s.seat]!, { name: _, rule: __, ...prize } = text.prize;
  const scored = v.missions?.find((m) => m.player === v.me && m.chapter === text.chapter && m.route === text.route);
  const city = v.cities.find((c) => c.id === scored?.city) ?? v.cities.find((c) => c.owner === v.me)!;
  const done = { type: 'MissionCompleted', player: v.me, chapter: text.chapter, route: text.route, city: city.id, name: city.name, vp: text.vp, prize } as unknown as Event;
  s.select(null);
  s.set({ report: { turn: v.turn - 1, hash: '', events: s.views.map((_v, i) => (i === s.seat ? [done] : [])), lines: s.views.map(() => []) }, alarmSeen: [], alarmStep: {}, reportOpen: false });
}, text);
// The prize row once pushed Continue out of a short window, with nothing to say that the screen scrolls.
for (const size of [{ width: 1000, height: 600 }, { width: 1000, height: 700 }, { width: 1440, height: 900 }]) test.describe(`mission completed ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, reducedMotion: 'reduce' });
  test('a Research Lab points to the later mission and its population limit', async ({ page }) => {
    initSync({ module: readFileSync(fileURLToPath(new URL('../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    const tree = (JSON.parse(mission_trees()) as MissionTreeText[]).find((t) => t.faction === 'Mongols')!;
    // This award combines a four-line hint with six lines of history on a short desktop.
    await openMissionGame(page, { faction: 'Mongols', missions: { [key(6, 1)]: { city: 31, city_name: 'Zürich', started: 195, base_population: 5, done: 202, scoring: true, counts: [] } } });
    await complete(page, tree.missions[key(6, 1) - 1]!);
    const prize = page.getByTestId('mission-prize');
    await expect(prize).toContainText(tree.missions[key(8, 1) - 1]!.name);
    await expect(prize).toContainText('population 12 or less');
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect(prize).toBeInViewport({ ratio: 1 });
    await expect(page.getByTestId('vp-takeover').getByRole('button', { name: /^Continue/ })).toBeInViewport({ ratio: 1 });
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/long-${size.width}-${size.height}.png` });
  });
  test('Continue is inside the window with the longest history', async ({ page }) => {
    test.setTimeout(90_000);
    const { faction, text } = longest();
    await openMissionGame(page, { faction });
    await complete(page, text);
    await expect(page.getByTestId('mission-prize')).toContainText(text.prize.name);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const go = page.getByTestId('vp-takeover').getByRole('button', { name: /^Continue/ });
    await expect(go).toBeInViewport({ ratio: 1 });
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`refused ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('a third mission the game refuses fits beside two under way, in red with Cancel (#5197)', async ({ page }) => {
    await openMissionGame(page, { missions: { ...LATE, [key(3, 1)]: active(28, 'Bern', 2, [0, 0, 0]) } });
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { views: { cities: { id: number; owner: number }[] }[]; seat: number; editOrders(f: (o: Order[]) => Order[]): void } } }).legatum.getState();
      const city = s.views[s.seat]!.cities.find((c) => c.owner === s.seat && c.id !== 35 && c.id !== 28)!.id;
      s.editOrders((o) => [...o, { type: 'PursueMission', chapter: 3, route: 2, city }]);
    });
    const list = page.getByTestId('sidebar-missions'), row = page.getByTestId('side-mission-refused-3-2'), cancel = row.getByRole('button', { name: /^Cancel/ });
    await expect(row).toContainText('Can’t begin in');
    await expect(list.locator('.ms-side-row')).toHaveCount(3);
    await expect(list.locator('.ms-pips')).toHaveCount(2);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/refused-list-${size.width}.png` });
    await expect(list).toBeInViewport({ ratio: 1 });
    expect(await row.evaluate((el) => [...el.querySelectorAll('*'), el].every((x) => x.scrollWidth <= x.clientWidth + 1 || getComputedStyle(x).display === 'inline'))).toBe(true);
    await row.locator('.ms-side-row').click();
    await expect(page.getByTestId('mission-refused')).toBeInViewport({ ratio: 1 });
    await expect(page.getByTestId('mission-3-2')).toContainText('Can’t begin');
    expect((await page.getByTestId('mission-todo').boundingBox())!.height).toBeLessThan(60);
    expect(await cut(page)).toEqual([]);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/refused-card-${size.width}.png` });
    // The city it was ordered in says so too, and is not shown as its host (#5240).
    await page.keyboard.press('Escape');
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { orders: Order[][]; seat: number; select(x: object): void } } }).legatum.getState();
      s.select({ kind: 'city', id: (s.orders[s.seat]!.find((o) => o.type === 'PursueMission') as { city: number }).city });
    });
    const inCity = page.locator('.city-panel').getByTestId('side-mission-refused-3-2');
    await expect(inCity).toContainText('Can’t begin in');
    await expect(inCity.getByRole('button', { name: /^Cancel/ })).toBeInViewport({ ratio: 1 });
    await expect(page.locator('.city-panel').getByTestId('city-mission')).toHaveCount(0);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/refused-city-${size.width}.png` });
    await page.keyboard.press('Escape');
    await cancel.click();
    expect(await orders(page)).toEqual([]);
    await expect(row).toHaveCount(0);
  });

  test('the refusal and its Cancel show in the Empire view’s Overview', async ({ page }) => {
    await openMissionGame(page, { missions: { ...LATE, [key(3, 1)]: active(28, 'Bern', 2, [0, 0, 0]) } }, '/?client=wasm');
    await page.getByTestId('cities-button').click();
    await page.locator('.ep-nav > [data-section="Overview"]').click();
    // No mission can begin, so nothing but the refusal keeps the list there in a short window.
    await page.evaluate(() => {
      const g = (window as unknown as { legatum: { getState(): { views: PlayerView[]; seat: number; editOrders(f: (o: Order[]) => Order[]): void }; setState(x: object): void } }).legatum, s = g.getState();
      g.setState({ views: s.views.map((v, i) => (i !== s.seat ? v : { ...v, missions: v.missions!.map((m) => (m.status === 'available' ? { ...m, status: 'locked', cities: [] } : m)) })) });
      s.editOrders((o) => [...o, { type: 'PursueMission', chapter: 3, route: 2, city: s.views[s.seat]!.cities.find((c) => c.owner === s.seat && c.id !== 35 && c.id !== 28)!.id }]);
    });
    const row = page.locator('.ep-body').getByTestId('side-mission-refused-3-2');
    await expect(row).toContainText('Can’t begin in');
    await row.scrollIntoViewIfNeeded();
    await expect(row.getByRole('button', { name: /^Cancel/ })).toBeInViewport({ ratio: 1 });
    expect(await page.locator('.ep-body').evaluate((b) => b.scrollWidth - b.clientWidth)).toBe(0);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/refused-overview-${size.width}.png` });
    await row.getByRole('button', { name: /^Cancel/ }).click();
    await expect(row).toHaveCount(0);
  });
});

// An Age whose own pair is locked shows the pair before (#5237). The save stands in the sixth Age, so that pair is the fourth.
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`Age card ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, reducedMotion: 'reduce' });
  for (const [name, missions, opens] of [['both', {}, 'mission-4-1'], ['one', { [key(4, 1)]: active(35, 'Basel', 2, []) }, 'mission-4-2']] as const) test(`the pair before, ${name} to begin, fits the window`, async ({ page }) => {
    test.setTimeout(90_000);
    initSync({ module: readFileSync(fileURLToPath(new URL('../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    // The people with the most words on the card.
    const pair = (t: MissionTreeText) => t.missions.filter((m) => m.chapter === 4), words = (t: MissionTreeText) => pair(t).reduce((n, m) => n + m.name.length, 0);
    const tree = (JSON.parse(mission_trees()) as MissionTreeText[]).reduce((a, b) => (words(b) > words(a) ? b : a));
    await openMissionGame(page, { faction: tree.faction, missions });
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[]; select(x: null): void; set(x: object): void } } }).legatum.getState();
      const began = { type: 'AgeBegan', era: 6, first: 1 } as Event;
      s.select(null);
      s.set({ report: { turn: s.views[s.seat]!.turn - 1, hash: '', events: s.views.map((_v, i) => (i === s.seat ? [began] : [])), lines: s.views.map(() => []) }, alarmSeen: [], alarmStep: {}, reportOpen: false });
    });
    const card = page.getByTestId('chapter-takeover'), go = card.locator('[data-primary-action]');
    await expect(card.locator('h2')).toHaveText(name === 'both' ? 'These two missions can begin' : 'One of these missions can begin');
    for (const m of pair(tree)) await expect(card.locator('li', { hasText: m.name })).toBeVisible();
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    await expect(go).toBeInViewport({ ratio: 1 });
    await expect(card.locator('h2')).toBeInViewport({ ratio: 1 });
    if (process.env.SHOTS) {
      await expect.poll(() => card.locator('img').evaluateAll((all) => all.every((i) => (i as HTMLImageElement).complete))).toBe(true);
      await page.screenshot({ path: `${process.env.SHOTS}/age-${name}-${size.width}.png` });
    }
    await page.keyboard.press('Enter');
    await expect(card).toHaveCount(0);
    await expect(page.getByTestId(opens)).toHaveAttribute('aria-pressed', 'true');
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`notice ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('the Undo notice covers no leader’s portrait, whatever it says', async ({ page }) => {
    test.setTimeout(90_000);
    await openMissionGame(page);
    const clear = async () => {
      const [notice, ribbon] = await Promise.all([page.locator('.decision-notice'), page.locator('.leader-ribbon')].map(async (l) => (await l.boundingBox())!));
      expect(notice!.y >= ribbon!.y + ribbon!.height || notice!.x >= ribbon!.x + ribbon!.width || notice!.x + notice!.width <= ribbon!.x).toBe(true);
    };
    await page.getByTestId('open-missions').click();
    await page.getByTestId('mission-3-2').click();
    await page.getByTestId('mission-choose').click();
    await page.locator('.ms-cities button[aria-disabled="false"]').first().click();
    await expect(page.locator('.decision-notice')).toContainText(/ (takes|works) on “/);
    await clear();
    // Online the host can refuse it a moment later: the same notice then says so, with Undo (#5240).
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { orders: Order[][]; seat: number; set(x: object): void } } }).legatum.getState(), index = s.orders[s.seat]!.findIndex((o) => o.type === 'PursueMission');
      s.set({ errors: s.orders.map((_, i) => (i === s.seat ? [{ index, message: 'Two missions are already under way. Stop one of them first' }] : [])) });
    });
    await expect(page.locator('.decision-notice.bad')).toContainText(/Can’t begin “.+” in .+\. Two missions/);
    await expect(page.locator('.decision-notice').getByRole('button', { name: 'Undo' })).toBeInViewport({ ratio: 1 });
    await clear();
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/refused-notice-${size.width}.png` });
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { orders: Order[][]; seat: number; set(x: object): void } } }).legatum.getState();
      s.set({ notice: { id: 9001, text: 'Peace from Switzerland declined', seat: s.seat, before: s.orders[s.seat], after: s.orders[s.seat] } });
    });
    await expect(page.locator('.decision-notice')).toContainText('declined');
    await clear();
  });
});

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`totals ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  test('growth counts the city’s population, and the Royal Tomb its turns', async ({ page }) => {
    initSync({ module: readFileSync(fileURLToPath(new URL('../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    const egypt = (JSON.parse(mission_trees()) as MissionTreeText[]).find((t) => t.faction === 'Egypt')!;
    const tomb = egypt.missions.find((m) => m.great_deed !== undefined)!, grow = egypt.missions.find((m) => m.grow !== undefined && m !== tomb)!;
    await openMissionGame(page, { faction: 'Egypt', missions: { [key(grow.chapter, grow.route)]: active(35, 'Basel', 90, [0, 0, 0]), [key(tomb.chapter, tomb.route)]: active(28, 'Bern', 90, [0, 0, 0]) } });
    await page.getByTestId('open-missions').click();
    for (const [m, deed, count] of [[grow, grow.grow!, /^\d+ of 9\d population$/], [tomb, tomb.great_deed!, /^0\/15$/]] as const) {
      await page.getByTestId(`mission-${m.chapter}-${m.route}`).click();
      const row = page.locator('.ms-deeds li').nth(deed), number = row.locator('.ms-count');
      await expect(number).toHaveText(count);
      await number.scrollIntoViewIfNeeded();
      await expect(number).toBeInViewport({ ratio: 1 });
      expect(await row.evaluate((li) => li.scrollWidth - li.clientWidth)).toBeLessThanOrEqual(0);
      expect(await sideways(page)).toBeLessThanOrEqual(0);
      if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/${m === grow ? 'grow' : 'tomb'}-${size.width}.png` });
    }
  });
  test('Drive out your hireling fills its hold progress bar as turns pass (#5390)', async ({ page }) => {
    initSync({ module: readFileSync(fileURLToPath(new URL('../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    const byz = (JSON.parse(mission_trees()) as MissionTreeText[]).find((t) => t.faction === 'Byzantium')!;
    const hold = byz.missions.find((m) => m.name === 'Drive out your hireling')!;
    await openMissionGame(page, {
      faction: 'Byzantium',
      missions: {
        [key(hold.chapter, hold.route)]: {
          ...active(35, 'Basel', 2, [150, 0]),
          targets: [{ city: 2, name: 'Delhi', owner: 2, taken: 201 }],
        },
      },
    });
    const sideRow = page.getByTestId(`side-mission-${hold.chapter}-${hold.route}`);
    await expect(sideRow).toBeVisible();
    const sideWidth = await sideRow.locator('.ms-pips em').nth(hold.take!).evaluate((el) => parseFloat((el as HTMLElement).style.width));
    expect(sideWidth).toBeCloseTo(200 / 3, 1);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/hold-sidebar-${size.width}.png` });
    await sideRow.click();
    const treeNode = page.getByTestId(`mission-${hold.chapter}-${hold.route}`);
    const treeWidth = await treeNode.locator('.ms-pips em').nth(hold.take!).evaluate((el) => parseFloat((el as HTMLElement).style.width));
    expect(treeWidth).toBeCloseTo(200 / 3, 1);
    const row = page.locator('.ms-deeds li').nth(hold.take!);
    const number = row.locator('.ms-count');
    await expect(number).toHaveText('2/3 turns');
    const cardWidth = await row.locator('.ms-bar i').evaluate((el) => parseFloat((el as HTMLElement).style.width));
    expect(cardWidth).toBeCloseTo(200 / 3, 1);
    await expect(page.getByTestId('mission-target-2')).toContainText('Held for 2 of 3 turns');
    await number.scrollIntoViewIfNeeded();
    await expect(number).toBeInViewport({ ratio: 1 });
    expect(await row.evaluate((li) => li.scrollWidth - li.clientWidth)).toBeLessThanOrEqual(0);
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/hold-card-${size.width}.png` });
  });
});

// Before it begins a mission shows the cities it would name now; from then on they stay (#4507).
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`the cities a mission names ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, reducedMotion: 'reduce' });
  test('follow the game until it begins, and a cancelled one says why', async ({ page }) => {
    const shot = async (name: string) => { if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/${name}-${size.width}.png` }); };
    await openMissionGame(page);
    const slot = await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[] } } }).legatum.getState(), v = s.views[s.seat]!;
      const m = v.missions!.find((x) => x.player === v.me && x.status === 'available' && x.cities?.some((c) => !c.blocker && c.targets?.length))!;
      return { chapter: m.chapter, route: m.route };
    });
    const at = `${slot.chapter}-${slot.route}`;
    await page.getByTestId('open-missions').click();
    await page.getByTestId(`mission-${at}`).click();
    const names = page.getByTestId('mission-targets').locator('b');
    await expect(page.getByTestId('mission-provisional')).toBeVisible();
    const shown = await names.allTextContents();
    expect(shown.length).toBeGreaterThan(0);
    await page.getByTestId('mission-provisional').scrollIntoViewIfNeeded();
    await shot('before');
    await page.getByTestId('mission-choose').click();
    await expect(page.getByTestId('mission-names')).toContainText(shown[0]!);
    await shot('picker');
    await page.locator('.ms-cities button[aria-disabled="false"]').first().click();
    await page.getByTestId(`side-mission-${at}`).click();
    await expect(page.getByTestId('mission-provisional')).toHaveCount(0);
    expect(await names.allTextContents()).toEqual(shown);
    await page.getByTestId('mission-targets').scrollIntoViewIfNeeded();
    await shot('after');
    await page.keyboard.press('Escape');
    // The notice of the order just given would cover the card.
    await expect(page.getByText(/works on “/)).toHaveCount(0, { timeout: 20_000 });
    await page.evaluate(({ slot, name }) => {
      const s = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[]; select(x: null): void; set(x: object): void } } }).legatum.getState(), v = s.views[s.seat]!;
      const over = { type: 'MissionCancelled', player: v.me, ...slot, lost: [[name, 'gone']] } as unknown as Event;
      s.select(null);
      s.set({ report: { turn: v.turn - 1, hash: '', events: s.views.map((_v, i) => (i === s.seat ? [over] : [])), lines: s.views.map(() => []) }, alarmSeen: [], alarmStep: {}, reportOpen: false });
    }, { slot, name: shown[0]! });
    await expect(page.getByText('A mission was cancelled').first()).toBeVisible();
    await expect(page.getByText(`${shown[0]!} was destroyed`).first()).toBeVisible();
    await shot('cancelled');
  });
});

// A mission that asks a rival for a payment names whom and how much, before and after it begins (#4507).
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`a payment a mission asks for ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, reducedMotion: 'reduce' });
  // With its stores empty Byzantium lacks a resource, and asks for that instead of Gold.
  for (const [faction, stock] of [['Germany', true], ['Byzantium', true], ['Byzantium', false]] as const) test(`${faction}${stock ? '' : ' with empty stores'}: the card names the rival, and the names stay`, async ({ page }) => {
    const shot = async (name: string) => { if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/payment-${name}-${faction}${stock ? '' : '-resource'}-${size.width}.png` }); };
    initSync({ module: readFileSync(fileURLToPath(new URL('../src/wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    const text = (JSON.parse(mission_trees()) as MissionTreeText[]).find((t) => t.faction === faction)!.missions.find((m) => m.concession !== undefined)!;
    const at = `${text.chapter}-${text.route}`;
    await openMissionGame(page, { faction, deals: true, stock });
    await page.getByTestId('open-missions').click();
    await page.getByTestId(`mission-${at}`).click();
    const row = page.getByTestId('mission-demand'), who = row.locator('b');
    const gold = faction === 'Germany' ? '100 Gold, or 5 Gold a turn' : '5 Gold a turn for 30 turns';
    await expect(who).toHaveText(stock ? new RegExp(`^(The )?\\w+: ${gold}$`) : /^(The )?\w+: [1-4] (?!Gold)\w+ a turn$/);
    const asked = await who.textContent();
    await expect(page.getByTestId('mission-provisional')).toBeVisible();
    await page.getByTestId('mission-provisional').scrollIntoViewIfNeeded();
    expect(await row.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
    await shot('before');
    await page.getByTestId('mission-choose').click();
    await expect(page.getByTestId('mission-picker')).toBeVisible();
    await shot('picker');
    await page.locator('.ms-cities button[aria-disabled="false"]').first().click();
    await page.getByTestId(`side-mission-${at}`).click();
    await expect(page.getByTestId('mission-provisional')).toHaveCount(0);
    await expect(who).toHaveText(asked!);
    await row.scrollIntoViewIfNeeded();
    await shot('after');
    expect(await sideways(page)).toBeLessThanOrEqual(0);
  });
});

// The turn a mission begins, its city offers the landmark it asks for (#5028).
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`a landmark on the turn its mission begins ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, reducedMotion: 'reduce' });
  const shot = async (page: Page, name: string) => { if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/${name}-${size.width}.png` }); };
  const begin = async (page: Page, faction: string) => {
    // The second mission of every early Age is done: both peoples' deed is the first of its Age, so it is open.
    await openMissionGame(page, { faction, missions: Object.fromEntries([1, 2, 3].map((chapter) => [key(chapter, 2), LATE[key(1, 1)]!])) });
    const slot = await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[] } } }).legatum.getState(), p = s.views[s.seat]!.deed_preview!;
      return `${p.chapter}-${p.route}`;
    });
    await page.getByTestId('open-missions').click();
    await page.getByTestId(`mission-${slot}`).click();
    await page.getByTestId('mission-choose').click();
    await page.locator('.ms-cities button[aria-disabled="false"]').first().click();
    return slot;
  };
  test('the Yam Relay Station', async ({ page }) => {
    const slot = await begin(page, 'Mongols');
    await page.getByTestId(`side-mission-${slot}`).click();
    await expect(page.getByTestId('mission-work')).toHaveText(/^Open .+ and choose the Yam Relay Station to start building it\.$/);
    const words = (await page.getByTestId('mission-work').textContent())!, city = /^Open (.+) and choose/.exec(words)![1]!;
    await page.getByTestId('mission-work').scrollIntoViewIfNeeded();
    await shot(page, 'station-card');
    // The button opens the city the words name, which may not be the mission's own.
    await expect(page.getByTestId('mission-landmark')).toHaveText(`Open ${city}`);
    await page.getByTestId('mission-landmark').click();
    const station = page.getByRole('region', { name: 'Yam Relay Station' });
    await station.scrollIntoViewIfNeeded();
    // The advisor rings this button (`case 'landmark'` in Advisor.tsx).
    await expect(station.locator('[data-landmark] button.prod')).toBeVisible();
    await expect(station).not.toContainText('Begin the mission');
    await shot(page, 'station-city');
    // Ordered here, it is offered in no other city, and they say where it is.
    const ordered = await page.evaluate(() => {
      const game = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[]; selection: { id: number } | null; select(s: unknown): void; editOrders(edit: (o: unknown[]) => unknown[]): void } } }).legatum.getState();
      const view = game.views[game.seat]!, here = view.cities.find((c) => c.id === game.selection!.id)!, item = view.deed_preview!.builds!.find((b) => b.city === here.id)!.options![0]!.option.item;
      game.editOrders((o) => [...o.filter((x) => !(x as { type: string }).type.startsWith('SetProduction')), { type: 'SetProductionQueue', city: here.id, queue: [item] }]);
      game.select({ kind: 'city', id: view.cities.find((c) => c.owner === view.me && c.detail && c.id !== here.id)!.id });
      return here.name;
    });
    await expect(station).toContainText(`is already being built in ${ordered}.`);
    await expect(page.locator('.city-panel [data-landmark]')).toHaveCount(0);
    // The reason stands where the Station was offered, clear of the panel's own header.
    const reason = station.getByText(`is already being built in ${ordered}.`);
    await reason.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    await expect.poll(() => reason.evaluate((el) => {
      const r = el.getBoundingClientRect(), panel = el.closest('.city-panel')!.getBoundingClientRect();
      const seen = [[r.left + 4, r.top + 2], [r.left + r.width / 2, r.top + r.height / 2], [r.left + 4, r.bottom - 2]].every(([x, y]) => { const at = document.elementFromPoint(x!, y!); return !!at && (at === el || el.contains(at)); });
      return seen && r.top >= panel.top && r.bottom <= panel.bottom;
    })).toBe(true);
    await shot(page, 'station-elsewhere');
  });
  test('the Royal Tomb', async ({ page }) => {
    await begin(page, 'Egypt');
    const build = page.locator('.goal-action-btn');
    await expect(build).toBeEnabled();
    await shot(page, 'tomb-begun');
    await build.click();
    await shot(page, 'tomb-confirm');
    await page.locator('[data-goal-dialog="Tomb"] .btn.primary').click();
    await expect(page.getByTestId('sidebar-missions').getByRole('button', { name: 'Cancel the order' })).toBeVisible();
    const errors = await page.evaluate(() => { const s = (window as unknown as { legatum: { getState(): { seat: number; errors: unknown[][] } } }).legatum.getState(); return s.errors[s.seat]; });
    expect(errors).toEqual([]);
  });
});

// Stalled mission advisor tip + Raid how-to + Open mission button (#5403).
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) test.describe(`stalled mission advisor ${size.width}x${size.height}`, () => {
  test.use({ viewport: size, reducedMotion: 'reduce' });
  test('rings the stalled Raid mission, offers Open mission without auto-opening, and shows the Raid how-to cleanly', async ({ page }) => {
    const raidSlot = { chapter: 2, route: 2 };
    const otherSlot = { chapter: 3, route: 2 };
    await openMissionGame(page, {
      faction: 'Switzerland',
      missions: {
        [key(1, 1)]: LATE[key(1, 1)]!,
        [key(1, 2)]: LATE[key(1, 2)]!,
        [key(2, 1)]: LATE[key(2, 1)]!,
        [key(raidSlot.chapter, raidSlot.route)]: { city: 35, city_name: 'Basel', started: 180, base_population: 2, active: true, auto: true, counts: [2, 0] },
        [key(otherSlot.chapter, otherSlot.route)]: { city: 31, city_name: 'Zürich', started: 200, base_population: 2, active: true, auto: true, counts: [0, 0] },
      },
    }, '/?client=wasm', {
      hints: {
        enabled: true,
        seen: ['welcome', 'report', 'howToWin'],
        practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 },
        tips: {},
        locks: {},
        missions: { '2-2': { since: 180, counts: [2, 0], done: 1, turn: 185 } },
      },
    });
    // Quiet unrelated late-save war/army/resource warnings so the stalled-mission tip is the card shown.
    await page.evaluate(() => {
      const g = (window as unknown as { legatum: { getState(): { seat: number; views: PlayerView[]; select(x: null): void }; setState(x: object): void } }).legatum;
      const s = g.getState();
      const v: PlayerView = structuredClone(s.views[s.seat]!);
      v.players = v.players.map((p) => (p.id === v.me ? { ...p, army: 500 } : { ...p, army: 10 }));
      v.units = v.units.filter((u) => u.owner === v.me).map((u) => ({ ...u, hp: 100, occupation_lock: null }));
      v.economy = { ...v.economy, gold: 50 };
      v.stockpiles = [];
      g.setState({ views: s.views.map((x, i) => (i === s.seat ? v : x)) });
      s.select(null);
    });
    const card = page.locator('[data-testid="advisor"][data-advisor-id="tip:missionStalled:2-2"]');
    await expect(card).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId('missions-page')).toHaveCount(0);
    // Check rendered innerText (not hidden textContent) so the Raid how-to is genuinely visible in the speech bubble.
    const visibleText = await card.innerText();
    expect(visibleText).toContain('Still to do: Pillage 2 rival improvements.');
    expect(visibleText).toContain('At War, move a land unit (not a Scout) onto an improved rival tile. Next turn, click Pillage.');
    expect(visibleText).toContain('Or stop it to begin another; its count starts over.');
    const openBtn = card.getByTestId('advisor-open-mission');
    await expect(openBtn).toHaveText('Open mission');
    await expect(card.locator('.btn.primary')).toHaveCount(1);
    const sideRow = page.getByTestId('side-mission-2-2');
    await expect(sideRow).toBeVisible();
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    // Card, Open mission button, and ringed sidebar row stay inside the viewport with zero overlap.
    await expect(card).toBeInViewport({ ratio: 1 });
    await expect(openBtn).toBeInViewport({ ratio: 1 });
    const boxes = await Promise.all([card.boundingBox(), sideRow.boundingBox(), page.getByTestId('advisor-ring').boundingBox()]);
    const [cBox, sBox, rBox] = boxes.map((b) => b!);
    const overlaps = (a: { x: number; y: number; width: number; height: number }, b: { x: number; y: number; width: number; height: number }) =>
      a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;
    expect(overlaps(cBox, sBox)).toBe(false);
    expect(overlaps(cBox, rBox)).toBe(false);
    expect(await sideways(page)).toBeLessThanOrEqual(0);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/stalled-card-${size.width}.png` });
    // Clicking Open mission opens the mission card on 2-2 with Raid how-to and Stop/Move controls.
    await openBtn.click();
    await expect(page.getByTestId('missions-page')).toBeVisible();
    await expect(page.getByTestId('mission-2-2')).toHaveAttribute('aria-pressed', 'true');
    const howto = page.getByTestId('mission-raid-howto');
    await expect(howto).toHaveText('At War, move a land unit (not a Scout) onto an improved rival tile. Next turn, click Pillage.');
    await expect(page.getByTestId('mission-stop')).toBeVisible();
    await expect(page.getByTestId('mission-move')).toBeVisible();
    await expect(page.getByTestId('mission-stop')).toBeInViewport({ ratio: 1 });
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/stalled-opened-${size.width}.png` });
  });
});
