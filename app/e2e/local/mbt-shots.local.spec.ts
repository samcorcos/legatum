import { test as base, expect, type Page } from '@playwright/test';
import { createServer } from 'vite';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { idxOf } from '../../src/test/fixtureEngine';
import { ring } from '../../src/hex';
import type { TechId } from '../../src/types';

const out = process.env.MBT_SHOTS ?? '/tmp/mbt-shots';
const ALL = 'Irrigation BronzeWorking Masonry Sailing Currency Writing Mathematics Engineering IronWorking Horsemanship CodeOfLaws Philosophy Feudalism Machinery Guilds Chivalry Education CropRotation Gunpowder Metallurgy MilitaryEngineering Banking PrintingPress Rifling MilitaryScience Cannonry Industrialization SteamPower Railways ReplaceableParts Combustion Steel AssemblyLine Flight Electricity MassMobilisation Rocketry ArmouredWarfare AirPower Electronics MechanisedWarfare CompositeArmour'.split(' ');

const test = base.extend<{}, { devURL: string }>({
  devURL: [async ({}, use) => {
    const server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false } });
    await server.listen();
    try { const a = server.httpServer!.address(); if (!a || typeof a === 'string') throw new Error('no bind'); await use(`http://127.0.0.1:${a.port}`); } finally { await server.close(); }
  }, { scope: 'worker' }],
  baseURL: async ({ devURL }, use) => { await use(devURL); },
});

function scene() {
  const s = improvementCity({ techs: ALL as TechId[], improved: true });
  const c = s.cities[0];
  c.population = 10;
  const i = idxOf(s, ring(c.pos, 1)[5]);
  s.terrain[i] = 'Plains'; s.resource![i] = 'Oil'; s.improved![i] = 1;
  const mine = s.units.find((u) => u.owner === c.owner);
  if (mine) { mine.kind = 'MainBattleTank' as never; mine.pos = { ...ring(c.pos, 1)[2] }; }
  return { game: coreFixture(s), id: c.id, at: c.pos };
}

async function open(page: Page, game: string) {
  await page.addInitScript(({ game }) => {
    localStorage.setItem('legatum.autosave.v1', JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 12, names: ['Ada'], savedAt: new Date().toISOString(), game }));
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
    localStorage.setItem('legatum.intro.v1', 'off');
  }, { game });
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.locator('.loading-screen')).toHaveCount(0);
  await page.evaluate(() => document.fonts.ready.then(() => undefined));
}

for (const [name, vp, dpr] of [['1000x600', { width: 1000, height: 600 }, 2], ['1440x900', { width: 1440, height: 900 }, 2], ['iphone-390x844', { width: 390, height: 844 }, 3]] as const) {
  test.describe(name, () => {
    test.use({ viewport: vp, deviceScaleFactor: dpr, hasTouch: name.startsWith('iphone'), isMobile: name.startsWith('iphone') });
    test(`mbt art ${name}`, async ({ page }) => {
      test.setTimeout(120_000);
      await mkdir(out, { recursive: true });
      const { game, id, at } = scene();
      await open(page, game);
      await page.evaluate(({ id, at }) => { const s = (window as any).legatum.getState(); s.jumpTo(at); s.select({ kind: 'city', id }, true); }, { id, at });
      await page.waitForTimeout(1500);
      const card = page.locator('text=Main Battle Tank').first();
      await card.scrollIntoViewIfNeeded().catch(() => {});
      await page.waitForTimeout(800);
      await page.screenshot({ path: path.join(out, `${name}-1-build-list.png`) });
      if (!name.startsWith('iphone')) {
        await card.hover().catch(() => {});
        await page.waitForTimeout(1200);
        await page.screenshot({ path: path.join(out, `${name}-2-hover.png`) });
      }
    });
  });
}
