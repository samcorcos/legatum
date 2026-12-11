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
import { defaultVeteranName } from '../promotion';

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
  expect(modal?.textContent).not.toContain('+20 health');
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

it('moves focus into the modal on open, traps Tab/Shift+Tab, and restores prior focus on dismiss', async () => {
  const { client, view } = await makeFixture();
  const trigger = document.createElement('button');
  trigger.textContent = 'Outside trigger';
  document.body.appendChild(trigger);
  trigger.focus();
  expect(document.activeElement).toBe(trigger);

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
  const firstChoice = container.querySelector<HTMLButtonElement>('[data-testid="promo-modal-choice-Bulwark"]')!;
  const dismissBtn = container.querySelector<HTMLButtonElement>('[data-testid="promo-modal-dismiss"]')!;
  expect(document.activeElement).toBe(firstChoice);

  // Shift+Tab from the first focusable wraps to the last (Later button).
  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true }));
  });
  expect(document.activeElement).toBe(dismissBtn);

  // Tab from the last focusable wraps back to the first perk choice.
  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true }));
  });
  expect(document.activeElement).toBe(firstChoice);

  // Esc dismisses and restores focus to the prior trigger element.
  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
  expect(document.activeElement).toBe(trigger);
  trigger.remove();
});

it('does not steal 1/2/Esc keys when a native <dialog open> or higher overlay sits on top', async () => {
  const { client, view } = await makeFixture();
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

  // Open a native modal <dialog open> (e.g., How to Play / Settings) on top.
  const topDialog = document.createElement('dialog');
  topDialog.setAttribute('open', '');
  document.body.appendChild(topDialog);

  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(container.querySelector('[data-testid="promotion-modal"]')).not.toBeNull();
  topDialog.remove();

  // Stack another [data-game-overlay] after the modal in DOM order.
  const topOverlay = document.createElement('div');
  topOverlay.setAttribute('data-game-overlay', '');
  document.body.appendChild(topOverlay);

  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '2', bubbles: true }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(container.querySelector('[data-testid="promotion-modal"]')).not.toBeNull();
  topOverlay.remove();
});

it('does not steal focus or keys when a higher-z-index overlay renders earlier in DOM order, then takes ownership when it closes', async () => {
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

  // Mount a higher-z-index UnitIntro-style overlay BEFORE PromotionModal in DOM order.
  const earlierOverlay = document.createElement('section');
  earlierOverlay.setAttribute('data-game-overlay', '');
  earlierOverlay.setAttribute('data-testid', 'unit-intro');
  earlierOverlay.style.zIndex = '90';
  const introBtn = document.createElement('button');
  introBtn.textContent = 'Continue';
  earlierOverlay.appendChild(introBtn);
  document.body.insertBefore(earlierOverlay, container);
  introBtn.focus();

  act(() => root.render(<PromotionModal />));
  expect(container.querySelector('[data-testid="promotion-modal"]')).not.toBeNull();
  // PromotionModal must NOT steal focus from the covering overlay.
  expect(document.activeElement).toBe(introBtn);

  // Keys 1, 2, Escape must NOT be handled by the covered PromotionModal.
  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '2', bubbles: true }));
    window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(container.querySelector('[data-testid="promotion-modal"]')).not.toBeNull();

  // Removing the covering overlay hands focus and shortcut ownership to PromotionModal.
  await act(async () => {
    earlierOverlay.remove();
    await Promise.resolve();
  });
  const firstChoice = container.querySelector<HTMLButtonElement>('[data-testid="promo-modal-choice-Bulwark"]')!;
  expect(document.activeElement).toBe(firstChoice);

  act(() => {
    window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true }));
  });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' });
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
});

it('offers the regimental name with the third perk, and queues a rename only when the player types a new one', async () => {
  const { client, view, unit } = await makeFixture();
  unit.level = 3;
  unit.xp = 120;
  unit.promotions = ['Bulwark', 'HoldTheLine'];
  unit.promotion_choices = ['Stalwart', 'Vanguard'];
  const other: UnitView = { ...structuredClone(unit), id: unit.id + 100 };
  view.units.push(other);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });

  act(() => root.render(<PromotionModal />));
  const input = () => container.querySelector<HTMLInputElement>('[data-testid="promo-modal-name-input"]')!;
  expect(container.textContent).toContain('Name this veteran');
  expect(input().value).toBe(defaultVeteranName('India', 'Melee', unit.id));

  // Keeping the default queues no rename (the core names the unit itself).
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true })); });
  expect(useGame.getState().orders[0]!.some((o) => o.type === 'RenameUnit')).toBe(false);

  // The next veteran gets its own default; a typed name rides along with the perk.
  expect(input().value).toBe(defaultVeteranName('India', 'Melee', other.id));
  act(() => {
    const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
    setter.call(input(), '  The   Iron Wall ');
    input().dispatchEvent(new Event('input', { bubbles: true }));
  });
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="promo-modal-choice-Vanguard"]')!.click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RenameUnit', unit: other.id, name: 'The Iron Wall' });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'PromoteUnit', unit: other.id, perk: 'Vanguard' });
});

it('asks for no name before the third perk', async () => {
  const { client, view } = await makeFixture();
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  expect(container.querySelector('[data-testid="promo-modal-name"]')).toBeNull();
});

it('Esc in the name field puts the popup off, and the typed name is still there when it comes back', async () => {
  const { client, view, unit } = await makeFixture();
  unit.level = 3; unit.xp = 120; unit.promotions = ['Bulwark', 'HoldTheLine']; unit.promotion_choices = ['Stalwart', 'Vanguard'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  const input = () => container.querySelector<HTMLInputElement>('[data-testid="promo-modal-name-input"]')!;
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input(), 'Old Guard');
    input().dispatchEvent(new Event('input', { bubbles: true }));
  });
  act(() => { input().dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
  act(() => useGame.getState().nextDecision(true));
  expect(input().value).toBe('Old Guard');
});

it('starts from a name queued on the unit card, keeps it on a plain perk pick, and drops an older draft', async () => {
  const { client, view, unit } = await makeFixture();
  unit.level = 3; unit.xp = 120; unit.promotions = ['Bulwark', 'HoldTheLine']; unit.promotion_choices = ['Stalwart', 'Vanguard'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  const input = () => container.querySelector<HTMLInputElement>('[data-testid="promo-modal-name-input"]')!;
  // A draft typed, then the popup put off.
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!.call(input(), 'Old Draft');
    input().dispatchEvent(new Event('input', { bubbles: true }));
  });
  act(() => { input().dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
  // The unit card queues a different name.
  act(() => useGame.setState({ orders: [[{ type: 'RenameUnit', unit: unit.id, name: 'Card Name' }]] }));
  act(() => useGame.getState().nextDecision(true));
  expect(input().value).toBe('Card Name');
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="promo-modal-choice-Stalwart"]')!.click());
  const renames = useGame.getState().orders[0]!.filter((o) => o.type === 'RenameUnit');
  expect(renames).toEqual([{ type: 'RenameUnit', unit: unit.id, name: 'Card Name' }]);
});
