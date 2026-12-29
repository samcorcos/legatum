// End-to-end tour for Blitz mode (#2235): lobby (with Blitz Victory card row icons),
// turn 1, turn 36 with the race popover/page open, and the finished end screen at
// 1000×600, 1440×900 and 375×812.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import type { Page } from '@playwright/test';
import { Game, initSync } from '../src/wasm-pkg/legatum.js';
import { buildSetup, newLobby, setBlitz } from '../src/lobby';
import { loadWasmModule } from '../src/wasmClient';
import { test, expect } from './fixtures';
import { seedSave } from './autosave';
import type { GameWindow } from './tour/helpers';

const SHOTS = process.env.LEGATUM_SHOTS;
const shot = async (page: Page, name: string) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };

const VIEWPORTS = [
  { name: '1000x600', width: 1000, height: 600, phone: false },
  { name: '1440x900', width: 1440, height: 900, phone: false },
  { name: '375x812', width: 375, height: 812, phone: true },
] as const;

let turn36Save = '';
let endSave = '';

function wrapSave(game: string, turn: number): string {
  return JSON.stringify({
    format: 'legatum-save',
    version: 1,
    client: 'wasm',
    turn,
    names: ['Player 1'],
    savedAt: new Date().toISOString(),
    game,
  });
}

async function openSave(page: Page, saveJson: string) {
  await seedSave(page, saveJson);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
}

test.beforeAll(async () => {
  initSync({ module: readFileSync(resolve(process.cwd(), 'src/wasm-pkg/legatum_bg.wasm')) });
  await loadWasmModule();
  const lobby = setBlitz(newLobby('solo', '42'), true);
  // Easy AIs keep the deterministic tour fast and reproducible.
  lobby.slots = lobby.slots.map((s) => (s.kind === 'ai' ? { ...s, level: 'Easy' } : s));
  const setup = buildSetup(lobby);
  const g = new Game(JSON.stringify(setup));
  while (g.turn() < 36) g.end_turn('{"0":[]}');
  turn36Save = wrapSave(g.save(), g.turn());
  while (g.turn() <= 40) {
    const res = JSON.parse(g.end_turn('{"0":[]}')) as { finished?: boolean };
    if (res.finished) break;
  }
  endSave = wrapSave(g.save(), g.turn());
});

