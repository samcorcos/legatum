import { beforeEach, expect, it, vi } from 'vitest';
import { useGame } from '../store';
import type { Order, PlayerView } from '../types';
import { placeCard } from '../map/placeCard';
import { applyTap, cardAnchorOf, selectAt, turnOf } from './input';

vi.mock('../commands', () => ({ issueMapMove: vi.fn(), moveSelected: vi.fn(), rangedSelected: vi.fn() }));
const commands = await import('../commands');

const at = { q: 3, r: 4 };
const unit = (id: number, owner: number, military = true) => ({ id, owner, pos: at, military, occupation_lock: null });
const view = {
  me: 0, turn: 9, width: 10, height: 10, finished: false, players: [], aircraft: [],
  tiles: Array.from({ length: 100 }, () => ({ explored: true })),
  units: [unit(1, 0), unit(2, 0, false), unit(5, 1)],
  cities: [{ id: 7, owner: 0, pos: at }],
} as unknown as PlayerView;
const tap = { unit: 1, seat: 0, turn: 9, mode: 'normal' as const, target: { q: 5, r: 5 } };

beforeEach(() => {
  vi.clearAllMocks();
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ views: [view], seat: 0, orders: [[{ type: 'SkipUnit', unit: 2 } as Order]] });
});

it('hands the worker the seat’s orders, what is in hand (an aircraft too) and the pickers, and no hover on a touch screen', () => {
  useGame.setState({ selection: { kind: 'unit', id: 1 } });
  expect(turnOf(useGame.getState(), { tap, hover: at, touch: false, drag: at, stops: true })).toEqual({
    orders: [{ type: 'SkipUnit', unit: 2 }], selected: { kind: 'unit', id: 1 }, tap, hover: at, mode: 'normal', touch: false,
    drag: at, stops: true, ping: false,
    air: { plane: null, what: null, hover: null }, improve: null, place: null, buys: [], wings: [], errors: [], tags: [],
  });
  // An order that will fail is named by its index, so the worker draws no line for it and marks its unit.
  useGame.setState({ errors: [[{ index: 0, message: 'No.' }]] });
  expect(turnOf(useGame.getState(), { tap, hover: at, touch: false }).errors).toEqual([0]);
  // Outside the phone shell, or with no game client to forecast, no target tags.
  expect(turnOf(useGame.getState(), { tap, hover: at, touch: true }, true).tags).toEqual([]);
  expect(turnOf(useGame.getState(), { tap, hover: at, touch: true }).hover).toBeNull();
  useGame.setState({ selection: { kind: 'air', id: 3 }, air: { plane: 3, what: 'strike', hover: null } });
  expect(turnOf(useGame.getState(), { tap: null, hover: null, touch: false })).toMatchObject({ selected: { kind: 'air', id: 3 }, air: { plane: 3, what: 'strike' } });
  // Watching the game: nothing to order.
  useGame.setState({ observer: { ...useGame.getState().observer, active: true } });
  expect(turnOf(useGame.getState(), { tap, hover: null, touch: false, drag: at })).toMatchObject({ orders: [], tap: null, drag: null });
});

it('cycles a tile as the ordinary map does: your military first, then your other units, the city, then the rest', () => {
  const picks = [];
  for (let i = 0; i < 5; i++) {
    selectAt(at);
    picks.push(useGame.getState().selection);
  }
  expect(picks).toEqual([
    { kind: 'unit', id: 1 }, { kind: 'unit', id: 2 }, { kind: 'city', id: 7 }, { kind: 'unit', id: 5 }, { kind: 'unit', id: 1 },
  ]);
  selectAt({ q: 0, r: 0 });
  expect(useGame.getState().selection).toBeNull();
});

it('carries out the worker’s answer through the same commands as the ordinary map', () => {
  expect(applyTap({ action: 'preview', order: tap }, tap.target)).toBe(tap);
  const move: Order = { type: 'MoveUnitPath', unit: 1, to: tap.target, path: [{ q: 4, r: 4 }, tap.target] };
  expect(applyTap({ action: 'order', order: move }, tap.target)).toBeNull();
  expect(commands.issueMapMove).toHaveBeenCalledWith(move);
  applyTap({ action: 'order', order: { type: 'RangedAttack', unit: 1, target: tap.target } }, tap.target);
  expect(commands.rangedSelected).toHaveBeenCalledWith(tap.target);
  applyTap({ action: 'peaceful' }, tap.target);
  applyTap({ action: 'clear' }, at);
  expect(commands.moveSelected).toHaveBeenNthCalledWith(1, tap.target);
  expect(commands.moveSelected).toHaveBeenNthCalledWith(2, at);
  applyTap({ action: 'unreachable' }, tap.target);
  expect(useGame.getState().error).toBe("It can't get there.");
  applyTap({ action: 'select' }, at);
  expect(useGame.getState().selection).toEqual({ kind: 'unit', id: 1 });
});

