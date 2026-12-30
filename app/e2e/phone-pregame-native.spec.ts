// Before the map in the phone-native layer (docs/design/phone-native/02-spec.md, sections 13 and 14;
// issue 2085): the title's rows, Single Player setup on one screen, the faction pager, Multiplayer, the game room,
// Settings and How to Play as pages. Each screen fits the width, has at most one filled button, nothing under 12 px,
// and 16 px text fields. Set PREGAME_SHOTS=<folder> to keep a screenshot of every state.
import type { Page } from '@playwright/test';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { E2E_RELAY, test, testWithFailingRequests, expect } from './fixtures';
import type { GameWindow } from './tour/helpers';

const SIZES = [{ width: 390, height: 664 }, { width: 320, height: 568 }] as const;
const shots = process.env.PREGAME_SHOTS;
if (shots) mkdirSync(shots, { recursive: true });
const snap = async (page: Page, name: string) => { if (shots) await page.screenshot({ path: join(shots, `${name}-${page.viewportSize()!.width}.png`) }); };
const store = (page: Page) => page.evaluate(() => (window as unknown as GameWindow).legatum.getState().screen);

/** Ink-filled actions on screen (a selected segment of a two-way control is a choice, not an action). */
const filled = (page: Page) => page.evaluate(() => [...document.querySelectorAll('.m-go:not(.quiet), .m-btn.pri, .btn.primary')]
  .filter((el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden'; }).length);

/** Text set under 12 px, controls narrower than the screen spill, or the page scrolls sideways. */
async function fits(page: Page) {
  const bad = await page.evaluate(() => {
    const out: string[] = [];
    for (const el of document.querySelectorAll('.m-page *')) {
      const cs = getComputedStyle(el), b = el.getBoundingClientRect();
      if (!b.width || !b.height || cs.visibility === 'hidden' || el.closest('svg, .m-pager-art')) continue;
      const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent!.trim());
      if (own && parseFloat(cs.fontSize) < 12) out.push(`small text: ${el.className || el.tagName} ${cs.fontSize}`);
      // gate-allow: a CSS selector of this test, not app text
      if ((own || el.matches('button, input')) && (b.left < -1 || b.right > innerWidth + 1)) out.push(`spills: ${el.className || el.tagName}`);
    }
    if (document.documentElement.scrollWidth > innerWidth) out.push('page scrolls sideways');
    return out;
  });
  expect(bad).toEqual([]);
  expect(await filled(page)).toBeLessThanOrEqual(1);
}

/** The control is on top where it is drawn, so a tap reaches it. */
async function uncovered(page: Page, selector: string) {
  const ok = await page.locator(selector).first().evaluate((el) => {
    const r = el.getBoundingClientRect(), hit = document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
    return !!hit && (hit === el || el.contains(hit));
  });
  expect(ok).toBe(true);
}

test.describe.configure({ mode: 'parallel' });
for (const size of SIZES) test.describe(`phone before the map at ${size.width}×${size.height}`, () => {
  test.use({ viewport: size, hasTouch: true, isMobile: true });

  test('title, Single Player setup, the faction pager and Start take you into the game', async ({ page }) => {
    test.setTimeout(150_000);
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
    await page.goto('/?client=wasm');
    // The title keeps its design with the spec's changes: New game, Multiplayer, Load game and How to Play as rows in
    // today's order, no account button over the painting (sign-in is in Settings), Settings as the corner gear.
    const newGame = page.getByRole('button', { name: /^New game/ });
    await expect(newGame).toBeVisible();
    await expect(page.getByRole('button', { name: /^Multiplayer/ })).toBeVisible();
    await expect(page.getByRole('button', { name: 'How to Play' })).toBeVisible();
    await expect(page.getByRole('button', { name: 'Load game' })).toBeVisible();
    expect(await page.locator('.title-actions > button:visible').evaluateAll((els) => els.map((e) => e.firstChild?.textContent?.trim())))
      .toEqual(['New game', 'Multiplayer', 'Load game', 'How to Play']);
    await expect(page.getByTestId('title-account-btn')).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Settings' })).toBeVisible();
    await page.waitForTimeout(1200); // the menu rises in
    await snap(page, 'title');

    await newGame.tap();
    const setup = page.getByTestId('solo-setup');
    await expect(setup).toBeVisible();
    await expect(page.locator('.lobby-screen')).toHaveCount(0);
    await fits(page);
    // Start game is the one filled button, in the dock, at the foot — uncovered at scroll 0 and at full scroll.
    const go = page.getByTestId('setup-start');
    await expect(go).toHaveText(/^Start game/);
    expect((await go.boundingBox())!.y + 50).toBeGreaterThan(size.height * 0.8);
    await uncovered(page, '[data-testid="setup-start"]');
    // Every Game, AI level and Map option shows its meaning without being selected.
    const gameGroup = page.getByRole('radiogroup', { name: 'Game' });
    await expect(gameGroup.getByRole('radio', { name: /^Standard/ })).toContainText(/Play to \d+ VP/);
    await expect(gameGroup.getByRole('radio', { name: /^Blitz/ })).toContainText(/turns\. The highest score wins/);
    const aiGroup = page.getByTestId('setup-ai-level');
    await expect(aiGroup.getByRole('radio', { name: /^Easy/ })).toContainText('Timid. Misses some of its best moves.');
    await expect(aiGroup.getByRole('radio', { name: /^Normal/ })).toContainText('The standard AI.');
    await expect(aiGroup.getByRole('radio', { name: /^Hard/ })).toContainText('Plans ahead. No bonuses: it just decides better.');
    const mapGroup = page.getByRole('radiogroup', { name: 'Map size' });
    await expect(mapGroup.getByRole('radio', { name: /^Small/ })).toContainText('2–4 empires');
    await expect(mapGroup.getByRole('radio', { name: /^Standard/ })).toContainText('5–8 empires');
    await expect(mapGroup.getByRole('radio', { name: /^Large/ })).toContainText('8 empires');
    await expect(mapGroup).not.toContainText(/×/);
    // Empire card: painting sits above, name and identity sit on plain paper (not over the painting), >= 4.5:1 contrast, no ellipsis.
    const heroCheck = await setup.getByTestId('setup-hero').evaluate((card) => {
      const art = card.querySelector('.m-hero-art')!.getBoundingClientRect();
      const cap = card.querySelector('.m-hero-caption')!;
      const capRect = cap.getBoundingClientRect();
      const name = card.querySelector('.m-hero-name')!;
      const motto = card.querySelector('.m-hero-motto')!;
      const rgb = (s: string) => s.match(/\d+/g)!.slice(0, 3).map((v) => {
        const c = Number(v) / 255;
        return c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
      });
      const lum = (s: string) => { const [r, g, b] = rgb(s); return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!; };
      const ratio = (a: string, b: string) => { const la = lum(a), lb = lum(b); return (Math.max(la, lb) + 0.05) / (Math.min(la, lb) + 0.05); };
      const bg = getComputedStyle(cap).backgroundColor;
      return {
        belowArt: capRect.top >= art.bottom - 1,
        nameContrast: ratio(getComputedStyle(name).color, bg),
        mottoContrast: ratio(getComputedStyle(motto).color, bg),
        nameEllipsis: getComputedStyle(name).textOverflow === 'ellipsis' || name.scrollWidth > name.clientWidth + 1,
        mottoEllipsis: getComputedStyle(motto).textOverflow === 'ellipsis' || motto.scrollWidth > motto.clientWidth + 1,
      };
    });
    expect(heroCheck.belowArt).toBe(true);
    expect(heroCheck.nameContrast).toBeGreaterThanOrEqual(4.5);
    expect(heroCheck.mottoContrast).toBeGreaterThanOrEqual(4.5);
    expect(heroCheck.nameEllipsis).toBe(false);
    expect(heroCheck.mottoEllipsis).toBe(false);
    // Scroll to the foot and verify Start game stays uncovered.
    await setup.locator('.m-page-body').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await uncovered(page, '[data-testid="setup-start"]');
    await snap(page, 'setup-scrolled');
    await setup.locator('.m-page-body').evaluate((el) => { el.scrollTop = 0; });
    await snap(page, 'setup');
    // "Tap again to replace" is drawn in the accent: the state class must outweigh the base rule (it once lost).
    expect(await go.evaluate((el) => {
      const probe = document.createElement('i');
      probe.style.background = 'var(--accent)';
      el.closest('.m-page')!.append(probe);
      const accent = getComputedStyle(probe).backgroundColor;
      probe.remove();
      el.classList.add('armed');
      const drawn = getComputedStyle(el).backgroundColor;
      el.classList.remove('armed');
      return drawn === accent;
    })).toBe(true);

    // Opponents: stepper updates the summary row; tapping the summary row opens the Opponents page.
    const oppRow = page.getByTestId('setup-opponents');
    await expect(oppRow).toContainText('5 random peoples');
    await page.getByRole('button', { name: 'One more opponent' }).tap();
    await expect(oppRow).toContainText('6 random peoples');
    await page.getByRole('button', { name: 'One more opponent' }).tap();
    await expect(oppRow).toContainText('7 random peoples');
    await oppRow.tap();
    const oppPage = page.getByTestId('opponents-page');
    await expect(oppPage).toBeVisible();
    await expect(oppPage.getByTestId('opponent-row')).toHaveCount(7);
    await fits(page);
    await snap(page, 'opponents');

    // Picking an opponent opens the people roster, then tapping a tile opens the people card with "Choose".
    await oppPage.getByTestId('opponent-row').first().locator('.m-opp-pick').tap();
    const roster = page.getByTestId('people-roster');
    await expect(roster).toBeVisible();
    const tiles = roster.getByTestId('roster-tile');
    await expect(tiles).toHaveCount(14);
    await expect(tiles.first()).toHaveAttribute('data-faction', 'Random');
    await expect(tiles.first()).toHaveAttribute('aria-current', 'true');
    await fits(page);
    // All 14 tiles have >= 44 px targets and no mid-word breaks or truncation.
    const tileIssues = await tiles.evaluateAll((els) => els.flatMap((el) => {
      const r = el.getBoundingClientRect();
      const out: string[] = [];
      if (r.width < 44 || r.height < 44) out.push(`small tile ${el.getAttribute('data-faction')}`);
      const name = el.querySelector('.m-tile-name')!;
      const id = el.querySelector('.m-tile-id')!;
      if (name.scrollWidth > name.clientWidth + 1) out.push(`overflow name ${el.getAttribute('data-faction')}`);
      if (id.scrollWidth > id.clientWidth + 1) out.push(`overflow id ${el.getAttribute('data-faction')}`);
      return out;
    }));
    expect(tileIssues).toEqual([]);
    await snap(page, 'roster');

    // Scroll down in the roster, open Russia, press Back, and verify scroll position is restored.
    const rosterBody = roster.locator('.m-page-body');
    await rosterBody.evaluate((el) => { el.scrollTop = el.scrollHeight; });
    const savedScroll = await rosterBody.evaluate((el) => el.scrollTop);
    expect(savedScroll).toBeGreaterThan(0);
    await roster.locator('[data-testid="roster-tile"][data-faction="Russia"]').tap();
    const pager = page.getByTestId('faction-pager');
    await expect(pager).toBeVisible();
    await expect(pager).toHaveAccessibleName('Choose an opponent');
    // Only Back lies over the painting: a chip beside it covered a face on most cards.
    await expect(pager.locator('.m-pager-top > *')).toHaveCount(1);
    await expect(pager.getByTestId('pager-play')).toHaveText('Choose Russia');
    await expect(pager.getByRole('tablist')).toHaveCount(0);
    await pager.getByRole('button', { name: 'Back' }).tap();
    await expect(roster).toBeVisible();
    expect(await roster.locator('.m-page-body').evaluate((el, s) => Math.abs(el.scrollTop - s), savedScroll)).toBeLessThanOrEqual(4);

    // Pick Switzerland for Opponent 1: verify card rules, How to Play link, and Choose button.
    await roster.locator('[data-testid="roster-tile"][data-faction="Switzerland"]').scrollIntoViewIfNeeded();
    await roster.locator('[data-testid="roster-tile"][data-faction="Switzerland"]').tap();
    await expect(pager).toHaveAttribute('data-faction', 'Switzerland');
    await expect(pager.getByTestId('pager-play')).toHaveText('Choose Switzerland');
    await expect(pager.locator('h1')).toHaveText(/^Switzerland/);
    await expect(pager.locator('.m-pager-lines li')).toHaveCount(4);
    expect(await pager.textContent()).not.toMatch(/\(G\)|Esc|Return/);
    await fits(page);
    await uncovered(page, '[data-testid="pager-play"]');
    expect(await pager.locator('.m-pager-lines li > span').evaluateAll((els) => els.filter((e) => e.scrollHeight > e.clientHeight + 1 || getComputedStyle(e).webkitLineClamp !== 'none').length)).toBe(0);
    await snap(page, 'picker');
    // Full rules opens the peoples' chapter; Back goes back to the card.
    await pager.getByRole('button', { name: 'Full rules in How to Play' }).tap();
    const rules = page.getByTestId('guide-page');
    await expect(rules.locator('h1')).not.toHaveText('How to Play');
    await rules.getByRole('button', { name: 'Back' }).tap();
    await expect(rules).toHaveCount(0);
    await expect(pager).toHaveAttribute('data-faction', 'Switzerland');
    // Every people's card shows all its words above the button: nothing is left to scroll (India ran 16 px over at 320x568).
    for (let seen = new Set<string>(); ;) {
      const f = (await pager.getAttribute('data-faction'))!;
      if (seen.has(f)) break;
      seen.add(f);
      expect(await pager.locator('.m-pager-read').evaluate((el) => el.scrollHeight - el.clientHeight), `${f}'s card scrolls`).toBeLessThanOrEqual(0);
      await pager.getByRole('button', { name: 'Back' }).press('ArrowRight');
      await expect(pager).not.toHaveAttribute('data-faction', f);
    }
    await expect(pager).toHaveAttribute('data-faction', 'Switzerland');
    await pager.getByTestId('pager-play').tap();
    await expect(oppPage).toBeVisible();
    await expect(oppPage.getByTestId('opponent-row').first()).toContainText('Switzerland');

    // Teams on the Opponents page: lists your own empire first, adds team chips, and opens TeamSheet.
    await oppPage.getByTestId('setup-teams').tap();
    await expect(oppPage.getByTestId('opponent-row')).toHaveCount(8);
    await expect(oppPage.getByTestId('opponent-row').first()).toContainText('You');
    await expect(oppPage.getByTestId('team-chip')).toHaveCount(8);
    await fits(page);
    await page.waitForTimeout(300);
    await snap(page, 'teams-on');
    await oppPage.getByTestId('team-chip').nth(1).tap();
    await expect(oppPage.getByTestId('team-chip').first()).toHaveCSS('font-variant-numeric', /lining-nums/);
    const teams = page.getByTestId('team-sheet');
    await expect(teams).toBeVisible();
    await uncovered(page, '[data-testid="team-sheet"] [role=radio]');
    await page.waitForTimeout(300);
    await snap(page, 'teams');
    await teams.getByRole('radio').first().tap();
    await expect(teams).toHaveCount(0);
    await expect(oppPage.getByTestId('setup-teams')).toHaveAttribute('aria-checked', 'true');
    await oppPage.getByTestId('opponents-done').tap();
    await expect(setup).toBeVisible();
    await expect(oppRow).toContainText('Switzerland and 6 random · 7 teams');

    // Map size change snaps opponent count and updates summary row.
    await mapGroup.getByRole('radio', { name: /^Small/ }).tap();
    await expect(oppRow).toContainText('Switzerland and 2 random · 3 teams');
    // Turn teams off again and step back to Standard.
    await oppRow.tap();
    await oppPage.getByTestId('setup-teams').tap();
    await oppPage.getByTestId('opponents-done').tap();
    await mapGroup.getByRole('radio', { name: /^Standard/ }).tap();
    await expect(oppRow).toContainText('Switzerland and 4 random');

    // Your own people: tapping the empire card opens the roster as "Your people", and Russia's identity fits at 320 px.
    await setup.getByTestId('setup-hero').tap();
    await expect(roster).toBeVisible();
    await expect(roster.locator('.m-nav h1')).toHaveText('Your people');
    await roster.locator('[data-testid="roster-tile"][data-faction="Russia"]').scrollIntoViewIfNeeded();
    await roster.locator('[data-testid="roster-tile"][data-faction="Russia"]').tap();
    await expect(pager.getByTestId('pager-play')).toHaveText('Play as Russia');
    await pager.getByTestId('pager-play').tap();
    await expect(setup).toBeVisible();
    await expect(setup.getByTestId('setup-hero')).toContainText('Russia');
    await expect(setup.getByTestId('setup-hero')).toContainText('Endless land, endless levies');
    expect(await setup.getByTestId('setup-hero').evaluate((c) => {
      const m = c.querySelector('.m-hero-motto')!;
      return m.scrollWidth <= m.clientWidth + 1;
    })).toBe(true);

    // More options: the seat (Play or Watch) and the seed, in a 16 px field (smaller zooms iOS on focus).
    await page.getByTestId('setup-more').scrollIntoViewIfNeeded();
    await page.getByTestId('setup-more').tap();
    const seed = page.getByLabel('Map seed', { exact: true });
    await expect(seed).toBeVisible();
    expect(await seed.evaluate((el) => getComputedStyle(el).fontSize)).toBe('16px');
    await expect(page.getByRole('radiogroup', { name: 'First empire: play or watch' })).toBeVisible();
    await page.getByRole('radio', { name: 'Watch' }).tap();
    await expect(page.getByTestId('setup-more-options')).not.toContainText(/your/i);
    // Watching: nothing says you, your or opponent.
    await expect(setup.locator('.m-kick')).toHaveText('An AI plays this empire');
    await expect(page.getByText('Opponents', { exact: false })).toHaveCount(0);
    await expect(go).toHaveText(/^Watch AI vs AI/);
    await page.getByRole('radio', { name: 'Play', exact: true }).tap();
    await seed.fill('424242');
    await snap(page, 'setup-more');

    // Start: into the game's phone shell.
    await go.tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
    expect(await store(page)).toBe('game');
  });

  test('Settings from the title and from the menu sheet, and How to Play from both', async ({ page }) => {
    test.setTimeout(150_000);
    await page.addInitScript(() => localStorage.setItem('legatum.first-game-hints.v2', JSON.stringify({ enabled: false, seen: [] })));
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: 'Settings' }).tap();
    const settings = page.getByTestId('settings-page');
    await expect(settings).toBeVisible();
    // Crafted switches and sliders, no browser checkboxes, no dialog frame; the version line at the foot.
    await expect(settings.locator('input[type=checkbox]')).toHaveCount(0);
    await expect(settings.getByRole('switch', { name: /^Sound/ })).toHaveAttribute('aria-checked', 'true');
    await expect(settings.getByRole('slider', { name: 'Effects volume' })).toBeVisible();
    await expect(settings.getByTestId('settings-version')).toHaveText(/Version/);
    expect(await settings.evaluate((el) => { const r = el.getBoundingClientRect(); return r.width === innerWidth && r.height === innerHeight; })).toBe(true);
    await fits(page);
    await snap(page, 'settings');
    // A switch flips with a tap on its row; Sound off quiets the sliders.
    await settings.getByTestId('settings-sound').tap();
    await expect(settings.getByTestId('settings-sound')).toHaveAttribute('aria-checked', 'false');
    await expect(settings.getByRole('slider', { name: 'Effects volume' })).toBeDisabled();
    await settings.getByTestId('settings-sound').tap();
    await settings.getByRole('button', { name: 'Close settings' }).tap();
    await expect(settings).toHaveCount(0);
    // It gives the focus back to the gear, and Escape closes it too.
    const gear = page.getByRole('button', { name: 'Settings' });
    await expect(gear).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(settings).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(settings).toHaveCount(0);
    await expect(gear).toBeFocused();

    // How to Play: the contents as rows, each chapter a page of the Guide's own text.
    await page.getByRole('button', { name: 'How to Play' }).tap();
    const guide = page.getByTestId('guide-page');
    await expect(guide).toBeVisible();
    await expect(guide.locator('.m-row')).toHaveCount(8);
    await fits(page);
    await snap(page, 'guide');
    await guide.getByTestId('guide-combat').tap();
    await expect(guide.locator('h1')).toHaveText('Simultaneous combat');
    await expect(guide.locator('.m-guide-text p').first()).not.toBeEmpty();
    expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
    await snap(page, 'guide-chapter');
    await guide.getByTestId('guide-next').tap();
    await expect(guide.locator('h1')).toHaveText('The victory race');
    await guide.getByRole('button', { name: 'Contents' }).tap();
    await expect(guide.locator('h1')).toHaveText('How to Play');
    await guide.getByRole('button', { name: 'Close How to Play' }).tap();
    await expect(guide).toHaveCount(0);

    // In the game: the menu sheet's Settings and How to Play rows open the same pages over the map.
    await page.getByRole('button', { name: /^New game/ }).tap();
    await page.getByTestId('setup-start').tap();
    await expect(page.locator('.m-shell')).toBeAttached({ timeout: 60_000 });
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().select(null));
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-settings').tap();
    await expect(settings).toBeVisible();
    await expect(page.locator('dialog.settings-modal')).toHaveCount(0);
    await snap(page, 'settings-in-game');
    await page.keyboard.press('Escape');
    await expect(settings).toHaveCount(0);
    await page.getByTestId('menu-medallion').tap();
    await page.getByTestId('menu-guide').tap();
    await expect(guide).toBeVisible();
    await expect(page.locator('dialog.guide[open]')).toHaveCount(0);
    await guide.getByRole('button', { name: 'Close How to Play' }).tap();
    await expect(guide).toHaveCount(0);
    await expect(page.locator('.m-turn')).toBeVisible();
  });

  // The relay's list fails on purpose below, and the guest's room dials a relay that is not running: both log errors.
  testWithFailingRequests('Multiplayer: games as rows with Join, the first joinable one leads; empty and error states', async ({ page }) => {
    let rooms: unknown[] = [];
    let fail = false;
    await page.route(`${E2E_RELAY}/lobby`, (route) => route.fulfill(fail
      ? { status: 500, contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: '{"error":"down"}' }
      : { status: 200, contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: JSON.stringify({ rooms }) }));
    await page.goto('/?client=wasm');
    const mine = await page.evaluate(() => { const o = (window as unknown as GameWindow).legatum.getState().online!; return { build: o.build, rules_version: o.rules_version, protocol: o.protocol }; });
    const room = (over: Record<string, unknown>) => ({ room: 'room-aaaaaaaa', name: 'Amber Harbour 07', ...mine, players: 4, humans: 2, open_seats: 2, phase: 'staging', turn: 0, updated_ms: 1, locked: false, ...over });
    rooms = [room({}), room({ room: 'room-bbbbbbbb', name: 'Quiet Ridge 12', open_seats: 0, locked: true }), room({ room: 'room-cccccccc', name: 'Cedar Forum 31', phase: 'playing', turn: 40 })];
    await page.getByRole('button', { name: /^Multiplayer/ }).tap();
    const mp = page.getByTestId('mp-home');
    await expect(mp).toBeVisible();
    // A full game has no Join; its line says Full.
    await expect(mp.getByTestId('mp-join')).toHaveCount(2);
    await expect(mp.getByTestId('mp-games').locator('li').nth(1)).toContainText('Full');
    // The first joinable game's Join is the page's one filled button; Host a game waits quietly in the dock.
    await expect(mp.getByTestId('mp-join').first()).toHaveClass(/pri/);
    await expect(mp.getByTestId('mp-host')).toHaveClass(/quiet/);
    for (const field of await mp.locator('input').all()) expect(await field.evaluate((el) => getComputedStyle(el).fontSize)).toBe('16px');
    await fits(page);
    await snap(page, 'mp');

    rooms = [];
    await page.getByRole('button', { name: 'Back' }).tap();
    await page.getByRole('button', { name: /^Multiplayer/ }).tap();
    await expect(mp.locator('[data-state=empty]')).toBeVisible();
    await expect(mp.getByTestId('mp-host')).not.toHaveClass(/quiet/);
    await fits(page);
    await snap(page, 'mp-empty');
    fail = true;
    await expect(mp.locator('[data-state=error]')).toBeVisible({ timeout: 10_000 });
    await snap(page, 'mp-error');
  });

  testWithFailingRequests('the game room: seats as rows with a ready check, the settings in one line, one filled button', async ({ page }) => {
    await page.goto('/?client=wasm');
    await expect(page.getByRole('button', { name: /^New game/ })).toBeVisible();
    // A guest's room, as the relay describes it (the store's staging state).
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ screen: 'staging' }));
    const roomPage = page.getByTestId('game-room');
    await expect(roomPage).toBeVisible();
    await expect(roomPage.locator('[data-state=waiting]')).toBeVisible();
    const seat = (kind: string, faction: string, team: number) => ({ kind, name: '', faction, team, difficulty: 'Hard' });
    const show = (mySeat: number | null, ready = false) => page.evaluate(({ seats, mySeat, ready }) => (window as unknown as GameWindow).legatum.setState({
      stagingSeat: mySeat, stagingConnected: true,
      staging: { room_id: 'r1', config: { width: 48, height: 32, turn_limit: null, deals: true, seats } as never,
        occupants: [{ name: 'Bo', faction: 'Rome', ready: true, connected: true, is_host: true }, mySeat === 1 ? { name: 'Sam', faction: 'Switzerland', ready, connected: true, is_host: false } : null, null, null] as never },
    }), { seats: [seat('host', 'Rome', 0), seat('open', 'Random', 0), seat('open', 'Random', 1), seat('ai', 'Sparta', 2)], mySeat, ready });
    await show(null);
    await expect(roomPage.getByTestId('room-seat')).toHaveCount(4);
    // No seat yet: the first open seat's Take seat is the one filled button.
    await expect(roomPage.getByTestId('room-take')).toHaveCount(2);
    await expect(roomPage.getByTestId('room-take').first()).toHaveClass(/pri/);
    // An open seat is an open seat, worded as the host sees it: a dashed portrait, never a people.
    await expect(roomPage.getByTestId('room-seat').nth(1)).toContainText('Open seat');
    await expect(roomPage.getByTestId('room-seat').nth(1).locator('.m-portrait.m-q')).toHaveCount(1);
    await expect(roomPage).toContainText('Standard map · Hard AI · no turn timer');
    await fits(page);
    await snap(page, 'room-guest');
    await show(1);
    await expect(roomPage.getByTestId('room-ready')).toHaveText(/^Ready/);
    await expect(roomPage.getByTestId('room-take')).toHaveCount(0);
    // Seated, Ready and its sub-line say it all: no note above them, no host name in the nav (the seat row says host).
    await expect(roomPage.locator('.m-dock-note')).toHaveCount(0);
    await expect(roomPage.locator('.m-nav')).not.toContainText('Hosted by');
    expect(await roomPage.getByLabel('Your name').evaluate((el) => getComputedStyle(el).fontSize)).toBe('16px');
    await fits(page);
    await snap(page, 'room');
    await show(1, true);
    await expect(roomPage.getByTestId('room-ready')).toHaveClass(/quiet/);
    expect(await filled(page)).toBe(0);

    // A player who dropped out keeps the seat, and the row says so whole, in the seat list's words.
    await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum, room = g.getState().staging!;
      const away = { name: 'Bartholomew of the Hills', faction: 'India', ready: false, connected: false, is_host: false };
      g.setState({ staging: { ...room, occupants: room.occupants.map((o, i) => (i === 2 ? away : o)) as never } });
    });
    await expect(roomPage.getByTestId('room-seat').nth(2)).toContainText('Bartholomew of the Hills · not connected');
    await fits(page);
    await snap(page, 'room-away');

    // The host's room before it opens online: every seat a row, the settings a row that opens a sheet.
    // The guest's room client goes first, or its retries would clear the room staged below.
    await page.evaluate(() => { const g = (window as unknown as GameWindow).legatum; g.getState().exitStaging(); g.setState({ screen: 'setup', setupMode: 'host', staging: null, stagingSeat: null }); });
    // Not online yet, so the button names this step, as on desktop.
    await expect(roomPage.getByTestId('room-start')).toHaveText(/^Host the game/);
    await expect(roomPage.getByTestId('room-seat').first()).toContainText('You · host');
    await expect(roomPage.getByTestId('room-seat').first()).not.toContainText('Change');
    await expect(roomPage.getByTestId('room-seat').nth(1)).toContainText('Open seat');
    await expect(roomPage.getByTestId('room-seat').nth(1).locator('.m-portrait.m-q')).toHaveCount(1);
    await roomPage.getByTestId('room-settings').tap();
    await expect(page.getByRole('dialog', { name: 'Game settings' })).toBeVisible();
    await uncovered(page, '[role=dialog][aria-label="Game settings"] [role=radio]');
    await page.waitForTimeout(300); // the sheet rises in
    await fits(page);
    await snap(page, 'room-host-settings');
    await page.keyboard.press('Escape');

    // Once the room is open online: the invite band. No relay runs here, so the tab's hosting record and the room's
    // state are staged the way the relay would leave them.
    await page.evaluate(() => {
      sessionStorage.setItem('legatum.online.hosting', JSON.stringify({ relay: 'http://127.0.0.1:8787', announce: { name: 'Scarlet Banner 11', build: 'x', rules_version: 0, protocol: 0 }, room: { room: 'room-aaaaaaaa', host_key: 'k' } }));
      const seat = (kind: string, faction: string, team: number) => ({ kind, name: '', faction, team, difficulty: 'Hard' });
      const g = (window as unknown as GameWindow).legatum;
      // The relay's status says rooms are on (so the host's room is live), then the room itself.
      g.setState({ net: { status: { staging: null, seats: [], is_local: true }, mySeat: null, seats: [], conn: 'closed', locked: false } as never });
      g.setState({ stagingSeat: 0, stagingConnected: true, staging: { room_id: 'room-aaaaaaaa',
        config: { width: 48, height: 32, turn_limit: null, deals: true, seats: [seat('host', 'Switzerland', 0), seat('open', 'Random', 1)] } as never,
        occupants: [{ name: 'Sam', faction: 'Switzerland', ready: true, connected: true, is_host: true }, { name: 'Bo', faction: 'Rome', ready: false, connected: true, is_host: false }] as never } });
    });
    const invite = roomPage.getByTestId('room-invite');
    await expect(invite).toBeVisible();
    await expect(invite.getByRole('button', { name: 'Copy invite link' })).toBeVisible();
    // No private code: the band is the link button alone (the title already says the game's name).
    await expect(invite).toHaveText('Copy invite link');
    await expect(roomPage.getByTestId('room-start')).toHaveText(/^Start game/);
    await expect(roomPage.getByTestId('room-seat').nth(1)).toContainText('Bo');
    // Digits stand on the line in the display serif ("Banner 11", not "Banner ıı").
    await expect(roomPage.locator('.m-nav h1')).toHaveCSS('font-variant-numeric', /lining-nums/);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.setState({ error: null })); // the settings POST had no relay
    await fits(page);
    await snap(page, 'room-invite');
    // The title is the one place the game's name shows, so the longest name ("Crimson Highland 88") shows whole.
    await page.evaluate(() => {
      const g = (window as unknown as GameWindow).legatum;
      sessionStorage.setItem('legatum.online.hosting', JSON.stringify({ relay: 'http://127.0.0.1:8787', announce: { name: 'Crimson Highland 88', build: 'x', rules_version: 0, protocol: 0 }, room: { room: 'fic2aaaa', host_key: 'k' } }));
      g.setState({ staging: { ...g.getState().staging!, room_id: 'fic2aaaa' } });
    });
    const title = roomPage.locator('.m-nav h1');
    await expect(title).toHaveText('Crimson Highland 88');
    expect(await title.evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true);
    await snap(page, 'room-long-name');
    await page.evaluate(() => sessionStorage.removeItem('legatum.online.hosting'));
  });
});

test.describe('people cards on a short screen', () => {
  test.use({ viewport: { width: 320, height: 480 }, hasTouch: true, isMobile: true });

  test('Full rules and the choice are visible before scrolling', async ({ page }) => {
    await page.goto('/?client=wasm');
    await page.getByRole('button', { name: /^New game/ }).tap();
    await page.getByTestId('setup-hero').tap();
    await page.locator('[data-testid="roster-tile"][data-faction="Rome"]').tap();
    const card = page.getByTestId('faction-pager');
    await expect(card.getByRole('button', { name: 'Full rules in How to Play' })).toBeInViewport({ ratio: 1 });
    await expect(card.getByTestId('pager-play')).toBeInViewport({ ratio: 1 });
    await uncovered(page, '.m-pager-rules');
  });
});
