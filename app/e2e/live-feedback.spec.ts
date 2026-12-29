import { expect, test } from './fixtures';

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
  // Turned on in setup: listening from the start. The card tucks under the pill, above the capital and its units.
  await feedback(true, true);
  await expect(pill).toHaveAttribute('data-status', 'listening');
  await expect.poll(apart).toBe(true);
  if (width === 1440) expect((await advisor.boundingBox())!.y).toBeLessThan(120);
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/advisor-${width}.png` });
  // Turned on from the menu: the question comes first.
  await feedback(true, false);
  await expect(pill).toHaveAttribute('data-status', 'consent');
  await expect.poll(apart).toBe(true);
  if (process.env.FEEDBACK_SHOTS) await page.screenshot({ path: `${process.env.FEEDBACK_SHOTS}/consent-${width}.png` });
});
