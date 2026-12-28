import { expect, test } from './devServer';
import { disableHints } from './autosave';
import { openLateRace } from './lateRaceSave';
import { auditLayout } from './layoutAudit';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { auditContrast } from './contrast';
import { explorationFixture, explorationCoreSave } from '../src/test/explorationFixture';
import { fromOffset, tileIndex } from '../src/hex';

const art = path.resolve('../.progress/art/celebrate');
const raidArt = path.resolve('../.progress/art/barbarian-raid');
const vignetteShots = path.resolve('../.progress/art/moment-vignettes');
const rewardBaseline = process.env.REWARD_BEFORE === '1';
const rewardShots = process.env.REWARD_SHOTS ? path.resolve(process.env.REWARD_SHOTS) : path.resolve('../.progress/art/rewards');

async function bootTitle(page: import('@playwright/test').Page, shotsDir?: string) {
  await disableHints(page);
  await page.goto('/?client=wasm');
  const solo = page.getByRole('button', { name: /^Single Player/ });
  // Retry one blank initial Vite navigation; a persistent load failure still fails the test.
  try { await expect(solo).toBeVisible({ timeout: 15_000 }); }
  catch { await page.reload(); await expect(solo).toBeVisible({ timeout: 30_000 }); }
  await page.evaluate(() => document.fonts.ready);
  if (shotsDir) await mkdir(shotsDir, { recursive: true });
}

async function inject(page: import('@playwright/test').Page, tier: string, count = 1) {
  await page.evaluate(async ({ tier, count }) => {
    const file = '/src/test/celebrationFixture.ts';
    const { celebrationFixture } = await import(/* @vite-ignore */ file);
    await celebrationFixture(tier, count);
  }, { tier, count });
}

async function injectCamp(page: import('@playwright/test').Page) {
  await page.evaluate(async () => {
    const file = '/src/test/celebrationFixture.ts';
    const { campCelebrationFixture } = await import(/* @vite-ignore */ file);
    await campCelebrationFixture();
  });
}

async function holdCardsForLayout(page: import('@playwright/test').Page) {
  await page.evaluate(async () => {
    const file = '/src/celebrate/moments.ts';
    const { DURATION } = await import(/* @vite-ignore */ file);
    DURATION.notable = DURATION.major = DURATION.legendary = 120_000;
  });
}

