// @vitest-environment happy-dom
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { CityView, Order, PlayerView, ProductionOption, SupplyView, UnitView } from '../types';
import { SupplyChips, SteelTip, MachinesTip, MicrochipsTip, MunitionsTip, SupplyTip, industryChips, spareText } from './SupplyChips';
import { armyRows } from '../armyUpgrades';
import { describeOrder } from '../orders';
import { liveResourceBlocker, pendingSupply, purchasePreviews } from './productionPurchases';
import { upgradeCheck } from './UnitImprovements';
import { unlockHover } from './unlockCardModel';
import { techCardUnlocks } from './techCardUnlocks';
import { artilleryRule, siegeRule } from '../data';
import { GuideContent } from './GuideContent';
import { CityPanel } from './CityPanel';
import { UnitPanel } from './UnitPanel';
import { AirWing } from './AirWing';
import { AirWingPage } from '../mobile/pages/AirWingPage';
import { statTiles } from '../mobile/pages/unitFacts';
import { buildCards, cityNow, detailFacts, waitReason } from '../mobile/trays/cityCards';
import { blockerChip, shortReason } from '../whereToBuild';
import { resourceUsersThisEra, usedEntries } from '../resources';
import { TileCard } from './TileCard';
import { Settings } from '../screens/lobby/Settings';
import { drawCorridorCutMarkers, visibleCorridors } from '../map/corridorOverlay';
import { itemSummary, availableToPlayer } from '../data';
import { EGYPT_INDUSTRY_NOTE, MUNITIONS_UNITS, STEEL_UNITS, projectMicrochips, showIndustryChips, unitIndustrySupplyKinds, upgradeIndustrySupplyNeeds } from '../industry';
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
      options: [
        {
          item: { kind: 'Unit', unit: 'EarlyTank' },
          cost: 140,
          production_stored: 0,
          production_banked: 0,
          buy_cost: 280,
          yields: {
            total: { food: 10, production: 14, gold: 8, science: 6 },
            worked: [],
            sources: [],
            focus: 'Balanced',
            focus_reason: '',
          },
          turns: 10,
          supply_need: 'Oil',
        },
      ],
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
      options: [],
      unavailable: [
        {
          item: { kind: 'Unit', unit: 'EarlyTank' },
          cost: 140,
          reason: 'Needs a working Factory',
          production_banked: 0,
        },
      ],
    },
  };
  return {
    me: 0,
    team: 0,
    world_age: 1,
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
    standings: [{ team: 0, members: [0], vp: 3, target: 10 }],
    winner: null,
    finished: false,
    ...over,
  };
}

