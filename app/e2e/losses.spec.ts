import { test as base, expect } from '@playwright/test';
import { createServer } from 'vite';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';

// A turn of losses (#2097): rival air strikes destroy two of your units. The strikes fly as aircraft, and the Losses
// card names what you lost; it stays until closed, and Show losses on map leaves the lost unit's tile clear of the card.
const art = path.resolve('../.progress/art/losses');
const test = base.extend<{}, { devURL: string }>({
  devURL: [async ({}, use) => {
    const server = await createServer({ server: { host: '127.0.0.1', port: 0, strictPort: false } });
    await server.listen();
    try {
      const address = server.httpServer!.address();
      if (!address || typeof address === 'string') throw new Error('No Vite address');
      await use(`http://127.0.0.1:${address.port}`);
    } finally { await server.close(); }
  }, { scope: 'worker' }],
  baseURL: async ({ devURL }, use) => { await use(devURL); },
});

async function inject(page: import('@playwright/test').Page, story = false) {
  await page.evaluate(async (story) => {
    const file = '/src/test/celebrationFixture.ts';
    const { lossesCelebrationFixture } = await import(/* @vite-ignore */ file);
    await lossesCelebrationFixture({ story });
  }, story);
}

/** Restarts the turn's playback at a quarter speed: the dev server takes seconds to load the fixture. */
async function replaySlowly(page: import('@playwright/test').Page) {
  await page.evaluate(() => {
    const store = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum;
    const anim = store.getState().anim!;
    store.setState({ anim: { ...anim, start: performance.now(), rate: 0.25 } });
  });
}

for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`${width}: the Losses card stays and shows each loss on the map`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen: ['welcome'] }));
    });
    await page.goto('/?client=wasm');
    test.setTimeout(180_000);
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
    await mkdir(art, { recursive: true });
    // The game screen loads on the first injection; the second plays the turn over a drawn map.
    await inject(page);
    await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
    await page.keyboard.press('Escape');
    await inject(page);
    const card = page.getByTestId('losses-card');
    // Your fights play one at a time first (#2097 Part 2): the playback strip is on screen and the card waits for it.
    // The dev server takes seconds to load the fixture, so the playback restarts once the page has it, at a quarter
    // speed so a slow runner still sees the strip.
    await replaySlowly(page);
    await expect(page.getByTestId('fight-strip')).toContainText('Lost a');
    const strip = page.getByTestId('fight-strip');
    await expect(strip).toBeVisible();
    await expect(card).toHaveCount(0);
    const stripBox = await strip.boundingBox();
    expect(stripBox!.y + stripBox!.height).toBeLessThanOrEqual(height);
    await page.screenshot({ path: `${art}/${width}x${height}-00-queue.png` });
    await expect(card).toContainText('Lost', { timeout: 30_000 });
    await expect(strip).toHaveCount(0);
    await page.waitForTimeout(1500);
    await page.screenshot({ path: `${art}/${width}x${height}-01-strike.png` });
    // No timer ends it, and Return is not its key.
    await page.waitForTimeout(6000);
    await expect(card).toBeVisible();
    // Never stacked off the window: its button stays on screen.
    const box = await card.boundingBox();
    expect(box!.y + box!.height).toBeLessThanOrEqual(height);
    // The advisor (on by default) stands down while the card shows: only one of them is up.
    await expect(page.getByTestId('advisor')).toHaveCount(0);
    await card.getByRole('button', { name: 'Show losses on map' }).click();
    // It replays the first loss's fight: the card steps aside for the strip, never stacked with it, then returns.
    await expect(strip).toBeVisible();
    await expect(card).toHaveCount(0);
    await expect(card).toBeVisible();
    await expect(strip).toHaveCount(0);
    await page.screenshot({ path: `${art}/${width}x${height}-02-shown.png` });
    // The turn report repeats every loss: opening it tucks the card away.
    await page.keyboard.press('l');
    await expect(page.locator('.report-group[data-category="losses"]')).toBeVisible();
    await expect(card).toHaveCount(0);
    await page.keyboard.press('l');
    await card.getByRole('button', { name: 'Dismiss losses' }).click();
    await expect(card).toHaveCount(0);
  });
}

