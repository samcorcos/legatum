// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import { PromotionTray, usePromotionOffer } from './PromotionTray';

const view = { me: 0, turn: 3, finished: false, players: [{ id: 0, team: 0, faction: 'Rome' }] } as unknown as PlayerView;
const unit = { id: 4, owner: 0, kind: 'Spearman', promotions: [], promotion_choices: ['Bulwark', 'Shock'] as ['Bulwark', 'Shock'] };
let root: Root;

/** The tray beside a map: the ordinary one is the canvas itself, the Rust one a wrapper that also holds buttons. */
function show(map: string) {
  document.body.innerHTML = `<div class="game">${map}<div id="tray"></div></div>`;
  root = createRoot(document.getElementById('tray')!);
  useGame.setState({ ...useGame.getInitialState(), views: [view], seat: 0 }, true);
  act(() => root.render(<PromotionTray unit={unit} view={view} />));
}
const send = (selector: string, type: string, x = 50) =>
  document.querySelector(selector)!.dispatchEvent(new PointerEvent(type, { clientX: x, clientY: 50, pointerId: 1, isPrimary: true, bubbles: true }));
const putOff = () => useGame.getState().promotionModalDismissed[view.me] === view.turn;

const ORDINARY = '<canvas class="map-canvas" data-game-map></canvas>';
const RUST = '<div id="rust" data-game-map><canvas class="map-canvas"></canvas><button>Compass</button></div>';

beforeEach(() => { vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true); });
afterEach(() => {
  act(() => root.unmount());
  document.body.innerHTML = '';
  useGame.setState(useGame.getInitialState(), true);
  vi.unstubAllGlobals();
});

// The Rust map's wrapper captures the pointer, so the lift lands on it and not on the canvas.
it.each([['ordinary', ORDINARY, 'canvas'], ['Rust', RUST, '#rust']])('a tap on the %s map puts the choice off, a drag does not', (_, map, lifted) => {
  show(map);
  send('canvas', 'pointerdown');
  send(lifted, 'pointerup', 90);
  expect(putOff()).toBe(false);
  send('canvas', 'pointerdown');
  send(lifted, 'pointerup');
  expect(putOff()).toBe(true);
});

it('opens for a garrison held in a captured city, and lets go of it once its perk is chosen', async () => {
  const held = { ...unit, pos: { q: 1, r: 1 }, occupation_lock: 1 } as unknown as PlayerView['units'][number];
  const v = { ...view, units: [held], cities: [], aircraft: [] } as unknown as PlayerView;
  document.body.innerHTML = '<div id="tray"></div>';
  root = createRoot(document.getElementById('tray')!);
  const editOrders = vi.fn();
  useGame.setState({ ...useGame.getInitialState(), views: [v], orders: [[]], errors: [[]], ready: [false], seat: 0, editOrders, jumpTo: vi.fn() }, true);
  // As the phone's shell shows it: only for the selected unit.
  function Shell() {
    const selected = useGame((s) => s.selection)?.id === held.id ? held : undefined;
    return usePromotionOffer(selected, v) ? <PromotionTray unit={held} view={v} /> : null;
  }
  act(() => root.render(<Shell />));
  expect(document.querySelector('[data-testid="promotion-tray"]')).toBeNull();
  act(() => useGame.getState().openDecision({ kind: 'promotion', id: held.id, label: '' }));
  expect(useGame.getState().error).toBeNull();
  expect(document.querySelector('[data-testid="promo-tray-note"]')!.textContent).toBe('Free. Kept when it upgrades.');
  act(() => document.querySelector<HTMLElement>('[data-testid="promo-choice-Shock"]')!.click());
  act(() => document.querySelector<HTMLElement>('[data-testid="promo-choose"]')!.click());
  expect(editOrders).toHaveBeenCalledTimes(1);
  expect(useGame.getState().selection).toBeNull();
});

it("a tap on one of the Rust map's own buttons is not a tap on the map", () => {
  show(RUST);
  send('button', 'pointerdown');
  send('button', 'pointerup');
  expect(putOff()).toBe(false);
});
