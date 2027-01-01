// Choosing a map size snaps the number of empires into that size's recommended range; a new
// Single Player lobby starts at Standard's default of 6 (you and 5 AIs).
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { newestAutosave } from './autosave';
import { openRivals } from './rivalsDrawer';
import { FACTIONS, FACTION_INFO } from '../src/data';

test('lobby: size changes reset untouched seats to 4, 6 or 8 empires, and the warning clears', async ({ page }) => {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible();

  const rows = page.getByRole('table', { name: 'Seats' }).locator('.seat-row:not(.head)');
  const size = page.getByRole('radiogroup', { name: 'Map size', exact: true });
  await expect(rows).toHaveCount(6);
  await expect(page.getByText('6 of 8 seats')).toBeVisible();

  await size.getByRole('radio', { name: /^Small/ }).click();
  await expect(rows).toHaveCount(4);
  await expect(page.getByText('4 of 8 seats')).toBeVisible();
  await expect(page.locator('.lobby-note', { hasText: 'maps suit' })).toHaveCount(0);

  // Below Standard's minimum of 5, the count goes to its default (6), not to the minimum.
  await size.getByRole('radio', { name: /^Standard/ }).click();
  await expect(rows).toHaveCount(6);
  await expect(page.locator('.lobby-note', { hasText: 'maps suit' })).toHaveCount(0);

  await size.getByRole('radio', { name: /^Large/ }).click();
  await expect(rows).toHaveCount(8);

  // All AI seats are untouched, so Standard returns to its default even though 8 fits.
  await size.getByRole('radio', { name: /^Standard/ }).click();
  await expect(rows).toHaveCount(6);

  // A manual removal is reversible, and the Add button can still reach eight.
  await page.getByLabel('Remove seat 6', { exact: true }).click();
  await expect(rows).toHaveCount(5);
  await page.getByRole('button', { name: '+ Add an AI empire' }).click();
  await expect(rows).toHaveCount(6);
  await page.getByRole('button', { name: '+ Add an AI empire' }).click();
  await page.getByRole('button', { name: '+ Add an AI empire' }).click();
  await expect(rows).toHaveCount(8);
  await expect(page.getByRole('button', { name: '+ Add an AI empire' })).toHaveCount(0);

  // Going outside the range afterwards is still the player's call, and the warning says so.
  await size.getByRole('radio', { name: /^Small/ }).click();
  await expect(rows).toHaveCount(4);
  await page.getByRole('button', { name: '+ Add an AI empire' }).click();
  await expect(rows).toHaveCount(5);
  await expect(page.locator('.lobby-note', { hasText: 'Small maps suit 2-4 empires; you have 5' })).toBeVisible();
});

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`lobby: the all-AI level segments read in full with an 8 px gutter at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    const group = page.getByRole('radiogroup', { name: 'AI level', exact: true });
    await expect(group.getByRole('radio', { name: /^Normal/ })).toBeVisible();
    const gutters = await group.getByRole('radio').evaluateAll((buttons) =>
      buttons.map((b) => {
        const label = b.querySelector('span')!;
        const r = document.createRange();
        r.selectNodeContents(label);
        const text = r.getBoundingClientRect();
        const box = b.getBoundingClientRect();
        return { label: label.textContent, left: text.left - box.left, right: box.right - text.right, clipped: label.scrollWidth > label.clientWidth };
      }));
    expect(gutters.map((g) => g.label)).toEqual(['Very Easy', 'Easy', 'Normal']);
    for (const g of gutters) {
      expect(g.left, g.label ?? '').toBeGreaterThanOrEqual(8);
      expect(g.right, g.label ?? '').toBeGreaterThanOrEqual(8);
      expect(g.clipped, g.label ?? '').toBe(false);
    }
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`faction sheet review shots at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    const seat = page.getByRole('button', { name: /^Seat 1 faction:/ });
    await seat.click();
    await expect(stage).toBeVisible();
    for (const faction of ['Athens', 'Mongols']) {
      await stage.getByRole('option', { name: new RegExp(faction) }).click();
      await page.mouse.move(5, 5);
      await page.screenshot({ path: `test-results/faction-sheet-${faction.toLowerCase()}-${width}x${height}.png`, animations: 'disabled' });
    }
  });
}

