// @vitest-environment happy-dom
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import type { CityView, PlayerView, ProductionOption, UnitView } from '../types';
import { SupplyChips } from './SupplyChips';
import { stockRow } from '../test/stockFixture';
import { armyRows } from '../armyUpgrades';
import { describeOrder } from '../orders';
import { liveResourceBlocker, pendingSpend, purchasePreviews } from './productionPurchases';
import { unlockHover } from './unlockCardModel';
import { techCardUnlocks } from './techCardUnlocks';
import { artilleryRule, siegeRule } from '../data';
import { CityPanel } from './CityPanel';
import { AirWing } from './AirWing';
import { shortReason } from '../whereToBuild';
import { shortKind } from '../stockpile';
import { upgradeCosts } from '../resources';
import { TileCard } from './TileCard';
import { Settings } from '../screens/lobby/Settings';
import { drawCorridorCutMarkers, visibleCorridors } from '../map/corridorOverlay';
import { itemSummary, availableToPlayer } from '../data';
import { MUNITIONS_UNITS, STEEL_UNITS, unitIndustryCosts } from '../industry';
import { costText } from '../stockpile';
import type { Lobby } from '../lobby';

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
    stockpiles: [stockRow('Iron', 46, { income: 6 }), stockRow('Coal', 24, { income: 4 }), stockRow('Oil', 14, { income: 4 }), stockRow('Steel', 32, { income: 1 }), stockRow('Machines', 20, { income: 1 })],
    industry: {
      forge_cities: [1, 2],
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

const upgradeKinds = (from: UnitView['kind'], to: UnitView['kind']) => costText(upgradeCosts(from, to, true));
const kinds = (costs: readonly { kind: string }[]) => costs.map((c) => c.kind);

describe('Industry (Beta) Web UI', () => {
  it('shows the same requirements for both sides of each Industry upgrade', () => {
    expect(STEEL_UNITS).toEqual(['Crossbowman', 'Knight', 'Cuirassier', 'Cavalry']);
    expect(MUNITIONS_UNITS).toEqual(['Musketman', 'Arquebusier', 'Rifleman', 'FieldCannon', 'TrenchInfantry', 'Howitzer', 'Infantry', 'Artillery', 'Bomber', 'RocketArtillery', 'JetBomber', 'StealthBomber']);
    for (const unit of MUNITIONS_UNITS) expect(kinds(unitIndustryCosts(unit))).toContain('Munitions');
    expect(upgradeKinds('Biplane', 'Bomber')).toBe('10 Machines · 30 Munitions');
    expect(upgradeKinds('Bomber', 'JetBomber')).toBe('30 Microchips');
    expect(costText(unitIndustryCosts('StealthBomber'))).toBe('30 Microchips · 30 Munitions · 10 Oil');
    expect(upgradeKinds('Crossbowman', 'Arquebusier')).toBe('10 Munitions');
    expect(upgradeKinds('Musketman', 'Rifleman')).toBe('10 Munitions');
    expect(costText(unitIndustryCosts('Tank'))).toBe('30 Machines · 10 Oil');
    expect(costText(unitIndustryCosts('StealthFighter'))).toBe('30 Microchips · 10 Oil');
  });

  it('says what each works makes', () => {
    const fab = { kind: 'Building', building: 'ChipFab' } as const;
    expect(itemSummary(fab, 'Germany', true)).toContain('Turns 2 Silicon and 1 Machines into 3 Microchips each turn');
    expect(itemSummary({ kind: 'Building', building: 'Forge' }, 'Rome', true)).toContain('Turns 2 Iron and 1 Coal into 3 Steel each turn');
    expect(itemSummary({ kind: 'Building', building: 'Factory' }, 'Rome', true, ['Combustion'])).toContain('Turns 2 Steel and 1 Coal into 3 Machines each turn');
  });

  it('shows when Coal appears', () => {
    const { research } = makeView();
    const reveals = (tech: 'IronWorking' | 'Machinery') =>
      techCardUnlocks(research, tech, 'Germany', true).map((u) => u.label);
    expect(reveals('IronWorking')).toContain('Reveals Coal on the map');
    expect(reveals('Machinery')).not.toContain('Reveals Coal on the map');
  });

  it('names the technology that opens a good’s first unit, then the units it is for', () => {
    const works = { kind: 'Building', building: 'MunitionsWorks' } as const;
    expect(itemSummary(works, 'Germany', true)).toBe('Turns 2 Niter and 1 Iron into 3 Munitions each turn. Pike and Shot unlocks Musketmen and Arquebusiers.');
    const known = itemSummary(works, 'Germany', true, ['PikeAndShot']);
    expect(known).toBe('Turns 2 Niter and 1 Iron into 3 Munitions each turn. Arms infantry, artillery and bombers.');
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
    const guestHtml = renderToStaticMarkup(<Settings lobby={{ ...base, mode: 'host', colonies: true }} />);
    for (const html of [standardHtml, guestHtml]) {
      expect(html).not.toContain('Industry');
      expect(html).toContain('Colonies');
      expect(html).toContain('Sailing and Banking');
    }
  });

  it('shows a chip for each good made or held, beside the raw materials', () => {
    const base = makeView();
    const early = { ...base, stockpiles: [stockRow('Iron', 12, { income: 2 }), stockRow('Steel', 0, { revealed: false })] };
    expect(renderToStaticMarkup(<SupplyChips view={early} />)).not.toContain('supply-Steel');
    const chips = renderToStaticMarkup(<SupplyChips view={base} />);
    expect(chips).toContain('data-testid="supply-Steel">32<');
    expect(chips).toContain('data-testid="supply-Machines">20<');
    expect(chips).toContain('steel-64.png');
    expect(chips).toContain('machines-64.png');
  });

  it('stops the Steel during conversion and keeps the new buildings out of standard games', () => {
    for (const building of ['FertilizerWorks', 'HaberBoschPlant', 'MunitionsWorks', 'ChipFab'] as const) {
      const item = { kind: 'Building' as const, building };
      expect(availableToPlayer('Germany', item)).toBe(false);
      expect(availableToPlayer('Germany', item, true)).toBe(true);
    }
    const view = makeView();
    const city = view.cities[0]!;
    city.detail!.producing = { kind: 'Building', building: 'HaberBoschPlant' };
    expect(renderToStaticMarkup(<CityPanel city={city} view={view} />)).toContain('It makes no Steel while the plant is being built');
    city.detail!.producing = null;
    city.detail!.buildings.push('HaberBoschPlant');
    const panel = document.createElement('div');
    panel.innerHTML = renderToStaticMarkup(<CityPanel city={city} view={view} />);
    expect(panel.textContent).toContain('Factory: Turns 2 Steel and 1 Coal into 3 Machines each turn, and 2 Coal and 1 Iron into 3 Niter');
  });

  it('shows working Factory, blocked Tank refusal, and road-corridor transfer lines in CityPanel', () => {
    const view = makeView();
    const textOf = (html: string) => {
      const div = document.createElement('div');
      div.innerHTML = html;
      return div.textContent ?? '';
    };
    const donorText = textOf(renderToStaticMarkup(<CityPanel city={view.cities[0]!} view={view} />));
    expect(donorText).toContain('Factory: Turns 2 Steel and 1 Coal into 3 Machines each turn, and 2 Iron and 1 Coal into 3 Steel');
    expect(donorText).toContain('Sending 12 Production by road to Munich');
    expect(donorText).toContain('20 Machines 10 Oil');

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

  it('exposes interrupted corridor passes in corridorOverlay and TileCard tooltip', () => {
    const blockedHex = { q: 2, r: 1 };
    const view = makeView({
      industry: {
        factory_cities: [1],
        active_corridors: [{ from: 1, to: 2, production: 0, path: [], blocked_at: blockedHex }],
      },
    });
    expect(visibleCorridors(view, 1)).toHaveLength(1);
    expect(visibleCorridors(view, 1)[0]).toMatchObject({ selected: true, blocked: true });

    const tileHtml = renderToStaticMarkup(<TileCard view={view} hex={blockedHex} />);
    expect(tileHtml).toContain('data-testid="tile-corridor-blocked"');
    expect(tileHtml).toContain('interrupted at this pass');
  });

  it('preserves Factory and Machines blockers in the build list and the queue whatever raw materials are held', () => {
    const view = makeView({ stockpiles: [stockRow('Iron', 60), stockRow('Coal', 40), stockRow('Oil', 40), stockRow('Silicon', 40), stockRow('Machines', 4, { income: 1 })] });
    const munich = view.cities[1]!;
    const futureBlocker = 'Needs 10 Machines: you have 4. +1 a turn, ready in 6 turns.';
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

    expect(shortReason('Needs a working Factory')).toBe('Needs a working Factory');
    expect(shortKind('Needs a working Factory')).toBeNull();
    expect(shortReason(futureBlocker)).toBe('Needs 10 Machines');
    expect(shortKind(futureBlocker)).toBe('Machines');

    const panelHtml = renderToStaticMarkup(<CityPanel city={munichWithQueue} view={v2} />);
    expect(panelHtml).not.toContain('Open Oil stockpile');
    expect(panelHtml).not.toContain('Open Silicon stockpile');
    expect(panelHtml).toContain('Open Machines stockpile');
    expect(panelHtml).toContain('after Factory');
  });

  it('an aircraft in its hangar shows no materials: it paid when it was built', () => {
    const view = makeView({ aircraft: [{ id: 21, owner: 0, kind: 'Bomber', city: 1, hp: 100 }] });
    expect(renderToStaticMarkup(<AirWing city={view.cities[0]!} view={view} planeId={21} />)).not.toMatch(/Machines|Munitions/);
  });

  it('scopes Factory status to own cities, and prefers the selected blocked pass', () => {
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
        factory_cities: [1],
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

  it('keeps a remote buy, a build and an upgrade from paying with the same materials (#3691)', () => {
    const base = makeView(), berlin = base.cities[0]!;
    const opt = (item: ProductionOption['item']): ProductionOption => ({
      item, cost: 120, production_stored: 0, production_banked: 0, buy_cost: 240, buy_blocker: null,
      yields: berlin.detail!.yields, turns: 4, supply_need: null, resource_blocker: null,
    });
    const musketman = { kind: 'Unit' as const, unit: 'Musketman' as const }, rifleman = { kind: 'Unit' as const, unit: 'Rifleman' as const };
    const city: CityView = { ...berlin, detail: { ...berlin.detail!, producing: null, production_queue: [], options: [opt(musketman), opt(rifleman)] } };
    const view = makeView({ economy: { ...base.economy, gold: 2000 }, cities: [city], stockpiles: [stockRow('Munitions', 10, { income: 2 })] });
    // The build in progress has the 10 Munitions, so a second Musketman can't be bought.
    const buy = purchasePreviews({ kind: 'remote' } as never, city, view, [{ type: 'SetProduction', city: 1, item: musketman }], []);
    expect(buy.options.get('u:Musketman')?.reason).toBe('Needs 10 Munitions: you have 0 free. +2\u00a0a\u00a0turn, ready in 5 turns.');
    // The city may still switch it to a Rifleman: its own 10 come back, so the engine's answer stands.
    const needs = 'Needs 20 Munitions: you have 19. How to earn Munitions.';
    const switching = (held: number, blocker: string | null) => { const v = { ...view, stockpiles: [stockRow('Munitions', held)] }; return liveResourceBlocker(v, city, { ...opt(rifleman), resource_blocker: blocker }, pendingSpend(v, [{ type: 'SetProduction', city: 1, item: musketman }])); };
    expect(switching(20, null)).toBeNull();
    expect(switching(19, needs)).toBe(needs);

    const cataphract: UnitView = {
      id: 51, owner: 0, kind: 'Cataphract', pos: { q: 1, r: 1 }, hp: 100, moves_left: 3, max_moves: 3,
      goto: null, fortify: 0, strength: 22, ranged: 0, range: 0, military: true,
      upgrade_to: 'Knight', upgrade_supply_needs: [{ kind: 'Steel', amount: 10 }], upgrade_cost: 60, upgrade_steps: ['Knight'],
    };
    const army = makeView({ units: [cataphract, { ...cataphract, id: 52, pos: { q: 2, r: 1 } }], stockpiles: [stockRow('Steel', 10)] });
    army.research.known.push('Chivalry');
    const second = armyRows(army, [{ type: 'UpgradeUnit', unit: 51 }], []).find((r) => r.id === 52)!;
    expect(second.offers[0]?.blocker).toBe('Needs 10 Steel: you have 0. How to earn Steel.');
    expect(armyRows(army, [], []).find((r) => r.id === 52)!.offers[0]?.blocker).toBeFalsy();
    expect(armyRows(army, [{ type: 'SleepUnit', unit: 52 }], []).find((r) => r.id === 52)!.offers[0]?.blocker).toBe('Has other orders');
  });

  it('names Steel and Indirect Fire in the rules text, the research order and the Siege card', () => {
    const base = makeView();
    expect(describeOrder({ type: 'SetResearch', tech: 'Steel' }, base)).toBe('Research Indirect Fire');
    expect(artilleryRule(true)).toContain('From Indirect Fire');
    expect(siegeRule(true)).toContain('costs 10 Steel');
    const siege = techCardUnlocks(base.research, 'Mathematics', 'Germany', true).find((e) => e.label.includes('Siege'))!;
    const hover = unlockHover(siege, 'Germany', true);
    expect(hover.type === 'effect' && hover.why).toContain('10 Steel');
  });
});
