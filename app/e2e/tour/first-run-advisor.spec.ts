// A new player's advisor at both desktop sizes. Each shot keeps the live recommendation and its ring together.
import { test, expect } from '../fixtures';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';
import { setMapSeed } from '../mapSeed';
import { coreFixture } from '../../src/test/coreFixture';
import { captureOrdersFixture } from '../../src/test/captureOrdersFixture';
import { endPlanning } from '../turnActions';

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`first run with advisor ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });
  test('welcome, build, move, research and end turn', async ({ page }) => {
    // The laptop size runs on the tech tree (the default view); the large size keeps the era cards.
    const onTree = size.name === '1000x600';
    await page.addInitScript((view) => { try { localStorage.setItem('legatum.research-view.v1', view); } catch { /* blocked */ } }, onTree ? 'tree' : 'era');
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
    const intersects = (a: { x: number; y: number; width: number; height: number }, b: { x: number; y: number; width: number; height: number }) =>
      a.x < b.x + b.width && a.x + a.width > b.x && a.y < b.y + b.height && a.y + a.height > b.y;
    let tileRadius = 24;
    const capture = async (name: string) => {
      await expect(card).toBeVisible();
      await page.mouse.move(5, size.height / 2);
      await shot(page, size, name);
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
      const ringBox = await ring.count() ? await ring.boundingBox() : null;
      if (ringBox) {
        // The ring's glow pulses a few pixels past its box; a 2px touch is not cover.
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
      for (const target of await page.locator('dialog[open] .btn.primary, dialog[open] .era-card-title').all()) {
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
    // Step 2 picks the first technology; a plan of two or three adds one + Queue step for each of the others.
    await expect(card).toContainText(/Step 2 of [234](?!\d)/);
    await expect(ring).toBeVisible();
    await capture('05-research-card-ring');
    if (onTree) {
      // The ring surrounds the recommended technology's node in the tree; clicking it researches it.
      const name = /^Click (.+)\.$/.exec((await card.locator('.advisor-step strong').textContent()) ?? '')?.[1];
      expect(name, 'the advisor names the technology').toBeTruthy();
      const node = tech.locator('.tree-node', { has: page.locator('.tn-name', { hasText: new RegExp(`^${name}$`) }) });
      const nodeBox = (await node.boundingBox())!, techRing = (await ring.boundingBox())!;
      expect(techRing.x <= nodeBox.x && techRing.x + techRing.width >= nodeBox.x + nodeBox.width
        && techRing.y <= nodeBox.y && techRing.y + techRing.height >= nodeBox.y + nodeBox.height, 'the ring surrounds the tree node').toBe(true);
      await node.click();
    } else await tech.getByRole('button', { name: 'Research now' }).first().click();
    // The queue lesson comes first and rings another technology in the open panel.
    await expect(card).toHaveAttribute('data-advisor-id', 'researchQueue');
    await expect(card.locator('.advisor-copy p')).toHaveText('Queued technologies keep research moving. For a locked technology, review its missing prerequisites before choosing Queue all in order.');
    await expect(ring).toBeVisible();
    await card.getByRole('button', { name: 'Got it' }).click();
    // A plan of several technologies then rings + Queue on each of the others, one step at a time.
    for (let i = 0; i < 3 && (await card.getAttribute('data-advisor-id')) === 'research'; i++) {
      const next = /\+ Queue on (.+?), or/.exec((await card.locator('.advisor-step strong').textContent()) ?? '')?.[1];
      expect(next, 'the advisor names the technology to queue').toBeTruthy();
      await expect(ring).toBeVisible();
      await tech.getByRole('button', { name: onTree ? `Queue ${next}` : `Add ${next} to the queue`, exact: true }).click();
      await expect(card).not.toContainText(`+ Queue on ${next}`);
    }
    // With the lesson acknowledged and the plan queued, the advisor rings Close.
    await expect(card).toHaveAttribute('data-advisor-id', 'closeResearch');
    await expect(ring).toBeVisible();
    const close = (await tech.getByRole('button', { name: 'Close research' }).boundingBox())!;
    const closeRing = (await ring.boundingBox())!;
    expect(closeRing.x <= close.x && closeRing.x + closeRing.width >= close.x + close.width, 'the ring surrounds Close').toBe(true);
    await capture('05b-close-research-ring');
    await page.keyboard.press('Escape');
    await expect(tech).toBeHidden();
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));

    // The first Hard unit move teaches the right-click command and its exact destination.
    let move = false;
    for (let i = 0; i < 12; i++) {
      await expect(card).toBeVisible();
      if (/^Move with your /.test((await card.locator('h3').textContent()) ?? '')) { move = true; break; }
      if ((await card.getAttribute('data-advisor-id')) === 'endTurn') break;
      await card.getByRole('button', { name: 'Not now' }).click();
    }
    expect(move, 'Hard should recommend a unit move in this opening').toBe(true);
    const unitId = Number((await card.getAttribute('data-advisor-id'))!.split(':')[1]);
    await expect(ring).toBeVisible();
    await capture('06-unit-ring');
    await page.evaluate((id) => { const s = (window as unknown as GameWindow).legatum.getState(); s.select({ kind: 'unit', id }, true); }, unitId);
    await expect(card).toContainText('Step 2 of 2');
    await expect(ring).toBeVisible();
    await capture('07-move-destination-ring');
    const destination = (await ring.boundingBox())!;
    await page.mouse.click(destination.x + destination.width / 2, destination.y + destination.height / 2, { button: 'right' });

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
      if (await page.locator('.moment-card').isVisible() || await page.getByTestId('peace-talks').isVisible()) await page.keyboard.press('Escape');
      else if (await page.getByRole('button', { name: 'Close report' }).isVisible()) {
        await page.getByRole('button', { name: 'Close report' }).click();
        break;
      }
      await page.waitForTimeout(400);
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
    await expect(card).toContainText('Your garrison cannot take orders or shoot until Peace with Switzerland or their elimination.');
    await expect(card).toContainText('Make Peace with Switzerland in Diplomacy to free your garrison.');
    const diplomacy = page.locator('.game .panel.vp .rivals-foot button');
    const ring = page.getByTestId('advisor-ring');
    await expect(diplomacy).toBeVisible();
    await expect(ring).toBeVisible();
    const target = (await diplomacy.boundingBox())!, outline = (await ring.boundingBox())!;
    expect(outline.x).toBeLessThan(target.x);
    expect(outline.y).toBeLessThan(target.y);
    expect(outline.x + outline.width).toBeGreaterThan(target.x + target.width);
    expect(outline.y + outline.height).toBeGreaterThan(target.y + target.height);
    const cardBox = (await card.boundingBox())!, turn = (await page.locator('.seatbar .cta').boundingBox())!;
    expect(cardBox.x + cardBox.width <= turn.x || cardBox.x >= turn.x + turn.width
      || cardBox.y + cardBox.height <= turn.y || cardBox.y >= turn.y + turn.height).toBe(true);
    await shot(page, SIZES.find((size) => size.name === '1000x600')!, '09-locked-garrison-ring');
  });
});
