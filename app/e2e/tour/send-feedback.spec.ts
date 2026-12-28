// Send feedback, with the server stubbed. Needs a build made with the same address:
//   LEGATUM_FEEDBACK_URL=https://feedback.example LEGATUM_RELAY_URL=http://127.0.0.1:8787 scripts/build-web.sh
//   LEGATUM_FEEDBACK_URL=https://feedback.example npx playwright test e2e/tour/send-feedback.spec.ts
import { test, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { dismissCelebrations, loadFixture } from './helpers';

const url = process.env.LEGATUM_FEEDBACK_URL;
for (const [width, height] of [[1000, 600], [1440, 900], [390, 664], [320, 568]]) test.describe('feedback at ' + width, () => {
  test.skip(!url, 'the build has no feedback server');
  const phone = width < 700;
  test.use({ viewport: { width, height }, hasTouch: phone, isMobile: phone });
  test('is written, posted and followed', async ({ page }) => {
    test.setTimeout(150_000);
    let lost = true;
    await page.route(url + '/**', (route) => route.fulfill({ status: 201, headers: { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Headers': '*' }, body: lost ? 'cut off' : '{"number":42}' }));
    await loadFixture(page, coreFixture(improvementCity()), 12);
    await dismissCelebrations(page);
    const shot = (name: string) => page.screenshot({ path: `test-results/feedback-${name}-${width}.png` });
    if (phone) {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-feedback').scrollIntoViewIfNeeded();
      await shot('menu');
      await page.getByTestId('menu-feedback').click();
    } else {
      await page.keyboard.press('Control+k');
      await page.locator('dialog.command-bar').getByRole('combobox').fill('feedback');
      await shot('bar');
      await page.getByRole('option', { name: /Send feedback/ }).click();
    }
    const form = page.getByTestId(phone ? 'feedback-page' : 'feedback-dialog');
    await form.getByRole('textbox').fill('It would help to see which city is closest to starving before I end the turn. I lost two population in Bern without noticing.');
    await expect.poll(() => form.evaluate((e) => e.getAnimations({ subtree: true }).filter((a) => a.playState === 'running').length)).toBe(0);
    await shot('written');
    // The warning and the button are both on screen, uncovered, without scrolling.
    for (const target of [form.getByText('This will be public.'), form.getByRole('button', { name: 'Post publicly' })]) await expect(target).toBeInViewport({ ratio: 1 });
    await form.getByRole('button', { name: 'Post publicly' }).click();
    // The answer was unreadable, so the player checks before posting again.
    await expect(form.getByRole('link', { name: 'See posted feedback' })).toBeInViewport({ ratio: 1 });
    await expect(form.getByRole('button', { name: 'Post publicly' })).toBeInViewport({ ratio: 1 });
    await shot('unsure');
    lost = false;
    await form.getByRole('button', { name: 'Post publicly' }).click();
    await expect(form.getByRole('link', { name: 'Open your issue' })).toHaveAttribute('target', '_blank');
    await shot('posted');
  });
});
