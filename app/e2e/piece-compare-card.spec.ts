// The build card says how a faction piece differs from the standard item it replaces ("vs Walls: +5 city strength,
// costs 20 more Production"), in a city's production list at the user's laptop size. Runs on the WASM engine.
import { expect, test } from './devServer';
import { disableHints } from './autosave';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { FACTIONS, FACTION_INFO } from '../src/data';
import { auditBlocks } from '../src/test/textArtifacts';
import { closePromotionCards, techDetails } from './fixtures';
import { visibleTextBlocks } from './layoutAudit';

const out = process.env.PIECE_SHOTS ? path.resolve(process.env.PIECE_SHOTS) : path.resolve('test-results/piece-compare');
const artifactOut = path.resolve('test-results/text-artifacts');

const CASES = [
  { faction: 'Switzerland', item: 'b:Walls', says: 'vs Walls: +5 city strength costs 20 more Production' },
  { faction: 'Byzantium', item: 'u:Pikeman', says: 'vs Pikeman: +4 strength costs 10 more Production' },
  { faction: 'Athens', item: 'b:Library', says: 'vs Library: +2 Science costs 10 less Production' },
  { faction: 'Sparta', item: 'u:Spearman', says: 'vs Spearman: +5 strength next to another Hoplite (the phalanx) it is lost on upgrade' },
] as const;

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`production cards of faction pieces show what they change, at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(90_000);
    await mkdir(out, { recursive: true });
    await page.addInitScript(closePromotionCards);
    await disableHints(page);
    await page.setViewportSize(size);
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
    await page.evaluate(() => document.fonts.ready);
    for (const c of CASES) {
      await page.evaluate(async (faction) => {
        const file = '/src/test/pieceFixture.ts';
        const { pieceFixture } = await import(/* @vite-ignore */ file);
        await pieceFixture(faction);
      }, c.faction);
      const card = page.locator(`.city-panel .production-choice[data-item="${c.item}"]`);
      await card.scrollIntoViewIfNeeded();
      const line = page.locator('.tip-bubble:not([hidden])').getByTestId('piece-vs');
      // A basic unit sits behind the production list's "Also: ..." disclosure (the Spartan Hoplite is the Spearman).
      if (!(await card.isVisible())) for (const also of await page.locator('.city-panel summary', { hasText: /^Also/ }).all()) await also.click();
      await card.scrollIntoViewIfNeeded();
      await card.locator('.tip-info').click();
      await expect(line).toBeVisible();
      expect((await line.innerText()).replace(/\s+/g, ' ')).toBe(c.says);
      // The card's text stays inside it.
      const over = await card.locator('.prod').evaluate((el) => el.scrollWidth - el.clientWidth);
      expect(over).toBeLessThanOrEqual(0);
      await page.mouse.move(size.width - 2, size.height - 2);
      await page.waitForTimeout(250);
      await page.screenshot({ path: path.join(out, `card-${c.faction.toLowerCase()}-${size.width}.png`) });
    }
    // Mongols Keshig build card (replaces Knight at Chivalry).
    await page.evaluate(async () => {
      const file = '/src/test/pieceFixture.ts';
      const { pieceFixture } = await import(/* @vite-ignore */ file);
      await pieceFixture('Mongols', ['Horsemanship']);
    });
    const keshig = page.locator('.city-panel .production-choice[data-item="u:Knight"]');
    await keshig.scrollIntoViewIfNeeded();
    await expect(keshig).toContainText('Keshig');
    await keshig.locator('.tip-info').click();
    await expect(page.locator('.tip-bubble:not([hidden])').getByTestId('piece-vs')).toContainText('vs Knight: +20 ranged');
    expect(await keshig.locator('.prod').evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(0);
    await page.screenshot({ path: path.join(out, `card-mongols-${size.width}.png`) });
  });
}

// The research screen's unlock hovercard says it too, and still fits the window.
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`the unlock hovercard of a faction piece compares it, at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(90_000);
    await mkdir(out, { recursive: true });
    await disableHints(page);
    await page.addInitScript(techDetails);
    await page.setViewportSize(size);
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible();
    await page.evaluate(() => document.fonts.ready);
    for (const c of [{ faction: 'Switzerland', tech: 'Masonry', unlock: 'Alpine Redoubt', says: ['Replaces Walls', '120 Production (Walls: 100)', '+15 city strength (Walls: +10)'] },
      { faction: 'Athens', tech: 'Writing', unlock: 'Lyceum', says: ['Replaces Library', '70 Production (Library: 80)', '+5 Science (Library: +3)'] }]) {
      await page.evaluate(async (faction) => {
        const file = '/src/test/pieceFixture.ts';
        const { pieceFixture, setTechOpen } = await import(/* @vite-ignore */ file);
        await pieceFixture(faction);
        setTechOpen(true);
      }, c.faction);
      const dialog = page.locator('dialog.tech-modal');
      await expect(dialog).toBeVisible();
      await dialog.locator(`.tree-node[data-tech="${c.tech}"]`).click();
    const card = dialog.locator('.tree-inspector');
      await card.scrollIntoViewIfNeeded();
      // Each fixture reopens the same modal. Move off the previous unlock so
      // pointerenter fires even when the next unlock occupies the same pixels.
      await page.mouse.move(0, 0);
      await card.locator('.era-unlock', { hasText: c.unlock }).hover();
      const hover = page.getByTestId('unlock-card');
      await expect(hover).toBeVisible();
      const piece = hover.getByTestId('uc-piece');
      await expect(piece).toBeVisible();
      const text = (await piece.innerText()).replace(/\s+/g, ' ');
      for (const part of c.says) expect(text.toLowerCase(), `${c.faction}: ${part}`).toContain(part.toLowerCase());
      const box = (await hover.boundingBox())!;
      expect(box.y, 'inside the window, top').toBeGreaterThanOrEqual(0);
      expect(box.y + box.height, 'inside the window, bottom').toBeLessThanOrEqual(size.height + 0.5);
      await page.screenshot({ path: path.join(out, `hover-${c.faction.toLowerCase()}-${size.width}.png`) });
      await page.keyboard.press('Escape');
      await page.evaluate(async () => {
        const file = '/src/test/pieceFixture.ts';
        const { setTechOpen } = await import(/* @vite-ignore */ file);
        setTechOpen(false);
      });
    }
    // Horsemanship grants ordinary Cataphracts. Chivalry grants the bow.
    await page.evaluate(async () => {
      const file = '/src/test/pieceFixture.ts';
      const { pieceFixture, setTechOpen } = await import(/* @vite-ignore */ file);
      await pieceFixture('Mongols', ['Irrigation', 'Currency']);
      setTechOpen(true);
    });
    const dialog = page.locator('dialog.tech-modal');
    await expect(dialog).toBeVisible();
    await dialog.locator('.tree-node[data-tech="Horsemanship"]').click();
    const horsemanship = dialog.locator('.tree-inspector');
    await horsemanship.scrollIntoViewIfNeeded();
    await expect(horsemanship).toContainText('Cataphract');
    await expect(horsemanship.locator('.era-unlock.unit')).toContainText('From Horseman');
    await expect(horsemanship).not.toContainText('Keshig');
    await dialog.locator('.tree-node[data-tech="Chivalry"]').click();
    const chivalry = dialog.locator('.tree-inspector');
    await expect(chivalry).toContainText('Keshig');
    await expect(chivalry).not.toContainText('Cataphracts can upgrade to Keshigs');
    await page.mouse.move(0, 0);
    await chivalry.locator('.era-unlock.unit', { hasText: 'From Cataphract' }).hover();
    const hover = page.getByTestId('unlock-card');
    await expect(hover).toBeVisible();
    await expect(hover).toContainText('Keshig');
    await expect(hover.getByTestId('uc-upgrade')).toContainText('Cataphract');
    await expect(hover).not.toContainText('4 moves');
    expect(await hover.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    await page.screenshot({ path: path.join(out, `hover-mongols-${size.width}.png`) });
  });
}

