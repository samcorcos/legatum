import { test, expect } from '../fixtures';
import { allianceCoreSave } from '../../src/test/allianceFixture';
import { SIZES, loadFixture, shot, type GameWindow } from './helpers';

for (const size of SIZES) test.describe(`peace offer keyboard ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('Return defers; deliberate keyboard selection can still accept', async ({ page }) => {
    const save = JSON.parse(allianceCoreSave());
    const relation = save.diplomacy.relations.find((r: { a: number; b: number }) => r.a === 0 && r.b === 1);
    save.diplomacy.proposals = [{ id: 7, kind: 'Peace', from: 1, to: 0, proposer: 1,
      created_turn: 50, respond_by: 52, relation_version: relation.version, consents: [1] }];
    save.diplomacy.next_proposal_id = 8;
    await loadFixture(page, JSON.stringify(save), 50);
    const card = page.getByTestId('peace-talks');
    await expect(card.getByRole('button', { name: 'Decide later' })).toBeFocused();
    await page.mouse.move(4, 4);
    await shot(page, size, 'initial-safe-focus');
    await page.keyboard.press('Enter');
    await expect(card).toHaveCount(0);
    expect(await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].filter((o) => o.type === 'RespondToProposal');
    })).toEqual([]);
    await page.evaluate(() => (window as unknown as GameWindow).legatum.getState().set({ diplomacyTakeover: { mode: 'offer', id: 7 } }));
    await expect(card.getByRole('button', { name: 'Decide later' })).toBeFocused();
    await page.keyboard.press('Tab');
    await expect(card.getByRole('button', { name: 'Accept Peace' })).toBeFocused();
    await page.keyboard.press('Enter');
    await expect(card).toHaveCount(0);
    expect(await page.evaluate(() => {
      const s = (window as unknown as GameWindow).legatum.getState();
      return s.orders[s.seat].filter((o) => o.type === 'RespondToProposal');
    })).toEqual([{ type: 'RespondToProposal', proposal: 7, accept: true }]);
  });
});
