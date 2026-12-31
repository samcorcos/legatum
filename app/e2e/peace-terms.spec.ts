// Why a War costs you, and why it ended (#4606): the weariness warning in This Turn, a Peace imposed on you, and one you
// signed. The save is a real war; the turn's events are laid over it and read by the app's own alarm logic.
import type { Page } from '@playwright/test';
import type { useGame } from '../src/store';
import { alarmsForTurn } from '../src/celebrate/alarms';
import type { Event, PeaceProposal, PlayerView } from '../src/types';
import { openGame, readSaveFile } from './autosave';
import { test, expect } from './fixtures';
import { INDIA_SPARTA, withFront } from './limitedWarSave';
import { SIZES } from './tour/helpers';

const SHOTS = process.env.LEGATUM_SHOTS;
type Store = { legatum: typeof useGame };
const viewOf = (page: Page) => page.evaluate(() => { const s = (window as unknown as Store).legatum.getState(); return s.views![s.seat]!; }) as Promise<PlayerView>;
const report = (page: Page, events: Event[], alarms: unknown[]) => page.evaluate(([events, alarms]) => {
  const s = (window as unknown as Store).legatum.getState(), own = <T,>(x: T, none: T) => s.views!.map((_, i) => (i === s.seat ? x : none));
  s.set({ report: { turn: s.views![s.seat]!.turn - 1, hash: 'terms', lines: own([], []), events: own(events, []), alarms: own(alarms, []) } as never, alarmSeen: [], alarmStep: {}, reportOpen: false, techOpen: false });
}, [events, alarms] as [Event[], unknown[]]);

for (const { name, width, height } of SIZES) test(`weariness and Peace say what they are (${name})`, async ({ page }) => {
  await page.setViewportSize({ width, height });
  const shot = async (label: string) => { if (SHOTS) { await page.waitForTimeout(800); await page.screenshot({ path: `${SHOTS}/${label}-${name}.png` }); } };
  const game = (JSON.parse(readSaveFile('sidebar-mid-t119.current.legatum.gz')) as { game: string }).game;
  await openGame(page, withFront(game, { ...INDIA_SPARTA, unitsLost: { mine: 3, theirs: 10 } }), { turn: 119 });
  const view = await viewOf(page);
  const front = view.diplomacy.limited!.wars![0]!, me = view.team, them = front.enemy;

  await report(page, [{ type: 'WarWearied', team: me, enemy: them, total: front.mine.total }], []);
  const card = page.getByTestId('weary-alert');
  await expect(card).toBeInViewport({ ratio: 1 });
  await expect(card).toContainText(`${view.diplomacy.limited!.gold_percent}% less Gold`);
  await shot('weary');
  await card.getByRole('button', { name: 'Peace talks' }).click();
  await expect(page.getByTestId('settle-no-deal')).toBeVisible();
  await shot('peace-table');
  await page.keyboard.press('Escape');

  await page.evaluate((team) => (window as unknown as Store).legatum.getState().set({ diplomacyOpen: true, diplomacyTeam: team, diplomacyTakeover: null }), them);
  await expect(page.locator('.diplomacy-weariness')).toContainText('War weariness');
  await shot('diplomacy');
  await page.evaluate(() => (window as unknown as Store).legatum.getState().set({ diplomacyOpen: false }));

  const mine = view.cities.filter((c) => c.owner === view.me).slice(0, 3), sparta = view.players.find((p) => p.team === them)!.id;
  const relation = { a: Math.min(me, them), b: Math.max(me, them), state: 'Peace' as const, security: null, effective_turn: view.turn, guarantee_until: view.turn + 10, version: 9, war_id: null, declarers: [] };
  const signed = (p: Partial<PeaceProposal>): Event => ({ type: 'ProposalAccepted', effective_turn: view.turn, proposal: { id: 1, kind: 'Peace', from: them, to: me, proposer: sparta, created_turn: view.turn - 1, respond_by: view.turn, relation_version: 1, ...p } });
  const row = (c: { id: number; name: string }, to: number) => ({ city: c.id, name: c.name, legal: view.me, holder: sparta, to });
  const settled: Event = { type: 'WarSettled', ceded: mine.slice(0, 2).map((c) => row(c, sparta)), returned: mine.slice(2).map((c) => row(c, view.me)) };
  const claims = mine.map((c) => ({ city: c.id, legal: view.me, holder: sparta })), cities = mine.slice(0, 2).map((c) => c.id);
  const modal = page.getByTestId('alarm-screen');
  for (const [kind, p] of [['peaceImposed', { settlement: { cities, claims, imposed: true, concession: { payer: view.me, recipient: sparta, gold: 180, resource: { resource: 'Coal', amount: 4 } } } }], ['peace', { settlement: { cities, claims }, gold: 40 }]] as const) {
    const paid: Event = { type: 'ConcessionDelivered', proposal: 1, from: view.me, to: sparta, gold: 100, gold_due: 180, resource: 'Coal', due: 4, paid: 4, first: true, through: view.turn + 29 };
    const events = [signed(p as Partial<PeaceProposal>), { type: 'PeaceEstablished', relation } as Event, settled, ...(kind === 'peaceImposed' ? [paid] : [])];
    await report(page, events, alarmsForTurn(events, view, view));
    await expect(modal).toHaveAttribute('data-alarm', kind);
    for (const c of mine) await expect(modal).toContainText(c.name);
    if (kind === 'peaceImposed') await expect(modal.getByText('100 of 180 Gold and the first 4 Coal')).toBeInViewport({ ratio: 1 });
    const button = modal.locator('.alarm-primary');
    await expect(button).toBeInViewport({ ratio: 1 });
    await expect(button).toContainText(kind === 'peaceImposed' ? 'Accept the terms' : 'Continue');
    await expect(modal).toContainText(kind === 'peaceImposed' ? 'you couldn’t refuse' : 'You accepted their');
    await shot(kind);
    await expect(modal).toHaveAttribute('data-armed', '');
    await button.click();
    await expect(modal).toHaveCount(0);
  }
});
