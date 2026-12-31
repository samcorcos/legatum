import { expect, test } from './fixtures';

type Store = typeof import('../src/store').useGame;
type MapWindow = { legatum: Store; legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } };

// The advisor's card and the Live game feedback pill share the top of the map: the card must never cover the
// recording state or Pause, nor the taller question asked before the mic starts.
for (const [width, height] of [[1000, 600], [1440, 900]]) test(`the advisor keeps clear of the live feedback pill at ${width}x${height}`, async ({ page }) => {
  await page.addInitScript(() => {
    (window as unknown as { SpeechRecognition: unknown }).SpeechRecognition = class { onstart?: () => void; start() { setTimeout(() => this.onstart?.(), 0); } stop() {} abort() {} };
  });
  await page.setViewportSize({ width, height });
  await page.goto('/');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await page.getByRole('button', { name: /^Start game/ }).click();
  const advisor = page.getByTestId('advisor');
  const pill = page.getByTestId('live-feedback-pill');
  await expect(advisor).toBeVisible();
  const feedback = (on: boolean, consented: boolean) => page.evaluate(([liveFeedbackEnabled, liveFeedbackConsented]) =>
    (window as unknown as { legatum: typeof import('../src/store').useGame }).legatum.setState({ liveFeedbackEnabled, liveFeedbackConsented }), [on, consented]);
  const apart = () => page.evaluate(() => {
    const [a, b] = ['advisor', 'live-feedback-pill'].map((id) => document.querySelector(`[data-testid="${id}"]`)!.getBoundingClientRect());
    return a.top >= b.bottom || a.bottom <= b.top || a.left >= b.right || a.right <= b.left;
  });
  // Turned on in setup: listening from the start.
  await feedback(true, true);
  await expect(pill).toHaveAttribute('data-status', 'listening');
  await expect.poll(apart).toBe(true);
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/advisor-${width}.png` });
  // Turned on from the menu: the question comes first.
  await feedback(true, false);
  await expect(pill).toHaveAttribute('data-status', 'consent');
  await expect.poll(apart).toBe(true);
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/consent-${width}.png` });
  // He speaks from the bottom right, far from the pill. With the selected unit standing there his card goes to the top,
  // and has to make room for the pill.
  await expect(advisor).toHaveClass(/beside/);
  await advisor.getByRole('button', { name: /^Continue/ }).click();
  await page.evaluate(() => {
    const s = (window as unknown as MapWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'unit', id: v.units.find((u) => u.owner === v.me)!.id });
  });
  await feedback(false, false);
  await expect(pill).toHaveCount(0);
  // Drag the map to bring the unit there, as a player would: after a drag it no longer moves by itself to show the selection.
  const drag = () => page.evaluate(() => {
    const w = window as unknown as MapWindow, s = w.legatum.getState(), v = s.views![s.seat]!, map = document.querySelector('[data-game-map]')!, box = map.getBoundingClientRect();
    const p = w.legatumMap.toScreen(v.units.find((u) => u.id === (s.selection as { id: number }).id)!.pos);
    const by = { x: innerWidth - 110 - box.x - p.x, y: innerHeight - 190 - box.y - p.y };
    // From a spot of open map that leaves the whole drag inside the window.
    for (let x = 20; x < innerWidth; x += 20) for (let y = 60; y < innerHeight; y += 20) {
      if (x + by.x > 0 && x + by.x < innerWidth && y + by.y > 0 && y + by.y < innerHeight && document.elementFromPoint(x, y) === map) return { x, y, by };
    }
    throw new Error('no open map to drag from');
  });
  await expect(async () => {
    const { x, y, by } = await drag();
    if (Math.hypot(by.x, by.y) < 30) return;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + by.x, y + by.y, { steps: 8 });
    // Held still first, so the map does not drift on after the release.
    await page.waitForTimeout(200);
    await page.mouse.up();
    const left = (await drag()).by;
    expect(Math.hypot(left.x, left.y)).toBeLessThan(30);
  }).toPass({ timeout: 10_000 });
  const cardTop = async () => Math.round((await advisor.boundingBox())?.y ?? Infinity);
  await expect.poll(cardTop).toBe(76);
  for (const [consented, status] of [[true, 'listening'], [false, 'consent']] as const) {
    await feedback(true, consented);
    await expect(pill).toHaveAttribute('data-status', status);
    const { y, height } = (await pill.boundingBox())!;
    // Close under it, not merely clear of it.
    await expect.poll(cardTop).toBe(Math.round(y + height + 8));
    if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/under-${status}-${width}.png` });
  }
});
