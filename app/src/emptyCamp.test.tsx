// An Archer sent to an empty Barbarian camp walks in and earns its Gold; only Ranged Attack shoots it (maintainer,
// 2026-12-27). Orders go through the map's own command and resolve in the real core.
// @vitest-environment happy-dom
import { act, cleanup, render, renderHook, screen } from '@testing-library/react';
import { createRef } from 'react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { campClearLine, emptyCampLine, guardedCampLine } from './campPrize';
import { moveSelected } from './commands';
import { distance, fromOffset, hexEq, neighbors } from './hex';
import { MapCards, useMapPreview } from './map/MapCards';
import { clearTouch, setTapPreview, useMapTouch } from './map/mapTouch';
import { useGame } from './store';
import { bombardFixture } from './test/bombardFixture';
import { coreFixture } from './test/coreFixture';
import { BARBARIAN, FixtureClient, refreshVision, spawnUnit } from './test/fixtureEngine';
import type { Faction, Hex, UnitKind } from './types';
import { useUnitCard } from './ui/unitCardModel';
import { loadWasmModule } from './wasmClient';

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => { cleanup(); clearTouch(); useGame.setState(useGame.getInitialState(), true); });

function game({ guard = false, from, faction, kind, rite = false, teammate }: { guard?: boolean; from?: Hex; faction?: Faction; kind?: UnitKind; rite?: boolean; teammate?: Faction } = {}) {
  const fx = bombardFixture();
  if (faction) { fx.fixture.setup.players[0].faction = faction; fx.fixture.players[0].faction = faction; }
  if (teammate) {
    fx.fixture.setup.players[1].faction = teammate;
    fx.fixture.setup.players[1].team = 0;
    fx.fixture.players[1].faction = teammate;
    fx.fixture.players[1].team = 0;
    if (fx.fixture.diplomacy) {
      fx.fixture.diplomacy.relations = fx.fixture.diplomacy.relations.filter((r) => r.a !== 1 && r.b !== 1);
      if (fx.fixture.diplomacy.contacts) fx.fixture.diplomacy.contacts = fx.fixture.diplomacy.contacts.filter(([a, b]) => a !== 1 && b !== 1);
    }
  }
  if (kind) fx.fixture.units.find((u) => u.id === fx.campArcher)!.kind = kind;
  if (from) fx.fixture.units.find((u) => u.id === fx.campArcher)!.pos = from;
  if (rite) fx.fixture.barbarians!.camps[0].rite = 0; // raised by your own team, so it pays nothing
  if (guard) fx.fixture.barbarians!.camps[0].guard = spawnUnit(fx.fixture, BARBARIAN, 'Spearman', fx.campAt, false).id;
  refreshVision(fx.fixture);
  const client = new FixtureClient();
  client.load(coreFixture(fx.fixture));
  const view = client.view(0);
  const archer = view.units.find((u) => u.id === fx.campArcher)!;
  useGame.setState(useGame.getInitialState(), true);
  useGame.setState({ client, humans: [0], views: [view, client.view(1), client.view(2)], orders: [[], [], []], seat: 0, selection: { kind: 'unit', id: archer.id } });
  const order = () => useGame.getState().orders[0].find((o) => 'unit' in o && o.unit === archer.id);
  const gold = () => client.view(0).players[0].gold;
  return { client, view, archer, campAt: fx.campAt, ownPos: fx.ownPos, order, gold };
}

it('walks in from beside the camp, clears it and earns its Gold', () => {
  const g = game();
  expect(distance(g.archer.pos, g.campAt)).toBeLessThanOrEqual(g.archer.range);
  moveSelected(g.campAt);
  expect(g.order()).toMatchObject({ type: 'MoveUnit', to: g.campAt });
  const { events } = g.client.endTurn({ 0: [g.order()!], 1: [], 2: [] });
  expect(events).toContainEqual(expect.objectContaining({ type: 'BarbarianCampCleared', unit: g.archer.id, gold: 50 }));
  expect(g.client.view(0).units.find((u) => u.id === g.archer.id)!.pos).toEqual(g.campAt);
});

it('a camp more than a turn away is a route to it, never a shot', () => {
  const g = game({ from: fromOffset(2, 8) });
  moveSelected(g.campAt);
  expect(g.order()).toMatchObject({ type: 'MoveUnitPath', to: g.campAt });
});

it('Ranged Attack still shoots the empty camp, and the card offers it without leading with it', () => {
  const g = game();
  const card = renderHook(() => useUnitCard(g.archer, g.view)).result.current;
  expect(card.canShoot).toBe(true);
  expect(card.lead).not.toBe('ranged');
  useGame.setState({ mode: 'ranged' });
  moveSelected(g.campAt);
  expect(g.order()).toEqual({ type: 'RangedAttack', unit: g.archer.id, target: g.campAt });
});

it('a camp with a defender is still shot', () => {
  const g = game({ guard: true });
  moveSelected(g.campAt);
  expect(g.order()).toEqual({ type: 'RangedAttack', unit: g.archer.id, target: g.campAt });
});

