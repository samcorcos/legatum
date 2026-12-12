// First contact (celebrate/MeetingTakeover.tsx) on a phone: the plate used the desktop rows, so a long name ran off the
// right edge ("Byzantiu"), the portrait was cut by the cards and the greeting slid behind them. On a phone the plate
// takes the people intro's layout: a small portrait beside the name, the greeting under them, the cards one under
// another, and it scrolls when it is taller than the screen.
import { devices } from '@playwright/test';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import { meetingsForTurn } from '../src/celebrate/moments';
import type { Faction, PlayerView } from '../src/types';
import { loadFixture, type GameWindow } from './tour/helpers';

function save(people: Faction) {
  const setup = wallsFixture();
  const f = setup.fixture;
  f.diplomacy!.contacts = [[0, 1]];
  for (const r of f.diplomacy!.relations) if (r.a === 1 || r.b === 1) Object.assign(r, { state: 'Peace', war_id: null, declarers: [] });
  f.players[1].faction = people; f.setup.players[1].faction = people;
  for (const p of [1, 2]) { f.players[p].isHuman = false; f.setup.players[p].is_human = false; }
  return { game: coreFixture(f), turn: f.turn };
}

async function meet(page: import('@playwright/test').Page, team = false) {
  const view = await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]; }) as PlayerView;
  const before = { ...view, diplomacy: { ...view.diplomacy, met: [] } };
  const after = { ...view, diplomacy: { ...view.diplomacy, met: [1] } };
  const [moment] = meetingsForTurn(before, after, 0);
  if (team) moment.meeting!.members = [{ id: 1, faction: 'Egypt' }, { id: 2, faction: 'Switzerland' }];
  const report = { turn: view.turn, hash: '', events: [[]], moments: [[moment]], alarms: [[]], lines: [[]] };
  await page.evaluate((report) => (window as unknown as GameWindow).legatum.getState().set({ report, alarmSeen: [] }), report);
  const plate = page.getByTestId('meeting-takeover');
  const skip = page.getByTestId('moment-film').getByRole('button', { name: /^Skip/ });
  await expect(plate.or(skip).first()).toBeVisible();
  await skip.evaluateAll((buttons) => (buttons[0] as HTMLButtonElement | undefined)?.click());
  await expect(plate).toBeVisible();
  // The letter unrolls for about 2.4 s.
  await page.waitForTimeout(2600);
  return plate;
}

const overlaps = (a: { y: number; height: number }, b: { y: number; height: number }) => a.y < b.y + b.height - 1 && b.y < a.y + a.height - 1;

for (const name of ['iPhone 8', 'iPhone 13'] as const) test.describe(name, () => {
  const { defaultBrowserType: _, ...device } = devices[name];
  test.use({ ...device, meetings: 'show' });
  for (const [people, team] of [['Byzantium', false], ['Egypt', false], ['Egypt', true]] as const) test(`${people}${team ? ' and a teammate' : ''}: name, portrait and greeting stay whole and clear of the cards`, async ({ page }, info) => {
    const { game, turn } = save(people);
    await loadFixture(page, game, turn);
    const plate = await meet(page, team);
    const width = page.viewportSize()!.width;
    const title = plate.locator('.et-title');
    const t = (await title.boundingBox())!;
    expect(t.x + t.width, 'the name ends inside the screen').toBeLessThanOrEqual(width);
    expect(await title.evaluate((e) => e.scrollWidth - e.clientWidth), 'the name is not cut').toBeLessThanOrEqual(1);
    const firstCard = (await plate.locator('.et-col').first().boundingBox())!;
    for (const part of await plate.locator('.mt-portrait, .mt-greeting').all()) {
      const box = (await part.boundingBox())!;
      expect(box.y, 'starts on screen').toBeGreaterThanOrEqual(0);
      expect(box.x + box.width, 'ends inside the screen').toBeLessThanOrEqual(width);
      expect(overlaps(box, firstCard), 'not under the first card').toBe(false);
    }
    // The cards never overlap one another, and Continue stays at the thumb.
    const cards = await Promise.all((await plate.locator('.et-col').all()).map(async (c) => (await c.boundingBox())!));
    for (let i = 1; i < cards.length; i++) expect(overlaps(cards[i - 1], cards[i]), 'cards one under another').toBe(false);
    const go = (await plate.getByRole('button', { name: /^Continue/ }).boundingBox())!;
    expect(go.y + go.height).toBeLessThanOrEqual(page.viewportSize()!.height);
    await page.screenshot({ path: info.outputPath(`meeting-${people}${team ? '-team' : ''}-${name.replace(/ /g, '-')}.png`) });
    // Scrolled to the end, the last card ends above the sticky Diplomacy/Continue bar.
    await plate.evaluate((el) => el.scrollTo(0, el.scrollHeight));
    await page.waitForTimeout(200);
    const last = (await plate.locator('.et-col').last().boundingBox())!;
    const foot = (await plate.locator('.et-foot').boundingBox())!;
    expect(last.y + last.height, 'the last card ends above the buttons').toBeLessThanOrEqual(foot.y + 1);
    await page.screenshot({ path: info.outputPath(`meeting-${people}${team ? '-team' : ''}-${name.replace(/ /g, '-')}-end.png`) });
  });
});
