// A rival's unit in the phone tray: a long name wraps instead of being cut, and the class is a tag whose slip holds the
// rule (docs/design/phone-native/02-spec.md, "Icon and number, tap to explain").
import type { Page } from '@playwright/test';
import { test, expect } from './fixtures';
import { seedSave, readSaveFile } from './autosave';
import type { GameWindow } from './tour/helpers';

const save = readSaveFile('p892-race-panel-t203.current.legatum.gz');

async function openSave(page: Page) {
  await page.route(/cinematics\.playlegatum\.com/, (r) => r.fulfill({ status: 204, body: '' }));
  await seedSave(page, save);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).tap();
  await expect.poll(() => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.views?.[s.seat]?.turn ?? 0; }), { timeout: 90_000 }).toBeGreaterThan(1);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

for (const size of [{ width: 390, height: 664 }, { width: 320, height: 568 }]) test.describe(`${size.width}x${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true, deviceScaleFactor: 2 });
  test("a rival unit's name shows whole and its class explains itself", async ({ page }, info) => {
    test.setTimeout(150_000);
    await openSave(page);
    const tray = page.getByTestId('mobile-unit-tray'), slip = page.locator('.tip-bubble:visible');
    for (const [kind, name] of [['AutonomousArmour', 'Autonomous Armour'], ['Artillery', 'Artillery'], ['Spearman', 'Spearman']] as const) {
      await page.evaluate((kind) => {
        const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
        const own = v.units.find((u) => u.owner === v.me && u.military)!, foe = v.players.find((p) => p.team !== v.team)!;
        v.units = [...v.units.filter((u) => u.id !== 99_999), { ...own, id: 99_999, owner: foe.id, kind, name: null, promotion_choices: null }] as typeof v.units;
        st.setState({ views, techOpen: false });
        st.getState().select({ kind: 'unit', id: 99_999 });
      }, kind);
      const title = tray.getByRole('heading');
      await expect(title).toHaveText(name);
      expect(await title.evaluate((el) => el.scrollWidth - el.clientWidth), 'the name is not cut').toBeLessThanOrEqual(0);
      await page.screenshot({ path: info.outputPath(`${kind}-${size.width}.png`) });
      await tray.locator('.m-line .tip-trigger').tap();
      await expect(slip).toHaveCount(1);
      await expect(slip).toContainText(kind === 'Spearman' ? 'Beats mounted' : 'No class bonuses for or against it.');
      const s = (await slip.boundingBox())!, t = (await tray.boundingBox())!;
      await page.screenshot({ path: info.outputPath(`${kind}-slip-${size.width}.png`) });
      expect(s.y + s.height, 'the slip ends above the tray').toBeLessThanOrEqual(t.y);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
      await expect(slip).toHaveCount(0);
    }
  });

  test('the × keeps its tap area beside four stats, and a long reason stays under its own order', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openSave(page);
    const tray = page.getByTestId('mobile-unit-tray');
    const become = (kind: string, stats: object) => page.evaluate(({ kind, stats }) => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      const own = v.units.find((u) => u.owner === v.me && u.military)!;
      Object.assign(own, { kind, name: null, promotion_choices: null, hp: 100, upgrade_to: undefined, upgrade_need: null, ...stats });
      v.research.known = v.research.known.filter((t) => t !== 'MechanisedWarfare');
      st.setState({ views, techOpen: false });
      st.getState().select({ kind: 'unit', id: own.id });
    }, { kind, stats });
    await become('RocketArtillery', { ranged: 88, range: 3, strength: 60 });
    await expect(tray.locator('.m-st')).toHaveCount(4);
    await page.screenshot({ path: info.outputPath(`four-stats-${size.width}.png`) });
    // How much of the ×'s 44 px square a tap reaches, down its middle.
    const reach = await tray.locator('.m-x').evaluate((x) => {
      const b = x.getBoundingClientRect(), cx = b.x + b.width / 2, cy = b.y + b.height / 2;
      return Array.from({ length: 44 }, (_, i) => document.elementFromPoint(cx, cy - 21.5 + i)).filter((el) => x.contains(el)).length;
    });
    expect(reach, 'the × answers over its whole height').toBeGreaterThanOrEqual(43);
    await become('Infantry', { ranged: 0, range: 0, strength: 60 });
    const reason = tray.locator('.m-orb small', { hasText: 'Needs Mechanised Warfare' });
    await expect(reason).toBeVisible();
    expect(await reason.evaluate((el) => getComputedStyle(el).color === getComputedStyle(el.parentElement!).color), 'a blocked order is muted, not red').toBe(true);
    await page.screenshot({ path: info.outputPath(`long-reason-${size.width}.png`) });
    for (const small of await tray.locator('.m-orb small').all()) expect(await small.evaluate((el) => el.scrollWidth - el.clientWidth), 'a reason fits its column').toBeLessThanOrEqual(0);
    const orbs = await tray.locator('.m-orb').evaluateAll((els) => els.map((el) => { const b = el.getBoundingClientRect(); return [b.left, b.right] as const; }));
    for (const [i, [left, right]] of orbs.entries()) {
      expect(right - left, 'each order keeps room for its 48 px circle').toBeGreaterThanOrEqual(48);
      if (i) expect(left, 'orders do not overlap').toBeGreaterThanOrEqual(orbs[i - 1]![1]);
    }
    // The unit page has no limit of five: six orders, two with long reasons, wrap instead of running past the edge.
    await tray.getByRole('button', { name: 'More' }).tap();
    const page6 = page.locator('.m-unit-orbs');
    await expect(page6).toBeVisible();
    await page6.evaluate((row) => {
      const labels = [['Move', ''], ['Explore', ''], ['Auto-fire', ''], ['Join', 'Lucerne'], ['Upgrade', 'Needs Military Engineering'], ['Siege', 'Not in your territory']];
      const one = row.querySelector('.m-orb')!;
      row.replaceChildren(...labels.map(([label, why]) => {
        const orb = one.cloneNode(false) as HTMLElement, small = document.createElement('small');
        orb.append(one.querySelector('u')!.cloneNode(true), label!); small.textContent = why!;
        if (why) orb.append(small);
        return orb;
      }));
    });
    const right = await page6.locator('.m-orb').evaluateAll((els) => Math.max(...els.map((el) => el.getBoundingClientRect().right)));
    expect(right, 'every order is on screen').toBeLessThanOrEqual(size.width - 8);
    expect(await page.locator('.m-unit-page .m-sheet-body').evaluate((el) => el.scrollWidth - el.clientWidth), 'the page never scrolls sideways').toBeLessThanOrEqual(0);
    await page.screenshot({ path: info.outputPath(`six-orders-${size.width}.png`) });
  });

  test('a tapped stat explains itself above the tray, clear of the orders', async ({ page }, info) => {
    test.setTimeout(150_000);
    await openSave(page);
    const tray = page.getByTestId('mobile-unit-tray'), slip = page.locator('.tip-bubble:visible');
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      const unit = v.units.find((u) => u.owner === v.me && u.military && u.ranged > 0 && u.max_moves <= 3)!;
      unit.promotion_choices = null;
      const col = unit.pos.q + ((unit.pos.r - (unit.pos.r & 1)) >> 1);
      v.tiles[unit.pos.r * v.width + col]!.road = 1;
      st.setState({ views, techOpen: false });
      st.getState().select({ kind: 'unit', id: unit.id });
    });
    await expect(tray).toBeVisible();
    expect(await tray.locator('.move-pips i.bonus').count(), 'the road adds gilt pips').toBeGreaterThan(0);
    const stats = tray.locator('.m-st');
    for (let i = 0; i < await stats.count(); i++) {
      await stats.nth(i).tap();
      await expect(slip).toHaveCount(1);
      const s = (await slip.boundingBox())!, t = (await tray.boundingBox())!;
      if (i === 1) await page.screenshot({ path: info.outputPath(`moves-tip-${size.width}.png`) });
      expect(s.width).toBeLessThanOrEqual(280);
      expect(s.y).toBeGreaterThanOrEqual(0);
      expect(s.y + s.height, 'the slip ends above the tray').toBeLessThanOrEqual(t.y);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
      await expect(slip).toHaveCount(0);
    }
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), v = s.views![s.seat]!;
      st.getState().select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
    });
    const city = page.getByTestId('city-tray'), yields = city.locator('.m-cstat');
    await expect(city).toBeVisible();
    expect(await yields.count(), 'the city tray shows its yields').toBeGreaterThan(3);
    let scrolled = 0;
    for (let i = 0; i < await yields.count(); i++) {
      await yields.nth(i).tap();
      await expect(slip).toHaveCount(1);
      const s = (await slip.boundingBox())!, t = (await city.boundingBox())!, row = (await page.locator('.m-top').boundingBox())!;
      if (i === 0) await page.screenshot({ path: info.outputPath(`city-tip-${size.width}.png`) });
      const grow = await yields.nth(i).getByTestId('city-stat-grow').count() > 0;
      if (grow) await page.screenshot({ path: info.outputPath(`grow-tip-${size.width}.png`) });
      await expect(slip.getByText('it claims one of the nearest unowned tiles'), 'only the growth slip says how the next tile is picked').toHaveCount(grow ? 1 : 0);
      expect(s.y, 'the slip starts under the top row').toBeGreaterThanOrEqual(row.y + row.height);
      expect(s.y + s.height, 'the slip ends above the city tray').toBeLessThanOrEqual(t.y);
      const close = slip.getByRole('button', { name: 'Close breakdown' }), before = (await close.boundingBox())!;
      if (await slip.evaluate((el) => { el.scrollTop = el.scrollHeight; return el.scrollTop > 0; })) {
        scrolled++;
        const last = (await slip.locator('.bd > :last-child').boundingBox())!;
        expect(last.y + last.height, 'the last line can be reached').toBeLessThanOrEqual(s.y + s.height);
        if (i === 0) await page.screenshot({ path: info.outputPath(`city-tip-end-${size.width}.png`) });
      }
      expect((await close.boundingBox())!.y, 'the × stays put').toBeCloseTo(before.y, 0);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
      await expect(slip).toHaveCount(0);
    }
    if (size.width === 320) expect(scrolled, 'a breakdown was long enough to scroll').toBeGreaterThan(0);
    await page.getByTestId('city-tray-page').tap();
    const big = page.getByTestId('city-page-yields').locator('.m-cstat');
    await expect(big.first()).toBeVisible();
    for (let i = 0; i < await big.count(); i++) {
      await big.nth(i).tap();
      await expect(slip).toHaveCount(1);
      const s = (await slip.boundingBox())!, own = (await big.nth(i).boundingBox())!, row = (await page.locator('.m-top').boundingBox())!;
      if (i === 0) await page.screenshot({ path: info.outputPath(`city-page-tip-${size.width}.png`) });
      expect(s.y, 'the slip starts under the top row').toBeGreaterThanOrEqual(row.y + row.height);
      expect(s.y >= own.y + own.height || s.y + s.height <= own.y, 'the slip leaves its own figure clear').toBe(true);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    }
    await page.getByTestId('city-page-close').tap();
    const coin = (await page.locator('.m-coin').first().boundingBox())!;
    await page.locator('.m-coin').first().tap();
    await expect(slip).toHaveCount(1);
    expect((await slip.boundingBox())!.y, 'the slip opens under its coin').toBeGreaterThanOrEqual(coin.y + coin.height);
    const under = (await slip.boundingBox())!;
    expect(under.y + under.height, 'the slip ends above the open tray').toBeLessThanOrEqual((await city.boundingBox())!.y);
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    await city.locator('.m-bcard').first().tap();
    const build = page.getByTestId('build-detail'), coins = page.locator('.m-coin');
    await expect(build).toBeVisible();
    const coal = page.getByTestId('supply-Coal');
    await expect(coal, 'the Coal coin is up').toBeVisible();
    for (let i = 0; i < await coins.count(); i++) {
      await coins.nth(i).tap();
      await expect(slip).toHaveCount(1);
      await page.screenshot({ path: info.outputPath(`build-coin-${i}-${size.width}.png`) });
      const s = (await slip.boundingBox())!, own = (await coins.nth(i).boundingBox())!;
      expect(s.y + s.height, `coin ${i}: the slip ends above the build tray`).toBeLessThanOrEqual((await build.boundingBox())!.y);
      expect(s.y >= own.y + own.height || s.y + s.height <= own.y || s.x + s.width <= own.x || s.x >= own.x + own.width, `coin ${i}: the slip leaves its coin clear`).toBe(true);
      await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    }
    await page.evaluate(() => {
      const st = (window as unknown as GameWindow).legatum, s = st.getState(), views = structuredClone(s.views!), v = views[s.seat]!;
      const mine = v.cities.filter((c) => c.owner === v.me), supply = v.supply!.find((x) => x.resource === 'Coal')!;
      supply.used = { total: 6, parts: Array.from({ length: 6 }, (_, i) => [`Factory in ${mine[i % mine.length]!.name}`, 1]) };
      st.setState({ views });
    });
    await coal.tap();
    await expect(slip).toHaveCount(1);
    const coalSlip = (await slip.boundingBox())!, spare = (await slip.locator('.bd-total').first().boundingBox())!;
    expect(spare.y + spare.height, 'the Spare line shows without a scroll').toBeLessThanOrEqual(coalSlip.y + coalSlip.height);
    const live = await slip.locator('.supply-show-map').first().evaluate((el) => {
      el.scrollIntoView({ block: 'center' });
      const r = el.getBoundingClientRect(), x = r.left + r.width / 2;
      return Array.from({ length: Math.floor(r.height) }, (_, i) => document.elementFromPoint(x, r.top + i + 0.5)).filter((hit) => hit === el).length;
    });
    expect(live, 'the link takes taps over its full height').toBeGreaterThanOrEqual(43);
    await slip.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    const lastRow = (await slip.locator('.bd > :last-child').last().boundingBox())!;
    expect(lastRow.y + lastRow.height, 'the last line can be reached').toBeLessThanOrEqual(coalSlip.y + coalSlip.height);
    await page.screenshot({ path: info.outputPath(`coal-end-${size.width}.png`) });
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const turn = page.locator('.m-turn');
    await expect(turn).toBeVisible();
    await page.locator('.m-treasury').tap();
    await expect(slip).toHaveCount(1);
    await page.screenshot({ path: info.outputPath(`treasury-tip-${size.width}.png`) });
    const gold = (await slip.boundingBox())!;
    expect(gold.y + gold.height, 'the slip ends above the turn button').toBeLessThanOrEqual((await turn.boundingBox())!.y);
    await slip.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    await page.locator('.m-treasury').tap();
    await expect(slip).toHaveCount(1);
    expect(await slip.evaluate((el) => el.scrollTop), 'a slip opens at its top').toBe(0);
    await slip.getByRole('button', { name: 'Close breakdown' }).tap();
    await turn.tap();
    const foot = page.locator('.m-sheet-foot');
    await expect(foot).toBeVisible();
    await page.locator('.m-treasury').tap();
    await expect(slip).toHaveCount(1);
    await page.screenshot({ path: info.outputPath(`sheet-treasury-${size.width}.png`) });
    await expect.poll(async () => {
      const over = (await slip.boundingBox())!;
      return (await foot.boundingBox())!.y - over.y - over.height;
    }, "the slip ends above the sheet's button").toBeGreaterThanOrEqual(0);
  });
});