// A turn's story waits for your fights (UI review of #2119): while the queue plays, no story card covers the struck tile;
// the ruin's hoard comes after, with the Losses card as one strip under it.
for (const [width, height] of [[1000, 600], [1440, 900]] as const) {
  test(`${width}: the story card waits for the fights`, async ({ page }) => {
    test.setTimeout(180_000);
    await page.setViewportSize({ width, height });
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: ['welcome'] }));
    });
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
    await mkdir(art, { recursive: true });
    await inject(page, true);
    await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
    await page.keyboard.press('Escape');
    await inject(page, true);
    await replaySlowly(page);
    const strip = page.getByTestId('fight-strip');
    await expect(strip).toBeVisible();
    const story = page.locator('.moment-card:not(.losses-card)');
    // Read in one go while the strip is up: no card at all over the map's central frame, where the queue brings each
    // fight (the camera glides to any fight outside it).
    let looks = 0;
    for (;;) {
      const now = await page.evaluate(() => {
        const r = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        const x = r.left + r.width / 2, y = r.top + r.height / 2;
        const cards = [...document.querySelectorAll('.moment-card')];
        return {
          playing: !!document.querySelector('[data-testid="fight-strip"]'),
          stories: cards.filter((c) => !c.classList.contains('losses-card')).length,
          covered: cards.some((c) => { const b = c.getBoundingClientRect(); return x >= b.left && x <= b.right && y >= b.top && y <= b.bottom; }),
        };
      });
      if (!now.playing) break;
      looks++;
      expect(now.stories, 'no story card while your fights play').toBe(0);
      expect(now.covered, 'nothing covers the struck tile').toBe(false);
      if (looks === 1) await page.screenshot({ path: `${art}/${width}x${height}-10-story-waits.png` });
      await page.waitForTimeout(250);
    }
    expect(looks).toBeGreaterThan(0);
    // After the fights: the hoard's card, then the losses, as one strip under it while the story card is still up.
    await expect(story).toContainText('The buried hoard', { timeout: 30_000 });
    await expect(strip).toHaveCount(0);
    await expect(page.getByTestId('losses-card')).toBeVisible({ timeout: 30_000 });
    const after = await page.evaluate(() => ({ story: !!document.querySelector('.moment-card:not(.losses-card)'), strip: !!document.querySelector('.losses-strip') }));
    if (after.story) expect(after.strip, 'under a story card the losses are one strip').toBe(true);
    await page.screenshot({ path: `${art}/${width}x${height}-11-story-after.png` });
    // The turn once more at full speed. A fight shown again while the story card is up plays with that card out of the
    // way, and the strip's words are never cut.
    await inject(page, true);
    await page.locator('.losses-strip').getByRole('button', { name: 'Show losses on map' }).click();
    await replaySlowly(page);
    await expect(strip).toBeVisible();
    await expect(story).toHaveCount(0);
    const cut = await strip.locator('.fight-strip-what').evaluate((el) => {
      el.textContent = 'Lost 2 Composite Archers and a Spearman in your attack on Constantinople';
      return el.scrollHeight - el.clientHeight;
    });
    expect(cut, 'the strip shows all its words').toBeLessThanOrEqual(1);
    await page.screenshot({ path: `${art}/${width}x${height}-12-replay.png` });
    await strip.getByRole('button', { name: /Skip/ }).click();
    await expect(story, 'the story card comes back after the replay').toContainText('The buried hoard');
    await page.screenshot({ path: `${art}/${width}x${height}-13-story-back.png` });
    // Esc pressed twice to skip a replay: the first press is the fight's, and the second does not close the card that
    // came back. The losses strip is back with it, not a second or two later.
    await inject(page, true);
    await page.locator('.losses-strip').getByRole('button', { name: 'Show losses on map' }).click();
    await replaySlowly(page);
    await expect(strip).toBeVisible();
    await page.keyboard.press('Escape');
    await page.keyboard.press('Escape');
    await expect(strip).toHaveCount(0);
    const back = await page.evaluate(() => ({ story: document.querySelector('.moment-card:not(.losses-card)')?.textContent ?? '', strip: !!document.querySelector('.losses-strip') }));
    expect(back.story, 'the story card is still up after a double Esc').toContain('The buried hoard');
    expect(back.strip, 'the losses strip is back with the story card').toBe(true);
  });
}

