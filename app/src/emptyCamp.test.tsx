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
import { BARBARIAN, FixtureClient, idxOf, refreshVision, spawnUnit } from './test/fixtureEngine';
import type { Faction, Hex, Order, UnitKind } from './types';
import { CombinedForecastCard, ForecastCard, ForecastSummary } from './ui/ForecastCard';
import { TileCard } from './ui/TileCard';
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
  // Rome on a legal city site founds a city once the guard falls (a Scout takes 50 Gold instead); blocked sites pay 50 Gold.
  const rome = game({ faction: 'Rome', guard: true });
  expect(guardedCampLine(rome.view, rome.campAt)).toBe('Once the guard falls, a soldier who moves in founds a city here if the site is legal. A Scout takes 50 Gold instead.');
  expect(guardedCampLine(rome.view, neighbors(rome.ownPos)[0])).toBe('Clear it with a military unit for 50 Gold once its guard is gone.');
  // Natural wonder or foreign territory blocks Roman camp founding.
  const wonderFx = bombardFixture();
  wonderFx.fixture.setup.players[0].faction = 'Rome';
  wonderFx.fixture.players[0].faction = 'Rome';
  wonderFx.fixture.barbarians!.camps[0].guard = spawnUnit(wonderFx.fixture, BARBARIAN, 'Spearman', wonderFx.campAt, false).id;
  wonderFx.fixture.wonder![idxOf(wonderFx.fixture, wonderFx.campAt)] = 'GrandCanyon';
  refreshVision(wonderFx.fixture);
  const wonderClient = new FixtureClient();
  wonderClient.load(coreFixture(wonderFx.fixture));
  expect(guardedCampLine(wonderClient.view(0), wonderFx.campAt)).toBe('Clear it with a military unit for 50 Gold once its guard is gone.');
  // Disabled Roman barbarian bonus falls back to 50 Gold.
  const disabledFx = bombardFixture();
  disabledFx.fixture.setup.players[0].faction = 'Rome';
  disabledFx.fixture.players[0].faction = 'Rome';
  disabledFx.fixture.setup.rule_experiments = { ...disabledFx.fixture.setup.rule_experiments, faction_rules_off: ['rome_barbarian_bonus'] };
  disabledFx.fixture.barbarians!.camps[0].guard = spawnUnit(disabledFx.fixture, BARBARIAN, 'Spearman', disabledFx.campAt, false).id;
  refreshVision(disabledFx.fixture);
  const disabledClient = new FixtureClient();
  disabledClient.load(coreFixture(disabledFx.fixture));
  expect(guardedCampLine(disabledClient.view(0), disabledFx.campAt)).toBe('Clear it with a military unit for 50 Gold once its guard is gone.');
  // Last-seen camp (out of sight) on TileCard still uses guardedCampLine for Rome.
  const lastSeenView = {
    ...rome.view,
    barbarian_camps: (rome.view.barbarian_camps ?? []).map((c) => (hexEq(c.pos, rome.campAt) ? { ...c, visible: false } : c)),
  };
  render(<TileCard view={lastSeenView} hex={rome.campAt} />);
  expect(screen.getByTestId('camp-prize').textContent).toMatch(/Once the guard falls, a soldier who moves in founds a city here if the site is legal\. A Scout takes 50\s*Gold instead\./);
  cleanup();
  // The Celts and any teammate of the Celts get no figure because the view hides who raised a camp.
  const celts = game({ faction: 'Celts', guard: true });
  expect(guardedCampLine(celts.view, celts.campAt)).toBe('Clear it with a military unit once its guard is gone.');
  const allyOfCelts = game({ faction: 'Rome', teammate: 'Celts', guard: true });
  expect(guardedCampLine(allyOfCelts.view, allyOfCelts.campAt)).toBe('Clear it with a military unit once its guard is gone.');
  // The Inca get Food in their nearest city while they hold an unoccupied city, and no figure with none.
  const inca = game({ faction: 'Inca', guard: true });
  expect(guardedCampLine(inca.view, inca.campAt)).toBe('Clear it with a military unit for 50 Food in your nearest city once its guard is gone.');
  const incaNoCity = { ...inca.view, cities: inca.view.cities.filter((c) => c.owner !== 0) };
  expect(guardedCampLine(incaNoCity, inca.campAt)).toBe('Clear it with a military unit once its guard is gone.');
});

