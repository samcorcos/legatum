// #4590: another empire's guard in a city gives way (core `occupation::make_way`), so a move there never asks for War on
// that empire. The click, the hover and the touch card agree, and the engine then does what they said.
// @vitest-environment happy-dom
import { act, cleanup, render, screen } from '@testing-library/react';
import { createRef } from 'react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { moveSelected } from './commands';
import { reachTiles } from './map/reach';
import { MapCards, useMapPreview } from './map/MapCards';
import { clearTouch, setTapPreview, useMapTouch } from './map/mapTouch';
import { useGame } from './store';
import { fromOffset, hexEq, neighbors, tileIndex, within } from './hex';
import { coreFixture } from './test/coreFixture';
import { createState, FixtureClient, idxOf, makeStandardSetup, meetAll, refreshVision, spawnUnit, blankMap } from './test/fixtureEngine';
import type { Hex, Order, Terrain, UnitKind } from './types';
import { forecastModel } from './forecastModel';
import { warPromptTerms } from './warPlate';
import { loadWasmModule } from './wasmClient';

type Relation = 'War' | 'Peace' | 'Alliance';
const at = fromOffset(8, 6);
const from = neighbors(at)[0];

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => { cleanup(); clearTouch(); useGame.setState(useGame.getInitialState(), true); });

/** Your Pikeman stands beside (at Peace, two tiles from) `owner`'s city at 0 health, which player 2's Spearman guards. Player 2 is allied with
 * `owner`: a guard's empire always is, and an Alliance whose members are at War with each other ends. */
function game(owner: number, withOwner: Relation, withGuard: Relation, ground: Terrain = 'Grassland', kind: UnitKind = 'Pikeman', health = 0) {
  const setup = makeStandardSetup('4590', 'Rome', 'Switzerland', 'Ada', 'Swiss envoy');
  setup.width = 20; setup.height = 12;
  setup.players = setup.players.slice(0, 3).map((p, id) => ({ ...p, faction: (['Rome', 'Switzerland', 'Athens'] as const)[id], team: id, is_human: true }));
  const s = createState(setup);
  blankMap(s, 'Grassland'); s.owner.fill(-1); s.tileCity.fill(-1); s.ruin.fill(0); s.wonder = undefined;
  s.terrain[idxOf(s, from)] = ground;
  s.units = []; s.nextUnitId = 0;
  const start = withOwner === 'Peace' ? fromOffset(8, 8) : from;
  s.cities = [...[0, 1, 2].map((o) => ({ owner: o, pos: fromOffset(2 + 7 * o, 1), hp: 200 })), { owner, pos: at, hp: health }].map((c, id) => ({ ...c, id, founder: c.owner, name: id === 3 ? 'Ostia' : `Home ${id}`,
    population: 3, food: 0, prod: 0, producing: null, bought: null, buildings: [], grownTiles: [], tilesClaimed: 0, isCapital: id < 3, foundedTurn: 1, resistance: 0 }));
  s.nextCityId = 4;
  for (const c of s.cities) for (const h of within(c.pos, 1)) { s.owner[idxOf(s, h)] = c.owner; s.tileCity[idxOf(s, h)] = c.id; }
  for (const r of s.diplomacy!.relations) {
    const pair = `${Math.min(r.a, r.b)}${Math.max(r.a, r.b)}`;
    r.state = pair === '01' ? withOwner : pair === '02' ? withGuard : owner === 1 ? 'Alliance' : 'War';
    if (r.state === 'Alliance') Object.assign(r, { version: 1, security: { id: 1, started_turn: 0, protected_until: 1 } });
  }
  const mine = spawnUnit(s, 0, kind, start, false).id;
  const guard = spawnUnit(s, 2, 'Spearman', at, false).id;
  for (const p of s.players) { p.gold = 1000; p.explored.fill(1); }
  refreshVision(s); meetAll(s);
  const client = new FixtureClient();
  client.load(coreFixture(s));
  const view = client.view(0);
  const unit = view.units.find((u) => u.id === mine)!;
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view, client.view(1), client.view(2)], orders: [[], [], []], seat: 0, selection: { kind: 'unit', id: mine } });
  return { client, view, unit, mine, guard };
}

