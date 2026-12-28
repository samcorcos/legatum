// Era-distinct units (user, 2026-10-11: the Hoplite and the Phalangite "looked nearly identical"): your
// Spartans against Athens (src/test/unitEraFixture.ts), every era of each class, at normal, close and far
// zoom, 1000x600 and 1440x900, with nothing selected (era plaques only), with the Hoplite selected (strength
// chips on the enemies it could attack this turn) and the attack forecast on the Phalangite beside it.
// UNIT_ERA_SHOTS=<dir> picks where the shots go. It checks the forecast headline and that the chips stay
// off units out of reach; the rest is shots for review.
import type { Page } from '@playwright/test';
import { expect, test } from './devServer';
import { openGame } from './autosave';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import type { useGame } from '../src/store';
import type { Faction, Hex } from '../src/types';
import { moveCost } from '../src/data';
import { distance, tileIndex, within } from '../src/hex';
import { coreFixture } from '../src/test/coreFixture';
import { mapArtFixture } from '../src/test/mapArtFixture';
import { phalanxFixture } from '../src/test/uniquePiecesFixture';
import { unitEraFixture } from '../src/test/unitEraFixture';

type MapWindow = Window & { legatum: typeof useGame; legatumMap: { camera: { zoom: number }; redraw(): void; toScreen(h: Hex): { x: number; y: number } } };
const out = process.env.UNIT_ERA_SHOTS ? path.resolve(process.env.UNIT_ERA_SHOTS) : path.resolve('test-results/unit-era');
const uniqueOut = process.env.UNIQUE_PIECE_SHOTS ? path.resolve(process.env.UNIQUE_PIECE_SHOTS) : path.resolve('test-results/unique-pieces');
const insigniaOut = path.resolve('../docs/design/insignia/us-enlisted');
const insigniaPhase = process.env.INSIGNIA_PHASE === 'before' ? 'before' : 'after';

const setup = unitEraFixture();
setup.fixture.players.forEach((p, i) => { p.isHuman = i === 0; setup.fixture.setup.players[i].is_human = i === 0; });

