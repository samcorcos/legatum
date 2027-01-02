import { describe, expect, it, vi } from 'vitest';

// Lethal walled-city fire is computed by the WASM core (covered in cityFireRoute.wasm.test.ts); here
// the fixture can flag all units or a single unit as doomed.
const fire = vi.hoisted(() => ({ lethal: false, lethalUnit: null as number | null, saves: false }));
vi.mock('../cityFire', async (importOriginal) => {
  const m = await importOriginal<typeof import('../cityFire')>();
  return { ...m, cityFireIsLethal: (...a: Parameters<typeof m.cityFireIsLethal>) =>
    fire.lethal || a[1].id === fire.lethalUnit || m.cityFireIsLethal(...a),
    // Whether an upgrade saves a doomed unit is a core forecast (cityFireRoute.wasm.test.ts); a switch stands in here.
    upgradeSaves: (...a: Parameters<typeof m.upgradeSaves>) => (fire.lethal ? fire.saves : m.upgradeSaves(...a)) };
});
import { FixtureClient } from '../test/fixtureEngine';
import { advisorSuggestion, useAdvisor, type AdvisorContext } from './advisorModel';
import { DISCOVERY_IDS, discoveriesUsed, discoverySuggestion } from './advisorDiscovery';
import { distance, hexAt, hexEq, neighbors, tileIndex } from '../hex';
import type { MarketView, Order, ProductionItem, SupplyKind } from '../types';
import { treeTechs } from '../data';
import { ARCHER_WITHOUT_STEEL, CAVALRY_TO_ROBOTS, stockRow } from '../test/stockFixture';
import { stockpileChips } from './SupplyChips';

async function fixture() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('4545', 'Athens', 'India', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  const scout = view.units.find((u) => u.owner === view.me)!;
  scout.kind = 'Scout'; scout.hp = 100; scout.goto = null; scout.standing_order = null; scout.automation = null;
  city.population = 6; city.detail!.resistance = 0;
  // Feed the grown city so the starving-city tip stays out of these lessons.
  city.detail!.yields.total.food = 2 * city.population;
  view.turn = 100; view.research.era = 4;
  const ctx: AdvisorContext = { view, orders: [], selection: null, humans: 1, touch: false, plan: [] };
  return { view, city, scout, ctx };
}
const seen = ['welcome', 'report', 'howToWin'];
/** The lesson offered while `order` stands refused in the list: its button already shows it as chosen (#5077). */
const pastRefused = (ctx: AdvisorContext, order: Order, learned: readonly string[] = seen) =>
  discoverySuggestion({ ...ctx, orders: [order], errors: [{ index: 0, message: 'The game refused this.' }] }, learned, [], {})?.id;