// Up to 960 px wide the Losses card and the turn report keep clear of the Victory race sidebar and of each other's
// place: the open panel sits under the card, and the report opens in the panel's place (#2504).
for (const [width, height] of [[720, 600], [800, 600], [960, 700]] as const) {
  test(`${width}: the Losses card and the turn report stay clear of the race sidebar`, async ({ page }) => {
    test.setTimeout(180_000);
    await page.setViewportSize({ width, height });
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: ['welcome'] }));
    });
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
    await mkdir(art, { recursive: true });
    await inject(page);
    await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
    await inject(page);
    const card = page.getByTestId('losses-card'), report = page.locator('.game .report'), city = page.locator('.city-panel');
    await expect(card).toBeVisible({ timeout: 60_000 });
    await page.evaluate(() => {
      const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState(), v = s.views![s.seat]!;
      s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id }, true);
    });
    await expect(city).toBeVisible();
    // The race sidebar's column: its widest cards (the Age cards) are 296 px, 16 px in from the edge.
    const clear = async (what: import('@playwright/test').Locator, name: string) => {
      const box = (await what.boundingBox())!;
      expect(box.x + box.width, `${name} stops short of the race sidebar`).toBeLessThanOrEqual(width - 312);
      return box;
    };
    const box = await clear(card, 'the Losses card');
    // Its close button is the thing under the pointer there, and the city panel starts right below the card.
    await card.getByRole('button', { name: 'Dismiss losses' }).click({ trial: true });
    await expect.poll(async () => Math.round((await city.boundingBox())!.y - box.y - box.height)).toBe(8);
    // The card leaves its height to the panel: each loss opens its own tile, so the button for all of them goes (#2535).
    await expect(card.getByRole('button', { name: 'Show losses on map' })).toBeHidden();
    await expect(card.locator('.losses-list button').first()).toBeVisible();
    await page.screenshot({ path: `${art}/${width}x${height}-20-narrow-card.png` });
    await page.keyboard.press('l');
    await expect(report).toBeVisible();
    await clear(report, 'the turn report');
    await expect(city, 'no part of the city panel shows round the report').toBeHidden();
    await expect(page.locator('.game .minimap'), 'nor of the minimap').toBeHidden();
    await page.screenshot({ path: `${art}/${width}x${height}-21-narrow-report.png` });
    await page.keyboard.press('l');
    await expect(city).toBeVisible();
    // The report hides the panel, so choosing what the panel shows closes the report, even the city already selected.
    await page.keyboard.press('l');
    await expect(city).toBeHidden();
    await page.getByRole('button', { name: /^Choose production/ }).click();
    await expect(report).toBeHidden();
    await expect(city).toBeVisible();
    // A rival's era notice takes the same spot: it waits while the report is open, so it never covers the close button.
    await page.evaluate(() => {
      const store = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum, s = store.getState(), v = s.views![s.seat]!;
      const rival = v.players.find((p) => p.team !== v.team)!.id;
      store.setState({ report: { ...s.report!, events: s.report!.events.map((e) => [...e, { type: 'EraEntered' as const, player: rival, era: 2, first: false }]) } });
    });
    const notice = page.getByTestId('era-notice');
    await expect(notice).toBeVisible();
    // With the city open the notice shows at the foot of the map, clear of the panel (#2535).
    expect((await notice.boundingBox())!.y, 'the notice is under the city panel').toBeGreaterThanOrEqual((await city.boundingBox())!.y + (await city.boundingBox())!.height);
    await page.keyboard.press('l');
    await report.getByRole('button', { name: 'Close report' }).click({ trial: true, timeout: 3_000 });
    await expect(notice).toBeHidden();
    await page.screenshot({ path: `${art}/${width}x${height}-22-narrow-report-notice.png` });
    // The same when the window is resized under an open report: beside it at 1000 px, waiting again back here.
    await page.setViewportSize({ width: 1000, height });
    await expect(notice).toBeVisible();
    await page.setViewportSize({ width, height });
    await report.getByRole('button', { name: 'Close report' }).click({ trial: true, timeout: 3_000 });
    await expect(notice).toBeHidden();
    await page.keyboard.press('l');
    await expect(notice, 'the notice comes back once the report closes').toBeVisible();
  });
}

