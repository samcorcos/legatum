import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { PlayerView } from '../src/types';
import { openSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { panel } from './sections';

// Trade that doesn't arrive (#3695; user, 2026-12-28): "there needs to be a separate and obvious affordance for it".
// The core's fields are set on a late save's view, so the marker is seen among a real game's chips and cards.
type GameWindow = Window & { legatum: typeof useGame };
const shots = process.env.TRADE_SHOTS;

async function cutTrade(page: Page) {
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState(), v = s.views![s.seat]!;
    const partner = v.players.find((p) => p.team !== v.team && p.alive && v.diplomacy.met?.includes(p.team))!;
    const cut: PlayerView = {
      ...v,
      diplomacy: { ...v.diplomacy, blocked_partners: [partner.id], gpt_deals: [{ from: v.me, to: partner.id, gold_per_turn: 6, turns_left: 12 }],
        food_deals: [{ from: partner.id, to: v.me, food_per_turn: 4, turns_left: 12 }] },
    };
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? cut : x)), selection: null, reportOpen: false });
  });
}

async function shot(page: Page, name: string) {
  if (!shots) return;
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
  await page.waitForTimeout(400);
  await page.screenshot({ path: `${shots}/${name}.png`, animations: 'disabled' });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test(`desktop ${width}x${height}: a card says what isn't arriving`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz');
  await expect(page.getByTestId('trade-alerts')).toHaveCount(0);
  await cutTrade(page);
  await expect(page.getByTestId('trade-alerts').getByRole('heading')).toContainText('not arriving');
  await expect(page.getByTestId('trade-alerts')).toBeInViewport({ ratio: 1 });
  await shot(page, `desktop-${width}`);
  await page.getByRole('button', { name: 'See the deal' }).click();
  await expect(panel(page).getByRole('region', { name: /^Between you and / })).toContainText('Nothing arrives');
});

for (const [width, height] of [[1000, 600], [1440, 900]] as const) test(`desktop frame ${width}x${height}: a chip in the console says so`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await page.addInitScript(() => { if (location.protocol.startsWith('http')) localStorage.setItem('legatum.desk-shell', '1'); });
  await openSaveFile(page, 'p892-race-panel-t203.current.legatum.gz');
  await cutTrade(page);
  const chip = page.getByTestId('desk-trade-alert');
  await expect(chip).toContainText('Not arriving');
  await expect(chip).toBeInViewport({ ratio: 1 });
  await shot(page, `desk-${width}`);
  await chip.click();
  await expect(panel(page).getByRole('region', { name: /^Between you and / })).toContainText('Nothing arrives');
});
