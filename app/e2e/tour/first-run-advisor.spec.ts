// A new player's advisor at both desktop sizes. Each shot keeps the live recommendation and its ring together.
import { openSaveFile } from '../autosave';
import type { Locator, Page } from '@playwright/test';
import { test, expect } from '../fixtures';
import { SIZES, aim, hexPoint, loadFixture, parkMouse, shot, type GameWindow } from './helpers';
import { setMapSeed } from '../mapSeed';
import { coreFixture } from '../../src/test/coreFixture';
import { diplomacyState } from '../../src/test/diplomacyFixture';
import { refreshVision, spawnUnit } from '../../src/test/fixtureEngine';
import { captureOrdersFixture } from '../../src/test/captureOrdersFixture';
import { chooseMission, endPlanning } from '../turnActions';

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`first run with advisor ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  const intersects = (a: { x: number; y: number; width: number; height: number }, b: { x: number; y: number; width: number; height: number }) =>
    a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;
  test('a Settle forecast covers the advisor ring without losing the Scout', async ({ page }) => {
    const game = diplomacyState(3, { strangers: true });
    game.units = game.units.filter((u) => u.owner !== 0);
    const scout = spawnUnit(game, 0, 'Scout', { q: 9, r: 8 }, false);
    game.cities[0].producing = { kind: 'Building', building: 'Granary' };
    game.players[0].research = 'Currency';
    refreshVision(game);
    await loadFixture(page, coreFixture(game), game.turn, true);
    await page.evaluate((pos) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      s.select(null);
      s.jumpTo(pos);
    }, scout.pos);
    const advisor = page.getByTestId('advisor'), ring = page.locator('.advisor-ring.map-target');
    await expect(advisor).toHaveAttribute('data-advisor-id', `unit:${scout.id}`);
    await expect(ring).toBeVisible();
    await page.getByRole('radio', { name: 'Settle', exact: true }).click();
    // The card opens to the right of the site, over the Scout two tiles east.
    const site = page.locator('.settlement-card');
    await aim(page, { q: scout.pos.q - 2, r: scout.pos.r }, site);
    await shot(page, size, '06-settle-over-ring');
    const box = (await site.boundingBox())!, mark = (await ring.boundingBox())!;
    expect(intersects(box, mark), 'the forecast overlaps the ring').toBe(true);
    // Both layers ignore pointer events, so hit testing cannot tell which paints on top.
    const layer = (el: Element) => Number(getComputedStyle(el).zIndex);
    expect(await site.evaluate(layer)).toBeGreaterThan(await ring.evaluate(layer));
    await parkMouse(page);
    await expect(site).toBeHidden();
    await expect(ring).toBeVisible();
    const at = await hexPoint(page, scout.pos), after = (await ring.boundingBox())!;
    expect(Math.abs(after.x + after.width / 2 - at.x)).toBeLessThan(1);
    expect(Math.abs(after.y + after.height / 2 - at.y)).toBeLessThan(1);
  });
  test.describe('on a touch screen', () => {
    test.use({ hasTouch: true });
    test('tapping the ringed Scout leaves the next step and its ring in view', async ({ page }) => {
      test.setTimeout(120_000);
      const game = diplomacyState(3, { strangers: true });
      game.units = game.units.filter((u) => u.owner !== 0);
      const scout = spawnUnit(game, 0, 'Scout', { q: 9, r: 8 }, false);
      const other = spawnUnit(game, 0, 'Archer', { q: 9, r: 9 }, false);
      game.cities[0].producing = { kind: 'Building', building: 'Granary' };
      game.players[0].research = 'Currency';
      refreshVision(game);
      await loadFixture(page, coreFixture(game), game.turn, true);
      await page.evaluate((pos) => {
        const s = (window as unknown as GameWindow).legatum.getState();
        s.select(null);
        s.jumpTo(pos);
      }, scout.pos);
      const advisor = page.getByTestId('advisor'), ring = page.getByTestId('advisor-ring');
      // On touch two lessons come first.
      for (const lesson of ['report', 'howToWin']) {
        await expect(advisor).toHaveAttribute('data-advisor-id', lesson);
        await advisor.getByRole('button', { name: /^(Got it|Not now)/ }).click();
      }
      await expect(advisor).toHaveAttribute('data-advisor-id', `unit:${scout.id}`);
      await expect(advisor).toContainText('Tap your Scout.');
      await expect(ring).toBeVisible();
      const at = await hexPoint(page, scout.pos);
      await page.touchscreen.tap(at.x, at.y);
      await expect(advisor).toContainText('Step 2 of 2');
      await page.waitForTimeout(700);
      await expect(page.locator('.map-touch-card')).toHaveCount(0);
      await expect(advisor).toBeVisible();
      await expect(ring).toBeVisible();
      await shot(page, size, '07-touch-scout-step-2');
      // Tapped again, to read its tile; and another unit than the one he asks for.
      const card = page.locator('.map-touch-card');
      await page.touchscreen.tap(at.x, at.y);
      await expect(card).toBeVisible();
      await page.keyboard.press('Escape');
      await expect(card).toHaveCount(0);
      await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
      await expect(advisor).toContainText('Tap your Scout.');
      const warrior = await hexPoint(page, other.pos);
      await page.touchscreen.tap(warrior.x, warrior.y);
      await expect.poll(() => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().selection)).toEqual({ kind: 'unit', id: other.id });
      await expect(card).toBeVisible();
    });
  });

  test('welcome, build, move, research and end turn', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    const stage = page.locator('dialog[data-testid="faction-stage"][open]');
    await stage.getByRole('option', { name: /Athens/ }).click();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    const card = page.getByTestId('advisor');
    const ring = page.getByTestId('advisor-ring');
    let tileRadius = 24;
    const capture = async (name: string) => {
      await expect(card).toBeVisible();
      const dialogBefore = await page.locator('dialog[open]').count();
      await page.mouse.move(5, size.height / 2);
      await shot(page, size, name);
      // Auto-advance may open Research during capture; its new placement is checked by the next capture.
      if (await page.locator('dialog[open]').count() !== dialogBefore) return;
      const cta = await page.locator('.seatbar .cta').boundingBox();
      const box = await card.boundingBox();
      if (!box) return;
      if (cta) expect(intersects(box, cta), 'the advisor never covers the turn button').toBe(false);
      // The advisor scrolls a cut-off target into view after a moment: wait until the ring's placement (its inline
      // position, not its pulse) has settled, then measure it.
      const placed = () => ring.evaluate((el) => `${(el as HTMLElement).style.left},${(el as HTMLElement).style.top}`);
      if (await ring.count()) for (let i = 0, last = await placed(); i < 10; i++) {
        await page.waitForTimeout(100);
        const now = await placed();
        if (now === last) break;
        last = now;
      }
      // Measure the ring at the widest point of its pulse, not at whatever moment the test arrives (#4937).
      const ringBox = await ring.count() ? await ring.evaluate((el) => {
        const pulse = el.getAnimations();
        for (const a of pulse) { a.pause(); a.currentTime = Number(a.effect!.getComputedTiming().duration) / 2; }
        const { x, y, width, height } = el.getBoundingClientRect();
        for (const a of pulse) a.play();
        return { x, y, width, height };
      }) : null;
      if (ringBox) {
        // A 2px touch is not cover.
        const inner = { x: ringBox.x + 2, y: ringBox.y + 2, width: ringBox.width - 4, height: ringBox.height - 4 };
        expect(intersects(box, inner), 'the advisor never covers its ring').toBe(false);
        if (await ring.evaluate((el) => el.classList.contains('map-target'))) tileRadius = ringBox.width / 2;
      }
      const selected = await page.evaluate(() => {
        const s = (window as unknown as GameWindow).legatum.getState(), v = s.views?.[s.seat];
        const entity = s.selection?.kind === 'city' ? v?.cities.find((c) => c.id === s.selection?.id)
          : s.selection?.kind === 'unit' ? v?.units.find((u) => u.id === s.selection?.id) : null;
        if (!entity) return null;
        const p = (window as unknown as GameWindow).legatumMap.toScreen(entity.pos);
        const map = document.querySelector('[data-game-map]')!.getBoundingClientRect();
        return { x: map.left + p.x, y: map.top + p.y };
      });
      if (selected) expect(intersects(box, { x: selected.x - tileRadius, y: selected.y - tileRadius, width: 2 * tileRadius, height: 2 * tileRadius }),
        'the advisor never covers the selected tile').toBe(false);
      for (const target of await page.locator('dialog[open] .btn.primary, dialog[open] .tree-node.selected .tn-head').all()) {
        const r = await target.boundingBox();
        if (r) expect(intersects(box, r), 'the advisor never covers a dialog primary or technology name').toBe(false);
      }
    };
    await expect(card).toHaveAttribute('data-advisor-id', 'welcome');
    await expect(card.getByRole('button', { name: /Continue/ })).toContainText('Return');
    await expect(page.locator('.seatbar .cta .kbd')).toHaveCount(0);
    await capture('01-welcome');
    await card.getByRole('button', { name: /^Continue/ }).click();
    await expect(card).toHaveAttribute('data-advisor-id', /^city:/);
    // On some layouts the capital is already selected on turn 1, so the card may open on its second step.
    await expect(ring).toBeVisible();
    const buildStepShown = await card.getByText('Step 2 of 2').isVisible().catch(() => false);
    await capture('02-build-first-ring');
    const cityId = Number((await card.getAttribute('data-advisor-id'))!.split(':')[1]);
    await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.select({ kind: 'city', id }, true); }, cityId);
    await expect(page.locator('.city-panel')).toBeVisible();
    await expect(card).toContainText('Step 2 of 2');
    await expect(ring).toBeVisible();
    // The whole ringed row is in view, its Buy button included.
    await expect.poll(() => page.evaluate(() => document.querySelector('[data-testid="advisor-ring"]')!.getBoundingClientRect().bottom <= document.querySelector('.city-panel')!.getBoundingClientRect().bottom)).toBe(true);
    if (!buildStepShown) await capture('03-build-button-ring');
    const buildInstruction = (await card.locator('.advisor-step strong').textContent())!;
    const buildName = /Build on (.+)\./.exec(buildInstruction)?.[1];
    expect(buildName).toBeTruthy();
    await page.locator('.city-panel').getByRole('button', { name: `Build ${buildName}`, exact: true }).click();

    // Choosing a build moves the game to its next decision; on this seed that opens Research, and the advisor follows.
    const tech = page.locator('dialog.tech-modal[open]');
    // The panel opens a moment after the click: give it that moment before taking the ring-on-Research branch.
    if (!(await tech.waitFor({ state: 'visible', timeout: 3_000 }).then(() => true, () => false))) {
      await expect(card).toHaveAttribute('data-advisor-id', 'research');
      await expect(ring).toBeVisible();
      await capture('04-research-ring');
      await page.keyboard.press('t');
    }
    await expect(tech).toBeVisible();
    await expect(card).toHaveAttribute('data-advisor-id', 'research');
    await expect(card).toContainText('Step 2 of 2');
    await expect(ring).toBeVisible();
    await capture('05-research-card-ring');
    // The ring is on the advised card itself: one click places the order.
    const name = /^Click (.+)\.$/.exec((await card.locator('.advisor-step strong').textContent()) ?? '')?.[1];
    expect(name, 'the advisor names the technology').toBeTruthy();
    const technology = (label: string) => tech.locator('.tree-node').filter({ has: page.getByText(label, { exact: true }) });
    const expectRingAround = async (target: Locator) => {
      await expect.poll(async () => {
        const box = await target.boundingBox(), outline = await ring.boundingBox();
        return !!box && !!outline && outline.x <= box.x && outline.y <= box.y
          && outline.x + outline.width >= box.x + box.width && outline.y + outline.height >= box.y + box.height;
      }, { message: 'the advisor ring surrounds the recommended control' }).toBe(true);
    };
    const node = technology(name!);
    await expectRingAround(node);
    await node.click();
    await expect(node).toHaveAttribute('data-state', 'researching');
    // The queue lesson comes first and rings another technology in the open panel.
    await expect(card).toHaveAttribute('data-advisor-id', 'researchQueue');
    await expect(card.locator('.advisor-copy p')).toHaveText('Queued technologies keep research moving. Clicking a later technology sets your path there; Shift+click or + adds to your queue.');
    const instruction = await card.locator('.advisor-step strong').textContent();
    const next = /^Click \+ on (.+) to queue it next\.$/.exec(instruction ?? '')?.[1];
    expect(next, 'the queue lesson names the next technology').toBeTruthy();
    const nextNode = technology(next!);
    // The ring sits on the card's + (shown while ringed), so the plain click the advisor asks for queues it.
    const add = tech.locator('.tree-node-wrap').filter({ has: page.getByText(next!, { exact: true }) }).getByTestId('tree-add-queue');
    await expectRingAround(add);
    // Shown and clickable before any hover: Playwright's visibility check alone accepts an opacity-zero control.
    await expect.poll(() => add.evaluate((el) => { const s = getComputedStyle(el); return `${s.opacity} ${s.pointerEvents}`; })).toBe('1 auto');
    await add.click();
    await expect(tech.getByTestId('tree-order-badge')).toHaveCount(2);
    await expect(node.getByTestId('tree-order-badge')).toHaveText('1');
    await expect(nextNode.getByTestId('tree-order-badge')).toHaveText('2');
    // After adding a technology, the advisor rings Close.
    await expect(card).toHaveAttribute('data-advisor-id', 'closeResearch');
    await expect(ring).toBeVisible();
    await expectRingAround(tech.getByRole('button', { name: 'Close research' }));
    await capture('05b-close-research-ring');
    await page.keyboard.press('Escape');
    await expect(tech).toBeHidden();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));

    // The first unit move in the AI's plan teaches the right-click command and its exact destination.
    let move = false;
    for (let i = 0; i < 12; i++) {
      await expect(card).toBeVisible();
      if (/^Move with your /.test((await card.locator('h3').textContent()) ?? '')) { move = true; break; }
      if ((await card.getAttribute('data-advisor-id')) === 'endTurn') break;
      await card.getByRole('button', { name: 'Not now' }).click();
    }
    expect(move, 'the AI should recommend a unit move in this opening').toBe(true);
    const unitId = Number((await card.getAttribute('data-advisor-id'))!.split(':')[1]);
    await expect(ring).toBeVisible();
    await capture('06-unit-ring');
    await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.select({ kind: 'unit', id }, true); }, unitId);
    // The opening Scout's move comes before the river lesson, even when the Scout starts on a river tile.
    await expect(card.getByRole('heading', { name: 'Move with your Scout' })).toBeVisible();
    await expect(card).toHaveAttribute('data-advisor-id', `unit:${unitId}`);
    await expect(card).toContainText('Step 2 of 2');
    await expect(ring).toBeVisible();
    await capture('07-move-destination-ring');
    const destination = (await ring.boundingBox())!;
    await page.mouse.click(destination.x + destination.width / 2, destination.y + destination.height / 2, { button: 'right' });
    await expect.poll(() => page.evaluate((id) => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].some((order, i) => (order.type === 'MoveUnit' || order.type === 'MoveUnitPath')
        && order.unit === id && !s.errors[s.seat]?.some((error) => error.index === i));
    }, unitId), { message: 'the opening Scout has an accepted move order' }).toBe(true);
    // Auto-advance may change selection; revisit the ordered Scout while its river is still in view.
    await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.select({ kind: 'unit', id }, true); }, unitId);
    await expect(card).toHaveAttribute('data-advisor-id', 'rivers');
    await capture('07b-rivers-after-scout-move');
    await card.getByRole('button', { name: 'Got it' }).click();

    // Other units can be ordered without more tour shots; then the advisor points at End turn.
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      s.editOrders((orders) => [...orders, ...v.units.filter((u) => u.owner === v.me && !orders.some((o) => 'unit' in o && o.unit === u.id))
        .map((u) => ({ type: 'SkipUnit' as const, unit: u.id }))]);
      s.select(null);
    });
    await expect(card).toHaveAttribute('data-advisor-id', 'endTurn');
    await expect(ring).toBeVisible();
    await capture('08-end-turn-ring');
  });
});

test.describe('locked garrison lesson 1000x600', () => {
  test.use({ viewport: { width: 1000, height: 600 } });

  test('points to Diplomacy without covering End turn', async ({ page }) => {
    const { state } = captureOrdersFixture();
    await loadFixture(page, coreFixture(state), 1, true);
    await endPlanning(page);
    await expect(page.getByTestId('turn-number')).toHaveText('2');
    for (let i = 0; i < 8; i++) {
      // Switzerland's peace offer opens as its own takeover: Decide later (Esc) leaves the War, and the lock, in place.
      // The Losses card owns no key (Esc never closes it) and the advisor waits behind it: close it with its ×.
      if (await page.getByTestId('losses-card').isVisible()) await page.getByRole('button', { name: 'Dismiss losses' }).click();
      else if (await page.locator('.moment-card:not(.losses-card)').isVisible() || await page.getByTestId('peace-talks').isVisible()) await page.keyboard.press('Escape');
      else if (await page.getByRole('button', { name: 'Close report' }).isVisible()) {
        await page.getByRole('button', { name: 'Close report' }).click();
        break;
      }
      await page.waitForTimeout(400);
    }
    // The Losses card waits for the turn's fights to finish playing (your team's play one at a time, #2097): wait for
    // the playback to end, then close the card if it came up after the loop.
    await expect.poll(() => page.evaluate(() => {
      const anim = (window as unknown as GameWindow).legatum.getState().anim;
      if (!anim) return true;
      const total = Math.max(anim.duration, anim.plan?.total ?? 0);
      return (anim.offset ?? 0) + (performance.now() - anim.start) * Math.max(0.25, anim.rate ?? 1) >= total;
    }), { timeout: 20000 }).toBe(true);
    // Then either the Losses card or the advisor comes up (the turn's story waits for the fights too): close what stands
    // in front of the advisor.
    for (let i = 0; i < 4; i++) {
      const losses = page.getByTestId('losses-card'), story = page.locator('.moment-card:not(.losses-card)');
      await expect(losses.or(story).or(page.getByTestId('advisor')).first()).toBeVisible();
      if (await losses.isVisible()) await page.getByRole('button', { name: 'Dismiss losses' }).click();
      else if (await story.isVisible()) await page.keyboard.press('Escape');
      else break;
    }
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    const card = page.locator('[data-testid="advisor"][data-advisor-id="garrisonLock"]');
    // Decisions waiting for an answer (the peace offer, the city under attack) come first; Not now sets each aside.
    const advisor = page.getByTestId('advisor');
    for (let i = 0; i < 6; i++) {
      await expect(advisor).toBeVisible();
      if (!/^answer:/.test((await advisor.getAttribute('data-advisor-id')) ?? '')) break;
      const id = await advisor.getAttribute('data-advisor-id');
      await advisor.getByRole('button', { name: 'Not now' }).click();
      await expect(advisor).not.toHaveAttribute('data-advisor-id', id!);
    }
    await expect(card).toBeVisible();
    await expect(card).toContainText('it isn’t yours until Peace with Switzerland gives it to you');
    // With Rivals closed, the Advisor says to open it and points at the control that reveals Diplomacy.
    await expect(card).toContainText('Open Rivals, then offer Peace to Switzerland in Diplomacy and choose who keeps ');
    const rivals = page.getByTestId('leader-ribbon-toggle');
    const ring = page.getByTestId('advisor-ring');
    await expect(rivals).toBeVisible();
    await expect(rivals).toHaveAttribute('aria-expanded', 'false');
    await expect(ring).toBeVisible();
    await expect.poll(async () => {
      const target = await rivals.boundingBox(), outline = await ring.boundingBox();
      return !!target && !!outline && outline.x < target.x && outline.y < target.y
        && outline.x + outline.width > target.x + target.width
        && outline.y + outline.height > target.y + target.height;
    }, { message: 'the Advisor ring surrounds the closed Rivals toggle' }).toBe(true);
    const cardBox = (await card.boundingBox())!, turn = (await page.locator('.seatbar .cta').boundingBox())!;
    expect(cardBox.x + cardBox.width <= turn.x || cardBox.x >= turn.x + turn.width
      || cardBox.y + cardBox.height <= turn.y || cardBox.y >= turn.y + turn.height).toBe(true);
    await shot(page, SIZES.find((size) => size.name === '1000x600')!, '09-locked-garrison-ring');
  });
});

// Under 960 px wide the side panels stand over much of the map (#2481).
for (const size of [{ width: 720, height: 600 }, { width: 760, height: 600 }, { width: 860, height: 600 }]) test.describe(`first run in a narrow window ${size.width}x${size.height}`, () => {
  test.use({ viewport: size });
  const openBuild = async (page: Page) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^Single Player/ }).click();
    await setMapSeed(page, '424242');
    await page.getByRole('button', { name: /^Seat 1 faction:/ }).click();
    await page.locator('dialog[data-testid="faction-stage"][open]').getByRole('option', { name: /Athens/ }).click();
    await page.keyboard.press('Escape');
    await page.getByRole('button', { name: /^Start game/ }).click();
    await expect(page.getByTestId('turn-number')).toHaveText('1', { timeout: 60_000 });
    const card = page.getByTestId('advisor');
    await card.getByRole('button', { name: /^Continue/ }).click();
    await expect(card).toHaveAttribute('data-advisor-id', /^city:/);
    const city = Number((await card.getAttribute('data-advisor-id'))!.split(':')[1]);
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'city', id }, true), city);
    await expect(page.locator('.city-panel')).toBeVisible();
    // The list scrolls its build into view once, after any space for the strip has been reserved.
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    return card;
  };
  if (size.width === 720) test('a click reaches the highlighted build inside the shortened dock', async ({ page }) => {
    const card = await openBuild(page);
    const build = page.locator('.city-panel').getByRole('button', { name: 'Build Granary', exact: true });
    await expect(build).toBeInViewport({ ratio: 1 });
    await build.click();
    await expect(card).not.toHaveAttribute('data-advisor-id', /^city:/);
  });
  if (size.width === 720) test('the first Ask lesson leaves its button usable', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({
      enabled: true, seen: [], practice: { endTurn: 3 },
    })));
    const card = await openBuild(page);
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat];
      const city = v.cities.find((c) => c.owner === v.me)!.id;
      s.editOrders((orders) => [...orders, { type: 'SetProduction', city, item: { kind: 'Building', building: 'Granary' } },
        { type: 'SetResearch', tech: v.research.available[0].tech },
        ...v.units.filter((u) => u.owner === v.me).map((u) => ({ type: 'SkipUnit' as const, unit: u.id }))]);
      s.select(null);
    });
    await expect(card).toHaveAttribute('data-advisor-id', 'commandBar');
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
    const ask = page.locator('.menu > .ask-top');
    const button = (await ask.boundingBox())!;
    expect(button.y + button.height).toBeLessThanOrEqual((await card.boundingBox())!.y);
    await ask.click();
    const input = page.getByTestId('advisor-talk').getByRole('combobox');
    await expect(input).toBeFocused();
    await page.keyboard.press('Escape');
    await expect(input).toBeHidden();
    await expect(card).toBeHidden();
  });
  test('a tile the advisor names is never left under a side panel', async ({ page }) => {
    const card = await openBuild(page), tileRing = page.locator('[data-testid="advisor-ring"].map-target');
    const skip = card.getByRole('button', { name: 'Not now' });
    if (await card.getByRole('button', { name: 'Why?' }).isVisible()) {
      await card.getByRole('button', { name: 'Why?' }).focus();
      await page.keyboard.press('Tab');
      await expect(skip).toBeFocused();
      await page.keyboard.press('Enter');
    } else await skip.click();
    await expect(page.getByTestId('turn-number')).toHaveText('1');
    await expect(card).toHaveAttribute('data-advisor-id', /^unit:/);
    await expect(card).toContainText('Step 1 of 2');
    await expect(tileRing, 'the unit to click is marked').toBeVisible();
    const unit = Number((await card.getAttribute('data-advisor-id'))!.split(':')[1]);
    await page.evaluate((id) => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id }, true), unit);
    await expect(card).toContainText('Step 2 of 2');
    await expect(tileRing, 'the tile to move to is marked').toBeVisible();
  });
});

// Late in a game the race sidebar's rival portraits reach the middle of a narrow window (#2504).
for (const size of [{ width: 720, height: 600 }, { width: 800, height: 600 }, { width: 820, height: 1180 }]) test(`late in a game at ${size.width}x${size.height} the advisor uses the free side of the map`, async ({ page }) => {
  await page.setViewportSize(size);
  await openSaveFile(page, 'sidebar-mid-t117.current.legatum.gz', { waitTurn: 117, timeout: 60_000, hints: true, seenHints: ['welcome'] });
  // The small windows with nothing selected; the tablet with a city open, which leaves room on the right.
  await page.evaluate((tablet) => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select(tablet ? { kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id } : null, true);
  }, size.width === 820);
  if (size.width === 820) await expect(page.locator('.city-panel')).toBeVisible();
  await expect(page.getByTestId('advisor')).toBeVisible();
  // Placement holds during a pan and for 400 ms afterwards, and is then chosen and drawn. That takes a few frames, however slow they are:
  // 6 are 100 ms at 60 a second. A single clear frame can precede a collision.
  const samples = await page.evaluate(async () => {
    const map = (window as unknown as { legatumMap: { camera: { x: number; y: number; zoom: number } } }).legatumMap;
    const positions = new Set<string>(), covered = new Set<string>();
    let camera = '', rest = 0, frames = 0, start = 0;
    for (;;) {
      const now = await new Promise<number>((resolve) => requestAnimationFrame(resolve));
      const { x, y, zoom } = map.camera;
      if (camera !== [x, y, zoom].join()) {
        camera = [x, y, zoom].join();
        rest = now;
        frames = 0;
        start = 0;
        positions.clear();
        covered.clear();
      }
      if (now - rest < 400 || ++frames < 6 || now - rest < 500) continue;
      // His bubble grows a little as it appears: that is not a move.
      if (document.querySelector('.advisor-card')!.getAnimations().length) continue;
      start ||= now;
      const c = document.querySelector('.advisor-card')!.getBoundingClientRect();
      positions.add([c.x, c.y].join());
      for (const q of ['.leader-ribbon', '.sidebar-goal', '.turn-action-dock', '.minimap', '.city-panel']) {
        const r = document.querySelector(`.game ${q}`)?.getBoundingClientRect();
        if (r && r.width > 0 && c.left < r.right && c.right > r.left && c.top < r.bottom && c.bottom > r.top) covered.add(q);
      }
      if (now - start >= 1000) return { positions: [...positions], covered: [...covered] };
    }
  });
  expect(samples.covered).toEqual([]);
  expect(samples.positions).toHaveLength(1);
  if (size.width !== 720) return;
  // High in the smallest window the card keeps the centre: only one low enough to reach the turn button makes way (#2535).
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me)!.id }, true);
  });
  await expect.poll(() => page.evaluate(() => {
    const c = document.querySelector('.advisor-card')!.getBoundingClientRect(), dock = document.querySelector('.game .turn-action-dock')!.getBoundingClientRect();
    return document.querySelector('.advisor-card.dock-foot') !== null || c.bottom < dock.top && Math.round(c.left + c.width / 2) === innerWidth / 2;
  }), { message: 'the card stays centred above the turn button' }).toBe(true);
  // A tall card about a unit in the middle of the smallest window, with another unit's panel open, never covers that unit.
  const card = page.getByTestId('advisor');
  for (let i = 0; i < 6 && !/^(unit|promotion):/.test((await card.getAttribute('data-advisor-id')) ?? ''); i++) {
    const id = await card.getAttribute('data-advisor-id');
    await card.getByRole('button', { name: /^(Not now|Got it)/ }).click();
    await expect(card).not.toHaveAttribute('data-advisor-id', id!);
  }
  const about = (await card.getAttribute('data-advisor-id'))!, unit = Number(about.split(':')[1]);
  await page.evaluate((id) => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me && u.id !== id)!.id });
    s.jumpTo(v.units.find((u) => u.id === id)!.pos);
  }, unit);
  await expect(card).toHaveAttribute('data-advisor-id', about);
  await expect(card).toContainText(/Step 1 of 2\s*Click your/);
  await expect(page.locator('[data-testid="advisor-ring"].map-target'), 'the unit to click is marked').toBeVisible();
  await page.waitForTimeout(1000);
  await expect(page.locator('[data-testid="advisor-ring"].map-target'), 'and stays marked').toBeVisible();
});

/** The card first stands clear and moves once the map stops, so judge its place only after it has kept still. */
const keptStill = (card: Locator) => card.evaluate((el) => new Promise<void>((done) => {
  let last = '', since = performance.now();
  const look = () => {
    const r = el.getBoundingClientRect(), now = [r.x, r.y, r.width, r.height].join();
    if (now !== last) { last = now; since = performance.now(); }
    if (performance.now() - since > 2500) done(); else requestAnimationFrame(look);
  };
  look();
}));

// A slow computer moves the map after the card has chosen its place, which could leave it over the panel for good.
test('on a slow computer the turn-117 advisor does not stay over the city panel', async ({ page, browserName }) => {
  test.skip(browserName !== 'chromium', 'slowing the browser needs CDP (Chromium only)');
  test.setTimeout(120_000);
  await page.setViewportSize({ width: 720, height: 600 });
  await openSaveFile(page, 'sidebar-mid-t117.current.legatum.gz', { waitTurn: 117, timeout: 60_000, hints: true, seenHints: ['welcome'] });
  const card = page.getByTestId('advisor');
  const pick = (kind: 'unit' | 'city') => page.evaluate((kind) => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind, id: (kind === 'unit' ? v.units : v.cities).find((u) => u.owner === v.me)!.id }, true);
  }, kind);
  const covered = () => card.evaluate((el) => {
    const r = el.getBoundingClientRect();
    return [...document.querySelectorAll('.unit-panel, .city-panel, .minimap')].filter((e) => {
      const b = e.getBoundingClientRect();
      return b.width && b.height && r.left < b.right && r.right > b.left && r.top < b.bottom && r.bottom > b.top;
    }).map((e) => e.className);
  });
  await pick('unit');
  await expect(card.getByRole('button', { name: 'Why?' })).toBeVisible();
  const cdp = await page.context().newCDPSession(page);
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 10 });
  await pick('city');
  await expect(page.locator('.city-panel')).toBeVisible();
  await keptStill(card);
  await cdp.send('Emulation.setCPUThrottlingRate', { rate: 1 });
  await expect(card).toHaveAttribute('data-advisor-id', 'report');
  expect(await covered()).toEqual([]);
});

// The Victory race stays in view beside an open panel (#4260): the card moves to a free place, over a city's banner if it must.
for (const width of [1000, 1025, 1200]) test(`the turn-117 advisor keeps clear of the race and the open panel at ${width}x600`, async ({ page }) => {
  test.setTimeout(120_000);
  await page.setViewportSize({ width, height: 600 });
  await openSaveFile(page, 'sidebar-mid-t117.current.legatum.gz', { waitTurn: 117, timeout: 60_000, hints: true, seenHints: ['welcome'] });
  const card = page.getByTestId('advisor');
  for (const kind of ['unit', 'city'] as const) {
    await page.evaluate((kind) => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
      s.select({ kind, id: (kind === 'unit' ? v.units : v.cities).find((u) => u.owner === v.me)!.id }, true);
    }, kind);
    await expect(page.locator(`.${kind}-panel`)).toBeVisible();
    await expect(card).toHaveAttribute('data-advisor-id', 'report');
    await expect(card).toBeVisible();
    await expect(page.locator('.game .leader-ribbon')).toBeVisible();
    await keptStill(card);
    expect(await card.evaluate((el) => {
      const r = el.getBoundingClientRect();
      return [...document.querySelectorAll('.unit-panel, .city-panel, .leader-ribbon, .sidebar-goal, .minimap, .turn-action-dock')].filter((e) => {
        const b = e.getBoundingClientRect();
        return b.width && b.height && r.left < b.right && r.right > b.left && r.top < b.bottom && r.bottom > b.top;
      }).map((e) => e.className);
    }), kind).toEqual([]);
  }
});

test('the turn-117 advisor leaves the selection and race clear when its step fits the dock', async ({ page }) => {
  await page.setViewportSize({ width: 720, height: 600 });
  await openSaveFile(page, 'sidebar-mid-t117.current.legatum.gz', { waitTurn: 117, timeout: 60_000, hints: true, seenHints: ['welcome'] });
  const card = page.getByTestId('advisor'), why = card.getByRole('button', { name: 'Why?' });
  for (const [width, height] of [[720, 600], [800, 600], [860, 600], [900, 600], [960, 600], [720, 900]]) {
    await page.setViewportSize({ width, height });
    // The map takes its new size a frame later. Placed before that, the city lands beside the gap.
    await expect.poll(() => page.evaluate(() => document.querySelector('[data-game-map]')!.clientWidth === innerWidth && document.querySelector('[data-game-map]')!.clientHeight === innerHeight)).toBe(true);
    for (const kind of ['unit', 'city', null] as const) {
      await page.evaluate((kind) => {
        const w = window as unknown as GameWindow & { legatumMap: { camera: { x: number; y: number; zoom: number }; redraw(): void } };
        const s = w.legatum.getState(), v = s.views![s.seat]!;
        // Leave a city in the gap between Missions and the turn buttons. On clear map
        // the full explanation can fit there, so there is no Why? button to expand.
        if (kind) {
          const map = w.legatumMap, p = map.toScreen(v.cities.find((c) => c.owner === v.me)!.pos);
          map.camera.x += (p.x - (innerWidth - 210)) / map.camera.zoom;
          map.camera.y += (p.y - 320) / map.camera.zoom;
          map.redraw();
        }
        const units = kind === 'unit' ? v.units : v.cities;
        s.select(kind ? { kind, id: units.find((u) => u.owner === v.me)!.id } : null);
      }, kind);
      await expect(card).toHaveAttribute('data-advisor-id', 'report');
      if (!kind) {
        await expect(why).toHaveCount(0);
        await expect(card.getByText('The Turn report lists battles, discoveries and failed orders.')).toBeVisible();
        continue;
      }
      await expect(page.locator('.' + kind + '-panel')).toBeVisible();
      // At 900 and 960 his bubble can fit beside him, with every word in it; otherwise (e.g. when the selected unit sits
      // where the bubble would stand) he takes the strip. At 720x900 the whole card can fit on the clear map, moved sideways
      // off the panel (#5235). Narrower and short, only the strip does.
      const tall = height === 900;
      if (width >= 900) await expect(card).toHaveClass(/dock-foot|beside/);
      else if (tall) await expect(why.or(card.getByText('The Turn report lists battles, discoveries and failed orders.'))).toBeVisible();
      else await expect(why).toBeVisible();
      await expect(card.locator('.advisor-step')).toContainText('Press L to open the Turn report.');
      await page.waitForTimeout(400);
      const sample = () => card.evaluate((el) => {
        const r = el.getBoundingClientRect();
        const covered = [...document.querySelectorAll('.unit-panel, .city-panel, .leader-ribbon, .sidebar-goal, .minimap, .turn-action-dock')]
          .filter((e) => {
            const b = e.getBoundingClientRect();
            return b.width && b.height && r.left < b.right && r.right > b.left && r.top < b.bottom && r.bottom > b.top;
          }).map((e) => e.className);
        return { x: r.x, y: r.y, h: r.height, strip: el.classList.contains('dock-foot'), beside: el.classList.contains('beside'), covered, id: el.getAttribute('data-advisor-id') };
      });
      // After the window changed size he looks for his place again.
      await expect.poll(async () => (await sample()).covered).toEqual([]);
      const first = await sample();
      if (!first.strip && (tall || width >= 900 && first.beside)) {
        // Whole, inside the window, and clear of the selected tile.
        expect(await page.evaluate(() => {
          const w = window as unknown as GameWindow & { legatumMap: { toScreen(h: unknown): { x: number; y: number } } };
          const s = w.legatum.getState(), v = s.views![s.seat]!, { kind, id } = s.selection as { kind: string; id: number };
          const pos = (kind === 'unit' ? v.units : v.cities).find((e) => e.id === id)!.pos, at = w.legatumMap.toScreen(pos);
          // The tile's radius: neighbours' centres are √3 radii apart.
          const next = w.legatumMap.toScreen({ q: pos.q + 1, r: pos.r }), radius = Math.hypot(next.x - at.x, next.y - at.y) / Math.sqrt(3);
          const map = document.querySelector('[data-game-map]')!.getBoundingClientRect(), x = map.left + at.x, y = map.top + at.y;
          const r = document.querySelector('[data-testid="advisor"]')!.getBoundingClientRect();
          return { inWindow: r.left >= 0 && r.top >= 0 && r.right <= innerWidth && r.bottom <= innerHeight, radius: radius > 10,
            coversTile: r.left < x + radius && r.right > x - radius && r.top < y + radius && r.bottom > y - radius };
        })).toEqual({ inWindow: true, radius: true, coversTile: false });
        await expect(card.getByText('The Turn report lists battles, discoveries and failed orders.')).toBeVisible();
        continue;
      }
      await expect(why).toBeVisible();
      expect(first.strip).toBe(true);
      expect(first.h).toBeLessThanOrEqual(64);
      if (kind === 'unit' && width <= 800 && height === 600) {
        for (let i = 0; i < 4; i++) {
          await page.waitForTimeout(250);
          expect(await sample()).toEqual(first);
        }
        await card.getByRole('button', { name: 'Got it' }).focus();
        await page.keyboard.press('Shift+Tab');
        await expect(why).toBeFocused();
        for (const expanded of ['true', 'false']) {
          await page.keyboard.press('Enter');
          await expect(why).toHaveAttribute('aria-expanded', expanded);
          await expect(why).toBeFocused();
        }
        await page.keyboard.press('Tab');
        await expect(card.getByRole('button', { name: 'Got it' })).toBeFocused();
        await expect(page.getByTestId('turn-number')).toHaveText('117');
      }
    }
  }
  // The next lesson is too long to dock. Keep its full text and its race target.
  await page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me)!.id }, true);
  });
  // Clear map can leave room for the full card here, which has no Why? button.
  await expect(card).toHaveAttribute('data-advisor-id', 'report');
  await card.getByRole('button', { name: 'Got it' }).press('Enter');
  await expect(card).toHaveAttribute('data-advisor-id', 'howToWin');
  await expect(card.locator('h3')).toBeVisible();
  await expect(why).toHaveCount(0);
  await expect(page.getByTestId('advisor-ring')).toBeVisible();
  await expect(page.getByTestId('turn-number')).toHaveText('117');
});

async function openPromotion(page: Page, width: number) {
  await page.setViewportSize({ width, height: 600 });
  await openSaveFile(page, 'sidebar-mid-t117.current.legatum.gz', {
    waitTurn: 117, hints: true, seenHints: ['welcome', 'report', 'howToWin'],
  });
  // At 900 the full card fits until choosing a mission brings Ready anyway back to the turn dock.
  if (width === 900) await chooseMission(page);
  await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select({ kind: 'unit', id: 82 }, true));
  const card = page.getByTestId('advisor'), picker = page.getByTestId('veteran-promotion-picker');
  await expect(card).toHaveAttribute('data-advisor-control', 'promote');
  await expect(card).toHaveClass(/dock-foot/);
  await expect(page.getByTestId('advisor-ring')).toBeVisible();
  // Before the reveal only the names fit. Check the effects too, above the scroll hint.
  await expect(picker).toBeInViewport({ ratio: 1 });
  return card;
}

for (const width of [720, 900]) test(`the dock shows the whole promotion and leaves later scrolling alone at ${width}`, async ({ page }) => {
  const card = await openPromotion(page, width);
  const body = page.locator('.unit-panel-body');
  await body.evaluate((el) => { el.scrollTop = 0; });
  await page.waitForTimeout(700);
  expect(await body.evaluate((el) => el.scrollTop)).toBe(0);
  await expect(card).toHaveClass(/dock-foot/);
  const why = card.getByRole('button', { name: 'Why?' });
  await why.click();
  await expect(card).not.toHaveClass(/dock-foot/);
  await why.click();
  await expect(card).toHaveClass(/dock-foot/);
});

for (const choice of [0, 1]) test(`expanded Why? leaves promotion ${choice + 1} clickable at 720x600`, async ({ page }) => {
  const card = await openPromotion(page, 720);
  const why = card.getByRole('button', { name: 'Why?' });
  await why.click();
  await expect(card).not.toHaveClass(/dock-foot/);
  // Even a trial locator click scrolls the picker and changes the geometry. Measure both before acting.
  await page.waitForTimeout(600);
  const buttons = await card.evaluate((el) => {
    const c = el.getBoundingClientRect();
    const clear = (node: Element) => {
      const r = node.getBoundingClientRect();
      return r.width > 0 && r.height > 0 && (r.right <= c.left || r.left >= c.right || r.bottom <= c.top || r.top >= c.bottom);
    };
    return [...document.querySelectorAll('.promote-choice')].map((button) => {
      const r = button.getBoundingClientRect(), x = r.x + r.width / 2, y = r.y + r.height / 2;
      return { x, y, perk: button.getAttribute('data-testid')!.slice('promote-choice-'.length),
        clear: clear(button) && clear(button.querySelector('small')!) && clear(document.querySelector('.turn-action-dock')!),
        hit: button.contains(document.elementFromPoint(x, y)) };
    });
  });
  expect(buttons).toHaveLength(2);
  for (const button of buttons) expect(button).toMatchObject({ clear: true, hit: true });
  const { x, y, perk } = buttons[choice];
  await page.mouse.click(x, y);
  await expect.poll(() => page.evaluate(() => {
    const s = (window as unknown as GameWindow).legatum.getState();
    return s.orders[s.seat].find((o) => o.type === 'PromoteUnit' && o.unit === 82);
  })).toMatchObject({ perk });
});

test.describe('on a touch screen at 961x600', () => {
  test.use({ hasTouch: true, viewport: { width: 961, height: 600 } });
  test('the advisor card holds its place during a map drag even when it overlaps a panel', async ({ page }) => {
    await openSaveFile(page, 'sidebar-mid-t117.current.legatum.gz', { waitTurn: 117, timeout: 60_000, hints: true, seenHints: ['welcome', 'report', 'howToWin'] });
    await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState(), v = s.views![s.seat]!;
      s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me)!.id });
    });
    await expect(page.locator('.unit-panel')).toBeVisible();
    const card = page.getByTestId('advisor');
    await expect(card).toHaveAttribute('data-advisor-id', 'alpinePasses');
    await expect(card).toBeVisible();
    await keptStill(card);
    const camBefore = await page.evaluate(() => ({ ...(window as unknown as { legatumMap: { camera: { x: number; y: number } } }).legatumMap.camera }));
    const places = new Set<string>();
    // Start on open map space right of the card so the drag pans the map instead of pressing the card.
    const startX = 720, startY = 350;
    await page.mouse.move(startX, startY);
    await page.mouse.down();
    for (let i = 1; i <= 40; i++) {
      await page.mouse.move(startX - i * 3, startY - i * 1.5);
      await page.waitForTimeout(30);
      places.add(JSON.stringify(await card.boundingBox()));
    }
    await page.mouse.up();
    const camAfter = await page.evaluate(() => ({ ...(window as unknown as { legatumMap: { camera: { x: number; y: number } } }).legatumMap.camera }));
    expect(Math.hypot(camAfter.x - camBefore.x, camAfter.y - camBefore.y), 'the drag moved the map').toBeGreaterThan(20);
    expect(places.size, 'the card keeps its place while the map pans').toBeLessThanOrEqual(3);
  });
});
