// @vitest-environment happy-dom
// The phone's empire page and offer sheet (02-spec.md, section 11) on a fixture game with deals: Give Gold in place with
// its forecast and its queued line's own Cancel; Make a deal opens the deal table; an offer awaiting your answer is a
// bordered row whose Answer opens the sheet, and Accept queues the answer. Back from the empire returns to the race.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FixtureClient, meetAll } from '../../../test/fixtureEngine';
import { useGame } from '../../../store';
import type { PeaceProposal } from '../../../types';
import { RaceLayer } from './RaceLayer';

let container: HTMLDivElement, root: Root;
async function start(proposals: PeaceProposal[] = []) {
  const client = new FixtureClient();
  const setup = await client.standardSetup('700040', 'India', 'Byzantium', 'Ada', 'Bo');
  setup.deals = true;
  await client.newGame(setup);
  const s = client.debugState();
  meetAll(s);
  s.diplomacy!.proposals = proposals;
  for (const p of s.players) p.gold = 120;
  const view = client.view(0);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, vpExpanded: true, diplomacyOpen: true, diplomacyTeam: 1 });
  act(() => root.render(<RaceLayer view={view} />));
  return view;
}
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div')); root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => { act(() => root.unmount()); container.remove(); vi.unstubAllGlobals(); });
const $ = <T extends HTMLElement = HTMLButtonElement>(id: string) => document.querySelector<T>(`[data-testid="${id}"]`);
const orders = () => useGame.getState().orders[0];

it('Give Gold opens in place, forecasts what you keep, queues the gift with its own Cancel', async () => {
  const view = await start();
  const leader = view.players.find((p) => p.team === 1)!.id;
  expect($('empire-page')).toBeTruthy();
  // The race stays under the empire's page, so back returns to it.
  expect($('race-page')).toBeTruthy();
  act(() => $('give-gold-open')!.click());
  expect($('gift-forecast')!.textContent).toContain('You keep 70.');
  act(() => $('give-gold')!.click());
  expect(orders()).toEqual([{ type: 'GiveGold', to: leader, amount: 50 }]);
  const queued = $('gift-queued')!;
  expect(queued.textContent).toContain('Gift of 50 Gold');
  act(() => queued.querySelector('button')!.click());
  expect(orders()).toEqual([]);
});

it('Make a deal opens the deal table; back returns to the race', async () => {
  await start();
  const deal = $('make-deal')!;
  expect(deal.disabled).toBe(false);
  expect(deal.classList.contains('pri')).toBe(true);
  act(() => deal.click());
  expect(useGame.getState().diplomacyTakeover).toMatchObject({ mode: 'deal', team: 1 });
  act(() => $('empire-back')!.click());
  expect(useGame.getState().diplomacyOpen).toBe(false);
  expect(useGame.getState().vpExpanded).toBe(true);
});

it('an offer waiting is a bordered row; Answer opens the sheet; Accept queues the answer', async () => {
  const offer: PeaceProposal = { id: 7, kind: 'OpenBorders', from: 1, to: 0, proposer: 1, created_turn: 1, respond_by: 3, relation_version: 0, gold: 0 };
  await start([offer]);
  expect($('empire-offer')!.textContent).toContain('offers Open Borders');
  // Answering is the one filled action while the offer waits; Make a deal steps back.
  expect($('make-deal')!.classList.contains('pri')).toBe(false);
  act(() => $('empire-answer')!.click());
  const sheet = $('offer-sheet')!;
  expect(sheet.querySelector('h2')!.textContent).toMatch(/Open Borders/);
  expect(sheet.querySelectorAll('.m-btn.pri')).toHaveLength(1);
  expect($('offer-counter')).toBeTruthy();
  act(() => $('offer-accept')!.click());
  expect(orders()).toContainEqual(expect.objectContaining({ type: 'RespondToProposal', proposal: 7, accept: true }));
});
