// Contract-level UI fixture for the coordinated core export. This does not validate the pending engine change.
import { mkdir } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { test, expect } from './fixtures';
import { coreFixture } from '../src/test/coreFixture';
import { researchFixture } from '../src/test/researchFixture';
import { dismissInterstitials } from './turnActions';
import type { useGame } from '../src/store';
import type { TechId } from '../src/types';
type GameWindow = Window & { legatum: typeof useGame };
const deps: Partial<Record<TechId, TechId[]>> = {
  Mathematics: ['Writing', 'Irrigation'], Engineering: ['Masonry', 'Mathematics'], IronWorking: ['BronzeWorking'],
  CodeOfLaws: ['Writing', 'Currency'], Philosophy: ['Writing'], Feudalism: ['CodeOfLaws', 'Mathematics'],
  Machinery: ['Engineering', 'IronWorking'], Chivalry: ['IronWorking', 'Feudalism'], CropRotation: ['Irrigation', 'Feudalism'], Education: ['Philosophy', 'Mathematics'],
};
const out = fileURLToPath(new URL('../test-results/research-branches/', import.meta.url));
for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }, { width: 390, height: 844 }]) {
  test(`branching research contract at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    const f = researchFixture('Switzerland'); f.players[0].techs = []; f.players[0].research_queue = [] as never; f.players[0].research = null as never;
    const game = coreFixture(f);
    await page.addInitScript(({ game }) => {
      if (!location.protocol.startsWith('http')) return;
      localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2, names: ['Ada'], savedAt: new Date().toISOString(), game }));
      localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    }, { game });
    await page.goto('/?client=wasm'); await page.getByRole('button', { name: /^Continue/ }).click();
    await page.waitForFunction(() => !!(window as unknown as GameWindow).legatum.getState().views);
    await expect(page.locator('.loading-screen')).toHaveCount(0); await dismissInterstitials(page);
    await page.evaluate((deps) => {
      const store = (window as unknown as GameWindow).legatum;
      const s = store.getState(), views = structuredClone(s.views!);
      const r = views[s.seat].research;
      r.known = []; r.queue = []; r.current = null; r.era = 0;
      r.catalog = r.catalog.filter(t => t.era <= 2).map(t => ({ ...t,
        prerequisites: deps[t.tech] ?? [], missing_prerequisites: deps[t.tech] ?? [],
        foundation_era: t.era >= 2 ? t.era - 2 : null,
        missing_foundations: t.era >= 2 ? ['Irrigation', 'BronzeWorking', 'Masonry', 'Currency', 'Writing'] as TechId[] : [],
        researchable: t.era === 0,
      }));
      r.available = r.catalog.filter(t => t.researchable);
      // UI contract only: do not submit these proposed rules to the old engine or advance a turn.
      s.client!.validate = () => [];
      store.setState({ views, orders: s.orders.map(() => []), errors: s.errors.map(() => []), techOpen: true });
    }, deps);
    const node = (id: string) => page.locator(`.tree-node[data-tech="${id}"]`);
    await expect(page.locator('dialog.tech-modal')).toBeVisible();
    await node('Philosophy').click();
    await expect(page.getByTestId('tree-ask')).toContainText('Writing');
    await expect(page.getByTestId('tree-ask')).not.toContainText('Currency');
    await page.getByTestId('tree-ask-queue').click();
    const plan = () => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); const q = s.orders[s.seat].find(o => o.type === 'SetResearchQueue'); return q?.type === 'SetResearchQueue' ? q.techs : []; });
    expect(await plan()).toEqual(['Writing', 'Philosophy']);
    await expect(node('Philosophy').getByTestId('tree-order-badge')).toHaveText('2');
    await mkdir(`${out}${size.width}`, { recursive: true });
    await page.mouse.move(0, 0);
    await page.screenshot({ path: `${out}${size.width}/classical-rush.png` });
    await node('Education').click();
    await expect(page.getByTestId('tree-ask')).toContainText('Masonry');
    await expect(page.getByTestId('tree-ask')).not.toContainText('Engineering');
    expect(await plan()).toEqual(['Writing', 'Philosophy']);
    await expect(page.getByTestId('tree-ask-queue')).toBeEnabled();
    // Let the enabled-button color transition finish after switching from a queued selection.
    await expect(page.getByTestId('tree-ask-queue')).toHaveCSS('background-color', 'rgb(43, 36, 25)');
    await page.screenshot({ path: `${out}${size.width}/medieval-foundation.png` });
    await page.getByTestId('tree-ask-queue').click();
    expect(await plan()).toEqual(['Writing', 'Philosophy', 'Irrigation', 'BronzeWorking', 'Masonry', 'Currency', 'Mathematics', 'Education']);
    await node('Writing').click(); await page.getByRole('button', { name: 'Remove Writing from the queue' }).click();
    expect(await plan()).toEqual(['Irrigation', 'BronzeWorking', 'Masonry', 'Currency']);
    await page.keyboard.press('Escape'); await expect(page.locator('dialog.tech-modal')).toHaveCount(0);
  });
}