// Faction picker: the click is the selection. No hover preview; the one button names the choice and keeps it.
for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`lobby: clicking a faction picks it live, hover never previews, and the button names and keeps the choice at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible();

    const seat = page.getByRole('button', { name: /^Seat 1 faction:/ });
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    const sheetName = stage.getByTestId('faction-sheet').locator('.fs-sheet-name');
    const tile = (name: RegExp) => stage.getByRole('option', { name });
    const open = async () => {
      await seat.click();
      await expect(stage).toBeVisible();
      await stage.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)));
    };

    await open();
    const close = stage.getByTestId('faction-confirm');
    await expect(close).toBeVisible();

    // Hovering never changes the sheet or the seat, however long the pointer rests.
    const before = await sheetName.innerText();
    await tile(/Mongols/).hover();
    await page.waitForTimeout(400);
    await expect(sheetName).toHaveText(before);
    await expect(seat).not.toHaveAccessibleName(/Mongols/);

    // A click is the selection: the sheet, the highlight and the seat row behind all change at once,
    // and the dialog stays open.
    await tile(/Mongols/).click();
    await expect(stage).toBeVisible();
    await expect(sheetName).toContainText('Mongols');
    await expect(tile(/Mongols/)).toHaveAttribute('aria-selected', 'true');
    await expect(close).toContainText('Play as Mongols');
    await expect(seat).toHaveAccessibleName(/Mongols/);

    // Clicking another entry toggles the choice, Random included.
    await tile(/Sparta/).click();
    await expect(sheetName).toContainText('Sparta');
    await expect(tile(/Mongols/)).toHaveAttribute('aria-selected', 'false');
    await expect(seat).toHaveAccessibleName(/Sparta/);
    await tile(/Random/).click();
    await expect(stage.getByTestId('faction-sheet')).toContainText('Could be any of these');
    await expect(seat).toHaveAccessibleName(/Random/);
    await tile(/Mongols/).click();

    // Close keeps the choice, and so does a reopen.
    await close.click();
    await expect(stage).toHaveCount(0);
    await expect(seat).toHaveAccessibleName(/Mongols/);
    await open();
    await expect(tile(/Mongols/)).toHaveAttribute('aria-selected', 'true');
    await expect(sheetName).toContainText('Mongols');

    // Escape closes too, with no revert, even after a change.
    await tile(/Byzantium/).click();
    await page.keyboard.press('Escape');
    await expect(stage).toHaveCount(0);
    await expect(seat).toHaveAccessibleName(/Byzantium/);

    // The picker fills the window, so there is no backdrop to click; the button keeps the choice.
    await open();
    expect(await stage.boundingBox()).toMatchObject({ x: 0, y: 0, width, height });
    await tile(/Mongols/).click();
    await close.click();
    await expect(stage).toHaveCount(0);
    await expect(seat).toHaveAccessibleName(/Mongols/);

    // Tab stays inside the dialog (the button, what Advanced means and the chosen tile are the only stops), and Return
    // still closes.
    await open();
    await page.keyboard.press('Tab');
    await expect(close).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(stage.getByTestId('fs-advanced').locator('.tip-trigger')).toBeFocused();
    await expect(page.getByRole('tooltip').filter({ hasText: 'Advanced empires change a basic rule' })).toBeVisible();
    await page.keyboard.press('Tab');
    await expect(tile(/Mongols/)).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(stage).toHaveCount(0);
    await expect(seat).toHaveAccessibleName(/Mongols/);

    // Keyboard: arrows move the selection and pick; Return closes and keeps it.
    await open();
    await page.keyboard.press('ArrowDown');
    await expect(seat).not.toHaveAccessibleName(/Byzantium/);
    await expect(tile(/Byzantium/)).toHaveAttribute('aria-selected', 'false');
    const picked = await sheetName.innerText();
    await expect(seat).toHaveAccessibleName(new RegExp(picked.trim()));
    await page.keyboard.press('Enter');
    await expect(stage).toHaveCount(0);
    await expect(seat).toHaveAccessibleName(new RegExp(picked.trim()));
  });

  test(`lobby: faction picker restores focus to its seat button when activated without moving focus at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible();

    const seat = page.locator('.faction-current').first();
    const other = page.getByRole('button', { name: '+ Add an AI empire' });
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    const selectedTile = stage.locator('[role="option"][aria-selected="true"]');
    const close = stage.getByTestId('faction-confirm');

    for (const dismiss of [
      () => page.keyboard.press('Escape'),
      () => page.keyboard.press('Enter'),
      () => close.click(),
    ]) {
      await other.focus();
      await expect(other).toBeFocused();
      // Programmatic .click() activates the seat button without transferring focus (as in WebKit/Safari).
      await seat.evaluate((el) => (el as HTMLElement).click());
      await expect(stage).toBeVisible();
      await expect(selectedTile).toBeFocused();
      await dismiss();
      await expect(stage).toHaveCount(0);
      await expect(seat).toBeFocused();
    }
  });

  test(`lobby: every faction on a seat row fits the row and the panel at ${width}x${height}`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    const pick = async (seat: number, faction: (typeof FACTIONS)[number]) => {
      await page.getByRole('button', { name: new RegExp(`^Seat ${seat} faction:`) }).click();
      await page.getByRole('option', { name: FACTION_INFO[faction].name }).click();
      await page.locator('dialog[data-testid="faction-stage"][open]').getByTestId('faction-confirm').click();
    };
    for (let i = 0; i < 2; i++) await page.getByRole('button', { name: '+ Add an AI empire' }).click();
    const SEATS = 8;
    const check = () => page.evaluate(() => {
      const out: string[] = [];
      const card = document.querySelector('.seat-table')!.closest('.lobby-card')!.getBoundingClientRect();
      for (const row of document.querySelectorAll<HTMLElement>('.seat-row:not(.head)')) {
        const r = row.getBoundingClientRect();
        if (row.scrollWidth > row.clientWidth + 1) out.push(`row overflows (${row.scrollWidth} > ${row.clientWidth})`);
        if (r.right > card.right + 1) out.push('row passes the panel edge');
        const button = row.querySelector<HTMLElement>('.faction-current');
        if (!button) continue;
        const b = button.getBoundingClientRect();
        for (const el of button.querySelectorAll<HTMLElement>('.faction-current-name, .faction-current-identity')) {
          const e = el.getBoundingClientRect();
          if (e.right > b.right - 4 || e.bottom > b.bottom + 0.5 || el.scrollWidth > el.clientWidth + 1) out.push(`"${el.textContent}" is clipped in its button`);
        }
      }
      return out;
    });
    for (const [i, faction] of FACTIONS.slice(0, SEATS).entries()) await pick(i + 1, faction);
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    const issues = await check();
    for (const faction of FACTIONS.slice(SEATS)) {
      await pick(1, faction);
      issues.push(...await check());
    }
    expect(issues).toEqual([]);
  });
}

