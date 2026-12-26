import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { skipEndFilm } from './turnActions';
import { coreFixture } from '../src/test/coreFixture';
import { postGameSave } from '../src/test/postGameFixture';
import { wallsFixture } from '../src/test/wallsFixture';
import type { useGame } from '../src/store';
import type { PlayerView } from '../src/types';

type LegatumWindow = Window & {
  legatum: typeof useGame;
  __exportedBlobs?: Array<{ url: string; size: number; type: string }>;
};

const out = path.resolve('test-results/replay-export');
const SIZES = [
  { width: 1440, height: 900 },
  { width: 1000, height: 600 },
];

/**
 * Loads the finished Swiss-win fixture and attaches a valid multi-turn `owner_deltas` +
 * `city_events` progression derived from the fixture's real map tiles and cities so the
 * Map Replay tab and 16:9 video exporter run end-to-end against real map geometry.
 */
async function openMapReplayWithHistory(
  page: import('@playwright/test').Page,
  turnCount = 6,
) {
  const { game, turn } = postGameSave('swiss-win');
  await page.addInitScript(() => {
    if (!location.protocol.startsWith('http')) return;
    const origCreate = URL.createObjectURL.bind(URL);
    const w = window as unknown as LegatumWindow;
    w.__exportedBlobs = [];
    URL.createObjectURL = (obj: Blob | MediaSource) => {
      const url = origCreate(obj);
      if (obj instanceof Blob && obj.type.startsWith('video/')) {
        w.__exportedBlobs!.push({ url, size: obj.size, type: obj.type });
      }
      return url;
    };
  });
  await openGame(page, game, { turn, names: ['Player 1'], waitTurn: false });
  await skipEndFilm(page);

  // Inject a valid multi-turn map-replay baseline + border/capital progression onto the loaded finished view.
  await page.evaluate((turns) => {
    const store = (window as unknown as LegatumWindow).legatum;
    const state = store.getState();
    const views = state.views;
    if (!views || !views[state.seat]) throw new Error('No loaded view');
    const orig = views[state.seat];
    const width = orig.width;
    const terrain = orig.tiles.map((t) => t.terrain ?? 'Ocean');

    // Collect currently owned tiles grouped by owner from the real finished map.
    const byOwner = new Map<number, number[]>();
    orig.tiles.forEach((t, idx) => {
      if (t.owner !== null && t.owner !== undefined) {
        const list = byOwner.get(t.owner) ?? [];
        list.push(idx);
        byOwner.set(t.owner, list);
      }
    });

    const ownerDeltas: Array<Array<[number, number | null]>> = Array.from({ length: turns }, () => []);
    for (const [owner, tiles] of byOwner.entries()) {
      tiles.forEach((tileIdx, i) => {
        const bucket = Math.min(turns - 1, Math.floor((i / Math.max(1, tiles.length)) * turns));
        ownerDeltas[bucket].push([tileIdx, owner]);
      });
    }
    // Simulate a dramatic capital capture on the penultimate turn so decoded frames show ownership change.
    const rivalCity = orig.cities.find((c) => c.owner !== orig.winner && c.owner !== 0) ?? orig.cities[1];
    const winnerId = orig.winner ?? 0;
    const rivalTile = rivalCity ? rivalCity.pos.r * width + rivalCity.pos.q : -1;
    const captureTurn = Math.max(2, turns - 1);
    if (rivalTile >= 0) {
      ownerDeltas[captureTurn - 1].push([rivalTile, winnerId]);
    }

    const cityEvents: NonNullable<NonNullable<PlayerView['history']>['city_events']> = orig.cities.map((c, idx) => ({
      kind: 'Founded' as const,
      turn: idx < 4 ? 1 : Math.min(turns - 1, 2 + (idx % Math.max(1, turns - 2))),
      tile: c.pos.r * width + c.pos.q,
      owner: c.owner,
      name: c.name,
      capital: c.is_capital,
    }));
    if (rivalCity) {
      cityEvents.push({
        kind: 'Transferred' as const,
        turn: captureTurn,
        tile: rivalTile,
        owner: winnerId,
      });
    }

    const origHist = orig.history!;
    const empires = origHist.empires.map((emp) => {
      const sample = (arr: number[]) =>
        Array.from({ length: turns }, (_, i) => {
          if (!arr.length) return 0;
          const idx = Math.min(arr.length - 1, Math.round((i / Math.max(1, turns - 1)) * (arr.length - 1)));
          return arr[idx];
        });
      return {
        vp: sample(emp.vp),
        cities: sample(emp.cities),
        population: sample(emp.population),
        science: sample(emp.science),
        gold: sample(emp.gold),
        army: sample(emp.army),
        techs: sample(emp.techs),
      };
    });

    const chronicle = [
      { turn: 1, kind: 'Era', player: winnerId, era: 1 },
      ...(rivalCity
        ? [{ turn: captureTurn, kind: 'Captured', player: winnerId, from: rivalCity.owner, city: rivalCity.name, capital: rivalCity.is_capital }]
        : []),
      { turn: turns, kind: 'Era', player: winnerId, era: 4 },
    ];

    const patched: PlayerView = {
      ...orig,
      turn: turns,
      replay_terrain: terrain,
      history: {
        ...origHist,
        first_turn: 1,
        empires,
        chronicle: chronicle as NonNullable<PlayerView['history']>['chronicle'],
        owner_deltas: ownerDeltas,
        city_events: cityEvents,
      },
    };
    const nextViews = views.slice();
    nextViews[state.seat] = patched;
    store.setState({ views: nextViews });
  }, turnCount);

  await page.locator('.gr-actions .btn.primary').click();
  await expect(page.getByTestId('postgame-report')).toBeVisible();
  await page.locator('[role="tab"][data-tab="map"]').click();
  await expect(page.getByTestId('map-replay')).toBeVisible();
}

