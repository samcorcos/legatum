import { FACTIONS } from '../src/data';
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { openAdvanced, setMapSeed } from './mapSeed';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { marketState } from '../src/test/marketState';

const guide = (page: Page) => page.getByRole('dialog', { name: 'How to Play', exact: true });

async function openGameSettings(page: Page) {
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true });
  await expect(settings).toBeVisible();
  return settings;
}

async function openSolo(page: Page, replace = false) {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await page.getByRole('radiogroup', { name: 'Map size', exact: true }).getByRole('radio', { name: /^Small/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  if (replace) await page.getByTestId('replace-game').getByRole('button', { name: 'Start new game' }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
}

test('guide chapters, focus loop and shortcuts preserve the current screen', async ({ page }) => {
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^How to Play/ }).click();
  await expect(guide(page)).toBeVisible();
  const chapters = guide(page).getByRole('navigation', { name: 'How to Play chapters' }).getByRole('button');
  await expect(chapters).toHaveCount(9);
  for (const label of ['Your first turns', 'Cities & research', 'Simultaneous combat', 'The victory race', 'The peoples', 'Reference', 'Controls & saves', 'Credits']) {
    await chapters.filter({ hasText: label }).click();
    await expect(guide(page).getByRole('heading', { name: label, exact: true })).toBeVisible();
  }
  await chapters.filter({ hasText: 'The peoples' }).click();
  await expect(guide(page).getByRole('heading', { level: 3 })).toHaveCount(FACTIONS.length);
  await expect(guide(page)).toContainText('Every faction is playable, with a rule it bends and a weakness that pays for it.');
  await expect(guide(page)).toContainText('Ruhr Foundry replaces Forge');
  for (let i = 0; i < 16; i++) {
    await page.keyboard.press('Tab');
    expect(await page.evaluate(() => !!document.activeElement?.closest('dialog'))).toBe(true);
  }
  await page.keyboard.press('Shift+Tab');
  expect(await page.evaluate(() => !!document.activeElement?.closest('dialog'))).toBe(true);
  await page.keyboard.press('Escape');
  await expect(guide(page)).not.toBeVisible();

  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByRole('button', { name: 'Close settings', exact: true }).click();
  await page.keyboard.type('?');
  await expect(guide(page)).toBeVisible();
  // The narrowest window the game is laid out for.
  await page.setViewportSize({ width: 700, height: 720 });
  const bounds = await guide(page).boundingBox();
  expect(bounds!.width).toBeLessThanOrEqual(700);
  expect(await guide(page).getByRole('region').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
  await page.keyboard.press('Escape');
  await page.setViewportSize({ width: 1440, height: 1100 });
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await openAdvanced(page);
  const seed = page.getByLabel('Map seed', { exact: true });
  await seed.fill('42');
  await seed.press('End');
  await page.keyboard.type('?');
  await expect(guide(page)).not.toBeVisible();
  await seed.fill('4242');
  await seed.blur();
  await page.keyboard.type('?');
  await expect(guide(page)).toBeVisible();
  await page.keyboard.type('?');
  await expect(guide(page)).not.toBeVisible();
  await expect(seed).toHaveValue('4242');
});

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`returning players can keep the advisor for important tips in just one game (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.goto('/?client=wasm');
    await page.evaluate(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({
      enabled: false, seen: ['welcome', 'report'], practice: { move: 3 },
    })));
    await openSolo(page);
    const card = page.getByTestId('advisor');
    const fewer = card.getByRole('button', { name: 'Only important tips' }), figure = page.getByTestId('advisor-figure');
    await expect(fewer).toBeVisible();
    await expect(card.getByRole('button', { name: /turn off/i })).toHaveCount(0);
    const before = (await figure.boundingBox())!.width;
    await expect(card).not.toHaveAttribute('data-advisor-id', 'welcome');
    await fewer.click();
    await expect(card).toHaveCount(0);
    // He stays, smaller, and still answers.
    await expect.poll(async () => (await figure.boundingBox())!.width).toBeLessThan(Math.min(before, 100));
    await figure.locator('.advisor-hit').click();
    await expect(page.getByTestId('advisor-talk')).toBeVisible();
    await page.keyboard.press('Escape');
    const settings = await openGameSettings(page);
    await expect(settings.getByLabel('Show the advisor in this game')).toBeChecked();
    await expect(settings.getByLabel('Only important tips in this game')).toBeChecked();
    await page.keyboard.press('Escape');
    await openSolo(page, true);
    await expect(fewer).toBeVisible();
  });
}

test('in-game guide contains keys; advisor moves on and its switch persists', async ({ page }) => {
  await openSolo(page);
  const advisor = page.getByTestId('advisor');
  await expect(advisor).toHaveAttribute('data-advisor-id', 'welcome');
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await expect(advisor).toHaveCount(0);
  // gate-allow: the menu still reads How to Play (?) (the key hint is now its own span)
  await page.getByRole('button', { name: 'How to Play (?)', exact: true }).click();
  await guide(page).getByRole('region').focus();
  // Game keys pressed inside the guide stay there.
  for (const key of ['b', 'f', 't', '1', 'Space']) await page.keyboard.press(key);
  await expect(guide(page)).toBeVisible();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  await expect(page.locator('.sidebar-turn-more > summary')).toContainText('0 orders');
  // Return, like Escape, closes the guide on top and does nothing else (the first Return peels the surface).
  await page.keyboard.press('Enter');
  await expect(guide(page)).not.toBeVisible();
  await expect(page.locator('dialog.tech-modal[open]')).toHaveCount(0);
  await expect(advisor).toHaveAttribute('data-advisor-id', 'welcome');
  await page.keyboard.press('Enter');
  await expect(advisor).not.toHaveAttribute('data-advisor-id', 'welcome');
  const first = await advisor.getAttribute('data-advisor-id');
  await advisor.getByRole('button', { name: 'Not now' }).click();
  await expect(advisor).not.toHaveAttribute('data-advisor-id', first!);
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  const settings = await openGameSettings(page);
  const advisorSwitch = settings.getByRole('checkbox', { name: 'Show the advisor in this game', exact: true });
  await advisorSwitch.uncheck();
  await page.keyboard.press('Escape');
  await expect(settings).not.toBeVisible();
  await expect(advisor).toHaveCount(0);
  await page.reload();
  // The game in progress resumes; the switch stayed off across the reload.
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  await expect(advisor).toHaveCount(0);
  await openGameSettings(page);
  await expect(advisorSwitch).not.toBeChecked();
  await advisorSwitch.check();
  await page.keyboard.press('Escape');
  await expect(advisor).toBeVisible();
});

for (const [width, height] of [[1440, 900], [1000, 600]] as const) {
  test(`title-screen ⌘K searches Combat Drones, links Autonomous Systems, and ignores a left game (${width}×${height})`, async ({ page }) => {
    const shot = async (name: string) => {
      if (!process.env.LEGATUM_SHOTS) return;
      await page.locator('.guide-page img').evaluateAll((imgs) => Promise.all(imgs.map((img) => {
        const el = img as HTMLImageElement;
        return el.complete && el.naturalWidth > 0 ? Promise.resolve() : new Promise((r) => { el.addEventListener('load', r, { once: true }); el.addEventListener('error', r, { once: true }); });
      })));
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${name}-${width}x${height}.png`, animations: 'disabled' });
    };
    await page.setViewportSize({ width, height });
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
    await page.keyboard.press('Control+k');
    const dialog = guide(page);
    await expect(dialog).toBeVisible();
    // All nine sidebar rows fit without scrolling at 1000×600 and 1440×900.
    const nav = dialog.getByRole('navigation', { name: 'How to Play chapters' });
    expect(await nav.evaluate((el) => el.scrollHeight <= el.clientHeight)).toBe(true);
    const search = dialog.getByRole('combobox', { name: 'Search How to Play', exact: true });
    await expect(search).toBeFocused();
    await shot('guide-reference-units');
    await search.fill('combat drones');
    await expect(dialog.getByRole('option', { selected: true })).toContainText('Combat Drone');
    await shot('guide-search-combat-drones');
    await search.press('Enter');
    const stats = dialog.getByRole('definition');
    await expect(dialog.getByRole('heading', { name: 'Combat Drone', exact: true })).toBeVisible();
    await expect(dialog).toContainText('560 Production');
    await expect(dialog).toContainText('30 Microchips');
    await expect(stats.first()).toBeVisible();
    await shot('guide-combat-drone');
    // Click Autonomous Systems -> verify live tech facts & unlocks -> click Microchips via Back -> follow resource -> Chip Fab -> Back.
    await dialog.getByRole('button', { name: /Autonomous Systems/ }).click();
    await expect(dialog.getByRole('heading', { name: 'Autonomous Systems', exact: true })).toBeVisible();
    await expect(dialog).toContainText('1350 Science');
    await expect(dialog.getByRole('button', { name: /Combat Drone/ })).toBeVisible();
    await shot('guide-autonomous-systems');
    await dialog.getByRole('button', { name: 'Back', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Combat Drone', exact: true })).toBeVisible();
    // Follow Microchips material chip -> verify resource facts & Chip Fab link -> click Chip Fab -> Back twice.
    await dialog.getByRole('button', { name: /30 Microchips/ }).click();
    await expect(dialog.getByRole('heading', { name: 'Microchips', exact: true })).toBeVisible();
    await expect(dialog).toContainText('3 Microchips / turn');
    await shot('guide-microchips');
    await dialog.getByRole('button', { name: /^Chip Fab\b/ }).click();
    await expect(dialog.getByRole('heading', { name: 'Chip Fab', exact: true })).toBeVisible();
    await expect(dialog).toContainText('400 Production');
    await shot('guide-chip-fab');
    await dialog.getByRole('button', { name: 'Back', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Microchips', exact: true })).toBeVisible();
    await dialog.getByRole('button', { name: 'Back', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Combat Drone', exact: true })).toBeVisible();
    // Pressing `?` after clicking Back or a Reference card closes How to Play cleanly (focus stays inside the dialog).
    await page.keyboard.type('?');
    await expect(dialog).not.toBeVisible();
    await page.keyboard.type('?');
    await expect(dialog).toBeVisible();
    await dialog.getByRole('navigation').getByRole('button', { name: /Reference/ }).click();
    await dialog.getByRole('button', { name: /^Archer\b/ }).click();
    await expect(dialog.getByRole('heading', { name: 'Archer', exact: true })).toBeVisible();
    await page.keyboard.type('?');
    await expect(dialog).not.toBeVisible();

    // Open again via ⌘K and confirm Guide rules and peoples search work directly from the title screen too.
    await page.keyboard.press('Control+k');
    await expect(search).toBeFocused();
    await search.fill('Open Borders');
    await expect(dialog.getByRole('option', { selected: true })).toContainText('Open Borders');
    await search.fill('Switzerland');
    await expect(dialog.getByRole('option', { selected: true })).toContainText('Switzerland');
    await page.keyboard.press('Escape');
    await page.keyboard.press('Escape');
    await expect(dialog).not.toBeVisible();

    // Open a game as Mongols under Standard rules, then return to Title Screen and confirm defaults stay Industry + 3 moves.
    const state = marketState({ faction: 'Mongols' });
    await openGame(page, coreFixture(state), { turn: 120, waitTurn: false });
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { goto(s: string): void } } }).legatum.getState().goto('title'));
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
    await page.keyboard.press('Meta+k');
    await expect(search).toBeFocused();
    await search.fill('combat drones');
    await expect(dialog.getByRole('option', { selected: true })).toContainText('Combat Drone');
    await search.press('Enter');
    await expect(dialog).toContainText('560 Production');
    await expect(dialog).toContainText('30 Microchips');
    const movesStat = dialog.locator('.ref-stat', { hasText: 'Moves' });
    await expect(movesStat).toContainText('3');
  });

  test(`a related history article and Back preserve the reading position (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });
    await page.keyboard.type('?');
    const dialog = guide(page);
    await dialog.getByRole('navigation').getByRole('button', { name: /Reference/ }).click();
    // Scroll the Units directory, open Combat Drone, and verify Back restores exact scrollTop.
    const scroll = () => dialog.locator('.guide-page').evaluate((el) => el.scrollTop);
    const droneCard = dialog.getByRole('button', { name: /Combat Drone/ });
    await droneCard.scrollIntoViewIfNeeded();
    const beforeDir = await scroll();
    expect(beforeDir).toBeGreaterThan(0);
    await droneCard.click();
    await expect(dialog.getByRole('heading', { name: 'Combat Drone', exact: true })).toBeVisible();
    const back = dialog.getByRole('button', { name: 'Back', exact: true });
    await back.click();
    await expect.poll(scroll).toBe(beforeDir);
    await expect(back).toHaveCount(0);

    // Open Keshig, expand Read more, scroll to the bottom, follow a related link, and verify Back restores both the open disclosure and exact scroll position.
    await dialog.getByRole('button', { name: 'Unique', exact: true }).click();
    await dialog.getByRole('button', { name: /^Keshig\b/ }).click();
    const keshig = dialog.getByRole('region', { name: 'History of the Keshig', exact: true });
    await keshig.getByText('Read more', { exact: true }).click();
    await expect(keshig.locator('[data-history-extra] p').first()).toBeVisible();
    await dialog.locator('.guide-page').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    const beforeKeshig = await scroll();
    expect(beforeKeshig).toBeGreaterThan(50);
    await keshig.getByRole('button', { name: 'History of Karakorum', exact: true }).click();
    await expect(dialog.getByRole('region', { name: 'History of Karakorum', exact: true })).toBeVisible();
    await back.click();
    await expect(keshig.locator('[data-history-extra] p').first()).toBeVisible();
    const afterKeshig = await scroll();
    expect(Math.abs(afterKeshig - beforeKeshig)).toBeLessThanOrEqual(4);
    await back.click();

    // Open Electronics, follow Bletchley Park, expand Read more, and return via Back.
    await dialog.getByRole('tab', { name: /Technologies/ }).click();
    await dialog.getByRole('button', { name: /^Electronics\b/ }).click();
    const electronics = dialog.getByRole('region', { name: 'History of Electronics', exact: true });
    const park = dialog.getByRole('region', { name: 'History of Bletchley Park', exact: true });
    const link = electronics.getByRole('button', { name: 'Bletchley Park', exact: true });
    await link.click();
    await expect(park.getByRole('heading')).toBeInViewport({ ratio: 1 });
    await park.getByText('Read more', { exact: true }).click();
    await expect(park.locator('[data-history-extra] p').first()).toBeVisible();
    if (process.env.LEGATUM_SHOTS) await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/history-bletchley-${width}x${height}.png`, animations: 'disabled' });
    await back.click();
    await expect(electronics.getByRole('heading')).toBeInViewport({ ratio: 1 });
    await link.click();
    await park.getByRole('button', { name: 'History of Electronics', exact: true }).click();
    await expect(electronics.getByRole('heading')).toBeInViewport({ ratio: 1 });
    await page.keyboard.press('Escape');
    await expect(dialog).not.toBeVisible();
  });

  test(`in a game with Guide search focused, ⌘K opens the command bar and Esc clears search first (${width}×${height})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });
    await page.keyboard.type('?');
    const dialog = guide(page);
    await expect(dialog).toBeVisible();
    const search = dialog.getByRole('combobox', { name: 'Search How to Play', exact: true });
    await search.click();
    await search.fill('combat');
    await expect(search).toHaveValue('combat');
    // First Escape clears the search query without closing the Guide.
    await page.keyboard.press('Escape');
    await expect(dialog).toBeVisible();
    await expect(search).toHaveValue('');
    // With search focused in a game, ⌘K / Ctrl+K still opens the in-game Command Bar and finds Guide rules.
    await search.fill('combat');
    await page.keyboard.press('Control+k');
    const cmdSearch = page.getByRole('combobox', { name: 'Ask a question, or find anything in the game' });
    await expect(cmdSearch).toBeFocused();
    await cmdSearch.fill('open borders');
    await expect(page.getByRole('option', { selected: true })).toContainText('Open Borders');
    await page.keyboard.press('Escape');
    await expect(cmdSearch).toHaveCount(0);
    await expect(dialog).toBeVisible();
    // Clear search with first Escape, then close Guide with second Escape.
    await page.keyboard.press('Escape');
    await expect(dialog).toBeVisible();
    await expect(search).toHaveValue('');
    await page.keyboard.press('Escape');
    await expect(dialog).not.toBeVisible();
  });

  test(`the cards of a resource, a technology and a building open their history articles (${width}×${height})`, async ({ page }) => {
    const shot = async (name: string) => {
      if (!process.env.LEGATUM_SHOTS) return;
      await page.locator('.guide-page img').evaluateAll((imgs) => Promise.all(imgs.map((img) => {
        const el = img as HTMLImageElement;
        return el.complete && el.naturalWidth > 0 ? Promise.resolve() : new Promise((r) => { el.addEventListener('load', r, { once: true }); el.addEventListener('error', r, { once: true }); });
      })));
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${name}-${width}x${height}.png`, animations: 'disabled' });
    };
    await page.setViewportSize({ width, height });
    await openGame(page, coreFixture(marketState()), { turn: 120, waitTurn: false });
    await page.locator('.supply-iron').first().click();
    // The card and the article give the same figure.
    await expect(page.getByTestId('stockpile-tip-Iron')).toContainText('+6 Iron a turn');
    const link = page.getByRole('button', { name: 'History of Iron', exact: true });
    await expect(link).toBeInViewport({ ratio: 1 });
    await shot('history-card');
    await link.click();
    const article = (name: string) => guide(page).getByRole('region', { name: `History of ${name}`, exact: true });
    await expect(article('Iron').getByRole('heading', { level: 3 })).toBeInViewport({ ratio: 1 });
    await expect(guide(page)).toContainText('6 Iron / turn');
    await expect(guide(page).getByRole('button', { name: /^Mining\b/ })).toBeVisible();
    await shot('history-iron');
    // Navigate to Steel via Guide search and verify its sources open.
    const guideSearch = guide(page).getByRole('combobox', { name: 'Search How to Play', exact: true });
    await guideSearch.fill('Steel');
    await expect(guide(page).getByRole('option', { selected: true })).toContainText('Steel');
    await guideSearch.press('Enter');
    await article('Steel').getByText('Historical sources').click();
    await expect(article('Steel').getByRole('link').first()).toBeVisible();
    await shot('history-steel-sources');
    expect(await guide(page).locator('.guide-nav').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await page.keyboard.press('Escape');
    await expect(guide(page)).toBeHidden();
    // A technology's card in the tree opens its article too.
    await page.keyboard.press('Escape');
    await page.keyboard.press('t');
    await page.locator('.tree-node[data-tech="Masonry"]').click();
    const techLink = page.getByRole('button', { name: 'History of Masonry', exact: true });
    await techLink.evaluate((el) => el.scrollIntoView({ block: 'nearest' }));
    await expect(techLink).toBeInViewport({ ratio: 0.95 });
    await shot('history-tech-card');
    await techLink.click();
    await expect(article('Masonry').getByRole('heading', { level: 3 })).toBeInViewport({ ratio: 1 });
    await expect(guide(page)).toContainText('Unlocks');
    await expect(guide(page).getByRole('button', { name: /^Walls\b/ })).toBeVisible();
    await shot('history-masonry');
    await page.keyboard.press('Escape');
    await expect(guide(page)).toBeHidden();
    await page.keyboard.press('Escape');
    // So do the details of a building's row in a city.
    await page.evaluate(() => (window as unknown as { legatum: { getState(): { select(s: object, jump: boolean): void } } }).legatum.getState().select({ kind: 'city', id: 0 }, true));
    await page.getByRole('button', { name: 'Details of Library', exact: true }).click();
    const buildingLink = page.getByRole('button', { name: 'History of the Library', exact: true });
    // This card can end a fraction of a pixel past the window's edge, so a whole-pixel check would fail.
    await expect(buildingLink).toBeInViewport({ ratio: 0.95 });
    await shot('history-building-card');
    await buildingLink.click();
    await expect(article('the Library').getByRole('heading', { level: 3 })).toBeInViewport({ ratio: 1 });
    await expect(guide(page).getByRole('button', { name: /^Writing\b/ })).toBeVisible();
    await shot('history-library');
  });

  test(`inline chapter links and On this page jumps navigate to Reference and back (${width}×${height})`, async ({ page }) => {
    const shot = async (name: string) => {
      if (!process.env.LEGATUM_SHOTS) return;
      await page.locator('.guide-page img').evaluateAll((imgs) => Promise.all(imgs.map((img) => {
        const el = img as HTMLImageElement;
        return el.complete && el.naturalWidth > 0 ? Promise.resolve() : new Promise((r) => { el.addEventListener('load', r, { once: true }); el.addEventListener('error', r, { once: true }); });
      })));
      await page.screenshot({ path: `${process.env.LEGATUM_SHOTS}/${name}-${width}x${height}.png`, animations: 'disabled' });
    };
    await page.setViewportSize({ width, height });
    await page.goto('/');
    await page.getByRole('button', { name: 'How to Play', exact: true }).click();
    const dialog = guide(page);
    await expect(dialog).toBeVisible();
    const scroll = () => dialog.locator('.guide-page').evaluate((el) => el.scrollTop);
    const noHorizontalOverflow = () => dialog.locator('.guide-page').evaluate((el) => el.scrollWidth <= el.clientWidth + 1);

    // Simultaneous combat: use "On this page" jump bar, then click inline Combat Drone link and return via Back.
    await dialog.getByRole('navigation', { name: 'How to Play chapters' }).getByRole('button', { name: /Simultaneous combat/ }).click();
    const jumps = dialog.getByTestId('guide-jumps');
    await expect(jumps).toBeVisible();
    expect(await noHorizontalOverflow()).toBe(true);
    await jumps.getByRole('button', { name: 'Three classes, one triangle', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Three classes, one triangle', level: 3 })).toBeInViewport();
    const combatScroll = await scroll();
    expect(combatScroll).toBeGreaterThan(0);
    await shot('chapter-combat-links');

    await dialog.getByRole('button', { name: 'Combat Drone', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Combat Drone', level: 2 })).toBeVisible();
    await expect(dialog).toContainText('560 Production');
    const back = dialog.getByRole('button', { name: 'Back', exact: true });
    await back.click();
    await expect(dialog.getByRole('heading', { name: 'Simultaneous combat', level: 2 })).toBeVisible();
    expect(Math.abs((await scroll()) - combatScroll)).toBeLessThanOrEqual(4);
    await back.click();
    await expect.poll(scroll).toBe(0);

    // Cities & research: jump to Industry, inspect links, open Chip Fab, and return to the same scroll position.
    await dialog.getByRole('navigation', { name: 'How to Play chapters' }).getByRole('button', { name: /Cities & research/ }).click();
    await expect(jumps).toBeVisible();
    await shot('chapter-cities-jumps');
    await jumps.getByRole('button', { name: 'Industry', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Industry', level: 3 })).toBeInViewport();
    const industryScroll = await scroll();
    await shot('chapter-industry-links');
    await dialog.getByRole('button', { name: 'Chip Fab', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Chip Fab', level: 2 })).toBeVisible();
    await back.click();
    expect(Math.abs((await scroll()) - industryScroll)).toBeLessThanOrEqual(4);

    // The victory race: jump to World wonders, open Fab 18 via inline link, and confirm no sideways overflow.
    await dialog.getByRole('navigation', { name: 'How to Play chapters' }).getByRole('button', { name: /The victory race/ }).click();
    await jumps.getByRole('button', { name: 'World wonders', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'World wonders', level: 3 })).toBeInViewport();
    await shot('chapter-wonders-links');
    expect(await noHorizontalOverflow()).toBe(true);
    await dialog.locator('[data-testid="guide-wonder-list"]').getByRole('button', { name: 'Fab 18', exact: true }).click();
    await expect(dialog.getByRole('heading', { name: 'Fab 18', level: 2 })).toBeVisible();
    await page.keyboard.type('?');
    await expect(dialog).not.toBeVisible();
  });
}