test.describe('celebration cards and tiers', () => {
test.use({ viewport: { width: 1440, height: 900 }, hasTouch: true });

test.beforeEach(async ({ page }) => {
  await bootTitle(page, art);
});

for (const tier of ['minor', 'notable', 'major', 'legendary']) {
  test(`${tier}: visible evidence, exact effects, no modal takeover`, async ({ page }) => {
    const errors: string[] = []; page.on('pageerror', (e) => errors.push(e.message));
    // Only the brief counter-only fixture needs terrain preloaded. Other tiers exercise cold load.
    if (tier === 'minor') {
      await inject(page, 'notable');
      await page.waitForTimeout(800);
      // The production delta lasts one second; hold it while Playwright inspects a busy browser.
      await page.evaluate(async () => {
        const file = '/src/celebrate/moments.ts';
        const { DURATION } = await import(/* @vite-ignore */ file);
        DURATION.minor = 30_000;
      });
    }
    await inject(page, tier);
    await expect(page.getByTestId('turn-number')).toHaveText('2');
    if (tier === 'minor') {
      await expect(page.locator('[data-celebrate-delta="population"]')).toHaveText('+1');
      await expect(page.locator('.moment-card')).toHaveCount(0);
    } else {
      await expect(page.locator(`.moment-card[data-tier="${tier}"]`)).toBeVisible();
      await expect(page.locator('.moment-card')).not.toHaveAttribute('aria-modal', 'true');
    }
    await page.screenshot({ path: path.join(art, `${tier}.png`) });
    if (tier === 'notable' || tier === 'major') {
      await expect.poll(() => page.evaluate(() => window.__feelLog?.filter((e) => e.name === 'discovery').length)).toBe(1);
      expect(await page.evaluate(() => window.__feelLog?.find((e) => e.name === 'discovery')?.soundHook)).toBe(`sting.${tier}`);
    }
    expect(errors).toEqual([]);
  });
}

test('End Turn remains clickable while a card is visible and the gesture still commits', async ({ page }) => {
  await inject(page, 'notable');
  await expect(page.locator('.moment-card')).toBeVisible();
  const endTurn = page.locator('.touch-turn-controls').getByRole('button', { name: 'End turn', exact: true });
  await expect(endTurn).toBeEnabled();
  await endTurn.click();
  // With decisions pending, End Turn asks once (B1); confirming still commits the gesture.
  await page.getByRole('dialog', { name: 'End turn with decisions pending?' }).getByRole('button', { name: 'End turn anyway', exact: true }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('3');
  await expect(page.locator('.moment-card', { hasText: 'The keepers’ vault' })).toHaveCount(0);
});

test('three-card cap, +N more opens Discoveries, and a tap interrupts without blocking map controls', async ({ page }) => {
  await inject(page, 'notable', 5);
  await expect(page.getByRole('button', { name: '+2 more in the turn report', exact: true })).toBeVisible();
  for (let i = 0; i < 3; i++) {
    await expect(page.locator('.moment-card')).toBeVisible();
    await page.getByRole('button', { name: 'Dismiss celebration' }).click();
  }
  await expect(page.locator('.moment-card')).toHaveCount(0);
  await expect(page.locator('.moment-more')).toHaveCount(0);
  await inject(page, 'notable', 5);
  await page.getByRole('button', { name: '+2 more in the turn report', exact: true }).click();
  await expect(page.locator('.moment-card')).toHaveCount(0);
  await expect(page.locator('.moment-more')).toHaveCount(0);
  await expect(page.getByRole('complementary', { name: 'Turn report' })).toBeVisible();
  await expect(page.locator('.report-group[data-category="discoveries"] .rline')).toHaveCount(5);
  await page.screenshot({ path: path.join(art, 'collapsed.png') });
});

/**
 * The painted terrain fills in chunk by chunk after the first frame (a soft stand-in until each chunk is drawn): wait
 * until every visible chunk is drawn and the cache stops rendering, so a comparison of frames sees motion, not loading.
 */
async function terrainDrawn(page: import('@playwright/test').Page) {
  const terrain = () => page.evaluate(() => (window as unknown as { legatumMap?: { terrain: { missing: number; renders: number } } }).legatumMap?.terrain);
  await expect.poll(async () => (await terrain())?.missing, { timeout: 20_000, message: 'visible terrain chunks still missing' }).toBe(0);
  await expect.poll(async () => { const a = (await terrain())!.renders; await page.waitForTimeout(600); return (await terrain())!.renders - a; }, { timeout: 20_000, message: 'the terrain cache keeps rendering' }).toBe(0);
}

test('reduced motion: no moving CSS, no changing map pixels or counter positions', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await inject(page, 'notable');
  await expect.poll(() => page.evaluate(() => window.__feelLog?.filter((e) => e.name === 'discovery').length)).toBe(1);
  await terrainDrawn(page);
  await holdCardsForLayout(page);
  await inject(page, 'major');
  await expect(page.locator('.moment-card')).toBeVisible();
  await expect(page.locator('[data-celebrate-delta="gold"]')).toHaveText('+40');
  // Wait for actual semantic delivery, not a wall-clock guess after a cold map render.
  await expect.poll(() => page.evaluate(() => window.__feelLog?.filter((e) => e.name === 'discovery').length)).toBe(1);
  // The second fixture redraws the map, so its terrain fills in again behind the card.
  await terrainDrawn(page);
  const position = await page.locator('.moment-card').boundingBox();
  const canvas = page.locator('canvas').first();
  const first = await canvas.screenshot();
  await page.waitForTimeout(300);
  // Compare bytes, not toEqual on the Buffers: a failing toEqual on two multi-megabyte Buffers builds a diff that hangs
  // the worker past every timeout.
  expect((await canvas.screenshot()).equals(first), 'map pixels changed under reduced motion').toBe(true);
  expect(await page.locator('.moment-card').boundingBox()).toEqual(position);
  expect(await page.evaluate(() => document.getAnimations().filter((a) => a.playState === 'running').length)).toBe(0);
  await page.screenshot({ path: path.join(art, 'reduced-motion.png') });
  expect(await page.evaluate(() => window.__feelLog?.filter((e) => e.name === 'discovery').length)).toBe(1);
});

for (const width of [1024, 1440]) for (const look of ['atlas']) {
  test(`${look} ${width}: every tier stays outside the VP race, including arrival frames`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await holdCardsForLayout(page);
    await page.evaluate(async () => {
      const hints = '/src/ui/advisorModel.ts';
      const preferences = (await import(/* @vite-ignore */ hints)).useAdvisor.getState();
      preferences.setEnabled(false);
      const moments = '/src/celebrate/moments.ts';
      const { DURATION } = await import(/* @vite-ignore */ moments);
      DURATION.notable = DURATION.major = DURATION.legendary = 120_000;
    });
    for (const tier of ['notable', 'major', 'legendary']) {
      await inject(page, tier);
      await expect(page.locator('.moment-card')).toBeVisible();
      // A selection can survive a turn. Exercise the real panel alongside every tier.
      await page.evaluate(async () => {
        const file = '/src/store.ts'; const { useGame } = await import(/* @vite-ignore */ file);
        const s = useGame.getState(), view = s.views[s.seat];
        useGame.setState({ selection: { kind: 'unit', id: view.units.find((u: { owner: number }) => u.owner === view.me).id } });
      });
      await expect(page.locator('.unit-panel')).toBeVisible();
      const frames = await page.evaluate(async () => {
        const overlaps: string[] = [];
        const intersect = (a: DOMRect, b: DOMRect) => a.left < b.right && a.right > b.left && a.top < b.bottom && a.bottom > b.top;
        const start = performance.now();
        await new Promise<void>((resolve) => {
          const frame = () => {
            const card = document.querySelector('.moment-card')!.getBoundingClientRect();
            const vp = document.querySelector('.vp')!.getBoundingClientRect();
            if (intersect(card, vp)) overlaps.push('card overlaps VP');
            for (const control of document.querySelectorAll('.unit-panel, .touch-turn-controls')) {
              if (intersect(card, control.getBoundingClientRect())) overlaps.push(`card overlaps ${control.className}`);
            }
            if (card.left < 0 || card.right > innerWidth) overlaps.push('card outside screen');
            for (const child of document.querySelectorAll('.moment-card h2, .moment-effect')) {
              if (intersect(child.getBoundingClientRect(), vp)) overlaps.push('card text overlaps VP');
            }
            if (performance.now() - start < 300) requestAnimationFrame(frame); else resolve();
          };
          frame();
        });
        return overlaps;
      });
      expect(frames).toEqual([]);
      await expect(page.getByTestId('first-game-hint')).toHaveCount(0);
      await expect(page.locator('.moment-card .moment-primary')).toBeVisible();
      await expect(page.locator('.moment-card .moment-primary')).toHaveText(/^Show on map/);
      if (tier === 'legendary') await expect(page.locator('button.moment-effect')).toHaveCount(0);
      await page.screenshot({ path: path.join(art, `${look}-${width}-${tier}.png`) });
    }
  });
}

for (const width of [1440]) {
  test(`${width}: the report opens after the first card while the remaining cards keep their own space`, async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await holdCardsForLayout(page);
    await inject(page, 'notable', 5);
    await page.evaluate(async () => {
      const file = '/src/store.ts'; (await import(/* @vite-ignore */ file)).useGame.setState({ reportOpen: true });
    });
    await expect(page.locator('.report')).toHaveCount(0);
    await page.getByRole('button', { name: 'Dismiss celebration' }).click();
    await expect(page.locator('.report')).toBeVisible();
    await expect(page.locator('.moment-card')).toBeVisible();
    await expect(page.locator('.moment-more')).toBeVisible();
    const lane = (await page.locator('.moment-lane').boundingBox())!;
    const report = (await page.locator('.report').boundingBox())!;
    expect(report.y).toBeGreaterThanOrEqual(lane.y + lane.height);
    expect(report.y + report.height).toBeLessThanOrEqual(900);
    await page.getByRole('button', { name: 'Dismiss celebration' }).click();
    await expect(page.locator('.report')).toBeVisible();
    await expect(page.locator('.moment-card')).toBeVisible();
  });
}

