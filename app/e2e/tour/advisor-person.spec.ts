// The advisor as a person you can ask (#4350): the question on the card, the answer, and where the figure waits.
import type { Page } from '@playwright/test';
import { coreFixture } from '../../src/test/coreFixture';
import { assaultFixture } from '../../src/test/assaultFixture';
import { openGame, openSaveFile } from '../autosave';
import { test, expect } from '../fixtures';
import { setMapSeed } from '../mapSeed';
import { endPlanning } from '../turnActions';
import { SIZES, aim, centred, parkMouse, selectThing, shot, type GameWindow, type Size } from './helpers';

const SAVE = 'sidebar-mid-t117.current.legatum.gz';
const open = (page: Page, url?: string) => openSaveFile(page, SAVE, { waitTurn: 117, timeout: 90_000, hints: true, seenHints: ['welcome', 'report'], url });
const deselect = (page: Page) => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
/** Puts every suggestion off, so the advisor has nothing to say. */
async function nothingToSay(page: Page) {
  const card = page.getByTestId('advisor');
  await expect(card).toBeVisible();
  await deselect(page);
  await expect(async () => {
    while (await card.isVisible()) await card.getByRole('button', { name: /^(Got it|Not now)/ }).first().click({ timeout: 2000 });
    await page.waitForTimeout(300);
    await expect(card).toBeHidden({ timeout: 100 });
  }).toPass({ timeout: 30_000 });
}
/** The figure waits just above the turn button, over none of the page's other controls. */
async function expectClear(page: Page, dock: string) {
  const figure = page.getByTestId('advisor-figure');
  await expect(figure).toBeVisible();
  const box = (await figure.boundingBox())!, turn = (await page.locator(dock).boundingBox())!;
  expect(box.y + box.height).toBeLessThanOrEqual(turn.y);
  const covered = await page.locator('.minimap, .left-dock > *, .leader-ribbon, .ms-side, .report').evaluateAll((els, b) => els.filter((el) => {
    const r = el.getBoundingClientRect();
    return r.width && r.left < b.x + b.width && r.right > b.x && r.top < b.y + b.height && r.bottom > b.y;
  }).map((el) => el.className), box);
  expect(covered).toEqual([]);
}

/** The conversation is whole, and his figure stands clear of its words. */
async function expectInWindow(page: Page) {
  const talk = (await page.getByTestId('advisor-talk').boundingBox())!, view = page.viewportSize()!;
  expect(talk.x).toBeGreaterThanOrEqual(0);
  expect(talk.y).toBeGreaterThanOrEqual(50);
  expect(talk.x + talk.width).toBeLessThanOrEqual(view.width);
  expect(talk.y + talk.height).toBeLessThanOrEqual(view.height);
}

