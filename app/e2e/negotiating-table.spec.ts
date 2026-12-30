// An enemy's Peace offer on the negotiating table, played on the real engine: a save laid over with a war fought to a
// standstill (limitedWarSave.ts), and an offer that asks for a city of yours nobody has occupied.
import type { Locator } from '@playwright/test';
import type { useGame } from '../src/store';
import { openGame, readSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { INDIA_SPARTA, withFront } from './limitedWarSave';
import { SIZES } from './tour/helpers';

const SPARTA = 7, INDIA = 2, KASHI = 25, MATHURA = 9;
/** Sparta offers Peace for Kashi, which you hold, and for Mathura, which it occupies. Your two gains go back to it. */
const save = () => withFront((JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game, { ...INDIA_SPARTA, edit: (s) => {
  const { a, b } = s.diplomacy.relations.find((r) => r.a === INDIA && r.b === SPARTA)!;
  s.diplomacy.proposals = [{ id: 901, kind: 'Peace', from: b, to: a, proposer: SPARTA, created_turn: s.turn, respond_by: s.turn + 2,
    relation_version: (s.diplomacy.relations.find((r) => r.a === a && r.b === b) as unknown as { version?: number }).version ?? 0, consents: [b],
    settlement: { cities: [MATHURA, 10, 18, KASHI].sort((x, y) => x - y), claims: [
      { city: MATHURA, legal: INDIA, holder: SPARTA }, { city: 10, legal: SPARTA, holder: INDIA }, { city: 18, legal: SPARTA, holder: INDIA }, { city: KASHI, legal: INDIA, holder: INDIA },
    ] } }];
  s.diplomacy.next_proposal_id = 902;
} });

const middle = async (target: Locator) => { const r = (await target.boundingBox())!; return [r.x + r.width / 2, r.y + r.height / 2] as const; };

for (const { name, width, height } of SIZES) test(`an offer that asks for your city shows it, and Back never answers it (${name})`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  await openGame(page, save(), { turn: 119 });
  await page.evaluate(() => (window as unknown as { legatum: typeof useGame }).legatum.setState({ diplomacyTakeover: { mode: 'offer', id: 901 } }));
  const table = page.locator('dialog.nt');
  const kashi = table.getByTestId(`settle-${KASHI}`);
  await expect(kashi).toBeInViewport({ ratio: 1 });
  await expect(kashi).toContainText('They get it');
  const accept = table.getByTestId('answer-accept');
  await expect(accept).toBeInViewport({ ratio: 1 });
  await page.waitForTimeout(500);

  // Take Kashi off the table, then go back: a double click there lands on the new Accept or Reject and must do nothing.
  await kashi.click();
  await expect(accept).toHaveCount(0);
  await page.waitForTimeout(500);
  const [x, y] = await middle(table.getByTestId('answer-back'));
  await page.mouse.dblclick(x, y);
  await expect(accept).toBeVisible();
  await expect(kashi).toContainText('They get it');
  const orders = () => page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); return (s.orders[s.seat] ?? []).filter((o) => o.type === 'RespondToProposal' || o.type === 'ProposeSettlement'); });
  expect(await orders()).toEqual([]);

  // Read again, Accept takes exactly that offer.
  await page.waitForTimeout(500);
  await accept.click();
  expect(await orders()).toEqual([expect.objectContaining({ type: 'RespondToProposal', proposal: 901, accept: true })]);
});