for (const look of ['atlas']) for (const reducedMotion of ['no-preference', 'reduce'] as const) {
  test(`${look} ${reducedMotion}: legendary keeps its city tile clear at 1440`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion });
    await page.evaluate(async () => {
    });
    await inject(page, 'legendary');
    await expect(page.locator('.moment-card')).toBeVisible();
    await expect.poll(() => page.evaluate(async () => {
      const file = '/src/store.ts'; const s = (await import(/* @vite-ignore */ file)).useGame.getState();
      const at = s.report.moments[0][0].at;
      const map = (window as unknown as { legatumMap: { toScreen(h: typeof at): { x: number; y: number }; camera: { zoom: number } } }).legatumMap;
      const point = map.toScreen(at), canvas = document.querySelector('canvas')!.getBoundingClientRect();
      const x = point.x + canvas.x, y = point.y + canvas.y, radius = 36 * map.camera.zoom;
      const card = document.querySelector('.moment-card')!.getBoundingClientRect();
      return x - radius >= 0 && x + radius <= innerWidth && y - radius >= 0 && y + radius <= innerHeight &&
        !(x + radius > card.left && x - radius < card.right && y + radius > card.top && y - radius < card.bottom);
    })).toBe(true);
    await page.screenshot({ path: path.join(art, `${look}-1440-legendary-city-${reducedMotion}.png`) });
  });
}

