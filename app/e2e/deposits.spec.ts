// Deposits that run out (#4768): bigger medallions for bigger deposits, a ring that empties, and the same facts in the
// material's box and on the tile card.
import type { Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { expect, test } from './fixtures';
import { openGame } from './autosave';
import { coreFixture } from '../src/test/coreFixture';
import { hexAt, tileIndex } from '../src/hex';
import { supplyCity } from '../src/test/supplyFixture';
import { aim, mapSettled, parkMouse } from './tour/helpers';
import type { DepositSize, Resource } from '../src/types';

const SHOTS = process.env.LEGATUM_SHOTS_DIR;
type Tile = { terrain: string; owner: number | null; city: number | null; resource?: Resource; improved?: boolean; deposit_size?: DepositSize; dug?: number; emptied?: Resource };

async function shot(page: Page, name: string) {
  if (!SHOTS) return;
  await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity));
  mkdirSync(SHOTS, { recursive: true });
  await page.screenshot({ path: `${SHOTS}/${name}.png` });
}

/** The capital's own Iron with 8 left, and four more deposits around it: every size, one empty. */
function scene() {
  const s = supplyCity(25), at = s.cities[0].pos;
  const saved = coreFixture(s), from = saved.indexOf('"tiles":[') + 8, to = saved.indexOf(']', from) + 1;
  const tiles = JSON.parse(saved.slice(from, to)) as Tile[];
  const own = tiles.findIndex((t) => t.resource === 'Iron' && t.owner === 0);
  Object.assign(tiles[own], { dug: 92, improved: true });
  const put = (dq: number, dr: number, change: Partial<Tile>) => {
    const hex = { q: at.q + dq, r: at.r + dr }, i = tileIndex(hex, s.width, s.height);
    delete tiles[i].resource;
    delete tiles[i].improved;
    Object.assign(tiles[i], change);
    return hex;
  };
  put(3, -1, { terrain: 'Hills', resource: 'Coal', deposit_size: 'Vast' });
  put(-3, 1, { terrain: 'Hills', resource: 'Iron', deposit_size: 'Large', dug: 30 });
  put(0, 3, { terrain: 'Hills', resource: 'Iron', deposit_size: 'Small', dug: 12 });
  const empty = put(1, -3, { terrain: 'Hills', emptied: 'Iron' });
  return { save: saved.slice(0, from) + JSON.stringify(tiles) + saved.slice(to), own: hexAt(own, s.width), empty };
}

for (const size of [{ name: '1000', width: 1000, height: 600 }, { name: '1440', width: 1440, height: 900 }]) test.describe(size.name, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('what a deposit has left shows in its box and on its tile', async ({ page }) => {
    test.setTimeout(90_000);
    const s = scene();
    await openGame(page, s.save, { turn: 12 });
    await mapSettled(page);
    await parkMouse(page);
    await shot(page, `deposits-map-${size.name}`);
    await page.locator('.supply-stat.supply-iron').click();
    const row = page.locator('.supply-tip .deposit-row').first();
    await expect(row).toHaveText(/8\d+ turns$/);
    await expect(row).toHaveClass(/low/);
    await shot(page, `deposits-box-${size.name}`);
    await page.keyboard.press('Escape');
    await aim(page, s.own, page.getByTestId('tile-ground'));
    await expect(page.getByTestId('tile-ground')).toHaveText('Medium deposit: 8 of 100 left');
    await shot(page, `deposits-tile-${size.name}`);
    await aim(page, s.empty, page.getByTestId('tile-emptied'));
    await expect(page.getByTestId('tile-emptied')).toHaveText('The Iron here has run out.');
    await shot(page, `deposits-empty-${size.name}`);
  });
});
