// War and peace from the Empire view (#5029): taking back a declaration in the Overview, on their city and on the coalition card,
// imposing Peace once their last free city falls, and the forecast's two bars for a unit chosen in Army.
// `EmpirePanel.test.tsx` runs everywhere; this needs a graphics card.
import { chooseMission } from '../turnActions';
import type { Page } from '@playwright/test';
import { readSaveFile } from '../autosave';
import { test, expect } from '../fixtures';
import { PAY_WAR, paymentWar } from '../limitedWarSave';
import { changeView, MAP_ARGS, needsTheMap, openEmpire, openMap, share, showEmpire } from './empireMap';
import { shot, SIZES, type GameWindow } from './helpers';

needsTheMap();
test.use({ channel: 'chromium', launchOptions: { args: MAP_ARGS } });

const { winner, loser, turn } = PAY_WAR;
const SAVE = 'sidebar-mid-t119';
type Point = { q: number; r: number };
/** India beside Germany's last free city, with or without somebody inside it. */
function lastCity(inside: boolean) {
  const save = JSON.parse(readSaveFile(`${SAVE}.current.legatum.gz`)) as { game: string };
  let attacker = 0, pos: Point = { q: 0, r: 0 }, city = 0;
  const made = paymentWar(save.game, { free: 1, known: true, gold: 0, edit: (s, held) => {
    const last = Object.values(s.cities).find((c) => c.owner === loser && !held.includes(c.id))! as (typeof s.cities)[number] & { hp: number; buildings: string[] };
    Object.assign(last, { hp: inside ? 20 : 0, buildings: [] });
    ({ pos, id: city } = last);
    const theirs = Object.entries(s.units).filter(([, u]) => u.owner === loser), guard = theirs.find(([, u]) => /Phalangite|Pikeman|Spearman|Musketman/.test((u as unknown as { kind: string }).kind));
    for (const [id] of theirs) if (!inside || id !== guard![0]) delete s.units[id];
    if (inside) Object.assign(guard![1], { pos, standing_order: null, goto: null });
    const w = s.map.width ?? s.setup.width!, tile = (p: Point) => s.map.tiles[p.r * w + p.q + Math.floor(p.r / 2)];
    const beside = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]].map(([q, r]) => ({ q: pos.q + q!, r: pos.r + r! }))
      .find((p) => /Grassland|Plains|Desert|Tundra|Hills/.test((tile(p) as { terrain?: string } | undefined)?.terrain ?? '') && !Object.values(s.units).some((u) => u.pos.q === p.q && u.pos.r === p.r))!;
    const [id, unit] = Object.entries(s.units).find(([, u]) => u.owner === winner && /Phalangite|Pikeman/.test((u as unknown as { kind: string }).kind))!;
    Object.assign(unit, { pos: beside, standing_order: null, fortify: 0 });
    attacker = Number(id);
  } });
  return { text: JSON.stringify({ ...save, game: made.game }), attacker, pos, city };
}
/** Where a city stands on the screen. */
const place = (page: Page, city: number) => page.evaluate((id) => {
  const w = window as unknown as GameWindow & { legatumMap: { toScreen(h: Point): { x: number; y: number } } }, s = w.legatum.getState();
  const p = w.legatumMap.toScreen(s.views![s.seat]!.cities.find((c) => c.id === id)!.pos), b = document.querySelector('[data-game-map]')!.getBoundingClientRect();
  return { x: p.x + b.left, y: p.y + b.top };
}, city);
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat] ?? []; });

