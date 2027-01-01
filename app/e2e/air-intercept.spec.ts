import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { spawnSync } from 'node:child_process';
import path from 'node:path';
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import type { Hex } from '../src/types';
import { test, expect } from './fixtures';
import { openGame } from './autosave';
import { endPlanning } from './turnActions';
import { openReport } from './tour/helpers';
import { coreFixture } from '../src/test/coreFixture';
import { siegeFixture } from '../src/test/siegeFixture';
import { TECHS, TECH_ERA } from '../src/data';

// An air strike met in the air plays as an air fight (map/combatFx.ts `FxIntercept`): the striker flies in, the rival
// Fighter climbs from its city, tracer bursts, and the one shot down falls trailing smoke, under an "Intercepted"
// plate. Never a sword clash or a plane toppling like a soldier at its base. Played in the real build at playing speed.
// INTERCEPT_CLIP=1 also films each case at 60 fps into test-results/air-intercept/<size>/<case>.mp4.
type GameWindow = Window & {
  legatum: typeof useGame;
  legatumMap: { camera: { x: number; y: number; zoom: number }; redraw(): void; toScreen(hex: Hex): { x: number; y: number } };
};
const SIZES = [{ name: '1000x600', width: 1000, height: 600 }, { name: '1440x900', width: 1440, height: 900 }] as const;
const SHOTS = path.resolve('test-results/air-intercept');
const BERA = 2;
const BOMBER = 900, FIGHTER = 901;

/** Waypost Seven with a Jet Bomber in its hangar; the rival's Berea, next to your Spearman, with a Fighter on guard. */
async function start(page: Page, bomberHp: number, fx = true, escort = false) {
  const setup = siegeFixture({ approach: true });
  // Your empire is in the jet age, so the rival keeps its Fighter home on guard against your bombers (ai::air `bombers_likely`).
  const jet = TECH_ERA.JetEngines;
  setup.fixture.players[0].techs = TECHS.filter((t) => TECH_ERA[t] < jet || t === 'JetEngines');
  const aircraft = JSON.stringify([
    { id: BOMBER, kind: 'JetBomber', city: setup.own, hp: bomberHp },
    { id: FIGHTER, kind: 'Fighter', city: BERA, hp: 100 },
    ...(escort ? [{ id: 902, kind: 'JetFighter', city: setup.own, hp: 100 }] : []),
  ]);
  const save = coreFixture(setup.fixture).replace(/"next_unit_id":\d+/, '"next_unit_id":902');
  const game = save.replace(/^\{/, `{"aircraft":${aircraft},`);
  await page.clock.install();
  await openGame(page, game, { turn: 2, storage: { 'legatum.combat-fx': JSON.stringify({ enabled: fx }) } });
  await page.clock.runFor(800);
}

async function strikeAndResolve(page: Page) {
  await page.evaluate(({ bomber, city }) => {
    const s = (window as unknown as GameWindow).legatum.getState();
    const v = s.views![s.seat];
    const pos = v.cities.find((c) => c.id === city)!.pos;
    s.editOrders((o) => [...o, { type: 'AirStrike', plane: bomber, target: pos }]);
    s.select(null);
  }, { bomber: BOMBER, city: BERA });
  // Frame the fight: between the two cities, a little toward Berea.
  const now = await page.evaluate(() => Date.now());
  await page.clock.pauseAt(now + 2000);
  for (let i = 0; i < 6 && !(await page.locator('[data-overlay-slot="turn-dock"]').count()); i++) {
    await page.keyboard.press('Escape');
    await page.clock.runFor(400);
  }
  await endPlanning(page);
  const confirm = page.getByRole('button', { name: 'End turn anyway', exact: true });
  await confirm.waitFor({ state: 'visible', timeout: 2500 }).then(() => confirm.click()).catch(() => undefined);
  await page.mouse.move(2, 2);
  for (let i = 0; (await page.getByTestId('turn-number').textContent()) !== '3'; i++) {
    if (i > 3000) throw new Error('the turn did not resolve');
    await page.waitForTimeout(30);
    await page.clock.runFor(5);
  }
  return page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState();
    const p = s.anim?.plan;
    return p ? { bomberLaunch: p.shots.find((shot) => shot.shooter === 900)?.launch, total: p.total, airClashes: p.clashes.filter((c) => c.attacker === 900 || c.defender === 901).length, airDeaths: p.deaths.filter((d) => d.unit.id === 900 || d.unit.id === 901).length, intercepts: p.intercepts.map((x) => ({ ...x })) } : null;
  });
}

async function frame(page: Page, out: string) {
  await page.screenshot({ path: out });
}