for (const size of SIZES) {
  test(`Map Replay Download video layout fits cleanly at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await openMapReplayWithHistory(page, 6);

    const exportBtn = page.getByTestId('replay-export-btn');
    await expect(exportBtn).toBeVisible();
    await expect(exportBtn).toHaveText('Download video');

    const dialog = page.locator('dialog.gameover');
    const box = (await dialog.boundingBox())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(size.height + 0.5);
    expect(await dialog.evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);

    const btnBox = (await exportBtn.boundingBox())!;
    expect(btnBox.x + btnBox.width).toBeLessThanOrEqual(box.x + box.width + 1);
    expect(btnBox.y + btnBox.height).toBeLessThanOrEqual(size.height);

    await mkdir(out, { recursive: true });
    await page.screenshot({ path: path.join(out, `replay-tab-${size.width}x${size.height}.png`) });
  });
}

test('Download video exports a playable 1920x1080 WebM with start, border change, final hold, and cancel/repeat', async ({ page, browser }) => {
  test.setTimeout(90_000);
  await page.setViewportSize({ width: 1440, height: 900 });
  await openMapReplayWithHistory(page, 6);

  // 1. Start export -> verify live progress & Cancel -> immediately start repeat export.
  await page.getByTestId('replay-export-btn').click();
  await expect(page.getByTestId('replay-export-progress')).toBeVisible();
  await page.getByTestId('replay-export-cancel').click();
  await expect(page.getByTestId('replay-export-btn')).toBeVisible();

  // Immediately start a repeat export to verify cancelled async onstop cannot clobber it.
  const downloadPromise = page.waitForEvent('download', { timeout: 25_000 });
  await page.getByTestId('replay-export-btn').click();
  await expect(page.getByTestId('replay-export-progress')).toBeVisible();

  // Wait for export to finish (6 turns * 600ms = 3.6s + 2.0s hold = ~5.6s) and capture the real download.
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toMatch(/^legatum-timelapse-t1-t6\.(webm|mp4)$/);
  const status = page.getByTestId('replay-export-status');
  await expect(status).toContainText(/^Saved legatum-timelapse-t1-t6\./, { timeout: 10_000 });

  const filePath = await download.path();
  expect(filePath).toBeTruthy();
  const { readFile } = await import('node:fs/promises');
  const bytes = await readFile(filePath!);
  expect(bytes.length).toBeGreaterThan(5_000);

  // 2. Decode the real downloaded WebM in a clean Chromium page (unconstrained by app CSP)
  // and verify 1920x1080 dimensions, duration (including final hold), and visual border/HUD changes.
  const viewer = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  try {
    const b64 = bytes.toString('base64');
    const mime = download.suggestedFilename().endsWith('.mp4') ? 'video/mp4' : 'video/webm';
    await viewer.setContent('<body style="margin:0;background:#000"><video id="v" muted playsinline style="width:1280px;height:720px;display:block"></video></body>');
    const decoded = await viewer.evaluate(async ({ b64, mime }) => {
      const bin = atob(b64);
      const arr = new Uint8Array(bin.length);
      for (let i = 0; i < bin.length; i++) arr[i] = bin.charCodeAt(i);
      const url = URL.createObjectURL(new Blob([arr], { type: mime }));
      const video = document.getElementById('v') as HTMLVideoElement;
      video.src = url;
      await new Promise<void>((resolve, reject) => {
        video.onloadeddata = () => resolve();
        video.onerror = () => reject(new Error('Failed to decode exported video'));
        video.load();
      });
      if (!Number.isFinite(video.duration)) {
        await new Promise<void>((resolve) => {
          video.onseeked = () => resolve();
          video.currentTime = 1e6;
        });
      }
      const duration = video.duration;
      const sampleAt = async (t: number) => {
        await new Promise<void>((resolve) => {
          video.onseeked = () => resolve();
          video.currentTime = Math.max(0, Math.min(t, Math.max(0, duration - 0.05)));
        });
        const c = document.createElement('canvas');
        c.width = 160;
        c.height = 90;
        const ctx = c.getContext('2d')!;
        ctx.drawImage(video, 0, 0, c.width, c.height);
        const data = ctx.getImageData(0, 0, c.width, c.height).data;
        return Array.from(data);
      };
      const start = await sampleAt(0.05);
      const mid = await sampleAt(duration * 0.5);
      const end = await sampleAt(Math.max(0, duration - 0.1));
      const countDiff = (a: number[], b: number[]) => {
        let diff = 0;
        for (let i = 0; i < a.length; i += 4) {
          if (Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 15) diff += 1;
        }
        return diff;
      };
      return {
        width: video.videoWidth,
        height: video.videoHeight,
        duration,
        startToMidDiff: countDiff(start, mid),
        startToEndDiff: countDiff(start, end),
      };
    }, { b64, mime });

    expect(decoded.width).toBe(1920);
    expect(decoded.height).toBe(1080);
    expect(decoded.duration).toBeGreaterThanOrEqual(4.0);
    expect(decoded.startToMidDiff).toBeGreaterThan(20);
    expect(decoded.startToEndDiff).toBeGreaterThan(20);

    await mkdir(out, { recursive: true });
    await viewer.locator('#v').screenshot({ path: path.join(out, 'decoded-final-hold.png') });
    await viewer.evaluate(() => {
      const v = document.getElementById('v') as HTMLVideoElement;
      v.style.width = '375px';
      v.style.height = '211px';
    });
    await viewer.locator('#v').screenshot({ path: path.join(out, 'decoded-phone-375.png') });
  } finally {
    await viewer.close();
  }
});

test('an older save explains itself in the save list and remains on disk', async ({ page }) => {
  const fixture = wallsFixture().fixture;
  fixture.players.forEach((p, i) => { p.isHuman = i === 0; fixture.setup.players[i].is_human = i === 0; });
  const game = coreFixture(fixture).replace(/"save_version":\d+/, '"save_version":5');
  const save = JSON.stringify({ format: 'legatum-save', version: 1, client: 'wasm', turn: 2,
    names: ['Ada'], playtest: 'Playtest 8.9.19', savedAt: new Date().toISOString(), game });
  await page.addInitScript((contents) => {
    if (location.protocol.startsWith('http')) localStorage.setItem('legatum.autosave.v1', contents);
  }, save);
  await page.goto('/?client=wasm');
  const saved = page.getByRole('button', { name: /^Saved game \(older version\)/ });
  await expect(saved).toBeDisabled();
  await expect(page.getByRole('alert')).toContainText("This game was saved by Playtest 8.9.19 with older rules and can't continue. Starting a new game replaces the autosave.");
  await expect(page.getByRole('button', { name: /^Continue/ })).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Legatum', exact: true })).toBeVisible();
  expect(await page.evaluate(() => localStorage.getItem('legatum.autosave.v1'))).toBe(save);
  await expect(page.locator('.loading-screen')).toHaveCount(0);
});