for (const look of ['atlas']) {
  test(`${look}: compact major and legendary controls retain contrast`, async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium', 'contrast audit needs CDP (Chromium only)');
    test.setTimeout(120_000);
    await page.setViewportSize({ width: 1000, height: 600 });
    await page.evaluate(async () => {
      // Hold only the fixture's lifetime while the screenshot-based contrast audit runs.
      const moments = '/src/celebrate/moments.ts'; const { DURATION } = await import(/* @vite-ignore */ moments);
      DURATION.major = DURATION.legendary = 120_000;
    });
    for (const tier of ['major', 'legendary']) {
      await inject(page, tier);
      await expect(page.locator('.moment-card')).toBeVisible();
      const readings = (await auditContrast(page, `${look} ${tier}`)).filter((r) => r.where.includes('moment-'));
      expect(readings.length).toBeGreaterThan(0);
      expect(readings.filter((r) => r.ratio < r.required)).toEqual([]);
    }
  });
}

test('a real first-turn ruin discovery fires discovery on the first game screen', async ({ page }) => {
  const scene = explorationFixture();
  scene.setup.seed = '1'; scene.ruin.fill(0);
  const at = fromOffset(4, 4); scene.ruin[tileIndex(at, scene.width, scene.height)] = 1;
  const game = explorationCoreSave(scene);
  await page.evaluate(async ({ game, at }) => {
    const store = '/src/store.ts';
    const { useGame } = await import(/* @vite-ignore */ store);
    await useGame.getState().loadSave({ format: 'legatum-save', version: 1, client: 'wasm', game, savedAt: new Date().toISOString(), turn: 1, names: ['Explorer'] });
    useGame.getState().editOrders(() => [{ type: 'MoveUnit', unit: 0, to: at }]);
    window.__feelLog = [];
    useGame.getState().toggleReady(0);
  }, { game, at });
  // The same turn can also claim a title (a major card), which then plays first: the report is
  // held only behind the first card, so assert the hold there and find the ruin in either place.
  await expect(page.locator('.moment-card')).toBeVisible();
  await expect(page.getByRole('complementary', { name: 'Turn report' })).toHaveCount(0);
  await expect.poll(() => page.evaluate(() => window.__feelLog?.filter((e) => e.name === 'discovery').length)).toBe(1);
  await page.getByRole('button', { name: 'Dismiss celebration' }).click();
  const report = page.getByRole('complementary', { name: 'Turn report' });
  await expect(report).toBeVisible();
  // This ruin's fixed roll is the population reward, which grows the keep-alive city.
  await expect(report).toContainText('explored an ancient ruin: +1 population');
});

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  {
    test(`${width}x${height}: a cleared barbarian camp celebrates like a ruin`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      await holdCardsForLayout(page);
      await injectCamp(page);
      await expect(page.locator('.moment-card')).toBeVisible();
      await expect(page.locator('.moment-card')).toContainText('The raiders’ camp falls');
      // The gains are listed in full with their icons, never behind a chevron.
      await expect(page.locator('.moment-gains li')).toHaveText(['+50 Gold']);
      await expect(page.locator('.moment-gains li .amt-icon')).toHaveCount(1);
      await expect(page.locator('.moment-chevron')).toHaveCount(0);
      // One footer button: the card's place on the map. The turn report opens with L, not a second button.
      await expect(page.locator('.moment-card footer button')).toHaveCount(1);
      await expect(page.locator('.moment-card .moment-primary')).toHaveText(/^Show on map/);
      await page.screenshot({ path: path.join(art, `camp-${width}x${height}.png`) });
    });
  }
}
});

