import type { Page } from '@playwright/test';
import { setMapSeed } from './mapSeed';
import { test, expect } from './fixtures';
import { FixtureClient, makeStandardSetup } from '../src/test/fixtureEngine';
import { loadFixture, stageHallReport, type GameWindow } from './tour/helpers';

async function startRace(page: Page, advisor: boolean) {
  const client = new FixtureClient();
  const setup = makeStandardSetup('1805', 'Rome', 'India', 'Ada', 'Bo');
  setup.players = setup.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
  await client.newGame(setup);
  const view = client.view(0);
  await loadFixture(page, client.save(), view.turn, advisor);
  return view;
}

test.describe('Victory race on a narrow phone', () => {
  test.use({ viewport: { width: 320, height: 568 }, hasTouch: true, reducedMotion: 'reduce' });
  test('both tracks and the disclosure arrow fit inside the button', async ({ page }) => {
    await startRace(page, false);
    const race = page.locator('.phone-vp-strip');
    await expect(race.locator('.vh-pips i')).toHaveCount(20);
    const arrow = race.getByText('▾', { exact: true });
    const box = (await race.boundingBox())!;
    const caret = (await arrow.boundingBox())!;
    expect(caret.x + caret.width).toBeLessThan(box.x + box.width);
    await arrow.tap();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
  });
});

for (const [width, height] of [[390, 664], [375, 667]]) test.describe(`Phone notices at ${width}×${height}`, () => {
  test.use({ viewport: { width, height }, hasTouch: true, reducedMotion: 'reduce' });
  for (const advisor of [false, true]) test(`a rival point clears the race as supplies appear, advisor ${advisor ? 'on' : 'off'}`, async ({ page }) => {
    const view = await startRace(page, advisor);
    const rival = view.players.find((p) => p.team !== view.team)!;
    await stageHallReport(page, [{ type: 'GreatWorkCompleted', player: rival.id, of: rival.id, building: 'VenetianArsenal', vp: 1, again: false }]);
    const notice = page.getByTestId('point-notice');
    const dismiss = notice.getByRole('button', { name: 'Dismiss' });
    const race = page.locator('.phone-vp-strip');
    const card = page.locator('.advisor-card');
    await expect(notice).toBeVisible();
    await expect(card).toHaveCount(advisor ? 1 : 0);
    for (const revealed of [false, true]) {
      if (revealed) await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        const views = s.views!.slice(), v = views[s.seat];
        views[s.seat] = { ...v, supply: v.supply!.map((x) => ['Iron', 'Niter'].includes(x.resource) ? { ...x, revealed: true } : x) };
        s.set({ views });
      });
      await expect(page.locator('.topbar .supplies')).toHaveCount(revealed ? 1 : 0);
      const close = (await dismiss.boundingBox())!;
      expect(Math.min(close.width, close.height)).toBeGreaterThanOrEqual(44);
      const edge = (await (advisor ? card : race).boundingBox())!;
      expect((await notice.boundingBox())!.y).toBeGreaterThan(edge.y + edge.height);
      for (const target of [race, dismiss]) expect(await target.evaluate((el) => {
        const r = el.getBoundingClientRect();
        return el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
      })).toBe(true);
    }
    await dismiss.tap();
    await expect(notice).toHaveCount(0);
  });
});

test.describe('A point notice during a map lesson', () => {
  test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, reducedMotion: 'reduce' });
  test('the Scout stays tappable when a notice arrives after the advisor', async ({ page }) => {
    test.setTimeout(120_000);
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({
      enabled: true, seen: ['welcome', 'report', 'howToWin', 'tileImprovements', 'cityAutomation'],
    })));
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).tap();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Start game/ }).tap();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      const views = s.views!.slice(), v = views[s.seat];
      views[s.seat] = { ...v, turn: 100, supply: v.supply!.map((x) => ({ ...x, revealed: x.resource === 'Iron' })) };
      s.set({ views, selection: null, techOpen: false });
    });
    await expect(page.getByTestId('advisor')).toHaveAttribute('data-advisor-id', 'autoExplore');
    const ring = page.locator('.advisor-ring.map-target');
    await expect(ring).toBeVisible();
    await stageHallReport(page, [{ type: 'GreatWorkCompleted', player: 1, of: 1, building: 'VenetianArsenal', vp: 1, again: false }]);
    const notice = page.getByTestId('point-notice');
    await expect(notice).toBeVisible();
    await expect.poll(() => page.evaluate(() => {
      const r = document.querySelector('.advisor-ring.map-target')?.getBoundingClientRect();
      const b = document.querySelector('.point-notice')?.getBoundingClientRect();
      return !!r && !!b && r.top > b.bottom && !!document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)?.closest('[data-game-map]');
    })).toBe(true);
    const box = (await ring.boundingBox())!;
    await page.touchscreen.tap(box.x + box.width / 2, box.y + box.height / 2);
    await expect(page.locator('.phone-sheet')).toBeVisible();
  });
});