const orders: Order[] = [];
function Cards({ hover }: { hover: { hex: Hex } | null }) {
  const s = useGame(), view = s.views![0]!, unit = view.units.find((u) => u.owner === 0)!;
  const preview = useMapPreview({ view, ownSel: unit, seat: 0, mode: s.mode, orders, orderErrors: undefined, client: s.client, forecastTick: 0, pingMode: false, hover, dragTarget: null });
  return <MapCards preview={preview} view={view} orders={orders} ownSel={unit} seat={0} mode={s.mode} hover={hover} anchor={hover && { x: 100, y: 100, w: 800, h: 600 } as never} mouse gesturing={false} tileHoverReady={false}
    inspectorRef={createRef()} lens="default" scoreUnit={null as never} siteAt={() => null as never} inspectedSite={null} canPing={false} clickHex={() => {}} confirmOrder={() => {}} />;
}
function touch(unit: number, turn: number) {
  act(() => {
    setTapPreview({ unit, seat: 0, turn, mode: 'normal', target: at });
    useMapTouch.setState({ touchInfo: { hex: at, placement: 'bottom', context: false } });
  });
  return screen.getByRole('region', { name: 'Destination preview' });
}

it.each([
  ["an enemy's city, its guard at Peace with you", 1, 'War', 'Peace', 'Attack Ostia'],
  ['your own city, your ally its guard', 0, 'War', 'Alliance', 'Move to Ostia'],
] as const)('%s: no War is asked for, and the guard gives way', (_, owner, withOwner, withGuard, title) => {
  const { client, view, unit, mine, guard } = game(owner, withOwner, withGuard);
  expect(reachTiles(view, unit).has(tileIndex(at, view.width, view.height))).toBe(true);
  const ui = render(<Cards hover={{ hex: at }} />);
  expect(ui.container.textContent).not.toMatch(/Declare War|at Peace/i);
  ui.rerender(<Cards hover={null} />);
  const card = touch(mine, view.turn);
  expect(card.textContent).toContain(title);
  expect(card.textContent).not.toMatch(/Declare War|No known path|Two military units/);
  expect(card.querySelector('.confirm-order')!.textContent).toMatch(/^Confirm (attack|move)$/);

  act(() => moveSelected(at));
  const { orders, warPrompt, error } = useGame.getState();
  expect([orders[0], warPrompt, error]).toEqual([[{ type: 'MoveUnit', unit: mine, to: at }], null, null]);
  expect(client.validate(0, orders[0]!)).toEqual([]);
  client.endTurn({ 0: orders[0]! });
  const after = client.view(0);
  expect(after.cities.find((c) => hexEq(c.pos, at))!.owner).toBe(0);
  expect(after.units.find((u) => u.id === mine)!.pos).toEqual(at);
  expect(after.units.find((u) => u.id === guard)!.pos).not.toEqual(at);
  expect(after.diplomacy.relations.find((r) => r.a === 0 && r.b === 2)!.state).toBe(withGuard);
});

it.each([
  ['the guard is at War with you too', 'War', 'War', null],
  ['the city is at Peace: its owner is asked about, not the guard', 'Peace', 'Peace', 1],
] as const)('%s', (_, withOwner, withGuard, asks) => {
  const { mine } = game(1, withOwner, withGuard);
  act(() => moveSelected(at));
  const { orders, warPrompt } = useGame.getState();
  expect(warPrompt?.team ?? null).toBe(asks);
  // Not "their Spearman": the guard is another empire's.
  if (warPrompt) expect(warPromptTerms(warPrompt).attackText).toBe('War starts now. Your Pikeman attacks Ostia this turn.');
  expect(orders[0]).toEqual(asks === null ? [{ type: 'MoveUnit', unit: mine, to: at }] : []);
});

it.each([1, 2])('a War queued this turn on the city or its guard (team %s) draws in the other, so nothing more is asked', (against) => {
  const { client, mine } = game(1, 'Peace', 'Peace');
  const war: Order = { type: 'DeclareWar', against, breach: false };
  useGame.setState({ orders: [[war], [], []] });
  act(() => moveSelected(at));
  const { orders, warPrompt } = useGame.getState();
  expect(warPrompt).toBeNull();
  expect(orders[0]).toEqual([war, { type: 'MoveUnit', unit: mine, to: at }]);
  expect(client.validate(0, orders[0]!)).toEqual([]);
});

