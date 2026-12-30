// The phone shell's own HUD readouts, map tools and notices (docs/design/phone-native/02-spec.md, sections 5 and 6;
// issue 2137): a faction readout is a plaque on the supply rail; the world map and Ping are medallions with no text
// under 12 px, the world map opening as a full-width sheet; every notice the desktop draws as a toast or an overlay
// (a refused order, G17's undo, the autosave failure, the engine at work, the Ping aim) is one line or a short plate
// just above the bottom surface, never over a tray's buttons or the top row (#2131); and the race pill opens the race
// in one tap over the Cities list (#2131).
import type { Locator, Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { besiegeConstantinople, buyCityState } from '../src/test/buyCityState';
import { siegeFixture } from '../src/test/siegeFixture';
import { setMapSeed } from './mapSeed';
import { stageGreatDeed } from './vpStage';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const turn = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; });
type Box = { x: number; y: number; width: number; height: number };
const apart = (a: Box, b: Box) => a.x >= b.x + b.width - 0.5 || a.x + a.width <= b.x + 0.5 || a.y >= b.y + b.height - 0.5 || a.y + a.height <= b.y + 0.5;
const box = async (l: Locator) => (await l.boundingBox())!;
/** A notice rises 12 px into place (kit/mobile.css, m-rise): where it stands is where it comes to rest. */
const settled = (l: Locator) => l.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)).then(() => undefined));
/** A colour token as the shell resolves it, to compare with a computed colour. */
const token = (page: Page, name: string) => page.locator('.m-shell').evaluate((shell, name) => {
  const probe = shell.appendChild(document.createElement('i'));
  probe.style.color = `var(${name})`;
  const c = getComputedStyle(probe).color;
  probe.remove();
  return c;
}, name);
/** The control at its own centre is the one a tap reaches (nothing covers it). */
const uncovered = (l: Locator) => l.evaluate((el) => { const r = el.getBoundingClientRect(); return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)); });
/** The smallest font size of any element under `root` that shows text. */
const smallestText = (l: Locator) => l.evaluate((root) => Math.min(...[root, ...root.querySelectorAll('*')].filter((e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim()))
  .filter((e) => { const r = e.getBoundingClientRect(); return r.width > 0 && getComputedStyle(e).visibility !== 'hidden'; }).map((e) => parseFloat(getComputedStyle(e).fontSize)), 99));

/** Every visible control and plaque of the shell over the map lies inside the viewport (nothing pinned past an edge). */
const outside = (page: Page) => page.evaluate(() => [...document.querySelectorAll<HTMLElement>(
  '.m-top > *, .m-rail > *, .m-rail .m-extras > *, .m-alarm, .m-tools > *, .m-next, .m-turn, .m-notes > *, .map-lenses .lens-toggle, .map-lenses .settle-persistent-legend')]
  .filter((el) => { const r = el.getBoundingClientRect(), cs = getComputedStyle(el); return r.width > 0 && r.height > 0 && cs.visibility !== 'hidden'; })
  .map((el) => ({ el: el.className || el.tagName, r: el.getBoundingClientRect() }))
  .filter(({ r }) => r.left < -0.5 || r.top < -0.5 || r.right > innerWidth + 0.5 || r.bottom > innerHeight + 0.5)
  .map(({ el, r }) => `${el} at ${Math.round(r.left)},${Math.round(r.top)} to ${Math.round(r.right)},${Math.round(r.bottom)}`));

async function startTurnOne(page: Page) {
  await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(() => turn(page)).toBe(1);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
  await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
}