it('mixed attack preview on a guarded camp shows who enters first and what clearing gives', () => {
  const setupMixed = (faction: Faction, opts: { guardHp?: number; horseHp?: number; horseFar?: boolean } = {}) => {
    const fx = bombardFixture();
    fx.fixture.setup.players[0].faction = faction;
    fx.fixture.players[0].faction = faction;
    // Repurpose campArcher as a lower-ID Scout beside the camp, and spawn a higher-ID Horseman beside the camp.
    const scoutUnit = fx.fixture.units.find((u) => u.id === fx.campArcher)!;
    scoutUnit.kind = 'Scout';
    scoutUnit.pos = neighbors(fx.campAt)[0];
    const horsePos = opts.horseFar ? neighbors(neighbors(fx.campAt)[3])[3] : neighbors(fx.campAt)[3];
    const horseUnit = spawnUnit(fx.fixture, 0, 'Horseman', horsePos, false);
    if (opts.horseHp !== undefined) horseUnit.hp = opts.horseHp;
    const guardUnit = spawnUnit(fx.fixture, BARBARIAN, 'Spearman', fx.campAt, false);
    guardUnit.hp = opts.guardHp ?? 45;
    fx.fixture.barbarians!.camps[0].guard = guardUnit.id;
    refreshVision(fx.fixture);
    const client = new FixtureClient();
    client.load(coreFixture(fx.fixture));
    const view = client.view(0);
    const scout = view.units.find((u) => u.id === scoutUnit.id)!;
    const horse = view.units.find((u) => u.id === horseUnit.id)!;
    return { client, view, scout, horse, campAt: fx.campAt };
  };

  // Rome: Scout (lower ID) queued, hovering Horseman -> Horseman moves in first and founds a city.
  const rome = setupMixed('Rome');
  const orders: Order[] = [{ type: 'MoveUnit', unit: rome.scout.id, to: rome.campAt }];
  useGame.setState({ client: rome.client, humans: [0], views: [rome.view], orders: [orders], seat: 0 });
  const horseForecast = rome.client.forecast(0, rome.horse.id, rome.campAt, 'Melee')!;
  const combined = rome.client.combinedForecast(0, rome.campAt, [
    { unit: rome.scout.id, kind: 'Melee' },
    { unit: rome.horse.id, kind: 'Melee' },
  ])!;
  expect(combined.killed).toBe(true);
  expect(combined.entrant).toBe(rome.horse.id);
  render(<ForecastCard forecast={horseForecast} ranged={false} view={rome.view} unit={rome.horse} target={rome.campAt} combined={combined} />);
  expect(screen.getByTestId('forecast-combined-camp-entry').textContent).toBe('This Horseman moves in first and founds a city there.');
  cleanup();

  // Touch summary also shows the camp entry line.
  render(<ForecastSummary forecast={horseForecast} ranged={false} view={rome.view} unit={rome.horse} target={rome.campAt} combined={combined} />);
  expect(screen.getByTestId('forecast-combined-camp-entry').textContent).toBe('This Horseman moves in first and founds a city there.');
  cleanup();

  // Rome: Horseman queued, hovering Scout -> card says Horseman moves in first, and suppresses false Scout aftermath.
  const scoutForecast = rome.client.forecast(0, rome.scout.id, rome.campAt, 'Melee')!;
  render(<ForecastCard forecast={scoutForecast} ranged={false} view={rome.view} unit={rome.scout} target={rome.campAt} combined={combined} />);
  expect(screen.getByTestId('forecast-combined-camp-entry').textContent).toBe('Your Horseman moves in first and founds a city there.');
  expect(screen.queryByTestId('forecast-aftermath')).toBeNull();
  cleanup();

  // Standalone combined card (no unit selected) also names the entrant and reward.
  render(<CombinedForecastCard combined={combined} view={rome.view} />);
  expect(screen.getByTestId('forecast-combined-camp-entry').textContent).toBe('Your Horseman moves in first and founds a city there.');
  cleanup();

  // Different arrival rounds: Scout arrives round 1 (kills guard), Horseman arrives round 2 -> Scout enters for 50 Gold.
  const rounds = setupMixed('Rome', { guardHp: 10, horseFar: true });
  const roundsCombined = rounds.client.combinedForecast(0, rounds.campAt, [
    { unit: rounds.scout.id, kind: 'Melee' },
    { unit: rounds.horse.id, kind: 'Melee' },
  ])!;
  expect(roundsCombined.entrant).toBe(rounds.scout.id);
  const roundsScoutFc = rounds.client.forecast(0, rounds.scout.id, rounds.campAt, 'Melee')!;
  render(<ForecastCard forecast={roundsScoutFc} ranged={false} view={rounds.view} unit={rounds.scout} target={rounds.campAt} combined={roundsCombined} />);
  expect(screen.getByTestId('forecast-combined-camp-entry').textContent).toMatch(/^This Scout moves in first and clears the camp for 50\s*Gold\.$/);
  cleanup();

  // Dead soldier: Horseman dies to counterattack while Scout survives -> Scout enters for 50 Gold.
  const dead = setupMixed('Rome', { guardHp: 25, horseHp: 1 });
  const deadCombined = dead.client.combinedForecast(0, dead.campAt, [
    { unit: dead.scout.id, kind: 'Melee' },
    { unit: dead.horse.id, kind: 'Melee' },
  ])!;
  expect(deadCombined.entrant).toBe(dead.scout.id);
  const deadHorseFc = dead.client.forecast(0, dead.horse.id, dead.campAt, 'Melee')!;
  render(<ForecastCard forecast={deadHorseFc} ranged={false} view={dead.view} unit={dead.horse} target={dead.campAt} combined={deadCombined} />);
  expect(screen.getByTestId('forecast-combined-camp-entry').textContent).toMatch(/^Your Scout moves in first and clears the camp for 50\s*Gold\.$/);
  cleanup();

  // Non-Roman empire: Horseman moves in first and clears the camp for 50 Gold.
  const india = setupMixed('India');
  const indiaCombined = india.client.combinedForecast(0, india.campAt, [
    { unit: india.scout.id, kind: 'Melee' },
    { unit: india.horse.id, kind: 'Melee' },
  ])!;
  expect(indiaCombined.entrant).toBe(india.horse.id);
  const indiaHorseFc = india.client.forecast(0, india.horse.id, india.campAt, 'Melee')!;
  render(<ForecastCard forecast={indiaHorseFc} ranged={false} view={india.view} unit={india.horse} target={india.campAt} combined={indiaCombined} />);
  expect(screen.getByTestId('forecast-combined-camp-entry').textContent).toMatch(/^This Horseman moves in first and clears the camp for 50\s*Gold\.$/);
  cleanup();

  // Earlier melee attacker dies killing the guard while a later unit arrives in round 2: entrant is null, so no camp-entry line is shown.
  const mutualFx = bombardFixture();
  mutualFx.fixture.setup.players[0].faction = 'Rome';
  mutualFx.fixture.players[0].faction = 'Rome';
  const mutualScout = mutualFx.fixture.units.find((u) => u.id === mutualFx.campArcher)!;
  mutualScout.kind = 'Scout';
  mutualScout.pos = neighbors(mutualFx.campAt)[0];
  mutualScout.hp = 1;
  const lateHorse = spawnUnit(mutualFx.fixture, 0, 'Horseman', neighbors(neighbors(mutualFx.campAt)[3])[3], false);
  const weakGuard = spawnUnit(mutualFx.fixture, BARBARIAN, 'Spearman', mutualFx.campAt, false);
  weakGuard.hp = 10;
  mutualFx.fixture.barbarians!.camps[0].guard = weakGuard.id;
  refreshVision(mutualFx.fixture);
  const mutualClient = new FixtureClient();
  mutualClient.load(coreFixture(mutualFx.fixture));
  const mutualView = mutualClient.view(0);
  const mutualCombined = mutualClient.combinedForecast(0, mutualFx.campAt, [
    { unit: mutualScout.id, kind: 'Melee' },
    { unit: lateHorse.id, kind: 'Melee' },
  ])!;
  expect(mutualCombined.killed).toBe(true);
  expect(mutualCombined.entrant).toBeUndefined();
  const lateHorseView = mutualView.units.find((u) => u.id === lateHorse.id)!;
  const lateHorseFc = mutualClient.forecast(0, lateHorse.id, mutualFx.campAt, 'Melee')!;
  render(<ForecastCard forecast={lateHorseFc} ranged={false} view={mutualView} unit={lateHorseView} target={mutualFx.campAt} combined={mutualCombined} />);
  expect(screen.queryByTestId('forecast-combined-camp-entry')).toBeNull();
  cleanup();
  render(<ForecastSummary forecast={lateHorseFc} ranged={false} view={mutualView} unit={lateHorseView} target={mutualFx.campAt} combined={mutualCombined} />);
  expect(screen.queryByTestId('forecast-combined-camp-entry')).toBeNull();
  cleanup();
  render(<CombinedForecastCard combined={mutualCombined} view={mutualView} />);
  expect(screen.queryByTestId('forecast-combined-camp-entry')).toBeNull();
});