test.describe('barbarian raid', () => {
  async function injectRaid(page: import('@playwright/test').Page) {
    await page.evaluate(async () => {
      const file = '/src/test/celebrationFixture.ts';
      const { raidCelebrationFixture } = await import(/* @vite-ignore */ file);
      await raidCelebrationFixture();
    });
  }

  for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
    test(`${width}: the raid film plays once, then the looted city's card`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      // The film itself is served from the cinematics host; a stand-in that never loads keeps the film on screen.
      await page.route('https://cinematics.playlegatum.com/**', () => {});
      await bootTitle(page, raidArt);
      // The game screen loads on the first injection; the second plays the turn over a drawn map.
      await injectRaid(page);
      await expect(page.locator('[data-game-map]')).toBeVisible();
      await page.getByRole('button', { name: /Skip/ }).click();
      await page.keyboard.press('Escape');
      await page.evaluate(() => { for (const k of Object.keys(localStorage)) if (k.startsWith('legatum.raidFilm.')) localStorage.removeItem(k); });
      await injectRaid(page);
      const film = page.getByTestId('raid-film');
      await page.waitForTimeout(900);
      // The film waits for the loot on the map to finish.
      await expect(film).toHaveCount(0);
      await page.screenshot({ path: `${raidArt}/${width}x${height}-01-loot-effect.png` });
      await expect(film).toBeVisible();
      await page.screenshot({ path: `${raidArt}/${width}x${height}-02-film.png` });
      await page.getByRole('button', { name: /Skip/ }).click();
      const card = page.locator('.moment-card');
      await expect(card).toContainText('Looted by Barbarians');
      await expect(card).toContainText('Lost 40 Gold and 1 population');
      await expect(card).toContainText('Barbarians leave it alone for 20 turns.');
      await page.screenshot({ path: `${raidArt}/${width}x${height}-03-card.png` });
      // The same game raided again: the card alone.
      await injectRaid(page);
      await expect(card).toContainText('Looted by Barbarians', { timeout: 15_000 });
      await expect(film).toHaveCount(0);
    });
  }
});

