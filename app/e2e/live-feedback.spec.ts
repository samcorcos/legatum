import { expect, test } from './devServer';
import { flatMap, skipPeopleIntro } from './fixtures';
import { setMapSeed } from './mapSeed';

test.use({ accountsURL: 'https://account.invalid' });

test.beforeEach(async ({ page }) => {
  test.setTimeout(120_000);
  await page.addInitScript(flatMap);
  await page.addInitScript(skipPeopleIntro);
  await page.addInitScript(() => {
    localStorage.setItem('legatum.account.v1', JSON.stringify({
      token: 'test', account: { id: 'me', email: 'player@example.invalid', liveFeedbackAllowed: true },
    }));
    (window as unknown as { SpeechRecognition: unknown }).SpeechRecognition = class {
      onstart?: () => void;
      start() { setTimeout(() => this.onstart?.(), 0); }
      stop() {}
      abort() {}
    };
  });
  await page.route('https://account.invalid/**', route => route.fulfill({ json: { saves: [], revision: 1 } }));
});

for (const [width, height] of [[1000, 600], [1440, 900]]) test(`an ordinary account has no voice controls at ${width}x${height}`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await page.route('**/v1/account', route => route.fulfill({ json: { account: { id: 'me', liveFeedbackAllowed: false } } }));
  await page.goto('/');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  await expect(page.getByText('Live game feedback')).toHaveCount(0);
  await page.getByLabel('Map seed').scrollIntoViewIfNeeded();
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/ordinary-${width}.png` });
  await page.getByRole('button', { name: /^Start game/ }).click();
  await expect(page.getByTestId('turn-number')).toHaveText('1');
  await page.getByRole('button', { name: 'Menu', exact: true }).click();
  await expect(page.locator('#game-menu')).toBeVisible();
  await expect(page.getByTestId('menu-live-feedback')).toHaveCount(0);
  await expect(page.getByTestId('live-feedback-pill')).toHaveCount(0);
});

type Store = typeof import('../src/store').useGame;
type MapWindow = { legatum: Store; legatumMap: { toScreen(h: { q: number; r: number }): { x: number; y: number } } };

// The advisor's card and the Live game feedback pill share the top of the map: the card must never cover the
// recording state or Pause, nor the taller question asked before the mic starts.
for (const [width, height] of [[1000, 600], [1440, 900]]) test(`the advisor keeps clear of the live feedback pill at ${width}x${height}`, async ({ page }) => {
  await page.route('**/v1/account', route => route.fulfill({ json: { account: { id: 'me', liveFeedbackAllowed: true } } }));
  await page.setViewportSize({ width, height });
  await page.goto('/');
  await page.getByRole('button', { name: /^Single Player/ }).click();
  await setMapSeed(page, '424242');
  const feedbackSwitch = page.getByRole('radiogroup', { name: 'Live game feedback' });
  await expect(feedbackSwitch.getByRole('radio', { name: /^Off/ })).toBeChecked();
  await feedbackSwitch.getByRole('radio', { name: /^On/ }).click();
  await page.getByTestId('live-feedback-note').scrollIntoViewIfNeeded();
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/approved-${width}.png` });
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
  await expect(pill).toHaveAttribute('data-status', 'listening');
  await expect.poll(apart).toBe(true);
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/advisor-${width}.png` });
  // Turned on from the menu: the question comes first.
  await feedback(true, false);
  await expect(pill).toHaveAttribute('data-status', 'consent');
  await expect.poll(apart).toBe(true);
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/consent-${width}.png` });
  // Where there is room he speaks from the bottom right, far from the pill. With the selected city standing there his card
  // goes to the top, and has to make room for the pill.
  await advisor.getByRole('button', { name: /^Continue/ }).click();
  await page.evaluate(() => {
    const s = (window as unknown as MapWindow).legatum.getState(), v = s.views![s.seat]!;
    s.select({ kind: 'city', id: v.cities.find((c) => c.owner === v.me)!.id });
  });
  await feedback(false, false);
  await expect(pill).toHaveCount(0);
  // Drag the map to bring the city there, as a player would. The press stops the map's own move to show the selection, so
  // the distance is measured after it.
  const away = () => page.evaluate(() => {
    const w = window as unknown as MapWindow, s = w.legatum.getState(), v = s.views![s.seat]!, box = document.querySelector('[data-game-map]')!.getBoundingClientRect();
    const p = w.legatumMap.toScreen(v.cities.find((c) => c.owner === v.me)!.pos);
    return { x: innerWidth - 110 - box.x - p.x, y: innerHeight - 190 - box.y - p.y };
  });
  const guess = await away();
  // Open map, with room for the whole drag inside the window.
  const from = await page.evaluate((by) => {
    const map = document.querySelector('[data-game-map]')!, inside = (x: number, y: number) => x > 40 && x < innerWidth - 40 && y > 40 && y < innerHeight - 40;
    for (let x = 60; x < innerWidth; x += 20) for (let y = 60; y < innerHeight; y += 20) {
      if (inside(x, y) && inside(x + by.x, y + by.y) && document.elementFromPoint(x, y) === map) return { x, y };
    }
    throw new Error('no open map to drag from');
  }, guess);
  await page.mouse.move(from.x, from.y);
  await page.mouse.down();
  const by = await away();
  await page.mouse.move(from.x + by.x, from.y + by.y, { steps: 8 });
  // Held still first, so the map does not drift on after the release.
  await page.waitForTimeout(200);
  await page.mouse.up();
  const left = await away();
  expect(Math.hypot(left.x, left.y)).toBeLessThan(30);
  // His card stays where his bubble stood while that is clear. After a look at Research it is placed afresh, at the top.
  await page.keyboard.press('t');
  await expect(page.locator('dialog.tech-modal[open]')).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(page.locator('dialog.tech-modal[open]')).toHaveCount(0);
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