it('empty-camp move preview reflects camp-entry priority across same round, different rounds, multi-turn and standing routes', () => {
  const stepDir = (start: Hex, dir: number, steps: number) => {
    let cur = start;
    for (let i = 0; i < steps; i++) cur = neighbors(cur)[dir];
    return cur;
  };
  const setupEmptyRace = (
    faction: Faction,
    opts: {
      scoutSteps?: number;
      soldierSteps?: number;
      scoutKind?: UnitKind;
      soldierKind?: UnitKind;
      soldierGoto?: Hex;
    } = {},
  ) => {
    const fx = bombardFixture();
    fx.fixture.setup.players[0].faction = faction;
    fx.fixture.players[0].faction = faction;
    // Keep tiles on the east/west approaches flat Plains so arrival rounds match step counts.
    for (const dir of [0, 3]) {
      for (let d = 0; d <= 4; d++) {
        const h = stepDir(fx.campAt, dir, d);
        fx.fixture.terrain[idxOf(fx.fixture, h)] = 'Plains';
      }
    }
    const scoutUnit = fx.fixture.units.find((u) => u.id === fx.campArcher)!;
    scoutUnit.kind = opts.scoutKind ?? 'Scout';
    scoutUnit.pos = stepDir(fx.campAt, 0, opts.scoutSteps ?? 1);
    const soldierUnit = spawnUnit(
      fx.fixture,
      0,
      opts.soldierKind ?? 'Horseman',
      stepDir(fx.campAt, 3, opts.soldierSteps ?? 1),
      false,
    );
    if (opts.soldierGoto) soldierUnit.goto = opts.soldierGoto;
    refreshVision(fx.fixture);
    const client = new FixtureClient();
    client.load(coreFixture(fx.fixture));
    const view = client.view(0);
    const scout = view.units.find((u) => u.id === scoutUnit.id)!;
    const soldier = view.units.find((u) => u.id === soldierUnit.id)!;
    return { client, view, scout, soldier, campAt: fx.campAt };
  };

  const previewNote = (
    client: FixtureClient,
    view: ReturnType<FixtureClient['view']>,
    unit: ReturnType<FixtureClient['view']>['units'][number],
    target: Hex,
    orders: Order[],
  ) => {
    useGame.setState(useGame.getInitialState(), true);
    useGame.setState({ client, humans: [0], views: [view], orders: [orders], seat: 0, selection: { kind: 'unit', id: unit.id } });
    function Cards() {
      const s = useGame();
      const input = { view, ownSel: unit, seat: 0, mode: s.mode, orders, orderErrors: undefined, client: s.client, forecastTick: 0, pingMode: false, hover: null, dragTarget: null };
      const preview = useMapPreview(input);
      return <MapCards preview={preview} view={view} ownSel={unit} seat={0} mode={s.mode} hover={null} anchor={null} mouse={false} gesturing={false} tileHoverReady={false}
        inspectorRef={createRef()} lens="default" scoreUnit={null as never} siteAt={() => null as never} inspectedSite={null} canPing={false} clickHex={() => {}} confirmOrder={() => {}} />;
    }
    render(<Cards />);
    act(() => {
      setTapPreview({ unit: unit.id, seat: 0, turn: view.turn, mode: 'normal', target });
      useMapTouch.setState({ touchInfo: { hex: target, placement: 'bottom', context: false } });
    });
    const text = screen.getByTestId('camp-clear-note').textContent!;
    cleanup();
    clearTouch();
    return text;
  };

  // 1. Rome, same round 1 (Scout lower ID, Horseman higher ID): Horseman moves in first and founds a city.
  const romeSame = setupEmptyRace('Rome');
  expect(romeSame.scout.id).toBeLessThan(romeSame.soldier.id);
  const horseQueued: Order[] = [{ type: 'MoveUnit', unit: romeSame.soldier.id, to: romeSame.campAt }];
  expect(campClearLine(romeSame.view, romeSame.campAt, romeSame.scout, horseQueued)).toBe('Your Horseman moves in first and founds a city there.');
  expect(previewNote(romeSame.client, romeSame.view, romeSame.scout, romeSame.campAt, horseQueued)).toBe('Your Horseman moves in first and founds a city there.');
  const scoutQueued: Order[] = [{ type: 'MoveUnit', unit: romeSame.scout.id, to: romeSame.campAt }];
  expect(campClearLine(romeSame.view, romeSame.campAt, romeSame.soldier, scoutQueued)).toBe('This Horseman moves in first and founds a city there.');
  expect(previewNote(romeSame.client, romeSame.view, romeSame.soldier, romeSame.campAt, scoutQueued)).toBe('This Horseman moves in first and founds a city there.');
  const bothSame = romeSame.client.endTurn({
    0: [
      { type: 'MoveUnit', unit: romeSame.scout.id, to: romeSame.campAt },
      { type: 'MoveUnit', unit: romeSame.soldier.id, to: romeSame.campAt },
    ],
    1: [],
    2: [],
  });
  expect(bothSame.events).toContainEqual(expect.objectContaining({ type: 'BarbarianCampCleared', unit: romeSame.soldier.id, gold: 0 }));
  expect(romeSame.client.view(0).cities.some((c) => c.owner === 0 && hexEq(c.pos, romeSame.campAt))).toBe(true);

  // 2. Non-Rome (India, Inca, Celts), same round 1: Horseman moves in first and takes that faction's reward.
  const india = setupEmptyRace('India');
  expect(campClearLine(india.view, india.campAt, india.scout, [{ type: 'MoveUnit', unit: india.soldier.id, to: india.campAt }]))
    .toBe('Your Horseman moves in first and clears the camp for 50 Gold.');
  expect(campClearLine(india.view, india.campAt, india.soldier, [{ type: 'MoveUnit', unit: india.scout.id, to: india.campAt }]))
    .toBe('This Horseman moves in first and clears the camp for 50 Gold.');
  const indiaRes = india.client.endTurn({
    0: [
      { type: 'MoveUnit', unit: india.scout.id, to: india.campAt },
      { type: 'MoveUnit', unit: india.soldier.id, to: india.campAt },
    ],
    1: [],
    2: [],
  });
  expect(indiaRes.events).toContainEqual(expect.objectContaining({ type: 'BarbarianCampCleared', unit: india.soldier.id, gold: 50 }));

  const inca = setupEmptyRace('Inca');
  expect(campClearLine(inca.view, inca.campAt, inca.scout, [{ type: 'MoveUnit', unit: inca.soldier.id, to: inca.campAt }]))
    .toBe('Your Horseman moves in first and clears the camp for 50 Food in your nearest city.');
  const celts = setupEmptyRace('Celts');
  expect(campClearLine(celts.view, celts.campAt, celts.scout, [{ type: 'MoveUnit', unit: celts.soldier.id, to: celts.campAt }]))
    .toBe('Your Horseman moves in first and clears the camp.');

  // 3. Non-adjacent contenders: do not guess multi-round arrival order in TypeScript; state the rule truthfully.
  const conditional = 'If a Scout and another soldier arrive together, the other soldier moves in first.';
  const scoutCloser = setupEmptyRace('Rome', { scoutSteps: 1, soldierSteps: 2 });
  expect(campClearLine(scoutCloser.view, scoutCloser.campAt, scoutCloser.scout, [{ type: 'MoveUnit', unit: scoutCloser.soldier.id, to: scoutCloser.campAt }]))
    .toBe(conditional);
  expect(campClearLine(scoutCloser.view, scoutCloser.campAt, scoutCloser.soldier, [{ type: 'MoveUnit', unit: scoutCloser.scout.id, to: scoutCloser.campAt }]))
    .toBe(conditional);

  const horseCloser = setupEmptyRace('Rome', { scoutSteps: 2, soldierSteps: 1 });
  expect(campClearLine(horseCloser.view, horseCloser.campAt, horseCloser.scout, [{ type: 'MoveUnit', unit: horseCloser.soldier.id, to: horseCloser.campAt }]))
    .toBe(conditional);
  expect(campClearLine(horseCloser.view, horseCloser.campAt, horseCloser.soldier, [{ type: 'MoveUnit', unit: horseCloser.scout.id, to: horseCloser.campAt }]))
    .toBe(conditional);

  // Two non-adjacent soldiers (same reward, unknown winner) state the shared reward without naming a winner.
  const twoFarHorses = setupEmptyRace('Rome', { scoutKind: 'Horseman', soldierKind: 'Horseman', scoutSteps: 2, soldierSteps: 2 });
  expect(campClearLine(twoFarHorses.view, twoFarHorses.campAt, twoFarHorses.scout, [{ type: 'MoveUnit', unit: twoFarHorses.soldier.id, to: twoFarHorses.campAt }]))
    .toBe('The first unit to arrive clears the camp and founds a city there.');

  // 4. Seed-342 regression: Scout at (4,9) and Horseman at (5,6) converge on shared hex (3,8) before camp (2,8).
  // Core gives (3,8) to lower-ID Scout in round 2 so Scout clears the camp in round 3 for 50 Gold (no Roman city);
  // campClearLine must never falsely promise the Horseman moves in first and founds a city, nor promise Scout's Gold.
  const seed342Fx = bombardFixture();
  seed342Fx.fixture.setup.players[0].faction = 'Rome';
  seed342Fx.fixture.players[0].faction = 'Rome';
  const camp342: Hex = { q: 2, r: 8 };
  expect(hexEq(seed342Fx.campAt, camp342)).toBe(true);
  const scout342Path: Hex[] = [{ q: 3, r: 9 }, { q: 3, r: 8 }, camp342];
  const horse342Path: Hex[] = [{ q: 4, r: 7 }, { q: 3, r: 8 }, camp342];
  const scout342Start: Hex = { q: 4, r: 9 };
  const horse342Start: Hex = { q: 5, r: 6 };
  for (const h of [scout342Start, horse342Start, ...scout342Path, ...horse342Path]) {
    seed342Fx.fixture.terrain[idxOf(seed342Fx.fixture, h)] = 'Plains';
  }
  const scout342Raw = seed342Fx.fixture.units.find((u) => u.id === seed342Fx.campArcher)!;
  scout342Raw.kind = 'Scout';
  scout342Raw.pos = scout342Start;
  const horse342Raw = spawnUnit(seed342Fx.fixture, 0, 'Horseman', horse342Start, false);
  // A civilian observer keeps the camp in sight (emptyCampAt requires visibility) without affecting military movement.
  spawnUnit(seed342Fx.fixture, 0, 'Settler', { q: 1, r: 8 }, false);
  expect(scout342Raw.id).toBeLessThan(horse342Raw.id);
  refreshVision(seed342Fx.fixture);
  const seed342Client = new FixtureClient();
  seed342Client.load(coreFixture(seed342Fx.fixture));
  const seed342View = seed342Client.view(0);
  const scout342 = seed342View.units.find((u) => u.id === scout342Raw.id)!;
  const horse342 = seed342View.units.find((u) => u.id === horse342Raw.id)!;
  const horse342Order: Order = { type: 'MoveUnitPath', unit: horse342.id, to: camp342, path: horse342Path };
  const scout342Order: Order = { type: 'MoveUnitPath', unit: scout342.id, to: camp342, path: scout342Path };
  const scout342Line = campClearLine(seed342View, camp342, scout342, [horse342Order]);
  const horse342Line = campClearLine(seed342View, camp342, horse342, [scout342Order]);
  expect(scout342Line).toBe(conditional);
  expect(horse342Line).toBe(conditional);
  expect(scout342Line).not.toContain('founds a city');
  expect(scout342Line).not.toBe('Clears the camp for 50 Gold.');
  expect(previewNote(seed342Client, seed342View, scout342, camp342, [horse342Order])).toBe(conditional);
  const seed342Res = seed342Client.endTurn({ 0: [scout342Order, horse342Order], 1: [], 2: [] });
  expect(seed342Res.events).toContainEqual(expect.objectContaining({ type: 'BarbarianCampCleared', unit: scout342.id, gold: 50 }));
  expect(seed342Client.view(0).cities.some((c) => c.owner === 0 && hexEq(c.pos, camp342))).toBe(false);

  // 5. Multi-turn asymmetry: adjacent Horseman arrives turn 1 while Scout is 2 turns away (4 tiles, 3 moves).
  const multiTurn = setupEmptyRace('Rome', { scoutSteps: 4, soldierSteps: 1 });
  expect(campClearLine(multiTurn.view, multiTurn.campAt, multiTurn.scout, [{ type: 'MoveUnit', unit: multiTurn.soldier.id, to: multiTurn.campAt }]))
    .toBe('Your Horseman moves in first and founds a city there.');
  expect(campClearLine(multiTurn.view, multiTurn.campAt, multiTurn.soldier, [{ type: 'MoveUnit', unit: multiTurn.scout.id, to: multiTurn.campAt }]))
    .toBe('Clears the camp and founds a city there.');

  // 6. Standing goto on adjacent Horseman counts when no order overrides it, and stops counting if Horseman gets SleepUnit.
  const standing = setupEmptyRace('Rome');
  const withGoto = setupEmptyRace('Rome', { soldierGoto: standing.campAt });
  expect(campClearLine(withGoto.view, withGoto.campAt, withGoto.scout, []))
    .toBe('Your Horseman moves in first and founds a city there.');
  expect(campClearLine(withGoto.view, withGoto.campAt, withGoto.scout, [{ type: 'SleepUnit', unit: withGoto.soldier.id }]))
    .toBe('Clears the camp for 50 Gold.');

  // 7. Same-kind tie (two adjacent Horsemen in round 1): lower unit ID enters first, disambiguated by direction.
  const twoHorses = setupEmptyRace('Rome', { scoutKind: 'Horseman', soldierKind: 'Horseman' });
  expect(campClearLine(twoHorses.view, twoHorses.campAt, twoHorses.soldier, [{ type: 'MoveUnit', unit: twoHorses.scout.id, to: twoHorses.campAt }]))
    .toBe('Your Horseman from the east moves in first and founds a city there.');
  expect(campClearLine(twoHorses.view, twoHorses.campAt, twoHorses.scout, [{ type: 'MoveUnit', unit: twoHorses.soldier.id, to: twoHorses.campAt }]))
    .toBe('This Horseman moves in first and founds a city there.');
});
