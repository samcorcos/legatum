// The phone shell's own HUD readouts, map tools and notices (docs/design/phone-native/02-spec.md, sections 5 and 6;
// issue 2137): a faction readout is a plaque on the supply rail; the world map and Ping are medallions with no text
// under 12 px, the world map opening as a full-width sheet; every notice the desktop draws as a toast or an overlay
// (a refused order, G17's undo, the autosave failure, the engine at work, the Ping aim) is one line or a short plate
// just above the bottom surface, never over a tray's buttons or the top row (#2131); and the race pill opens the race
// in one tap over the Cities list (#2131).
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });
type Box = { x: number; y: number; width: number; height: number };
const apart = (a: Box, b: Box) => a.x >= b.x + b.width - 0.5 || a.x + a.width <= b.x + 0.5 || a.y >= b.y + b.height - 0.5 || a.y + a.height <= b.y + 0.5;
const box = async (l: Locator) => (await l.boundingBox())!;
/** The control at its own centre is the one a tap reaches (nothing covers it). */
const uncovered = (l: Locator) => l.evaluate((el) => { const r = el.getBoundingClientRect(); return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); });
/** The smallest font size of any element under `root` that shows text. */
const smallestText = (l: Locator) => l.evaluate((root) => Math.min(...[root, ...root.querySelectorAll('*')].filter((e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim()))
  .filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && getComputedStyle(e).visibility !== 'hidden'; }).map((e) => parseFloat(getComputedStyle(e).fontSize)), 99));

async function startTurnOne(page: Page) {
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await page.goto('/?client=wasm&mobile=1');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(() => turn(page)).toBe(1);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
}