for (const size of SIZES) test.describe(`war and peace in the Empire view ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test.setTimeout(180_000);

  test('one Cancel War: in the Overview, on their city, and on the coalition card', async ({ page }) => {
    await openEmpire(page, SAVE, turn);
    const declared = await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
      const team = (c: (typeof v.cities)[number]) => v.players.find((p) => p.id === c.owner)!.team;
      const open = v.diplomacy.actions.flatMap((a) => (a.order.type === 'DeclareWar' && !a.order.breach && !a.blocked_reason && a.effective_turn === v.turn ? [a.order] : []));
      const city = v.cities.find((c) => open.some((o) => o.against === team(c)))!, unit = v.units.find((u) => u.owner === v.me && u.military)!;
      s.editOrders((os) => [...os, open.find((o) => o.against === team(city))!, { type: 'MoveUnit', unit: unit.id, to: city.pos }]);
      return { city: city.id, team: team(city) };
    });
    const every = page.getByRole('button', { name: 'Cancel War', exact: true }), overview = page.locator('.ep-body').getByTestId('war-queued');
    await expect(overview.getByRole('button', { name: 'Cancel War' })).toBeInViewport({ ratio: 1 });
    await expect(every).toHaveCount(1);
    await shot(page, size, 'empire-cancel-war');

    const city = await place(page, declared.city);
    await page.mouse.click(city.x, city.y);
    await expect(page.getByTestId('foreign-city-actions').getByRole('button', { name: 'Cancel War' })).toBeInViewport({ ratio: 1 });
    await expect(every).toHaveCount(1);
    await shot(page, size, 'empire-cancel-war-city');
    await page.keyboard.press('Escape');
    await expect(overview).toBeVisible();

    // They lead the race now: the coalition card names them, and has the button instead.
    await page.evaluate((team) => { (window as unknown as { leader: number }).leader = team; }, declared.team);
    await changeView(page, (v) => {
      const { leader } = window as unknown as { leader: number };
      v.standings = v.standings.map((x) => ({ ...x, target: 10, vp: x.team === leader ? 5 : 2 }));
    });
    const card = page.locator('.empire-panel').getByTestId('coalition-strip').getByRole('button', { name: 'Cancel War', exact: true });
    await expect(card).toBeInViewport({ ratio: 1 });
    await expect(every).toHaveCount(1);
    await shot(page, size, 'empire-cancel-war-coalition');
    await card.click();
    await expect(every).toHaveCount(0);
    expect((await orders(page)).filter((o) => o.type === 'DeclareWar' || o.type === 'MoveUnit')).toEqual([]);
    expect(await share(page)).toBe(1);
  });

  test('their last free city falls, and the Overview offers to impose Peace', async ({ page }) => {
    const { text, attacker, pos } = lastCity(false);
    await openMap(page, SAVE, turn, text);
    await chooseMission(page);
    await page.evaluate(async ({ unit, to }) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.editOrders((os) => [...os, { type: 'MoveUnit', unit, to }]);
      await s.toggleReady();
    }, { unit: attacker, to: pos });
    await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.turn; }), { timeout: 60_000 }).toBe(turn + 1);
    // The turn's own full-screen cards come first.
    await expect(async () => {
      await page.keyboard.press('Escape');
      expect(await page.locator('dialog[open], [data-testid="moment-card"]').count()).toBe(0);
      await expect(page.getByTestId('impose-alert')).toBeVisible({ timeout: 500 });
    }).toPass({ timeout: 30_000 });
    await showEmpire(page);
    const offer = page.locator('.ep-body').getByTestId('impose-alert'), button = offer.getByRole('button', { name: 'Impose Peace…' });
    await expect(button).toBeInViewport({ ratio: 1 });
    await expect(page.getByTestId('impose-alert')).toHaveCount(1);
    await shot(page, size, 'empire-impose-peace');
    await button.click();
    await expect(page.locator('dialog.nt')).toContainText('They can’t refuse');
    await shot(page, size, 'empire-impose-peace-table');
  });

  test('a unit chosen in Army opens the close map, where the forecast has both bars', async ({ page }) => {
    const { text, attacker, city } = lastCity(true);
    await openMap(page, SAVE, turn, text);
    await showEmpire(page);
    await page.locator('.ep-nav').getByRole('button', { name: 'Army' }).click();
    const type = await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views![s.seat]!.units.find((u) => u.id === id)!.kind; }, attacker);
    const row = page.locator(`[data-testid="empire-unit"][data-unit="${attacker}"]`);
    await page.locator(`[data-testid="empire-type"][data-type="land-${type}"]`).getByRole('button').first().click();
    await row.click();
    await expect.poll(() => share(page), { timeout: 20_000 }).toBe(0);
    const forecast = page.getByTestId('forecast-assault-garrison');
    await expect.poll(async () => {
      const at = await place(page, city);
      await page.mouse.move(at.x + 3, at.y + 3);
      await page.mouse.move(at.x, at.y, { steps: 3 });
      return forecast.isVisible();
    }, { intervals: [500, 1000, 1000, 2000], timeout: 40_000 }).toBe(true);
    await expect(forecast).toBeInViewport({ ratio: 1 });
    await shot(page, size, 'empire-army-forecast');
  });
});