/** The Swiss start with the Reserve under way, as a mission that asks for it shows it. */
const stageReserve = (page: Page) => stageGreatDeed(page, { value: 60, target: 5000, label: '60 of 5,000 Gold', live: true, done: false });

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
    await stageReserve(page);
    // The Swiss start: the Reserve is the treasury's own Gold, so it is the treasury plaque's target after the figure
    // and a hairline under it, never a second plaque repeating the coin and the figure.
    const treasury = page.locator('.m-top .m-treasury');
    await expect(treasury).toHaveClass(/\bhoard\b/);
    await expect(treasury.getByTestId('gold-hoard-readout')).toHaveText(/^\/\d+k$/);
    await expect(treasury.locator('.m-hoard-line')).toHaveCount(1);
    await expect(page.locator('.m-extras > *, .m-extras .stat, .gold-hoard-readout:not([data-testid]), .tomb-stat')).toHaveCount(0);
    const t = await box(treasury);
    // No taller than the race pill beside it: the Reserve adds no row.
    expect(t.height).toBeLessThanOrEqual((await box(page.locator('.m-top .m-race'))).height);
    expect(await smallestText(treasury)).toBeGreaterThanOrEqual(12);
    // The top row still fits: its plaques and medallions stand apart, inside the screen.
    const row = page.locator('.m-top > *');
    for (let i = 0; i < await row.count(); i++) for (let j = i + 1; j < await row.count(); j++) expect(apart(await box(row.nth(i)), await box(row.nth(j))), `top row ${i} and ${j} apart`).toBe(true);
    expect(await outside(page)).toEqual([]);
    expect(await uncovered(treasury)).toBe(true);
    await treasury.tap();
    await expect(page.locator('.tip-bubble:visible')).toContainText('The Reserve');
    await expect(page.locator('.tip-bubble:visible')).toContainText(/Gold in your treasury/);
    await expect(page.locator('.tip-bubble:visible')).toContainText('Gold per turn');
    await page.screenshot({ path: info.outputPath(`reserve-${size.width}.png`) });
    // A long slip opens as a breakdown sheet on a small screen: its close puts it away.
    const closeSlip = page.getByRole('button', { name: 'Close breakdown' });
    if (await closeSlip.isVisible()) await closeSlip.tap(); else await page.touchscreen.tap(size.width / 2, size.height / 2);
    await expect(page.locator('.tip-bubble:visible')).toHaveCount(0);

    // Egypt's tomb while the work is on (the view as the core reports it): the count, and the rule in its slip.
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      v.players.find((p) => p.id === v.me)!.faction = 'Egypt';
      v.actions = { ...(v.actions ?? {}), tomb: { working: true, turns: 6, target: 15 } } as typeof v.actions;
      st.setState({ views });
    });
    const tomb = page.locator('.m-extras .m-tomb');
    await expect(tomb).toBeVisible();
    await expect(page.locator('.m-top .m-treasury.hoard')).toHaveCount(0);
    await expect(tomb.getByTestId('tomb-readout')).toHaveText('6/15');
    expect((await box(tomb)).height).toBeLessThanOrEqual(34);
    expect(await smallestText(tomb)).toBeGreaterThanOrEqual(12);
    await tomb.tap();
    await expect(page.locator('.tip-bubble:visible')).toContainText('Royal Tomb · 6 of 15 turns');
    await expect(page.locator('.tip-bubble:visible')).toContainText('None of your cities builds or grows');
    await page.screenshot({ path: info.outputPath(`tomb-${size.width}.png`) });
  });

  for (const kind of ['attack', 'approach'] as const) test(`the World map medallion and key say a city's alarm (${kind})`, async ({ page }, info) => {
    test.setTimeout(120_000);
    await openGame(page, coreFixture(siegeFixture(kind === 'attack' ? { fresh: true } : { approach: true }).fixture), {  turn: 2 , phone: true, waitTurn: false, waitLoaded: false });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    // The plate and the city tray say it in the key's words, and the plate shows the city's whole name.
    const plate = page.getByTestId('mobile-alarm'), said = plate.locator('.m-alarm-text');
    await expect(said).toHaveText(kind === 'attack' ? 'Waypost Seven under attack' : 'Army closing on Waypost Seven');
    expect(await said.evaluate((e) => e.scrollWidth <= e.clientWidth)).toBe(true);
    // Red for a city under attack, amber for an army closing on one, on every surface (#2518).
    const amber = await token(page, '--y-production');
    await expect(plate).toHaveCSS('background-color', await token(page, kind === 'attack' ? '--accent' : '--y-production'));
    expect(await token(page, '--accent')).not.toBe(amber);
    await page.screenshot({ path: info.outputPath(`plate-${kind}-${size.width}.png`) });
    await plate.tap();
    await expect(page.getByTestId('city-alarm')).toHaveCSS('color', kind === 'attack' ? await token(page, '--bad') : amber);
    await expect(page.getByTestId('city-alarm')).toHaveText(kind === 'attack' ? 'Waypost Seven is under attack' : 'Army closing on Waypost Seven');
    await page.screenshot({ path: info.outputPath(`city-tray-${kind}-${size.width}.png`) });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const map = page.getByTestId('world-map-button'), dot = page.getByTestId('world-map-alarm');
    await expect(map).toHaveAccessibleName(kind === 'attack' ? 'World map: 1 city under attack' : 'World map: Army closing on 1 city');
    await expect(dot).toHaveCSS('background-color', kind === 'attack' ? 'rgb(193, 39, 27)' : 'rgb(184, 101, 29)');
    await page.screenshot({ path: info.outputPath(`map-dot-${kind}-${size.width}.png`) });
    await map.tap();
    const key = page.getByTestId('world-map').locator('.minimap-legend');
    await expect(key.getByText('Under attack')).toHaveCount(kind === 'attack' ? 1 : 0);
    await expect(key.getByText('Army closing')).toHaveCount(kind === 'attack' ? 0 : 1);
    expect(await outside(page)).toEqual([]);
    await settled(page.getByTestId('world-map'));
    await page.screenshot({ path: info.outputPath(`world-map-${kind}-${size.width}.png`) });
  });

  test('a siege of Constantinople says the empire is at stake before End turn anyway', async ({ page }, info) => {
    test.setTimeout(120_000);
    const fx = buyCityState('buyer');
    besiegeConstantinople(fx);
    await openGame(page, coreFixture(fx.state), { turn: fx.turn, phone: true, waitTurn: false, waitLoaded: false });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const stake = 'Lose this city and your empire falls.';
    const next = page.locator('.m-next');
    await expect(next.locator('b')).toHaveText('Constantinople');
    await expect(next).toContainText(stake);
    await expect(next).toHaveAccessibleName(`Next decision: Constantinople. ${stake}`);
    const line = next.locator('.m-next-stake');
    expect(await line.evaluate((e) => e.scrollWidth <= e.clientWidth && e.scrollHeight <= e.clientHeight + 1)).toBe(true);
    expect(await smallestText(next)).toBeGreaterThanOrEqual(12);
    expect(await outside(page)).toEqual([]);
    await page.screenshot({ path: info.outputPath(`stake-next-${size.width}.png`) });
    await page.locator('.m-turn').tap();
    const row = page.getByRole('button', { name: /Constantinople is under attack/ });
    await expect(row).toContainText(stake);
    await page.screenshot({ path: info.outputPath(`stake-this-turn-${size.width}.png`), animations: 'disabled' });
  });

  test('in the Lens sheet, Yields on is ticked and framed, never filled like the chosen lens', async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    const open = () => page.locator('.map-lenses .lens-toggle').tap(), sheet = page.locator('.map-lenses[data-open="true"]');
    await open();
    await sheet.getByRole('radio', { name: 'Settle', exact: true }).tap();
    await open();
    const yields = sheet.getByRole('checkbox', { name: /^Yields/ }), settle = sheet.getByRole('radio', { name: 'Settle', exact: true });
    const fill = (l: Locator) => l.evaluate((el) => getComputedStyle(el).backgroundColor);
    const off = await fill(yields);
    await yields.tap();
    await expect(yields).toBeChecked();
    await expect(settle).toBeChecked();
    await page.screenshot({ path: info.outputPath(`lens-settle-yields-${size.width}.png`) });
    expect(await fill(yields)).toBe(off);
    expect(await fill(settle)).not.toBe(off);
    await expect(yields.locator('.overlay-box svg')).toBeVisible();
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
    expect(await outside(page)).toEqual([]);

    // A teammate's ping is a notice: who pinged, Go (the map moves there) and ×. No crest medallion joins the column.
    const sendPing = (seq: number) => page.evaluate((seq) => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), v = s.views![s.seat]!;
      const hex = v.cities.find((c) => c.owner === v.me)!.pos;
      st.setState({ pings: [{ from: 99, team: v.team, hex, turn: v.turn, seq }] } as never);
    }, seq);
    await sendPing(1);
    const pinged = page.getByTestId('ping-notice');
    // It stays all turn, so it is one short line; the name is in Go's label.
    await expect(pinged).toHaveText(/^Teammate's ping\s*Go$/);
    expect(await pinged.locator('.m-note-text').evaluate((el) => el.scrollWidth <= el.clientWidth + 1), 'never cut').toBe(true);
    await expect(tools.locator('> *')).toHaveCount(2);
    expect((await box(pinged)).height).toBeLessThanOrEqual(40);
    for (const el of [ping, map, lens]) expect(apart(await box(pinged), await box(el))).toBe(true);
    await page.screenshot({ path: info.outputPath(`ping-notice-${size.width}.png`) });
    await pinged.getByRole('button', { name: "Go to your teammate's ping" }).tap();
    await expect(pinged).toHaveCount(0);
    await sendPing(2);
    await expect(pinged).toBeVisible();
    // Over the open Lens sheet the notice stands above it, never under it.
    await lens.tap();
    const lensSheet = page.locator('.map-lenses[data-open="true"]');
    await expect(lensSheet).toBeVisible();
    await expect.poll(async () => apart(await box(pinged), await box(lensSheet))).toBe(true);
    await expect(pinged).toBeInViewport({ ratio: 1 });
    expect(await uncovered(pinged.getByRole('button', { name: 'Dismiss' }))).toBe(true);
    await page.screenshot({ path: info.outputPath(`ping-over-lens-${size.width}.png`) });
    await lensSheet.getByRole('button', { name: 'Close map options' }).tap();
    // Closing the sheet hands focus back to its button, which is hidden while the sheet is open.
    await expect(lens).toBeFocused();
    await pinged.getByRole('button', { name: 'Dismiss' }).tap();
    await expect(pinged).toHaveCount(0);

    // The column steps aside as one unit for the open Lens and for the map's tile card.
    await lens.tap();
    await expect(page.locator('.map-lenses')).toHaveAttribute('data-open', 'true');
    await expect(tools).toBeHidden();
    await page.locator('.map-lenses').getByRole('button', { name: 'Close map options' }).tap();
    await expect(tools).toBeVisible();
    await page.evaluate(() => { const card = document.createElement('div'); card.className = 'map-touch-card'; card.id = 'fake-card'; document.querySelector('.mobile-game')!.append(card); });
    await expect(tools).toBeHidden();
    await page.evaluate(() => document.getElementById('fake-card')!.remove());
    await expect(tools).toBeVisible();
  });

  test('with Settle or Yields on, the Lens medallion stays on screen with its dot and one tap reopens it', async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    // With a teammate, so the Lens stands highest in the column.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ canPing: () => true }));
    const lenses = page.locator('.map-lenses'), toggle = lenses.locator('.lens-toggle');
    await expect(page.getByTestId('ping-button')).toBeVisible();
    await toggle.tap();
    await lenses.getByRole('radio', { name: 'Settle', exact: true }).tap();
    await expect(lenses).toHaveAttribute('data-lens', 'settle');
    await expect(lenses).not.toHaveAttribute('data-open', 'true');
    await expect(toggle).toBeInViewport({ ratio: 1 });
    expect(await toggle.evaluate((el) => getComputedStyle(el, '::after').content)).not.toBe('none');
    const t = await box(toggle);
    expect(t.width).toBeLessThanOrEqual(46);
    expect(t.x + t.width).toBeGreaterThan(size.width - 12);
    // Its key is a slip of its own above the medallion, inside the screen.
    const legend = lenses.locator('.settle-persistent-legend');
    await expect(legend).toBeInViewport({ ratio: 1 });
    // A short slip: the bar and "Tap a tile for why".
    expect(await legend.locator('p').first().innerText()).toBe('Tap a tile for why.');
    expect((await box(legend)).height).toBeLessThanOrEqual(80);
    expect(apart(await box(legend), t)).toBe(true);
    expect(await outside(page)).toEqual([]);
    await page.screenshot({ path: info.outputPath(`lens-settle-${size.width}.png`) });
    await toggle.tap();
    await expect(lenses).toHaveAttribute('data-open', 'true');
    // Yields on as well: the medallion is still a medallion, still on screen.
    await lenses.getByRole('checkbox', { name: /Yields/ }).tap();
    await lenses.getByRole('button', { name: 'Close map options' }).tap();
    await expect(lenses).toHaveAttribute('data-overlays', 'on');
    await expect(toggle).toBeInViewport({ ratio: 1 });
    expect(await outside(page)).toEqual([]);
    await page.screenshot({ path: info.outputPath(`lens-settle-yields-${size.width}.png`) });
    await toggle.tap();
    await lenses.getByRole('radio', { name: 'Default', exact: true }).tap();
    await expect(toggle).toBeInViewport({ ratio: 1 });
    expect(await toggle.evaluate((el) => getComputedStyle(el, '::after').content)).not.toBe('none');
    expect(await outside(page)).toEqual([]);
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
      await settled(error);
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

  test('the longest real refusals wrap to at most three lines at 320 and two at 390, never cut', async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    const error = page.getByTestId('phone-error');
    // A production refusal as plainOrderError words it (the Settler at size 1 is the commonest), and war's
    // declared-this-turn refusal: the longest a phone player meets in a toast.
    // A refusal is at most about 12 words (#2131): the population gate reads "Schaffhausen needs 2 population for Settler (has 1).".
    for (const [i, raw] of ['Schaffhausen cannot produce Settler: Settler needs population 2 (currently 1)',
      'War with the Kingdom of the Zulus starts next turn. You can attack then.',
      'No city has a free tile for a new wild camp'].entries()) {
      await page.evaluate((error) => (window as unknown as GameWindow).legatum.getState().set({ error }), raw);
      await expect(error).toBeVisible();
      await settled(error);
      const text = error.locator('.m-note-text');
      const lines = await text.evaluate((el) => Math.round((el.getBoundingClientRect().height - 14) / parseFloat(getComputedStyle(el).lineHeight)));
      expect(lines, `refusal ${i}: lines`).toBeLessThanOrEqual(size.width < 360 ? 3 : 2);
      expect((await box(error)).height, `refusal ${i}: a short plate`).toBeLessThanOrEqual(size.width < 360 ? 74 : 58);
      expect(await text.evaluate((el) => el.scrollWidth <= el.clientWidth + 1 && getComputedStyle(el).whiteSpace === 'normal'), `refusal ${i}: never cut`).toBe(true);
      for (const sel of ['.m-next', '.m-turn', '.m-tools > *', '.map-lenses .lens-toggle', '.m-top']) {
        const els = page.locator(sel);
        for (let k = 0; k < await els.count(); k++) if (await els.nth(k).isVisible()) expect(apart(await box(error), await box(els.nth(k))), `refusal ${i}: clear of ${sel}`).toBe(true);
      }
      expect(await uncovered(error.getByRole('button', { name: 'Dismiss' }))).toBe(true);
      await page.screenshot({ path: info.outputPath(`refusal-${i}-${size.width}.png`) });
    }
    await expect(error.locator('.m-note-text')).toHaveText('No city has a free tile for a new wild camp');
    // One of the longest engine refusals, a War an ally would be dragged into (#2131 cut them to about 12 words):
    // it keeps the line cap, is never cut, and stays clear over the city tray and This turn.
    await page.evaluate((error) => (window as unknown as GameWindow).legatum.getState().set({ error }),
      "Byzantium would join this War, but their Peace with Switzerland holds through turn 140");
    const long = async (what: string) => {
      await expect(error.locator('.m-note-text')).toContainText('holds through turn 140');
      const text = error.locator('.m-note-text');
      const lines = await text.evaluate((el) => Math.round((el.getBoundingClientRect().height - 14) / parseFloat(getComputedStyle(el).lineHeight)));
      expect(lines, `${what}: lines`).toBeLessThanOrEqual(size.width < 360 ? 3 : 2);
      expect(await error.locator('.m-note-text').evaluate((el) => el.scrollWidth <= el.clientWidth + 1 && el.scrollHeight <= el.clientHeight + 1 && getComputedStyle(el).whiteSpace === 'normal'), `${what}: never cut`).toBe(true);
      await expect(error).toBeInViewport({ ratio: 1 });
      for (const sel of ['.m-top', '.m-alarm', '.m-next', '.m-turn', '.m-tools > *', '.m-tray button']) {
        const els = page.locator(sel);
        for (let k = 0; k < await els.count(); k++) if (await els.nth(k).isVisible()) expect(apart(await box(error), await box(els.nth(k))), `${what}: clear of ${sel}`).toBe(true);
      }
    };
    await long('command');
    await page.screenshot({ path: info.outputPath(`refusal-long-command-${size.width}.png`) });
    await selectCapital(page);
    await expect(page.locator('.m-city-host > .m-tray')).toBeVisible();
    await expect.poll(async () => { const t = await page.locator('.m-city-host > .m-tray').boundingBox(); await page.waitForTimeout(120); const u = await page.locator('.m-city-host > .m-tray').boundingBox(); return t?.y === u?.y; }).toBe(true);
    await long('city tray');
    await page.screenshot({ path: info.outputPath(`refusal-long-city-${size.width}.png`) });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
    // Over the This turn sheet with a city alarm up: the refusal stays under the top row and the alarm.
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      v.cities.find((c) => c.owner === v.me)!.detail!.attacked_last_turn = true;
      store.setState({ views });
    });
    await page.locator('.m-turn').tap();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'turn');
    const alarm = page.getByTestId('mobile-alarm');
    await expect(alarm).toBeVisible();
    await expect.poll(async () => apart(await box(error), await box(alarm)) && apart(await box(error), await box(page.locator('.m-top')))).toBe(true);
    await page.screenshot({ path: info.outputPath(`refusal-over-turn-${size.width}.png`) });
    await long('This turn with the alarm');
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
    // The city tray has just slid away: the plate settles above the Next plaque once the shell has measured again.
    await expect.poll(async () => apart(await box(save), await box(page.locator('.m-next')))).toBe(true);
    const sv = await box(save);
    expect(sv.height).toBeLessThanOrEqual(80);
    expect(apart(sv, await box(page.locator('.m-top')))).toBe(true);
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
      // The page goes back to the sheet under it, and its back control says so.
      const back = page.locator('.m-vr-back');
      await expect(back).toHaveAccessibleName(open === 'list' ? 'Back to Cities' : 'Back to This turn');
      await back.tap();
      await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', open);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ citiesOpen: false }));
      if (await page.locator('.m-shell').getAttribute('data-bottom') === 'turn') await page.locator('.m-sheet .m-x').first().tap();
      await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
    }
    // Opened from the map, it closes back to the map.
    await pill.tap();
    await expect(page.locator('.m-vr-back')).toHaveAccessibleName('Close the Victory race');
    await page.locator('.m-vr-back').tap();
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
    // A tap on the dim itself still puts a sheet away.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ citiesOpen: true }));
    await page.touchscreen.tap(size.width / 2, 64);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'command');
  });
});

