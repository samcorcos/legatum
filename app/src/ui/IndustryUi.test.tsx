// @vitest-environment happy-dom
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { CityView, PlayerView, SupplyView, UnitView } from '../types';
import { SupplyChips, SteelTip, MachinesTip } from './SupplyChips';
import { CityPanel } from './CityPanel';
import { UnitPanel } from './UnitPanel';
import { AirWing } from './AirWing';
import { TileCard } from './TileCard';
import { Settings } from '../screens/lobby/Settings';
import { visibleCorridors } from '../map/corridorOverlay';
import { itemSummary, availableToPlayer } from '../data';
import { showIndustryChips } from '../industry';
import type { Lobby } from '../lobby';

function supply(resource: SupplyView['resource'], total: number, used = 0): SupplyView {
  return {
    resource,
    revealed: true,
    revealed_by: null,
    supplied: { total, parts: total > 0 ? [[`${resource} deposit`, total]] : [] },
    used: { total: used, parts: [] },
    idle: [],
    held: [],
    spare: total - used,
  };
}

function makeView(over: Partial<PlayerView> = {}): PlayerView {
  const tiles = Array.from({ length: 64 }, () => ({
    explored: true,
    visible: true,
    terrain: 'Plains' as const,
    ruin: false,
    owner: 0 as number | null,
    road: 0,
  }));
  const berlin: CityView = {
    id: 1,
    owner: 0,
    name: 'Berlin',
    pos: { q: 1, r: 1 },
    population: 6,
    hp: 200,
    max_hp: 200,
    strength: 30,
    is_capital: true,
    walls: false,
    great_works: [],
    visible: true,
    detail: {
      yields: { total: { food: 14, production: 16, gold: 10, science: 8 }, sources: [], worked: [{ q: 1, r: 1 }], focus: 'Production', focus_reason: 'default' },
      food_stored: 10,
      growth_threshold: 40,
      turns_to_grow: 5,
      producing: { kind: 'Project', project: 'Gold' },
      production_stored: 0,
      production_cost: null,
      turns_to_complete: null,
      production_stall: null,
      idle_production_cap: 20,
      idle_production_waste: 0,
      buy_cost: null,
      buildings: ['Workshop', 'Forge', 'Factory'],
      options: [],
      unavailable: [],
      production_banked: [],
      territory: [{ q: 1, r: 1 }],
      next_claim: null,
      tile_base_price: 40,
      buyable_tiles: [],
      resistance: 0,
    },
  };
  const munich: CityView = {
    ...berlin,
    id: 2,
    name: 'Munich',
    pos: { q: 4, r: 1 },
    is_capital: false,
    detail: {
      ...berlin.detail!,
      producing: { kind: 'Building', building: 'Factory' },
      production_stored: 20,
      production_cost: 160,
      turns_to_complete: 6,
      buildings: ['Workshop', 'Forge'],
      options: [
        {
          item: { kind: 'Unit', unit: 'EarlyTank' },
          cost: 140,
          production_stored: 0,
          production_banked: 0,
          buy_cost: 280,
          buy_blocker: 'Needs a working Factory',
          yields: berlin.detail!.yields,
          turns: 10,
          supply_need: 'Oil',
          resource_blocker: 'Needs a working Factory',
        },
      ],
    },
  };
  return {
    me: 0,
    team: 0,
    turn: 90,
    turn_limit: 250,
    width: 8,
    height: 8,
    tiles,
    units: [],
    cities: [berlin, munich],
    players: [
      { id: 0, name: 'Player 1', faction: 'Germany', team: 0, is_human: true, alive: true, vp: 3, vp_sources: [], cities: 2, faction_goal_done: false, era: 6 },
      { id: 1, name: 'AI 2', faction: 'Rome', team: 1, is_human: false, alive: true, vp: 2, vp_sources: [], cities: 2, faction_goal_done: false, era: 6 },
    ],
    economy: {
      gold: 500,
      gold_per_turn: { total: 30, parts: [] },
      science_per_turn: { total: 40, parts: [] },
      upkeep: 0,
      bankruptcy: null,
    },
    supply: [supply('Iron', 6, 2), supply('Coal', 4, 1), supply('Oil', 4, 1)],
    industry: {
      steel_supply: 2,
      steel_used: 1,
      machines_supply: 2,
      machines_used: 1,
      machines_reserved: 0,
      factory_cities: [1],
      active_corridors: [
        { from: 1, to: 2, production: 12, path: [{ q: 1, r: 1 }, { q: 2, r: 1 }, { q: 3, r: 1 }, { q: 4, r: 1 }] },
      ],
    },
    rule_experiments: { industry: true },
    diplomacy: { queued: [], legacy: false, relations: [], proposals: [], superseded: [], peace_cooldowns: [], actions: [] },
    research: { era: 5, era_name: 'Machine Age', era_total: 6, era_known: 2, era_firsts: [], schedule: [], current: null, progress: 0, cost: null, turns_left: null, known: ['Industrialization', 'Combustion'], available: [], catalog: [], unlocks: [] },
    eras: [],
    objective_progress: [],
    standings: [{ team: 0, members: [0], vp: 3, target: 10 }],
    winner: null,
    finished: false,
    ...over,
  };
}

