import { expectSidebarGlance, revealSidebar } from '../sidebarAssertions';
// Screen tour, faction goals and signature mechanics. One of the domain slices of the old e2e/screen-tour.spec.ts; run it alone with
// `npx playwright test e2e/tour/factions`. Shots land in test-results/screen-tour/<size>/factions/.
import { test, expect, soloContext } from '../fixtures';
import { disableHints } from '../autosave';
import { endPlanning } from '../turnActions';
import { openRivals } from '../rivalsDrawer';
import { FACTION_INFO, RULES, TECHS } from '../../src/data';
import { contextFromViews, formatEvents } from '../../src/format';
import { coreFixture } from '../../src/test/coreFixture';
import { wallsFixture } from '../../src/test/wallsFixture';
import { forgeWallsFixture } from '../../src/test/forgeWallsFixture';
import { broadcastCoreSave, broadcastState, freeTechsCoreSave, retireCoreSave, sakokuCoreSave, sakokuState, swarmState, wildClearedCoreSave, wildCoreSave, wildState } from '../../src/test/goalActionsFixture';
import { researchFixture } from '../../src/test/researchFixture';
import { SIZES, centred, dismissCelebrations, expectDockWhole, expectRaceWhole, closeLedger, frameHall, ledgerGoal, loadFixture, openReport, parkMouse, primaries, selectThing, shot, showMoment, stageHallReport, type GameWindow } from './helpers';

// Each test starts from its own save, so tests can run on separate workers.
test.describe.configure({ mode: 'parallel' });

