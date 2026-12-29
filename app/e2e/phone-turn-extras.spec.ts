// The phone shell's turn and menu leftovers (issue 2136; docs/design/phone-native/02-spec.md, sections 9, 12 and 13):
// Load an earlier turn is a page with the chosen turn marked in ink; the faction goal is a This turn row whose confirm
// is a plate; a turn that will not finish is a plate with the safe choice first. None opens a desktop dialog.
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { listedGameName } from './listedName';
import { setMapSeed } from './mapSeed';
import type { GameWindow } from './tour/helpers';
import { withWorldAges } from '../src/test/vpV2Fixture';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const SHOTS = process.env.LEGATUM_SHOTS;
const state = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { turn: s.views?.[s.seat]?.turn ?? 0 }; });

async function startGame(page: Page, people?: string, advisor = false) {
  // With the advisor on, the opening lessons are marked read so the situational tip is the one that shows.
  await page.addInitScript((advisor) => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify(advisor
    ? { enabled: true, seen: ['welcome', 'report', 'howToWin', 'researchQueue'], practice: {}, tips: {}, locks: {} } : { enabled: false, seen: [] })), advisor);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
  await setMapSeed(page, '424242');
  if (people) {
    await page.getByRole('button', { name: /^You play: / }).tap();
    await page.getByTestId('people-roster').getByRole('button', { name: new RegExp(`^${people}\\b`) }).tap();
    await page.getByRole('button', { name: `Play as ${people}` }).tap();
  }
  await page.getByRole('button', { name: /^Start game/ }).tap();
  await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
  await expect.poll(async () => (await state(page)).turn).toBe(1);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
}

/** Stage a ready Age card (the Tribute, 1 VP) on the live view, render only; returns the view it replaced. */
async function stageVp(page: Page) {
  const base = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return structuredClone(s.views![s.seat]!); });
  await page.evaluate((v) => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) }); }, withWorldAges(base));
  return base;
}

/** The control at a point is the one we mean to tap (nothing covers it). */
async function uncovered(locator: ReturnType<Page['locator']>) {
  const box = (await locator.boundingBox())!;
  expect(await locator.evaluate((el, [x, y]) => { const hit = document.elementFromPoint(x, y); return !!hit && (el === hit || el.contains(hit)); }, [box.x + box.width / 2, box.y + box.height / 2])).toBe(true);
}

