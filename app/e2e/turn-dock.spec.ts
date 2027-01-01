import type { useGame } from '../src/store';
import type { PlayerView } from '../src/types';
import { expectSidebarReachable, revealSidebar } from './sidebarAssertions';
import { newestGameState, openGame, openSaveFile } from './autosave';
import { openRivals } from './rivalsDrawer';
import { loadFixture, stageHallReport } from './tour/helpers';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { explorationCoreSave } from '../src/test/explorationFixture';
import { createState, makeStandardSetup } from '../src/test/fixtureEngine';
import { wallsFixture } from '../src/test/wallsFixture';

type GameWindow = Window & { legatum: typeof useGame };

// Playtest 2 pre-gate: at 1440×900, opening a long Cities seen list grew This Turn up over
// the Victory Race links and clipped the first city row. The dock must stay in its slot.
for (const look of ['atlas'] as const) {
  test(`${look} 1440×900: a long Cities seen list scrolls inside This Turn, below the Victory Race`, async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    await page.keyboard.press('b');
    await page.locator('.seatbar').getByRole('button', { name: /^(Ready anyway|End turn)/ }).click();
    const confirm = page.getByRole('button', { name: 'End turn anyway', exact: true });
    if (await confirm.isVisible().catch(() => false)) await confirm.click();
    await expect(page.getByTestId('turn-number')).toHaveText('2');
    // Many known cities (as in a long game): add foreign cities to the local view only.
    await page.evaluate(() => {
      const store = (window as unknown as { legatum: { getState(): { views: unknown[]; set(p: object): void } } }).legatum;
      const s = store.getState(), v = structuredClone(s.views[0]) as { me: number; players: { id: number }[]; cities: { id: number; owner: number; name: string; detail: unknown }[] };
      const base = v.cities[0];
      const rivals = v.players.map((p) => p.id).filter((id) => id !== v.me);
      for (let i = 0; i < 12; i++) v.cities.push({ ...base, id: 900 + i, owner: rivals[i % rivals.length], name: `Far City ${i}`, detail: null });
      s.set({ views: [v] });
    });
    // An open city hides This Turn (#4910). Escape closes it only from the map: from the turn button, the first one goes back to the map.
    await page.locator('[data-game-map]').focus();
    await page.keyboard.press('Escape');
    await expect(page.locator('.city-panel')).toHaveCount(0);
    await revealSidebar(page, 'turn-more');
    await page.locator('details.city-list summary').click();
    await expectSidebarReachable(page);
    await page.locator('.sidebar-scroll').evaluate(el => { el.scrollTop = 0; });
    // The Leader Ribbon's ledger stays clickable.
    await page.getByTestId('leader-ribbon-ledger').click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
  });
}

// The primary action stays whole at the laptop size with up to two AI teammates,
// and the score sheet closes back onto it.
for (const teammates of [0, 1, 2]) {
  test(`1000×600 with ${teammates} AI teammate${teammates === 1 ? '' : 's'}: the turn's primary action stays in the window`, async ({ page }) => {
    await page.setViewportSize({ width: 1000, height: 600 });
    const fixture = wallsFixture().fixture;
    fixture.players.forEach((p, i) => {
      p.isHuman = i === 0;
      fixture.setup.players[i].is_human = i === 0;
      if (i > 0 && i <= teammates) {
        p.team = fixture.players[0].team;
        fixture.setup.players[i].team = fixture.setup.players[0].team;
      }
    });
    await openGame(page, coreFixture(fixture), { turn: 2 });
    await expect(page.locator('.seatbar .local-seat')).toHaveCount(0);
    const whole = async (selector: string) => {
      const el = page.locator(selector).first();
      await expect(el).toBeVisible();
      const b = (await el.boundingBox())!;
      expect(b.y, `${selector} top`).toBeGreaterThanOrEqual(0);
      expect(b.y + b.height, `${selector} bottom`).toBeLessThanOrEqual(600);
      // Nothing clips or covers it: its centre hits the control itself.
      expect(await el.evaluate((node) => {
        const r = node.getBoundingClientRect();
        return node.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
      }), `${selector} is not covered or clipped`).toBe(true);
      return b;
    };
    const dock = (await page.locator('.seatbar').boundingBox())!;
    const cta = await whole('.seatbar .cta');
    await whole('.seatbar .ready-anyway');
    expect(cta.y + cta.height).toBeLessThanOrEqual(dock.y + dock.height);
    const scroll = (await page.locator('.sidebar-scroll').boundingBox())!;
    expect(scroll.y + scroll.height).toBeLessThanOrEqual(cta.y);
    // The objective sheet is a modal: it covers the dock while open and gives it back whole on Escape.
    await page.getByTestId('leader-ribbon-ledger').click();
    await expect(page.getByTestId('objective-sheet')).toBeVisible();
    const sheet = (await page.getByTestId('objective-sheet').boundingBox())!;
    expect(sheet.y).toBeGreaterThanOrEqual(0);
    expect(sheet.y + sheet.height).toBeLessThanOrEqual(600);
    await page.keyboard.press('Escape');
    await expect(page.getByTestId('objective-sheet')).toHaveCount(0);
    await whole('.seatbar .cta');
  });
}