describe('feature discovery', () => {
  it('explains crossing a nearby ridge once when a Swiss unit is selected', async () => {
    const { ctx, scout, view } = await fixture();
    view.players.find((p) => p.id === view.me)!.faction = 'Switzerland';
    const peak = neighbors(scout.pos).find((h) => tileIndex(h, view.width, view.height) >= 0)!;
    view.tiles[tileIndex(peak, view.width, view.height)].terrain = 'Mountains';
    ctx.selection = { kind: 'unit', id: scout.id };
    const seen = DISCOVERY_IDS.filter((id) => id !== 'alpinePasses');
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ id: 'alpinePasses', steps: [{ target: { kind: 'tile', hex: peak } }] });
    expect(discoverySuggestion(ctx, seen, ['alpinePasses'], {})).toBeNull();
  });

  it('waits until management is repetitive and leaves threats and active choices alone', async () => {
    const { ctx, view, city } = await fixture();
    view.turn = 19;
    view.cities.push({ ...city, id: 200 }, { ...city, id: 201 });
    ctx.selection = null;
    const learned = DISCOVERY_IDS.filter((id) => id !== 'cities');
    expect(discoverySuggestion(ctx, learned, [], {})).toBeNull();
    view.turn = 20;
    expect(discoverySuggestion(ctx, learned, [], {})?.id).toBe('cities');
    expect(discoverySuggestion({ ...ctx, techOpen: true }, learned, [], {})).toBeNull();
    expect(discoverySuggestion({ ...ctx, mode: 'move' }, learned, [], {})).toBeNull();
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'unit', id: 999 } }, learned, [], {})).toBeNull();
  });

  it('teaches Auto-explore without relying on an AI order, but never to an injured or busy Scout', async () => {
    const { ctx, view, scout } = await fixture();
    view.turn = 5; view.research.era = 0;
    ctx.selection = { kind: 'unit', id: scout.id };
    view.tiles[0].explored = false;
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ id: 'autoExplore', current: 1, steps: [
      {}, { target: { kind: 'control', name: 'explore' }, key: 'E' },
    ] });
    expect(pastRefused(ctx, { type: 'SetAutomation', unit: scout.id, automation: 'Explore' })).not.toBe('autoExplore');
    expect(discoverySuggestion(ctx, seen, [], { explore: 1 })?.id).not.toBe('autoExplore');
    expect(discoverySuggestion(ctx, seen, ['autoExplore'], {})?.id).not.toBe('autoExplore');
    scout.exit_path = [neighbors(scout.pos)[0]];
    expect(discoverySuggestion(ctx, seen, [], {})).toBeNull();
    delete scout.exit_path;
    scout.hp = 59;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('autoExplore');
    scout.hp = 100; scout.occupation_lock = 1;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('autoExplore');
    scout.occupation_lock = null; ctx.orders = [{ type: 'SkipUnit', unit: scout.id }];
    expect(discoverySuggestion(ctx, seen, [], {})).toBeNull();
  });

  it('recognizes using optional features and never records stopping one as learning it', () => {
    const orders: Order[] = [
      { type: 'SetAutomation', unit: 2, automation: 'Explore' },
      { type: 'SleepUnit', unit: 2, until_healed: true },
      { type: 'SetAutoFire', unit: 3, enabled: true },
      { type: 'SetProductionQueue', city: 1, queue: [{ kind: 'Building', building: 'Granary' }, { kind: 'Building', building: 'Workshop' }] },
    ];
    expect(discoveriesUsed(orders)).toEqual(['autoExplore', 'heal', 'autoFire', 'productionQueue']);
    expect(discoveriesUsed([{ type: 'SetAutomation', unit: 2, automation: null }])).toEqual([]);
  });

  it('keeps mandatory decisions ahead of discovery', async () => {
    const { ctx, view } = await fixture();
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion(ctx, seen, [])?.id).toBe('answer:freeTechs:');
  });
  it('teaches improvement and finite build queues, but not a perpetual project queue', async () => {
    const { ctx, city, view } = await fixture();
    view.turn = 10; view.research.era = 0;
    ctx.selection = { kind: 'city', id: city.id };
    const d = city.detail!;
    const item = { kind: 'Improvement' as const, tile: city.pos, improvement: 'Farm' as const };
    d.options.push({ ...d.options[0], item, turns: 3, resource_blocker: null });
    d.producing = null;
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({
      id: 'tileImprovements',
      title: 'Improve your tiles',
      why: 'Improving a tile adds +1 to its yields. A bonus resource gives more.',
      steps: [{ target: { name: 'build' } }],
    });
    // Terrain improvements auto-select their tile on click, so the lesson is a single Build step.
    const terrainTile = { q: city.pos.q + 1, r: city.pos.r };
    const terrainItem = { kind: 'Improvement' as const, tile: terrainTile, improvement: 'LumberMill' as const };
    d.options[d.options.length - 1] = {
      ...d.options[0],
      item: terrainItem,
      turns: 3,
      resource_blocker: null,
      improvement: { tile: terrainTile, resource: null, gain: { food: 0, production: 1, gold: 0, science: 0 }, repair: false },
    };
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({
      id: 'tileImprovements',
      current: 0,
      steps: [{ target: { kind: 'control', name: 'build' } }],
    });
    // Active wonder placement suppresses discovery lessons.
    expect(discoverySuggestion({ ...ctx, placingBuild: { city: city.id, building: 'GreatLibrary' } }, seen, [], {})).toBeNull();
    d.producing = { kind: 'Building', building: 'Granary' }; d.production_queue = [];
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ id: 'productionQueue', steps: [{ target: { name: 'queueBuild' } }] });
    // The instruction names the control the player has: Shift+click with a mouse, + Queue when a touch screen is there too.
    expect(discoverySuggestion(ctx, seen, [], {})?.steps[0].instruction).toMatch(/^Hold Shift and click Build on .+ to add it to the queue\.$/);
    expect(discoverySuggestion({ ...ctx, touchQueue: true }, seen, [], {})?.steps[0].instruction).toMatch(/^Click \+ Queue beside .+\.$/);
    expect(discoverySuggestion({ ...ctx, touch: true, touchQueue: true }, seen, [], {})?.steps[0].instruction).toMatch(/^Tap \+ Queue beside .+\.$/);
    d.producing = { kind: 'Project', project: 'Gold' };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('productionQueue');
  });
  it('never rings Queue all: it is a labelled link on a card the advisor already rings (deliberate skip)', async () => {
    const { ctx, city } = await fixture();
    ctx.selection = { kind: 'city', id: city.id };
    const d = city.detail!;
    d.producing = { kind: 'Improvement', tile: city.pos, improvement: 'Farm' };
    d.production_queue = [];
    const s = discoverySuggestion(ctx, seen, [], {});
    expect(JSON.stringify(s ?? {})).not.toMatch(/queueAll|queue-all/i);
  });

  it('teaches healing and city auto-fire only when those controls apply', async () => {
    const { ctx, city, scout } = await fixture();
    ctx.selection = { kind: 'unit', id: scout.id };
    scout.hp = 60; scout.resting_heal = { total: 10, parts: [['Rest', 10]] };
    const healLesson = discoverySuggestion(ctx, seen, [], {});
    expect(healLesson?.id).toBe('heal');
    expect(healLesson?.why).toMatch(/closed borders/i);
    expect(healLesson?.why).toMatch(/orders/i);
    expect(healLesson?.current).toBe(1);
    expect(healLesson?.steps[1]?.target).toEqual({ kind: 'control', name: 'heal' });
    expect(pastRefused(ctx, { type: 'SleepUnit', unit: scout.id })).not.toBe('heal');
    // City fire that destroys the unit before anyone moves: resting saves nothing.
    fire.lethal = true;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('heal');
    fire.lethal = false;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('heal');
    // Auto-explore heals by itself and its card shows no Heal button.
    scout.automation = 'Explore';
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('heal');
    scout.automation = null;
    scout.resting_heal.total = 0;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('heal');
    scout.hp = 100; scout.kind = 'Archer'; scout.ranged = 5; scout.pos = city.pos;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('autoFire');
    expect(pastRefused(ctx, { type: 'SetAutoFire', unit: scout.id, enabled: true })).not.toBe('autoFire');
    scout.standing_order = 'AutoFire';
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('autoFire');
  });

  it('teaches upgrades with the actual cost and honors queued spending', async () => {
    const { ctx, view, city, scout } = await fixture();
    ctx.selection = { kind: 'unit', id: scout.id };
    scout.kind = 'Spearman'; scout.pos = city.pos; scout.upgrade_to = 'Pikeman'; scout.upgrade_cost = 80; scout.upgrade_breakdown = null;
    view.research.known.push('Feudalism'); view.economy.gold = 1000;
    const tile = view.tiles.find((t) => t.owner === view.me);
    expect(tile).toBeTruthy();
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ id: 'modernize', why: expect.stringContaining('80 Gold'), steps: [{ target: { name: 'upgrade' } }] });
    expect(pastRefused(ctx, { type: 'UpgradeUnit', unit: scout.id })).not.toBe('modernize');
    // Another unit's refused upgrade, or another refused order for this one, leaves its Upgrade button free.
    expect(pastRefused(ctx, { type: 'UpgradeUnit', unit: 9001 })).toBe('modernize');
    expect(pastRefused(ctx, { type: 'MoveUnit', unit: scout.id, to: neighbors(scout.pos)[0]! })).toBe('modernize');
    // A unit city fire destroys before anyone moves is offered no Upgrade (#1632).
    fire.lethal = true;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('modernize');
    // ...unless the upgrade itself saves it: it lands before the shot.
    fire.saves = true;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('modernize');
    fire.saves = false;
    fire.lethal = false;
    view.economy.gold = 0;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('modernize');
  });

  it('teaches no upgrade that would take a material a queued sale needs (#4798)', async () => {
    const { ctx, view, city, scout } = await fixture();
    ctx.selection = { kind: 'unit', id: scout.id };
    view.economy.gold = 5000;
    Object.assign(scout, CAVALRY_TO_ROBOTS, { pos: city.pos });
    view.research.known = treeTechs(true);
    view.industry = { works: [], corridors: [] } as never;
    view.stockpiles = [stockRow('Microchips', 30), stockRow('Machines', 30), stockRow('Oil', 20)];
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ id: 'modernize', why: expect.stringContaining('480 Gold') });
    ctx.orders = [{ type: 'MarketSell', kind: 'Microchips', amount: 30 }];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('modernize');
  });

  it('teaches the unit that Steel from a removed Siege makes possible, and nothing once that Steel is for sale (#4798)', async () => {
    const { ctx, view, city, scout } = await fixture();
    ctx.selection = { kind: 'unit', id: scout.id };
    view.economy.gold = 5000;
    Object.assign(scout, ARCHER_WITHOUT_STEEL, { pos: city.pos });
    view.units.push({ ...scout, id: 9001, kind: 'Spearman', siege: true });
    view.research.known = treeTechs(true);
    view.industry = { works: [], corridors: [] } as never;
    view.stockpiles = [stockRow('Steel', 0)];
    const remove: Order = { type: 'RemoveSiege', unit: 9001 };
    ctx.orders = [remove];
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ id: 'modernize', why: expect.stringContaining('Crossbowman for 96 Gold and 10 Steel') });
    ctx.orders = [remove, { type: 'MarketSell', kind: 'Steel', amount: 10 }];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('modernize');
  });

  it('does not teach upgrade when upgrade_supply_blocker blocks a same-resource Machines upgrade', async () => {
    const { ctx, view, city, scout } = await fixture();
    ctx.selection = { kind: 'unit', id: scout.id };
    view.research.known.push('CompositeArmour');
    view.economy.gold = 5000;
    scout.kind = 'EarlyTank';
    scout.pos = { ...city.pos };
    scout.upgrade_to = 'MainBattleTank';
    scout.upgrade_need = null;
    scout.upgrade_cost = null;
    scout.upgrade_breakdown = { total: 160, parts: [['Base upgrade Gold', 160]] };
    scout.upgrade_supply_blocker = 'Needs 1 Machines: build a working Factory for Steel.';
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('modernize');

    // Once Coal/Steel returns, the advisor teaches the legal 160 Gold upgrade.
    scout.upgrade_supply_blocker = null;
    scout.upgrade_cost = 160;
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({
      id: 'modernize',
      why: expect.stringContaining('160 Gold'),
      steps: [{ target: { name: 'upgrade' } }],
    });
  });

  it('teaches Heal on a damaged aircraft first, until it heals or takes an order', async () => {
    const { ctx, view, city } = await fixture();
    view.aircraft = [{ id: 500, owner: view.me, kind: 'Biplane', city: city.id, hp: 40, resting_heal: { total: 20, parts: [['Resting in its hangar', 20]] } }];
    ctx.selection = { kind: 'air', id: 500 };
    expect(advisorSuggestion(ctx, seen, [])).toMatchObject({ id: 'airHeal', why: expect.stringContaining('20 health a turn'), steps: [{ target: { name: 'heal' } }] });
    expect(advisorSuggestion(ctx, seen, [])?.why).toContain('full in 3 turns');
    expect(pastRefused(ctx, { type: 'AirRecon', plane: 500, target: city.pos })).not.toBe('airHeal');
    // Already healing (a client hold): the lesson moves on.
    ctx.local = { ...(ctx.local ?? { humans: [], orders: [], errors: [] }), airHeld: { [view.me]: { turn: view.turn, planes: [], healing: [500] } } } as typeof ctx.local;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('airHeal');
    ctx.local = undefined;
    ctx.orders = [{ type: 'AirRecon', plane: 500, target: city.pos }];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('airHeal');
    ctx.orders = [];
    view.aircraft[0].hp = 100;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('airHeal');
  });

  it('teaches Heal on a damaged aircraft that is the turn\'s first open decision', async () => {
    const { ctx, view, city } = await fixture();
    view.units = view.units.filter((u) => u.owner !== view.me);
    view.aircraft = [{ id: 500, owner: view.me, kind: 'Biplane', city: city.id, hp: 40, resting_heal: { total: 20, parts: [['Resting in its hangar', 20]] } }];
    ctx.selection = { kind: 'air', id: 500 };
    expect(advisorSuggestion(ctx, seen, [])).toMatchObject({ id: 'airHeal', steps: [{ target: { name: 'heal' } }] });
  });

  it('teaches air controls and pings only when available', async () => {
    const { ctx, view, city } = await fixture();
    view.aircraft = [{ id: 500, owner: view.me, kind: 'Biplane', city: city.id, hp: 100 }];
    ctx.selection = { kind: 'air', id: 500 };
    expect(advisorSuggestion(ctx, seen, [])).toMatchObject({ id: 'airOperations', steps: [{ target: { name: 'airRecon' } }] });
    expect(pastRefused(ctx, { type: 'AirRecon', plane: ctx.selection!.id, target: city.pos })).not.toBe('airOperations');
    ctx.orders = [{ type: 'AirRecon', plane: 500, target: city.pos }];
    expect(discoverySuggestion(ctx, seen, [], {})).toBeNull();
    ctx.selection = null; ctx.orders = []; ctx.canPing = false;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('teamPing');
    ctx.canPing = true;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('teamPing');
    // Ping first rings its button; once armed (it reads Cancel ping) the ring leaves it and the step names the map tap.
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ current: 0, steps: [{ target: { name: 'ping' } }, { instruction: 'Click a tile on the map.', target: null }] });
    expect(discoverySuggestion({ ...ctx, pingArmed: true }, seen, [], {})).toMatchObject({ id: 'teamPing', current: 1 });
    expect(discoverySuggestion({ ...ctx, touch: true }, seen, [], {})?.steps).toMatchObject([{ instruction: 'Tap Ping, then a tile on the map.', key: undefined }, { instruction: 'Tap a tile on the map.' }]);
  });

  it('explains stockpiles once, at the first shortage, on that material’s chip', async () => {
    const { ctx, view, city } = await fixture();
    const others = seen;
    const option = city.detail!.options[0]!;
    view.stockpiles = [stockRow('Iron', 4)];
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('stockpiles');
    // A build the player is looking at.
    city.detail!.options = [{ ...option, resource_blocker: 'Needs 10 Iron: you have 4. How to earn Iron.' }];
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('stockpiles');
    ctx.selection = { kind: 'city', id: city.id }; city.detail!.producing = option.item;
    expect(discoverySuggestion(ctx, others, [], {})).toMatchObject({ id: 'stockpiles', title: 'You need more Iron', steps: [{ target: { kind: 'control', name: 'stockpile', value: 'Iron' } }] });
    expect(discoverySuggestion(ctx, [...others, 'stockpiles'], [], {})?.id).not.toBe('stockpiles');
    // An idle city's next build waits for it.
    ctx.selection = null; city.detail!.producing = null; city.detail!.production_queue = [option.item];
    expect(discoverySuggestion(ctx, others, [], {})?.id).toBe('stockpiles');
    // With that city open, choosing its build comes first.
    ctx.selection = { kind: 'city', id: city.id };
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('stockpiles');
    // A material you have none of and make nowhere has its chip only while that build waits for it (#5136).
    ctx.selection = null; view.stockpiles = [stockRow('Munitions', 0)];
    city.detail!.options = [{ ...option, resource_blocker: 'Needs 10 Munitions: you have 0.' }];
    expect(stockpileChips(view).map((c) => c.kind)).toEqual(['Munitions']);
    expect(discoverySuggestion(ctx, others, [], {})).toMatchObject({ id: 'stockpiles', title: 'You need more Munitions', steps: [{ target: { kind: 'control', name: 'stockpile', value: 'Munitions' } }] });
    city.detail!.production_queue = [];
    expect(stockpileChips(view)).toEqual([]);
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('stockpiles');
  });

  it('says what the shortage is, and where to buy the material', async () => {
    const { ctx, view, city } = await fixture();
    const others = seen;
    const option = city.detail!.options[0]!;
    city.detail!.producing = null; city.detail!.production_queue = [option.item];
    delete view.market;
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    const why = (kind: SupplyKind, reason: string, deals: boolean, item = option.item) => {
      view.stockpiles = [stockRow(kind, 4)];
      view.diplomacy.deals = deals;
      city.detail!.production_queue = [item];
      city.detail!.options = [{ ...option, item, resource_blocker: reason }];
      return discoverySuggestion(ctx, others, [], {})?.why;
    };
    const forge: ProductionItem = { kind: 'Building', building: 'Forge' }, factory: ProductionItem = { kind: 'Building', building: 'Factory' };
    const iron = 'Needs 40 Iron: you have 4. How to earn Iron.', steel = 'Needs 50 Steel: you have 4. How to earn Steel.';
    expect(why('Iron', iron, true, forge)).toBe('A build here costs 40 Iron, once. Save up, or buy Iron in a deal.');
    expect(why('Iron', iron, false, forge)).toBe('A build here costs 40 Iron, once. Save up, then build.');
    expect(why('Steel', steel, true, factory)).toBe('A build here costs 50 Steel, once. Save up, or buy Steel in a deal.');
    view.market = [{ kind: 'Steel', q: 0, buy_price: 720, sell_price: 480, can_sell: 0 }];
    expect(why('Steel', steel, true, factory)).toBe('A build here costs 50 Steel, once. Save up, or buy Steel at the world market.');
    expect(discoverySuggestion(ctx, others, [], {})).toMatchObject({ current: 0, steps: [{ instruction: 'Click Steel to see where it comes from, and to buy more.' }, { instruction: 'Click Buy Steel.', target: { name: 'marketBuy', value: 'Steel' } }] });
    expect(discoverySuggestion({ ...ctx, openChip: 'Steel' }, others, [], {})?.current).toBe(1);
    // The Inca use no Gold: no market, and a deal is a trade.
    const me = view.players.find((p) => p.id === view.me)!, faction = me.faction;
    me.faction = 'Inca';
    expect(why('Steel', steel, true, factory)).toBe('A build here costs 50 Steel, once. Save up, or trade for Steel in a deal.');
    expect(discoverySuggestion(ctx, others, [], {})?.steps).toMatchObject([{ instruction: 'Click Steel to see where it comes from.' }]);
    me.faction = faction;
  });

  it('names the price of the build that is short, not of another build that uses the same material', async () => {
    const { ctx, view, city } = await fixture();
    const option = city.detail!.options[0]!;
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    view.stockpiles = [stockRow('Iron', 30), stockRow('Niter', 0)];
    ctx.selection = { kind: 'city', id: city.id }; city.detail!.producing = option.item;
    city.detail!.options = [
      { ...option, item: { kind: 'Building', building: 'MunitionsWorks' }, resource_blocker: 'Needs 40 Niter: you have 0. How to earn Niter.' },
      { ...option, item: { kind: 'Building', building: 'Forge' }, resource_blocker: 'Needs 40 Iron: you have 30. How to earn Iron.' },
    ];
    expect(discoverySuggestion(ctx, [...seen, 'cityAutomation'], [], {})).toMatchObject({ title: 'You need more Iron', why: expect.stringContaining('A build here costs 40 Iron, once.') });
  });

  it('says once why a works waits, with nothing else short', async () => {
    const { ctx, view } = await fixture();
    const others = [...seen.filter((id) => id !== 'works'), 'cityAutomation', 'stockpiles'];
    view.rule_experiments = { ...view.rule_experiments, industry: true };
    const rows = (waits: boolean, saved = 0) => [{ ...stockRow('Coal', saved), ...(saved ? { saved } : {}) }, stockRow('Steel', 0, { works: { standing: 1, running: waits ? 0 : 1, ...(waits ? { waits_for: 'Coal' as const } : {}) } })];
    view.stockpiles = rows(false);
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('works');
    view.stockpiles = rows(true);
    expect(discoverySuggestion(ctx, others, [], {})).toMatchObject({ id: 'works', title: 'You need Coal to make Steel', steps: [{ target: { kind: 'control', name: 'stockpile', value: 'Coal' } }] });
    expect(discoverySuggestion(ctx, others, [], {})!.why).toMatch(/^Your .+ is waiting for Coal: it uses 1 a turn\. It starts again when there is enough\./);
    view.stockpiles = rows(true, 20);
    expect(discoverySuggestion(ctx, others, [], {})!.why).toContain('it uses 1 a turn, and a queued build keeps 20.');
    expect(discoverySuggestion(ctx, [...others, 'works'], [], {})?.id).not.toBe('works');
  });

  it('protects the Steel a unit needs even when a Factory is also short', async () => {
    const { ctx, view, city } = await fixture();
    const option = city.detail!.options[0]!;
    view.stockpiles = [stockRow('Steel', 4)];
    ctx.selection = { kind: 'city', id: city.id };
    city.detail!.producing = option.item;
    city.detail!.options = [{ ...option, item: { kind: 'Building', building: 'Factory' }, resource_blocker: 'Needs 50 Steel: you have 4 free.' }];
    const other = { ...structuredClone(city), id: 200 };
    other.detail!.producing = null;
    other.detail!.production_queue = [option.item];
    other.detail!.options = [{ ...option, resource_blocker: 'Needs 10 Steel: you have 4.' }];
    view.cities.push(other);
    expect(discoverySuggestion(ctx, seen, [], {})?.title).toBe('You need more Steel');
  });

  it('teaches the rule that keeps a stock once a works is short again of what you bought', async () => {
    const { ctx, view } = await fixture();
    const others = [...seen, ...DISCOVERY_IDS.filter((id) => id !== 'keepStock')];
    view.stockpiles = [stockRow('Coal', 0), stockRow('Steel', 0, { works: { standing: 1, running: 0, waits_for: 'Coal' } })];
    const coal: MarketView = { kind: 'Coal', q: 0, buy_price: 690, sell_price: 510, can_sell: 0 };
    const bought = { turn: view.turn - 6, from: 690, to: 700, trades: [[view.me, 10]] as [number, number][] };
    view.market = [coal];
    expect(discoverySuggestion(ctx, others, [], {})).toBeNull();
    view.market = [{ ...coal, news: [bought] }];
    expect(discoverySuggestion(ctx, others, [], {})).toMatchObject({ id: 'keepStock', title: 'Keep Coal in stock', current: 0, steps: [{ target: { name: 'stockpile', value: 'Coal' } }, { target: { name: 'marketBuy', value: 'Coal' } }] });
    // A rule set this turn is enough.
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'SetStandingBuy', kind: 'Coal', rule: { keep: 50, price: 8 } }] }, others, [], {})).toBeNull();
    view.market = [{ ...coal, news: [bought], standing_buy: { keep: 50, price: 2 } }];
    expect(discoverySuggestion(ctx, others, [], {})).toBeNull();
    expect(discoveriesUsed([{ type: 'SetStandingBuy', kind: 'Coal', rule: { keep: 50, price: 8 } }])).toEqual(['keepStock']);
  });

  it('explains a price the first time another empire moves it', async () => {
    const { ctx, view } = await fixture();
    const others = [...seen, ...DISCOVERY_IDS.filter((id) => id !== 'marketNews')];
    view.stockpiles = [stockRow('Iron', 0)];
    const rival = view.players.find((p) => p.id !== view.me)!.id;
    const show = (to: number, who: number | null, amount: number, turn = view.turn - 1) => {
      view.market = [{ kind: 'Iron', q: 0, buy_price: to, sell_price: 340, can_sell: 0, news: [{ turn, from: 460, to, trades: [[who, amount]] }] }];
      return discoverySuggestion(ctx, others, [], {});
    };
    expect(show(507, rival, 50)).toMatchObject({ id: 'marketNews', title: 'Why Iron got dearer', why: expect.stringMatching(/ bought 50 Iron\. Buying raises prices and selling lowers them\.$/), steps: [{ target: { name: 'diplomacy' } }] });
    expect(show(417, rival, -50)?.title).toBe('Why Iron got cheaper');
    // News is in the Trade section of the side panel.
    show(507, rival, 50);
    expect(discoverySuggestion({ ...ctx }, others, [], {})).toMatchObject({ id: 'marketNews', steps: [{ instruction: 'Open Rivals in the leader ribbon, click Diplomacy, then open Trade and News.', target: { name: 'diplomacy' } }] });
    expect(discoverySuggestion({ ...ctx, sections: ['Diplomacy', 'Trade'] }, others, [], {})).toMatchObject({ id: 'marketNews', steps: [{ instruction: 'Open Trade in the panel, then News.', target: { name: 'panelNews' } }] });
    // A small move, your own trade, an empire you have not met, or old news.
    for (const quiet of [show(470, rival, 10), show(507, view.me, 50), show(507, null, 50), show(507, rival, 50, view.turn - 2)]) expect(quiet).toBeNull();
  });

  it('teaches selling what lies unused, once, and never what a build waits for', async () => {
    const { ctx, view, city } = await fixture();
    const others = [...seen, ...DISCOVERY_IDS.filter((id) => id !== 'market')];
    view.stockpiles = [stockRow('Iron', 50)];
    view.market = [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 50 }];
    expect(discoverySuggestion(ctx, others, [], {})).toMatchObject({ id: 'market', why: 'You have 50 Iron you may not need. You can sell it for Gold at the world market.', current: 0,
      steps: [{ instruction: 'Click Iron.', target: { name: 'stockpile', value: 'Iron' } }, { instruction: 'Click Sell Iron.', target: { name: 'marketSell', value: 'Iron' } }] });
    expect(discoverySuggestion({ ...ctx, openChip: 'Iron' }, others, [], {})?.current).toBe(1);
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'city', id: city.id } }, others, [], {})?.id).not.toBe('market');
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'MarketSell', kind: 'Iron', amount: 15 }] }, others, [], {})).toBeNull();
    expect(discoveriesUsed([{ type: 'MarketSell', kind: 'Iron', amount: 15 }])).toEqual(['market']);
    expect(discoveriesUsed([{ type: 'SetSellAbove', kind: 'Iron', above: 50 }])).toEqual(['market']);
    // Nor while a refused sale or purchase of it stands in the market's form (#5077).
    for (const type of ['MarketSell', 'MarketBuy'] as const) {
      expect(discoverySuggestion({ ...ctx, orders: [{ type, kind: 'Iron', amount: 15 }], errors: [{ index: 0, message: 'Refused' }] }, others, [], {})?.id).not.toBe('market');
    }
    // Nor what you are buying this turn.
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'MarketBuy', kind: 'Iron', amount: 15 }] }, others, [], {})?.id).not.toBe('market');
    // Never while a build is short of it: the stockpiles lesson says to keep less of it, not to sell it.
    const options = city.detail!.options;
    city.detail!.options = [{ ...options[0]!, resource_blocker: 'Needs 60 Iron: you have 50 free. How to earn Iron.' }];
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('market');
    city.detail!.options = options;
    view.market[0]!.can_sell = 29;
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('market');
    // Free stock promised elsewhere has no Sell button to point at.
    view.market[0]!.can_sell = 0;
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('market');
    view.market[0]!.can_sell = 50;
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Iron', amount: 50 }] }] }, others, [], {})?.id).not.toBe('market');
    // Recursive AI again takes 30 Microchips, so they are not spare.
    const iron = { stockpiles: view.stockpiles, market: view.market };
    view.stockpiles = [stockRow('Microchips', 60)];
    view.market = [{ kind: 'Microchips', q: 0, buy_price: 4_800, sell_price: 3_200, can_sell: 60 }];
    view.research.again = { percent: 10, cost: 1510, microchips: 30, under_way: true, gain: 12, turns: 5 };
    expect(discoverySuggestion(ctx, others, [], {})?.why).toContain('You have 30 Microchips you may not need.');
    view.market[0]!.can_sell = 59;
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('market');
    delete view.research.again;
    Object.assign(view, iron);
    view.players.find((p) => p.id === view.me)!.faction = 'Inca';
    expect(discoverySuggestion(ctx, others, [], {})?.id).not.toBe('market');
  });

  it('never makes a market order of the AI\'s plan a step', async () => {
    const { ctx } = await fixture();
    const learned = [...seen, ...DISCOVERY_IDS];
    const with_ = (plan: Order[]) => advisorSuggestion({ ...ctx, plan }, learned, []);
    expect(with_([{ type: 'MarketBuy', kind: 'Iron', amount: 10 }, { type: 'MarketSell', kind: 'Steel', amount: 10 }, { type: 'SetSellAbove', kind: 'Oil', above: 50 }])).toEqual(with_([]));
  });

  it('points at Research when Recursive AI can be researched again', async () => {
    const { ctx, view } = await fixture();
    const others = [...seen, ...DISCOVERY_IDS.filter((id) => id !== 'recursiveAiAgain')];
    const offered = () => discoverySuggestion(ctx, others, [], {});
    view.stockpiles = [stockRow('Microchips', 10)];
    expect(offered()?.id).not.toBe('recursiveAiAgain');
    view.research.again = { percent: 10, cost: 1510, microchips: 10, under_way: false, gain: 12, turns: 5 };
    expect(offered()).toMatchObject({ id: 'recursiveAiAgain', title: 'Research Recursive AI again',
      why: 'Each time adds 10% Production in every city. It costs 10 Microchips and all your Science until it is done.',
      steps: [{ target: { kind: 'control', name: 'research' } }] });
    view.stockpiles = [stockRow('Microchips', 9)];
    expect(offered()?.id).not.toBe('recursiveAiAgain');
    view.stockpiles = [stockRow('Microchips', 10)];
    // Chips that an offer or a sale of this turn is to pay with are not free (#5136).
    for (const order of [{ type: 'ProposeTreaty', to: 1, kind: 'Trade', resources: [{ resource: 'Microchips', amount: 1 }] }, { type: 'MarketSell', kind: 'Microchips', amount: 1 }] as Order[]) {
      ctx.orders = [order];
      expect(offered()?.id, order.type).not.toBe('recursiveAiAgain');
    }
    ctx.orders = [];
    for (const change of [{ under_way: true }, { gain: 0 }, { turns: null }]) {
      view.research.again = { percent: 10, cost: 1510, microchips: 10, under_way: false, gain: 12, turns: 5, ...change };
      expect(offered()?.id, JSON.stringify(change)).not.toBe('recursiveAiAgain');
    }
    // This turn's orders can free chips the turn began without: what is free now decides.
    view.research.again = { percent: 10, cost: 1510, microchips: 10, under_way: false, gain: 12, turns: 5, blocker: 'Needs 10 Microchips: you have 0' };
    expect(offered()?.id).toBe('recursiveAiAgain');
    // Urgent decisions come first, and once dismissed or used it stays away.
    view.cities = []; view.units = [];
    const advised = (known = others, skipped: string[] = []) => advisorSuggestion(ctx, known, skipped)?.id;
    expect(advised()).toBe('recursiveAiAgain');
    const { actions } = view;
    view.actions = { ...actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advised()).toBe('answer:freeTechs:');
    view.actions = actions;
    expect(advised(others, ['recursiveAiAgain'])).not.toBe('recursiveAiAgain');
    expect(advised([...others, 'recursiveAiAgain'])).not.toBe('recursiveAiAgain');
    ctx.orders = [{ type: 'SetResearch', tech: 'RecursiveAi' }];
    expect(advised()).not.toBe('recursiveAiAgain');
    expect(discoveriesUsed([{ type: 'SetResearch', tech: 'RecursiveAi' }])).toEqual(['recursiveAiAgain']);
    expect(discoveriesUsed([{ type: 'SetResearch', tech: 'Writing' }])).toEqual([]);
  });

  it('discovers projects, map yields, batch cities and available siege equipment', async () => {
    const { ctx, view, city, scout } = await fixture();
    const learned = seen;
    ctx.selection = { kind: 'city', id: city.id };
    const d = city.detail!;
    d.producing = null; d.options = [{ ...d.options[0], item: { kind: 'Project', project: 'Gold' }, turns: 0 }];
    expect(discoverySuggestion(ctx, learned, [], {})?.id).toBe('projects');
    // Only the refused build itself is left out: a refused Spearman leaves the Gold project and an improvement to choose (#5077).
    const build = (item: ProductionItem): Order => ({ type: 'SetProduction', city: city.id, item }), spearman: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
    expect(pastRefused(ctx, build(spearman), learned)).toBe('projects');
    expect(pastRefused(ctx, build(d.options[0]!.item), learned)).not.toBe('projects');
    const farm: ProductionItem = { kind: 'Improvement', improvement: 'Farm', tile: city.pos } as never, gold = d.options;
    d.options = [{ ...gold[0]!, item: farm }, ...gold];
    expect(pastRefused(ctx, build(spearman), learned)).toBe('tileImprovements');
    expect(pastRefused(ctx, build(farm), learned)).not.toBe('tileImprovements');
    d.options = gold;
    // Its button is off the screen while a city is open.
    expect(discoverySuggestion(ctx, [...learned, 'projects'], [], {})?.id).not.toBe('mapYields');
    ctx.selection = null;
    expect(discoverySuggestion(ctx, [...learned, 'projects'], [], {})?.id).toBe('mapYields');
    view.cities.push({ ...city, id: 200 }, { ...city, id: 201 });
    expect(discoverySuggestion(ctx, learned, [], {})?.id).toBe('cities');
    ctx.selection = { kind: 'unit', id: scout.id }; scout.kind = 'Spearman'; scout.siege_offer = { price: { total: 0, parts: [] }, blocker: null };
    view.economy.gold = 0; view.stockpiles = [stockRow('Iron', 10)];
    const siegeTip = discoverySuggestion(ctx, [...learned, 'modernize'], [], {});
    expect(siegeTip?.id).toBe('siege');
    expect(pastRefused(ctx, { type: 'UpgradeSiege', unit: scout.id }, [...learned, 'modernize'])).not.toBe('siege');
    expect(pastRefused(ctx, { type: 'UpgradeSiege', unit: 9001 }, [...learned, 'modernize'])).toBe('siege');
    expect(siegeTip?.why).toBe('Without Siege, attacks do half damage to Walls. With Siege, this unit does full damage to Walls up to level I.');
    fire.lethal = true;
    expect(discoverySuggestion(ctx, [...learned, 'modernize'], [], {})?.id).not.toBe('siege');
    // Siege never saves it, even where an upgrade would.
    fire.saves = true;
    expect(discoverySuggestion(ctx, [...learned, 'modernize'], [], {})?.id).not.toBe('siege');
    fire.saves = false;
    fire.lethal = false;
    // Suppressed with less than 10 Iron.
    view.stockpiles = [stockRow('Iron', 9)];
    expect(discoverySuggestion(ctx, [...learned, 'modernize'], [], {})?.id).not.toBe('siege');
    // Suppressed when another queued Siege order takes the 10 Iron.
    view.stockpiles = [stockRow('Iron', 10)];
    view.units.push({ ...scout, id: 999, kind: 'Spearman', siege_offer: { price: { total: 0, parts: [] }, blocker: null } });
    ctx.orders = [{ type: 'UpgradeSiege', unit: 999 }];
    expect(discoverySuggestion(ctx, [...learned, 'modernize'], [], {})?.id).not.toBe('siege');
    ctx.orders = [];
    scout.siege_offer.blocker = 'Unavailable';
    expect(discoverySuggestion(ctx, [...learned, 'modernize'], [], {})?.id).not.toBe('siege');
  });

  it('preserves core unit and urgent teaching after every optional lesson', async () => {
    const { ctx, view, city, scout } = await fixture();
    ctx.selection = { kind: 'city', id: city.id };
    city.detail!.producing = { kind: 'Building', building: 'Granary' };
    // Remove other routine decisions so the idle Scout is the fallback lesson.
    view.cities = [city]; view.units = [scout];
    const learned = [...seen, ...DISCOVERY_IDS];
    expect(advisorSuggestion(ctx, learned, [])?.id).toBe(`unit:${scout.id}`);
    ctx.discoveryTurn = view.turn;
    expect(advisorSuggestion(ctx, learned, [])?.id).toBe(`unit:${scout.id}`);
    const previousActions = view.actions;
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion(ctx, learned, [])?.id).toBe('answer:freeTechs:');
    view.actions = previousActions;
    view.turn += 1;
    expect(advisorSuggestion(ctx, learned, [])?.id).toBe(`unit:${scout.id}`);
  });

  it('paces optional lessons after learning one and recognizes an enabled Yields overlay', async () => {
    const { ctx, view } = await fixture();
    const old = useAdvisor.getState();
    try {
      useAdvisor.setState({ seen: [...seen, 'autoExplore'], discoveryTurn: -1 });
      useAdvisor.getState().markSeen('provinceFocus', view.turn);
      expect(useAdvisor.getState().discoveryTurn).toBe(view.turn);
      expect(discoverySuggestion({ ...ctx, discoveryTurn: view.turn }, useAdvisor.getState().seen, [], {})).toBeNull();
      view.turn += 1;
      ctx.selection = null;
      expect(discoverySuggestion({ ...ctx, discoveryTurn: view.turn - 1 }, useAdvisor.getState().seen, [], {})?.id).toBe('mapYields');
      expect(discoverySuggestion({ ...ctx, yieldsVisible: true }, useAdvisor.getState().seen, [], {})).toBeNull();
    } finally { useAdvisor.setState(old, true); }
  });

  it('teaches the 3D map only while it is on screen, and follows the player to Reset view', async () => {
    const { ctx, view } = await fixture();
    const others = [...seen, ...DISCOVERY_IDS.filter((id) => id !== 'tableView')];
    const lesson = (more: Partial<AdvisorContext>, known = others) => discoverySuggestion({ ...ctx, ...more }, known, [], {});
    expect(lesson({})).toBeNull();
    const first = lesson({ tableView: 'normal' })!;
    expect(first).toMatchObject({ id: 'tableView', current: 0, acknowledge: true });
    expect(first.steps.map((s) => s.target)).toEqual(Array(2).fill({ kind: 'control', name: 'tableView', value: undefined }));
    expect(first.steps[0].instruction).toMatch(/^Hold (Option|Alt) and drag the map, or use the buttons under the minimap\.$/);
    expect(lesson({ tableView: 'normal', touch: true })!.steps[0].instruction).toBe('Tap the buttons under the minimap to turn and tilt the map.');
    expect(lesson({ tableView: 'moved' })).toMatchObject({ id: 'tableView', current: 1 });
    expect(lesson({ tableView: 'moved' }, [...others, 'tableView'])).toBeNull();
    expect(lesson({ tableView: 'normal', selection: { kind: 'city', id: 999 } })).toBeNull();
    view.turn = 1;
    expect(lesson({ tableView: 'normal' })).toBeNull();
  });

  it('keeps the 3D lesson behind an unchosen build or technology, but not behind units that want orders', async () => {
    const { ctx, view, city, scout } = await fixture();
    view.turn = 2; view.research.era = 0; view.cities = [city]; view.units = [scout];
    const known = [...seen, ...DISCOVERY_IDS.filter((id) => id !== 'tableView')];
    const advice = () => advisorSuggestion({ ...ctx, tableView: 'normal' }, known, []);
    city.detail!.producing = { kind: 'Building', building: 'Granary' };
    expect(advice()?.id).toBe(`unit:${scout.id}`);
    view.units = [];
    expect(advice()?.id).toBe('research');
    view.units = [scout];
    ctx.orders = [{ type: 'SetResearch', tech: view.research.available[0].tech }];
    expect(advice()?.id).toBe('tableView');
    view.units = []; city.detail!.producing = null;
    expect(advice()?.id).toBe(`city:${city.id}`);
  });

  it('omits Gold trading copy in Diplomacy and Deals discovery lessons for moneyless Inca', async () => {
    const { ctx, view } = await fixture();
    view.players = view.players.map((p) => (p.id === view.me ? { ...p, faction: 'Inca' } : p));
    view.diplomacy.deals = true;
    view.diplomacy.met = [1];
    view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders' }, effective_turn: view.turn + 1, cost: 0, blocked_reason: null },
    ];
    const baseCtx = { ...ctx, selection: null, canSuggestDeal: true };
    const dip = discoverySuggestion(baseCtx, seen, [], {})!;
    expect(dip.id).toBe('diplomacy');
    expect(dip.why).not.toContain('Gold');
    const deals = discoverySuggestion(baseCtx, [...seen, 'diplomacy'], [], {})!;
    expect(deals.id).toBe('deals');
    expect(pastRefused(baseCtx, { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders' }, [...seen, 'diplomacy'])).not.toBe('deals');
    expect(deals.why).not.toContain('Gold');

    // A Gold-using viewer facing a mixed rival team containing a living Inca player also cannot trade Gold.
    const mixed = await fixture();
    const rivalBase = mixed.view.players.find((p) => p.team === 1)!;
    mixed.view.players = [
      ...mixed.view.players.map((p) => (p.id === mixed.view.me ? { ...p, faction: 'Rome' as const } : { ...p, faction: 'Egypt' as const, team: 1 })),
      { ...rivalBase, id: 99, name: 'Inca Ally', faction: 'Inca' as const, team: 1, alive: true, is_human: false },
    ];
    mixed.view.diplomacy.deals = true;
    mixed.view.diplomacy.met = [1];
    mixed.view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: 1, kind: 'OpenBorders' }, effective_turn: mixed.view.turn + 1, cost: 0, blocked_reason: null },
    ];
    const mixedDip = discoverySuggestion({ ...mixed.ctx, selection: null, canSuggestDeal: true }, seen, [], {})!;
    expect(mixedDip.id).toBe('diplomacy');
    expect(mixedDip.why).not.toContain('Gold');
    const mixedDeals = discoverySuggestion({ ...mixed.ctx, selection: null, canSuggestDeal: true }, [...seen, 'diplomacy'], [], {})!;
    expect(mixedDeals.id).toBe('deals');
    expect(mixedDeals.why).not.toContain('Gold');

    // Modernize discovery says "for free" rather than "for 0 Gold" for moneyless Inca.
    const mod = await fixture();
    mod.view.players = mod.view.players.map((p) => (p.id === mod.view.me ? { ...p, faction: 'Inca' as const } : p));
    mod.scout.kind = 'Spearman';
    mod.scout.pos = mod.city.pos;
    mod.scout.upgrade_to = 'Pikeman';
    mod.scout.upgrade_cost = 0;
    mod.scout.upgrade_breakdown = null;
    mod.view.research.known.push('Feudalism');
    const modTip = discoverySuggestion({ ...mod.ctx, selection: { kind: 'unit', id: mod.scout.id } }, [...seen, 'diplomacy', 'deals', 'autoExplore'], [], {})!;
    expect(modTip.id).toBe('modernize');
    expect(modTip.why).toContain('for free');
    expect(modTip.why).not.toContain('0 Gold');
  });

  it('skips a pillager killed by city fire before it can heal and finds a surviving pillager', async ({ onTestFinished }) => {
    const { ctx, view, scout } = await fixture();
    scout.kind = 'Horseman';
    scout.military = true;
    scout.hp = 10;
    scout.pillage = { improvement: 'Farm', heal: 50, gold: 0 };
    fire.lethalUnit = scout.id;
    onTestFinished(() => { fire.lethalUnit = null; });

    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('pillage');
    const selected: AdvisorContext = { ...ctx, selection: { kind: 'unit', id: scout.id } };
    expect(discoverySuggestion(selected, seen, [], {})?.id).not.toBe('pillage');

    const pos = neighbors(scout.pos).find((h) => tileIndex(h, view.width, view.height) >= 0)!;
    view.units.push({ ...scout, id: 999, pos });
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({
      id: 'pillage', current: 0, steps: [{ target: { kind: 'tile', hex: pos } }, {}],
    });
    expect(discoverySuggestion(selected, seen, [], {})?.id).not.toBe('pillage');
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'unit', id: 999 } }, seen, [], {}))
      .toMatchObject({ id: 'pillage', current: 1 });
    expect(pastRefused({ ...ctx, selection: { kind: 'unit', id: 999 } }, { type: 'Pillage', unit: 999 })).not.toBe('pillage');
  });

  it('teaches pillaging when an eligible unit stands on an enemy improvement, respects learning/priority, and explains Pillage and Repair', async () => {
    const { advisorWhy } = await import('./advisorModel');
    const { ctx, view, city, scout } = await fixture();
    scout.kind = 'Horseman';
    scout.military = true;
    scout.hp = 60;
    scout.pillage = { improvement: 'Farm', heal: 50, gold: 0 };

    // Unselected eligible unit triggers pillage discovery at step 0, selected advances to step 1.
    const unselected = discoverySuggestion({ ...ctx, selection: null }, seen, [], {});
    expect(unselected).toMatchObject({
      id: 'pillage',
      current: 0,
      acknowledge: true,
      steps: [
        { target: { kind: 'tile', hex: scout.pos } },
        { key: 'Shift+P', target: { kind: 'control', name: 'pillage' } },
      ],
    });
    expect(unselected!.why).toContain('50 health');
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'unit', id: scout.id } }, seen, [], {})?.current).toBe(1);

    // Learned, skipped, or already ordered suppresses the lesson.
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'unit', id: scout.id } }, [...seen, 'pillage'], [], {})?.id).not.toBe('pillage');
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'unit', id: scout.id } }, seen, ['pillage'], {})?.id).not.toBe('pillage');
    expect(discoveriesUsed([{ type: 'Pillage', unit: scout.id }])).toContain('pillage');
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'Pillage', unit: scout.id }] }, seen, [], {})).toBeNull();

    // Mandatory decisions still take priority over pillage discovery.
    const previousActions = view.actions;
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion(ctx, seen, [])?.id).toBe('answer:freeTechs:');
    view.actions = previousActions;

    // advisorWhy explains wounded Farm pillage heal/denial tradeoff instead of generic fallback.
    const farmWhy = advisorWhy({ type: 'Pillage', unit: scout.id }, view, undefined, scout);
    expect(farmWhy).toContain('heal 40 health');
    expect(farmWhy).toContain('tile bonus');
    expect(farmWhy).not.toBe('This is your best move right now.');

    // advisorWhy explains Mine pillage Gold payout.
    scout.pillage = { improvement: 'Mine', heal: 0, gold: 50 };
    expect(advisorWhy({ type: 'Pillage', unit: scout.id }, view, undefined, scout)).toContain('50 Gold');

    // A faction without Gold (the Inca) is promised neither Gold nor 0 health.
    scout.pillage = { improvement: 'Mine', heal: 0, gold: 0 };
    const noGold = discoverySuggestion({ ...ctx, selection: null }, seen, [], {});
    expect(noGold!.why).toBe('Pillaging an enemy Mine stops its tile bonus until repaired.');

    // The Inca's pillage pays its Gold as Food in their nearest city (rules 144): both texts say so.
    scout.pillage = { improvement: 'Mine', heal: 0, gold: 0, food: { city: city.id, food: 25 } };
    const food = discoverySuggestion({ ...ctx, selection: null }, seen, [], {});
    expect(food!.why).toBe(`Pillaging an enemy Mine pays 25 Food in ${city.name} and stops its tile bonus until repaired.`);
    expect(advisorWhy({ type: 'Pillage', unit: scout.id }, view, undefined, scout)).toContain(`25 Food in ${city.name}`);

    // Repair recommendations say Repair rather than Build.
    const repairItem = { kind: 'Improvement' as const, tile: city.pos, improvement: 'Mine' as const };
    const d = city.detail!;
    d.producing = null;
    d.options.push({
      ...d.options[0],
      item: repairItem,
      turns: 2,
      resource_blocker: null,
      improvement: {
        tile: city.pos,
        resource: 'Iron',
        gain: { food: 0, production: 2, gold: 0, science: 0 },
        upgrade: null,
        repair: true,
      },
    });
    const repairOrder: Order = { type: 'SetProduction', city: city.id, item: repairItem };
    const repairAdvice = advisorSuggestion(
      { ...ctx, selection: { kind: 'city', id: city.id }, plan: [repairOrder] },
      [...seen, ...DISCOVERY_IDS],
      [],
    );
    expect(repairAdvice?.title).toBe(`Repair Mine in ${city.name}`);
    expect(repairAdvice?.steps[1].instruction).toBe('Click Repair on Mine.');
    expect(repairAdvice?.why).toContain('Repair the pillaged Mine');
  });

  it('points at Declare War and join when a rival pulls 3 VP ahead and others already fight it, once', async () => {
    const { ctx, view } = await fixture();
    const others = [...new Set(view.players.map((p) => p.team))].filter((t) => t !== view.team);
    const [leader, enemy] = others;
    view.diplomacy.met = [view.team, ...others];
    view.standings = view.standings.map((x) => ({ ...x, target: 10, vp: x.team === leader ? 5 : 2 }));
    const base = view.diplomacy.relations[0];
    view.diplomacy.relations = [
      ...view.diplomacy.relations.filter((r) => !((r.a === leader && r.b === enemy) || (r.a === enemy && r.b === leader))),
      { ...base, a: Math.min(leader, enemy), b: Math.max(leader, enemy), state: 'War' as const },
      ...(view.diplomacy.relations.some((r) => (r.a === view.team && r.b === leader) || (r.a === leader && r.b === view.team)) ? [] : [{ ...base, a: Math.min(view.team, leader), b: Math.max(view.team, leader), state: 'Peace' as const }]),
    ].map((r) => ((r.a === view.team && r.b === leader) || (r.a === leader && r.b === view.team) ? { ...r, state: 'Peace' as const, security: null } : r));
    view.diplomacy.actions = [
      { order: { type: 'DeclareWar', against: leader }, effective_turn: view.turn, cost: 0 },
      { order: { type: 'ProposeTreaty', to: enemy, kind: 'Alliance' }, effective_turn: view.turn + 1, cost: 0, upkeep: 1 },
    ] as typeof view.diplomacy.actions;
    // Only while the strip's button reads Declare War and join: with no pact open to you it reads Declare War and offer an Alliance instead.
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    const pact = { target: leader, members: [enemy], strength: 0, target_strength: 900, launch_percent: 100 };
    view.diplomacy.pact = { ...pact, members: [enemy, view.team] };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    view.diplomacy.pact = { ...pact, join_blocked: 'not now' };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    view.diplomacy.pact = pact;
    const advice = discoverySuggestion(ctx, seen, [], {});
    expect(advice).toMatchObject({ id: 'coalition', acknowledge: true, steps: [{ target: { kind: 'control', name: 'coalition' } }] });
    expect(advice!.steps[0].instruction).toBe('Click Declare War and join under their row in the Victory race.');
    expect(advice!.why).toContain('are pulling ahead.');
    // Limited wars: a pact over conquests gives that reason instead.
    view.diplomacy.pact = { ...pact, conquest: 1200 };
    view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0 };
    expect(discoverySuggestion(ctx, seen, [], {})!.why).toContain('12 conquest points from the last 20 turns. Declare War and join:');
    view.diplomacy.pact = pact;
    // Not when the lead is under 3 VP, nor once seen, nor once joined.
    view.standings = view.standings.map((x) => ({ ...x, vp: x.team === leader ? 4 : 2 }));
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    view.standings = view.standings.map((x) => ({ ...x, vp: x.team === leader ? 5 : 2 }));
    expect(discoverySuggestion(ctx, [...seen, 'coalition'], [], {})?.id).not.toBe('coalition');
    const joined: Order[] = [{ type: 'DeclareWar', against: leader }, { type: 'ProposeTreaty', to: enemy, kind: 'Alliance' } as Order];
    expect(discoveriesUsed(joined)).toContain('coalition');
    // Not when every ally already has an order from you: the button then reads Declare War, not Declare War and join.
    ctx.orders = [{ type: 'ProposeTreaty', to: enemy, kind: 'Alliance', gold: 7 } as Order];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    // Nor once War on them is queued (the strip then shows the queued War, not the button).
    ctx.orders = [{ type: 'DeclareWar', against: leader }];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    ctx.orders = [];
    // A refused Alliance offer or War still holds its place, so the button isn't there either (#5077).
    const refused = { errors: [{ index: 0, message: 'Refused' }] };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('coalition');
    expect(discoverySuggestion({ ...ctx, ...refused, orders: [{ type: 'DeclareWar', against: leader }] }, seen, [], {})?.id).not.toBe('coalition');
    // With that ally's place taken the strip offers the pledge alone, and the lesson names that button.
    const offer: Order = { type: 'ProposeTreaty', to: enemy, kind: 'Alliance' }, all = [...seen, ...DISCOVERY_IDS.filter((id) => id !== 'coalition')];
    for (const advice of [discoverySuggestion({ ...ctx, ...refused, orders: [offer] }, seen, [], {}), advisorSuggestion({ ...ctx, ...refused, orders: [offer] }, all, ['answer:order:0'])]) {
      expect(advice).toMatchObject({ id: 'coalition', steps: [{ instruction: 'Click Join the coalition under their row in the Victory race.' }] });
    }
    // A refused pledge holds that place too.
    expect(discoverySuggestion({ ...ctx, orders: [offer, { type: 'Coalition', against: leader, join: true }], errors: [0, 1].map((index) => ({ index, message: 'Refused' })) }, seen, [], {})?.id).not.toBe('coalition');
  });

  it('with nobody to ally with, points at Join the coalition as a pledge to the pact, until joined', async () => {
    const { ctx, view } = await fixture();
    const others = [...new Set(view.players.map((p) => p.team))].filter((t) => t !== view.team);
    const [leader] = others;
    view.diplomacy.met = [view.team, ...others];
    view.standings = view.standings.map((x) => ({ ...x, target: 10, vp: x.team === leader ? 5 : 2 }));
    view.diplomacy.relations = view.diplomacy.relations.map((r) => ({ ...r, state: 'Peace' as const, security: null }));
    view.diplomacy.actions = [{ order: { type: 'DeclareWar', against: leader }, effective_turn: view.turn, cost: 0 }] as typeof view.diplomacy.actions;
    // Without a pact to join there is nothing to teach on this path.
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    const pact = { target: leader, members: [] as number[], strength: 0, target_strength: 900, launch_percent: 100 };
    view.diplomacy.pact = pact;
    const advice = discoverySuggestion(ctx, seen, [], {});
    expect(advice).toMatchObject({ id: 'coalition', steps: [{ target: { kind: 'control', name: 'coalition' } }] });
    expect(advice!.why).toContain('are pulling ahead. Joining is free.');
    view.diplomacy.pact = { ...pact, conquest: 1200 };
    view.diplomacy.limited = { target: 3, memory: 20, gold_percent: 0 };
    expect(discoverySuggestion(ctx, seen, [], {})!.why).toContain('12 conquest points from the last 20 turns. Joining is free.');
    view.diplomacy.pact = pact;
    // Not once a pledge is queued (and the pledge counts as using the feature), once a member, or when joining is blocked.
    ctx.orders = [{ type: 'Coalition', against: leader, join: true }];
    expect(discoveriesUsed(ctx.orders)).toContain('coalition');
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    ctx.orders = [];
    view.diplomacy.pact = { ...pact, members: [view.team] };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
    view.diplomacy.pact = { ...pact, join_blocked: 'not now' };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('coalition');
  });

  it('teaches opening Diplomacy from the leader ribbon after meeting a rival, and suppresses before contact or once used', async () => {
    const { ctx, view } = await fixture();
    view.turn = 8; view.research.era = 0;
    const rival = view.players.find((p) => p.team !== view.team)!;
    view.diplomacy.met = [view.team];
    // Before meeting a rival, no diplomacy lesson fires.
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('diplomacy');

    // Once a living rival is met with nothing selected, teach how to open Diplomacy.
    view.diplomacy.met = [view.team, rival.team];
    const advice = discoverySuggestion(ctx, seen, [], {});
    expect(advice).toMatchObject({ id: 'diplomacy', current: 0, acknowledge: true, steps: [
      { target: { kind: 'control', name: 'rivalRow', value: String(rival.team) } },
    ] });
    expect(advice!.steps[0].instruction).toContain('leader ribbon');
    expect(advice!.why).toContain('offer Peace or an Alliance');
    expect(advice!.why).toContain('declare War');
    // A plural people takes "the" (#2883).
    const { faction } = rival;
    rival.faction = 'Celts';
    expect(discoverySuggestion(ctx, seen, [], {})!.title).toMatch(/^Talk to the Celts/);
    rival.faction = faction;

    // Deals toggle controls whether Gold / Open Borders trading is promised.
    view.diplomacy.commercial_partners = [rival.id];
    view.diplomacy.deals = true;
    expect(discoverySuggestion(ctx, seen, [], {})!.why).toContain('trade Gold or Open Borders');
    view.diplomacy.deals = false;
    expect(discoverySuggestion(ctx, seen, [], {})!.why).not.toContain('Open Borders');

    // Touch phrasing avoids "Click ... leader ribbon".
    expect(discoverySuggestion({ ...ctx, touch: true }, seen, [], {})!.steps[0].instruction).toContain('Tap');

    // Suppressed when a unit/city is selected, when seen/skipped, or once a diplomatic order is queued.
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'unit', id: view.units[0].id } }, seen, [], {})?.id).not.toBe('diplomacy');
    expect(discoverySuggestion(ctx, [...seen, 'diplomacy'], [], {})?.id).not.toBe('diplomacy');
    expect(discoverySuggestion(ctx, seen, ['diplomacy'], {})?.id).not.toBe('diplomacy');
    expect(discoveriesUsed([{ type: 'DeclareWar', against: rival.team }])).toContain('diplomacy');
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'DeclareWar', against: rival.team }] }, seen, [], {})?.id).not.toBe('diplomacy');
  });

  it('rings a city whose Food balance changed on the road network, even with deals off', async () => {
    const { ctx, city, view } = await fixture();
    view.diplomacy.deals = false;
    const known = DISCOVERY_IDS.filter((id) => id !== 'foodSharing');
    expect(discoverySuggestion(ctx, known, [], {})).toBeNull();
    city.detail!.shared_food = -2;
    expect(discoverySuggestion(ctx, known, [], {})).toMatchObject({
      id: 'foodSharing', why: expect.stringContaining('share half their surplus Food'),
      steps: [{ target: { kind: 'tile', hex: city.pos } }],
    });
    expect(discoverySuggestion(ctx, known, ['foodSharing'], {})).toBeNull();
    // Byzantium's cities feed the capital under the peoples test, road or not: the road lesson would be wrong.
    city.detail!.capital_supply = { to: { city: city.id, food: 2, production: 1, road: true }, road_food: 0 };
    expect(discoverySuggestion(ctx, known, [], {})).toBeNull();
  });

  it('teaches surplus Food only for a reachable buyer with a legal standalone Trade', async () => {
    const { ctx, view } = await fixture();
    const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
    const d = view.diplomacy;
    d.deals = true;
    d.met = [rival.team];
    d.actions = [];
    d.relations = [{ ...d.relations[0], a: view.team, b: rival.team, state: 'Peace' }];
    d.commercial_partners = [rival.id];
    const known = DISCOVERY_IDS.filter((id) => id !== 'foodTrade');
    expect(discoverySuggestion(ctx, known, [], {})).toBeNull();
    // Sold out, or promised already.
    d.exportable_food = [[rival.id, 0]];
    expect(discoverySuggestion(ctx, known, [], {})).toBeNull();
    d.exportable_food = [[rival.id, 2]];
    expect(discoverySuggestion(ctx, known, [], {})).toMatchObject({
      id: 'foodTrade', why: expect.stringContaining('30 turns'),
      steps: [{ instruction: expect.stringContaining('Make a deal'), target: { kind: 'control', name: 'rivalRow', value: String(rival.team) } }],
    });
    // Their own offer waits: a new one would end it, so the lesson waits too.
    d.proposals = [{ id: 1, from: rival.team, to: view.team, proposer: rival.id, kind: 'OpenBorders', created_turn: view.turn, respond_by: view.turn + 1, relation_version: 0 }];
    expect(discoverySuggestion(ctx, known, [], {})).toBeNull();
    d.proposals = [];
    d.commercial_partners = [];
    expect(discoverySuggestion(ctx, known, [], {})).toBeNull();
    d.commercial_partners = [rival.id];
    d.relations[0].state = 'War';
    expect(discoverySuggestion(ctx, known, [], {})).toBeNull();
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'Trade', food_per_turn: 2 }]))
      .toEqual(expect.arrayContaining(['foodTrade', 'deals']));
  });

  it('teaches Diplomatic Deals when deals are on after basic diplomacy is learned, and suppresses when off, blocked, or used', async () => {
    const { ctx, view } = await fixture();
    view.turn = 8; view.research.era = 0;
    const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
    view.diplomacy.met = [view.team, rival.team];
    view.diplomacy.deals = true;
    view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: rival.team, kind: 'OpenBorders' }, effective_turn: 9, cost: 0, blocked_reason: null },
    ];

    view.diplomacy.commercial_partners = [rival.id];
    // Basic diplomacy fires first before deals.
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('diplomacy');

    // Once diplomacy is learned, deals fires a single reachable step mentioning What would it take?
    // when the client supports quotes and the rival is AI.
    const afterDiplomacy = [...seen, 'diplomacy'];
    const advice = discoverySuggestion({ ...ctx, canSuggestDeal: true }, afterDiplomacy, [], {});
    expect(advice).toMatchObject({
      id: 'deals',
      current: 0,
      acknowledge: true,
      steps: [
        { target: { kind: 'control', name: 'rivalRow', value: String(rival.team) } },
      ],
    });
    expect(advice!.why).toContain('Open Borders');
    expect(advice!.why).toContain('If you can pay their price, What would it take? fills it in.');
    expect(advice!.steps[0].instruction).toContain('leader ribbon');
    expect(advice!.steps[0].instruction).toContain('Make a deal');
    expect(advice!.why).not.toContain('Offer Peace');
    expect(discoverySuggestion({ ...ctx, touch: true, canSuggestDeal: true }, afterDiplomacy, [], {})!.steps[0].instruction).toContain('Tap');

    view.diplomacy.commercial_partners = [];
    expect(discoverySuggestion(ctx, seen, [], {})!.why).not.toContain('trade Gold');
    const cut = discoverySuggestion({ ...ctx, canSuggestDeal: true }, afterDiplomacy, [], {});
    expect(cut!.why).toContain('Trade needs a road');
    expect(cut!.why).not.toContain('What would it take?');

    // For a wartime Peace-only rival, the reason names Offer Peace and What would it take?.
    const peaceOnlyView = {
      ...view,
      diplomacy: {
        ...view.diplomacy,
        actions: [{ order: { type: 'ProposeTreaty' as const, to: rival.team, kind: 'Peace' as const }, effective_turn: 9, cost: 0, blocked_reason: null }],
      },
    };
    const peaceAdvice = discoverySuggestion({ ...ctx, view: peaceOnlyView, canSuggestDeal: true }, afterDiplomacy, [], {});
    expect(peaceAdvice!.id).toBe('deals');
    expect(peaceAdvice!.steps).toHaveLength(1);
    expect(peaceAdvice!.why).toContain('Offer Peace');
    expect(peaceAdvice!.why).toContain('If you can pay their price, What would it take? fills it in.');
    // Limited wars: while a city is occupied, that Peace is about cities.
    const tired = { total: 0, turns: 0, units: 0, cities: 0 };
    const settling = (holder: number) => discoverySuggestion({ ...ctx, canSuggestDeal: true, view: { ...peaceOnlyView, diplomacy: { ...peaceOnlyView.diplomacy,
      limited: { target: 3, memory: 20, gold_percent: 0, wars: [{ enemy: rival.team, mine: tired, theirs: tired, cities: [{ city: 9, name: 'Bern', legal: rival.id, holder, points: 1 }] }] } } } }, afterDiplomacy, [], {})!;
    expect(settling(view.me).why).toBe('Offer Peace and choose who keeps each city. You can ask for payment for one you give back.');
    expect(settling(rival.id).why).not.toContain('ask for payment');
    // Only Impose Peace is on that table, and no closed offer slot stops it.
    const imposing = discoverySuggestion({ ...ctx, canSuggestDeal: true, view: { ...peaceOnlyView, diplomacy: { ...peaceOnlyView.diplomacy,
      actions: [{ ...peaceOnlyView.diplomacy.actions[0]!, blocked_reason: 'An offer is already outstanding.' }],
      limited: { target: 3, memory: 20, gold_percent: 0, wars: [{ enemy: rival.team, mine: tired, theirs: tired, impose: true, cities: [{ city: 9, name: 'Bern', legal: rival.id, holder: view.me, points: 1 }] }] } } } }, afterDiplomacy, [], {})!;
    expect(imposing).toMatchObject({ id: 'deals', why: 'Choose which cities to keep, then select Impose Peace.' });
    expect(discoveriesUsed([{ type: 'ProposeSettlement', to: rival.team, cities: [] }])).toContain('diplomacy');
    const peaceTouchAdvice = discoverySuggestion({ ...ctx, view: peaceOnlyView, touch: true, canSuggestDeal: true }, afterDiplomacy, [], {});
    expect(peaceTouchAdvice!.steps[0].instruction).toContain('Tap');
    expect(peaceTouchAdvice!.steps[0].instruction).toContain('Make a deal');
    expect(peaceTouchAdvice!.why).toContain('What would it take?');
    const peaceNoCapAdvice = discoverySuggestion({ ...ctx, view: peaceOnlyView, canSuggestDeal: false }, afterDiplomacy, [], {});
    expect(peaceNoCapAdvice!.steps[0].instruction).toContain('Make a deal');
    expect(peaceNoCapAdvice!.why).not.toContain('What would it take?');

    expect(peaceNoCapAdvice!.why).toContain('single Gold payment');
    view.diplomacy.commercial_partners = [rival.id];

    // Without client quote capability (e.g. remote multiplayer), the deals lesson omits What would it take?.
    const noCapAdvice = discoverySuggestion({ ...ctx, canSuggestDeal: false }, afterDiplomacy, [], {});
    expect(noCapAdvice!.id).toBe('deals');
    expect(noCapAdvice!.steps).toHaveLength(1);
    expect(noCapAdvice!.why).not.toContain('What would it take?');
    expect(noCapAdvice!.steps[0].instruction).not.toContain('What would it take?');

    // For a human rival, the deals lesson omits the AI-only What would it take? guidance.
    const humanRivalView = {
      ...view,
      players: view.players.map((p) => (p.team === rival.team ? { ...p, is_human: true } : p)),
    };
    const humanAdvice = discoverySuggestion({ ...ctx, view: humanRivalView, canSuggestDeal: true }, afterDiplomacy, [], {});
    expect(humanAdvice).toMatchObject({
      id: 'deals',
      steps: [{ target: { kind: 'control', name: 'rivalRow', value: String(rival.team) } }],
    });
    expect(humanAdvice!.why).not.toContain('What would it take?');
    expect(humanAdvice!.steps[0].instruction).not.toContain('What would it take?');

    // Guard: does not fire when deals are disabled.
    view.diplomacy.deals = false;
    expect(discoverySuggestion(ctx, afterDiplomacy, [], {})?.id).not.toBe('deals');
    view.diplomacy.deals = true;

    // Guard: does not fire when all treaty offers to met rivals are blocked.
    view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: rival.team, kind: 'OpenBorders' }, effective_turn: 9, cost: 0, blocked_reason: 'Already open' },
    ];
    expect(discoverySuggestion(ctx, afterDiplomacy, [], {})?.id).not.toBe('deals');
    view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: rival.team, kind: 'Alliance' }, effective_turn: 9, cost: 0, blocked_reason: null },
    ];
    expect(discoverySuggestion(ctx, afterDiplomacy, [], {})?.id).toBe('deals');

    // Priority: mandatory decisions still override deals discovery.
    const previousActions = view.actions;
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion(ctx, afterDiplomacy, [])?.id).toBe('answer:freeTechs:');
    view.actions = previousActions;

    // Learned / dismissed / deal-order suppression.
    expect(discoverySuggestion(ctx, [...afterDiplomacy, 'deals'], [], {})?.id).not.toBe('deals');
    expect(discoverySuggestion(ctx, afterDiplomacy, ['deals'], {})?.id).not.toBe('deals');
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'Peace' }])).not.toContain('deals');
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'Peace', gold_per_turn: 0 }])).not.toContain('deals');
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'OpenBorders' }])).toContain('deals');
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'Peace', gold: 30 }])).toContain('deals');
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'Alliance', gold: -20 }])).toContain('deals');
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'Peace', gold_per_turn: 5 }])).toContain('deals');
    expect(discoveriesUsed([{ type: 'ProposeTreaty', to: rival.team, kind: 'Alliance', gold_per_turn: -3 }])).toContain('deals');
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'ProposeTreaty', to: rival.team, kind: 'OpenBorders' }] }, afterDiplomacy, [], {})).toBeNull();
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'ProposeTreaty', to: rival.team, kind: 'Peace', gold_per_turn: 4 }] }, afterDiplomacy, [], {})).toBeNull();
  });

  it('teaches asking for payment when a city of theirs is there to give back', async () => {
    const { ctx, view } = await fixture();
    const rival = view.players.find((p) => p.team !== view.team && p.alive)!, tired = { total: 0, turns: 0, units: 0, cities: 0 };
    const known = DISCOVERY_IDS.filter((id) => id !== 'peacePayment');
    rival.gold = 90;
    const at = (over: object = {}, blocked: string | null = null, proposals: object[] = [], holder = view.me) => {
      const legal = holder === view.me ? rival.id : view.me;
      return { ...ctx, view: { ...view, diplomacy: { ...view.diplomacy, deals: true, met: [view.team, rival.team], proposals, spare_supply: {},
        actions: [{ order: { type: 'ProposeTreaty', to: rival.team, kind: 'Peace' }, effective_turn: 9, cost: 0, blocked_reason: blocked }],
        limited: { target: 1200, memory: 20, gold_percent: 0, conquests: [], wars: [{ enemy: rival.team, mine: tired, theirs: tired, joiners: [], enemy_joiners: [],
          cities: [{ city: 9, name: 'Bern', legal, holder, points: 400 }], payments: [{ payer: legal, recipient: holder, cities: [], elsewhere: {}, owed: {} }], ...over }] } } } } as unknown as typeof ctx;
    };
    const lesson = (c: typeof ctx, seen: readonly string[] = known) => discoverySuggestion(c, seen, [], {});
    // Even once Diplomacy and deals are known. The step rings their row and names the control on the table.
    expect(lesson(at())).toMatchObject({ id: 'peacePayment', steps: [{ instruction: expect.stringMatching(/then Make a deal, and set the amounts under Payment\.$/), target: { kind: 'control', name: 'rivalRow', value: String(rival.team) } }] });
    expect(lesson(at(), [])?.id, 'before lessons that can wait').toBe('peacePayment');
    // The War's last turn: no offer can be sent, but Peace can still be imposed.
    const closed = 'Peace can’t be offered on the last turn';
    expect(lesson(at({}, closed))).toBeNull();
    expect(lesson(at({ impose: true }, closed))?.why).toMatch(/^When you impose Peace/);
    // Their own offer is answered with it, whatever else is known; without this lesson to give, it is the usual answer.
    const offer = { id: 7, kind: 'Peace', from: rival.team, to: view.team, proposer: rival.id, created_turn: 99, respond_by: 102, relation_version: 0, consents: [rival.team], needs: [view.team], settlement: { cities: [], claims: [{ city: 9, legal: rival.id, holder: view.me }] } };
    const answering = at({}, null, [offer]), all = ['welcome', 'report', 'howToWin', ...DISCOVERY_IDS];
    expect(advisorSuggestion(answering, all.filter((id) => id !== 'peacePayment'), [])?.id).toBe('peacePayment');
    expect(advisorSuggestion(answering, all, [])?.id).toBe('answer:diplomacy:7');
    expect(advisorSuggestion(at({ impose: true }, closed, [offer]), all.filter((id) => id !== 'peacePayment'), [])?.id).toBe('peacePayment');
    // A choice that must be made this turn still comes first.
    const urgent = at();
    urgent.view = { ...urgent.view, actions: { ...urgent.view.actions, free_techs: { pending: 1, from: null, choices: [] } } };
    expect(advisorSuggestion(urgent, all.filter((id) => id !== 'peacePayment'), [])?.id).toBe('answer:freeTechs:');
    // Not while only they hold a city, with nothing to pay with, or with an order to them queued.
    expect(lesson(at({}, null, [], rival.id))).toBeNull();
    expect(lesson(at({}, null, [], rival.id), known.filter((id) => id !== 'deals'))?.why).toBe('Offer Peace and choose who keeps each city. You can pay to get one back.');
    const terms = { type: 'ProposeSettlement' as const, to: rival.team, cities: [] };
    expect(lesson({ ...at(), orders: [terms] })).toBeNull();
    // Nor while the game refuses that order: it still holds the place (#5077).
    expect(lesson({ ...at(), orders: [terms], errors: [{ index: 0, message: 'Refused' }] })).toBeNull();
    // With an empty treasury and no resource to give, it can still promise Gold each turn. The Inca use no Gold.
    rival.gold = 0;
    expect(lesson(at())?.id).toBe('peacePayment');
    rival.faction = 'Inca';
    expect(lesson(at())).toBeNull();
    expect(discoveriesUsed([terms])).not.toContain('peacePayment');
    expect(discoveriesUsed([{ ...terms, concession: { payer: rival.id, recipient: view.me, gold: 10 } }])).toContain('peacePayment');
  });

  it('passes over what the two open sections of the side panel don’t have', async () => {
    const { ctx, view } = await fixture();
    view.turn = 10; view.research.era = 0;
    const rival = view.players.find((p) => p.team !== view.team && p.alive)!;
    view.diplomacy.met = [view.team, rival.team];
    const all = ['Overview', 'Cities', 'Army', 'Trade', 'Diplomacy'] as const, rest = DISCOVERY_IDS.filter((id) => id !== 'diplomacy');
    const said = (sections: AdvisorContext['sections'], known: readonly string[] = [...seen, ...rest]) => advisorSuggestion({ ...ctx, sections }, known, [])?.id;
    expect(said(undefined)).toBe('diplomacy');
    expect(said(all)).toBe('diplomacy');
    expect(said(['Diplomacy', 'Trade'])).toBe('diplomacy');
    expect(said(['Cities', 'Army'])).not.toBe('diplomacy');
    // How to win points at the missions, in the Overview.
    const early = ['welcome', 'report', ...DISCOVERY_IDS];
    expect(said(all, early)).toBe('howToWin');
    expect(said(['Cities', 'Army'], early)).not.toBe('howToWin');
    expect(said(['Diplomacy', 'Trade'], early)).not.toBe('howToWin');
  });

  it('teaches Quick Trade comparison after deals when at least two met AI rivals have unblocked treaty offers', async () => {
    const { ctx, view } = await fixture();
    view.turn = 10; view.research.era = 0;
    const rivals = view.players.filter((p) => p.team !== view.team && p.alive);
    const [r1, r2] = rivals;
    view.diplomacy.deals = true;
    view.diplomacy.met = [view.team, r1.team, r2.team];
    view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: r1.team, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
      { order: { type: 'ProposeTreaty', to: r2.team, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
    ];
    const afterDeals = [...seen, 'diplomacy', 'deals'];

    // Fires once diplomacy and deals are learned and quote support is available.
    const panel = () => discoverySuggestion({ ...ctx, sections: ['Diplomacy', 'Trade'], canSuggestDeal: true }, afterDeals, [], {});
    const mine = view.players.find((p) => p.id === view.me)!, people = mine.faction;
    view.market = [{ kind: 'Iron', q: 0, can_sell: 0, blocked: 'You need Iron Working to trade Iron.' }] as never;
    expect(panel()?.id).not.toBe('quickTrade');
    view.market = [{ kind: 'Iron', q: 0, can_sell: 0 }] as never;
    mine.faction = 'Inca';
    expect(panel()?.id).not.toBe('quickTrade');
    mine.faction = people;
    expect(panel()).toMatchObject({ id: 'quickTrade', title: 'Compare prices in Trade', steps: [{ target: { kind: 'control', name: 'panelTrade' } }] });
    // While it is closed, the way there is through Diplomacy. Nothing names the old window's tabs.
    const closed = (touch: boolean) => discoverySuggestion({ ...ctx, touch, canSuggestDeal: true }, afterDeals, [], {})!;
    for (const touch of [false, true]) {
      expect(closed(touch)).toMatchObject({ id: 'quickTrade', title: 'Compare prices in Trade', why: panel()!.why, steps: [{ target: { kind: 'control', name: 'diplomacy' } }] });
      expect(closed(touch).steps[0].instruction).toBe(`Open Rivals in the leader ribbon, ${touch ? 'tap' : 'click'} Diplomacy, then open Trade and choose a material.`);
    }
    view.market = [{ kind: 'Iron', q: 0, can_sell: 0, blocked: 'You need Iron Working to trade Iron.' }] as never;
    expect(discoverySuggestion({ ...ctx, canSuggestDeal: true }, afterDeals, [], {})?.id).not.toBe('quickTrade');
    view.market = [{ kind: 'Iron', q: 0, can_sell: 0 }] as never;
    expect(closed(false).id).toBe('quickTrade');

    // Guard: requires quote support and deals enabled.
    expect(discoverySuggestion({ ...ctx, canSuggestDeal: false }, afterDeals, [], {})?.id).not.toBe('quickTrade');
    view.diplomacy.deals = false;
    expect(discoverySuggestion({ ...ctx, canSuggestDeal: true }, afterDeals, [], {})?.id).not.toBe('quickTrade');
    view.diplomacy.deals = true;

    // Guard: requires at least two met living AI rivals with unblocked treaty offers.
    const oneHumanView = {
      ...view,
      players: view.players.map((p) => (p.team === r2.team ? { ...p, is_human: true } : p)),
    };
    expect(discoverySuggestion({ ...ctx, view: oneHumanView, canSuggestDeal: true }, afterDeals, [], {})?.id).not.toBe('quickTrade');

    view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: r1.team, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
      { order: { type: 'ProposeTreaty', to: r2.team, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: 'Already open' },
    ];
    expect(discoverySuggestion({ ...ctx, canSuggestDeal: true }, afterDeals, [], {})?.id).not.toBe('quickTrade');
    view.diplomacy.actions = [
      { order: { type: 'ProposeTreaty', to: r1.team, kind: 'OpenBorders' }, effective_turn: 11, cost: 0, blocked_reason: null },
      { order: { type: 'ProposeTreaty', to: r2.team, kind: 'Alliance' }, effective_turn: 11, cost: 0, blocked_reason: null },
    ];

    // Priority: mandatory decisions still override quickTrade discovery.
    const previousActions = view.actions;
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion({ ...ctx, canSuggestDeal: true }, afterDeals, [])?.id).toBe('answer:freeTechs:');
    view.actions = previousActions;

    // Suppression: seen or skipped prevents re-firing.
    expect(discoverySuggestion({ ...ctx, canSuggestDeal: true }, [...afterDeals, 'quickTrade'], [], {})?.id).not.toBe('quickTrade');
    expect(discoverySuggestion({ ...ctx, canSuggestDeal: true }, afterDeals, ['quickTrade'], {})?.id).not.toBe('quickTrade');
  });

  it('teaches Egypt Nile Grow for a peaceful building Pop 1-2 city, and guards faction, attack, tomb, and learned state', async () => {
    const { ctx, view, city } = await fixture();
    view.turn = 5; view.research.era = 0;
    const me = view.players.find((p) => p.id === view.me)!;
    city.population = 2;
    const d = city.detail!;
    d.producing = { kind: 'Building', building: 'Granary' };
    d.turns_to_grow = null;
    d.yields = { ...d.yields, total: { ...d.yields.total, food: 4 } }; // 4 - 2*2 = 0 net food while building
    const growYields = { ...d.yields, total: { ...d.yields.total, food: 7 } };
    d.options.push({ ...d.options[0], item: { kind: 'Project', project: 'Grow' }, turns: 0, resource_blocker: null, yields: growYields });

    // Non-Egypt faction never gets egyptGrow.
    me.faction = 'Athens';
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');

    // Egypt gets egyptGrow at step 0 unselected, step 1 when the city is selected.
    me.faction = 'Egypt';
    const unselected = discoverySuggestion(ctx, seen, [], {});
    expect(unselected).toMatchObject({
      id: 'egyptGrow',
      current: 0,
      acknowledge: true,
      steps: [
        { target: { kind: 'tile', hex: city.pos } },
        { target: { kind: 'control', name: 'egyptGrow' } },
      ],
    });
    expect(unselected!.why).toBe("An Egyptian city puts its surplus Food into what it builds. Switch it to Grow when you want more population and tiles.");
    expect(discoverySuggestion({ ...ctx, selection: { kind: 'city', id: city.id } }, seen, [], {})).toMatchObject({
      id: 'egyptGrow',
      current: 1,
    });

    d.colony = true;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');
    d.colony = false;
    // Guards: turn < 4, Pop > 2, already growing / running Grow, under attack, or Royal Tomb working.
    view.turn = 3;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');
    view.turn = 5;
    city.population = 3;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');
    city.population = 2;
    d.producing = { kind: 'Project', project: 'Grow' };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');
    d.producing = { kind: 'Building', building: 'Granary' };
    d.attacked_last_turn = true;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');
    d.attacked_last_turn = false;
    d.walls_blocked = true;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');
    d.walls_blocked = false;
    view.actions = { ...view.actions, tomb: { working: true, turns: 1, target: 15, site: city.id, tomb: null, blocker: null } };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('egyptGrow');
    view.actions = { ...view.actions, tomb: { working: false, turns: 1, target: 15, site: city.id, tomb: null, blocker: null } };
    // Ordered this turn, the tomb takes the Food at the turn's end.
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'Action', action: { action: 'Tomb', build: true } }] }, seen, [], {})?.id).not.toBe('egyptGrow');

    view.actions = { ...view.actions, tomb: undefined };
    // Priority: mandatory decisions still override egyptGrow.
    const previousActions = view.actions;
    view.actions = { ...view.actions, free_techs: { pending: 1, from: null, choices: [] } };
    expect(advisorSuggestion(ctx, seen, [])?.id).toBe('answer:freeTechs:');
    view.actions = previousActions;

    // Learned / dismissed / Grow order suppression.
    expect(discoverySuggestion(ctx, [...seen, 'egyptGrow'], [], {})?.id).not.toBe('egyptGrow');
    expect(discoverySuggestion(ctx, seen, ['egyptGrow'], {})?.id).not.toBe('egyptGrow');
    expect(discoveriesUsed([{ type: 'SetProduction', city: city.id, item: { kind: 'Project', project: 'Grow' } }])).toContain('egyptGrow');
    expect(discoveriesUsed([{ type: 'SetProductionQueue', city: city.id, queue: [{ kind: 'Project', project: 'Grow' }] }])).toContain('egyptGrow');
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'SetProduction', city: city.id, item: { kind: 'Project', project: 'Grow' } }] }, seen, [], {})).toBeNull();
  });

  it('teaches Harrying for a selected horse-mounted unit with a reachable hostile target, and excludes armour and unreachable foes', async () => {
    const { ctx, view, scout } = await fixture();
    view.turn = 12; view.research.era = 1;
    // Place our Horseman on a clear land tile with a visible, reachable hostile Archer adjacent to it.
    const horse = scout;
    horse.kind = 'Horseman'; horse.max_moves = 3; horse.moves_left = 3; horse.military = true;
    const neighborPos = neighbors(horse.pos).find((h) => tileIndex(h, view.width, view.height) >= 0)!;
    const neighborIdx = tileIndex(neighborPos, view.width, view.height);
    view.tiles[neighborIdx] = { ...view.tiles[neighborIdx], explored: true, visible: true, terrain: 'Plains', owner: null };
    view.cities = view.cities.filter((c) => !(c.pos.q === neighborPos.q && c.pos.r === neighborPos.r));
    const rival = view.players.find((p) => p.team !== view.team)!;
    const foe = { ...horse, id: 999, owner: rival.id, kind: 'Archer' as const, pos: neighborPos, hp: 100, max_moves: 2, moves_left: 2 };
    view.units.push(foe);
    const makeRelation = (state: 'War' | 'Peace') => ({
      a: view.team,
      b: rival.team,
      state,
      effective_turn: 10,
      guarantee_until: 0,
      version: 1,
      war_id: state === 'War' ? 1 : null,
      declarers: state === 'War' ? [view.team] : [],
    });
    view.diplomacy = {
      ...(view.diplomacy ?? { met: [], relations: [], proposals: [], actions: [], deals: false }),
      met: [rival.team],
      relations: [makeRelation('War')],
    };

    ctx.selection = { kind: 'unit', id: horse.id };
    const advice = discoverySuggestion(ctx, seen, [], {});
    expect(advice).toMatchObject({
      id: 'harrying',
      current: 0,
      acknowledge: true,
      steps: [{ target: { kind: 'tile', hex: foe.pos } }],
    });
    expect(advice!.why.split(/\s+/).length).toBeLessThanOrEqual(25);
    expect(advice!.steps[0].instruction).toContain('Right-click the Archer to charge.');

    // A charge hits the escort. A civilian cannot make a Spearman a safe target (#5105).
    const settler = { ...foe, id: 997, kind: 'Settler' as const, military: false };
    const troops = view.units;
    view.units = [settler, ...troops];
    expect(discoverySuggestion(ctx, seen, [], {})?.steps[0].instruction).toContain('Right-click the Archer to charge.');
    view.units = troops.map((u) => u === foe ? settler : u);
    expect(discoverySuggestion(ctx, seen, [], {})?.steps[0].instruction).toContain('Right-click the Settler to charge.');
    view.units.push({ ...foe, kind: 'Spearman' });
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('harrying');
    view.units = troops;

    // Mongol Keshig (Knight) also triggers Harrying.
    horse.kind = 'Knight';
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('harrying');

    // Early Tank, Tank, and foot infantry never trigger Harrying.
    for (const kind of ['EarlyTank', 'Tank', 'Spearman'] as const) {
      horse.kind = kind;
      expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('harrying');
    }
    horse.kind = 'Horseman';

    // Unreachable target (out of movement range) does not trigger Harrying.
    const farIdx = view.tiles.findIndex((_, idx) => distance(horse.pos, hexAt(idx, view.width)) >= 8);
    view.tiles[farIdx] = { ...view.tiles[farIdx], explored: true, visible: true, terrain: 'Plains', owner: null };
    foe.pos = hexAt(farIdx, view.width);
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('harrying');
    foe.pos = neighborPos;

    // Peaceful rival is not a hostile charge target.
    view.diplomacy.relations = [makeRelation('Peace')];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('harrying');
    view.diplomacy.relations = [makeRelation('War')];

    // A charge onto a city tile attacks the city, even at 0 health, so a garrison is never the target (#4642).
    const cities = view.cities;
    for (const hp of [100, 0]) {
      view.cities = [...cities, { ...cities[0], id: 998, owner: rival.id, pos: neighborPos, hp, visible: true }];
      expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('harrying');
    }
    view.cities = cities;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('harrying');

    // Melee-line targets (anti-mounted bonus) and unfavourable forecasts never trigger Harrying (#1542).
    (foe as { kind: string }).kind = 'Spearman';
    foe.fortify = 2;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('harrying');
    (foe as { kind: string }).kind = 'Archer';
    foe.fortify = 0;
    const losing = () => ({ expected_damage_to_attacker: 41, expected_damage_to_defender: 22 }) as unknown as import('../types').BattleForecast;
    expect(discoverySuggestion({ ...ctx, forecast: losing }, seen, [], {})?.id).not.toBe('harrying');
    const winning = () => ({ expected_damage_to_attacker: 18, expected_damage_to_defender: 45 }) as unknown as import('../types').BattleForecast;
    expect(discoverySuggestion({ ...ctx, forecast: winning }, seen, [], {})?.id).toBe('harrying');

    // Occupation-locked, already ordered, seen, or skipped suppresses Harrying.
    horse.occupation_lock = rival.id;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('harrying');
    horse.occupation_lock = null;
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'MoveUnit', unit: horse.id, to: foe.pos }] }, seen, [], {})).toBeNull();
    expect(discoverySuggestion(ctx, [...seen, 'harrying'], [], {})?.id).not.toBe('harrying');
    expect(discoverySuggestion(ctx, seen, ['harrying'], {})?.id).not.toBe('harrying');
  });

  it('teaches waypoints to a mouse player at a crowded front, and counts a waypoint route as using it', async () => {
    const { ctx, view, scout } = await fixture();
    view.turn = 12; view.research.era = 1;
    const unit = scout;
    unit.kind = 'Spearman'; unit.max_moves = 2; unit.moves_left = 2; unit.military = true;
    const [besideA, besideB] = neighbors(unit.pos).filter((h) => tileIndex(h, view.width, view.height) >= 0);
    for (const h of [besideA, besideB]) {
      const i = tileIndex(h, view.width, view.height);
      view.tiles[i] = { ...view.tiles[i], explored: true, visible: true, terrain: 'Plains', owner: null };
    }
    view.cities = view.cities.filter((c) => !hexEq(c.pos, besideA) && !hexEq(c.pos, besideB));
    const rival = view.players.find((p) => p.team !== view.team)!;
    view.units.push({ ...unit, id: 998, pos: besideA });
    view.units.push({ ...unit, id: 999, owner: rival.id, kind: 'Archer', pos: besideB });
    view.diplomacy = {
      ...(view.diplomacy ?? { met: [], relations: [], proposals: [], actions: [], deals: false }),
      met: [rival.team],
      relations: [{ a: view.team, b: rival.team, state: 'War', effective_turn: 10, guarantee_until: 0, version: 1, war_id: 1, declarers: [view.team] }],
    };
    ctx.selection = { kind: 'unit', id: unit.id };
    expect(discoverySuggestion(ctx, seen, [], {})).toMatchObject({ id: 'waypoints', acknowledge: true, steps: [{ target: null }] });
    expect(discoverySuggestion({ ...ctx, touch: true }, seen, [], {})?.id).not.toBe('waypoints');
    expect(discoverySuggestion(ctx, [...seen, 'waypoints'], [], {})?.id).not.toBe('waypoints');
    expect(discoveriesUsed([{ type: 'MoveUnitPath', unit: unit.id, to: besideA, path: [besideA], stop_on_block: true }])).toContain('waypoints');
    expect(discoveriesUsed([{ type: 'MoveUnitPath', unit: unit.id, to: besideA, path: [besideA] }])).not.toContain('waypoints');
  });

  it('a ranged unit in its city at the front learns Auto-fire before waypoints', async () => {
    const { ctx, view, scout } = await fixture();
    view.turn = 12; view.research.era = 1;
    const unit = scout;
    const city = view.cities.find((c) => c.owner === view.me)!;
    unit.kind = 'Archer'; unit.max_moves = 2; unit.moves_left = 2; unit.military = true; unit.ranged = 2; unit.pos = city.pos;
    const [besideA, besideB] = neighbors(unit.pos).filter((h) => tileIndex(h, view.width, view.height) >= 0);
    for (const h of [besideA, besideB]) {
      const i = tileIndex(h, view.width, view.height);
      view.tiles[i] = { ...view.tiles[i], explored: true, visible: true, terrain: 'Plains', owner: null };
    }
    const rival = view.players.find((p) => p.team !== view.team)!;
    view.units.push({ ...unit, id: 998, kind: 'Spearman', ranged: 0, pos: besideA });
    view.units.push({ ...unit, id: 999, owner: rival.id, pos: besideB });
    view.diplomacy = {
      ...(view.diplomacy ?? { met: [], relations: [], proposals: [], actions: [], deals: false }),
      met: [rival.team],
      relations: [{ a: view.team, b: rival.team, state: 'War', effective_turn: 10, guarantee_until: 0, version: 1, war_id: 1, declarers: [view.team] }],
    };
    ctx.selection = { kind: 'unit', id: unit.id };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('autoFire');
    expect(discoverySuggestion(ctx, [...seen, 'autoFire'], [], {})?.id).toBe('waypoints');
  });

  it('teaches veteran promotions when an own unit first qualifies, and suppresses once used, ordered, seen or skipped', async () => {
    const { ctx, scout } = await fixture();
    const unit = scout;
    unit.kind = 'Spearman';
    unit.military = true;
    unit.xp = 15;
    unit.promotion_choices = ['Bulwark', 'Shock'];

    // Unselected: step 0 selects the unit tile, step 1 targets the inline promotion picker.
    const unselected = discoverySuggestion(ctx, seen, [], {});
    expect(unselected?.id).toBe('promotion');
    expect(unselected?.current).toBe(0);
    expect(unselected?.why).toContain('free action');
    expect(unselected?.steps[0].target).toEqual({ kind: 'tile', hex: unit.pos });
    expect(unselected?.steps[1].target).toEqual({ kind: 'control', name: 'promote' });

    // Selected: advances directly to step 1 targeting the promotion picker.
    const selected = discoverySuggestion({ ...ctx, selection: { kind: 'unit', id: unit.id } }, seen, [], {});
    expect(selected?.id).toBe('promotion');
    expect(selected?.current).toBe(1);

    expect(pastRefused(ctx, { type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' })).not.toBe('promotion');

    // Queuing PromoteUnit counts as using the feature and suppresses the lesson.
    expect(discoveriesUsed([{ type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' }])).toContain('promotion');
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'PromoteUnit', unit: unit.id, perk: 'Bulwark' }] }, seen, [], {})).toBeNull();

    // A normal unit order (like SkipUnit) does NOT suppress promotion because promoting is a free action.
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'SkipUnit', unit: unit.id }] }, seen, [], {})?.id).toBe('promotion');

    // Seen or skipped suppresses the lesson.
    expect(discoverySuggestion(ctx, [...seen, 'promotion'], [], {})?.id).not.toBe('promotion');
    expect(discoverySuggestion(ctx, seen, ['promotion'], {})?.id).not.toBe('promotion');

    // Without promotion_choices, the lesson does not fire.
    unit.promotion_choices = null;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('promotion');
  });

  it('teaches naming only for an unnamed level-3+ veteran not being promoted, and suppresses once used, ordered, seen or skipped', async () => {
    const { ctx, scout } = await fixture();
    const unit = scout;
    unit.kind = 'Spearman';
    unit.military = true;
    unit.level = 3;
    unit.name = null;
    unit.promotions = ['Bulwark', 'HoldTheLine'];

    // Unselected: does not nag while nothing is selected.
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('renameVeteran');

    // Selected unnamed level-3 veteran (its popup was put off): rings the card's Name unit control.
    const selectedCtx = { ...ctx, selection: { kind: 'unit' as const, id: unit.id } };
    const tip = discoverySuggestion(selectedCtx, seen, [], {});
    expect(tip?.id).toBe('renameVeteran');
    expect(tip?.current).toBe(0);
    expect(tip?.why).toContain('third perk');
    expect(tip?.why).toContain('free');
    expect(tip?.steps[0].instruction).toContain('Name unit');
    expect(tip?.steps[0].target).toEqual({ kind: 'control', name: 'renameVeteran' });

    // Promoting it this turn (the popup offered the name) or queuing RenameUnit suppresses the lesson.
    expect(discoverySuggestion({ ...selectedCtx, orders: [{ type: 'PromoteUnit', unit: unit.id, perk: 'Stalwart' }] }, seen, [], {})?.id).not.toBe('renameVeteran');
    expect(discoveriesUsed([{ type: 'RenameUnit', unit: unit.id, name: 'Iron Guard' }])).toContain('renameVeteran');
    expect(discoverySuggestion({ ...selectedCtx, orders: [{ type: 'RenameUnit', unit: unit.id, name: 'Iron Guard' }] }, seen, [], {})?.id).not.toBe('renameVeteran');

    // Seen or skipped suppresses the lesson.
    expect(discoverySuggestion(selectedCtx, [...seen, 'renameVeteran'], [], {})?.id).not.toBe('renameVeteran');
    expect(discoverySuggestion(selectedCtx, seen, ['renameVeteran'], {})?.id).not.toBe('renameVeteran');

    // Already named (through the popup): nothing to teach.
    unit.name = '1st Legio';
    expect(discoverySuggestion(selectedCtx, seen, [], {})?.id).not.toBe('renameVeteran');
    unit.name = null;

    // Below level 3, the lesson does not fire.
    unit.level = 2;
    unit.name = null;
    expect(discoverySuggestion(selectedCtx, seen, [], {})?.id).not.toBe('renameVeteran');
  });

  it('waits for the opening Scout’s own move before offering the river lesson', async () => {
    const { ctx, view, scout } = await fixture();
    view.turn = 1;
    scout.military = true;
    const at = tileIndex(scout.pos, view.width, view.height);
    view.tiles[at] = { ...view.tiles[at], explored: true, terrain: 'Plains', river: 1, landmark: null };
    ctx.selection = { kind: 'unit', id: scout.id };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('rivers');
    ctx.orders = [{ type: 'SkipUnit', unit: scout.id }];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('rivers');
    const to = neighbors(scout.pos)[0];
    ctx.orders = [{ type: 'MoveUnit', unit: scout.id + 1, to }];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('rivers');
    ctx.orders = [{ type: 'MoveUnit', unit: scout.id, to }];
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('rivers');
    expect(advisorSuggestion({ ...ctx, errors: [{ index: 0, message: 'The move is blocked.' }] }, seen, [])?.id).not.toBe('rivers');
    ctx.orders = [];
    view.turn = 2;
    expect(discoverySuggestion(ctx, seen, [], {})?.id).toBe('rivers');
  });

  it('teaches river Food, crossing cost, road bridges and melee penalty for a Settler near a river or a military unit on one', async () => {
    const { ctx, view, scout } = await fixture();
    // Clear any pre-existing rivers so the test controls river placement deterministically.
    for (const t of view.tiles) t.river = 0;
    const settler = scout;
    settler.kind = 'Settler';
    settler.military = false;
    ctx.selection = { kind: 'unit', id: settler.id };
    expect(discoverySuggestion(ctx, seen, [], {})?.id).not.toBe('rivers');

    // Place a river edge on a passable explored tile adjacent to the Settler.
    const riverHex = neighbors(settler.pos).find((h) => tileIndex(h, view.width, view.height) >= 0)!;
    const ri = tileIndex(riverHex, view.width, view.height);
    view.tiles[ri] = { ...view.tiles[ri], explored: true, visible: true, terrain: 'Plains', river: 1, landmark: null };

    const settleLesson = discoverySuggestion(ctx, seen, [], {});
    expect(settleLesson?.id).toBe('rivers');
    expect(settleLesson?.why).toContain('+1 Food');
    expect(settleLesson?.why).toContain('+2 for a city');
    expect(settleLesson?.why).toContain('+1 move');
    expect(settleLesson?.why).toContain('roads on both sides');
    expect(settleLesson?.why).toContain('melee');
    expect(settleLesson?.steps[0].instruction).toBe('Hover over the highlighted river tile to compare its settlement yields.');
    expect(settleLesson?.steps[0].instruction).not.toContain('crossing rules');
    expect(settleLesson?.steps[0].target).toEqual({ kind: 'tile', hex: riverHex });
    expect(discoverySuggestion({ ...ctx, touch: true }, seen, [], {})?.steps[0].instruction).toBe('Tap the highlighted river tile to compare its settlement yields.');

    // Seen or skipped suppresses the lesson.
    expect(discoverySuggestion(ctx, [...seen, 'rivers'], [], {})?.id).not.toBe('rivers');
    expect(discoverySuggestion(ctx, seen, ['rivers'], {})?.id).not.toBe('rivers');

    // Also fires for a selected military unit standing on a river tile, where TileCard shows crossing rules.
    settler.kind = 'Spearman';
    settler.military = true;
    settler.pos = riverHex;
    const milLesson = discoverySuggestion(ctx, seen, [], {});
    expect(milLesson?.id).toBe('rivers');
    expect(milLesson?.steps[0].instruction).toBe('Hover over the river tile to inspect its yields and crossing rules.');
    expect(milLesson?.steps[0].target).toEqual({ kind: 'tile', hex: riverHex });
    expect(discoverySuggestion({ ...ctx, touch: true }, seen, [], {})?.steps[0].instruction).toBe('Press and hold the river tile to see its yields and crossing rules.');
  });

  it('teaches what a province puts first once a governor has one', async () => {
    const { ctx, view, city } = await fixture();
    city.detail!.resistance = 0;
    city.occupation_lock = null;
    city.detail!.province = 0;
    view.provinces = { hand_run: [], provinces: [{ id: 0, name: 'Oudh', focus: 'Balanced', cities: [city.id] }], next_name: 'Bihar', replacements: [], offer: false };
    const left = seen.filter((id) => id !== 'provinceFocus');
    ctx.selection = null;
    expect(discoverySuggestion(ctx, left, [], {})).toMatchObject({ id: 'provinceFocus', title: 'Guide Oudh', current: 0,
      steps: [{ target: { kind: 'tile', hex: city.pos } }, { target: { kind: 'control', name: 'provinceFocus' } }] });
    ctx.selection = { kind: 'city', id: city.id };
    expect(discoverySuggestion(ctx, left, [], {})?.current).toBe(1);
    // A city you take over this turn has no focus buttons to point at; Undo brings the lesson back.
    ctx.orders = [{ type: 'RunByHand', city: city.id }];
    expect(discoverySuggestion(ctx, left, [], {})?.id).not.toBe('provinceFocus');
    ctx.orders = [];
    expect(discoverySuggestion(ctx, left, [], {})?.id).toBe('provinceFocus');
    // It names only what this people's governors can put first.
    const me = view.players.find((p) => p.id === view.me)!, people = me.faction;
    for (const [faction, list] of [['Rome', 'Food, Industry, Gold or Science'], ['Inca', 'Food, Industry or Science'], ['Egypt', 'Food, Gold or Science']] as const) {
      me.faction = faction;
      expect(JSON.stringify(discoverySuggestion(ctx, left, [], {}))).toContain(`Choose what comes first: ${list}.`);
    }
    me.faction = people;
    expect(discoveriesUsed([{ type: 'SetProvinceFocus', province: 0, focus: 'Industry' }])).toContain('provinceFocus');
    expect(discoverySuggestion(ctx, left, ['provinceFocus'], {})?.id).not.toBe('provinceFocus');
    // Once a province exists: a city you run may join a province.
    const later = seen.filter((id) => id !== 'joinProvince');
    view.provinces = { ...view.provinces, hand_run: [city.id], provinces: [] };
    expect(discoverySuggestion(ctx, later, [], {})?.id).not.toBe('joinProvince');
    view.provinces.free_choice = true;
    expect(discoverySuggestion(ctx, later, [], {})).toMatchObject({ id: 'joinProvince', current: 1,
      steps: [{ target: { kind: 'tile', hex: city.pos } }, { target: { kind: 'control', name: 'joinProvince' } }] });
    expect(discoveriesUsed([{ type: 'JoinProvince', city: city.id }])).toContain('joinProvince');
    expect(discoverySuggestion(ctx, later, ['joinProvince'], {})?.id).not.toBe('joinProvince');
    // Refused, the city's panel has Undo in the button's place (#5077).
    expect(discoverySuggestion({ ...ctx, orders: [{ type: 'JoinProvince', city: city.id }], errors: [{ index: 0, message: 'Refused' }] }, later, [], {})?.id).not.toBe('joinProvince');
    view.turn = 120;
  });

  it('points to Empire on the 3D map and Whole map on the 2D map after the first Printing Press reveal', async () => {
    const { ctx, view } = await fixture();
    const learned = DISCOVERY_IDS.filter((id) => id !== 'printingPressMap');
    expect(discoverySuggestion(ctx, learned, [], {})).toBeNull();
    view.map_expansion = { radius: 5, turns_to_next_ring: 5 };
    // 3D map with Empire view available -> rings Empire (key M).
    const card3d = discoverySuggestion({ ...ctx, empireAvailable: true }, learned, [], {});
    expect(card3d).toMatchObject({
      id: 'printingPressMap',
      title: 'Printing Press expands your map',
      steps: [{ key: 'M', target: { kind: 'control', name: 'empireView' } }],
    });
    expect(card3d?.steps[0]?.instruction).toContain('Empire');
    expect(card3d?.why).toContain('5 tiles');
    expect(card3d?.why).toContain('enemy units stay hidden');
    // 2D map (no Empire button) -> rings Whole map (key M).
    const card2d = discoverySuggestion({ ...ctx, empireAvailable: false }, learned, [], {});
    expect(card2d).toMatchObject({
      id: 'printingPressMap',
      steps: [{ key: 'M', target: { kind: 'control', name: 'wholeMap' } }],
    });
    expect(card2d?.steps[0]?.instruction).toContain('Whole map');
    // Side panel already open -> plain zoom-out guidance with no control ring.
    const cardOpen = discoverySuggestion({ ...ctx, empireAvailable: true, sections: ['Overview'] }, learned, [], {});
    expect(cardOpen?.steps[0]?.target).toBeNull();
    expect(discoverySuggestion({ ...ctx, empireAvailable: true }, [...learned, 'printingPressMap'], [], {})).toBeNull();
  });
});
