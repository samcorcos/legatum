// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../../store';
import type { PlayerView } from '../../types';
import { PromotionTray } from './PromotionTray';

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

it("a tap on one of the Rust map's own buttons is not a tap on the map", () => {
  show(RUST);
  send('button', 'pointerdown');
  send('button', 'pointerup');
  expect(putOff()).toBe(false);
});
