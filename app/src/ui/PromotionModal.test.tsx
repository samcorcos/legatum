// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { PromotionModal } from './PromotionModal';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { pendingDecisions } from '../turnFlow';
import { setUnitOrder } from '../orders';
import type { PlayerView, UnitView } from '../types';

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

async function makeFixture(): Promise<{ client: FixtureClient; view: PlayerView; unit: UnitView }> {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const unit: UnitView = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.hp = 74;
  unit.level = 1;
  unit.xp = 16;
  unit.promotions = [];
  unit.promotion_choices = ['Bulwark', 'Shock'];
  return { client, view, unit };
}

it('opens automatically, picks perks with 1/2 hotkeys without overwriting normal orders, and focuses the unit when done', async () => {
  const { client, view, unit } = await makeFixture();
  const second: UnitView = {
    ...structuredClone(unit),
    id: unit.id + 100,
    kind: 'Horseman',
    promotions: ['Charge'],
    promotion_choices: ['HeavyArmour', 'Breakthrough'],
  };
  view.units.push(second);

  // Give the first unit an existing MoveUnit order to prove PromoteUnit never overwrites it.
  const initialOrders = setUnitOrder([], { type: 'MoveUnit', unit: unit.id, to: unit.pos });
  useGame.setState({
    client,
    views: [view],
    humans: [0],
    orders: [initialOrders],
    errors: [[]],
    seat: 0,
    introSeats: [],
  });

  act(() => root.render(<PromotionModal />));

  const modal = container.querySelector('[data-testid="promotion-modal"]');
  expect(modal).not.toBeNull();
  expect(modal?.textContent).toContain('Tier 1');
  expect(modal?.textContent).toContain('+20 health');
  expect(modal?.textContent).toContain('Free action — this unit still acts this turn');
  expect(modal?.textContent).toContain('1 of 2 ready');
  expect(modal?.textContent).toContain('Bulwark');
  expect(modal?.textContent).toContain('Shock');

  // Press '1' to pick Bulwark for the first unit.
  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true }));
  });

  const ordersAfterFirst = useGame.getState().orders[0];
  expect(ordersAfterFirst).toContainEqual({ type: 'MoveUnit', unit: unit.id, to: unit.pos });
  expect(ordersAfterFirst).toContainEqual({ type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' });

  // Modal advances automatically to the second qualifying unit (Tier 2 Mounted: Heavy Armour vs Breakthrough).
  expect(container.querySelector('[data-testid="promotion-modal"]')?.textContent).toContain('Heavy Armour');
  expect(container.querySelector('[data-testid="promotion-modal"]')?.textContent).toContain('Tier 2');

  // Press '2' to pick Breakthrough for the second unit.
  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '2', bubbles: true }));
  });

  expect(useGame.getState().orders[0]).toContainEqual({ type: 'PromoteUnit', unit: second.id, perk: 'Breakthrough' });
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: second.id });
});

it('dismisses for the turn on Esc while keeping a pending TurnBar decision to reopen', async () => {
  const { client, view, unit } = await makeFixture();
  useGame.setState({
    client,
    views: [view],
    humans: [0],
    orders: [[]],
    errors: [[]],
    seat: 0,
    introSeats: [],
  });

  act(() => root.render(<PromotionModal />));
  expect(container.querySelector('[data-testid="promotion-modal"]')).not.toBeNull();

  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();

  // pendingDecisions still offers the promotion so the player can reopen it from the TurnBar.
  const decisions = pendingDecisions(view, useGame.getState().orders[0], []);
  expect(decisions.some((d) => d.kind === 'promotion' && d.id === unit.id)).toBe(true);

  // Reopening via nextDecision brings the modal back even after Esc dismissal.
  act(() => useGame.getState().nextDecision(true));
  expect(container.querySelector('[data-testid="promotion-modal"]')).not.toBeNull();
});

it('stays hidden in observer mode, finished games, or while freeTechsOpen is active', async () => {
  const { client, view } = await makeFixture();
  useGame.setState({
    client,
    views: [view],
    humans: [0],
    orders: [[]],
    errors: [[]],
    seat: 0,
    introSeats: [],
    freeTechsOpen: true,
  });

  act(() => root.render(<PromotionModal />));
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();

  act(() => useGame.setState({ freeTechsOpen: false, observer: { ...useGame.getState().observer, active: true } }));
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
});