/** Ink-filled controls on the top surface (one call to action per state); a page or plate covers the map's own. */
const filled = (scope: ReturnType<Page['locator']>) => scope.locator('[data-primary-action]:visible, .m-btn.pri:visible, .m-go:visible, .m-plate-go:visible').count();
const noSideways = async (page: Page) => expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`Turn and menu leftovers at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('watching AI empires, the turn number opens the Turn report alone: nothing asks for orders', async ({ page }) => {
    test.setTimeout(180_000);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^(Single Player|New game)/ }).tap();
    await setMapSeed(page, '424242');
    const watch = page.getByRole('radio', { name: 'Watch', exact: true });
    if (!await watch.isVisible()) await page.getByRole('button', { name: /^More options/ }).tap();
    await watch.tap();
    await page.getByRole('button', { name: 'Watch AI vs AI' }).tap();
    await expect(page.getByTestId('playback-bar')).toBeVisible({ timeout: 60_000 });
    const sheet = page.getByTestId('this-turn-sheet');
    const onlyReport = async (shot: string) => {
      await page.locator('.m-turn').tap();
      await expect(sheet.getByRole('heading', { name: 'Turn report' })).toBeVisible();
      await expect(sheet.locator('[role=tablist], footer, [data-testid=goal-row], .m-orders')).toHaveCount(0);
      await expect(sheet).not.toContainText(/needs? (you|orders)|Ready|End turn|Next:/);
      await noSideways(page);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/watch-report-${shot}-${size.width}.png` });
      await sheet.getByRole('button', { name: 'Close Turn report' }).tap();
      await expect(sheet).toHaveCount(0);
    };
    await onlyReport('start');
    const step = async (turn: number) => {
      await page.getByTestId('playback-forward').tap();
      await expect.poll(async () => (await state(page)).turn, { timeout: 90_000 }).toBe(turn);
      await expect(page.locator('.m-turn')).toBeVisible({ timeout: 30_000 });
    };
    await step(2);
    await onlyReport('one');
    await step(3);
    await onlyReport('god');
    // God view knows every empire: none is "not met yet".
    await page.locator('.m-race').tap();
    await expect(page.locator('[data-testid^="race-row-"]')).toHaveCount(6);
    if (SHOTS) { await page.waitForTimeout(400); await page.screenshot({ path: `${SHOTS}/watch-race-god-${size.width}.png` }); }
    await page.getByRole('button', { name: 'Close the Victory race' }).tap();
    await expect(page.getByTestId('race-page')).toHaveCount(0);
    // Following one empire, too.
    await page.getByTestId('playback-perspective').tap();
    await page.getByTestId('perspective-sheet').getByRole('radio').nth(1).tap();
    await onlyReport('empire');
    // The Victory race names every empire, with nothing to offer or answer (issue 2693).
    await page.locator('.m-race').tap();
    const race = page.getByTestId('race-page');
    await expect(race).toBeVisible();
    await expect(race).not.toContainText(/\byou\b|\byour\b|Peace|Alliance/i);
    await expect(race.getByTestId('race-tab-deals')).toHaveCount(0);
    await noSideways(page);
    if (SHOTS) { await page.waitForTimeout(400); await page.screenshot({ path: `${SHOTS}/watch-race-${size.width}.png` }); }
    const row = race.locator('button.m-vr-row').first();
    const name = await row.locator('.m-vr-name').innerText();
    await row.tap();
    await expect(race.getByTestId('ledger-head').locator('.m-vr-name')).toHaveText(name);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/watch-ledger-${size.width}.png` });
    await race.getByRole('button', { name: 'Close the Victory race' }).tap();
    await expect(race).toHaveCount(0);
    // Closed on an older turn, it opens again on the latest.
    await page.locator('.m-turn').tap();
    await sheet.getByRole('button', { name: /^Previous turn/ }).tap();
    await expect(sheet.locator('[data-report-turn="1"]')).toBeVisible();
    await sheet.getByRole('button', { name: 'Close Turn report' }).tap();
    await page.locator('.m-turn').tap();
    await expect(sheet.locator('[data-report-turn="2"]')).toBeVisible();
    // The arrow with nowhere to go is greyed.
    const ink = (name: RegExp) => sheet.getByRole('button', { name }).locator('.icon').evaluate((e) => getComputedStyle(e).color);
    expect(await ink(/^This is the latest report/)).not.toBe(await ink(/^Previous turn/));
    await sheet.getByRole('button', { name: 'Close Turn report' }).tap();
    // Opening it while the game plays pauses, so the report holds still.
    await page.getByTestId('playback-play').tap();
    await page.locator('.m-turn').tap();
    await expect(sheet).toBeVisible();
    expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().observer.playing)).toBe(false);
  });

  test('Load an earlier turn is a page: the turns played again are named and the chosen turn is marked in ink', async ({ page }) => {
    test.setTimeout(180_000);
    await startGame(page);
    // End turn 1 (a second tap), so turn 1 is kept to go back to.
    await page.locator('.m-turn').tap();
    const anyway = page.getByTestId('phone-end-anyway');
    // A double tap never ends the turn: the second tap, 80 ms after the first, is ignored and the button stays armed.
    const y = async () => (await anyway.boundingBox())!.y;
    await expect.poll(async () => { const a = await y(); await page.waitForTimeout(120); return (await y()) === a; }).toBe(true);
    const b = (await anyway.boundingBox())!;
    await page.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2);
    await page.waitForTimeout(80);
    await page.touchscreen.tap(b.x + b.width / 2, b.y + b.height / 2);
    await page.waitForTimeout(150);
    expect((await state(page)).turn).toBe(1);
    await expect(anyway).toHaveText('Tap again to end turn');
    // A deliberate second tap, past the guard, ends it.
    await page.waitForTimeout(400);
    await anyway.tap();
    await expect.poll(async () => (await state(page)).turn, { timeout: 90_000 }).toBe(2);
    await expect(page.locator('.m-turn')).toBeVisible({ timeout: 30_000 });

    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-earlier').tap();
    const pageEl = page.locator('dialog[data-testid="earlier-turn-page"][open]');
    await expect(pageEl).toBeVisible();
    // No desktop dialog behind it.
    await expect(page.locator('[data-testid="earlier-turn"]')).toHaveCount(0);
    await expect(pageEl.locator('h1')).toHaveText('Load an earlier turn');
    const rows = pageEl.getByRole('radio');
    await expect(rows).toHaveCount(1);
    await expect(rows.first()).toHaveAttribute('aria-checked', 'true');
    // Each row's second line helps choose: the year and how long ago it was saved.
    await expect(rows.first().locator('small')).toHaveText(/ · (just now|\d+ min ago)$/);
    // Marked in ink: the chosen turn's mark is filled with the ink colour.
    const ink = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--ink').trim());
    const mark = await rows.first().locator('.m-pick-mark').evaluate((el) => getComputedStyle(el).backgroundColor);
    expect(mark).not.toBe('rgba(0, 0, 0, 0)');
    expect(ink).not.toBe('');
    await expect(pageEl.getByTestId('earlier-forecast')).toHaveText('Turn 1 is played again. What you did in it is lost.');
    // Orders already given this turn go too: the dock says so, and its button stays on screen.
    await page.evaluate(() => (window as unknown as { legatum: { setState(s: object): void } }).legatum.setState({ orders: [[{ type: 'SkipUnit', unit: 1 }]] }));
    await expect(pageEl.getByTestId('earlier-forecast')).toHaveText('Turn 1 is played again. What you did in it, and your orders this turn, are lost.');
    await expect(pageEl.getByRole('button', { name: 'Go back to turn 1' })).toBeInViewport({ ratio: 1 });
    const go = pageEl.getByRole('button', { name: 'Go back to turn 1' });
    await expect(go).toBeVisible();
    expect(await filled(pageEl)).toBe(1);
    expect((await rows.first().boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await noSideways(page);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/earlier-${size.width}.png` });

    // Back keeps playing, and so does Escape.
    await pageEl.getByRole('button', { name: 'Keep playing' }).tap();
    await expect(pageEl).toHaveCount(0);
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-earlier').tap();
    await expect(pageEl).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(pageEl).toHaveCount(0);

    // Going back opens turn 1 at its start.
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-earlier').tap();
    await uncovered(go);
    await go.tap();
    await expect.poll(async () => (await state(page)).turn, { timeout: 60_000 }).toBe(1);
    await expect(pageEl).toHaveCount(0);
  });

  test('VP available is a row, and an armed end button says so in ink with the row kept in view', async ({ page }) => {
    test.setTimeout(120_000);
    await startGame(page);
    await stageVp(page);
    await page.locator('.m-turn').tap();
    const sheet = page.getByTestId('this-turn-sheet');
    const row = sheet.getByTestId('points-row');
    await expect(row).toContainText('+1 VP available');
    await expect(row).toContainText('Pay the Tribute');
    const anyway = sheet.getByTestId('phone-end-anyway');
    await anyway.tap();
    await expect(anyway).toHaveText('Tap again to end turn');
    const vp = sheet.getByTestId('end-turn-why-vp');
    await expect(vp).toHaveText('+1 VP available: pay the Tribute.');
    // An opportunity, not a problem: ink, and no accent line beside it when nobody is away.
    expect(await vp.evaluate((el) => { const probe = document.createElement('i'); probe.style.color = 'var(--ink)'; el.after(probe); const c = getComputedStyle(probe).color; probe.remove(); return getComputedStyle(el).color === c; })).toBe(true);
    await expect(sheet.getByTestId('end-turn-why')).toHaveCount(0);
    // The foot grew: the row it is about is still in view above it.
    await expect.poll(async () => { const r = (await row.boundingBox())!, f = (await vp.boundingBox())!; return r.y >= 0 && r.y + r.height <= f.y + 1; }).toBe(true);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/vp-waiting-${size.width}.png` });
  });

  test('the faction goal is a This turn row, and its confirm is a plate with one filled button', async ({ page }) => {
    test.setTimeout(150_000);
    await startGame(page, 'Egypt');
    // The tomb, as a mission that asks for it offers it.
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.set({ views: s.views!.map((x, i) => (i !== s.seat ? x : {
        ...x, actions: { ...x.actions, tomb: { working: false, turns: 0, target: 15, site: x.cities.find((c) => c.owner === x.me)!.id, tomb: null, blocker: null } },
        faction_goal: { value: 0, target: 15, label: '15 turns of work, not started', live: false, done: false },
      } as typeof x)) });
    });
    await page.locator('.m-turn').tap();
    const sheet = page.getByTestId('this-turn-sheet');
    const row = sheet.getByTestId('goal-row');
    await expect(row).toHaveAttribute('data-goal-row', 'action');
    await expect(row.locator('b')).toHaveText('Build the Royal Tomb');
    await expect(row).toContainText(/\+\d+ VP/);
    await expect(row.locator('small')).toHaveText('15 turns of work, not started');
    expect((await row.locator('.m-row').boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await expect(page.locator('.m-legacy-extras .goal-action')).toHaveCount(0);
    await row.locator('.m-row').tap();
    await expect(sheet).toHaveCount(0);

    const plate = page.getByTestId('goal-plate');
    await expect(plate).toHaveAttribute('data-ready', 'true');
    await expect(page.locator('dialog.goal-dialog')).toHaveCount(0);
    await expect(plate.locator('h1')).toHaveText('Build the Royal Tomb?');
    await expect(plate.getByTestId('goal-lines')).toContainText(/building and growing for 15 turns/);
    await expect(plate.getByTestId('goal-lines')).toContainText(/Once built: \+\d+ VP while you hold /);
    // The kicker names the goal; the VP is said once, in the gain line.
    await expect(plate.locator('.m-goal-kick')).not.toContainText('VP');
    // Not now is the safe choice: ink, not red.
    expect(await plate.getByTestId('goal-not-now').evaluate((el) => { const probe = document.createElement('i'); probe.style.color = 'var(--ink-2)'; el.after(probe); const c = getComputedStyle(probe).color; probe.remove(); return getComputedStyle(el).color === c; })).toBe(true);
    await expect(plate.getByTestId('goal-cities')).toContainText('Memphis');
    expect(await filled(plate)).toBe(1);
    const confirm = plate.getByTestId('goal-confirm');
    await expect(confirm).toHaveText('Build the Royal Tomb');
    // The whole plate fits: nothing under 12 px, nothing sideways, its buttons on screen.
    await noSideways(page);
    const small = await plate.evaluate((el) => [...el.querySelectorAll<HTMLElement>('*')].filter((e) => e.childNodes.length && [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim()) && parseFloat(getComputedStyle(e).fontSize) < 12).map((e) => e.textContent));
    expect(small).toEqual([]);
    const box = (await confirm.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(size.height);
    expect(box.height).toBeGreaterThanOrEqual(44);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/goal-plate-${size.width}.png` });

    // Not now puts it away; Escape too.
    await plate.getByTestId('goal-not-now').tap();
    await expect(plate).toHaveCount(0);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ goalDialog: 'Tomb' }));
    await expect(plate).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(plate).toHaveCount(0);

    // Ordering it: the row then says it is ordered, with × to cancel.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ goalDialog: 'Tomb' }));
    // The plate is hidden until its pictures decode (data-ready): wait before hit-testing its button.
    await expect(plate).toHaveAttribute('data-ready', 'true');
    await uncovered(confirm);
    await confirm.tap();
    await expect(plate).toHaveCount(0);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ notice: null }));
    await page.locator('.m-turn').tap();
    await expect(row).toHaveAttribute('data-goal-row', 'ordered');
    await expect(row).toContainText('Happens when the turn ends');
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/goal-ordered-${size.width}.png` });
    await row.getByRole('button', { name: 'Cancel the order' }).tap();
    await expect(row).toHaveAttribute('data-goal-row', 'action');
  });

  test('a faction act: the Next plaque names it whole, and the advisor rings the closed Turn medallion, then the goal row', async ({ page }) => {
    test.setTimeout(150_000);
    await startGame(page, 'Russia', true);
    // Scorched Earth ready, its VP enough to reach the target (the window the decision and the tip use).
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), views = s.views!.slice(), v = structuredClone(views[s.seat]!);
      v.actions = { ...(v.actions ?? {}), scorched_earth: { required: 6, standing: 9, improvements: 9, strategic_deposits: 0, blocker: null } } as typeof v.actions;
      const mine = v.standings.find((t) => t.team === v.team)!;
      mine.vp = mine.target - 1;
      // Strategy tips start on turn 3 (advisorTips.ts::strategyTip).
      v.turn = 3;
      views[s.seat] = v;
      store.setState({ views });
    });
    // The decision: the Next plaque names the act whole at 320 (it was cut to "Enact Scorched Ear…"), and the advisor's
    // one line names the plaque.
    const next = page.locator('.m-next');
    await expect(next.locator('b')).toHaveText('Scorched Earth');
    expect(await next.locator('b').evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    const card = page.getByTestId('advisor');
    await expect(card).toContainText('Tap Scorched Earth.');
    const oneLine = () => card.locator('.advisor-step').evaluate((el) => Math.round(el.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight)));
    expect(await oneLine()).toBeLessThanOrEqual(1);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/goal-decision-${size.width}.png` });

    // Once the decision is put off, the tip: its ring sits on the closed Turn medallion, then on the goal row.
    await card.getByRole('button', { name: 'Not now' }).tap();
    await expect(card).toHaveAttribute('data-advisor-control', 'goalAction');
    // gate-allow: the shell goal tip still reads 'Tap Turn N' without a clock; the source now builds it from turnClock.
    await expect(card).toContainText('Tap Turn 3 for +2\u00a0VP.');
    expect(await oneLine()).toBeLessThanOrEqual(1);
    const ring = page.getByTestId('advisor-ring');
    const inside = (sel: string) => ring.evaluate((el, sel) => {
      const r = el.getBoundingClientRect(), t = document.querySelector(sel)!.getBoundingClientRect();
      return Math.abs((r.left + r.right) / 2 - (t.left + t.right) / 2) < 4 && Math.abs((r.top + r.bottom) / 2 - (t.top + t.bottom) / 2) < 4;
    }, sel);
    await expect.poll(() => inside('.m-turn')).toBe(true);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/goal-tip-closed-${size.width}.png` });
    await page.locator('.m-turn').tap();
    // Put off, the act still stands in This turn as its decision row (or, once the offer is seen, the goal row).
    const rowSel = '[data-testid="goal-row"] button.m-row, [data-goal-decision] button.m-row';
    await expect(page.locator(rowSel)).toBeVisible();
    await expect.poll(() => inside(rowSel)).toBe(true);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/goal-tip-open-${size.width}.png` });
  });

  test('a turn that will not finish is a plate: the safe choice first and filled, the destructive one says what it does', async ({ page }) => {
    test.setTimeout(120_000);
    await startGame(page);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ turnFailure: { cleared: false } }));
    const plate = page.getByTestId('turn-failure');
    await expect(plate).toHaveAttribute('data-ready', 'true');
    await expect(page.locator('dialog[data-testid="turn-failure"]')).toHaveCount(0);
    await expect(plate.locator('h1')).toHaveText('This turn will not finish');
    const save = plate.getByTestId('failure-save');
    const clear = plate.getByTestId('failure-clear');
    await expect(save).toHaveText('Save and report');
    await expect(clear).toHaveText('End the turn with my orders cleared');
    // The safe choice comes first, is the one filled button, and has the focus.
    expect((await save.boundingBox())!.y).toBeLessThan((await clear.boundingBox())!.y);
    expect(await filled(plate)).toBe(1);
    await expect(save).toBeFocused();
    // The destructive link is red; the painting is greyed.
    expect(await clear.evaluate((el) => { const probe = document.createElement('i'); probe.style.color = 'var(--bad)'; el.after(probe); const c = getComputedStyle(probe).color; probe.remove(); return getComputedStyle(el).color === c; })).toBe(true);
    expect(await plate.locator('.m-plate-art').evaluate((el) => getComputedStyle(el).filter)).toContain('grayscale');
    await noSideways(page);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/turn-failure-${size.width}.png` });
    // × and Escape put it away.
    await uncovered(plate.getByRole('button', { name: 'Close' }));
    await plate.getByRole('button', { name: 'Close' }).tap();
    await expect(plate).toHaveCount(0);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ turnFailure: { cleared: true } }));
    await expect(plate).toBeVisible();
    // Failing again without orders: nothing left to clear.
    await expect(clear).toHaveCount(0);
    await page.keyboard.press('Escape');
    await expect(plate).toHaveCount(0);
  });
});

// Online: the host plays on a phone (the shell turns on once its window is phone-sized), the guest on a desktop. Each
// seat is a This turn row; once the guest is away, ending the turn takes a second tap that says who is away and what
// that means, in This turn, never a review dialog. Through the real relay under wrangler dev.
/** Give every unit, city and research an order, so the plaque reads Ready (nothing left to decide). */
async function clearDecisions(page: Page) {
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState();
    const v = s.views![s.seat]!;
    s.editOrders((o) => {
      const out = [...o];
      for (const u of v.units.filter((u) => u.owner === v.me)) out.push({ type: 'SleepUnit', unit: u.id });
      for (const c of v.cities.filter((c) => c.owner === v.me && !c.detail?.producing)) {
        const opt = c.detail?.options[0];
        if (opt) out.push({ type: 'SetProduction', city: c.id, item: opt.item });
      }
      const tech = v.research.current ? null : v.research.available.find((t) => t.researchable);
      if (tech) out.push({ type: 'SetResearch', tech: tech.tech });
      return out;
    });
    s.select(null);
  });
}

async function startOnline(host: Page, guest: Page) {
  await host.addInitScript(() => {
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  });
  await host.goto('/?client=wasm');
  await host.getByRole('button', { name: /^Multiplayer/ }).click();
  await host.getByLabel('Your name', { exact: true }).fill('Ada');
  await host.getByRole('button', { name: /^Host Game/ }).click();
  await expect(host.getByRole('heading', { name: 'Game room', exact: true })).toBeVisible();
  const small = host.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ });
  await small.click();
  await setMapSeed(host, '9001');
  await guest.goto('/?client=wasm');
  await guest.getByRole('button', { name: /^Multiplayer/ }).click();
  await guest.getByRole('button', { name: /^Join Game/ }).click();
  const row = guest.locator('.online-room').filter({ hasText: await listedGameName(host) });
  await expect(row).toHaveCount(1, { timeout: 20_000 });
  await row.getByRole('button', { name: /^Join/ }).click();
  await guest.getByLabel('Your name', { exact: true }).fill('Alice');
  await guest.getByRole('button', { name: /^Ready Lock/ }).click();
  const start = host.getByRole('button', { name: /^Start game/ });
  await expect(start).toBeEnabled();
  await start.click();
  for (const page of [host, guest]) await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
}

for (const size of SIZES) test.describe(`Online seats and the away review at ${size.width}×${size.height}`, () => {
  test.use({ viewport: { width: 1440, height: 900 }, hasTouch: true });

  test('each seat is a This turn row, and ending without an away player is a second tap with the reason', async ({ page: host, guestPage: guest, relay: _relay }) => {
    test.setTimeout(180_000);
    await startOnline(host, guest);
    await host.setViewportSize(size);
    await expect(host.locator('.m-shell')).toBeAttached({ timeout: 20_000 });
    const gotIt = host.getByRole('button', { name: 'Got it', exact: true });
    if (await gotIt.count()) await gotIt.click();
    await host.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));

    await host.locator('.m-turn').tap();
    const sheet = host.getByTestId('this-turn-sheet');
    await expect(sheet).toBeVisible();
    // No desktop seat list: each seat is a row with its portrait, its name and how it stands.
    await expect(host.locator('.seats')).toHaveCount(0);
    const mine = sheet.getByTestId('online-seat-0'), alice = sheet.getByTestId('online-seat-1');
    await expect(mine).toContainText('You');
    await expect(mine).toContainText('Planning');
    // Your own row names only your empire.
    await expect(mine.locator('small')).toHaveText(/^[A-Z][a-z]+$/);
    await expect(alice.locator('b')).toHaveText('Alice');
    await expect(alice).toContainText('online');
    await expect(alice.locator('.m-portrait')).toBeVisible();
    expect((await alice.locator('.m-row').boundingBox())!.height).toBeGreaterThanOrEqual(44);
    await noSideways(host);
    await sheet.getByRole('button', { name: 'Close This turn' }).tap();

    // The guest steps away: the host's row says so, and the host may open the seat (asked by a second tap).
    await guest.goto('about:blank');
    // The map is never silent about it: a plaque on the supply rail (not the desktop's floating banner) opens This turn.
    const plaque = host.getByTestId('away-plaque');
    await expect(plaque).toHaveText('Alice away', { timeout: 30_000 });
    await expect(host.getByTestId('away-banner')).toHaveCount(0);
    expect((await plaque.boundingBox())!.x + (await plaque.boundingBox())!.width).toBeLessThanOrEqual(size.width);
    if (SHOTS) await host.screenshot({ path: `${SHOTS}/online-plaque-${size.width}.png` });
    // One rail: beside a faction readout (Egypt's Tomb while the work is on), the plaque never overlaps it or the edge.
    const before = await host.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); const v = s.views![s.seat]!;
      s.set({ views: s.views!.map((x, i) => (i === s.seat ? { ...x, actions: { ...x.actions, tomb: { working: true, turns: 3, target: 15 } } } as typeof x : x)) });
      return v; });
    const tomb = host.getByTestId('tomb-readout');
    await expect(tomb).toBeVisible();
    const [a, b] = [(await tomb.boundingBox())!, (await plaque.boundingBox())!];
    expect(a.x + a.width <= b.x || b.x + b.width <= a.x || a.y + a.height <= b.y || b.y + b.height <= a.y).toBe(true);
    expect(Math.max(a.x + a.width, b.x + b.width)).toBeLessThanOrEqual(size.width);
    if (SHOTS) await host.screenshot({ path: `${SHOTS}/online-rail-${size.width}.png` });
    await host.evaluate((v) => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) }); }, before);
    await uncovered(plaque);
    await plaque.tap();
    await expect(sheet).toBeVisible();
    await expect(alice).toContainText(/Away/);
    // The plaque names Alice: This turn opens with her row in view.
    await expect(alice).toBeInViewport({ ratio: 0.95 });
    await expect.poll(async () => (await alice.boundingBox())!.y + (await alice.boundingBox())!.height <= (await sheet.getByTestId('phone-end-anyway').boundingBox())!.y + 1).toBe(true);
    const open = alice.getByRole('button', { name: "Open Alice's seat" });
    await expect(open).toHaveText('Open seat');
    await open.tap();
    // Armed: the label stays, and the row says what the second tap does.
    await expect(alice.locator('.m-seat-act')).toHaveText('Open seat');
    await expect(alice.locator('.m-seat-act')).toHaveClass(/armed/);
    await expect(alice.locator('small')).toHaveText("Tap Open seat again: another player can take Alice's seat");

    // End turn anyway, with a player away: the first tap arms it and says who is away, in the sheet's foot.
    const anyway = sheet.getByTestId('phone-end-anyway');
    await anyway.tap();
    await expect(anyway).toHaveText('Tap again to be ready');
    await expect(sheet.getByTestId('end-turn-why')).toHaveText(/^Alice is not connected, so .*India|^Alice is not connected, so /);
    // The reason line grows the foot; Alice's row stays in view above it.
    await expect.poll(async () => (await alice.boundingBox())!.y + (await alice.boundingBox())!.height <= (await sheet.getByTestId('end-turn-why').boundingBox())!.y + 1).toBe(true);
    await expect(host.locator('dialog[open]')).toHaveCount(0);
    if (SHOTS) await host.screenshot({ path: `${SHOTS}/online-away-${size.width}.png` });
    await host.keyboard.press('Escape');
    await expect(sheet).toHaveCount(0);

    // A player away and VP available: two reasons, one line each (the problem in the accent, the opportunity in ink).
    const unstaged = await stageVp(host);
    await host.locator('.m-turn').tap();
    await anyway.tap();
    await expect(anyway).toHaveText('Tap again to be ready');
    const awayWhy = sheet.getByTestId('end-turn-why'), vpWhy = sheet.getByTestId('end-turn-why-vp');
    await expect(awayWhy).toContainText('Alice is not connected');
    await expect(awayWhy).not.toContainText('VP');
    await expect(vpWhy).toHaveText('+1 VP available: pay the Tribute.');
    expect((await awayWhy.boundingBox())!.y + (await awayWhy.boundingBox())!.height).toBeLessThanOrEqual((await vpWhy.boundingBox())!.y + 1);
    expect(await awayWhy.evaluate((el) => getComputedStyle(el).color)).not.toBe(await vpWhy.evaluate((el) => getComputedStyle(el).color));
    if (SHOTS) await host.screenshot({ path: `${SHOTS}/online-away-vp-${size.width}.png` });
    await host.keyboard.press('Escape');
    await expect(sheet).toHaveCount(0);
    await host.evaluate((v) => { const s = (window as unknown as GameWindow).legatum.getState(); s.set({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) }); }, unstaged);

    // Ready on the plaque, with nothing left to decide, opens This turn already armed with the reason: no dialog.
    await clearDecisions(host);
    const ready = host.locator('.m-next.plain').filter({ hasText: 'Ready' });
    await expect(ready).toBeVisible();
    const box = (await ready.boundingBox())!;
    const at = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
    // A quick double tap on the plaque never readies: the second tap lands on the armed button and is ignored.
    await host.touchscreen.tap(at.x, at.y);
    await expect(sheet).toBeVisible();
    await host.touchscreen.tap(at.x, at.y);
    const foot = sheet.getByTestId('phone-ready');
    await expect(foot).toHaveText('Tap again to be ready');
    expect(await foot.evaluate((el, p) => el.contains(document.elementFromPoint(p.x, p.y)), at)).toBe(true);
    expect(await host.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return !!s.ready[s.seat]; })).toBe(false);
    await expect(sheet.getByTestId('end-turn-why')).toContainText('Alice is not connected');
    await expect(host.locator('dialog[open], .end-turn-confirmation')).toHaveCount(0);
    // A deliberate second tap ends planning, and the host plays on without Alice.
    await host.waitForTimeout(450);
    await foot.tap();
    await expect(host.getByTestId('turn-number')).toHaveText('2', { timeout: 60_000 });
  });
});