it.each([1, 2])('an Archer in range shoots after War is queued on the city or its guard (team %s): nothing more is asked', (against) => {
  const { client, mine } = game(1, 'Peace', 'Peace', 'Grassland', 'Archer');
  const war: Order = { type: 'DeclareWar', against, breach: false };
  useGame.setState({ orders: [[war], [], []] });
  act(() => moveSelected(at));
  const { orders, warPrompt } = useGame.getState();
  expect(warPrompt).toBeNull();
  expect(orders[0]).toEqual([war, { type: 'RangedAttack', unit: mine, target: at }]);
  expect(client.validate(0, orders[0]!)).toEqual([]);
});

it('a city at Peace whose guard is at War with you: a move asks for War on the city, a shot at the guard asks nothing', () => {
  const { view, mine } = game(1, 'Peace', 'War');
  const ui = render(<Cards hover={{ hex: at }} />);
  expect(ui.container.textContent).toMatch(/At Peace with Switzerland/);
  ui.rerender(<Cards hover={null} />);
  const card = touch(mine, view.turn);
  expect(card.textContent).toContain('Attack Ostia');
  expect(card.textContent).toContain('Declare War…');
  expect(card.textContent).not.toMatch(/Confirm|No known path/);
  act(() => moveSelected(at));
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState().warPrompt?.team).toBe(1);

  cleanup(); clearTouch();
  const archer = game(1, 'Peace', 'War', 'Grassland', 'Archer');
  act(() => moveSelected(at));
  const { orders, warPrompt } = useGame.getState();
  expect([orders[0], warPrompt]).toEqual([[{ type: 'RangedAttack', unit: archer.mine, target: at }], null]);
  expect(archer.client.validate(0, orders[0]!)).toEqual([]);
  expect(render(<Cards hover={{ hex: at }} />).container.textContent).not.toMatch(/Declare War|at Peace/i);
});

it("a shot at a city at Peace names its enemy guard; with War queued on the city's owner, the title and the forecast both name the city", () => {
  const { view, mine } = game(1, 'Peace', 'War', 'Grassland', 'Archer', 200);
  const ui = render(<Cards hover={null} />);
  expect(touch(mine, view.turn).querySelector('.map-touch-head')!.textContent).toContain('Spearman');
  ui.unmount(); clearTouch();
  orders.push({ type: 'DeclareWar', against: 1, breach: false });
  try {
    render(<Cards hover={null} />);
    const card = touch(mine, view.turn);
    expect(card.querySelector('.map-touch-head')!.textContent).toMatch(/^Ranged strike Ostia/);
    expect(card.querySelector('.forecast')!.textContent).toContain('Ostia');
  } finally { orders.pop(); }
});

it.each([200, 0])("a shot at an enemy's guard in a city at Peace (%s health) hits the guard, never the city", (health) => {
  const { client, view, unit, mine, guard } = game(1, 'Peace', 'War', 'Grassland', 'Archer', health);
  const f = client.forecast(0, mine, at, 'Ranged')!;
  const m = forecastModel(f, true, view, unit, at, []);
  expect([m.city, m.defUnit?.id, m.defName]).toEqual([undefined, guard, 'Spearman']);
  const text = render(<Cards hover={{ hex: at }} />).container.textContent!;
  expect(text).toContain('Spearman');
  expect(text).not.toMatch(/Ostia|0 health|city/i);
  client.endTurn({ 0: [{ type: 'RangedAttack', unit: mine, target: at }] });
  const after = client.view(0);
  expect(after.units.find((u) => u.id === guard)!.hp).toBeLessThan(100);
  expect(after.cities.find((c) => hexEq(c.pos, at))!.hp).toBeGreaterThanOrEqual(health);
});

it("a guard that can't take your unit's tile stays: the reach, the touch card and the click all say so, and nothing is queued", () => {
  const { view, unit, mine } = game(0, 'War', 'Alliance', 'Mountains');
  expect(reachTiles(view, unit).has(tileIndex(at, view.width, view.height))).toBe(false);
  render(<Cards hover={null} />);
  const card = touch(mine, view.turn);
  expect(card.textContent).toMatch(/can't change places with this unit here\. Enter from another tile\./);
  expect(card.querySelector<HTMLButtonElement>('.confirm-order')!.disabled).toBe(true);
  act(() => moveSelected(at));
  const { orders, warPrompt, error } = useGame.getState();
  expect([orders[0], warPrompt]).toEqual([[], null]);
  expect(error).toContain("can't change places");
});
