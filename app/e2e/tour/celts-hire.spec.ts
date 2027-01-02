// Screen tour, Celtic soldiers for hire (the peoples test, core `hire`; real engine): a new game's first turn with the advisor
// on, the city's soldiers leading to the camp, the camp's hire list, the hire and the soldier it brings; a later game with
// many soldiers; and the capital hiring while no camp can stand.
import type { Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { createState, keepAliveCity, makeStandardSetup } from '../../src/test/fixtureEngine';
import { distance } from '../../src/hex';
import type { MState } from '../../src/test/fixtureState';
import type { PlayerView } from '../../src/types';
import { SIZES, aim, dismissCelebrations, expectGameTurn, hexPoint, loadFixture, selectThing, shot, type GameWindow } from './helpers';

test.describe.configure({ mode: 'parallel' });

function celtsGame(edit?: (s: MState) => void): string {
  const setup = makeStandardSetup('5295', 'Celts', 'Rome', 'You', 'AI');
  setup.players = setup.players.map((p, i) => ({ ...p, is_human: i === 0 }));
  setup.rule_experiments = { ...setup.rule_experiments, peoples_test: true };
  const s = createState(setup);
  edit?.(s);
  return coreFixture(s);
}
const view = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]; }) as Promise<PlayerView>;
/** The mouse rests on the window's top edge, over no control and no tile, so no tip or card covers a panel. */
const park = (page: Page) => page.mouse.move(Math.round(page.viewportSize()!.width * 0.6), 0);
const capital = (v: PlayerView) => v.cities.find((c) => c.owner === v.me)!.id;