// Faction-picker piece cards: every faction's piece compares with what it replaces and carries no text artifacts.
const PICKER_SAYS: Record<(typeof FACTIONS)[number], string[]> = {
  Aztecs: ['Eagle Warrior replaces Spearman', '(Spearman: 20)'],
  Switzerland: ['(Walls: 100)', '(Walls: +10)', '+50% of its strength against mounted units'],
  India: ['Revenue Office replaces Market', '+3 Gold', 'It halves the corruption rate in its city.', 'War Elephant replaces Knight', '(Knight: 38)'],
  Rome: ['50 health'],
  Byzantium: ['(Pikeman: 152)', '(Pikeman: 29)'],
  Germany: ['Ruhr Foundry replaces Forge', '(Forge: +3)', 'Panzer replaces Tank', '(Tank: 5)'],
  Celts: ['Gaesatae replaces Phalangite', '+7 strength when attacking.', '−5 strength when defending.'],
  Mongols: ['Keshig replaces Knight', 'Needs Chivalry.', '(Knight: 204)', '(Knight: 0)', 'Shoots or charges each turn, never both'],
  Sparta: ['+5 strength next to another Hoplite (the phalanx).', 'It is lost on upgrade.', 'Agoge only Sparta can build it', 'start one level higher'],
  Athens: ['(Library: 80)', '(Library: +3)', 'Peltast replaces Composite Archer', '(Composite Archer: 2)'],
  Egypt: ['Royal Granary replaces Granary', 'Chariot Archer replaces Archer'],
  Russia: ['Zemstvo replaces Mill', 'Cossack replaces Cavalry'],
  Inca: ['Tambos replaces Roadworks', "Warak'aq replaces Archer"],
  Mali: ['Sankore Madrasa replaces University', 'Mandekalu Cavalry replaces Knight'],
};

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`every faction's piece card compares with what it replaces, at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(120_000);
    await mkdir(out, { recursive: true });
    await page.setViewportSize(size);
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await expect(stage).toBeVisible();
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    for (const faction of FACTIONS) {
      const name = FACTION_INFO[faction].name;
      await page.getByRole('option', { name }).click();
      const sheet = stage.getByTestId('faction-sheet');
      await expect(sheet.locator('.fs-sheet-name')).toContainText(name);
      await page.mouse.move(size.width - 2, size.height - 2);
      await page.waitForTimeout(300);
      const card = sheet.locator('.pc');
      await expect(card.first()).toBeVisible();
      const text = (await card.allInnerTexts()).join(' ').replace(/\s+/g, ' ');
      for (const part of PICKER_SAYS[faction]) expect(text, `${faction}: ${part}`).toContain(part);
      expect(await card.locator('.pc-icon.painted img').count(), `${faction} cards without painted art`).toBe(await card.count());
      const over = await card.evaluateAll((els) => els.flatMap((el) => [...el.querySelectorAll<HTMLElement>('.pc-head, .pc-stats, .pc-stat, .pc-vs, .pc-text')].filter((c) => c.scrollWidth > c.clientWidth + 1).map((c) => c.className)));
      expect(over, `${faction} card overflows sideways`).toEqual([]);
      const scroll = await sheet.evaluate((el) => el.scrollHeight - el.clientHeight);
      expect(scroll, `${faction} sheet scrolls by ${scroll}px`).toBeLessThanOrEqual(0);
      const marked = await card.locator('.pc-stat[data-diff]').count();
      const arrows = await card.locator('.pc-stat[data-diff] .ui-mark').count();
      expect(arrows).toBe(marked);
      if (faction === 'Switzerland' || faction === 'Celts' || faction === 'Sparta') {
        await page.screenshot({ path: path.join(out, `sheet-${faction.toLowerCase()}-${size.width}.png`) });
        await card.first().screenshot({ path: path.join(out, `piece-${faction.toLowerCase()}-${size.width}.png`) });
      }
    }
  });

  test(`piece cards read cleanly at ${size.width}x${size.height}`, async ({ page }) => {
    test.setTimeout(120_000);
    await mkdir(artifactOut, { recursive: true });
    await page.setViewportSize(size);
    await page.goto('/');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await expect(stage).toBeVisible();
    await page.evaluate(() => document.fonts.ready.then(() => undefined));
    for (const faction of ['Celts', 'Mongols', 'Switzerland', 'Byzantium', 'Sparta', 'Athens', 'Germany', 'India'] as const) {
      const name = FACTION_INFO[faction].name;
      await page.getByRole('option', { name }).click();
      await expect(stage.getByTestId('faction-sheet').locator('.fs-sheet-name')).toContainText(name);
      await page.mouse.move(size.width - 2, size.height - 2);
      await page.waitForTimeout(400);
      const card = stage.getByTestId('faction-sheet').locator('.pc');
      await expect(card.first()).toBeVisible();
      await card.first().screenshot({ path: path.join(artifactOut, `piece-${faction.toLowerCase()}-${size.width}.png`) });
      if (faction === 'Celts') await page.screenshot({ path: path.join(artifactOut, `sheet-celts-${size.width}.png`) });
      const artifacts = auditBlocks(`${faction} sheet`, await visibleTextBlocks(page));
      expect(artifacts, artifacts.join('\n')).toEqual([]);
      const text = await card.locator('.pc-text').allInnerTexts();
      for (const t of text) expect(t).toMatch(/^[A-Z0-9+][^]*[.)]$/);
    }
  });
}