test.describe('lobby AI difficulty and training migration', () => {
  test.use({ viewport: { width: 1000, height: 600 } });

  const level = (page: Page) => page.getByRole('radiogroup', { name: 'AI level', exact: true });

  async function openLobby(page: Page, url: string) {
    await page.goto(url);
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await expect(page.getByRole('heading', { name: 'Single Player', exact: true })).toBeVisible();
  }

  async function expectPlayerLevels(page: Page) {
    await expect(level(page).getByRole('radio')).toHaveText([/^Very Easy/, /^Easy/, /^Normal/]);
    // What the chosen level does shows without hovering.
    await expect(page.getByTestId('ai-level-note')).toHaveText('The full AI. It plays by the same rules as you.');
    await expect(page.getByRole('combobox', { name: /^Seat \d+ AI level$/ })).toHaveCount(0);
    await expect(level(page).getByRole('radio', { name: /Training/ })).toHaveCount(0);
  }

  test('an 8.9.11 profile that stored Hard starts a game with every AI on Normal', async ({ page }) => {
    await page.addInitScript(() => {
      const oldGame = { setup: { players: [{ is_human: true }, { is_human: false, difficulty: 'Hard' }, { is_human: false, difficulty: 'Hard' }] } };
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', savedAt: '2026-10-25T12:00:00.000Z', turn: 20, names: ['Player 1'], game: JSON.stringify(oldGame) }));
    });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
    await expect(level(page).getByRole('radio', { name: /^Normal\s+Full strength/ })).toBeChecked();
    await expect(page.getByRole('combobox', { name: /^Seat \d+ AI level$/ })).toHaveCount(0);

    await page.getByRole('button', { name: /^Start game/ }).click();
    await page.getByTestId('replace-game').getByRole('button', { name: 'Start new game' }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    const difficulties = await page.evaluate(() => {
      const s = (window as unknown as { legatum: { getState(): { seat: number; views: { players: { is_human: boolean; difficulty?: string }[] }[] } } }).legatum.getState();
      return s.views[s.seat].players.filter((player) => !player.is_human).map((player) => player.difficulty);
    });
    expect(difficulties).toEqual(['Hard', 'Hard', 'Hard']);
    await openRivals(page);
    const rivals = page.getByTestId('leader-ribbon-popover');
    await expect(rivals.locator('.rv-row')).toHaveCount(2);
    await expect(rivals.getByTestId('rivals-unmet-fold')).toContainText('3 empires');
    await expect(rivals.locator('.rv-row:not(.mine):not(.rv-unmet-fold)')).toHaveCount(0);
    await rivals.getByRole('button', { name: /^Diplomacy( \(\d+\))?$/ }).click();
    await expect(page.locator('.empire-pick-level')).toHaveCount(0);
    await expect(page.getByTestId('unmet-empires')).toContainText('3 empires not met yet');
    await page.getByRole('button', { name: 'Close diplomacy' }).click();
    await page.getByRole('region', { name: 'Victory race', exact: true }).getByRole('button', { name: 'Score ledger', exact: true }).click();
    const ledger = page.getByTestId('objective-sheet');
    await expect(ledger).toBeVisible();
    await expect(ledger.locator('.sl-ai-level')).toHaveText(['Not met yet', 'Not met yet', 'Not met yet']);
  });

  test('the lobby offers the player levels only, even with the developer switch in the URL', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('legatum.dev.training', '1'));
    await openLobby(page, '/?client=wasm&training=1');
    await expectPlayerLevels(page);
  });

  for (const stored of ['Training', 'HardSearch', 'HardExperimental']) {
    test(`a remembered ${stored} level opens as Normal and starts a game without the search flag`, async ({ page }) => {
      const errors: string[] = [];
      page.on('pageerror', (e) => errors.push(String(e)));
      await page.addInitScript((level) => {
        if (!sessionStorage.getItem('seeded')) localStorage.setItem('legatum.lobby.difficulty', JSON.stringify({ level, seats: { 'solo:2': level } }));
        sessionStorage.setItem('seeded', '1');
      }, stored);
      await openLobby(page, '/?client=wasm');
      await expectPlayerLevels(page);
      await expect(level(page).getByRole('radio', { name: /^Normal/ })).toBeChecked();
      await expect(page.getByRole('combobox', { name: /^Seat \d+ AI level$/ })).toHaveCount(0);
      await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
      await page.getByRole('button', { name: /^Start game/ }).click();
      await expect(page.getByTestId('turn-number')).toHaveText('1');
      const saved = (await newestAutosave(page))!;
      expect(JSON.parse(saved.game).setup.players.filter((p: { search?: boolean }) => p.search)).toHaveLength(0);
      expect(errors).toEqual([]);
    });
  }
});
