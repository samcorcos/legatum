// @vitest-environment happy-dom
import { act, useEffect, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { Cinematic } from '../celebrate/Cinematic';
import { PromotionModal } from './PromotionModal';
import { FixtureClient } from '../test/fixtureEngine';
import { RemoteClient } from '../remote';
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
  vi.restoreAllMocks();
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
  expect(modal?.textContent).toContain('Free action: this unit still acts this turn.');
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

it('promises a name with the third perk and queues no rename: the core names the unit from its battle record', async () => {
  const { client, view, unit } = await makeFixture();
  unit.level = 3;
  unit.xp = 120;
  unit.promotions = ['Bulwark', 'HoldTheLine'];
  unit.promotion_choices = ['Stalwart', 'Vanguard'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  expect(container.querySelector('[data-testid="promo-modal-name"]')!.textContent).toContain('names the unit after its battles');
  expect(container.querySelector('input')).toBeNull();
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true })); });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'PromoteUnit', unit: unit.id, perk: 'Stalwart' });
  expect(useGame.getState().orders[0]!.some((o) => o.type === 'RenameUnit')).toBe(false);
});

it('promises no name before the third perk', async () => {
  const { client, view } = await makeFixture();
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  expect(container.querySelector('[data-testid="promo-modal-name"]')).toBeNull();
});

it('with a land veteran and an aircraft both ready, shows the one This Turn named and queues that id', async () => {
  const { client, view, unit } = await makeFixture();
  unit.id = 40;
  const city = view.cities.find((c) => c.owner === view.me)!;
  view.aircraft = [{ id: 20, owner: view.me, kind: 'Bomber', city: city.id, hp: 100, level: 1, xp: 10, promotions: [], promotion_choices: ['DiveBomber', 'PrecisionBombing'] }];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  // Land veterans come first, in the popup as on This Turn.
  const decisions = pendingDecisions(view, [], []).filter((d) => d.kind === 'promotion');
  expect(decisions.map((d) => d.kind === 'promotion' && d.id)).toEqual([40, 20]);
  expect(container.querySelector('[data-testid="promo-modal-choice-Bulwark"]')).not.toBeNull();
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();

  // Following the aircraft's prompt opens the aircraft's choices, not the land unit's.
  act(() => useGame.getState().openDecision(decisions[1]!));
  expect(container.querySelector('[data-testid="promo-modal-choice-DiveBomber"]')).not.toBeNull();
  expect(container.querySelector('[data-testid="promo-modal-choice-Bulwark"]')).toBeNull();
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true })); });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'PromoteUnit', unit: 20, perk: 'DiveBomber' });
  expect(useGame.getState().orders[0]!.some((o) => o.type === 'PromoteUnit' && o.unit === 40)).toBe(false);

  // Then the land unit's prompt shows its own choices.
  act(() => useGame.getState().openDecision(decisions[0]!));
  expect(container.querySelector('[data-testid="promo-modal-choice-Bulwark"]')).not.toBeNull();
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: '2', bubbles: true })); });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'PromoteUnit', unit: 40, perk: 'Shock' });
});

it('promotes a garrison held in a captured city without the refusal notice, then lets go of it', async () => {
  const { client, view, unit } = await makeFixture();
  const city = view.cities.find((c) => c.owner === view.me)!;
  const held: UnitView = { ...structuredClone(unit), id: unit.id + 100, pos: city.pos, occupation_lock: view.players.find((p) => p.id !== view.me)!.id, promotion_choices: ['HeavyArmour', 'Breakthrough'] };
  view.units.push(held);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  const prompt = () => pendingDecisions(view, useGame.getState().orders[0]!, []).find((d) => d.kind === 'promotion' && d.id === held.id)!;

  // Its prompt shows its own perks, not the first veteran's, and claims no other action for it.
  act(() => useGame.getState().openDecision(prompt()));
  expect(useGame.getState().error).toBeNull();
  expect(container.querySelector('[data-testid="promo-modal-choice-HeavyArmour"]')).not.toBeNull();
  expect(container.querySelector('.promo-free-note')!.textContent).toBe('Free action.');

  // Later lets go of it, as orders on it are refused.
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
  expect(useGame.getState().selection).toBeNull();

  act(() => useGame.getState().openDecision(prompt()));
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true })); });
  expect(useGame.getState().orders[0]).toEqual([{ type: 'PromoteUnit', unit: held.id, perk: 'HeavyArmour' }]);
  expect(useGame.getState().selection).toBeNull();
  // The fixture's engine doesn't know this added unit, so only the refusal itself is ruled out.
  expect(useGame.getState().error ?? '').not.toContain('until Peace');
});