describe('Industry (Beta) Web UI', () => {
  it('renders the Advanced Setup Industry toggle with Beta badge and disables under Blitz', () => {
    const base: Lobby = {
      mode: 'solo',
      slots: [
        { kind: 'you', name: 'Player 1', faction: 'Germany', team: 0, difficulty: 'Hard' },
        { kind: 'ai', name: 'AI 2', faction: 'Random', team: 1, difficulty: 'Hard' },
      ],
      mapSize: 'Standard',
      seed: '42',
      difficulty: 'Hard',
    };
    const standardHtml = renderToStaticMarkup(<Settings lobby={base} onChange={() => {}} />);
    expect(standardHtml).toContain('data-testid="industry-toggle"');
    expect(standardHtml).toContain('data-testid="industry-beta"');
    expect(standardHtml).toContain('Coal and Oil sit in contested fields.');

    const blitzHtml = renderToStaticMarkup(<Settings lobby={{ ...base, blitz: true }} onChange={() => {}} />);
    expect(blitzHtml).toContain('Available in Standard games.');

    const guestHtml = renderToStaticMarkup(<Settings lobby={{ ...base, mode: 'host', industry: true }} />);
    expect(guestHtml).toContain('data-testid="industry-readonly"');
  });

  it('hides Steel and Machines chips in Ancient/Classical and shows them once Industrial/Factories exist', () => {
    const ancient = makeView({
      research: { era: 0, era_name: 'Ancient', era_total: 6, era_known: 0, era_firsts: [], schedule: [], current: null, progress: 0, cost: null, turns_left: null, known: [], available: [], catalog: [], unlocks: [] },
      industry: { steel_supply: 0, steel_used: 0, machines_supply: 0, machines_used: 0, factory_cities: [], active_corridors: [] },
    });
    expect(showIndustryChips(ancient)).toBe(false);
    expect(renderToStaticMarkup(<SupplyChips view={ancient} />)).not.toContain('supply-Steel');

    const machine = makeView();
    expect(showIndustryChips(machine)).toBe(true);
    const chipsHtml = renderToStaticMarkup(<SupplyChips view={machine} />);
    expect(chipsHtml).toContain('data-testid="supply-Steel"');
    expect(chipsHtml).toContain('data-testid="supply-Machines"');
    expect(chipsHtml).toContain('>1/2<');

    const steelTip = renderToStaticMarkup(<SteelTip view={machine} />);
    expect(steelTip).toContain('Factory in Berlin');
    expect(steelTip).toContain('Berlin → Munich');
    expect(steelTip).toContain('Upgraded into Machines');

    const machinesTip = renderToStaticMarkup(<MachinesTip view={machine} />);
    expect(machinesTip).toContain('Steel (working Factories)');
    expect(machinesTip).toContain('Oil supplied');
    expect(machinesTip).toContain('Limited by Steel: build another working Factory');
  });

  it('shows working Factory, blocked Tank refusal, and road-corridor transfer lines in CityPanel', () => {
    const view = makeView();
    const textOf = (html: string) => {
      const div = document.createElement('div');
      div.innerHTML = html;
      return div.textContent ?? '';
    };
    const donorText = textOf(renderToStaticMarkup(<CityPanel city={view.cities[0]!} view={view} />));
    expect(donorText).toContain('Working Factory · supplies 1 Steel');
    expect(donorText).toContain('Sending 12 Production by road to Munich');

    const recipText = textOf(renderToStaticMarkup(<CityPanel city={view.cities[1]!} view={view} />));
    expect(recipText).toContain('+12 Production by road from Berlin');
    expect(recipText).toContain('Needs a working Factory');
    expect(recipText).toContain('Uses 1 Machines');
  });

  it('shows Egypt 0-Production Workshop/Forge/Factory note in Industry mode', () => {
    expect(availableToPlayer('Egypt', { kind: 'Building', building: 'Workshop' }, false)).toBe(false);
    expect(availableToPlayer('Egypt', { kind: 'Building', building: 'Workshop' }, true)).toBe(true);
    expect(availableToPlayer('Egypt', { kind: 'Building', building: 'Factory' }, true)).toBe(true);
    expect(itemSummary({ kind: 'Building', building: 'Workshop' }, 'Egypt', true)).toBe(
      '0 Production (Egypt); unlocks Steel, Machines, tanks and aircraft',
    );
  });

  it('shows unsupplied_steel warning on UnitPanel and AirWing', () => {
    const tank: UnitView = {
      id: 10,
      owner: 0,
      kind: 'EarlyTank',
      pos: { q: 2, r: 1 },
      hp: 100,
      moves_left: 3,
      max_moves: 3,
      goto: null,
      fortify: 0,
      strength: 52,
      ranged: 0,
      range: 0,
      military: true,
      upgrade_cost: null,
      unsupplied: null,
      unsupplied_steel: true,
      unsupplied_loss: 13,
    };
    const view = makeView({
      units: [tank],
      aircraft: [{ id: 20, owner: 0, kind: 'Biplane', city: 1, hp: 100, unsupplied: null, unsupplied_steel: true }],
    });
    const unitHtml = renderToStaticMarkup(<UnitPanel unit={tank} view={view} />);
    expect(unitHtml).toContain('data-testid="unit-unsupplied-steel"');
    expect(unitHtml).toContain('no Steel supply — needs a working Factory');
    expect(unitHtml).toContain('was 52: no Steel');

    const airHtml = renderToStaticMarkup(<AirWing city={view.cities[0]!} view={view} planeId={20} />);
    expect(airHtml).toContain('data-testid="unit-unsupplied-steel"');
    expect(airHtml).toContain('no Steel supply — needs a working Factory');
  });

  it('exposes interrupted corridor passes in corridorOverlay and TileCard tooltip', () => {
    const blockedHex = { q: 2, r: 1 };
    const view = makeView({
      industry: {
        steel_supply: 2,
        steel_used: 0,
        machines_supply: 2,
        machines_used: 0,
        factory_cities: [1],
        active_corridors: [{ from: 1, to: 2, production: 0, path: [], blocked_at: blockedHex }],
      },
    });
    expect(visibleCorridors(view, 1)).toHaveLength(1);
    expect(visibleCorridors(view, 1)[0]).toMatchObject({ selected: true, blocked: true });

    const tileHtml = renderToStaticMarkup(<TileCard view={view} hex={blockedHex} />);
    expect(tileHtml).toContain('data-testid="tile-corridor-blocked"');
    expect(tileHtml).toContain('Supply to Munich interrupted at this pass');
  });
});