it('a tile picker takes the tap first: a wonder’s lit site is picked, and drawn lit with the hovered tile', () => {
  const site = { q: 4, r: 4 };
  const wonder = { kind: 'Wonder', building: 'Colosseum', tile: site };
  const city = { id: 7, owner: 0, pos: at, name: 'Bern', detail: { options: [{ item: wonder }], producing: null, production_queue: [] } };
  useGame.setState({
    views: [{ ...view, cities: [city] } as unknown as PlayerView],
    selection: { kind: 'city', id: 7 },
    place: { city: 7, building: 'Colosseum', intent: 'build', pick: null } as never,
  });
  expect(turnOf(useGame.getState(), { tap: null, hover: site, touch: false }).place).toMatchObject({ candidates: [site], hover: site });
  selectAt(site);
  expect(useGame.getState().place?.pick).toEqual(site);
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: 7 });
});

it('keeps a hover card off the lit picker tiles, as off the banners, but not off the hovered tile itself', () => {
  // Tiles 60 px apart in a row; a tile's box is 30 px about its centre.
  const toScreen = (h: { q: number; r: number }) => ({ x: 300 + h.q * 60, y: 300 + h.r * 60 });
  const hover = { q: 0, r: 0 };
  const lit = [{ q: 0, r: 0 }, { q: 2, r: 0 }, { q: 3, r: 0 }, { q: 4, r: 0 }];
  const anchor = cardAnchorOf(hover, toScreen, 30, {
    panels: [], banners: [{ x: 10, y: 20, w: 80, h: 30 }], picks: lit, unit: null, steps: null,
  });
  expect(anchor).toMatchObject({ x: 300, y: 300, r: 30, avoid: [], banners: [{ left: 10, top: 20, right: 90, bottom: 50 }] });
  expect(anchor.picks).toEqual([
    { left: 390, top: 270, right: 450, bottom: 330 },
    { left: 450, top: 270, right: 510, bottom: 330 },
    { left: 510, top: 270, right: 570, bottom: 330 },
  ]);
  // The card would stand right of the tile, over the lit tiles: it goes where it covers none.
  const size = { width: 180, height: 120 };
  const area = { left: 0, top: 56, right: 1000, bottom: 600 };
  const hits = (c: { left: number; top: number }, b: { left: number; top: number; right: number; bottom: number }) =>
    c.left < b.right && c.left + size.width > b.left && c.top < b.bottom && c.top + size.height > b.top;
  const free = placeCard(anchor, size, area, [], {});
  expect(anchor.picks!.some((b) => hits(free, b))).toBe(true);
  const kept = placeCard(anchor, size, area, anchor.avoid, { banners: anchor.banners, picks: anchor.picks });
  expect(anchor.picks!.some((b) => hits(kept, b))).toBe(false);
});

it('anchors a hover card clear of the selected unit and over little of the route it forecasts', () => {
  const toScreen = (h: { q: number; r: number }) => ({ x: h.q * 10, y: h.r * 10 });
  const anchor = cardAnchorOf({ q: 9, r: 0 }, toScreen, 5, {
    panels: [{ left: 0, top: 0, right: 50, bottom: 50 }], banners: [], picks: [], unit: { q: 1, r: 0 },
    steps: [{ q: 3, r: 0 }, { q: 6, r: 0 }, { q: 9, r: 0 }],
  });
  expect(anchor.unit).toEqual({ left: 5, top: -5, right: 15, bottom: 5 });
  expect(anchor.route).toEqual({ from: { x: 10, y: 0 }, tiles: [{ left: 25, top: -5, right: 35, bottom: 5 }, { left: 55, top: -5, right: 65, bottom: 5 }] });
  expect(anchor.avoid).toEqual([{ left: 0, top: 0, right: 50, bottom: 50 }]);
});

it('appends resting aircraft for the painted map without moving editable orders', () => {
  const aircraft = (['Fighter', 'Bomber'] as const).map((kind, id) => ({ kind, id, hp: 50, city: 7, owner: 0 }));
  useGame.setState({ views: [{ ...view, aircraft }], airHeld: { 0: { turn: 9, planes: [], healing: [0, 1] } } });
  expect(turnOf(useGame.getState(), { tap, hover: null, touch: false }).orders).toEqual([
    { type: 'SkipUnit', unit: 2 }, { type: 'AirHeal', plane: 0 }, { type: 'AirHeal', plane: 1 },
  ]);
});