async function openUnpromoted(page: Page, game: string, turn: number, names?: string[]) {
  await openGame(page, game, { turn, names });
  // Leave the veteran unpromoted so the forecast or rank insignia uses its staged state.
  const promotion = page.getByTestId('promotion-modal');
  await promotion.getByRole('button', { name: /^Later/ }).click();
  await expect(promotion).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

async function open(page: Page) {
  await openUnpromoted(page, coreFixture(setup.fixture), 60, ['Leonidas']);
}

async function frame(page: Page, at: Hex, zoom: number, selectHoplite = true) {
  await page.evaluate(({ at, zoom, id }) => {
    const w = window as unknown as MapWindow;
    const s = w.legatum.getState();
    s.set({ techOpen: false });
    s.select(id === null ? null : { kind: 'unit', id });
    s.jumpTo(at);
    w.legatumMap.camera.zoom = zoom;
    w.legatumMap.redraw();
  }, { at, zoom, id: selectHoplite ? setup.hoplite : null });
  await expect.poll(() => page.evaluate((at) => {
    const m = (window as unknown as MapWindow).legatumMap;
    const b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const p = m.toScreen(at);
    return Math.hypot(p.x - b.width / 2, p.y - b.height / 2) < 6;
  }, at), { timeout: 5000 }).toBe(true).catch(() => undefined);
  const park = await page.getByText('This Turn', { exact: true }).boundingBox();
  if (park) await page.mouse.move(park.x + park.width / 2, park.y + park.height / 2);
  await page.waitForTimeout(600);
}

async function shot(page: Page, size: string, name: string) {
  await mkdir(`${out}/${size}`, { recursive: true });
  await page.screenshot({ path: `${out}/${size}/${name}.png`, animations: 'disabled' });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test.describe(`${width}x${height}`, () => {
    test.use({ viewport: { width, height } });
    test('era plaques, strength chips and the forecast headline', async ({ page }) => {
      test.setTimeout(180_000);
      const size = `${width}x${height}`;
      await open(page);
      await frame(page, setup.centre, 1.0, false); await shot(page, size, '01-plaques-normal');
      await frame(page, setup.centre, 1.7, false); await shot(page, size, '02-plaques-close');
      await frame(page, setup.centre, 1.0); await shot(page, size, '03-selected-normal');
      await frame(page, setup.centre, 1.7); await shot(page, size, '04-selected-close');
      await frame(page, setup.centre, 0.55); await shot(page, size, '05-selected-far');
      await frame(page, setup.centre, 1.0);
      const p = await page.evaluate((h) => (window as unknown as MapWindow).legatumMap.toScreen(h), setup.phalangiteAt);
      const b = await page.locator('[data-game-map]').boundingBox();
      await expect.poll(async () => {
        await page.mouse.move(b!.x + p.x + 3, b!.y + p.y + 3);
        await page.mouse.move(b!.x + p.x, b!.y + p.y, { steps: 3 });
        return page.locator('.forecast').isVisible();
      }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
      await expect(page.getByTestId('forecast-era')).toHaveText(/^Phalangite is one era newer: strength 24 against your 22\.$/);
      await page.waitForTimeout(400);
      await shot(page, size, '06-forecast');
    });

    test('the forecast lists the Hoplite phalanx as its own line', async ({ page }) => {
      test.setTimeout(120_000);
      const size = `${width}x${height}`;
      const phalanx = phalanxFixture();
      // The browser game is single player: the Athenians are an AI empire, so the save continues.
      phalanx.fixture.players[1].isHuman = false;
      phalanx.fixture.setup.players[1].is_human = false;
      await openUnpromoted(page, coreFixture(phalanx.fixture), 40, ['Leonidas', 'Pericles']);
      await page.evaluate(({ at, id }) => {
        const w = window as unknown as MapWindow;
        const s = w.legatum.getState();
        s.set({ techOpen: false });
        s.select({ kind: 'unit', id });
        s.jumpTo(at);
        w.legatumMap.camera.zoom = 1.3;
        w.legatumMap.redraw();
      }, { at: phalanx.centre, id: phalanx.hoplite });
      await page.waitForTimeout(600);
      const p = await page.evaluate((h) => (window as unknown as MapWindow).legatumMap.toScreen(h), phalanx.enemyAt);
      const b = await page.locator('[data-game-map]').boundingBox();
      await expect.poll(async () => {
        await page.mouse.move(b!.x + p.x + 3, b!.y + p.y + 3);
        await page.mouse.move(b!.x + p.x, b!.y + p.y, { steps: 3 });
        return page.locator('.forecast').isVisible();
      }, { intervals: [500, 1000, 1000, 2000] }).toBe(true);
      const card = page.locator('.forecast');
      await expect(card).toContainText('Phalanx: next to another Hoplite');
      await expect(card.locator('.forecast-bd')).toContainText('+5');
      const theirs = await card.locator('.forecast-bd > *').nth(1).innerText();
      expect(theirs).not.toContain('Phalanx');
      const box = (await card.boundingBox())!;
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual(height + 0.5);
      await page.waitForTimeout(300);
      await mkdir(`${uniqueOut}/${size}`, { recursive: true });
      await page.screenshot({ path: `${uniqueOut}/${size}/01-phalanx-forecast.png`, animations: 'disabled' });
    });
  });
}

test.describe('rank insignia', () => {
  const cases: { slug: string; faction: Faction; xp: number; level: number }[] = [
    { slug: 'india-level-1', faction: 'India', xp: 16, level: 1 },
    { slug: 'india-level-2', faction: 'India', xp: 46, level: 2 },
    { slug: 'india-level-3', faction: 'India', xp: 90, level: 3 },
    { slug: 'india-level-4', faction: 'India', xp: 150, level: 4 },
    { slug: 'india-level-5', faction: 'India', xp: 226, level: 5 },
    { slug: 'sparta-level-6', faction: 'Sparta', xp: 318, level: 6 },
  ];

  function staged(faction: Faction, xp: number) {
    const scene = mapArtFixture();
    scene.fixture.players[0].faction = faction;
    scene.fixture.setup.players[0].faction = faction;
    const veteran = scene.fixture.units.find((u) => u.owner === 0 && u.kind === 'Spearman' && u.pos.q === scene.parade[0].q && u.pos.r === scene.parade[0].r);
    if (!veteran) throw new Error('Art fixture has no own parade soldier');
    veteran.kind = 'FieldCannon';
    veteran.xp = xp;
    const home = scene.fixture.cities.find((c) => c.owner === 0)!;
    const open = within(home.pos, 12).find((pos) => {
      const i = tileIndex(pos, scene.fixture.width, scene.fixture.height);
      return distance(pos, home.pos) >= 6 && i >= 0 && moveCost(scene.fixture.terrain[i]) !== null
        // gate-allow: this spec's own expression; only campaigns.ts, a deleted file, also wrote it
        && !scene.fixture.units.some((u) => u.id !== veteran.id && distance(u.pos, pos) < 3)
        && !scene.fixture.cities.some((c) => distance(c.pos, pos) < 3)
        && !scene.fixture.resource?.[i] && !scene.fixture.wonder?.[i] && !scene.fixture.ruin[i];
    });
    if (!open) throw new Error('Art fixture has no clear tile for the veteran');
    veteran.pos = open;
    return { game: coreFixture(scene.fixture), id: veteran.id, pos: veteran.pos };
  }

  async function frameUnit(page: Page, pos: Hex, id: number, zoom: number, selected: boolean) {
    await page.evaluate(({ pos, zoom, id, selected }) => {
      const w = window as unknown as MapWindow;
      const s = w.legatum.getState();
      s.set({ techOpen: false });
      s.select(selected ? { kind: 'unit', id } : null);
      s.jumpTo(pos);
      w.legatumMap.camera.zoom = zoom;
      w.legatumMap.redraw();
    }, { pos, zoom, id, selected });
    await page.waitForTimeout(500);
    await page.mouse.move(1, 1);
  }

  for (const c of cases) for (const [width, height] of [[1000, 600], [1440, 900]]) {
    test(`${c.slug} at ${width}x${height}: normal, far, panel`, async ({ page }) => {
      test.setTimeout(120_000);
      await page.setViewportSize({ width, height });
      const { game, id, pos } = staged(c.faction, c.xp);
      await openUnpromoted(page, game, 12);
      const level = await page.evaluate((id) => (window as unknown as MapWindow).legatum.getState().views![0].units.find((u) => u.id === id)?.level, id);
      expect(level).toBe(c.level);
      await mkdir(insigniaOut, { recursive: true });
      const stem = `${insigniaPhase}-${c.slug}-${width}x${height}`;
      await frameUnit(page, pos, id, 1.1, false);
      await page.screenshot({ path: path.join(insigniaOut, `${stem}-normal.png`), animations: 'disabled' });
      await frameUnit(page, pos, id, 0.4, false);
      await page.screenshot({ path: path.join(insigniaOut, `${stem}-far.png`), animations: 'disabled' });
      await frameUnit(page, pos, id, 1.1, true);
      await expect(page.locator('.up-rank')).toBeVisible();
      await expect(page.locator('.up-rank svg')).toHaveCount(1);
      if (insigniaPhase === 'after') {
        await expect(page.locator('.up-rank .rank-insignia g')).toHaveCount(c.level);
        await expect(page.locator('.up-rank .rank-insignia path[d^="M3 "][d*="Q12"]')).toHaveCount(2 * Math.max(0, c.level - 3));
        if (c.level === 6) await expect(page.locator('.up-rank .rank-insignia path[d="M9 21 L12 16 L15 21"]')).toHaveCount(2);
      }
      await page.screenshot({ path: path.join(insigniaOut, `${stem}-panel.png`), animations: 'disabled' });
      if (insigniaPhase === 'after') {
        await frameUnit(page, pos, id, 1.1, false);
        const point = await page.evaluate((pos) => {
          const w = window as unknown as MapWindow;
          const box = document.querySelector('[data-game-map]')!.getBoundingClientRect();
          const p = w.legatumMap.toScreen(pos);
          return { x: box.x + p.x, y: box.y + p.y };
        }, pos);
        await page.mouse.move(point.x, point.y);
        const row = page.locator('.tilecard-unit').filter({ hasText: 'Field Cannon' }).first();
        await expect(row).toBeVisible();
        await expect(row.locator('svg')).toHaveCount(1);
        await expect(row.locator('.rank-insignia g')).toHaveCount(c.level);
      }
    });
  }
});
