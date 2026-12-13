import { test, expect } from './fixtures';
import { newestGameState } from './autosave';
import { explorationCoreSave } from '../src/test/explorationFixture';
import type { useGame } from '../src/store';

type GameWindow = Window & { legatum: typeof useGame };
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
