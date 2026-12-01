import sharp from 'sharp';
import { test, expect } from '../fixtures';
import { allianceCoreSave } from '../../src/test/allianceFixture';
import { SIZES, loadFixture, shot } from './helpers';

for (const size of SIZES) test.describe(`Peace offer contrast ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('all offer actions remain readable before and during hover', async ({ page }) => {
    const save = JSON.parse(allianceCoreSave());
    const relation = save.diplomacy.relations.find((r: { a: number; b: number }) => r.a === 0 && r.b === 1);
    save.diplomacy.proposals = [{ id: 7, kind: 'Peace', from: 1, to: 0, proposer: 1,
      created_turn: 50, respond_by: 52, relation_version: relation.version, consents: [1] }];
    save.diplomacy.next_proposal_id = 8;
    await loadFixture(page, JSON.stringify(save), 50);
    const card = page.getByTestId('peace-talks');
    const refuse = card.getByRole('button', { name: 'Refuse, fight on', exact: true });
    const later = card.getByRole('button', { name: 'Decide later', exact: true });
    const lightInk = await later.evaluate(el => getComputedStyle(el).color);
    for (const label of ['Accept Peace', 'Refuse, fight on', 'Decide later']) {
      const button = card.getByRole('button', { name: label, exact: true });
      await expect(button).toBeVisible();
      for (const hover of [false, true]) {
        if (hover) await button.hover(); else await page.mouse.move(4, 4);
        await expect(refuse).toHaveCSS('color', lightInk);
        // Sample the actual composited fill inside the button, away from its text and border.
        const box = (await button.boundingBox())!;
        const fg = await button.evaluate(el => {
          const canvas = document.createElement('canvas'); canvas.width = canvas.height = 1;
          const ctx = canvas.getContext('2d')!; ctx.fillStyle = getComputedStyle(el).color;
          ctx.fillRect(0, 0, 1, 1); return [...ctx.getImageData(0, 0, 1, 1).data].slice(0, 3);
        });
        const png = await page.screenshot();
        const bg = await sharp(png).extract({ left: Math.floor(box.x + 10), top: Math.floor(box.y + box.height / 2), width: 1, height: 1 }).removeAlpha().raw().toBuffer();
        const luminance = (c: number[]) => c.reduce((sum, v, i) => {
          const s = v / 255; return sum + (s <= .04045 ? s / 12.92 : ((s + .055) / 1.055) ** 2.4) * [.2126, .7152, .0722][i];
        }, 0);
        const a = luminance(fg), b = luminance([...bg]);
        expect((Math.max(a, b) + .05) / (Math.min(a, b) + .05), `${label} ${hover ? 'hover' : 'default'} contrast`).toBeGreaterThanOrEqual(4.5);
        await shot(page, size, `${label.toLowerCase().replaceAll(/[^a-z]+/g, '-')}-${hover ? 'hover' : 'default'}`);
      }
    }
  });
});
