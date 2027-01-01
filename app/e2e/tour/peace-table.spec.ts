// Screen tour, the peace table with war payments (#4506): every state of the terms, played on the real engine with a save laid
// over with a war (limitedWarSave.ts::paymentWar). Shots land in test-results/screen-tour/<size>/peace-table/.
import type { Page } from '@playwright/test';
import type { useGame } from '../../src/store';
import { openGame, readSaveFile } from '../autosave';
import { test, expect } from '../fixtures';
import { PAY_WAR, paymentWar } from '../limitedWarSave';
import { active, key } from '../missionSave';
import { SIZES, shot } from './helpers';

test.describe.configure({ mode: 'parallel' });
// Playwright hides every scroll bar unless it is told not to.
test.use({ launchOptions: { ignoreDefaultArgs: ['--hide-scrollbars'] } });
const { winner, loser, turn } = PAY_WAR;
const mid = () => (JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game;
type War = NonNullable<Parameters<typeof paymentWar>[1]>;

async function table(page: Page, war: War, takeover: Record<string, unknown> = { mode: 'deal', team: loser, kind: 'Peace' }) {
  const made = paymentWar(mid(), war);
  await openGame(page, made.game, { turn });
  await page.evaluate((t) => (window as unknown as { legatum: typeof useGame }).legatum.setState({ diplomacyTakeover: t as never }), takeover);
  const at = page.locator('dialog.nt');
  await expect(at.locator('.pt-terms')).toBeVisible();
  const city = (i: number, on = true) => at.getByTestId(`settle-${made.held[i]!}-${on ? 'yes' : 'no'}`).click();
  const ready = () => expect(at.locator('.nt-foot [aria-disabled]')).toHaveCount(0);
  const orders = () => page.evaluate(() => { const s = (window as unknown as { legatum: typeof useGame }).legatum.getState(); return (s.orders[s.seat] ?? []).filter((o) => /^(RespondToProposal|Propose)/.test(o.type)); });
  return { ...made, at, city, ready, orders, id: (name: string) => at.getByTestId(name) };
}
/** Four coal a turn, locked by choosing it. */
async function coal(t: Awaited<ReturnType<typeof table>>, amount = 4) {
  await t.id('pay-coal').click();
  await t.id('pay-resource').locator('input').fill(String(amount));
  await t.id('pay-resource').locator('input').blur();
  await expect(t.id('lock-resource')).toHaveAttribute('aria-pressed', 'true');
}
/** The rows and both bottom parts stay whole on the screen; only the cities may scroll. */
async function whole(page: Page, /** Their offer, before Change terms: no resource to choose. */ read = false) {
  for (const part of ['.pt-pay >> nth=0', '.pt-pay >> nth=1', ...(read ? [] : ['.pt-pick']), '.pt-note', '.pt-risk', '.pt-foot']) await expect(page.locator('dialog.nt').locator(part)).toBeInViewport({ ratio: 1 });
  expect(await page.locator('.pt-terms').evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
}
/** The winner's demands, waiting on the loser's table: one city, 180 Gold and 4 Coal a turn. */
const demands: War['edit'] = (s, held) => {
  const relation = s.diplomacy.relations.find((r) => r.a === winner && r.b === loser) as unknown as { version?: number };
  s.diplomacy.proposals = [{ id: 901, kind: 'Peace', from: winner, to: loser, proposer: winner, created_turn: s.turn, respond_by: s.turn + 2, relation_version: relation.version ?? 0, consents: [winner],
    settlement: { cities: [held[0]!], claims: held.map((city) => ({ city, legal: loser, holder: winner })).sort((a, b) => a.city - b.city),
      concession: { payer: loser, recipient: winner, gold: 180, resource: { resource: 'Coal', amount: 4 } } } }];
  s.diplomacy.next_proposal_id = 902;
};

/** Byzantium fights beside Germany, and two of the occupied cities are its own. */
const ally = 3;
const allied: War['edit'] = (s, held) => {
  for (const p of [s.players[ally], s.setup.players[ally]]) (p as unknown as { team: number }).team = loser;
  for (const id of held.slice(1, 3)) s.cities[id]!.occupied_from = ally;
};

for (const size of SIZES) test.describe(`peace table ${size.name}`, () => {
  test.use({ viewport: { width: size.width, height: size.height } });

  test('from nothing asked to a payment filled in', async ({ page }) => {
    const t = await table(page, { conquests: 0.5 });
    await expect(t.id('settle-count')).toHaveText('0 kept, 8 go back');
    // Eight cities need no scrolling, even in the small window.
    expect(await t.at.locator('.pt-cities').evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    await whole(page);
    await shot(page, size, '01-nothing-chosen');
    await t.city(0);
    await coal(t);
    await t.ready();
    await expect(t.id('settle-ask')).toBeVisible();
    await whole(page);
    await shot(page, size, '02-coal-locked');
    await t.id('settle-ask').click();
    await t.ready();
    await expect(t.id('settle-most')).toBeVisible();
    await expect(t.id('pay-resource').locator('input')).toHaveValue('4');
    await whole(page);
    await shot(page, size, '03-gold-added');
    // What the table shows is what is sent.
    const amount = Number(await t.id('pay-gold').locator('input').inputValue());
    const gold = (await t.id('gold-turn').getAttribute('aria-pressed')) === 'true' ? { gold_per_turn: amount } : { gold: amount };
    await t.id('settlement-propose').click();
    expect(await t.orders()).toEqual([{ type: 'ProposeSettlement', to: loser, cities: [t.held[0]], concession: { payer: loser, recipient: winner, ...(amount && gold), resource: { resource: 'Coal', amount: 4 } } }]);
  });

  test('a mission of yours that this Peace can pay', async ({ page }) => {
    // The Swiss mission 3-1 asks for 100 Gold, or 5 Gold a turn, for a city its army took; here it took two.
    const t = await table(page, { edit: (s, held) => {
      const people = (p: unknown) => Object.assign(p as object, { faction: 'Switzerland' });
      people(s.setup.players[winner]);
      const war = (s.diplomacy.relations.find((r) => r.a === winner && r.b === loser) as unknown as { war_id: number }).war_id;
      Object.assign(people(s.players[winner]), { missions: { [key(3, 1)]: { ...active(2, 'Delhi', 3, []), started: turn - 9, demand: { payer: loser, gold: 100, gold_per_turn: 5, war, fought: true, taken: held.slice(0, 2).sort((a, b) => a - b) } } } });
    } });
    await expect(t.id('settle-mission')).toHaveText(/^Mission “.+”: give back (Dresden or Munich|Munich or Dresden) for 100 Gold, or 5 Gold a turn\.$/);
    await whole(page);
    await shot(page, size, '01b-a-mission-to-pay');
    await coal(t);
    await t.id('settle-ask').click();
    await t.ready();
    await expect(t.id('settle-mission')).toBeInViewport({ ratio: 1 });
    await whole(page);
    await shot(page, size, '03b-a-mission-with-a-payment');
  });

  test('Gold each turn from an empire with an empty treasury', async ({ page }) => {
    const t = await table(page, { gold: 0 });
    await t.id('gold-turn').click();
    await t.id('pay-gold').locator('input').fill('5');
    await t.id('pay-gold').locator('input').blur();
    await expect(t.id('pay-terms')).toContainText('5 Gold a turn for 30 turns, up to 150 Gold.');
    await t.ready();
    await whole(page);
    await shot(page, size, '03c-gold-each-turn');
    await coal(t);
    await t.ready();
    await whole(page);
    expect(await t.at.locator('.pt-cities').evaluate((el) => el.scrollHeight - el.clientHeight)).toBeLessThanOrEqual(1);
    await shot(page, size, '03d-gold-and-coal-each-turn');
    await t.id('settlement-propose').click();
    expect(await t.orders()).toEqual([{ type: 'ProposeSettlement', to: loser, cities: [], concession: { payer: loser, recipient: winner, gold_per_turn: 5, resource: { resource: 'Coal', amount: 4 } } }]);
  });

  test('locked terms they refuse', async ({ page }) => {
    const t = await table(page, { held: 3 });
    await t.city(0);
    await coal(t, 8);
    await t.id('pay-gold').locator('input').fill('340');
    await t.ready();
    await expect(t.id('deal-verdict')).toContainText('too much');
    await whole(page);
    await shot(page, size, '04-locked-terms-too-high');
    await t.id('settle-fix').click();
    await t.ready();
    await expect(t.id('deal-verdict')).toHaveAttribute('data-verdict', 'yes');
  });

  test('over the coalition line, and a fill that stops below it', async ({ page }) => {
    const t = await table(page, { conquests: 1.4, gold: 900 });
    await t.city(0);
    await t.ready();
    await t.id('settle-ask').click();
    await t.ready();
    await shot(page, size, '05b-stopped-below-the-line');
    expect(parseFloat(await t.id('risk-total').innerText())).toBeLessThan(12);
    // By hand the player can still go over it.
    await t.city(2);
    await coal(t);
    await t.id('pay-gold').locator('input').fill('140');
    await t.id('pay-gold').locator('input').blur();
    await t.ready();
    await expect(t.id('settle-backlash')).toContainText('Over the line of 12.');
    await expect(t.id('deal-window').locator('xpath=ancestor::*[contains(@class,"nt-window")]')).toContainText('This deal takes you over the coalition line.');
    await whole(page);
    await shot(page, size, '05-over-the-coalition-line');
  });

  test('imposing Peace', async ({ page }) => {
    const t = await table(page, { free: 0 });
    // Nothing is chosen for you, and nothing can be sent before you choose.
    await expect(t.at.locator('.pt-keep [aria-pressed="true"]')).toHaveCount(0);
    await expect(t.id('settlement-propose')).toBeDisabled();
    await shot(page, size, '06-impose-peace-to-choose');
    await t.at.getByRole('button', { name: 'Give all back' }).click();
    await t.city(0);
    await coal(t);
    await t.ready();
    await t.id('settle-ask').click();
    await t.ready();
    await expect(t.at.locator('.pt-foot')).toContainText('You can’t take more');
    await whole(page);
    await shot(page, size, '06b-impose-peace');
  });

  test('the loser reads an offer, and changes it', async ({ page }) => {
    const t = await table(page, { seat: 'loser', edit: demands }, { mode: 'offer', id: 901 });
    await expect(t.id('answer-accept')).toBeEnabled();
    await whole(page, true);
    await expect(t.at.locator('.pt-terms :is(button, input)')).toHaveCount(0);
    await expect(t.id('offer-deal')).toHaveText('You pay 180 Gold at once and 4 Coal a turn for 30 turns to get 7 cities back.');
    await shot(page, size, '07-loser-reads-offer');
    await t.id('answer-change').click();
    await whole(page);
    await shot(page, size, '07b-loser-changes-terms');
    await t.id('pay-resource').getByRole('button', { name: '1 Coal less' }).click();
    await t.ready();
    await expect(t.id('pay-resource')).toContainText('asked for 4');
    await expect(t.id('settlement-propose')).toHaveText('Send counter-offer');
    await whole(page);
    await shot(page, size, '08-loser-counter-offer');
    await t.id('answer-back').click();
    await expect(t.id('answer-accept')).toBeEnabled();
    expect(await t.orders()).toEqual([]);
  });

  // The offer the maintainer could not read (#5029): a payment for the one city they took.
  test('a payment for one city, in one line', async ({ page }) => {
    const t = await table(page, { seat: 'loser', held: 1, free: 2, gold: 700, edit: (s, held) => {
      demands(s, held);
      const offer = s.diplomacy.proposals[0] as { settlement: { cities: number[]; concession: object } };
      offer.settlement.cities = [];
      offer.settlement.concession = { payer: loser, recipient: winner, gold: 521, resource: { resource: 'Niter', amount: 10 }, at_once: true };
    } }, { mode: 'offer', id: 901 });
    await expect(t.id('offer-deal')).toHaveText('You pay 521 Gold and 10 Niter to get Dresden back.');
    await expect(t.id('answer-accept')).toBeEnabled();
    await whole(page, true);
    await shot(page, size, '07c-a-payment-for-one-city');
  });

  test('an offer that pays you to hand a city back says what you get for it (#5029)', async ({ page }) => {
    const t = await table(page, { seat: 'loser', held: 2, free: 2, lost: [9], gold: 700, edit: (s, held) => {
      demands(s, held);
      const offer = s.diplomacy.proposals[0] as { settlement: { claims: object[]; concession: object } };
      offer.settlement.claims = [...offer.settlement.claims, { city: 9, legal: winner, holder: loser }].sort((a, b) => (a as { city: number }).city - (b as { city: number }).city);
      offer.settlement.concession = { payer: winner, recipient: loser, gold: 180 };
    } }, { mode: 'offer', id: 901 });
    await expect(t.id('offer-deal')).toHaveText(/^You give back \w+ to get \w+ back and receive 180 Gold\.$/);
    await expect(t.id('answer-accept')).toBeEnabled();
    for (const part of ['.pt-pay', '.pt-risk', '.pt-foot']) await expect(t.at.locator(part)).toBeInViewport({ ratio: 1 });
    await shot(page, size, '07d-a-city-back-and-a-payment');
  });

  test('eleven cities scroll, and nothing else does', async ({ page }) => {
    const t = await table(page, { held: 11 });
    await t.city(0);
    await coal(t);
    await t.ready();
    await whole(page);
    const list = t.at.locator('.pt-cities');
    if (size.height === 600) {
      // The bar has its own strip beside the switches, and half a row shows that the list goes on.
      expect(await list.evaluate((el: HTMLElement) => [el.scrollHeight > el.clientHeight, el.offsetWidth - el.clientWidth])).toEqual([true, 11]);
      const row = await list.locator('.pt-city').first().evaluate((el) => el.getBoundingClientRect().height), rows = (await list.evaluate((el) => el.clientHeight)) / row;
      expect(rows % 1).toBeGreaterThan(0.3); expect(rows % 1).toBeLessThan(0.7);
    }
    await shot(page, size, '09-eleven-cities');
    await t.city(10);
    await expect(t.id('settle-count')).toHaveText('2 kept, 9 go back');
  });

  test('both sides hold cities, and one is free', async ({ page }) => {
    const t = await table(page, { held: 3, free: 2, known: true, lost: [9] });
    await t.city(0);
    await coal(t);
    await t.ready();
    await whole(page);
    await shot(page, size, '10-both-sides-hold-cities');
  });

  test('two empires on the other side', async ({ page }) => {
    const t = await table(page, { held: 6, edit: allied });
    const gold = t.id('pay-gold').locator('input');
    // Germany gets the most cities back, so it is asked first.
    await expect(t.id(`pay-between-${loser}-${winner}`)).toHaveAttribute('aria-pressed', 'true');
    await t.id(`pay-between-${ally}-${winner}`).click();
    await gold.fill('40');
    await gold.blur();
    await t.ready();
    // Byzantium pays, so the answer is its own.
    await expect(t.id('deal-verdict')).toBeVisible();
    await whole(page);
    await shot(page, size, '13-two-empires');
    await t.id('settlement-propose').click();
    expect(await t.orders()).toMatchObject([{ type: 'ProposeSettlement', to: loser, concession: { payer: ally, recipient: winner, gold: 40 } }]);
  });

  test('a human opponent', async ({ page }) => {
    const t = await table(page, {});
    // A solo game has no second player: say that one leads them, as an online game does.
    await page.evaluate((id) => { const g = (window as unknown as { legatum: typeof useGame }).legatum; g.setState({ views: g.getState().views!.map((v) => ({ ...v, players: v.players.map((p) => (p.id === id ? { ...p, is_human: true } : p)) })) }); }, loser);
    await t.city(0);
    await t.id('pay-coal').click();
    await t.id('pay-resource').locator('input').fill('4');
    await t.id('pay-gold').locator('input').fill('100');
    await t.id('pay-gold').locator('input').blur();
    await t.ready();
    await expect(t.at.locator('.pt-lock')).toHaveCount(0);
    await expect(t.at.locator('.pt-foot')).toContainText('Another player leads');
    await whole(page);
    await shot(page, size, '11-human-opponent');
  });
});