const selectCapital = (page: Page) => page.evaluate(() => {
  const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
  s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id }, true);
});

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`phone HUD and notices at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('faction readouts are plaques on the supply rail, and a tap explains them', async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    // The Swiss start: the Reserve is an icon and a figure against the target, a plaque the height of a coin.
    const reserve = page.locator('.m-extras .m-reserve');
    await expect(reserve).toBeVisible();
    await expect(reserve.getByTestId('gold-hoard-readout')).toHaveText(/^\d[\d,k]*\/\d[\d,k]*$/);
    await expect(page.locator('.m-extras .stat, .gold-hoard-readout:not([data-testid]), .tomb-stat')).toHaveCount(0);
    const r = await box(reserve);
    expect(r.height).toBeLessThanOrEqual(34);
    expect(r.x).toBeLessThanOrEqual(10);
    expect(await smallestText(reserve)).toBeGreaterThanOrEqual(12);
    expect(apart(r, await box(page.locator('.m-top')))).toBe(true);
    expect(await uncovered(reserve)).toBe(true);
    await reserve.tap();
    await expect(page.locator('.tip-bubble:visible')).toContainText('The Reserve');
    await expect(page.locator('.tip-bubble:visible')).toContainText(/Gold in your treasury/);
    await page.screenshot({ path: info.outputPath(`reserve-${size.width}.png`) });
    await page.touchscreen.tap(size.width / 2, size.height / 2);

    // Egypt's tomb while the work is on (the view as the core reports it): the count, and the rule in its slip.
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      v.players.find((p) => p.id === v.me)!.faction = 'Egypt';
      v.actions = { ...(v.actions ?? {}), tomb: { working: true, turns: 6, target: 15 } } as typeof v.actions;
      st.setState({ views });
    });
    const tomb = page.locator('.m-extras .m-tomb');
    await expect(tomb).toBeVisible();
    await expect(page.locator('.m-extras .m-reserve')).toHaveCount(0);
    await expect(tomb.getByTestId('tomb-readout')).toHaveText('6/15');
    expect((await box(tomb)).height).toBeLessThanOrEqual(34);
    expect(await smallestText(tomb)).toBeGreaterThanOrEqual(12);
    await tomb.tap();
    await expect(page.locator('.tip-bubble:visible')).toContainText('Royal Tomb · 6 of 15 turns');
    await expect(page.locator('.tip-bubble:visible')).toContainText('None of your cities builds or grows');
    await page.screenshot({ path: info.outputPath(`tomb-${size.width}.png`) });
  });

  test('the map tools are medallions; the world map opens as a full-width sheet and Ping needs a teammate', async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    const tools = page.getByTestId('map-tools'), map = page.getByTestId('world-map-button'), lens = page.locator('.map-lenses .lens-toggle');
    await expect(map).toBeVisible();
    await expect(lens).toBeVisible();
    // No desktop minimap button or ping row in the shell; nothing in a medallion set under 12 px.
    await expect(page.locator('.minimap-button, .ping-row')).toHaveCount(0);
    for (const el of [tools, lens]) expect(await el.evaluate((root) => Math.min(...[root, ...root.querySelectorAll('*')].map((e) => parseFloat(getComputedStyle(e).fontSize))))).toBeGreaterThanOrEqual(12);
    await expect(lens).toHaveAccessibleName(/^Lens: Default/);
    // Medallions stand on the right edge above the Next plaque, apart from each other.
    const m = await box(map), l = await box(lens), next = await box(page.locator('.m-next'));
    expect(m.x + m.width).toBeGreaterThan(size.width - 12);
    expect(m.y + m.height).toBeLessThanOrEqual(next.y);
    expect(apart(m, l)).toBe(true);
    // Solo: no Ping.
    await expect(page.getByTestId('ping-button')).toHaveCount(0);
    await page.screenshot({ path: info.outputPath(`tools-${size.width}.png`) });

    // The world map: a sheet the width of the screen; a tap on it moves the map there and puts it away.
    expect(await uncovered(map)).toBe(true);
    await map.tap();
    const sheet = page.getByTestId('world-map');
    await expect(sheet).toBeVisible();
    const canvas = sheet.getByTestId('minimap-canvas');
    const c = await box(canvas), s = await box(sheet);
    expect(s.width).toBe(size.width);
    expect(Math.max(c.width, size.width - c.width)).toBeGreaterThan(size.width - 2);
    expect(s.y).toBeGreaterThanOrEqual((await box(page.locator('.m-top'))).y + 44);
    await expect(sheet.locator('.minimap-legend')).toBeVisible();
    expect(await smallestText(sheet)).toBeGreaterThanOrEqual(12);
    await page.screenshot({ path: info.outputPath(`world-map-${size.width}.png`) });
    await page.touchscreen.tap(c.x + c.width * 0.85, c.y + c.height * 0.8);
    await expect(sheet).toHaveCount(0);
    // Escape and × close it too.
    await map.tap();
    await page.keyboard.press('Escape');
    await expect(sheet).toHaveCount(0);
    await map.tap();
    await sheet.getByTestId('world-map-close').tap();
    await expect(sheet).toHaveCount(0);

    // With a human teammate (the store says pings are on), Ping joins as a medallion; armed, the aim is a notice.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ canPing: () => true }));
    await page.getByTestId('world-map-button').tap();
    await page.getByTestId('world-map-close').tap();
    const ping = page.getByTestId('ping-button');
    await expect(ping).toBeVisible();
    const p = await box(ping);
    // Ping stands in the column above the world map, under the Lens.
    expect(apart(p, await box(map))).toBe(true);
    expect(apart(p, await box(lens))).toBe(true);
    expect(p.y + p.height).toBeLessThanOrEqual((await box(map)).y);
    expect(p.y + p.height).toBeLessThanOrEqual(next.y);
    await ping.tap();
    await expect(ping).toHaveAttribute('aria-pressed', 'true');
    const hint = page.getByTestId('ping-hint');
    await expect(hint).toBeVisible();
    expect((await box(hint)).height).toBeLessThanOrEqual(40);
    // The aim's notice stops short of the tools column.
    for (const el of [ping, map, lens]) expect(apart(await box(hint), await box(el))).toBe(true);
    await page.screenshot({ path: info.outputPath(`ping-${size.width}.png`) });
    await hint.getByRole('button', { name: 'Cancel ping' }).tap();
    await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().pingMode)).toBe(false);
    await expect(hint).toHaveCount(0);
  });

  test('a refused order is a line above the bottom surface, never over the city tray or the top row', async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    const set = (patch: Record<string, unknown>) => page.evaluate((patch) => (window as unknown as GameWindow).legatum.getState().set(patch as never), patch);
    await set({ error: "Thun can't build Castle: build Upgrade Walls instead." });
    const error = page.getByTestId('phone-error');
    await expect(error).toBeVisible();
    // The desktop toast is not mounted in the shell.
    await expect(page.locator('.game-error-toast, .toast.decision-notice, .toast.save-notice, .busy')).toHaveCount(0);
    const check = async (what: string) => {
      const e = await box(error);
      // A long refusal is a short plate: two lines at 390, three at the 320 floor.
      expect(e.height, `${what}: a short plate`).toBeLessThanOrEqual(size.width < 360 ? 74 : 58);
      expect(apart(e, await box(page.locator('.m-top'))), `${what}: clear of the top row`).toBe(true);
      for (const sel of ['.m-next', '.m-turn', '.m-tray', '.m-tools > *', '.map-lenses .lens-toggle']) {
        const els = page.locator(sel);
        for (let i = 0; i < await els.count(); i++) if (await els.nth(i).isVisible()) expect(apart(e, await box(els.nth(i))), `${what}: clear of ${sel}`).toBe(true);
      }
      const x = error.getByRole('button', { name: 'Dismiss' });
      expect(await uncovered(x)).toBe(true);
      expect(await smallestText(error)).toBeGreaterThanOrEqual(12);
    };
    await check('command cluster');
    await page.screenshot({ path: info.outputPath(`error-command-${size.width}.png`) });
    // The same refusal over your city's tray (#2131): it stands above the tray, whose buttons stay uncovered.
    await selectCapital(page);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'city');
    const tray = page.locator('.m-city-host > .m-tray');
    await expect(tray).toBeVisible();
    await expect.poll(async () => { const a = await tray.boundingBox(); await page.waitForTimeout(120); const b = await tray.boundingBox(); return !!a && !!b && a.y === b.y; }).toBe(true);
    await expect.poll(async () => { const e = await box(error), t = await box(tray); return e.y + e.height <= t.y; }).toBe(true);
    await check('city tray');
    const buttons = tray.locator('button:visible'), line = await box(error);
    for (let i = 0; i < await buttons.count(); i++) expect(apart(line, await box(buttons.nth(i))), `tray button ${i} clear of the notice`).toBe(true);
    await page.screenshot({ path: info.outputPath(`error-city-${size.width}.png`) });
    await error.getByRole('button', { name: 'Dismiss' }).tap();
    await expect(error).toHaveCount(0);
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().error)).toBeNull();
  });

  test("G17's undo, the autosave failure and the engine at work are shell notices with their actions", async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    const set = (patch: Record<string, unknown>) => page.evaluate((patch) => (window as unknown as GameWindow).legatum.getState().set(patch as never), patch);
    const notice = () => page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), orders = s.orders[s.seat] ?? [];
      s.set({ notice: { id: 99, text: 'Bern builds a Granary instead of Walls.', seat: s.seat, before: orders, after: orders } });
    });
    // G17: one line with Undo; Undo clears it.
    await notice();
    const decision = page.getByTestId('phone-decision');
    await expect(decision).toBeVisible();
    expect((await box(decision)).height).toBeLessThanOrEqual(58);
    expect(apart(await box(decision), await box(page.locator('.m-next')))).toBe(true);
    const undo = decision.getByRole('button', { name: 'Undo' });
    expect(await uncovered(undo)).toBe(true);
    expect((await box(undo)).height).toBeGreaterThanOrEqual(30);
    await page.screenshot({ path: info.outputPath(`undo-${size.width}.png`) });
    await undo.tap();
    await expect(decision).toHaveCount(0);
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().notice)).toBeNull();
    // While your city's tray is up, its status line carries G17: the floating line steps back.
    await selectCapital(page);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'city');
    await notice();
    await expect(decision).toBeHidden();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await set({ notice: null });

    // The autosave failure: a short plate with Save to file and Dismiss.
    await set({ autosaveNotice: true });
    const save = page.getByTestId('save-notice');
    await expect(save).toBeVisible();
    await expect(save.getByRole('button', { name: 'Save to file' })).toBeVisible();
    const sv = await box(save);
    expect(sv.height).toBeLessThanOrEqual(80);
    expect(apart(sv, await box(page.locator('.m-top')))).toBe(true);
    expect(apart(sv, await box(page.locator('.m-next')))).toBe(true);
    expect(await smallestText(save)).toBeGreaterThanOrEqual(12);
    // One filled action at most: the notice's buttons are paper.
    await expect(page.locator('.m-notes .m-btn.pri')).toHaveCount(0);
    await page.screenshot({ path: info.outputPath(`save-${size.width}.png`) });
    await save.getByRole('button', { name: 'Dismiss' }).tap();
    await expect(save).toHaveCount(0);

    // The engine at work: one line, and the map takes no taps until it is done.
    await set({ busy: 'Ending turn…' });
    const busy = page.getByTestId('phone-busy');
    await expect(busy).toBeVisible();
    await expect(busy).toHaveText('Ending turn…');
    expect((await box(busy)).height).toBeLessThanOrEqual(40);
    expect(await page.evaluate(([x, y]) => document.elementFromPoint(x!, y!)?.matches('[data-testid="phone-busy-block"]'), [size.width / 2, size.height / 3])).toBe(true);
    await page.screenshot({ path: info.outputPath(`busy-${size.width}.png`) });
    await set({ busy: null });
    await expect(busy).toHaveCount(0);
    await expect(page.getByTestId('phone-busy-block')).toHaveCount(0);
  });

  test('the race pill opens the race in one tap over the Cities list and This turn (#2131)', async ({ page }) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    const pill = page.locator('.m-race');
    for (const open of ['list', 'turn'] as const) {
      if (open === 'list') await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ citiesOpen: true }));
      else await page.locator('.m-turn').tap();
      await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', open);
      await expect(page.locator('.m-dim')).toBeVisible();
      // The pill is not under the sheet's dim: the first tap reaches it.
      expect(await uncovered(pill)).toBe(true);
      await pill.tap();
      await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'race');
      expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().vpExpanded)).toBe(true);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ vpExpanded: false, citiesOpen: false }));
      await page.keyboard.press('Escape');
      await expect.poll(() => page.locator('.m-shell').getAttribute('data-bottom')).toMatch(/command|turn/);
      if (await page.locator('.m-shell').getAttribute('data-bottom') === 'turn') await page.locator('.m-sheet .m-x').first().tap();
      await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
    }
    // A tap on the dim itself still puts a sheet away.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ citiesOpen: true }));
    await page.touchscreen.tap(size.width / 2, 64);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
  });
});