for (const vp of VIEWPORTS) {
  test.describe(`Blitz tour at ${vp.name}`, () => {
    test.use({ viewport: { width: vp.width, height: vp.height }, hasTouch: vp.phone, isMobile: vp.phone });

    test('lobby and turn 1', async ({ page }) => {
      test.setTimeout(120_000);
      await page.addInitScript(() => {
        if (!location.protocol.startsWith('http')) return;
        localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
      });
      await page.goto('/?client=wasm');
      await page.getByRole('button', { name: vp.phone ? 'New game' : 'Single Player' }).click();

      if (vp.phone) {
        await page.getByRole('radio', { name: /^Blitz/ }).click();
        await page.getByTestId('setup-how-blitz').click();
        await expect(page.locator('.m-hint').first()).toContainText('Score:');
        await shot(page, `blitz-lobby-${vp.name}`);
        await page.getByRole('button', { name: /Start game/i }).click();
        await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
        await expect(page.getByTestId('score-chip')).toBeVisible({ timeout: 30_000 });
        await expect(page.getByRole('img', { name: 'Turn 1 of 40' })).toBeVisible();
      } else {
        await page.getByRole('radio', { name: 'Blitz' }).click();
        await expect(page.locator('.lobby-blitz-row')).toHaveCount(2);
        await expect(page.locator('.lobby-blitz-icon')).toHaveCount(2);
        await shot(page, `blitz-lobby-${vp.name}`);
        await page.getByRole('button', { name: /Start game/i }).click();
        await expect(page.locator('.loading-screen')).toHaveCount(0, { timeout: 90_000 });
        await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 30_000 });
        await expect(page.getByRole('region', { name: 'Victory race' })).toBeVisible();
      }
      await shot(page, `blitz-turn1-${vp.name}`);
    });

    test('turn 36 with race open', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, turn36Save);

      if (vp.phone) {
        await expect(page.getByRole('img', { name: 'Turn 36 of 40' })).toBeVisible({ timeout: 30_000 });
        // The fullest top row: a four-digit score, Gold in the thousands, a real income. Nothing is cut or runs off the edge.
        const real = await page.evaluate(() => {
          const s = (window as unknown as GameWindow).legatum.getState(), before = s.views!;
          s.set({ views: before.map((v) => ({ ...v, economy: { ...v.economy, gold: 9870, gold_per_turn: { ...v.economy.gold_per_turn, total: 114 } },
            players: v.players.map((p) => (p.id === v.me ? { ...p, score: [['Cities', 28, 2810]] as typeof p.score } : p)) })) });
          return before;
        });
        await expect(page.getByTestId('score-chip')).toHaveText('2,810 · 1st');
        // Then a rival's hold, your own, and your own in a standard game: the countdown takes the pill.
        for (const hold of ['', 'rival-hold', 'my-hold', 'standard-hold']) {
          if (hold) {
            await page.evaluate((hold) => {
              const s = (window as unknown as GameWindow).legatum.getState();
              s.set({ views: s.views!.map((v) => {
                const holder = v.standings.find((t) => (t.team === v.team) === (hold !== 'rival-hold'))!;
                return { ...v, players: hold === 'standard-hold' ? v.players.map((p) => ({ ...p, score: [] })) : v.players,
                  standings: v.standings.map((t) => (t === holder ? { ...t, vp: t.target, victory_hold: { turns_held: 1, turns_needed: 10 } } : { ...t, vp: 0, victory_hold: null })) };
              }) });
            }, hold);
            await expect(page.locator('.m-race.hold')).toContainText(hold === 'rival-hold' ? 'wins in' : 'You win in');
            await expect(page.locator('.m-limit')).toHaveCount(hold === 'standard-hold' ? 0 : 1);
          }
          for (const width of [440, 430, 412, 402, 390, 375, 360, 344, 320]) {
            await page.setViewportSize({ width, height: 664 });
            await shot(page, `blitz-top-row-${hold}${hold && '-'}${width}`);
            const bad = await page.locator('.m-top > :not(.m-grow):visible').evaluateAll((els) => els.flatMap((el, i) => {
              const r = el.getBoundingClientRect(), next = els[i + 1]?.getBoundingClientRect();
              const cut = el.matches('.m-plq') && [...el.querySelectorAll('b, .m-inc, span')].some((b) => b.getBoundingClientRect().right > r.right - 4);
              return cut || r.right > innerWidth - 7 || (next && r.right > next.left) ? [el.className] : [];
            }));
            expect(bad, `the top row fits at ${width} ${hold}`).toEqual([]);
          }
        }
        await page.evaluate((views) => (window as unknown as GameWindow).legatum.getState().set({ views }), real);
        await page.setViewportSize({ width: vp.width, height: vp.height });
        await page.locator('.m-race').click();
        const race = page.getByTestId('race-page');
        await expect(race).toBeVisible();
        await expect(race).toContainText(/Score|score/);
      } else {
        await expect(page.getByTestId('turn-number')).toHaveText('36', { timeout: 30_000 });
        // Dismiss any turn-start alertdialog (e.g. Athens free-tech gift) once mounted.
        const alert = page.locator('[role="alertdialog"]');
        await alert.first().waitFor({ state: 'visible', timeout: 1_500 }).catch(() => {});
        for (let i = 0; i < 3 && (await alert.first().isVisible().catch(() => false)); i++) {
          await page.keyboard.press('Escape');
          await alert.first().waitFor({ state: 'hidden', timeout: 2_000 }).catch(() => {});
        }
        await page.getByRole('button', { name: /Toggle Rivals ledger/ }).first().click();
        const pop = page.getByTestId('leader-ribbon-popover');
        await expect(pop).toBeVisible();
        const footer = pop.locator('.vp-foot');
        if (await footer.count()) {
          const popBox = await pop.boundingBox();
          const footBox = await footer.boundingBox();
          expect(popBox && footBox && footBox.y + footBox.height <= popBox.y + popBox.height + 1).toBe(true);
        }
      }
      await shot(page, `blitz-t36-race-${vp.name}`);
    });

    test('end screen', async ({ page }) => {
      test.setTimeout(120_000);
      await openSave(page, endSave);
      const dialog = page.getByRole('dialog', { name: /Victory|Defeat|wins/i });
      await expect(dialog).toBeVisible({ timeout: 30_000 });
      const skip = dialog.getByRole('button', { name: /^Skip/ });
      if (await skip.isVisible().catch(() => false)) await skip.click();
      await expect(dialog).toContainText(/highest score after turn 40/i, { timeout: 15_000 });
      await shot(page, `blitz-end-${vp.name}`);
      if (vp.phone) {
        // The longest it gets: every empire the same people, so each carries its seat. No line of the result is cut,
        // and everything fits without scrolling, down to the smallest phone.
        // Then a winning team of two, the first empire with a seat and the second without.
        const real = await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().views);
        for (const team of [false, true]) {
          await page.evaluate((team) => {
            const s = (window as unknown as GameWindow).legatum.getState();
            s.set({ views: s.views!.map((v) => {
              const other = v.standings.find((t) => t.team !== v.winner && !t.members.includes(v.me))!;
              return { ...v,
                players: v.players.map((p) => ({ ...p, faction: team && other.members.includes(p.id) ? 'Mongols' as const : 'Switzerland' as const, team: team && other.members.includes(p.id) ? v.winner! : p.team })),
                standings: !team ? v.standings : v.standings.filter((t) => t !== other).map((t) => (t.team === v.winner ? { ...t, members: [...t.members, ...other.members] } : t)) };
            }) });
          }, team);
          await expect(page.getByTestId('end-plate').locator('h1')).toContainText(team ? '&' : 'Switzerland');
          for (const size of [{ width: 390, height: 664 }, { width: 320, height: 568 }]) {
            await page.setViewportSize(size);
            await shot(page, `blitz-end-${team ? 'team' : 'seats'}-${size.width}`);
            const cut = await page.getByTestId('end-plate').locator('.m-plate-lines, .m-plate-body').evaluateAll((els) => els.filter((e) => e.scrollHeight > e.clientHeight + 1).map((e) => e.className));
            expect(cut, `nothing cut at ${size.width}`).toEqual([]);
          }
        }
        await page.evaluate((views) => (window as unknown as GameWindow).legatum.getState().set({ views }), real);
        await page.setViewportSize({ width: vp.width, height: vp.height });
      }

      // An engine from before scores were kept each turn: a stand-in series that ends on each empire's real score.
      await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.set({ views: s.views!.map((v) => (v.history!.empires.some((e) => e.score?.length) ? v : { ...v, history: { ...v.history!,
          empires: v.history!.empires.map((e, id) => {
            const end = v.players.find((p) => p.id === id)!.score!.reduce((sum, [, , points]) => sum + points, 0), last = e.vp.length - 1;
            return { ...e, score: e.vp.map((_, i) => Math.round((end * (0.1 + 0.9 * (i / last) ** (1 + id / 4))) / 10) * 10) };
          }) } })) });
      });

      // The report ranks empires by the score that decided the game, and draws no VP target.
      await dialog.getByRole('button', { name: /game report/i }).click();
      const numbers = async (cells: string) => (await page.locator(cells).allInnerTexts()).map((t) => Number(t.replace(/\D/g, '')));
      if (vp.phone) {
        await expect(page.getByTestId('report-standings')).toBeVisible();
        const scores = await numbers('[data-testid="report-standings"] .m-gr-vp');
        expect(scores[0]).toBeGreaterThan(100);
        expect(scores).toEqual([...scores].sort((a, b) => b - a));
        await shot(page, `blitz-report-summary-${vp.name}`);
        await page.locator('[data-part="time"]').click();
        await expect(page.getByTestId('report-chart').locator('.target')).toHaveCount(0);
        // The score leads, VP is one tap away, and every measure keeps a 44 px target down to the smallest phone.
        await expect(page.getByTestId('report-metric')).toHaveText('Score');
        await shot(page, `blitz-report-time-${vp.name}`);
        const measures = page.locator('.m-gr-metrics button');
        for (const width of [320, 360, 390, 430, vp.width]) {
          await page.setViewportSize({ width, height: width === 320 ? 568 : vp.height });
          for (const b of await measures.evaluateAll((els) => els.map((el) => el.getBoundingClientRect().toJSON() as DOMRect))) {
            expect(Math.min(b.width, b.height), `measure button at ${width}`).toBeGreaterThanOrEqual(44);
            expect(b.right, `measure button inside ${width}`).toBeLessThanOrEqual(width);
          }
          if (width === 320) await shot(page, 'blitz-report-time-320x568');
        }
        await page.getByRole('radio', { name: 'VP', exact: true }).click();
        await expect(page.getByTestId('report-metric')).toHaveText('VP');
        await shot(page, `blitz-report-time-vp-${vp.name}`);
      } else {
        await expect(page.getByTestId('postgame-report')).toBeVisible();
        await expect(page.locator('.hc-target')).toHaveCount(0);
        const chart = page.getByRole('img', { name: 'Score of every empire over the game' });
        await shot(page, `blitz-report-race-${vp.name}`);
        const box = (await chart.boundingBox())!;
        await page.mouse.move(box.x + box.width * 0.55, box.y + box.height * 0.4);
        await expect(page.locator('.hc-readout-unit')).toHaveText('Score');
        await shot(page, `blitz-report-race-hover-${vp.name}`);
        // At the last turn the chart says each empire's final score, as the legend does.
        await chart.press('End');
        expect((await numbers('.hc-readout-row b')).sort((a, b) => b - a)).toEqual((await numbers('.pg-legend .pg-key b')).sort((a, b) => b - a));
        await page.locator('[role="tab"][data-tab="stats"]').click();
        await expect(page.locator('.pg-table thead')).toContainText('Score');
        const scores = await numbers('.pg-table tbody td:nth-of-type(1)');
        expect(scores[0]).toBeGreaterThan(100);
        expect(scores).toEqual([...scores].sort((a, b) => b - a));
        await shot(page, `blitz-report-stats-${vp.name}`);
      }
    });
  });
}