for (const size of SIZES) test.describe(`screen tour ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });


  // Germany's live Foundry goal and Byzantium's Walls of Constantinople.
  test('Germany: five Ruhr Foundries score the live goal', async ({ page }) => {
    const forge = forgeWallsFixture('Germany');
    await loadFixture(page, coreFixture(forge.fixture), forge.fixture.turn);
    await selectThing(page, 'city', forge.capital);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '90a-germany-city-without-foundry');
    await selectThing(page, 'city', forge.forged[0]);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '90b-germany-city-with-foundry');
    await expect((await ledgerGoal(page, { mine: true })).locator('.vh-meter')).toContainText('4 of 5 Ruhr Foundries');
    await shot(page, size, '90c-germany-goal-meter');
    await closeLedger(page);
  });

  test('Byzantium: the Walls of Constantinople card, and the Walls standing in the capital', async ({ page, browser, baseURL }) => {
    test.setTimeout(180_000);
    const none = forgeWallsFixture('Byzantium', 'none');
    await loadFixture(page, coreFixture(none.fixture), 2);
    await selectThing(page, 'city', none.capital);
    const card = page.locator('.city-panel .production-choice[data-item="b:WallsOfConstantinople"]');
    await card.scrollIntoViewIfNeeded();
    await expect(card).toBeVisible();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '91a-byzantium-walls-card');
    await expect(await ledgerGoal(page, { mine: true })).toContainText('Walls of Constantinople');
    await shot(page, size, '91b-byzantium-walls-goal-not-built');
    await closeLedger(page);

    const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await context.newPage();
      const fx = forgeWallsFixture('Byzantium', 'built');
      await loadFixture(p, coreFixture(fx.fixture), 2);
      await selectThing(p, 'city', fx.capital);
      await p.mouse.move(5, size.height / 2);
      await shot(p, size, '91c-byzantium-walls-standing');
    } finally { await context.close(); }
  });

  test('Sparta 7b: Agoge in the production picker, older-save message', async ({ browser, baseURL }) => {
    // Agoge: an Sparta city whose picker offers it (needs Chivalry).
    const ctx = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p2 = await ctx.newPage();
      const w = wallsFixture();
      w.fixture.players[0].faction = 'Sparta';
      w.fixture.players[0].techs = [...w.fixture.players[0].techs, 'Chivalry'];
      const city = w.fixture.cities.find((c) => c.id === w.own)!;
      Object.assign(city, { population: 3, producing: null, prod: 0, productionQueue: [], productionBanked: [], buildings: [] });
      await loadFixture(p2, coreFixture(w.fixture), 2);
      await selectThing(p2, 'city', w.own);
      const agoge = p2.locator('.city-panel .production-choice[data-item="b:Agoge"]');
      await agoge.scrollIntoViewIfNeeded();
      await expect(agoge).toBeVisible();
      await shot(p2, size, '67-sparta-war-shrine-picker');
    } finally { await ctx.close(); }

    // The title screen explains an older save that no longer loads, in plain words.
    const old = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p3 = await old.newPage();
      const game = coreFixture(wallsFixture().fixture).replace(/"save_version":\d+/, '"save_version":5');
      const save = JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], playtest: 'Playtest 8.9.20', savedAt: new Date().toISOString(), game });
      await p3.addInitScript((save) => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.autosave.v1', save); }, save);
      await p3.goto('/?client=wasm');
      await expect(p3.getByRole('button', { name: /^Saved game \(older version\)/ })).toBeDisabled();
      await shot(p3, size, '68-old-save-message');
    } finally { await old.close(); }
  });

  test('goal actions: Sakoku and the broadcast confirms, the received broadcast and its picker', async ({ page, browser, baseURL }) => {
    test.setTimeout(240_000);
    const state = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { view: s.views![s.seat], orders: s.orders[s.seat] }; });
    await loadFixture(page, sakokuCoreSave(), 60);
    // The race panel's own-goal action, where the goals live.
    await revealSidebar(page, 'goal');
    const row = page.locator('[data-goal-action="Sakoku"]');
    await expect(row).toBeVisible();
    await expect(row.getByRole('button', { name: /^Close the country/ })).toBeEnabled();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '85-sakoku-action-row');
    await row.getByRole('button', { name: /^Close the country/ }).click();
    const dialog = page.locator('dialog[data-goal-dialog="Sakoku"][open]');
    await expect(dialog).toBeVisible();
    // The confirm lists exactly what closing blocks.
    await expect(dialog.locator('[data-testid="sakoku-blocks"] tbody th')).toHaveText(['War', 'Alliances', 'Tech diffusion', 'Foreign units']);
    await expect(dialog.getByRole('button', { name: 'Close the country' })).toBeFocused();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '86-sakoku-confirm');
    await dialog.getByRole('button', { name: 'Close the country' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(row).toContainText('Ordered');
    expect((await state()).orders).toEqual([{ type: 'Action', action: { action: 'Sakoku', close: true } }]);
    await page.mouse.move(5, size.height / 2);
    await expectRaceWhole(page);
    await expectDockWhole(page);
    await shot(page, size, '87-sakoku-ordered');
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('61');
    {
      const { view } = await state();
      const me = view.players.find((p) => p.id === view.me)!;
      expect(me.sakoku_turns).toBe(1);
      expect(me.faction_goal_done).toBe(false);
      // Closed: the race row carries the public count, and the action row offers the reopening.
      await openRivals(page);
      await expect(page.locator(`[data-testid="closed-chip"][data-owner="${view.me}"]`)).toHaveText('1/30');
      await page.mouse.move(5, size.height / 2);
      await expectRaceWhole(page);
      await shot(page, size, '88-sakoku-closed');
      await page.getByRole('button', { name: 'Close Rivals table' }).click();
      await expect(row.getByRole('button', { name: /^Reopen the country/ })).toBeVisible();
    }

    const other = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p2 = await other.newPage();
      await loadFixture(p2, broadcastCoreSave(), 90);
      await revealSidebar(p2, 'goal');
      const r2 = p2.locator('[data-goal-action="Broadcast"]');
      await expect(r2.getByRole('button', { name: /^Share the Learning/ })).toBeEnabled();
      await r2.getByRole('button', { name: /^Share the Learning/ }).click();
      const d2 = p2.locator('dialog[data-goal-dialog="Broadcast"][open]');
      await expect(d2).toBeVisible();
      // Receivers are named only once met: the fixture has met the Celts and not the Mongols.
      await expect(d2.getByRole('listitem').filter({ hasText: 'Celts' })).toHaveCount(1);
      await expect(d2.getByRole('listitem').filter({ hasText: 'Unknown empire' })).toHaveCount(1);
      await p2.mouse.move(5, size.height / 2);
      await shot(p2, size, '88-broadcast-confirm');
      await d2.getByRole('button', { name: 'Share the Learning' }).click();
      await expect(r2).toContainText('Ordered');
    } finally { await other.close(); }

    const rival = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p3 = await rival.newPage();
      await loadFixture(p3, freeTechsCoreSave(), 91);
      const prompt = p3.getByTestId('free-techs-prompt');
      await expect(prompt).toHaveAttribute('data-armed', '');
      await expect(prompt).toContainText('Choose 3 technologies');
      await p3.mouse.move(5, size.height / 2);
      await shot(p3, size, '89-free-techs-prompt');
      await prompt.getByRole('button', { name: /^Choose 3 technologies/ }).click();
      await expect(prompt).toHaveCount(0);
      const picker = p3.getByTestId('free-tech-picker');
      await expect(picker).toBeVisible();
      await expect(picker.getByRole('button', { name: /^Take 3 technologies/ })).toBeDisabled();
      for (let i = 0; i < 3; i++) await picker.locator('.ftp-tech.open').first().click();
      await p3.mouse.move(5, size.height / 2);
      await shot(p3, size, '90-free-tech-picker');
      await expect(picker.getByRole('button', { name: /^Take 3 technologies/ })).toBeEnabled();
      await picker.getByRole('button', { name: /^Take 3 technologies/ }).click();
      await expect(picker).toHaveCount(0);
      const { orders } = await p3.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return { orders: s.orders[s.seat] }; });
      expect(orders[0]).toMatchObject({ type: 'Action', action: { action: 'ChooseFreeTechs' } });
      await endPlanning(p3);
      await expect(p3.getByTestId('turn-number')).toHaveText('92');
      const known = await p3.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat].research.known.length; });
      // Three known plus all three free picks (Masonry, Writing and Iron Working are open), and the ones only Industry has.
      expect(known).toBe(6 + RULES.techsLeftOut.length);
      // All three granted picks were spent at once, so nothing is still owed.
      await expect(p3.getByTestId('free-techs-prompt')).toHaveCount(0);
    } finally { await rival.close(); }
  });

  test('Sparta retires veterans (valid cities marked, confirm, the goal completes) and the Celts call the Wild', async ({ page, browser, baseURL }) => {
    test.setTimeout(180_000);
    const units = () => page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      return v.units.filter((u) => u.owner === v.me).map((u) => ({ id: u.id, level: u.level ?? 0, hp: u.hp, pos: u.pos }));
    });
    await loadFixture(page, retireCoreSave(1), 130);
    await revealSidebar(page, 'goal');
    const row = page.locator('[data-goal-action="Retire"]');
    await expect(row.locator('[data-testid="retire-pips"] ol')).toHaveAttribute('aria-label', '1 of 3 veterans retired');
    // A veteran waiting in a city without an Agoge: the panel says why, and the map marks where he can retire.
    const all = await units();
    const away = all.find((u) => u.level === 5)!, ready = all.find((u) => u.level === 4 && u.hp === 100)!;
    await selectThing(page, 'unit', away.id);
    await centred(page, away.id);
    const retireBtn = page.locator('.unit-panel button.act', { hasText: /^Retire this veteran/ });
    await expect(retireBtn).toBeDisabled();
    await expect(page.locator('.unit-panel .act-reason', { hasText: 'no Agoge' })).toBeVisible();
    await page.mouse.move(5, size.height / 2);
    await expectRaceWhole(page);
    await shot(page, size, '93a-retire-veteran-away-shrine-city-marked');
    // A veteran standing in the Agoge city: the action is offered.
    await selectThing(page, 'unit', ready.id);
    await centred(page, ready.id);
    await expect(retireBtn).toBeEnabled();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '93b-retire-veteran-offered');
    await retireBtn.click();
    const dialog = page.locator('dialog[data-goal-dialog="RetireVeteran"][open]');
    await expect(dialog).toBeVisible();
    await expect(dialog.getByTestId('retire-progress-line')).toHaveText('2 of 3');
    await expect(dialog.getByRole('button', { name: 'Retire this veteran' })).toBeFocused();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '93c-retire-confirm');
    await dialog.getByRole('button', { name: 'Retire this veteran' }).click();
    await expect(dialog).toHaveCount(0);
    await expect(page.locator('.unit-panel .up-status')).toContainText('Retiring with honour');
    // The ordered retirement shows in the race row as an outlined pip; the count stays the real one.
    await expect(row.locator('[data-testid="retire-pips"] ol')).toHaveAttribute('aria-label', '1 of 3 veterans retired, 1 more retiring with honour this turn');
    await expect(row.locator('[data-testid="retire-pips"] .pbar-amount')).toHaveText('1/3');
    // The short window hides the pips, so their sentence moves to a screen-reader line that only that layout shows.
    const compactName = row.locator('.goal-pips-compact-name');
    expect(await compactName.evaluate((el) => getComputedStyle(el).display !== 'none')).toBe(size.height <= 700);
    if (size.height <= 700) await expect(row.getByText('1 of 3 veterans retired, 1 more retiring with honour this turn', { exact: true })).toHaveCount(1);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '93d-retire-ordered');
    // Hovering the count says it in words (the short window hides the pips but keeps the count).
    await row.locator('.goal-pips-tip').hover();
    await expect(page.getByRole('tooltip')).toContainText('1 of 3 veterans retired, 1 more retiring with honour this turn');
    // The hover stays clear of the order's Undo notice.
    const toast = page.locator('.decision-notice');
    await expect(toast).toBeVisible();
    const [t, b] = [await toast.boundingBox(), await page.getByRole('tooltip').boundingBox()];
    expect(!!t && !!b && (b.x + b.width <= t.x || t.x + t.width <= b.x || b.y + b.height <= t.y || t.y + t.height <= b.y)).toBe(true);
    await shot(page, size, '93d-retire-ordered-count-hover');
    await page.mouse.move(5, size.height / 2);
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('131');
    await dismissCelebrations(page);
    await expect(page.locator('[data-goal-action="Retire"] [data-testid="retire-pips"] ol')).toHaveAttribute('aria-label', '2 of 3 veterans retired');
    await expect(page.locator('.unit-panel')).toHaveCount(0);

    // The third retirement completes the goal and awards two permanent victory points.
    const done = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await done.newPage();
      await loadFixture(p, retireCoreSave(2), 130);
      const vet = await p.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
        return v.units.find((u) => u.owner === v.me && (u.level ?? 0) >= 4 && v.actions!.retire!.veterans.find((x) => x.unit === u.id)?.blocker === null)!.id;
      });
      await selectThing(p, 'unit', vet);
      await p.locator('.unit-panel button.act', { hasText: /^Retire this veteran/ }).click();
      const d2 = p.locator('dialog[data-goal-dialog="RetireVeteran"][open]');
      await expect(d2.getByTestId('retire-progress-line')).toHaveText('3 of 3');
      await expect(d2).toContainText('the last veteran owed');
      await p.mouse.move(5, size.height / 2);
      await shot(p, size, '93e-retire-last-veteran-confirm');
      await d2.getByRole('button', { name: 'Retire this veteran' }).click();
      await endPlanning(p);
      await expect(p.getByTestId('turn-number')).toHaveText('131');
      const award = p.getByRole('dialog', { name: /^VP scored: \+2\./ });
      await expect(award.getByRole('heading', { name: 'Honour the Veterans', exact: true })).toBeVisible();
      await expect(award.getByTestId('vp-how')).toHaveText('You retired three veterans with honour.');
      await p.mouse.move(5, size.height / 2);
      await shot(p, size, '93f-retire-goal-complete-moment');
      await award.getByRole('button', { name: /^Continue/ }).click();
      await expect(award).toBeHidden();
      await dismissCelebrations(p);
      const flag = await p.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]; return v.players.find((x) => x.id === v.me)!.faction_goal_done; });
      expect(flag).toBe(true);
      await expect(p.locator('[data-goal-action]')).toHaveCount(0);
      await openReport(p);
      await expect(p.getByRole('complementary', { name: 'Turn report' })).toContainText('3 of 3 toward Honour the Veterans');
      await shot(p, size, '93g-retire-goal-report');
    } finally { await done.close(); }

    // The Celts: Call the Wild in the race panel, the confirm, the camps ghosted on the map.
    const wild = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await wild.newPage();
      await loadFixture(p, wildCoreSave(), 100);
      await revealSidebar(p, 'goal');
      const wrow = p.locator('[data-goal-action="CallTheWild"]');
      await expect(wrow).toContainText('0 of 3 cities have a wild camp');
      await p.mouse.move(5, size.height / 2);
      await expectRaceWhole(p);
      await expectDockWhole(p);
      await shot(p, size, '93h-wild-action-row');
      await wrow.getByRole('button', { name: /^Raise the Warbands/ }).click();
      const wd = p.locator('dialog[data-goal-dialog="CallTheWild"][open]');
      await expect(wd.locator('tbody tr')).toHaveCount(3);
      await expect(wd.getByRole('button', { name: 'Raise the Warbands' })).toBeFocused();
      await p.mouse.move(5, size.height / 2);
      await shot(p, size, '93i-wild-confirm');
      await wd.getByRole('button', { name: 'Raise the Warbands' }).click();
      await expect(wrow).toContainText('Ordered');
      await p.evaluate(() => { const g = (window as unknown as GameWindow).legatum.getState(); g.select(null); g.jumpTo({ q: 9, r: 11 }); });
      await p.mouse.move(5, size.height / 2);
      await shot(p, size, '93j-wild-ordered-camps-marked');
      await endPlanning(p);
      await expect(p.getByTestId('turn-number')).toHaveText('101');
      const award = p.getByRole('dialog', { name: /^VP scored: \+2\./ });
      await expect(award.getByRole('heading', { name: 'The warbands gather', exact: true })).toBeVisible();
      await expect(award.getByTestId('vp-how')).toHaveText('You raised a warband camp by every city.');
      await p.mouse.move(5, size.height / 2);
      await shot(p, size, '93k-wild-called-moment');
      await award.getByRole('button', { name: /^Continue/ }).click();
      await expect(award).toBeHidden();
      await dismissCelebrations(p);
      await expect(wrow).toContainText('3 of 3 cities have a wild camp');
      await p.mouse.move(5, size.height / 2);
      await shot(p, size, '93l-wild-camps-standing');
    } finally { await wild.close(); }

    // A rival clears a camp: the Celts lose the points, with a sober card and a report line.
    const cleared = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
    try {
      const p = await cleared.newPage();
      await loadFixture(p, wildClearedCoreSave(), 101);
      await endPlanning(p);
      await expect(p.getByTestId('turn-number')).toHaveText('102');
      await showMoment(p, 'A warband camp is cleared');
      await p.mouse.move(5, size.height / 2);
      expect(await primaries(p), 'one primary with a moment card up').toBe(1);
      await shot(p, size, '93m-wild-camp-cleared-moment');
      await dismissCelebrations(p);
      await expect(p.locator('[data-goal-action="CallTheWild"]')).toContainText('2 of 3 cities have a wild camp');
      await openReport(p);
      await expect(p.getByRole('complementary', { name: 'Turn report' })).toContainText('Raise the Warbands again');
      await shot(p, size, '93n-wild-camp-cleared-report');
    } finally { await cleared.close(); }
  });

  test('Athens sheet states the drawback', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await page.getByRole('option', { name: FACTION_INFO.Athens.name }).click();
    const sheet = stage.getByTestId('faction-sheet');
    await expect(sheet).toContainText('A rival that captures one of your cities gets a free technology');
    await expect(sheet).toContainText('Capture an Athenian city for a free technology');
    await parkMouse(page);
    await shot(page, size, '01-athens-sheet');
  });

  test('rival city card and the free-technology turn report', async ({ page }) => {
    const fixture = researchFixture('Sparta');
    fixture.players[1].faction = 'Athens';
    fixture.setup.players[1].faction = 'Athens';
    const city = fixture.cities.find((c) => c.owner === 1)!;
    await loadFixture(page, coreFixture(fixture), fixture.turn);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
    await selectThing(page, 'city', city.id);
    const card = page.getByTestId('foreign-city-actions');
    await expect(card).toContainText('Capture it: +1 free technology');
    await parkMouse(page);
    await shot(page, size, '02-rival-city-card');

    const view = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.views![s.seat];
    });
    const events = [{ type: 'AthensCityCaptured' as const, city: city.id, from: 1, to: 0 }];
    const report = { turn: view.turn, hash: '', events: [events], moments: [[]], alarms: [[]], lines: [formatEvents(events, contextFromViews(view, view))] };
    await page.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report, alarmSeen: [], reportOpen: true }), report);
    const opened = page.getByRole('complementary', { name: 'Turn report' });
    await expect(opened).toContainText(`Captured ${city.name} from Athens: you gain one free technology`);
    await parkMouse(page);
    await shot(page, size, '03-free-tech-turn-report');
  });

  test('a fresh Athenian game: turn 1 leads with the ordinary turn, the goal waits in the sidebar', async ({ page }) => {
    test.setTimeout(120_000);
    await disableHints(page);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await stage.locator('[role=option][data-faction="Athens"]').click();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    await expect(page.locator('.loading-screen')).toHaveCount(0);
    const cta = page.locator('.right-sidebar .cta');
    await expect(cta).not.toContainText('Share the Learning');
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '01-fresh-athens-turn1-dock');
    const row = page.locator('[data-goal-action="Broadcast"]');
    if (await row.count()) {
      await row.scrollIntoViewIfNeeded();
      await page.mouse.move(5, size.height / 2);
      await shot(page, size, '02-fresh-athens-turn1-goal-row');
    }
  });

  for (const short of [3, 2] as const) test(`Athens ${short} VP short: the dock ${short === 2 ? 'offers' : 'does not offer'} Share the Learning`, async ({ page }) => {
    const state = broadcastState();
    await loadFixture(page, coreFixture(state), state.turn);
    await page.evaluate((short) => {
      const g = (window as unknown as GameWindow).legatum;
      const s = g.getState();
      const views = s.views!.map((v) => ({ ...v, standings: v.standings.map((t) => t.team === v.team ? { ...t, vp: t.target - short } : t) }));
      g.setState({ views });
    }, short);
    const cta = page.locator('.right-sidebar .cta');
    if (short === 2) {
      await expect(cta).toContainText('Share the Learning');
      await expect(cta).not.toHaveClass(/stepped/);
    } else await expect(cta).not.toContainText('Share the Learning');
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, `0${short === 2 ? 4 : 3}-athens-${short}-short-dock`);
    const row = page.locator('[data-goal-action="Broadcast"]');
    await expect(row.locator('.goal-action-btn')).toBeEnabled();
    await row.scrollIntoViewIfNeeded();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, `0${short === 2 ? 4 : 3}b-athens-${short}-short-goal-row`);
    if (short === 2) {
      await cta.click();
      await expect(page.locator('dialog[data-goal-dialog="Broadcast"][open]')).toBeVisible();
      await shot(page, size, '05-athens-near-victory-confirm');
    }
  });

  test('faction sheet uses the portrait and explains the strength and price', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    await page.getByRole('option', { name: /^Aztecs / }).click();
    const sheet = page.getByRole('dialog', { name: 'Choose your empire' }).getByTestId('faction-sheet');
    await expect(sheet).toContainText('Flower Wars');
    await expect(sheet).toContainText('train horse-mounted units.');
    await expect(sheet).toContainText('Missions');
    expect(await sheet.evaluate((el) => el.scrollWidth <= el.clientWidth + 1)).toBe(true);
    await shot(page, size, '01-faction-sheet');
  });

  test('permanent horse exclusions, thirty torches and the Flower Wars population popup', async ({ page }) => {
    const s = swarmState(); s.players[0].techs = [...TECHS];
    await loadFixture(page, coreFixture(s), s.turn);
    const city = s.cities[0];
    await selectThing(page, 'city', city.id);
    const panel = page.locator('.city-panel');
    for (const unit of ['Horseman', 'Knight', 'Cataphract', 'Cuirassier'])
      await expect(panel.locator(`.production-choice[data-item="u:${unit}"]`)).toHaveCount(0);
    await expect(panel.getByRole('note').filter({ hasText: 'Aztecs train no horse-mounted units (Early Tanks, Tanks and later armour allowed)' })).toHaveCount(1);
    await shot(page, size, '02-city-no-horse-cards');
    await page.keyboard.press('Escape');
    await revealSidebar(page, 'goal');
    await page.locator('.goal-action-btn', { hasText: 'Kindle the New Fire' }).click();
    const dialog = page.locator('dialog[data-goal-dialog="Swarm"][open]');
    await expect(dialog.locator('.new-fire-torches > *')).toHaveCount(30);
    await expect(dialog.getByRole('button', { name: 'Kindle the New Fire', exact: true })).toBeVisible();
    await shot(page, size, '03-new-fire');
    await page.keyboard.press('Escape');
    await frameHall(page, city.pos, 1);
    await stageHallReport(page, [{ type: 'FlowerWars', city: city.id, owner: 0, population: city.population + 1 }]);
    const flowerCard = page.locator('.moment-card.notable');
    await expect(flowerCard).toContainText('Flower Wars');
    await expect(flowerCard).toContainText('gains 1 population');
    await expect(flowerCard.locator('.moment-vignette')).toHaveAttribute('src', /moment-growth-104/);
    await shot(page, size, '04-flower-wars');
  });

  test('Aztecs: blocked and ready', async ({ page }) => {
    const blocked = swarmState();
    for (const c of blocked.cities.filter((c) => c.owner === 0)) c.population = Math.min(c.population, 8);
    await loadFixture(page, coreFixture(blocked), blocked.turn);
    const button = page.locator('[data-goal-action="Swarm"] .goal-action-btn');
    await expect(button).toBeDisabled();
    await expect(page.locator('[data-goal-action="Swarm"]')).toContainText('21 of 30 population to spare');
    await expectSidebarGlance(page);
    await button.scrollIntoViewIfNeeded();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '01-aztecs-blocked');

    const ready = swarmState();
    await loadFixture(page, coreFixture(ready), ready.turn);
    await expect(button).toBeEnabled();
    const cta = page.locator('.right-sidebar .cta');
    await expect(cta).toContainText('Kindle the New Fire');
    await expect(cta).toContainText('+2 VP, kept for good');
    await expect(cta).not.toHaveClass(/stepped/);
    await expect(page.getByTestId('goal-ready-card')).toHaveCount(0);
    await expect(page.locator('.right-sidebar .kbd', { hasText: /^Return$/ })).toHaveCount(1);
    await expect(page.locator('.right-sidebar').getByText(/is ready/)).toHaveCount(0);
    await expectSidebarGlance(page);
    await button.scrollIntoViewIfNeeded();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '02-aztecs-ready');
    await cta.click();
    await expect(page.locator('dialog[data-goal-dialog="Swarm"][open]')).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(cta).not.toContainText('Kindle the New Fire');
    await expect(button).toBeEnabled();
  });

  test('legacy Sakoku: the former Japan action is visible', async ({ page }) => {
    const state = sakokuState();
    await loadFixture(page, coreFixture(state), state.turn);
    const button = page.locator('[data-goal-action="Sakoku"] .goal-action-btn');
    await expect(button).toBeEnabled();
    await button.scrollIntoViewIfNeeded();
    await shot(page, size, '03-legacy-sakoku');
  });

  test('Celts: warbands action is visible', async ({ page }) => {
    const state = wildState();
    await loadFixture(page, coreFixture(state), state.turn);
    const button = page.locator('[data-goal-action="CallTheWild"] .goal-action-btn');
    await expect(button).toBeEnabled();
    await button.scrollIntoViewIfNeeded();
    await shot(page, size, '04-celts-war-bands');
  });
});
