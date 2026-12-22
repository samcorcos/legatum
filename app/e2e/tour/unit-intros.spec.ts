import { test, expect } from '../fixtures';
import { wallsFixture } from '../../src/test/wallsFixture';
import { coreFixture } from '../../src/test/coreFixture';
import { loadFixture, type GameWindow } from './helpers';

// A phone's unit introduction is the shell's plate (phone-moments).
for (const viewport of [{ width: 1000, height: 600 }, { width: 1440, height: 900 }]) {
  test.describe(`unit intros ${viewport.width}`, () => {
    test.use({ viewport });
    test('representative held cards fit and remain keyboard dismissible with reduced motion', async ({ page }, info) => {
      await page.emulateMedia({ reducedMotion: 'reduce' });
      const { fixture } = wallsFixture();
      await loadFixture(page, coreFixture(fixture), fixture.turn);
      await page.evaluate(() => {
        const store = (window as unknown as GameWindow).legatum;
        const view = store.getState().views![0];
        store.setState({ reportOpen: false, report: { turn: view.turn, lines: [[]], events: [[]], hash: 'unit-tour', moments: [[
          { id: 'keshig-tour', eventIndex: 0, tier: 'major', owner: view.me, faction: 'Mongols', partner: false, at: null, title: 'Keshig', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'keshig', kind: 'Cataphract', faction: 'Mongols' } },
          { id: 'gaesatae-tour', eventIndex: 1, tier: 'major', owner: view.me, faction: 'Celts', partner: false, at: null, title: 'Gaesatae', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'gaesatae', kind: 'Phalangite', faction: 'Celts' } },
          { id: 'musket-tour', eventIndex: 1, tier: 'major', owner: view.me, faction: 'Mongols', partner: false, at: null, title: 'Musketman', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'musketman', kind: 'Musketman', faction: 'Mongols' } },
          { id: 'settler-tour', eventIndex: 1, tier: 'major', owner: view.me, faction: 'Mongols', partner: false, at: null, title: 'Settler', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'settler', kind: 'Settler', faction: 'Mongols' } },
          { id: 'archer-tour', eventIndex: 1, tier: 'major', owner: view.me, faction: 'Rome', partner: false, at: null, title: 'Archer', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'archer', kind: 'Archer', faction: 'Rome' } },
          { id: 'bomber-tour', eventIndex: 1, tier: 'major', owner: view.me, faction: 'Mongols', partner: false, at: null, title: 'Bomber', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'bomber', kind: 'Bomber', faction: 'Mongols' } },
          { id: 'infantry-tour', eventIndex: 1, tier: 'major', owner: view.me, faction: 'Rome', partner: false, at: null, title: 'Infantry', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'infantry', kind: 'Infantry', faction: 'Rome' } },
          { id: 'autonomous-armour-tour', eventIndex: 1, tier: 'major', owner: view.me, faction: 'Rome', partner: false, at: null, title: 'Autonomous Armour', effect: '', lore: '', details: [], deltas: [], unitIntro: { id: 'autonomous-armour', kind: 'AutonomousArmour', faction: 'Rome' } },
        ]] } });
      });
      for (const name of ['Keshig', 'Gaesatae', 'Musketman', 'Settler', 'Archer', 'Bomber', 'Infantry', 'Autonomous Armour']) {
        const card = page.getByTestId('unit-intro');
        await expect(card.getByRole('heading', { name, exact: true })).toBeVisible();
        await expect(card.locator('video')).toHaveCount(0);
        if (name === 'Gaesatae') {
          await expect(card).toContainText(/\+\d+ strength attacking, −\d+ defending/);
          await expect(card).not.toContainText(/Holds ground|pike phalanx/i);
        }
        if (name === 'Bomber') await expect(card).not.toContainText(/moves|Movement/);
        // A World War unit's text adds to the line above the stats, and says the class rule once.
        if (name === 'Infantry') await expect(card).toContainText('Stronger than Trench Infantry, the melee line before it. No class bonuses for or against it.');
        if (name === 'Autonomous Armour') await expect(card).toContainText('Armour of the Future era, stronger than the Main Battle Tank. No class bonuses for or against it.');
        if (name === 'Archer') expect((await card.textContent())!.match(/can't hit back/g)).toHaveLength(1);
        if (name === 'Keshig') {
          await card.getByRole('button', { name: 'How to Play', exact: true }).click();
          await expect(page.locator('dialog.guide[open]')).toBeVisible();
          await page.keyboard.press('Escape');
          await expect(card).toBeVisible();
        }
        const continueButton = card.getByRole('button', { name: /^Continue(?: Return)?$/ });
        await expect(continueButton).toBeFocused();
        await continueButton.scrollIntoViewIfNeeded();
        for (const element of await card.locator('h2, p, dl, button').all()) {
          const box = (await element.boundingBox())!;
          expect(box.x).toBeGreaterThanOrEqual(0);
          expect(box.x + box.width).toBeLessThanOrEqual(viewport.width);
          expect(await element.evaluate(el => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1);
          expect(await element.evaluate(el => {
            const r = el.getBoundingClientRect();
            return [r.left + 2, r.right - 2].every(x => el.contains(document.elementFromPoint(x, r.top + r.height / 2)));
          })).toBe(true);
        }
        expect(await card.locator('h2').evaluate(el => {
          const rect = el.getBoundingClientRect();
          return el.contains(document.elementFromPoint(rect.x + rect.width / 2, rect.y + rect.height / 2));
        })).toBe(true);
        // The focus ring around Continue (3 px, 3 px out) stays clear of the line above it.
        const note = (await card.locator('.unit-intro-note').boundingBox())!;
        const button = (await continueButton.boundingBox())!;
        expect(button.y - (note.y + note.height)).toBeGreaterThanOrEqual(8);
        expect(button.y).toBeGreaterThanOrEqual(0); expect(button.y + button.height).toBeLessThanOrEqual(viewport.height);
        const help = card.getByRole('button', { name: 'How to Play', exact: true });
        await help.hover();
        expect(await help.evaluate(el => {
          const luminance = (color: string) => {
            const channels = color.match(/[\d.]+/g)!.slice(0, 3).map(Number).map(n => {
              const s = n / 255; return s <= .04045 ? s / 12.92 : ((s + .055) / 1.055) ** 2.4;
            });
            return channels[0] * .2126 + channels[1] * .7152 + channels[2] * .0722;
          };
          const text = luminance(getComputedStyle(el).color);
          const background = luminance(getComputedStyle(el.closest('.unit-intro-card')!).backgroundColor);
          return (Math.max(text, background) + .05) / (Math.min(text, background) + .05);
        })).toBeGreaterThanOrEqual(4.5);
        await page.screenshot({ path: info.outputPath(`${name.toLowerCase().replace(' ', '-')}.png`), animations: 'disabled' });
        await page.keyboard.press('Enter');
      }
      await expect(page.getByTestId('unit-intro')).toHaveCount(0);
    });
  });
}