// An 8-empire game at 1000x600 (UI review of #2119): the rivals panel is wide, and the fight strip's count and Skip stay
// on top of it, never under it.
for (const [width, height] of [[1000, 600], [900, 760]] as const) test(`${width}: in an 8-empire game the fight strip stays above the rivals panel`, async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width, height });
  const save = gunzipSync(readFileSync(path.resolve('e2e/saves/sidebar-mid-t117.current.legatum.gz'))).toString('utf8');
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save);
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('117', { timeout: 90_000 });
  // The save opens on a veteran's promotion: put it off (Later) so only the map and the HUD are on screen.
  const promo = page.locator('.promo-modal');
  if (await promo.isVisible()) { await page.keyboard.press('Escape'); await expect(promo).toHaveCount(0); }
  // Your fights this turn: a rival's strikes on two of your units, played slowly so the strip stays up.
  await page.evaluate(async () => {
    const file = '/src/map/combatFx.ts';
    const { buildCombatPlan } = await import(/* @vite-ignore */ file);
    const store = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum;
    const s = store.getState(), view = s.views![s.seat]!;
    const rival = view.players.find((p) => p.team !== view.team)!;
    const mine = view.units.filter((u) => u.owner === view.me).slice(0, 2);
    const events = mine.map((u, i) => ({ type: 'Battle', attacker: 9000 + i, attacker_owner: rival.id, defender: { kind: 'Unit', unit: u.id, owner: view.me, unit_kind: u.kind }, at: u.pos,
      damage_to_attacker: 0, damage_to_defender: 10, attacker_hp_after: 100, defender_hp_after: 90, ranged: true, air_strike: true, meeting: false }));
    const plan = buildCombatPlan(events, view, view, { queue: true })!;
    for (const b of plan.queue!.beats) b.label = 'Hit by an air strike';
    store.setState({ anim: { start: performance.now(), duration: 0, rate: 0.1, paths: new Map(), plan, moments: null } });
  });
  const strip = page.getByTestId('fight-strip');
  await expect(strip).toBeVisible();
  const ribbon = await page.getByTestId('leader-ribbon').boundingBox();
  const skip = strip.getByRole('button', { name: /Skip/ });
  const box = await skip.boundingBox();
  expect(ribbon && box).toBeTruthy();
  // Nothing covers Skip or the count: what the pointer finds at each is the strip itself.
  for (const el of [skip, strip.locator('.fight-strip-count')]) {
    if (!(await el.count())) continue;
    const hit = await el.evaluate((node) => {
      const r = node.getBoundingClientRect();
      const top = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
      return !!top && (node === top || node.contains(top));
    });
    expect(hit, 'the fight strip is on top of the rivals panel').toBe(true);
  }
  await mkdir(art, { recursive: true });
  await page.screenshot({ path: `${art}/${width}x${height}-8-empires-strip.png` });
  // The second click of a double click on Skip lands on nothing: at 1000 px a rival's portrait is under it (#2428).
  await skip.dblclick({ delay: 40 });
  await expect(strip).toHaveCount(0);
  await page.waitForTimeout(300);
  expect(await page.evaluate(() => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState().diplomacyOpen)).toBe(false);
});

