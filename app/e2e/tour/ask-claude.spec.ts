// A typed question answered by Claude, with the server stubbed. Needs a build made with the same address:
//   LEGATUM_ASK_URL=https://ask.example LEGATUM_RELAY_URL=http://127.0.0.1:8787 scripts/build-web.sh
//   LEGATUM_ASK_URL=https://ask.example npx playwright test e2e/tour/ask-claude.spec.ts
import { test, testWithFailingRequests, expect } from '../fixtures';
import { coreFixture } from '../../src/test/coreFixture';
import { improvementCity } from '../../src/test/improvementsFixture';
import { dismissCelebrations, loadFixture } from './helpers';

const url = process.env.LEGATUM_ASK_URL;
for (const [width, height] of [[1000, 600], [1440, 900], [390, 664], [320, 568]]) test.describe('Claude at ' + width, () => {
  test.skip(!url, 'the build has no questions server');
  const phone = width < 700;
  test.use({ viewport: { width, height }, hasTouch: phone, isMobile: phone });
  test('asks first, then answers and points at the place', async ({ page }) => {
    test.setTimeout(150_000);
    let asked = 0, reply = () => {};
    const seen = new Promise<void>((r) => { reply = r; });
    await page.route(url + '/**', async (route) => {
      asked++;
      await seen;
      await route.fulfill({ headers: { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Headers': '*' }, json: {
        answer: 'Walls take the hits before a city’s health does, and attacks without Siege do half damage to them. Research Mathematics first, then your land units can equip Siege.',
        show: 'siege', next: ['capture', 'iron'] } });
    });
    await loadFixture(page, coreFixture(improvementCity()), 12);
    await dismissCelebrations(page);
    if (phone) {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-ask').click();
    } else await page.keyboard.press('Control+k');
    const bar = page.locator('dialog.command-bar'), input = bar.getByRole('combobox');
    const shot = (name: string) => page.screenshot({ path: `test-results/claude-${name}-${width}.png` });
    await input.fill('why do my attacks on walls do so little?');
    await shot('typed');
    // The longest question leaves room for what is sent.
    await input.fill('why do my attacks on walls do so little when I have more soldiers than they do, better technology, higher ground and a general who says that this should have worked by now, at least twice?');
    await input.press('Enter');
    await expect(bar.getByRole('status')).toContainText('Anthropic');
    expect(await bar.getByRole('status').evaluate((e) => e.scrollHeight - e.clientHeight)).toBeLessThanOrEqual(1);
    await shot('consent');
    await input.press('Enter');
    expect(asked).toBe(0);
    await bar.getByRole('option', { name: 'Yes, turn on and ask' }).click();
    await expect(bar.getByRole('status')).toContainText('Thinking');
    await shot('thinking');
    reply();
    await expect(bar.getByRole('status')).toContainText('Answered by Claude');
    await shot('answer');
    // A follow-up: the first answer stays, and the newest is in view.
    await input.fill('and what if I can’t?');
    await expect(bar.getByRole('status')).toContainText('Research Mathematics first');
    await shot('follow-typed');
    await input.press('Enter');
    await expect(bar.locator('.command-past h3')).toHaveCount(1);
    await expect(bar.getByText('Answered by Claude')).toHaveCount(2);
    await expect(bar.getByRole('heading', { name: 'and what if I can’t?' })).toBeInViewport({ ratio: 1 });
    await shot('follow');
    const box = (await bar.boundingBox())!;
    expect(box.y + box.height).toBeLessThanOrEqual(height);
    await bar.getByRole('option', { name: 'Show me in Research' }).click();
    await expect(page.getByTestId('advisor-ring')).toBeVisible();
  });

  test('“what are munitions for?” starts a chat', async ({ page }) => {
    test.setTimeout(150_000);
    let sent = '';
    await page.route(url + '/**', async (route) => {
      sent = route.request().postData() ?? '';
      await route.fulfill({ headers: { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Headers': '*' }, json: {
        answer: 'Build a Munitions Works in a city.', show: null, next: [] } });
    });
    await page.addInitScript(() => localStorage.setItem('legatum.askClaude', 'chat'));
    const game = improvementCity();
    Object.assign(game.setup, { industry: true, rule_experiments: { ...game.setup.rule_experiments, industry: true } });
    await loadFixture(page, coreFixture(game), 12);
    await dismissCelebrations(page);
    if (phone) {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-ask').click();
    } else await page.keyboard.press('Control+k');
    const bar = page.locator('dialog.command-bar'), input = bar.getByRole('combobox'), status = bar.getByRole('status');
    await input.fill('what are munitions for?');
    await expect(bar.getByRole('option').first()).toContainText('Munitions');
    await page.screenshot({ path: `test-results/claude-munitions-typed-${width}.png` });
    await input.press('Enter');
    await expect(status).toContainText('each cost 10 Munitions');
    expect(sent).toBe('');
    await page.screenshot({ path: `test-results/claude-munitions-${width}.png` });
    await input.fill('how do I get them?');
    await input.press('Enter');
    await expect(status).toContainText('Build a Munitions Works in a city.');
    expect(sent).toContain('Player: what are munitions for?');
    await expect(bar.getByRole('heading', { name: 'how do I get them?' })).toBeInViewport({ ratio: 1 });
    await page.screenshot({ path: `test-results/claude-munitions-follow-${width}.png` });
  });

  testWithFailingRequests('says why there is no answer, with the written one if it is close', async ({ page }) => {
    test.setTimeout(150_000);
    let error: object = { error: 'answer', why: 'too long' };
    await page.route(url + '/**', (route) => route.fulfill({ status: 502, json: error,
      headers: { 'Access-Control-Allow-Origin': '*', 'Access-Control-Allow-Headers': '*' } }));
    await page.addInitScript(() => localStorage.setItem('legatum.askClaude', 'chat'));
    await loadFixture(page, coreFixture(improvementCity()), 12);
    await dismissCelebrations(page);
    if (phone) {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-ask').click();
    } else await page.keyboard.press('Control+k');
    const bar = page.locator('dialog.command-bar'), input = bar.getByRole('combobox'), status = bar.getByRole('status');
    const ask = async (name: string, text: string, says: RegExp) => {
      await input.fill(text);
      await input.press('Enter');
      await expect(status).toContainText(says);
      await page.screenshot({ path: `test-results/claude-${name}-${width}.png` });
      // The reason is read first: it is in the window, and nothing is cut off sideways.
      const box = (await status.locator('> div').last().locator('p').first().boundingBox())!;
      expect(box.y).toBeGreaterThanOrEqual(0);
      expect(box.y + box.height).toBeLessThanOrEqual(height);
      expect(await status.evaluate((e) => e.scrollWidth - e.clientWidth)).toBeLessThanOrEqual(0);
    };
    await ask('trouble-written', 'what units are good for attacking cities?', /failed a check.*Siege/s);
    await ask('trouble-no-match', 'zzzzzz', /failed a check/);
    error = { error: 'today', retry_after: 80_000 };
    await ask('trouble-today', 'which units are good for attacking cities', /Ask again in 23 hours.*What units are good.*Siege/s);
  });

  test('Settings says what is sent, and a no in another tab stops this one', async ({ page, context }) => {
    test.setTimeout(150_000);
    let asked = 0;
    await context.route(url + '/**', (route) => { asked++; return route.abort(); });
    await loadFixture(page, coreFixture(improvementCity()), 12);
    await dismissCelebrations(page);
    if (phone) {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-settings').click();
    } else {
      await page.keyboard.press('Control+k');
      await page.locator('dialog.command-bar').getByRole('combobox').fill('claude');
      await page.keyboard.press('Enter');
    }
    const control = phone ? page.getByRole('switch', { name: /Let Claude/ }) : page.getByRole('checkbox', { name: /Let Claude/ });
    await control.scrollIntoViewIfNeeded();
    await expect(page.getByText('including city names, units and Gold')).toBeVisible();
    await control.click();
    await page.screenshot({ path: `test-results/claude-settings-${width}.png` });
    await expect.poll(() => page.evaluate(() => localStorage.getItem('legatum.askClaude'))).toBe('chat');
    const other = await context.newPage();
    await other.goto('/');
    await other.evaluate(() => localStorage.setItem('legatum.askClaude', 'off'));
    await other.close();
    await expect(control).not.toBeChecked();
    await page.keyboard.press('Escape');
    if (phone) {
      await page.getByTestId('menu-medallion').click();
      await page.getByTestId('menu-ask').click();
    } else await page.keyboard.press('Control+k');
    const bar = page.locator('dialog.command-bar');
    await bar.getByRole('combobox').fill('how do my units heal?');
    await bar.getByRole('combobox').press('Enter');
    await expect(bar.getByRole('status')).toContainText('Leave the unit alone');
    expect(asked).toBe(0);
  });
});