test.describe('celebration ribbon, sidebar drawer focus, and turn workload', () => {
  for (const [width, height] of [[1000, 600], [1440, 900]]) test.describe(`Desktop capture at ${width}×${height}`, () => {
    test.use({ viewport: { width, height } });
    test('the leader ribbon leaves celebration controls clickable', async ({ page }, info) => {
      const setup = makeStandardSetup('1768', 'Sparta', 'Mongols', 'Ada', 'Rival');
      setup.rule_experiments = { start_met: true };
      setup.players = setup.players.slice(0, 6).map((p, team) => ({ ...p, team, is_human: team === 0 }));
      const state = createState(setup);
      state.turn = 32;
      const city = state.cities.find(c => c.owner === 0)!;
      city.name = 'Sarai';
      city.founder = 1;
      await loadFixture(page, coreFixture(state), state.turn);
      await page.evaluate(() => {
        const game = (window as unknown as GameWindow).legatum.getState();
        game.select(null);
        game.set({ techOpen: false });
      });
      await expect(page.locator('.leader-ribbon .lr-ring')).toHaveCount(6);
      const ribbon = page.locator('.leader-ribbon');
      const bounds = await ribbon.boundingBox();
      const card = page.locator('.moment-card');
      for (const action of ['dismiss', 'escape', 'map']) {
        await stageHallReport(page, [{ type: 'CityCaptured', city: city.id, from: 1, to: 0 }]);
        await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ reportOpen: true, focus: null }));
        await expect(card).toContainText('Captured from the Mongols');
        if (action === 'dismiss') {
          expect(await ribbon.boundingBox()).toEqual(bounds);
          await page.screenshot({ path: info.outputPath('celebration.png'), animations: 'disabled' });
          await card.getByRole('button', { name: 'Dismiss celebration' }).click();
        } else if (action === 'escape') {
          await page.keyboard.press('Escape');
        } else {
          await card.getByRole('button', { name: 'Show on map' }).click();
          expect(await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().focus?.hex)).toEqual(city.pos);
        }
        await expect(card).toHaveCount(0);
        await expect(page.locator('.report')).toContainText('You captured Sarai from the Mongols');
      }
    });
  });

  test('focus and scrollIntoView reveal whole Rivals drawer controls at 1000x600', async ({ page }) => {
    const SHOTS = process.env.SIDEBAR_MORE_SHOTS;
    await page.setViewportSize({ width: 1000, height: 600 });
    await openSaveFile(page, 'p892-alliance-loop-t20.current.legatum.gz', { waitTurn: 20, timeout: 90_000 });
    await page.evaluate(() => {
      const store = (window as unknown as GameWindow).legatum, s = store.getState();
      const v: PlayerView = structuredClone(s.views![s.seat]);
      const others = v.standings.map((x) => x.team).filter((t) => t !== v.team);
      v.standings = v.standings.map((x) => ({ ...x, target: 10, vp: x.team === others[0] ? 5 : 2 }));
      v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), ...others])];
      store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    });
    await openRivals(page);
    const drawer = page.getByTestId('leader-ribbon-popover');
    const more = page.getByTestId('sidebar-more');
    await expect(drawer.locator('.rv-row')).toHaveCount(8);
    await expect(drawer.getByTestId('coalition-strip').getByRole('button').first()).toBeVisible();
    await expect(more).toBeVisible();
    await expect(more).toHaveText(/^\+\d+ more empires?$/);
    await expect(more).toHaveCSS('background-color', await drawer.evaluate((el) => getComputedStyle(el).backgroundColor));

    const controls = await drawer.locator('button.rv-row, [data-testid="coalition-strip"] button').all();
    for (const reveal of ['focus', 'scrollIntoView'] as const) {
      let revealedBelowFold = 0;
      for (const control of controls) {
        const at = await control.evaluate((el: HTMLElement, how) => {
          const scroller = el.closest<HTMLElement>('[data-testid="leader-ribbon-popover"]')!;
          scroller.scrollTop = 0;
          const viewportTop = () => scroller.getBoundingClientRect().top + scroller.clientTop;
          const startedBelow = el.getBoundingClientRect().bottom > viewportTop() + scroller.clientHeight + 1;
          if (how === 'focus') el.focus();
          else el.scrollIntoView({ block: 'nearest' });
          const row = el.getBoundingClientRect();
          const top = viewportTop();
          const bar = scroller.parentElement?.querySelector('[data-testid="sidebar-more"]')?.getBoundingClientRect();
          return { rowTop: row.top, rowBottom: row.bottom, top, bottom: top + scroller.clientHeight,
            barTop: bar?.top, startedBelow, scrollTop: scroller.scrollTop };
        }, reveal);
        const label = `${reveal} on "${(await control.textContent())?.trim().slice(0, 24)}"`;
        if (reveal === 'focus') await expect(control).toBeFocused();
        expect(at.rowTop, label).toBeGreaterThanOrEqual(at.top - 1);
        expect(at.rowBottom, label).toBeLessThanOrEqual(Math.min(at.bottom, at.barTop ?? at.bottom) + 1);
        if (at.startedBelow) {
          expect(at.scrollTop, label).toBeGreaterThan(0);
          revealedBelowFold++;
          if (SHOTS && reveal === 'focus' && revealedBelowFold === 1) {
            await page.screenshot({ path: `${SHOTS}/1000x600-row-above-bar.png` });
          }
        }
      }
      expect(revealedBelowFold, `${reveal} reaches controls below the visible drawer`).toBeGreaterThan(0);
    }
  });

  test.describe('turn workload', () => {
    type Save = { archive: { turn_times: { turn: number; workload: Record<string, number | boolean> }[] } };
    test.use({ hasTouch: true });
    for (const worker of [true, false]) {
      test(`turn workload survives Continue (worker=${worker})`, async ({ page }) => {
        await page.addInitScript(({ game, worker }) => {
          if (!location.protocol.startsWith('http')) return;
          if (!worker) Object.defineProperty(window, 'Worker', { value: undefined });
          if (sessionStorage.getItem('seeded')) return;
          sessionStorage.setItem('seeded', '1');
          localStorage.setItem('legatum.autosave.v1', JSON.stringify({
            format: 'legatum-save', version: 1, client: 'wasm', turn: 1, names: ['Explorer'], savedAt: new Date().toISOString(), game,
          }));
          localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
        }, { game: explorationCoreSave(), worker });
        await page.goto('/?client=wasm');
        await page.getByRole('button', { name: /^Continue/ }).click();
        const auto = page.getByRole('button', { name: /^Auto-explore/ });
        await expect(auto).toBeVisible();
        await page.keyboard.press('Shift');
        for (const key of ['Control+F8', 'Meta+F8', 'Alt+F8', 'F8']) await page.keyboard.press(key);
        await page.mouse.move(600, 400);
        await page.mouse.down();
        await page.mouse.move(650, 400);
        await page.mouse.up();
        await auto.tap();
        await page.getByRole('button', { name: /^Stop auto-explore/ }).click();
        await auto.click();
        const advance = () => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().toggleReady());
        await advance();
        await expect(page.getByTestId('turn-number')).toHaveText('2');
        const times = async () => (await newestGameState<Save>(page)).archive.turn_times;
        await expect.poll(times).toHaveLength(1);
        const first = (await times())[0]!;
        expect(first.turn).toBe(1);
        expect(first.workload).toMatchObject({ partial: true, cities: 1, units: 1, clicks: 2, taps: 1, unit_inputs: 3, key_presses: 1, order_edits: 3 });
        const checkpoint = await page.evaluate(() => {
          const { client } = (window as unknown as GameWindow).legatum.getState();
          return { worker: client!.usesWorker, times: JSON.parse(client!.publicArchive!()).turn_times };
        });
        expect(checkpoint).toEqual({ worker, times: [first] });
        await page.reload();
        await page.getByRole('button', { name: /^Continue/ }).click();
        await expect(page.getByTestId('turn-number')).toHaveText('2');
        await advance();
        await expect(page.getByTestId('turn-number')).toHaveText('3');
        await expect.poll(times).toHaveLength(2);
        const rows = await times();
        expect(rows[0]).toEqual(first);
        expect(rows[1]!.workload).toMatchObject({ partial: true, clicks: 0, taps: 0, key_presses: 0, order_edits: 0, automated_orders: 1 });
        await advance();
        await expect.poll(times).toHaveLength(3);
        const full = (await times())[2]!.workload;
        expect(full).toMatchObject({ clicks: 0, taps: 0, key_presses: 0 });
        expect(full.partial).toBeUndefined();
      });
    }
  });
});