for (const size of SIZES) test.describe(`screen tour ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('turn 1: the city leads to the camp, and the camp hires', async ({ page }) => {
    test.setTimeout(120_000);
    await loadFixture(page, celtsGame((s) => { s.players[0].gold = 200; }), 1, true);
    await dismissCelebrations(page);
    await park(page);
    await shot(page, size, '01-celts-turn-1');
    await page.getByRole('button', { name: /^Continue/ }).click();
    await selectThing(page, 'city', capital(await view(page)));
    await park(page);
    await shot(page, size, '02-celts-city-opened');
    const soldiers = page.getByTestId('city-hire');
    await soldiers.scrollIntoViewIfNeeded();
    await expect(soldiers).toContainText('Hire them at a barbarian camp');
    await shot(page, size, '03-celts-city-soldiers');
    await soldiers.locator('[data-hire="Spearman"] button.prod').click();
    const panel = page.getByTestId('hire-panel');
    await expect(panel).toBeVisible();
    await park(page);
    await shot(page, size, '04-celts-camp-hire-list');
    await panel.getByRole('button', { name: 'Hire Spearman' }).click();
    await expect(panel.getByTestId('hire-status')).toContainText('Spearman hired. It appears when the turn ends.');
    await park(page);
    await shot(page, size, '05-celts-hired');
    const before = await view(page), site = before.hire!.sites[0];
    await aim(page, site.at, page.getByTestId('camp-prize'));
    await expect(page.getByTestId('camp-prize')).toContainText('Hires out soldiers to you.');
    await shot(page, size, '06-celts-camp-tile-card');
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().toggleReady());
    await expectGameTurn(page, 2, 30_000);
    const after = await view(page);
    expect(after.units.filter((u) => u.owner === after.me && u.kind === 'Spearman').length).toBe(2);
    expect(after.units.map((u) => u.pos)).toContainEqual(site.soldier_at);
    // The turn reveals a natural wonder, whose film covers the map.
    const film = page.getByRole('button', { name: /^Skip/ });
    await film.click();
    await expect(film).toHaveCount(0);
    await dismissCelebrations(page);
    await park(page);
    await shot(page, size, '07-celts-next-turn');
  });

  test('a later game: many soldiers, some short of Gold or materials', async ({ page }) => {
    test.setTimeout(120_000);
    await loadFixture(page, celtsGame((s) => {
      s.players[0].gold = 150;
      for (const t of ['BronzeWorking', 'IronWorking', 'Mathematics', 'Masonry', 'Writing', 'Currency', 'Mining'] as const) if (!s.players[0].techs.includes(t)) s.players[0].techs.push(t);
    }), 1);
    const v = await view(page);
    await selectThing(page, 'city', capital(v));
    const soldiers = page.getByTestId('city-hire');
    await soldiers.locator('[data-hire] button.prod').first().click();
    await expect(page.getByTestId('hire-panel')).toBeVisible();
    await park(page);
    await shot(page, size, '08-celts-camp-many-soldiers');
    // At least three whole rows show without scrolling, at 1000x600 too.
    expect(await page.getByTestId('hire-panel').locator('.unit-panel-body').evaluate((body) => {
      const foot = body.getBoundingClientRect().bottom;
      return [...body.querySelectorAll('.hire-row')].filter((r) => r.getBoundingClientRect().bottom <= foot + 1).length;
    })).toBeGreaterThanOrEqual(3);
  });

  test('the advisor leads to the camp, then to Hire', async ({ page }) => {
    test.setTimeout(120_000);
    await loadFixture(page, celtsGame((s) => { s.turn = 12; s.players[0].gold = 300; }), 12, { practice: { move: 3, fortify: 3, skip: 3, explore: 3, endTurn: 3, closeResearch: 3 }, seen: ['welcome', 'report', 'howToWin', 'rivers'] });
    await dismissCelebrations(page);
    const advisor = page.getByTestId('advisor'), ring = page.getByTestId('advisor-ring');
    await expect(advisor).toBeVisible();
    // The game opens with a unit in hand, and advice about Gold waits for it to be put down.
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await expect(advisor).toContainText('Click the barbarian camp.');
    await expect(ring).toBeVisible();
    await park(page);
    await shot(page, size, '09-celts-advisor-camp');
    // The card stays off the camp it points at.
    const camp = await hexPoint(page, (await view(page)).hire!.sites[0].at), card = (await advisor.boundingBox())!;
    expect(camp.x > card.x && camp.x < card.x + card.width && camp.y > card.y && camp.y < card.y + card.height).toBe(false);
    await page.mouse.click(camp.x, camp.y);
    await expect(page.getByTestId('hire-panel')).toBeVisible();
    await expect(advisor).toContainText(/Click Hire on /);
    await expect(ring).toBeVisible();
    await park(page);
    await shot(page, size, '10-celts-advisor-hire');
  });

  test('no camp can stand: the capital hires, from its own panel and from a second city', async ({ page }) => {
    test.setTimeout(120_000);
    let second = 0;
    await loadFixture(page, celtsGame((s) => {
      s.players[0].gold = 300;
      const home = s.cities.find((c) => c.owner === 0)!.pos;
      const land = Array.from({ length: s.width * s.height }, (_, i) => { const r = Math.floor(i / s.width); return { q: (i % s.width) - Math.floor(r / 2), r }; })
        .filter((h) => !['Ocean', 'Coast', 'Mountains'].includes(s.terrain[h.r * s.width + h.q + Math.floor(h.r / 2)]));
      const at = land.find((h) => distance(h, home) === 4)!;
      const city = keepAliveCity(s, 0, at);
      city.name = 'Bibracte';
      second = city.id;
      // Camps out of reach of both cities, near enough to keep every tile of their land from getting one.
      const near = [home, at], ours = land.filter((h) => near.some((c) => distance(h, c) <= 1));
      const far: typeof land = [];
      for (let open = ours; open.length; open = ours.filter((h) => far.every((c) => distance(h, c) >= 6))) {
        const keeps = (c: typeof at) => open.filter((h) => distance(h, c) < 6).length;
        far.push(land.filter((h) => near.every((c) => distance(h, c) > 3)).reduce((best, h) => keeps(h) > keeps(best) ? h : best));
      }
      const b = s.barbarians!;
      s.units = s.units.filter((u) => u.owner !== 255);
      b.camps = far.map((pos, id) => ({ id: id + 1, pos, founded_turn: 1, guard: null, scout: null, raiders: [], scout_report: null, raid: null, next_raid_turn: 99, next_spawn_turn: 99 }));
      b.next_camp_id = far.length + 1;
      b.known = { 0: far };
    }), 1);
    await dismissCelebrations(page);
    const v = await view(page);
    expect(v.hire!.sites).toMatchObject([{ capital: true }]);
    await selectThing(page, 'city', second);
    const soldiers = page.getByTestId('city-hire');
    await soldiers.scrollIntoViewIfNeeded();
    await expect(soldiers).toContainText('Hire them at your capital.');
    await park(page);
    await shot(page, size, '11-celts-second-city');
    await soldiers.locator('[data-hire="Spearman"] button.prod').click();
    await expect(soldiers).toContainText('No camp can stand in your land, so your capital hires one soldier a turn.');
    await soldiers.scrollIntoViewIfNeeded();
    await park(page);
    await shot(page, size, '12-celts-capital-hires');
    await soldiers.getByRole('button', { name: 'Hire Spearman' }).click();
    await expect(page.getByTestId('hire-status')).toContainText('Spearman hired.');
    await park(page);
    await shot(page, size, '13-celts-capital-hired');
  });
});