it('leaves focus on the film that mounts in the same update as promotion activation', async () => {
  const { client, view } = await makeFixture();
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });

  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(() => {});
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockResolvedValue();

  // Like the celebration provider, publish the card after the initial commit.
  function Report() {
    const [playing, setPlaying] = useState(false);
    useEffect(() => { setPlaying(true); }, []);
    return <>
      {playing && <section data-game-overlay data-testid="unit-intro">
        <Cinematic src="unit.mp4" title="Unit" done={() => setPlaying(false)} />
      </section>}
      <PromotionModal />
    </>;
  }

  const focused: EventTarget[] = [];
  container.addEventListener('focusin', (event) => { if (event.target) focused.push(event.target); });
  await act(async () => root.render(<Report />));
  const skip = container.querySelector<HTMLButtonElement>('[data-testid="unit-intro"] button')!;
  const perk = container.querySelector<HTMLButtonElement>('[data-testid="promo-modal-choice-Bulwark"]')!;
  expect(document.activeElement).toBe(skip);
  expect(focused).not.toContain(perk);
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', bubbles: true })); });
  expect(document.activeElement).toBe(skip);
  expect(useGame.getState().orders[0]).toEqual([]);

  await act(async () => { skip.click(); });
  expect(document.activeElement).toBe(perk);
});

it("closes once an online connection is over, so the banner's Rejoin leads, and comes back with the connection", async () => {
  const { view } = await makeFixture();
  const net = { status: { mode: 'server' as const, has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'reconnecting' as const };
  useGame.setState({ client: new RemoteClient(0, 'Ada'), net, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, introSeats: [] });
  act(() => root.render(<PromotionModal />));
  const modal = () => container.querySelector('[data-testid="promotion-modal"]');
  expect(modal()).not.toBeNull();
  for (const conn of ['closed', 'taken'] as const) {
    act(() => useGame.setState({ net: { ...net, conn } }));
    expect(modal()).toBeNull();
    act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: '1', bubbles: true })); });
    expect(useGame.getState().orders[0]).toEqual([]);
  }
  act(() => useGame.setState({ net: { ...net, conn: 'open' } }));
  expect(modal()).not.toBeNull();
});

it('clears stale promotionModalOpen when no promotions remain so a dismissed turn never spuriously reopens (#3256)', async () => {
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

  // Dismiss for this turn via Esc.
  act(() => { window.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true })); });
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
  expect(useGame.getState().promotionModalDismissed[view.me]).toBe(view.turn);

  // Force-open via TurnBar / UnitPanel.
  act(() => useGame.setState({ promotionModalOpen: true }));
  expect(container.querySelector('[data-testid="promotion-modal"]')).not.toBeNull();

  // Unit is promoted externally (orders updated outside PromotionModal) -> unpicked becomes empty.
  act(() => useGame.setState({ orders: [[{ type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' }]] }));
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
  expect(useGame.getState().promotionModalOpen).toBe(false);

  // Later on the SAME dismissed turn, if the order is undone (unit becomes promotable again),
  // the modal must NOT spuriously pop back open from a stale promotionModalOpen=true flag.
  act(() => useGame.setState({ orders: [[]] }));
  expect(container.querySelector('[data-testid="promotion-modal"]')).toBeNull();
});
