// Screen tour, the end of the game and the 8.9.4 features. One of the domain slices of the old e2e/screen-tour.spec.ts; run it alone with
// `npx playwright test e2e/tour/post-game`. Shots land in test-results/screen-tour/<size>/post-game/.
import { test, expect, soloContext } from '../fixtures';
import { endPlanning, skipEndFilm } from '../turnActions';
import { overlayBox } from '../overlayHelpers';
import { coreFixture } from '../../src/test/coreFixture';
import { gameOverCoreSave } from '../../src/test/gameOverFixture';
import { postGameSave } from '../../src/test/postGameFixture';
import { siegeFixture } from '../../src/test/siegeFixture';
import { SIZES, loadFixture, shot, showMoment, type GameWindow } from './helpers';
import type { Locator } from '@playwright/test';

// Each test starts from its own save, so tests can run on separate workers.
test.describe.configure({ mode: 'parallel' });

for (const size of SIZES) test.describe(`screen tour ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });


  test('game over: victory, team victory, a rival\'s victory and defeat', async ({ page, browser, baseURL }) => {
    test.setTimeout(120_000);
    await loadFixture(page, gameOverCoreSave('victory'), 164);
    await expect(page.locator('dialog.gameover')).toBeVisible();
    await page.getByTestId('game-reveal').click({ position: { x: 6, y: 6 } });
    await expect(page.getByTestId('game-reveal')).toHaveAttribute('data-settled', 'true');
    await expect(page.locator('.go-row b').first()).not.toHaveText(/^0\/10$/);
    await shot(page, size, '26-victory');

    for (const [kind, name] of [['team-victory', '26b-victory-team'], ['rival-victory', '26c-defeat-rival-victory'], ['defeat', '27-defeat']] as const) {
      const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context.newPage();
        await loadFixture(p, gameOverCoreSave(kind), 164);
        await expect(p.locator('dialog.gameover')).toBeVisible();
        await p.getByTestId('game-reveal').click({ position: { x: 6, y: 6 } });
        await expect(p.getByTestId('game-reveal')).toHaveAttribute('data-settled', 'true');
        await expect(p.locator('.go-row b').first()).not.toHaveText(/^0\/10$/);
        await shot(p, size, name);
      } finally { await context.close(); }
    }
  });

  // A Blitz loss lists the parts of the winner's score and of yours: the parts that don't fit beside a name go under it
  // together, so none is left alone on a second line.
  test('a Blitz loss: the score parts stay together', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await loadFixture(page, gameOverCoreSave('rival-victory'), 164);
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat]!;
      const players = v.players.map((p, i) => ({ ...p, score: (p.team === v.winner
        ? [['Cities', 12, 1200], ['Buildings', 34, 680], ['Technologies', 28, 560], ['Citizens', 96, 960], ['Vp', 4, 400]]
        : [['Cities', 9 - i, 900 - 100 * i], ['Buildings', 21, 420], ['Technologies', 22, 440], ['Citizens', 61, 610], ['Vp', 3, 300]]) as typeof p.score }));
      store.setState({ views: s.views!.map((x, i) => (i === s.seat ? { ...v, players } : x)) });
    });
    await page.getByTestId('game-reveal').click({ position: { x: 6, y: 6 } });
    await expect(page.getByTestId('game-reveal')).toHaveAttribute('data-settled', 'true');
    const rows = page.getByTestId('score-breakdown').locator('li');
    await expect(rows).toHaveCount(2);
    for (const row of await rows.all()) {
      const tops = await row.locator(':scope > span > span > span').evaluateAll((els) => els.map((el) => Math.round(el.getBoundingClientRect().top)));
      expect(tops.length).toBe(5);
      expect(new Set(tops).size, 'every part on one line').toBe(1);
    }
    await expectResultFits(page.locator('dialog.gameover'), size);
    await shot(page, size, '26f-defeat-blitz');
    // Font metrics vary. Exercise both wrapped rows and an extra line of explanation together.
    await rows.locator(':scope > b').evaluateAll((names) => names.forEach((name) => name.setAttribute('style', 'flex-basis: 100%')));
    await page.locator('.gr-reason').evaluate((el) => el.append(document.createElement('br'), 'A second line of explanation.'));
    const actions = await page.locator('.gr-actions').boundingBox();
    expect(actions!.y + actions!.height).toBeLessThanOrEqual(size.height - 16);
  });

  // The end of a game with its recorded history (real end states of the user's own games): the reveal, then the
  // post-game report's four tabs, for a win and for a game lost to the AI.
  test('end of game: the reveal and the post-game report, won and lost', async ({ browser, baseURL }) => {
    test.setTimeout(240_000);
    for (const [fixture, prefix] of [['swiss-win', '26d'], ['rival-win', '26j']] as const) {
      const context = await soloContext(browser, { baseURL, viewport: { width: size.width, height: size.height } });
      try {
        const p = await context.newPage();
        const { game, turn } = postGameSave(fixture);
        await loadFixture(p, game, turn);
        await skipEndFilm(p);
        const reveal = p.getByTestId('game-reveal');
        await expect(reveal).toBeVisible();
        // A click on the scene finishes the sequence (the standings land on their final numbers).
        await reveal.click({ position: { x: 6, y: 6 } });
        await expect(reveal).toHaveAttribute('data-settled', 'true');
        await shot(p, size, `${prefix}-end-reveal-${fixture}`);
        await p.locator('.gr-actions .btn.primary').click();
        await expect(p.getByTestId('postgame-report')).toBeVisible();
        // Park the mouse: the primary's spot lands on the chart legend at 1440x900, and a hovered legend row picks
        // out one empire and fades every other line (8.9.4 review: the shot showed Byzantium picked out).
        await p.mouse.move(5, size.height / 2);
        await shot(p, size, `${prefix}a-end-report-race-${fixture}`);
        const tabs = [['growth', 'b-end-report-growth'], ['timeline', 'c-end-report-timeline'], ['stats', 'd-end-report-stats']] as const;
        for (const [tab, name] of tabs) {
          await p.locator(`[role="tab"][data-tab="${tab}"]`).click();
          await p.mouse.move(5, size.height / 2);
          await shot(p, size, `${prefix}${name}-${fixture}`);
        }
        await p.getByRole('button', { name: 'Keep looking at the map' }).click();
        await expect(p.locator('.seatbar .cta')).toContainText('Game report');
        await shot(p, size, `${prefix}e-end-map-after-${fixture}`);
      } finally { await context.close(); }
    }
  });
  test('8.9.4 features: the Cities overview, the map overlays and the air wing ready card', async ({ page }) => {
    test.setTimeout(150_000);
    await page.clock.install();
    const setup = siegeFixture({ fresh: true });
    setup.fixture.units = setup.fixture.units.filter((u) => u.owner === 0);
    const own = setup.fixture.cities.find((c) => c.id === setup.own)!;
    own.producing = { kind: 'Unit', unit: 'Fighter' };
    own.prod = 400;
    // Flight unlocks the Biplane; the Fighter needs Air Power.
    setup.fixture.players[0].techs.push('Flight', 'AirPower');
    await loadFixture(page, coreFixture(setup.fixture), 2);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ techOpen: false }));
    // The Cities overview opens from the top bar button and closes with Esc.
    await page.getByTestId('cities-button').click();
    await expect(page.locator('.co-table')).toBeVisible();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '97a-cities-overview');
    await page.keyboard.press('Escape');
    await expect(page.locator('.co-table')).toHaveCount(0);
    // Yields stacks over the default lens.
    const chooser = page.getByRole('button', { name: /^Lens: / });
    if (await chooser.isVisible()) await chooser.click();
    for (const name of ['Yields']) {
      await overlayBox(page, name).click();
      await expect(overlayBox(page, name)).toBeChecked();
    }
    if (await chooser.isVisible()) await chooser.click();
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '97b-yields-on');
    if (await chooser.isVisible()) await chooser.click();
    for (const name of ['Yields']) {
      await overlayBox(page, name).click();
      await expect(overlayBox(page, name)).not.toBeChecked();
    }
    if (await chooser.isVisible()) await chooser.click();
    // A finished Fighter states its job: the kicker carries the city, the body scrolls and the buttons stay pinned.
    await page.clock.pauseAt(await page.evaluate(() => Date.now()) + 2000);
    await endPlanning(page);
    // A rival's city fires on you this turn: its playback comes first, so skip it, as a player would.
    const skipFights = page.getByTestId('fight-strip').getByRole('button', { name: /^Skip/ });
    // The held first-Fighter introduction comes before the timed ready card.
    const intro = page.getByRole('dialog', { name: 'Introducing the Fighter' });
    const skip = intro.getByRole('button', { name: /^Skip/ });
    const proceed = intro.getByRole('button', { name: /^Continue/ });
    await expect.poll(async () => {
      await page.clock.runFor(100);
      await skipFights.evaluateAll((buttons) => (buttons[0] as HTMLButtonElement | undefined)?.click());
      return skip.or(proceed).isVisible();
    }, { timeout: 20_000 }).toBe(true);
    // The film can finish between the visibility check and the click.
    await skip.evaluateAll((buttons) => (buttons[0] as HTMLButtonElement | undefined)?.click());
    await proceed.click();
    await showMoment(page, 'Fighter ready');
    const card = page.locator('.moment-card', { hasText: 'Fighter ready' });
    await expect(card).toContainText('Aircraft ready · Waypost Seven', { timeout: 25_000 });
    await expect(card.locator('h2')).toHaveText('Fighter ready');
    const area = (await card.boundingBox())!;
    // Read both boxes in one frame: the card is still arriving, so separate
    // boundingBox calls can sample different positions during its animation.
    const { bodyBottom, footerTop } = await card.evaluate((el) => ({
      bodyBottom: el.querySelector('.moment-body')!.getBoundingClientRect().bottom,
      footerTop: el.querySelector('footer')!.getBoundingClientRect().top,
    }));
    expect(bodyBottom, 'moment body stops before the buttons').toBeLessThanOrEqual(footerTop + 0.5);
    for (const name of ['Show on map']) {
      const box = (await card.getByRole('button', { name }).boundingBox())!;
      expect(box.y + box.height, `${name} is inside the card and on screen`).toBeLessThanOrEqual(Math.min(area.y + area.height, size.height) + 0.5);
    }
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ reportOpen: false }));
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '97c-air-wing-ready-card');
    await card.getByRole('button', { name: 'Show on map' }).click(); // the primary also closes the card
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ reportOpen: false }));
    const fighter = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.views?.[s.seat].aircraft?.find((a) => a.kind === 'Fighter')?.id ?? null;
    });
    expect(fighter).not.toBeNull();
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'air', id: id! }, true), fighter);
    const wing = page.getByTestId('air-wing');
    await expect(wing).toBeVisible();
    await expect(wing.getByRole('button', { name: /^Rebase/ })).toBeDisabled();
    await expect(wing).toContainText('Rebase unavailable:');
    for (const name of [/^Recon/, /^Air superiority/, /^Skip this turn/, /^Rebase/]) {
      await expect(wing.getByRole('button', { name }), 'main aircraft actions fit without scrolling').toBeInViewport({ ratio: 1 });
    }
    const head = await wing.locator('.up-head').evaluate((el) => ({ scroll: el.scrollHeight, visible: el.clientHeight }));
    expect(head.scroll, 'aircraft help is fully visible above its buttons').toBeLessThanOrEqual(head.visible + 1);
    await page.mouse.move(5, size.height / 2);
    await shot(page, size, '97d-aircraft-unit-card');
    // The secondary Disband action can sit below the fold in the visible scroll region.
    const details = wing.getByRole('region', { name: 'Unit details and actions' });
    const disband = details.getByRole('button', { name: 'Disband', exact: true });
    if (await details.evaluate((el) => el.scrollHeight > el.clientHeight)) {
      await expect(wing.locator('.unit-scroll-hint')).toBeVisible();
      await expect(details).toHaveAttribute('tabindex', '0');
      await disband.scrollIntoViewIfNeeded();
    }
    await expect(disband, 'the secondary action remains reachable').toBeInViewport({ ratio: 1 });
  });
});

// #494: the settled result must fit a phone as well as the desktop sizes. The tall-window tier once kept 230px
// portraits beside fixed-width score columns on a 390px phone, squeezing faction names to single letters.
async function expectResultFits(card: Locator, viewport: { width: number; height: number }) {
  if (viewport.width <= 600) {
    for (const crest of await card.locator('.gr-crest .crest').all()) expect((await crest.boundingBox())!.width).toBeLessThanOrEqual(36);
  }
  for (const part of await card.locator('.gr-title, .gr-reason, .gr-row, [data-go-primary]').all()) {
    const box = (await part.boundingBox())!;
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
    expect(await part.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
  }
}

// A phone's end is the shell's end plate and game report (phone-moments).
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test.describe(`result card ${viewport.width}x${viewport.height}`, () => {
    test.use({ viewport });
    for (const kind of ['victory', 'team-victory', 'defeat', 'observer'] as const) {
      test(`${kind}: the settled result fits`, async ({ page }, info) => {
        await page.emulateMedia({ reducedMotion: 'reduce' });
        await loadFixture(page, gameOverCoreSave(kind === 'observer' ? 'victory' : kind), 164);
        if (kind === 'observer') {
          await page.evaluate(() => {
            const store = (window as unknown as GameWindow).legatum;
            store.setState((s) => ({ observer: { ...s.observer, active: true } }));
          });
        }
        const card = page.locator('dialog.gameover');
        await expect(card).toBeVisible();
        await page.getByTestId('game-reveal').click({ position: { x: 6, y: 6 } });
        await expect(page.getByTestId('game-reveal')).toHaveAttribute('data-settled', 'true');
        await expectResultFits(card, viewport);
        await page.mouse.move(2, 2);
        await page.screenshot({ path: info.outputPath(`${kind}-result.png`), animations: 'disabled' });
      });
    }
  });
}