// #2167: in an 8-empire game the leader ribbon reaches over the moment lane, so a card must sit under it.
test.describe('moment lane below leader ribbon', () => {
  for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
    test(`${width}: a card leaves every rival portrait in an 8-empire game uncovered`, async ({ page }) => {
      test.setTimeout(240_000);
      await page.setViewportSize({ width, height });
      await openLateRace(page);
      await page.evaluate(async () => {
        const file = '/src/test/celebrationFixture.ts';
        (await import(/* @vite-ignore */ file)).lossesOverOpenGame();
      });
      const card = page.getByTestId('losses-card');
      await expect(card).toBeVisible({ timeout: 60_000 });
      const ribbon = page.locator('.leader-ribbon');
      await expect.poll(async () => (await card.boundingBox())!.y - ((await ribbon.boundingBox())!.y + (await ribbon.boundingBox())!.height)).toBeGreaterThanOrEqual(8);
      const box = (await card.boundingBox())!;
      expect(box.y + box.height).toBeLessThanOrEqual(height);
      // Each portrait can be clicked: nothing is drawn over its centre.
      const covered = await page.evaluate(() => [...document.querySelectorAll<HTMLElement>('.leader-ribbon .lr-track > *')].filter((el) => {
        const r = el.getBoundingClientRect();
        return !el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
      }).length);
      expect(covered).toBe(0);
      // Closing the card gives the lane back its place.
      await card.getByRole('button', { name: /Dismiss/ }).click();
      await expect(card).toHaveCount(0);
      await expect.poll(() => page.evaluate(() => parseFloat(document.querySelector<HTMLElement>('.game')!.style.getPropertyValue('--moment-lane-drop') || '0'))).toBe(0);
    });
  }
});

test.describe('moment vignettes', () => {
  for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
    test.describe(`${width}x${height}`, () => {
      test.use({ viewport: { width, height } });
      for (const [kind, image] of [
        ['founded', 'founded'], ['ruin-gold', 'ruin-explored'],
        ['greatwork', 'greatwork'], ['captured', 'captured'], ['lost', 'lost'],
        ['tech-partner', 'tech'],
      ] as const) {
        test(`${kind} shows its painting, emblem, title and actions`, async ({ page }) => {
          await bootTitle(page, vignetteShots);
          await holdCardsForLayout(page);
          await page.evaluate(async (reward) => {
            const fixtureFile = '/src/test/celebrationFixture.ts';
            const { rewardFixture } = await import(/* @vite-ignore */ fixtureFile);
            await rewardFixture(reward);
          }, kind);
          const card = page.locator('.moment-card');
          await expect(card).toBeVisible();
          await expect(card.locator('.moment-vignette')).toHaveAttribute('src', new RegExp(`moment-${image}-104\\.png`));
          await expect(card.locator('[data-emblem]')).toBeVisible();
          await expect(card.locator('h2')).toBeVisible();
          await expect(card.getByRole('button', { name: /^Show on map/ })).toBeVisible();
          await page.screenshot({ path: path.join(vignetteShots, `${kind}-${width}x${height}.png`) });
        });
      }
    });
  }
});

