// The two turning points of a War, in This Turn (#5029): taking back a declaration, and imposing Peace once their last free city falls.
// Real engine, on a save laid over with a war. LEGATUM_SHOTS=<dir> keeps the screenshots.
import { chooseMission } from './turnActions';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { newestAutosave, openGame, readSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { PAY_WAR, paymentWar } from './limitedWarSave';
import { SIZES } from './tour/helpers';

const SHOTS = process.env.LEGATUM_SHOTS;
type Store = { legatum: typeof useGame };
const game = () => (JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game;
const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as Store).legatum.getState(); return s.orders[s.seat] ?? []; });
const picture = async (page: Page, name: string) => { if (SHOTS) { await page.waitForTimeout(700); await page.screenshot({ path: `${SHOTS}/${name}.png` }); } };
const { winner, loser, turn } = PAY_WAR;

for (const { name, width, height } of SIZES) {
  test(`a War declared this turn is cancelled in This Turn, or on their city (${name})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await openGame(page, game(), { turn });
    /** Declares War on an empire whose city you can see, with an attack on that city. */
    const declared = await page.evaluate(() => {
      const s = (window as unknown as Store).legatum.getState(), v = s.views![s.seat]!;
      const team = (c: (typeof v.cities)[number]) => v.players.find((p) => p.id === c.owner)!.team;
      const open = v.diplomacy.actions.flatMap((a) => (a.order.type === 'DeclareWar' && !a.order.breach && !a.blocked_reason && a.effective_turn === v.turn ? [a.order] : []));
      const city = v.cities.find((c) => open.some((o) => o.against === team(c)))!, unit = v.units.find((u) => u.owner === v.me && u.military)!;
      s.editOrders((os) => [...os, open.find((o) => o.against === team(city))!, { type: 'MoveUnit', unit: unit.id, to: city.pos }]);
      return { unit: unit.id, city: city.id, pos: city.pos };
    });
    const card = page.getByTestId('war-queued'), cancel = card.getByRole('button', { name: 'Cancel War' });
    await expect(card).toContainText(/War on .+ starts this turn/);
    await expect(cancel).toBeInViewport({ ratio: 1 });
    await picture(page, `cancel-war-${name}`);
    // It stays in sight beside a unit's card.
    await page.evaluate((id) => (window as unknown as Store).legatum.getState().select({ kind: 'unit', id }, true), declared.unit);
    await expect(cancel).toBeInViewport({ ratio: 1 });
    await picture(page, `cancel-war-unit-${name}`);
    // On one of their cities the button is on the city's own card, once.
    await page.evaluate(({ city }) => (window as unknown as Store).legatum.getState().select({ kind: 'city', id: city }, true), declared);
    const there = page.getByTestId('foreign-city-actions').getByRole('button', { name: 'Cancel War' });
    await expect(there).toBeInViewport({ ratio: 1 });
    await expect(card).toBeHidden();
    await picture(page, `cancel-war-city-${name}`);
    // Any other open city leaves it in This Turn.
    await page.evaluate(() => { const s = (window as unknown as Store).legatum.getState(), v = s.views![s.seat]!; s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id }, true); });
    await expect(cancel).toBeInViewport({ ratio: 1 });
    await picture(page, `cancel-war-own-city-${name}`);
    await page.keyboard.press('Escape');
    await cancel.click();
    await expect(page.locator('.decision-notice')).toContainText(/War on .+ cancelled, with 1 order that needed it/);
    await expect(card).toHaveCount(0);
    expect((await orders(page)).filter((o) => o.type === 'DeclareWar' || o.type === 'MoveUnit')).toEqual([]);
    await picture(page, `cancel-war-done-${name}`);
  });

  test(`their last free city falls, and This Turn offers to impose Peace once (${name})`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    let attacker = 0, last: { q: number; r: number } = { q: 0, r: 0 };
    const made = paymentWar(game(), { free: 1, known: true, gold: 0, edit: (s, held) => {
      const city = Object.values(s.cities).find((c) => c.owner === loser && !held.includes(c.id))! as (typeof s.cities)[number] & { hp: number; buildings: string[] };
      Object.assign(city, { hp: 0, buildings: [] });
      last = city.pos;
      for (const [id, u] of Object.entries(s.units)) if (u.owner === loser) delete s.units[id];
      const w = s.map.width ?? (s.setup.width!), tile = (p: { q: number; r: number }) => s.map.tiles[p.r * w + p.q + Math.floor(p.r / 2)] as { terrain?: string } | undefined;
      const beside = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]].map(([q, r]) => ({ q: last.q + q!, r: last.r + r! }))
        .find((p) => /Grassland|Plains|Desert|Tundra|Hills/.test(tile(p)?.terrain ?? '') && !Object.values(s.units).some((u) => u.pos.q === p.q && u.pos.r === p.r))!;
      const [id, unit] = Object.entries(s.units).find(([, u]) => u.owner === winner && /Phalangite|Pikeman/.test((u as unknown as { kind: string }).kind))!;
      unit.pos = beside; attacker = Number(id);
      Object.assign(unit, { standing_order: null, fortify: 0 });
    } });
    await openGame(page, made.game, { turn });
    await chooseMission(page);
    await expect(page.getByTestId('impose-alert')).toHaveCount(0);
    await page.evaluate(async ({ unit, to }) => {
      const s = (window as unknown as Store).legatum.getState();
      s.editOrders((os) => [...os, { type: 'MoveUnit', unit, to }]);
      await s.toggleReady();
    }, { unit: attacker, to: last });
    await expect.poll(() => page.evaluate(() => { const s = (window as unknown as Store).legatum.getState(); return s.views![s.seat]!.turn; }), { timeout: 60_000 }).toBe(turn + 1);
    // The turn's own full-screen cards come first.
    const card = page.getByTestId('impose-alert'), button = card.getByRole('button', { name: 'Impose Peace…' });
    await expect(async () => {
      await page.keyboard.press('Escape');
      expect(await page.locator('dialog[open], [data-testid="moment-card"]').count()).toBe(0);
      await expect(button).toBeInViewport({ ratio: 1, timeout: 500 });
    }).toPass({ timeout: 30_000 });
    await expect(card).toContainText('Germany has no free city left');
    await picture(page, `impose-peace-${name}`);
    // It is still there when the game is opened again from its save.
    await expect.poll(async () => (await newestAutosave(page))?.turn).toBe(turn + 1);
    const saved = await newestAutosave(page);
    await page.evaluate(async (save) => { const s = (window as unknown as Store).legatum.getState(); await s.loadSave(save as never); }, saved);
    await expect(page.getByTestId('turn-number')).toContainText(String(turn + 1));
    await expect(button).toBeInViewport({ ratio: 1 });
    await button.click();
    await expect(page.locator('dialog.nt')).toContainText('They can’t refuse');
    await picture(page, `impose-peace-table-${name}`);
  });
}
