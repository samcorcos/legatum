// The coalition strip under a runaway leader's row in the Victory race: once a rival leads the next team by 3 VP, its row
// says so and offers one action, "Join the coalition against …", which declares War and offers an Alliance to every
// empire already at War with it in one confirmation. Staged on a real turn-20 save (render only: standings and one War).
import { readFileSync } from 'node:fs';
import { gunzipSync } from 'node:zlib';
import { fileURLToPath } from 'node:url';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Order, PlayerView } from '../src/types';
import { test, expect } from './fixtures';

type GameWindow = Window & { legatum: typeof useGame };
const save = () => gunzipSync(readFileSync(fileURLToPath(new URL('./saves/p892-alliance-loop-t20.current.legatum.gz', import.meta.url)))).toString('utf8');
const SHOTS = process.env.COALITION_SHOTS;

async function open(page: Page) {
  await page.addInitScript((save) => {
    if (!location.protocol.startsWith('http')) return;
    localStorage.setItem('legatum.autosave.v1', save);
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] }));
  }, save());
  await page.goto('/?client=wasm');
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('20', { timeout: 90_000 });
  await expect(page.locator('.loading-screen')).toHaveCount(0);
}

/** Stage the race: `leader` on 5 VP, everyone else on 2, and `enemy` (one you may offer an Alliance) at War with the leader. */
async function stage(page: Page) {
  return page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    const v: PlayerView = structuredClone(s.views![s.seat]);
    const allianceTo = (t: number) => v.diplomacy.actions.some((a) => a.order.type === 'ProposeTreaty' && a.order.kind === 'Alliance' && a.order.to === t && !a.blocked_reason);
    const canDeclare = (t: number) => v.diplomacy.actions.some((a) => a.order.type === 'DeclareWar' && a.order.against === t && !a.blocked_reason);
    const others = v.standings.map((x) => x.team).filter((t) => t !== v.team);
    const leader = others.find((t) => canDeclare(t) && others.some((e) => e !== t && allianceTo(e)))!;
    const enemy = others.find((e) => e !== leader && allianceTo(e))!;
    v.standings = v.standings.map((x) => ({ ...x, target: 10, vp: x.team === leader ? 5 : 2 }));
    v.diplomacy.met = [...new Set([...(v.diplomacy.met ?? []), ...others])];
    v.diplomacy.relations = v.diplomacy.relations.map((r) => ((r.a === leader && r.b === enemy) || (r.a === enemy && r.b === leader) ? { ...r, state: 'War' as const } : r));
    store.setState({ views: s.views!.map((x, i) => (i === s.seat ? v : x)) });
    return { leader, enemy };
  });
}

const orders = (page: Page) => page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return s.orders[s.seat] as Order[]; });

for (const size of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test(`joining the coalition against a runaway leader at ${size.width}x${size.height}`, async ({ page }) => {
    await page.setViewportSize(size);
    await open(page);
    const { leader, enemy } = await stage(page);
    const strip = page.getByTestId('coalition-strip');
    await expect(strip).toContainText('lead the race by 3 VP.');
    await expect(strip).toContainText('already at war with them.');
    // The strip sits right under the leader's row.
    await expect(page.locator(`.rivals [data-rival-team="${leader}"] + [data-testid="coalition-strip"]`)).toHaveCount(1);
    const join = strip.getByTestId('join-coalition');
    await expect(join).toHaveText('Join the coalition');
    await expect(join).toBeInViewport();
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${size.width}x${size.height}-01-strip.png` });
    await join.click();
    const plate = page.locator('.pt-war-box');
    await page.waitForTimeout(800); // let the plate's entrance finish before the shot
    await expect(plate.getByTestId('war-alliance-offer')).toContainText(/^You also offer .+ an Alliance/);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${size.width}x${size.height}-02-confirm.png` });
    await page.getByRole('button', { name: /^Declare War and offer (an Alliance|Alliances)$/ }).click();
    const queued = await orders(page);
    expect(queued.some((o) => o.type === 'DeclareWar' && o.against === leader)).toBe(true);
    expect(queued.some((o) => o.type === 'ProposeTreaty' && o.kind === 'Alliance' && o.to === enemy)).toBe(true);
    // Joined: the button gives way to the queued orders, each with its own Cancel, and the ally's row says so too.
    await expect(strip.getByTestId('join-coalition')).toHaveCount(0);
    await expect(strip.getByTestId('coalition-queued-war')).toBeVisible();
    await expect(strip.getByTestId('coalition-queued-alliance')).toBeVisible();
    await expect(page.locator(`.rivals [data-rival-team="${enemy}"]`)).toContainText('Alliance offered');
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${size.width}x${size.height}-03-queued.png` });
  });
}

test('the advisor points at Join the coalition the first time it appears', async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await open(page);
  // Registered after `open`'s script, so it wins on reload: the advisor is on and everything else is already learned.
  await page.addInitScript(() => {
    const seen = ['welcome', 'report', 'howToWin', 'cityAutomation', 'autoExplore', 'tileImprovements', 'productionQueue', 'heal', 'autoFire', 'modernize', 'airOperations', 'teamPing', 'siege', 'projects', 'mapYields', 'cities', 'diplomacy', 'deals', 'quickTrade', 'egyptGrow', 'pillage', 'breachWalls', 'harrying'];
    localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: true, seen }));
  });
  await page.reload();
  await page.getByRole('button', { name: /^Continue/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('20', { timeout: 90_000 });
  await stage(page);
  // No incoming offer waiting (an urgent decision comes before one-time lessons), nothing selected.
  await page.evaluate(() => {
    const store = (window as unknown as GameWindow).legatum, s = store.getState();
    store.setState({ views: s.views!.map((v, i) => (i === s.seat ? { ...v, diplomacy: { ...v.diplomacy, proposals: [] } } : v)), selection: null });
  });
  await expect(page.getByText(/^Join the coalition against /).first()).toBeVisible();
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/1440x900-04-advisor.png` });
});