// Every reward kind wears its own engraved emblem, not the player's faction crest (art pass 2).
test.describe('reward emblems', () => {
  const EXPECTED: Record<string, string | null> = {
    camp: 'camp', 'ruin-gold': 'ruin', 'ruin-science': 'ruin', 'ruin-population': 'ruin', 'ruin-scout': 'ruin',
    captured: 'captured', lost: 'captured', founded: 'founded', growth: 'growth',
    greatwork: 'greatwork', goal: null, 'tech-partner': 'tech',
  };
  const VIGNETTES: Record<string, string> = {
    camp: 'camp-cleared', 'ruin-gold': 'ruin-explored', 'ruin-science': 'ruin-explored',
    'ruin-population': 'ruin-explored', 'ruin-scout': 'ruin-explored', captured: 'captured', lost: 'lost',
    founded: 'founded', growth: 'growth',
    greatwork: 'greatwork', 'tech-partner': 'tech',
  };

  test.beforeEach(async ({ page }) => {
    test.setTimeout(90_000);
    await bootTitle(page, rewardShots);
  });

  for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
    test.describe(`${width}x${height}`, () => {
      test.use({ viewport: { width, height } });
      for (const kind of Object.keys(EXPECTED)) {
        test(`${kind} card`, async ({ page }) => {
          const errors: string[] = []; page.on('pageerror', (e) => errors.push(e.message));
          await page.evaluate(async (kind) => {
            const file = '/src/test/celebrationFixture.ts';
            const { rewardFixture } = await import(/* @vite-ignore */ file);
            const moments = '/src/celebrate/moments.ts'; const { DURATION } = await import(/* @vite-ignore */ moments);
            for (const tier of Object.keys(DURATION)) DURATION[tier] = 120_000;
            await rewardFixture(kind);
          }, kind);
          const card = kind === 'goal' ? page.getByTestId('vp-takeover') : page.locator('.moment-card');
          await expect(card).toBeVisible();
          await page.waitForTimeout(900);
          const want = EXPECTED[kind];
          if (rewardBaseline) {
            await card.screenshot({ path: path.join(rewardShots, `${kind}-${width}x${height}.png`) });
            return;
          }
          if (want) await expect(card.locator(`[data-emblem="${want}"]`)).toBeVisible();
          else await expect(card.locator('[data-emblem]')).toHaveCount(0);
          if (kind === 'goal') {
            await expect(card.getByRole('heading', { name: 'The Imperial Diwan' })).toBeVisible();
            await expect(card.locator('.vp-seal')).toHaveText('+3');
            await expect(card.getByTestId('vp-track').getByRole('img', { name: 'India' })).toBeVisible();
            await expect(card.getByRole('button', { name: /^Continue/ })).toBeInViewport();
          }
          const vignette = card.locator('.moment-vignette');
          if (VIGNETTES[kind]) {
            await expect(vignette).toHaveAttribute('src', new RegExp(`moment-${VIGNETTES[kind]}-104\\.png`));
            await expect(vignette).toBeVisible();
            expect(await vignette.evaluate((image: HTMLImageElement) => image.naturalWidth)).toBe(104);
            expect(await vignette.evaluate((image) => image.getBoundingClientRect().width)).toBe(height <= 700 ? 76 : 104);
          } else await expect(vignette).toHaveCount(0);
          if (kind === 'lost') {
            await expect(card).toHaveClass(/\bloss\b/);
            await expect(card.locator('.moment-kicker')).toHaveText('A city is lost');
            await expect(card).toHaveCSS('border-left-width', '6px');
          }
          await expect(card.locator('.moment-chevron')).toHaveCount(0);
          await card.screenshot({ path: path.join(rewardShots, `${kind}-${width}x${height}.png`) });
          await page.screenshot({ path: path.join(rewardShots, `full-${kind}-${width}x${height}.png`) });
          const fit = await card.evaluate((el) => {
            const box = el.getBoundingClientRect();
            const buttons = [...el.querySelectorAll('footer button')].map((b) => b.getBoundingClientRect());
            return { scrolls: el.scrollHeight - el.clientHeight, buttons: buttons.length,
              clipped: buttons.filter((b) => b.bottom > box.bottom + 0.5 || b.bottom > window.innerHeight).length };
          });
          expect(fit.buttons).toBe(1);
          expect(fit.scrolls).toBeLessThanOrEqual(1);
          expect(fit.clipped).toBe(0);
          const issues = (await auditLayout(page, { minTarget: 24 })).filter((i) => /moment-card|moment-lane|vp-takeover/.test(i.where) && i.kind !== 'overlap' && !/sr-only/.test(i.where));
          expect(issues).toEqual([]);
          expect(errors).toEqual([]);
        });
      }
      test('own tech: the unlock card', async ({ page }) => {
        await page.evaluate(async () => {
          const file = '/src/test/celebrationFixture.ts';
          const { unlockCelebrationFixture } = await import(/* @vite-ignore */ file);
          await unlockCelebrationFixture(true, true, 0);
        });
        const card = page.locator('.moment-card.unlock');
        await expect(card).toBeVisible();
        await page.waitForTimeout(900);
        await card.screenshot({ path: path.join(rewardShots, `tech-own-${width}x${height}.png`) });
      });
    });
  }
});