for (const size of SIZES) {
  test.describe(size.name, () => {
    test.use({ viewport: { width: size.width, height: size.height } });

    test('a covering Jet Fighter occupies the defender before the Bomber strikes', async ({ page }) => {
      test.setTimeout(180_000);
      await start(page, 100, true, true);
      const plan = await strikeAndResolve(page);
      const fights = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        return (s.report?.events?.[s.seat] ?? []).flatMap((e) =>
          e.type === 'Battle' && e.air_strike ? [e.attacker] : []);
      });
      expect(fights).toEqual([902, BOMBER]);
      expect(plan?.intercepts).toHaveLength(1);
      expect(plan!.intercepts[0].fighterHit).toBe(true);
      expect(plan!.bomberLaunch).toBeGreaterThan(plan!.intercepts[0].tOut);
      await page.clock.runFor(plan!.intercepts[0].tMeet + 400);
      await frame(page, path.join(SHOTS, size.name, 'dogfight.png'));
    });

    for (const [name, hp, down] of [['shot-down', 25, true], ['turned-back', 100, false]] as const) {
      test(`a Jet Bomber intercepted by a Fighter: ${name}`, async ({ page }) => {
        test.setTimeout(240_000);
        await start(page, hp);
        const plan = await strikeAndResolve(page);
        expect(plan, 'the turn plays back').not.toBeNull();
        expect(plan!.airClashes, 'no melee clash for an air fight').toBe(0);
        expect(plan!.airDeaths, 'no aircraft toppling at its base').toBe(0);
        if (plan!.intercepts.length !== 1) console.log('events', JSON.stringify(await page.evaluate(() => { const s = (window as unknown as GameWindow).legatum.getState(); return (s.report?.events?.[s.seat] ?? []).filter((e) => e.type !== 'UnitMoved').map((e) => ({ ...e, attacker_strength: undefined, defender_strength: undefined })); })).slice(0, 4000));
        expect(plan!.intercepts).toHaveLength(1);
        const x = plan!.intercepts[0];
        expect(x.fighterHit).toBe(false);
        expect([x.striker, x.fighter, x.strikerDown]).toEqual(['JetBomber', 'Fighter', down]);
        // Centre the camera over the meeting, a little above it where the aircraft fly.
        // The map only: the film is of the map.
        const mapOnly = await page.addStyleTag({ content: 'body *{visibility:hidden!important}[data-game-map],[data-game-map] *{visibility:visible!important}' });
        const cam = await page.evaluate((h) => {
          const m = (window as unknown as GameWindow).legatumMap, c = m.camera, p = m.toScreen(h);
          const box = document.querySelector('[data-game-map]')!.getBoundingClientRect();
          return { x: c.x + (p.x - box.width / 2) / c.zoom - 40, y: c.y + (p.y - box.height / 2) / c.zoom - 45, zoom: 1.5 };
        }, x.meetHex);
        // Hold the camera on the fight every frame (the turn's result may pan the map).
        const aim = () => page.evaluate((c) => { const m = (window as unknown as GameWindow).legatumMap; Object.assign(m.camera, c); m.redraw(); }, cam);
        const dir = path.join(SHOTS, size.name);
        mkdirSync(dir, { recursive: true });
        const clip = !!process.env.INTERCEPT_CLIP;
        const frames = path.join(dir, `${name}.frames`);
        if (clip) { rmSync(frames, { recursive: true, force: true }); mkdirSync(frames, { recursive: true }); }
        const stills = new Map([[x.t0 + 900, 'approach'], [x.tMeet - 300, 'fighter-climbs'], [x.tMeet + 380, 'exchange'], [x.tOut + 700, down ? 'falling' : 'breaking-off'], [x.tOut + 1420, down ? 'impact' : 'heading-home']]);
        let t = 0, i = 0;
        const end = Math.min(plan!.total, x.tOut + 3200);
        while (t <= end) {
          await aim();
          const due = [...stills].find(([at]) => at <= t);
          if (due) { await frame(page, path.join(dir, `${name}-${String(Math.round(due[0])).padStart(5, '0')}-${due[1]}.png`)); stills.delete(due[0]); }
          if (clip) await frame(page, path.join(frames, `f${String(i).padStart(5, '0')}.png`));
          const step = i % 3 === 2 ? 16 : 17;
          await page.clock.runFor(step);
          t += step; i++;
        }
        if (clip) {
          const r = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', '-framerate', '60', '-i', path.join(frames, 'f%05d.png'), '-vf', 'format=yuv420p', '-c:v', 'libx264', '-crf', '18', path.join(dir, `${name}.mp4`)], { encoding: 'utf8' });
          if (r.status !== 0) throw new Error(r.stderr);
          rmSync(frames, { recursive: true, force: true });
        }
        writeFileSync(path.join(dir, `${name}.plan.json`), JSON.stringify(plan, null, 1));
        // The report says it too, once the turn's other fights have played.
        await page.clock.runFor(Math.max(0, plan!.total - t) + 1000);
        // No turn opens it by itself (#4132): ask for it, as a player does.
        await mapOnly.evaluate((el) => (el as HTMLElement).remove());
        await page.clock.resume();
        const report = await openReport(page);
        await expect(report.getByText(/was intercepted by/).first()).toBeVisible();
        await frame(page, path.join(dir, `${name}-report.png`));
      });
    }

    test('with map animations off, the map cue says where the strike was met', async ({ page }) => {
      test.setTimeout(180_000);
      await start(page, 25, false);
      // The plan is still built (the map simply does not play it), so the turn's result is the cue alone.
      const plan = await strikeAndResolve(page);
      expect(plan?.intercepts).toHaveLength(1);
      await page.clock.runFor(600);
      const cue = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState();
        return (s.report?.events?.[s.seat] ?? []).some((e) => e.type === 'Battle' && !e.ranged && e.air_strike);
      });
      expect(cue).toBe(true);
      const dir = path.join(SHOTS, size.name);
      mkdirSync(dir, { recursive: true });
      // Look at where they met, while the cue is up. The turn report stays closed until asked for (#4132).
      await expect(page.getByRole('complementary', { name: 'Turn report' })).toHaveCount(0);
      await page.evaluate((h) => {
        const m = (window as unknown as GameWindow).legatumMap, c = m.camera, p = m.toScreen(h);
        const box = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        Object.assign(m.camera, { x: c.x + (p.x - box.width / 2) / c.zoom, y: c.y + (p.y - box.height / 2) / c.zoom, zoom: 1.5 });
        m.redraw();
      }, plan!.intercepts[0].meetHex);
      await page.clock.runFor(300);
      await frame(page, path.join(dir, 'animations-off-with-hud.png'));
    });
  });
}
