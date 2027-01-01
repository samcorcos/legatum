import { expect, type Page } from '@playwright/test';

/** The end of a game opens with its victory or defeat film; Skip it to reach the reveal. */
export async function skipEndFilm(page: Page) {
  const dialog = page.locator('dialog.gameover');
  await expect(dialog).toBeVisible();
  if (await dialog.getAttribute('data-stage') !== 'film') return;
  await dialog.locator('.et-skip').click();
  await expect(dialog).not.toHaveAttribute('data-stage', 'film');
}

/**
 * A new game opens with its film, then the people's introduction; ends on the introduction. A film that can't load gives
 * way by itself, perhaps between seeing it and pressing Skip, so the press never waits for a film that has gone.
 */
export async function skipOpeningFilm(page: Page) {
  const film = page.getByTestId('opening-cinematic'), intro = page.getByTestId('people-intro');
  await expect(async () => {
    if (await film.isVisible()) await film.getByRole('button', { name: /^Skip/ }).click({ timeout: 2_000 });
    await expect(intro).toBeVisible({ timeout: 2_000 });
  }).toPass({ timeout: 60_000 });
}

/** An era with a film (e2e/era-takeover.spec.ts) opens with it; Skip ends it and leaves the takeover's card. */
export async function skipEraFilm(page: Page) {
  // The film renders with the takeover, so wait for the takeover before asking whether there is one.
  await expect(page.getByTestId('era-takeover')).toBeVisible();
  const film = page.getByTestId('era-cinematic');
  if (!(await film.isVisible())) return;
  await film.getByRole('button', { name: /^Skip/ }).click();
  await expect(film).toHaveCount(0);
  // Esc and Return are held back for a moment after a film so a double press can't lose the card.
  await expect(page.getByTestId('era-takeover')).not.toHaveAttribute('data-settling');
}

/**
 * A first-contact or wonder card opens with a film, and only stands once the film has gone. A film that can't load gives
 * way by itself, perhaps between seeing it and pressing Skip, so the press never waits for a film that has gone.
 */
async function skipCardFilm(page: Page) {
  const film = page.getByTestId('moment-film');
  await expect(async () => {
    if (await film.isVisible()) await film.getByRole('button', { name: /^Skip/ }).click({ timeout: 2_000 });
    await expect(film).toHaveCount(0, { timeout: 2_000 });
  }).toPass({ timeout: 15_000 });
}

/** Escape closes the current turn's interstitial queue, as it does for a player. */
export async function dismissInterstitials(page: Page) {
  const screen = page.getByTestId('alarm-screen');
  // An alarm waits for your fights to play, then ignores keys for a moment so the Esc that skipped them can't close it.
  await expect(page.getByTestId('fight-strip')).toHaveCount(0, { timeout: 15_000 });
  // A new Age opens with its takeover; first contact opens meeting-takeover.
  const cards = page.locator('[data-testid="era-takeover"], [data-testid="meeting-takeover"]');
  for (let i = 0; i < 12; i++) {
    await skipCardFilm(page);
    // First contact with an empire an alarm names plays before it, the other cards after it.
    if (await screen.isVisible()) {
      await expect(screen).toHaveAttribute('data-armed', '');
      await page.keyboard.press('Escape');
      await expect(screen).toHaveCount(0);
      continue;
    }
    const card = cards.first();
    if (!(await card.isVisible())) break;
    const node = await card.elementHandle();
    if (!node) continue;
    try {
      const prev = await node.evaluate((el) => ({
        testId: el.getAttribute('data-testid'),
        people: el.getAttribute('data-people'),
        era: el.getAttribute('data-era'),
        label: el.getAttribute('aria-label'),
      }));
      // The takeover's primary may open Research; "Later" (Escape) leaves it, as a player planning elsewhere would.
      // Escape also closes first-contact meeting-takeover without moving the camera.
      if (prev.testId === 'era-takeover') { await skipEraFilm(page); await page.keyboard.press('Escape'); }
      else if (prev.testId === 'meeting-takeover') {
        // First-contact films set data-settling on their MomentFilm wrapper for FILM_SETTLE_MS and block Escape until it clears.
        await expect(page.locator('[data-settling]')).toHaveCount(0);
        await page.keyboard.press('Escape');
      }
      else await card.locator('[data-primary-action]').click();
      // MomentLane mounts the next held card immediately on dismiss, so wait for this specific card to leave.
      await page.waitForFunction(
        ([el, before]) => !el.isConnected
          || el.getAttribute('data-testid') !== before.testId
          || el.getAttribute('data-people') !== before.people
          || el.getAttribute('data-era') !== before.era
          || el.getAttribute('aria-label') !== before.label,
        [node, prev] as const,
      );
    } finally {
      await node.dispose();
    }
  }
  await expect(cards).toHaveCount(0);
}

/** Start the mission offered by the turn review, as in a late game opened before its first choice. */
export async function chooseMission(page: Page) {
  const map = page.locator('[data-game-map]');
  await map.focus();
  await page.keyboard.press('Shift+Enter');
  await page.locator('dialog.end-turn-confirmation').getByRole('button', { name: 'Choose a mission' }).click();
  await page.getByTestId('mission-choose').click();
  await page.locator('.ms-cities button[aria-disabled="false"]').first().click();
  await expect(page.getByTestId('mission-picker')).toHaveCount(0);
  await map.focus();
}

/** Explicitly accept any pending decisions through the same desktop/touch flow as a player. */
export async function endPlanning(page: Page) {
  await expect(page.locator('[data-overlay-slot="turn-dock"]')).toBeVisible();
  // Wait for the turn dock: counting its CTA before the first render misses pending decisions.
  await expect(page.locator('.seatbar .cta').first()).toBeVisible();
  const todo = page.locator('.seatbar .cta.todo');
  if (await todo.isVisible() && await page.locator('.seatbar .ready-anyway').count() === 0) await chooseMission(page);
  const pending = await todo.isVisible();
  const touch = page.locator('.touch-turn-controls');
  if (await touch.isVisible()) await touch.getByRole('button', { name: /^(End turn|Ready)$/i }).click();
  else await page.locator('.seatbar').getByRole('button', { name: /^(Ready anyway|End turn|Ready\b)/ }).click();
  if (pending) {
    const dialog = page.getByRole('dialog', { name: 'End turn with decisions pending?' });
    await expect(dialog).toBeVisible();
    await expect(dialog.locator('li').first()).toBeVisible();
    await dialog.getByRole('button', { name: 'End turn anyway', exact: true }).click();
  }
}

/** The turn report, asked for as a player does once the turn's cards are put away. No turn opens it by itself (#4132). */
export async function shownReport(page: Page) {
  const report = page.getByRole('complementary', { name: 'Turn report' });
  await expect.poll(async () => {
    const dismiss = page.getByRole('button', { name: 'Dismiss celebration' }).first();
    const button = page.locator('button.last-turn[aria-expanded="false"]').first();
    if (await dismiss.isVisible()) await dismiss.dispatchEvent('click');
    else if (await button.isVisible()) await button.click({ timeout: 2_000 }).catch(() => undefined);
    return report.isVisible();
  }).toBe(true);
  return report;
}