describe('Industry (Beta) Web UI', () => {
  it('shows the same requirements for both sides of each Industry upgrade', () => {
    expect(STEEL_UNITS).toEqual(['Crossbowman', 'Knight', 'Cuirassier', 'Cavalry']);
    expect(MUNITIONS_UNITS).toEqual(['Musketman', 'Arquebusier', 'Rifleman', 'FieldCannon', 'TrenchInfantry', 'Howitzer', 'Infantry', 'Artillery', 'Bomber', 'RocketArtillery', 'JetBomber', 'StealthBomber']);
    for (const unit of MUNITIONS_UNITS) expect(unitIndustrySupplyKinds(unit)).toContain('Munitions');
    expect(upgradeIndustrySupplyNeeds('Biplane', 'Bomber')).toEqual(['Munitions']);
    expect(upgradeIndustrySupplyNeeds('Bomber', 'JetBomber')).toEqual(['Microchips']);
    expect(unitIndustrySupplyKinds('StealthBomber')).toEqual(['Microchips', 'Munitions']);
    expect(upgradeIndustrySupplyNeeds('Crossbowman', 'Arquebusier')).toEqual(['Munitions']);
    expect(upgradeIndustrySupplyNeeds('Musketman', 'Rifleman')).toEqual([]);
    expect(unitIndustrySupplyKinds('Tank')).toEqual(['Machines']);
    expect(unitIndustrySupplyKinds('StealthFighter')).toEqual(['Microchips']);
  });

  it('offers the unused chip of a running batch beside a younger idle Tank', () => {
    const view = makeView({ industry: {
      steel_supply: 1, steel_used: 2, machines_supply: 1, machines_used: 2, factory_cities: [1],
      chip_fab_cities: [1], silicon_available: 1, oil_available: 1, microchips_supply: 2, microchips_used: 1,
    } });
    expect(industryChips(view, []).microchips.spare).toBe(1);
    expect(projectMicrochips(view.industry!).blocker).toBeNull();
    expect(projectMicrochips(view.industry!, { chips: 1 }).blocker).toContain('Chip Fab');
    view.aircraft = [{ id: 76, owner: 0, kind: 'JetFighter', city: 1, hp: 100 }];
    view.cities[0]!.detail!.producing = { kind: 'Unit', unit: 'CombatDrone' };
    view.industry!.microchips_reserved = 1;
    const disband: Order = { type: 'DisbandUnit', unit: 76 };
    expect(industryChips(view, [disband]).microchips).toMatchObject({ used: 1, supply: 0, spare: 0 });
    Object.assign(view.industry!, { microchips_idle: 1, microchips_supply: 0, microchips_reserved: 0 });
    expect(projectMicrochips(view.industry!).blocker).toContain('Factory');
  });

  it('charges only whole Chip Fab batches across cities, with one less Oil after Nuclear Fission', () => {
    const view = makeView({
      industry: { steel_supply: 1, steel_used: 0, machines_supply: 1, machines_used: 0, factory_cities: [1],
        chip_fab_cities: [1], silicon_available: 1, oil_available: 2, microchips_supply: 2 },
      supply: [supply('Oil', 2), supply('Silicon', 1)],
    });
    const orders: Order[] = [
      { type: 'SetProduction', city: 2, item: { kind: 'Unit', unit: 'JetFighter' } },
      { type: 'SetProduction', city: 1, item: { kind: 'Unit', unit: 'CombatDrone' } },
    ];
    expect(industryChips(view, orders.slice(0, 1)).microchips).toMatchObject({ used: 1, spare: 1 });
    expect(industryChips(view, orders).microchips).toMatchObject({ used: 2, spare: 0 });
    const pending = pendingSupply(view, orders);
    expect(pending.net.get('Oil')).toBe(2);
    expect(pending.net.get('Silicon')).toBe(1);
    expect(pending.machinesDelta).toBe(1);
    view.industry!.nuclear_fission = true;
    expect(pendingSupply(view, orders).net.get('Oil')).toBe(1);
    const fab = { kind: 'Building', building: 'ChipFab' } as const;
    expect(itemSummary(fab, 'Germany', true)).toContain('1 Machines + 1 Oil + 1 Silicon → 2 Microchips');
    expect(itemSummary(fab, 'Germany', true, ['NuclearFission'])).toContain('1 Machines + 1 Silicon → 2 Microchips');
  });

  it('shows both idle allocations on Rocket Artillery and preserves older tank upgrades at negative net Oil', () => {
    const rocket: UnitView = {
      id: 21, owner: 0, kind: 'RocketArtillery', pos: { q: 1, r: 1 }, hp: 100, moves_left: 2, max_moves: 2,
      goto: null, fortify: 0, strength: 30, ranged: 42, range: 3, military: true, upgrade_cost: null,
      unsupplied_manufactured: 'Microchips', also_unsupplied: 'Munitions', unsupplied_steel: true,
    };
    const tank: UnitView = {
      ...rocket, id: 22, kind: 'EarlyTank', upgrade_to: 'Tank', upgrade_cost: 80,
      unsupplied_manufactured: null, also_unsupplied: null, unsupplied_steel: false,
    };
    const view = makeView({ units: [rocket, tank] });
    view.research.known.push('ArmouredWarfare');
    Object.assign(view.industry!, { microchips_used: 3, microchips_idle: 3, oil_available: -1, machines_supply: 1 });
    expect(renderToStaticMarkup(<UnitPanel unit={rocket} view={view} />)).toContain('short of Microchips and Munitions');
    expect(renderToStaticMarkup(<MunitionsTip view={view} />)).toContain('1 idle');
    expect(upgradeCheck(tank, view, 500)?.blocker).toBeNull();
    expect(industryChips(view, [{ type: 'DisbandUnit', unit: rocket.id }]).microchips.idle).toBe(2);
  });

  it('lists a bomber under both materials and frees only the covered allocation on disband', () => {
    const view = makeView({ aircraft: [{ id: 76, owner: 0, kind: 'Bomber', city: 1, hp: 100,
      unsupplied_manufactured: 'Munitions', unsupplied_steel: true }] });
    Object.assign(view.industry!, { munitions_used: 1, munitions_idle: 1, munitions_supply: 0 });
    const works = renderToStaticMarkup(<MunitionsTip view={view} />);
    expect(works).toContain('Show Bomber on the map');
    expect(works).toContain('1 idle');
    const machines = renderToStaticMarkup(<MachinesTip view={view} />);
    expect(machines).toContain('Show Bomber on the map');
    expect(machines).not.toContain('1 idle');
    const freed = pendingSupply(view, [{ type: 'DisbandUnit', unit: 76 }]);
    expect(freed).toMatchObject({ munitionsDelta: -1, machinesDelta: -1, munitionsCoveredFreed: 0, machinesCoveredFreed: 1 });
    expect(freed.freed).toEqual(new Map([['Niter', 1], ['Coal', 1], ['Oil', 1]]));
  });

  it('shows when Coal appears and what a spare input can pay for', () => {
    const { research } = makeView();
    const reveals = (tech: 'Machinery' | 'Industrialization') =>
      techCardUnlocks(research, tech, 'Germany', true).map((u) => u.label);
    expect(reveals('Machinery')).toContain('Reveals Coal on the map');
    expect(reveals('Industrialization')).not.toContain('Reveals Coal on the map');
    expect(spareText(supply('Coal', 2), 3, 'Germany', true)).toContain('1 Munitions with 1 Niter');
    expect(spareText(supply('Niter', 2), 3, 'Germany', true)).toContain('1 Munitions with 1 Coal');
  });

  it('connects each recipe to research before demand and names users after research', () => {
    const view = makeView();
    const before = industryChips(view);
    expect(before.steel.summary).toContain('Machinery unlocks Crossbowmen');
    expect(before.munitions.summary).toContain('Pike and Shot unlocks Musketmen and Arquebusiers');
    expect(before.machines.summary).toContain('Automobile unlocks Early Tanks');
    const works = { kind: 'Building', building: 'MunitionsWorks' } as const;
    expect(itemSummary(works, 'Germany', true)).toContain('1 Niter + 1 Coal → 1 Munitions · up to 2 per Works · Pike and Shot');
    const after = industryChips({ ...view, research: { ...view.research, known: [...view.research.known, 'PikeAndShot'] } });
    expect(after.munitions.summary).toContain('Musketmen through Infantry');
    expect(after.munitions.summary).not.toContain('Pike and Shot');
    expect(itemSummary({ kind: 'Building', building: 'Forge' }, 'Germany')).not.toContain('Machinery');
  });

  it('omits the Industry option from host and guest settings', () => {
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
    const guestHtml = renderToStaticMarkup(<Settings lobby={{ ...base, mode: 'host', provinces: true, colonies: true }} />);
    for (const html of [standardHtml, guestHtml]) {
      expect(html).not.toContain('Industry');
      expect(html).toContain('Provinces');
      expect(html).toContain('Colonies');
      expect(html).toContain('Sailing and Banking');
    }
  });

  it('hides Steel and Machines chips in Ancient/Classical and shows them once Industrial/Factories exist', () => {
    const base = makeView();
    const ancient = makeView({
      cities: [{ ...base.cities[0]!, detail: { ...base.cities[0]!.detail!, buildings: ['Granary'], options: [] } }],
      research: { era: 0, era_name: 'Ancient', era_total: 6, era_known: 0, era_firsts: [], schedule: [], current: null, progress: 0, cost: null, turns_left: null, known: [], available: [], catalog: [], unlocks: [] },
      industry: { steel_supply: 0, steel_used: 0, machines_supply: 0, machines_used: 0, factory_cities: [], active_corridors: [] },
    });
    expect(showIndustryChips(ancient)).toBe(false);
    expect(renderToStaticMarkup(<SupplyChips view={ancient} />)).not.toContain('supply-Steel');

    ancient.research.known.push('Combustion');
    expect(renderToStaticMarkup(<SupplyChips view={ancient} />)).toContain('supply-Machines');
    expect(renderToStaticMarkup(<MachinesTip view={ancient} />)).toContain('each working Factory turns');

    const machine = makeView();
    expect(showIndustryChips(machine)).toBe(true);
    const chipsHtml = renderToStaticMarkup(<SupplyChips view={machine} />);
    expect(chipsHtml).toContain('data-testid="supply-Steel"');
    expect(chipsHtml).toContain('data-testid="supply-Machines"');
    expect(chipsHtml).toContain('steel-64.png');
    expect(chipsHtml).toContain('machines-64.png');
    expect(chipsHtml).toContain('supply-art');
    expect(chipsHtml).toContain('>1/2<');

    const steelTip = renderToStaticMarkup(<SteelTip view={machine} />);
    expect(steelTip).toContain('Ruhr Foundry in Berlin');
    expect(steelTip).toContain('Berlin → Munich');
    expect(steelTip).toContain('Assembled into Machines');

    const machinesTip = renderToStaticMarkup(<MachinesTip view={machine} />);
    expect(machinesTip).toContain('Working Factories');
    expect(machinesTip).toContain('Oil supplied');
    expect(machinesTip).toContain('Limited by Factories');
  });

  it('reserves Steel during conversion and keeps the new buildings out of standard games', () => {
    for (const building of ['FertilizerWorks', 'HaberBoschPlant', 'MunitionsWorks', 'ChipFab'] as const) {
      const item = { kind: 'Building' as const, building };
      expect(availableToPlayer('Germany', item)).toBe(false);
      expect(availableToPlayer('Germany', item, true)).toBe(true);
    }
    const view = makeView();
    const city = view.cities[0]!;
    city.detail!.producing = { kind: 'Building', building: 'HaberBoschPlant' };
    expect(renderToStaticMarkup(<SteelTip view={view} />)).not.toContain('Factory in Berlin');
    expect(renderToStaticMarkup(<CityPanel city={city} view={view} />)).toContain('Steel reserved for Haber–Bosch Plant');
    city.detail!.producing = null;
    city.detail!.buildings.push('HaberBoschPlant');
    expect(renderToStaticMarkup(<SteelTip view={view} />)).not.toContain('Factory in Berlin');
    expect(renderToStaticMarkup(<CityPanel city={city} view={view} />)).toContain('Synthetic ammonia · supplies 2 Niter');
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
    expect(donorText).toContain('Uses 1 Machines');

    const recipText = textOf(renderToStaticMarkup(<CityPanel city={view.cities[1]!} view={view} />));
    expect(recipText).toContain('+12 Production by road from Berlin');
    expect(recipText).toContain('Needs a working Factory');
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
    expect(unitHtml).toContain('no Steel supply — needs a working Forge and Iron');
    expect(unitHtml).toContain('was 52: no Steel');

    const airHtml = renderToStaticMarkup(<AirWing city={view.cities[0]!} view={view} planeId={20} />);
    expect(airHtml).toContain('data-testid="unit-unsupplied-steel"');
    expect(airHtml).toContain('no Steel supply — needs a working Forge and Iron');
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

  it('preserves Factory and Machines blockers across desktop, queue, and phone even with spare raw supply', () => {
    const view = makeView({
      supply: [supply('Iron', 6, 1), supply('Coal', 4, 1), supply('Oil', 4, 1), supply('Silicon', 4, 0)],
    });
    const munich = view.cities[1]!;
    const futureBlocker = 'Needs 1 Machines: build a working Factory for Steel.';
    const munichWithQueue: CityView = {
      ...munich,
      detail: {
        ...munich.detail!,
        producing: { kind: 'Building', building: 'Factory' },
        production_queue: [
          { kind: 'Unit', unit: 'EarlyTank' },
          { kind: 'Unit', unit: 'AutonomousArmour' },
        ],
        options: [
          {
            item: { kind: 'Unit', unit: 'AutonomousArmour' },
            cost: 240,
            production_stored: 0,
            production_banked: 0,
            buy_cost: 480,
            buy_blocker: futureBlocker,
            yields: munich.detail!.yields,
            turns: 14,
            supply_need: 'Silicon',
            resource_blocker: futureBlocker,
          },
        ],
        unavailable: [
          {
            item: { kind: 'Unit', unit: 'EarlyTank' },
            cost: 140,
            reason: 'Needs a working Factory',
            production_banked: 0,
          },
        ],
      },
    };
    const v2 = { ...view, cities: [view.cities[0]!, munichWithQueue] };

    expect(shortReason('Needs a working Factory', 'Oil')).toBe('Needs a working Factory');
    expect(blockerChip('Needs a working Factory', 'Oil')).toBeNull();
    expect(shortReason(futureBlocker, 'Silicon')).toBe('Needs Machines');
    expect(blockerChip(futureBlocker, 'Silicon')).toBe('Machines');

    const panelHtml = renderToStaticMarkup(<CityPanel city={munichWithQueue} view={v2} />);
    expect(panelHtml).not.toContain('Open Oil supply');
    expect(panelHtml).not.toContain('Open Silicon supply');
    expect(panelHtml).toContain('Open Machines supply');
    expect(panelHtml).toContain('after Factory');

    const cards = buildCards({ view: v2, city: munichWithQueue, orders: [] }, null);
    expect(cards.find((c) => c.key === 'u:EarlyTank')?.why).toBe('Needs a working Factory');
    expect(cards.find((c) => c.key === 'u:AutonomousArmour')?.why).toBe('Needs Machines');
    const nowBehindFactory = cityNow({ view: v2, city: munichWithQueue, orders: [] });
    expect(nowBehindFactory.rows[0]?.note).toBe('After Factory');
    expect(nowBehindFactory.rows[0]?.note).not.toContain('Needs Oil');
    expect(nowBehindFactory.rows[1]?.note).toContain('Needs Machines');
    expect(nowBehindFactory.rows[1]?.note).not.toContain('Needs Silicon');

    // When EarlyTank is queued without Factory ahead of it, phone queue preserves "Needs a working Factory".
    const munichNoFactory: CityView = {
      ...munichWithQueue,
      detail: {
        ...munichWithQueue.detail!,
        producing: { kind: 'Building', building: 'Granary' },
        production_queue: [{ kind: 'Unit', unit: 'EarlyTank' }],
      },
    };
    const nowNoFactory = cityNow({ view: { ...v2, cities: [view.cities[0]!, munichNoFactory] }, city: munichNoFactory, orders: [] });
    expect(nowNoFactory.rows[0]?.note).toBe('Needs a working Factory');
    expect(waitReason(munichWithQueue, { kind: 'Unit', unit: 'AutonomousArmour' })).toBe('needs Machines');

    // The phone Guide teaches production directly.
    const phoneGuideHtml = renderToStaticMarkup(<GuideContent section="cities" phone />);
    expect(phoneGuideHtml).toContain('1 Iron → 1 Steel');
    expect(phoneGuideHtml).not.toContain('Turn on Industry');
    expect(phoneGuideHtml).not.toContain('Advanced settings');
  });

  it.each([
    ['Fighter', 'Uses 1 Machines'],
    ['Bomber', 'Uses 1 Machines · 1 Munitions'],
    ['JetBomber', 'Uses 1 Microchip · 1 Munitions'],
    ['StealthBomber', 'Uses 1 Microchip · 1 Munitions'],
  ] as const)('shows all held supplies on the desktop %s card', (kind, expected) => {
    const view = makeView({ aircraft: [{ id: 21, owner: 0, kind, city: 1, hp: 100 }] });
    const panel = document.createElement('div');
    panel.innerHTML = renderToStaticMarkup(<AirWing city={view.cities[0]!} view={view} planeId={21} />);
    expect(panel.querySelector('.up-stat-wide b')?.textContent).toBe(expected);
  });

  it('shows the engine penalty for an idle Jet Fighter and the Microchips it needs', () => {
    const view = makeView({
      aircraft: [{ id: 21, owner: 0, kind: 'JetFighter', city: 1, hp: 100, unsupplied_manufactured: 'Microchips', unsupplied_steel: true }],
    });
    Object.assign(view.industry!, { microchips_used: 1, microchips_idle: 1, microchips_supply: 0 });
    const panel = document.createElement('div');
    panel.innerHTML = renderToStaticMarkup(<AirWing city={view.cities[0]!} view={view} planeId={21} />);
    expect(panel.querySelector('[data-testid="air-strength"]')?.textContent).toBe('57');
    expect(panel.textContent).toContain('Uses 1 Microchip');
    expect(panel.querySelector('.amt-microchip img')).toBeTruthy();
    expect(renderToStaticMarkup(<SupplyChips view={view} />)).toContain('data-testid="supply-Microchips"');
    const tip = renderToStaticMarkup(<MicrochipsTip view={view} />);
    expect(tip).toContain('Jet Fighter');
    expect(tip).toContain('1 idle');
    expect(tip).toContain('build a Chip Fab');
    expect(shortReason('Needs 1 Microchip: Machines need Steel from a working Forge.', null)).toBe('Needs Microchips');
    expect(blockerChip('Needs 1 Microchip: each Chip Fab needs 1 Silicon.', null)).toBe('Microchips');
  });

  it('shows Machines on phone AirWingPage for a Fighter', () => {
    const view = makeView({ aircraft: [{ id: 21, owner: 0, kind: 'Fighter', city: 1, hp: 100 }] });
    const html = renderToStaticMarkup(<AirWingPage plane={view.aircraft![0]!} city={view.cities[0]!} view={view} rest={[]} onClose={() => {}} />);
    expect(html).toContain('>Machines<');
    expect(html).toContain('machines-64.png');
    expect(html).toContain('Frees a hangar slot and 1 Machines');
  });

  it('applies Industry Egypt eligibility, upgrade chain, and 0-Production summary in phone cityCards', () => {
    const base = makeView();
    const thebes: CityView = {
      ...base.cities[0]!,
      name: 'Thebes',
      detail: {
        ...base.cities[0]!.detail!,
        producing: null,
        buildings: [],
        options: [
          {
            item: { kind: 'Building', building: 'Workshop' },
            cost: 60,
            production_stored: 0,
            production_banked: 0,
            buy_cost: 120,
            buy_blocker: null,
            yields: base.cities[0]!.detail!.yields,
            turns: 5,
            supply_need: null,
            resource_blocker: null,
          },
        ],
        unavailable: [
          { item: { kind: 'Building', building: 'Forge' }, cost: 90, reason: 'Build in a city with Workshop', prerequisite_building: 'Workshop', production_banked: 0 },
          { item: { kind: 'Building', building: 'Factory' }, cost: 160, reason: 'Build in a city with Forge', prerequisite_building: 'Forge', production_banked: 0 },
        ],
      },
    };
    const egyptView: PlayerView = {
      ...base,
      players: [
        { ...base.players[0]!, faction: 'Egypt' },
        base.players[1]!,
      ],
      cities: [thebes],
    };
    const cards = buildCards({ view: egyptView, city: thebes, orders: [] }, null);
    const workshop = cards.find((c) => c.key === 'b:Workshop')!;
    const forge = cards.find((c) => c.key === 'b:Forge')!;
    const factory = cards.find((c) => c.key === 'b:Factory')!;
    expect(workshop).toBeDefined();
    expect(forge).toBeDefined();
    expect(factory).toBeDefined();
    expect(forge.queueable).toBe(true);
    expect(forge.after).toBe('Workshop');
    expect(forge.chain.map((i) => i.kind === 'Building' && i.building)).toEqual(['Workshop', 'Forge']);
    expect(factory.chain.map((i) => i.kind === 'Building' && i.building)).toEqual(['Workshop', 'Forge', 'Factory']);
    expect(detailFacts(workshop, egyptView, thebes).effect).toBe(EGYPT_INDUSTRY_NOTE);
    expect(detailFacts(workshop, egyptView, thebes).effect).not.toContain('+2 Production');
  });

  it('uses Industry-aware raw resource tooltips, Iron target lookup, and gates showIndustryChips past bare Era 4', () => {
    const era4PreIndustrial = makeView({
      research: { era: 4, era_name: 'Industrial', era_total: 6, era_known: 1, era_firsts: [], schedule: [], current: null, progress: 0, cost: null, turns_left: null, known: ['Rifling'], available: [], catalog: [], unlocks: [] },
      industry: { steel_supply: 0, steel_used: 0, machines_supply: 0, machines_used: 0, factory_cities: [], active_corridors: [] },
      cities: [{ ...makeView().cities[0]!, detail: { ...makeView().cities[0]!.detail!, buildings: ['Workshop'], options: [] } }],
    });
    expect(showIndustryChips(era4PreIndustrial)).toBe(false);

    const oilEra5 = resourceUsersThisEra('Oil', 5, 'Germany', true);
    expect(oilEra5).toContain('Early Tanks and Biplanes');
    expect(oilEra5).not.toContain('Trench Infantry');
    expect(oilEra5).not.toContain('Howitzers');
    expect(oilEra5).not.toContain('Stock Exchanges');

    const trench: UnitView = {
      id: 77, owner: 0, kind: 'TrenchInfantry', pos: { q: 2, r: 2 }, hp: 100, moves_left: 2, max_moves: 2,
      goto: null, fortify: 0, strength: 45, ranged: 0, range: 0, military: true, upgrade_cost: null,
    };
    const coalSupply: SupplyView = {
      resource: 'Coal', revealed: true, revealed_by: 'Machinery',
      supplied: { total: 4, parts: [['Coal deposit', 4]] },
      used: { total: 1, parts: [['Trench Infantry', 1]] },
      idle: [], held: [], spare: 3,
    };
    const v = makeView({ units: [trench], supply: [coalSupply, supply('Oil', 4, 0)] });
    const entries = usedEntries(v, coalSupply);
    expect(entries[0]?.targets).toEqual([{ kind: 'unit', id: 77, hex: { q: 2, r: 2 } }]);
    const oilTipHtml = renderToStaticMarkup(<SupplyTip s={v.supply![1]!} view={v} era={5} />);
    expect(oilTipHtml).not.toContain('Stock Exchanges');
    expect(oilTipHtml).not.toContain('Trench Infantry');
  });

  it('handles Steel-only and combined shortages in unitFacts, scopes Factory status to own cities, and prefers selected blocked pass', () => {
    const tank: UnitView = {
      id: 10, owner: 0, kind: 'EarlyTank', pos: { q: 2, r: 1 }, hp: 100, moves_left: 3, max_moves: 3,
      goto: null, fortify: 0, strength: 52, ranged: 0, range: 0, military: true, upgrade_cost: null,
      unsupplied: null, unsupplied_steel: true, unsupplied_loss: 13,
    };
    const steelTiles = statTiles(tank, { moves: 3, fullStrength: 52, idleLoss: 13, level: 0, mine: true });
    expect(steelTiles[0]?.tip).toBe('Strength 39 in attack and defence. Short of Steel: 52 once supplied.');
    const combinedTiles = statTiles({ ...tank, unsupplied: 'Oil' }, { moves: 3, fullStrength: 52, idleLoss: 13, level: 0, mine: true });
    expect(combinedTiles[0]?.tip).toBe('Strength 39 in attack and defence. Short of Oil and Steel: 52 once supplied.');

    // Foreign Factory city must not read as idle just because it is absent from viewer's factory_cities.
    const base = makeView();
    const romanFactory: CityView = { ...base.cities[0]!, id: 55, owner: 1, name: 'Rome' };
    const foreignHtml = renderToStaticMarkup(<CityPanel city={romanFactory} view={{ ...base, cities: [...base.cities, romanFactory] }} />);
    expect(foreignHtml).not.toContain('city-idle-factory');
    expect(foreignHtml).not.toContain('city-working-factory');

    // Shared blocked pass prefers the selected corridor's label even when it appears second.
    const pass = { q: 2, r: 1 };
    const sharedView = makeView({
      cities: [...base.cities, { ...base.cities[1]!, id: 3, name: 'Dresden', pos: { q: 5, r: 1 } }],
      industry: {
        steel_supply: 2, steel_used: 0, machines_supply: 2, machines_used: 0, factory_cities: [1],
        active_corridors: [
          { from: 1, to: 2, production: 0, path: [], blocked_at: pass },
          { from: 1, to: 3, production: 0, path: [], blocked_at: pass },
        ],
      },
    });
    const texts: string[] = [];
    const ctx = {
      save() {}, restore() {}, beginPath() {}, arc() {}, fill() {}, stroke() {}, moveTo() {}, lineTo() {}, rect() {},
      measureText: (t: string) => ({ width: t.length * 6 }),
      fillText: (t: string) => { texts.push(t); },
    } as unknown as CanvasRenderingContext2D;
    drawCorridorCutMarkers(ctx, sharedView, 3, (h) => ({ x: h.q * 60, y: h.r * 60 }), 48, 800, 600, 'atlas');
    expect(texts).toEqual(['Cut · Dresden']);
  });

  it('matches core for Round 2 forecasts: Haber–Bosch direct Steel, queued-item skip, Munitions chip projection, and upgrade parity (#3691)', () => {
    const base = makeView();
    const berlin = base.cities[0]!;
    const opt = (item: ProductionOption['item'], extra: Partial<ProductionOption> = {}): ProductionOption => ({
      item,
      cost: 120,
      production_stored: 0,
      production_banked: 0,
      buy_cost: 240,
      buy_blocker: null,
      yields: berlin.detail!.yields,
      turns: 4,
      supply_need: null,
      resource_blocker: null,
      ...extra,
    });

    // 1. Haber–Bosch Plant blocks when direct Steel is committed, and unblocks when replacing a Knight build.
    const knightItem = { kind: 'Unit' as const, unit: 'Knight' as const };
    const plantItem = { kind: 'Building' as const, building: 'HaberBoschPlant' as const };
    const granaryItem = { kind: 'Building' as const, building: 'Granary' as const };
    const spearItem = { kind: 'Unit' as const, unit: 'Spearman' as const };
    const rifleItem = { kind: 'Unit' as const, unit: 'Rifleman' as const };
    const plantCity: CityView = {
      ...berlin,
      detail: {
        ...berlin.detail!,
        buildings: ['Workshop', 'Forge', 'Factory'],
        producing: knightItem,
        production_queue: [],
        options: [opt(knightItem), opt(plantItem), opt(granaryItem), opt(spearItem), opt(rifleItem)],
      },
    };
    const plantView = makeView({
      cities: [plantCity],
      industry: {
        steel_supply: 1,
        steel_used: 0,
        steel_direct_used: 0,
        steel_reserved: 1,
        machines_supply: 0,
        machines_used: 0,
        forge_cities: [1],
        factory_cities: [1],
        munitions_cities: [],
        active_corridors: [],
      },
    });
    // Replacing the active Knight build frees its 1 Steel, so Haber–Bosch Plant is allowed.
    const psReplace = pendingSupply(plantView, [{ type: 'SetProduction', city: 1, item: granaryItem }], []);
    expect(liveResourceBlocker(plantView, plantCity, opt(plantItem), psReplace)).toBeNull();
    // Buying a Knight in the city consumes the 1 Steel, so Haber–Bosch Plant becomes blocked.
    const psBuyKnight = pendingSupply(plantView, [
      { type: 'SetProduction', city: 1, item: granaryItem },
      { type: 'BuyItem', city: 1, item: knightItem },
    ], []);
    expect(liveResourceBlocker(plantView, plantCity, opt(plantItem), psBuyKnight)).toContain('Steel');

    // 2. Buying an active Granary skips an impossible queued Rifleman/Knight and advances to Spearman.
    const skipCity: CityView = {
      ...plantCity,
      detail: {
        ...plantCity.detail!,
        producing: granaryItem,
        production_queue: [rifleItem, spearItem],
      },
    };
    const skipView = makeView({
      economy: { ...base.economy, gold: 1000 },
      cities: [skipCity],
      supply: [supply('Iron', 2, 1), supply('Niter', 1, 0), supply('Coal', 1, 0)],
      industry: {
        steel_supply: 1,
        steel_used: 0,
        steel_direct_used: 0,
        munitions_supply: 0,
        munitions_used: 0,
        niter_for_munitions: 1,
        coal_available: 1,
        machines_supply: 0,
        machines_used: 0,
        forge_cities: [1],
        munitions_cities: [],
        factory_cities: [],
        active_corridors: [],
      },
    });
    const afterBuyGranary = pendingSupply(skipView, [{ type: 'BuyItem', city: 1, item: granaryItem }], []);
    expect(afterBuyGranary.effectiveProducing.get(1)).toEqual(spearItem);

    // 3. Munitions chip updates on Musketman -> Rifleman upgrade, Musketman build, and disband, and names missing converter.
    const musket: UnitView = {
      id: 41, owner: 0, kind: 'Musketman', pos: { q: 1, r: 1 }, hp: 100, moves_left: 2, max_moves: 2,
      goto: null, fortify: 0, strength: 25, ranged: 0, range: 0, military: true,
      upgrade_to: 'Rifleman', upgrade_cost: 60, upgrade_steps: ['Rifleman'],
    };
    const munView = makeView({
      economy: { ...base.economy, gold: 500 },
      units: [musket],
      research: { ...base.research, known: ['Machinery', 'Gunpowder', 'PikeAndShot', 'Rifling'] },
      supply: [supply('Iron', 2, 0), supply('Niter', 1, 1), supply('Coal', 1, 1)],
      industry: {
        steel_supply: 0,
        steel_used: 0,
        munitions_supply: 1,
        munitions_used: 1,
        niter_for_munitions: 1,
        coal_available: 1,
        machines_supply: 0,
        machines_used: 0,
        forge_cities: [],
        munitions_cities: [1],
        factory_cities: [],
        active_corridors: [],
      },
    });
    expect(upgradeCheck(musket, munView, 500)?.blocker).toBeNull();
    const upgradedChips = industryChips(munView, [{ type: 'UpgradeUnit', unit: 41 }]);
    expect(upgradedChips.munitions.supply).toBe(1);
    expect(upgradedChips.munitions.spare).toBe(0);
    expect(upgradedChips.munitions.used).toBe(1);
    expect(upgradedChips.munitions.short).toBe(false);
    expect(upgradedChips.munitions.summary).toContain('0 of 1 spare');

    const disbandedChips = industryChips(munView, [{ type: 'DisbandUnit', unit: 41 }]);
    expect(disbandedChips.munitions.supply).toBe(1);
    expect(disbandedChips.munitions.spare).toBe(1);

    const noMwChips = industryChips({
      ...munView,
      supply: [supply('Iron', 2, 0), supply('Niter', 2, 0), supply('Coal', 2, 0)],
      units: [],
      industry: { ...munView.industry!, munitions_supply: 0, munitions_used: 0, munitions_cities: [], niter_for_munitions: 2, coal_available: 2, factory_cities: [] },
    });
    expect(noMwChips.munitions.summary).toContain('needs a Munitions Works');
    expect(noMwChips.machines.summary).toContain('needs a working Factory');

    // 4. armyRows tracks queued Steel reservations so a second Knight upgrade is blocked.
    const cat1: UnitView = {
      id: 51, owner: 0, kind: 'Cataphract', pos: { q: 1, r: 1 }, hp: 100, moves_left: 3, max_moves: 3,
      goto: null, fortify: 0, strength: 22, ranged: 0, range: 0, military: true,
      upgrade_to: 'Knight', upgrade_cost: 60, upgrade_steps: ['Knight'],
    };
    const cat2: UnitView = { ...cat1, id: 52, pos: { q: 2, r: 1 } };
    const armyView = makeView({
      economy: { ...base.economy, gold: 500 },
      units: [cat1, cat2],
      research: { ...base.research, known: [...base.research.known, 'Chivalry'] },
      industry: {
        steel_supply: 1,
        steel_used: 0,
        steel_direct_used: 0,
        machines_supply: 0,
        machines_used: 0,
        forge_cities: [1],
        factory_cities: [],
        munitions_cities: [],
        active_corridors: [],
      },
    });
    const rowsAfterFirst = armyRows(armyView, [{ type: 'UpgradeUnit', unit: 51 }], []);
    const row2 = rowsAfterFirst.find((r) => r.id === 52)!;
    expect(row2.offers[0]?.blocker).toContain('Steel');

    // 5. Cross-material upgrade of unsupplied Howitzer -> CombatDrone is allowed;
    //    same-material upgrade of unsupplied Arquebusier -> FieldCannon stays blocked even after disbanding a Musketman.
    const unsupHowitzer: UnitView = {
      id: 61, owner: 0, kind: 'Howitzer', pos: { q: 1, r: 1 }, hp: 100, moves_left: 2, max_moves: 2,
      goto: null, fortify: 0, strength: 30, ranged: 42, range: 2, military: true,
      upgrade_to: 'CombatDrone', upgrade_cost: 120, upgrade_steps: ['CombatDrone'],
      unsupplied_manufactured: 'Munitions',
    };
    const unsupArquebusier: UnitView = {
      id: 62, owner: 0, kind: 'Arquebusier', pos: { q: 2, r: 1 }, hp: 100, moves_left: 2, max_moves: 2,
      goto: null, fortify: 0, strength: 16, ranged: 22, range: 2, military: true,
      upgrade_to: 'FieldCannon', upgrade_cost: 80, upgrade_steps: ['FieldCannon'],
      unsupplied_manufactured: 'Munitions',
    };
    const parityView = makeView({
      economy: { ...base.economy, gold: 500 },
      units: [unsupHowitzer, unsupArquebusier],
      supply: [supply('Iron', 2, 1), supply('Silicon', 2, 0)],
      research: { ...base.research, known: [...base.research.known, 'Cannonry', 'AutonomousSystems'] },
      industry: {
        steel_supply: 2,
        steel_used: 1,
        steel_direct_used: 1,
        machines_supply: 1,
        machines_used: 0,
        forge_cities: [1],
        factory_cities: [1],
        chip_fab_cities: [1], silicon_available: 1, oil_available: 2,
        munitions_cities: [],
        active_corridors: [],
      },
    });
    expect(upgradeCheck(unsupHowitzer, parityView, 500, new Map(), 0, 0, 0)?.blocker).toBeNull();
    expect(upgradeCheck(unsupArquebusier, parityView, 500, new Map(), 0, 0, -1)?.blocker).toContain('Munitions');

    // 6. Research orders display Indirect Fire in Industry mode.
    const steelResearch: Order = { type: 'SetResearch', tech: 'Steel' };
    expect(describeOrder(steelResearch, parityView)).toBe('Research Indirect Fire');

    // 7. Round 3 QA regressions: online unit buys never reuse training build credit, Musketman->Rifleman
    //    build replacement credits its old Niter hold, and live chips preserve senior coverage without fake spare.
    const musketItem = { kind: 'Unit' as const, unit: 'Musketman' as const };
    const buyCity: CityView = {
      ...berlin,
      detail: {
        ...berlin.detail!,
        buildings: ['Workshop', 'Forge', 'MunitionsWorks'],
        producing: null,
        production_queue: [],
        options: [opt(musketItem, { supply_needs: ['Munitions'] }), opt(rifleItem)],
      },
    };
    const buyCity2: CityView = {
      ...base.cities[1]!,
      detail: {
        ...base.cities[1]!.detail!,
        producing: null,
        production_queue: [],
        options: [opt(musketItem, { supply_needs: ['Munitions'] })],
      },
    };
    const buyView = makeView({
      economy: { ...base.economy, gold: 2000 },
      cities: [buyCity, buyCity2],
      supply: [supply('Iron', 2, 1), supply('Niter', 2, 1), supply('Coal', 2, 0)],
      industry: {
        steel_supply: 1,
        steel_used: 0,
        munitions_supply: 1,
        munitions_used: 0,
        niter_for_munitions: 1,
        coal_available: 2,
        machines_supply: 0,
        machines_used: 0,
        forge_cities: [1],
        munitions_cities: [1],
        factory_cities: [],
        active_corridors: [],
      },
    });
    // City 1 trains a Musketman (holds the 2nd Niter); remote buy of a second Musketman must be blocked.
    const remoteClient = { kind: 'remote' } as never;
    const remoteBuy = purchasePreviews(remoteClient, buyCity, buyView, [{ type: 'SetProduction', city: 1, item: musketItem }], []);
    expect(remoteBuy.options.get('u:Musketman')?.reason).toContain('Niter');

    // City 1 already holds 1 Niter for Musketman; City 2 starts Musketman (uses 2nd Niter); switching City 1
    // from Musketman -> Rifleman reuses City 1's Niter hold and is legal.
    const switchCity: CityView = { ...buyCity, detail: { ...buyCity.detail!, producing: musketItem } };
    const niter2View = makeView({
      ...buyView,
      cities: [switchCity, buyCity2],
      industry: { ...buyView.industry!, munitions_supply: 2, munitions_reserved: 1, niter_for_munitions: 2 },
      supply: [supply('Iron', 2, 1), { ...supply('Niter', 2, 0), held: ['Musketman in Berlin'], spare: 1 }, { ...supply('Coal', 2, 0), held: ['Musketman in Berlin'], spare: 1 }],
    });
    const psSwitch = pendingSupply(niter2View, [{ type: 'SetProduction', city: 2, item: musketItem }], []);
    expect(liveResourceBlocker(niter2View, switchCity, opt(rifleItem), psSwitch)).toBeNull();
    expect(industryChips(niter2View, [{ type: 'SetProduction', city: 2, item: musketItem }]).munitions)
      .toMatchObject({ supply: 2, spare: 0, short: false });

    // Contested senior coverage: 1 Rifleman (covered) + 3 Musketmen (2 idle) with 1 Works, 2 Niter, 2 Coal.
    // Disbanding either a covered or an idle unit still leaves one unit short and no spare supply.
    const mkUnit = (id: number, kind: UnitView['kind']): UnitView => ({
      id, owner: 0, kind, pos: { q: 1, r: 1 }, hp: 100, moves_left: 2, max_moves: 2,
      goto: null, fortify: 0, strength: 30, ranged: 0, range: 0, military: true, upgrade_cost: null,
    });
    const contestedMunView = makeView({
      units: [
        mkUnit(70, 'Rifleman'), mkUnit(71, 'Musketman'),
        { ...mkUnit(72, 'Musketman'), unsupplied_manufactured: 'Munitions' },
        { ...mkUnit(73, 'Musketman'), unsupplied_manufactured: 'Munitions' },
      ],
      supply: [supply('Iron', 2, 0), supply('Niter', 2, 4), supply('Coal', 2, 4)],
      industry: {
        steel_supply: 0,
        steel_used: 0,
        munitions_supply: 2,
        munitions_used: 4,
        munitions_idle: 2,
        niter_for_munitions: 2,
        coal_available: 2,
        machines_supply: 0,
        machines_used: 0,
        forge_cities: [],
        munitions_cities: [1],
        factory_cities: [],
        active_corridors: [],
      },
    });
    const afterIdleDisband = industryChips(contestedMunView, [{ type: 'DisbandUnit', unit: 73 }]);
    expect(afterIdleDisband.munitions.supply).toBe(2);
    expect(afterIdleDisband.munitions.spare).toBe(0);
    expect(afterIdleDisband.munitions.short).toBe(true);
    const afterRifleDisband = industryChips(contestedMunView, [{ type: 'DisbandUnit', unit: 70 }]);
    expect(afterRifleDisband.munitions.supply).toBe(2);
    expect(afterRifleDisband.munitions.spare).toBe(0);

    // Same for Machines: 1 Factory, 2 Steel, 2 Oil, 1 Tank (covered) + 4 Knights (3 idle).
    // Disbanding an idle Knight keeps Tank covered (1 supplied); disbanding Tank yields 0 spare.
    const contestedMachView = makeView({
      units: [mkUnit(80, 'EarlyTank'), mkUnit(81, 'Knight'), mkUnit(82, 'Knight'), mkUnit(83, 'Knight'), mkUnit(84, 'Knight')],
      supply: [supply('Iron', 2, 2), supply('Oil', 2, 1)],
      industry: {
        steel_supply: 2,
        steel_used: 5,
        steel_direct_used: 4,
        steel_idle: 3,
        machines_supply: 1,
        machines_used: 1,
        machines_idle: 0,
        steel_for_machines: 1,
        oil_available: 2,
        forge_cities: [1, 2],
        factory_cities: [1],
        munitions_cities: [],
        active_corridors: [],
      },
    });
    const afterIdleKnight = industryChips(contestedMachView, [{ type: 'DisbandUnit', unit: 84 }]);
    expect(afterIdleKnight.machines.supply).toBe(1);
    expect(afterIdleKnight.machines.spare).toBe(0);
    expect(afterIdleKnight.machines.summary).toContain('0 of 1 spare');
    const afterTankDisband = industryChips(contestedMachView, [{ type: 'DisbandUnit', unit: 80 }]);
    expect(afterTankDisband.machines.supply).toBe(0);
    expect(afterTankDisband.machines.spare).toBe(0);

    // Round 4 regression: disbanding an already-idle Rifleman or Tank must NOT deduct from the older unit's coverage.
    const idleRifleView = makeView({
      units: [
        mkUnit(90, 'Rifleman'),
        { ...mkUnit(93, 'Rifleman'), unsupplied_manufactured: 'Munitions' },
      ],
      supply: [supply('Iron', 2, 0), supply('Niter', 1, 2), supply('Coal', 2, 2)],
      industry: {
        steel_supply: 0,
        steel_used: 0,
        munitions_supply: 1,
        munitions_used: 2,
        munitions_idle: 1,
        niter_for_munitions: 1,
        coal_available: 2,
        machines_supply: 0,
        machines_used: 0,
        forge_cities: [],
        munitions_cities: [1],
        factory_cities: [],
        active_corridors: [],
      },
    });
    const afterIdleRifle = industryChips(idleRifleView, [{ type: 'DisbandUnit', unit: 93 }]);
    expect(afterIdleRifle.munitions.supply).toBe(1);
    expect(afterIdleRifle.munitions.spare).toBe(0);
    expect(afterIdleRifle.munitions.summary).toContain('0 of 1 spare');

    const idleTankView = makeView({
      units: [
        mkUnit(95, 'Tank'),
        mkUnit(96, 'Knight'),
        { ...mkUnit(97, 'Tank'), unsupplied_manufactured: 'Machines', unsupplied_steel: true },
      ],
      supply: [supply('Iron', 2, 1), supply('Oil', 2, 2)],
      industry: {
        steel_supply: 1,
        steel_used: 3,
        steel_direct_used: 1,
        steel_idle: 1,
        machines_supply: 1,
        machines_used: 2,
        machines_idle: 1,
        steel_for_machines: 1,
        oil_available: 2,
        forge_cities: [1],
        factory_cities: [1],
        munitions_cities: [],
        active_corridors: [],
      },
    });
    const afterIdleTank = industryChips(idleTankView, [{ type: 'DisbandUnit', unit: 97 }]);
    expect(afterIdleTank.machines.supply).toBe(1);
    expect(afterIdleTank.machines.spare).toBe(0);
    expect(afterIdleTank.machines.summary).toContain('0 of 1 spare');

    // A Silicon-starved Chip Fab still counts against committed Machines.
    // MachinesTip does not list it as Machines-idle and disbanding it leaves 0 spare when
    // idle Knights absorb the freed Steel.
    const siliconArmourView = makeView({
      units: [
        { ...mkUnit(101, 'AutonomousArmour'), unsupplied_manufactured: 'Microchips' },
        mkUnit(102, 'Knight'),
        mkUnit(103, 'Knight'),
      ],
      supply: [supply('Iron', 2, 1), supply('Oil', 2, 1), supply('Silicon', 0, 1)],
      industry: {
        steel_supply: 1,
        steel_used: 3,
        steel_direct_used: 2,
        steel_idle: 2,
        machines_supply: 1,
        machines_used: 1,
        machines_idle: 0,
        steel_for_machines: 1,
        oil_available: 2,
        forge_cities: [1],
        factory_cities: [1],
        munitions_cities: [],
        active_corridors: [],
      },
    });
    Object.assign(siliconArmourView.industry!, { microchips_used: 1, microchips_idle: 1, chip_fab_cities: [1] });
    expect(renderToStaticMarkup(<MachinesTip view={siliconArmourView} />)).not.toContain(', 1 idle');
    const afterSiliconArmour = industryChips(siliconArmourView, [{ type: 'DisbandUnit', unit: 101 }]);
    expect(afterSiliconArmour.machines.supply).toBe(0);
    expect(afterSiliconArmour.machines.spare).toBe(0);

    const siliconStealthView = makeView({
      units: [mkUnit(105, 'Knight'), mkUnit(106, 'Knight')],
      aircraft: [{ id: 104, owner: 0, kind: 'StealthFighter', city: 1, hp: 100, unsupplied_manufactured: 'Microchips', unsupplied_steel: false }],
      supply: [supply('Iron', 2, 1), supply('Oil', 2, 1), supply('Silicon', 0, 1)],
      industry: { ...siliconArmourView.industry! },
    });
    expect(renderToStaticMarkup(<MachinesTip view={siliconStealthView} />)).not.toContain(', 1 idle');
    const afterSiliconStealth = industryChips(siliconStealthView, [{ type: 'DisbandUnit', unit: 104 }]);
    expect(afterSiliconStealth.machines.supply).toBe(0);
    expect(afterSiliconStealth.machines.spare).toBe(0);

    // 8. Industry rules text & Mathematics Siege hover use Steel and Indirect Fire.
    expect(artilleryRule(true)).toContain('From Indirect Fire');
    expect(siegeRule(true)).toContain('using 1 Steel supply');
    expect(siegeRule(true)).toContain('frees the Steel');
    const mathSiege = techCardUnlocks(base.research, 'Mathematics', 'Germany', true).find((e) => e.label.includes('Siege'))!;
    const hover = unlockHover(mathSiege, 'Germany', true);
    expect(hover.type === 'effect' && hover.why).toContain('using 1 Steel.');
  });
});