// A top-row change is checked at 320, 360 (the commonest Android width), 375 and 390 (PR 2150 re-check).
for (const size of [...SIZES, { width: 360, height: 640 }, { width: 375, height: 667 }]) test.describe(`phone top row at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test("the Swiss treasury never squeezes the race pill during a rival's hold (999, 1,234, 5,200 held and 12,345 Gold)", async ({ page }, info) => {
    test.setTimeout(120_000);
    await startTurnOne(page);
    await stageReserve(page);
    const treasury = page.locator('.m-top .m-treasury'), pill = page.locator('.m-top .m-race');
    // With no hold, 375 and wider keep the target.
    await expect(treasury.getByTestId('gold-hoard-readout')).toBeVisible({ visible: size.width > 360 });
    for (const gold of [999, 1234, 5200, 12345]) {
      await page.evaluate((gold) => {
        const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
        v.economy.gold = gold;
        const rival = v.standings.find((row) => row.team !== v.team)!;
        rival.vp = rival.target;
        rival.victory_hold = { turns_held: 6, turns_needed: 10 };
        st.setState({ views });
      }, gold);
      await expect(pill).toHaveClass(/\bhold\b/);
      // The race is never cut: "wins in 4 turns" in full.
      await expect(pill).toContainText(/wins in \d+ turns?$/);
      // At 360 px and narrower (and at 375 while a rival holds) the Reserve's /5k gives way first; its hairline, ring
      // (and the slip) stay.
      await expect(treasury.getByTestId('gold-hoard-readout')).toBeVisible({ visible: size.width > 375 });
      if (gold >= 5000) await expect(treasury).toHaveClass(/\bheld\b/);
      await expect(treasury.locator('.m-hoard-line')).toHaveCount(1);
      // A plaque's contents fit inside its border (scrollWidth also counts the 2 px of each plaque's ::before tap margin).
      const cells = await page.locator('.m-top > .m-plq').evaluateAll((els) => els.map((el) => {
        const box = el.getBoundingClientRect(), cs = getComputedStyle(el), range = document.createRange();
        range.selectNodeContents(el);
        const inner = range.getBoundingClientRect();
        const over = inner.width ? Math.max(box.left + parseFloat(cs.borderLeftWidth) - inner.left, inner.right - (box.right - parseFloat(cs.borderRightWidth))) : 0;
        return { name: el.className, over, scroll: el.scrollWidth - el.clientWidth, right: box.right };
      }));
      for (const c of cells) expect(c.over, `${gold} Gold: ${c.name} is not cut`).toBeLessThanOrEqual(0.5);
      for (const c of cells) expect(c.scroll, `${gold} Gold: ${c.name} scrolls no more than its tap margin`).toBeLessThanOrEqual(2);
      const all = await page.locator('.m-top > *').evaluateAll((els) => els.map((el) => ({ name: el.className, left: el.getBoundingClientRect().left, right: el.getBoundingClientRect().right })));
      for (const c of all) expect(c.left >= 0 && c.right <= size.width, `${gold} Gold: ${c.name} on screen`).toBe(true);
      const row = page.locator('.m-top > *');
      for (let i = 0; i + 1 < await row.count(); i++) expect(apart(await box(row.nth(i)), await box(row.nth(i + 1))), `${gold} Gold: top row ${i} apart`).toBe(true);
      await page.locator('.m-top').screenshot({ path: info.outputPath(`hold-${gold}-${size.width}.png`) });
      // The Reserve's words and figures share one line of the treasury's slip.
      await treasury.tap();
      const reserve = page.getByTestId('reserve-note').locator('.bd-row');
      await expect(reserve).toBeVisible();
      expect(await reserve.locator('span').first().evaluate((el) => { const r = document.createRange(); r.selectNodeContents(el); return new Set([...r.getClientRects()].map((x) => Math.round(x.top))).size; }), `${gold} Gold: the Reserve's words fit one line`).toBe(1);
      await page.screenshot({ path: info.outputPath(`treasury-${gold}-${size.width}.png`) });
      await page.getByRole('button', { name: 'Close breakdown' }).tap();
    }
  });
});