for (const size of SIZES as readonly Size[]) test.describe(`the advisor is a person ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(120_000);
  test('waits above the turn button, clear of an open city, and opens the questions', async ({ page }) => {
    await open(page);
    await nothingToSay(page);
    await expectClear(page, '.hud-bottom-right');
    await shot(page, size, '01-waiting');
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
    });
    await page.waitForTimeout(600);
    await expectClear(page, '.hud-bottom-right');
    await shot(page, size, '02-waiting-city');
    await page.getByTestId('advisor-figure').click();
    await expect(page.getByRole('combobox')).toBeFocused();
    const talk = page.getByTestId('advisor-talk');
    await expect(talk).toContainText('What would you like to know?');
    await page.waitForTimeout(700);
    await shot(page, size, '02b-asked');
    // A written question, then one he offers after it: the first stays above.
    const first = talk.getByRole('option').first(), asked = (await first.locator('strong').textContent())!;
    await first.click();
    await expect(talk.locator('.command-typed')).toHaveText([asked]);
    await page.waitForTimeout(900);
    await shot(page, size, '02c-answer');
    await talk.locator('[role=option]:not(.command-show)').first().click();
    await expect(talk.locator('.command-typed')).toHaveCount(2);
    await page.waitForTimeout(900);
    await shot(page, size, '02d-second-answer');
    await expectInWindow(page);
    // Escape puts away what is on top, one thing at a time.
    // An open city hides the missions card.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.locator('.ms-side').getByText('See all').click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('objective-sheet')).toBeHidden();
    await expect(talk).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(talk).toBeHidden();
  });
  test('gives the keys back to whatever opened the conversation', async ({ page }) => {
    await open(page);
    const talk = page.getByTestId('advisor-talk'), card = page.getByTestId('advisor');
    await expect(card).toBeVisible();
    const seal = card.getByRole('button', { name: 'Ask your advisor' }), reply = page.getByTestId('advisor-reply');
    for (const way of [reply, seal, page.getByTestId('advisor-figure')]) {
      if (way !== reply && way !== seal) await nothingToSay(page);
      // A narrow card hides the seal behind his figure, and a routine card has nothing more to say.
      if (!await way.isVisible()) continue;
      await way.focus();
      await page.keyboard.press('Enter');
      await expect(page.getByRole('combobox')).toBeFocused();
      await page.keyboard.press('Escape');
      await expect(talk).toBeHidden();
      await expect(way).toBeFocused();
    }
  });
  test('stays on the screen from step to step, and each card opens in its final place', async ({ page }) => {
    await open(page);
    const card = page.getByTestId('advisor');
    await expect(card).toBeVisible();
    // Every frame: is he drawn, and where is the card?
    await page.evaluate(() => {
      const log = { gone: 0, flash: 0, cardSettle: 0, moves: {} as Record<string, string[]>, on: true };
      Object.assign(window, { advisorLog: log });
      let lastForm: 'figure' | 'card' | null = null;
      const look = () => {
        const drawn = (el: Element | null) => !!el && el.getBoundingClientRect().width > 0 && getComputedStyle(el).visibility !== 'hidden';
        const figure = document.querySelector('[data-testid=advisor-figure]');
        const aside = document.querySelector<HTMLElement>('[data-testid=advisor]');
        const hasFigure = drawn(figure), hasCard = drawn(aside), settlingCard = !!aside && aside.classList.contains('settling');
        if (hasFigure) {
          // While settling after an ordinary card (which hides the resting figure), he must not flash in (#5408).
          if (lastForm === 'card' && settlingCard) log.flash++;
          lastForm = 'figure';
        } else if (aside && hasCard) {
          lastForm = aside.classList.contains('beside') ? 'figure' : 'card';
        } else if (lastForm === 'card' && settlingCard) {
          log.cardSettle++;
        } else {
          log.gone++;
        }
        if (aside && hasCard) {
          const id = `${aside.dataset.advisorId}:${aside.querySelector('.advisor-step')?.textContent ?? ''}`, at = `${Math.round(aside.offsetLeft / 8)},${Math.round((aside.offsetTop + aside.offsetHeight) / 8)}`;
          const seen = log.moves[id] ??= [];
          if (seen.at(-1) !== at) seen.push(at);
        }
        if (log.on) requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    });
    for (let i = 0; i < 6; i++) {
      const before = await card.getAttribute('data-advisor-id').catch(() => null);
      await card.getByRole('button', { name: /^(Got it|Not now)/ }).first().click({ timeout: 2000 }).catch(() => {});
      await page.waitForTimeout(2200);
      if (!await card.isVisible() || before === await card.getAttribute('data-advisor-id')) break;
    }
    const log = await page.evaluate(() => { const l = (window as unknown as { advisorLog: { gone: number; flash: number; cardSettle: number; moves: Record<string, string[]>; on: boolean } }).advisorLog; l.on = false; return l; });
    expect(Object.keys(log.moves).length).toBeGreaterThan(1);
    // Two places at most: where it opened, and one move when the map or a panel changes.
    for (const [id, places] of Object.entries(log.moves)) expect(places.length, `${id}: ${places.join(' ')}`).toBeLessThanOrEqual(2);
    expect(log.flash).toBe(0);
    expect(log.gone).toBeLessThanOrEqual(2);
    // Ordinary-card transitions stay brief (~100 ms per step while settling) and never leave the screen blank indefinitely.
    expect(log.cardSettle).toBeLessThanOrEqual(60);
  });
  test('opens with his advice, not with a flash of his label or his bubble\'s tail', async ({ page }) => {
    await page.addInitScript(() => {
      const seen = { label: 0, tail: 0, card: 0, forms: [] as string[] };
      Object.assign(window, { openingFrames: seen });
      const opacity = (selector: string) => {
        const el = document.querySelector(selector), css = el && getComputedStyle(el);
        return css && css.visibility !== 'hidden' ? +css.opacity : 0;
      };
      const look = () => {
        const card = opacity('[data-testid=advisor]');
        const form = card > 0 && document.querySelector('[data-testid=advisor]')!.className;
        if (form && seen.forms.at(-1) !== form) seen.forms.push(form);
        if (opacity('.advisor-label') > 0) seen.label++;
        if (opacity('.advisor-tail') > card + 0.5) seen.tail++;
        if (card === 1) seen.card++;
        if (seen.card < 30) requestAnimationFrame(look);
      };
      requestAnimationFrame(look);
    });
    await openGame(page, coreFixture(assaultFixture().fixture), { turn: 2, timeout: 60_000, hints: true, seenHints: ['welcome', 'report', 'howToWin'] });
    const frames = () => page.evaluate(() => (window as unknown as { openingFrames: { label: number; tail: number; card: number; forms: string[] } }).openingFrames);
    await expect.poll(async () => (await frames()).card, { timeout: 20_000 }).toBe(30);
    // One card, in one form: not a plain card that turns into the bubble.
    expect(await frames()).toEqual({ label: 0, tail: 0, card: 30, forms: [expect.any(String)] });
  });
  test('his words make way for a battle forecast', async ({ page }) => {
    const { fixture, open: rival } = assaultFixture();
    await openGame(page, coreFixture(fixture), { turn: 2, timeout: 60_000, hints: true, seenHints: ['welcome', 'report', 'howToWin'] });
    await selectThing(page, 'unit', rival.first);
    await centred(page, rival.first);
    const card = page.getByTestId('advisor'), forecast = page.locator('.forecast');
    await expect(card).toBeVisible();
    // At 1000x600 his bubble has no room, so his words are an ordinary card, standing where he would (#4780).
    if (size.width > 1000) await expect(card).toHaveClass(/beside/);
    await aim(page, rival.pos, forecast);
    await expect(card).toBeHidden();
    await expect(page.locator('.advisor-tail')).toBeHidden();
    await expect(page.getByTestId('advisor-ring')).toBeHidden();
    // In that ordinary card's place, nothing of him is behind the forecast.
    if (size.width > 1000) await expect(page.getByTestId('advisor-figure')).toBeVisible();
    await shot(page, size, '04-forecast');
    await parkMouse(page);
    await expect(forecast).toHaveCount(0);
    await expect(card).toBeVisible();
  });
  test('waits above the turn box in the desktop frame', async ({ page }) => {
    await open(page, '/?client=wasm&desk=1');
    await nothingToSay(page);
    await expectClear(page, '.d-turnbox');
    await shot(page, size, '03-waiting-desk');
  });
  test('answers why a Settler goes there, and again a turn later', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '4545');
    await page.getByRole('button', { name: /^Start game/ }).click();
    const card = page.getByTestId('advisor'), ask = page.getByTestId('advisor-reply'), bar = page.getByTestId('advisor-talk');
    for (const turn of [1, 2]) {
      await expect(page.getByTestId('turn-number')).toHaveText(String(turn), { timeout: 60_000 });
      await expect(card).toBeVisible();
      // Render only: a game opens with no Settler, so the player's Scout stands in for a new one.
      await page.evaluate(() => {
        const game = (window as unknown as GameWindow).legatum, s = game.getState(), views = structuredClone(s.views!), v = views[s.seat];
        const settler = v.units.find((u) => u.owner === v.me && u.kind === 'Scout')!;
        Object.assign(settler, { kind: 'Settler', military: false, created_turn: v.turn });
        game.setState({ views });
        game.getState().select({ kind: 'unit', id: settler.id });
      });
      // Put off whatever comes before it.
      await expect(async () => {
        if (!await ask.filter({ hasText: /^Why (settle here|move there)/ }).isVisible()) await card.getByRole('button', { name: /^(Got it|Not now|Continue)/ }).first().click({ timeout: 1000 });
        await expect(ask).toHaveText(/^Why (settle here|move there)\?$/, { timeout: 300 });
      }).toPass({ timeout: 30_000, intervals: [50] });
      await expect(ask).toHaveText(/^Why (settle here|move there)\?$/);
      await expect(page.getByTestId('advisor-ring')).toBeVisible();
      await expect(card).toBeVisible();
      await page.waitForTimeout(600);
      await shot(page, size, `04-settler-${turn}`);
      // Nothing lies over any of the card's buttons.
      expect(await card.getByRole('button').evaluateAll((all) => all.filter((b) => {
        const r = b.getBoundingClientRect();
        return r.width > 0 && !b.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
      }).map((b) => b.textContent))).toEqual([]);
      const question = (await ask.textContent())!;
      await ask.click();
      await expect(bar).toContainText(question);
      if (question === 'Why settle here?') await expect(bar).toContainText('can change as you explore');
      await expect(page.getByRole('combobox')).toBeFocused();
      await page.waitForTimeout(900);
      // Not `shot`: its text check trips on the bar's own spaced key hints.
      await page.screenshot({ path: `test-results/advisor-answer-${size.name}-${turn}.png` });
      await expect(bar.getByText('can change as you explore')).toBeInViewport({ ratio: 1 });
      await page.keyboard.press('Escape');
      await expect(bar).toBeHidden();
      if (turn === 1) await endPlanning(page);
    }
  });
});