// With the report open, Skip pressed twice in a hurry skips the fights and leaves the report, which moves up under the
// pointer. Esc does one thing at a time too: the fights first, then the report (#2428).
test('1000: a double click on Skip, or one Esc, leaves the turn report open', async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 1000, height: 600 });
  await page.addInitScript(() => {
    if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: ['welcome'] }));
  });
  await page.goto('/?client=wasm');
  await expect(page.getByRole('button', { name: /^Single Player/ })).toBeVisible({ timeout: 60_000 });
  await inject(page);
  await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
  await inject(page);
  const strip = page.getByTestId('fight-strip'), skip = strip.getByRole('button', { name: /Skip/ }), report = page.locator('.report');
  const turn = await page.evaluateHandle(() => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState().anim!);
  const play = async () => {
    await turn.evaluate((anim) => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.setState({ anim: { ...anim, start: performance.now(), rate: 0.1 } }));
    await expect(strip).toBeVisible();
  };
  // Only the report is left once the fights end: its Close is where Skip was.
  await page.getByRole('button', { name: 'Dismiss losses' }).click({ timeout: 30_000 });
  await page.evaluate(() => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.setState({ reportOpen: true }));
  await expect(report).toBeVisible();
  await report.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)).then(() => null));
  const close = (await report.getByRole('button', { name: 'Close report' }).boundingBox())!;
  await play();
  const from = (await skip.boundingBox())!;
  const x = (Math.max(from.x, close.x) + Math.min(from.x + from.width, close.x + close.width)) / 2;
  const y = (Math.max(from.y, close.y) + Math.min(from.y + from.height, close.y + close.height)) / 2;
  expect(x > from.x && x < from.x + from.width && y > from.y && y < from.y + from.height, `Skip ${JSON.stringify(from)} and Close ${JSON.stringify(close)} overlap`).toBe(true);
  await page.mouse.dblclick(x, y, { delay: 40 });
  await expect(strip).toHaveCount(0);
  await page.waitForTimeout(300);
  await expect(report, 'a double click on Skip').toBeVisible();
  // Off the button, so no hover tip takes the first Esc.
  await page.mouse.move(500, 560);
  await expect(page.locator('.tip-bubble:visible')).toHaveCount(0);
  await play();
  await page.keyboard.press('Escape');
  await expect(strip).toHaveCount(0);
  await page.waitForTimeout(300);
  await expect(report, 'the first Esc').toBeVisible();
  await page.keyboard.press('Escape');
  await expect(report).toHaveCount(0);
  // With a city selected, Esc skips the fights and keeps it selected; the next Esc lets it go.
  const selected = () => page.evaluate(() => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState().selection?.kind ?? null);
  await page.evaluate(() => {
    const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
  });
  await play();
  await page.keyboard.press('Escape');
  await expect(strip).toHaveCount(0);
  expect(await selected(), 'the first Esc').toBe('city');
  await page.keyboard.press('Escape');
  await expect.poll(selected, 'the next Esc').toBeNull();
  // Before the first fight's strip is up (its pictures still loading), Esc still only skips the fights.
  const city = () => page.evaluate(() => {
    const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
  });
  const skipped = () => page.evaluate(() => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState().anim?.plan?.queue?.skipped ?? false);
  await city();
  await turn.evaluate((anim) => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.setState({ anim: { ...anim, start: performance.now(), hold: true } }));
  await expect(strip).toHaveCount(0);
  await page.keyboard.press('Escape');
  expect([await skipped(), await selected()], 'Esc before the strip').toEqual([true, 'city']);
  await page.keyboard.press('Escape');
  await expect.poll(selected, 'the next Esc').toBeNull();
  // The same with the report open: the first Esc skips, the second closes it.
  await page.evaluate(() => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.setState({ reportOpen: true }));
  await expect(report).toBeVisible();
  await turn.evaluate((anim) => (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.setState({ anim: { ...anim, start: performance.now(), hold: true } }));
  await page.keyboard.press('Escape');
  expect(await skipped(), 'Esc over the report, before the strip').toBe(true);
  await expect(report).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(report).toHaveCount(0);
  // From a focused button, the Esc that skips also hands focus back to the map, so the next one deselects.
  await city();
  await play();
  await page.getByRole('button', { name: 'Menu', exact: true }).focus();
  await page.keyboard.press('Escape');
  await expect(strip).toHaveCount(0);
  await expect(page.locator('[data-game-map]'), 'Esc from a button').toBeFocused();
  expect(await selected(), 'Esc from a button').toBe('city');
  await page.keyboard.press('Escape');
  await expect.poll(selected, 'the next Esc').toBeNull();
});