it.each([
  ['India', 'Archer', {}, 'Clears the camp for 50 Gold.', { gold: 50 }],
  ['Inca', 'Archer', {}, 'Clears the camp for 50 Food in your nearest city.', { gold: 0, food: { food: 50 } }],
  // A Roman soldier turns a camp on a legal site into a city; a Scout does not.
  ['Rome', 'Archer', {}, 'Clears the camp and founds a city there.', { gold: 0 }],
  ['Rome', 'Scout', {}, 'Clears the camp for 50 Gold.', { gold: 50 }],
  // The Celts' own rite raised this one: it pays nothing, and the view cannot tell it from a wild camp.
  ['Celts', 'Archer', { rite: true }, 'Clears the camp.', { gold: 0 }],
] as const)('%s, %s: the preview promises what the core pays', (faction, kind, more, line, paid) => {
  const g = game({ faction, kind, ...more });
  expect(campClearLine(g.view, g.campAt, kind)).toBe(line);
  const { events } = g.client.endTurn({ 0: [{ type: 'MoveUnit', unit: g.archer.id, to: g.campAt }], 1: [], 2: [] });
  expect(events).toContainEqual(expect.objectContaining({ type: 'BarbarianCampCleared', unit: g.archer.id, ...paid, ...('food' in paid ? { food: expect.objectContaining(paid.food) } : {}) }));
  expect(g.client.view(0).cities.some((c) => c.owner === 0 && hexEq(c.pos, g.campAt))).toBe(line.includes('founds'));
});

it('the touch preview names the camp and says what clearing it gives, above Confirm', () => {
  const g = game();
  const target = g.campAt;
  const orders: [] = [];
  function Cards() {
    const s = useGame();
    const input = { view: g.view, ownSel: g.archer, seat: 0, mode: s.mode, orders, orderErrors: undefined, client: s.client, forecastTick: 0, pingMode: false, hover: null, dragTarget: null };
    const preview = useMapPreview(input);
    return <MapCards preview={preview} view={g.view} ownSel={g.archer} seat={0} mode={s.mode} hover={null} anchor={null} mouse={false} gesturing={false} tileHoverReady={false}
      inspectorRef={createRef()} lens="default" scoreUnit={null as never} siteAt={() => null as never} inspectedSite={null} canPing={false} clickHex={() => {}} confirmOrder={() => {}} />;
  }
  render(<Cards />);
  // The tap comes once the map is up: mounting clears any open preview.
  act(() => {
    setTapPreview({ unit: g.archer.id, seat: 0, turn: g.view.turn, mode: 'normal', target });
    useMapTouch.setState({ touchInfo: { hex: target, placement: 'bottom', context: false } });
  });
  expect(screen.getByText('Move into the Barbarian camp')).toBeTruthy();
  const note = screen.getByTestId('camp-clear-note');
  expect(note.textContent).toMatch(/^Clears the camp for 50\s*Gold\.$/);
  expect(note.compareDocumentPosition(screen.getByRole('button', { name: 'Confirm move' })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
});

it('the hover line says nobody guards it, with the same reward', () => {
  const g = game();
  expect(emptyCampLine(g.view, g.campAt)).toBe('Nobody guards it. Move a military unit in for 50 Gold.');
  // A Scout founds no city, so Rome's line leaves it out whichever unit is selected.
  const rome = game({ faction: 'Rome', kind: 'Scout' });
  expect(emptyCampLine(rome.view, rome.campAt)).toBe('Nobody guards it. Move in any military unit except a Scout to found a city there.');
});

it('the guarded hover line uses campPrize for Rome, the Celts, their teammates, the Inca and ordinary empires', () => {
  const ordinary = game({ faction: 'India', guard: true });
  expect(guardedCampLine(ordinary.view, ordinary.campAt)).toBe('Clear it with a military unit for 50 Gold once its guard is gone.');
  // Rome on a legal city site founds a city once the guard is gone (except with a Scout); an illegal site beside a city pays 50 Gold.
  const rome = game({ faction: 'Rome', guard: true });
  expect(guardedCampLine(rome.view, rome.campAt)).toBe('Once its guard is gone, move in any military unit except a Scout to found a city there.');
  expect(guardedCampLine(rome.view, neighbors(rome.ownPos)[0])).toBe('Clear it with a military unit for 50 Gold once its guard is gone.');
  // The Celts and any teammate of the Celts get no figure because the view hides who raised a camp.
  const celts = game({ faction: 'Celts', guard: true });
  expect(guardedCampLine(celts.view, celts.campAt)).toBe('Clear it with a military unit once its guard is gone.');
  const allyOfCelts = game({ faction: 'Rome', teammate: 'Celts', guard: true });
  expect(guardedCampLine(allyOfCelts.view, allyOfCelts.campAt)).toBe('Clear it with a military unit once its guard is gone.');
  // The Inca get Food in their nearest city while they hold an unoccupied city.
  const inca = game({ faction: 'Inca', guard: true });
  expect(guardedCampLine(inca.view, inca.campAt)).toBe('Clear it with a military unit for 50 Food in your nearest city once its guard is gone.');
});