// A 320 px phone (UI review of #2116): the loss notice and its close button stay inside the window.
test('320: the phone notice and its × fit the window', async ({ page }) => {
  test.setTimeout(180_000);
  await page.setViewportSize({ width: 320, height: 568 });
  await page.addInitScript(() => {
    if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: ['welcome'] }));
  });
  await page.goto('/?client=wasm');
  // The phone shell's pregame has its own buttons: wait for the store and its engine, then inject the turn.
  await page.waitForFunction(() => (window as unknown as { legatum?: typeof import('../src/store').useGame }).legatum?.getState().booted, null, { timeout: 60_000 });
  await mkdir(art, { recursive: true });
  await inject(page);
  await expect(page.locator('[data-game-map]')).toBeVisible({ timeout: 60_000 });
  await inject(page);
  const toast = page.getByTestId('losses-toast');
  await expect(toast).toBeVisible({ timeout: 30_000 });
  const x = await page.getByRole('button', { name: 'Dismiss losses' }).boundingBox();
  expect(x!.x).toBeGreaterThanOrEqual(0);
  expect(x!.x + x!.width).toBeLessThanOrEqual(320);
  const box = await toast.boundingBox();
  expect(box!.x + box!.width).toBeLessThanOrEqual(320);
  await page.screenshot({ path: `${art}/320x568-toast.png` });
  // The longest usual line, an empire that shares its people, wraps instead of losing who did it (#2454).
  const title = toast.locator('.losses-toast-title');
  for (const line of ['Lost 2 Tanks to air strikes from the Germans · AI 2', 'Lost 2 Rocket Artillery to air strikes from the Germans · AI 2', 'Lost 2 Rocket Artillery and 2 Tanks to Byzantium · AI 2', 'Lost 2 Rocket Artillery and 2 Tanks to the Mongols · AI 2']) {
    await title.evaluate((el, line) => { el.textContent = line; }, line);
    expect(await title.evaluate((el) => el.scrollWidth <= el.clientWidth && el.scrollHeight <= el.clientHeight), `whole: ${line}`).toBe(true);
  }
  expect((await toast.boundingBox())!.height, 'three lines at most').toBeLessThanOrEqual(58);
});

// An alarm waits for your fights (#2241). On a phone the dock stays while they play, even with the turn report due to
// open; the medallion skips to the alarm, and the sheet follows once it closes.
test.describe('phone', () => {
  test.use({ viewport: { width: 390, height: 664 }, hasTouch: true, isMobile: true });
  test('a lost city: the fights, then the plate, then This turn; the dock stays while they play', async ({ page }) => {
    test.setTimeout(180_000);
    await page.addInitScript(() => {
      if (location.protocol.startsWith('http')) localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: ['welcome'] }));
    });
    await page.goto('/?client=wasm');
    await expect(page.locator('button').first()).toBeVisible({ timeout: 60_000 });
    await inject(page);
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
    const lose = async () => {
      await inject(page);
      await page.evaluate(async () => {
        const file = '/src/celebrate/alarms.ts';
        const { alarmsForTurn } = await import(/* @vite-ignore */ file);
        const s = (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.getState();
        const v = s.views![0]!, city = v.cities.find((c) => c.owner === v.me)!, rival = v.players.find((p) => p.team !== v.team)!;
        const alarms = alarmsForTurn([{ type: 'CityCaptured', city: city.id, from: v.me, to: rival.id }], v, v);
        s.set({ report: { ...s.report!, alarms: [alarms] }, alarmSeen: [], alarmStep: {}, reportOpen: true });
      });
      await replaySlowly(page);
    };
    await lose();
    const strip = page.getByTestId('fight-strip'), plate = page.getByTestId('alarm-plate'), turn = page.locator('.m-turn');
    await expect(strip).toBeVisible();
    await expect(turn).toBeVisible();
    await expect(page.locator('.m-next')).toBeVisible();
    await expect(plate).toHaveCount(0);
    await page.screenshot({ path: `${art}/390x664-dock-while-fights-play.png` });
    await turn.tap();
    await expect(strip).toHaveCount(0);
    await expect(plate).toBeVisible();
    await plate.getByRole('button', { name: 'Close', exact: true }).tap();
    await expect(plate).toHaveCount(0);
    await expect(page.locator('.m-shell')).toHaveAttribute('data-bottom', 'turn');
  });
});
