// @vitest-environment happy-dom
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath, URL as NodeURL } from 'node:url';
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { WasmClient } from '../wasmClient';
import { useGame } from '../store';
import { CityPanel } from './CityPanel';
import { TECHS } from '../data';
import { neighbors, tileIndex } from '../hex';
import type { Faction, Order } from '../types';
import { withoutArchive } from '../test/saveFixture';
import { coreFixture } from '../test/coreFixture';
import { wallsFixture } from '../test/wallsFixture';

const available = existsSync(fileURLToPath(new NodeURL('../wasm-pkg/legatum.js', import.meta.url)));
let makeClient: () => WasmClient;
let container: HTMLDivElement;
let root: Root;

describe.skipIf(!available)('production controls on the Rust engine', () => {
  beforeAll(async () => {
    const path = '../wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new NodeURL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeClient = () => new WasmClient(mod.Game);
  });
  beforeEach(() => {
    vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
    // A touch screen keeps the + Queue buttons these tests press.
    vi.stubGlobal('matchMedia', (query: string) => ({ matches: query.includes('coarse'), addEventListener() {}, removeEventListener() {} }));
    useGame.setState(useGame.getInitialState(), true);
    container = document.body.appendChild(document.createElement('div'));
    root = createRoot(container);
  });
  afterEach(() => {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  });

  async function renderCity(stored = 30, gold = 1_000, faction: Faction = 'India', purchased = 0, building: 'Granary' | 'Market' = 'Granary') {
    const client = makeClient();
    const setup = await client.standardSetup('42', faction, 'Byzantium', 'Ada', 'Bo');
    setup.players = setup.players.slice(0, 2);
    setup.players[1].team = 1;
    await client.newGame(setup);
    client.endTurn({});
    // Only one city exists. Change its fixture fields in the opaque save text, preserving
    // all u64 bitset words exactly (JSON.parse/stringify would round them).
    const granary = { kind: 'Building', building } as const;
    const save = withoutArchive(client.save())
      .replace(/"production_stored":\d+/, `"production_stored":${stored}`)
      .replace('"producing":null', `"producing":${JSON.stringify(granary)}`)
      .replace('"techs":["', '"techs":["Irrigation","Currency","')
      .replace(/"gold":\d+/, `"gold":${gold}`)
      .replace('"bought":null', `"bought":${purchased ? JSON.stringify({ item: granary, cost: stored, progress: purchased }) : 'null'}`);
    client.load(withoutArchive(save));
    const view = client.view(0);
    const city = view.cities.find((c) => c.owner === 0)!;
    expect(city.detail!.production_stored).toBe(stored);
    expect(view.economy.gold).toBe(gold);
    useGame.setState({ client, humans: [0], views: [view], seat: 0, orders: [[]], errors: [[]], ready: [false] });
    act(() => root.render(<CityPanel city={city} view={view} />));
    return { client, city, view };
  }

  function button(label: string) {
    return [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.getAttribute('aria-label') === label)!;
  }

  it('buys a separate Spearman and preserves the chosen building and earned progress', async () => {
    const { client, city } = await renderCity(10, 1_000, 'India', 0, 'Market');
    act(() => button('Buy Spearman for 160 Gold').click());
    const spearman = { kind: 'Unit', unit: 'Spearman' } as const;
    const orders = useGame.getState().orders[0];
    expect(orders).toEqual([{ type: 'BuyItem', city: city.id, item: spearman }]);
    expect(container.textContent).toContain('160 Gold');
    expect(container.querySelector('.purchase-status')?.textContent).toContain('to spend');
    expect(client.validate(0, orders)).toEqual([]);
    const result = client.endTurn({ 0: orders });
    expect(result.events).toContainEqual({ type: 'ItemBought', city: city.id, owner: 0, item: spearman, gold: 160 });
    expect(result.events).toContainEqual({ type: 'ProductionCompleted', city: city.id, owner: 0, item: spearman });
    const detail = client.view(0).cities.find((c) => c.id === city.id)!.detail!;
    expect(detail.producing).toEqual({ kind: 'Building', building: 'Market' });
    expect(detail.production_stored).toBeGreaterThan(10);
  });

  it('queues, reorders and removes with numbered controls and retains the saved plan', async () => {
    const { client, city } = await renderCity(10);
    act(() => button('Queue Spearman').click());
    expect(button('Build Spearman').classList.contains('pending')).toBe(true);
    expect(button('Build Spearman').textContent).toContain('Queued');
    act(() => button('Queue Scout').click());
    expect(container.querySelectorAll('[data-testid="production-queue"] li')).toHaveLength(2);
    act(() => button('Move Scout up').click());
    act(() => button('Remove Spearman from queue').click());
    const orders = useGame.getState().orders[0];
    expect(orders).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [
      { kind: 'Building', building: 'Granary' }, { kind: 'Unit', unit: 'Scout' },
    ] }]);
    expect(client.validate(0, orders)).toEqual([]);
    client.endTurn({ 0: orders });
    client.load(client.save());
    expect(client.view(0).cities.find((c) => c.id === city.id)!.detail!.production_queue).toEqual([{ kind: 'Unit', unit: 'Scout' }]);
  });

  it('never submits speculative purchase orders while rendering an online city', async () => {
    const { client, city, view } = await renderCity();
    const validate = vi.fn(() => []);
    const remote = Object.assign(Object.create(client), { kind: 'remote', validate });
    act(() => {
      useGame.setState({ client: remote });
      root.render(<CityPanel city={city} view={view} />);
    });
    expect(button('Buy Spearman for 160 Gold').disabled).toBe(false);
    expect(validate).not.toHaveBeenCalled();
    expect(useGame.getState().orders[0]).toEqual([]);
  });

  it('updates online affordability reasons after an earlier purchase reserves gold', async () => {
    const { client, city, view } = await renderCity(0, 130);
    const validate = vi.fn(() => []);
    const remote = Object.assign(Object.create(client), { kind: 'remote', validate });
    view.cities.push({ ...city, id: city.id + 1 });
    act(() => {
      useGame.setState({ client: remote, orders: [[{ type: 'BuyItem', city: city.id + 1, item: { kind: 'Unit', unit: 'Scout' } }]] });
      root.render(<CityPanel city={city} view={view} />);
    });
    const buy = button('Buy Spearman for 160 Gold');
    expect(buy.disabled).toBe(true);
    expect(container.querySelector('.purchase-status')?.textContent).toContain('to spend');
    expect(buy.getAttribute('aria-describedby')).toBe('purchase-status-' + city.id);
    expect(document.body.textContent).toContain('Costs 160 Gold. You have 10.');
    expect(validate).not.toHaveBeenCalled();
  });

  it('keeps the current stall visible when only the tail of a queue changes', async () => {
    const { city, view } = await renderCity();
    city.detail!.producing = { kind: 'Unit', unit: 'Spearman' };
    city.detail!.production_stall = { kind: 'SpawnBlocked' };
    city.detail!.turns_to_complete = null;
    act(() => root.render(<CityPanel city={city} view={view} />));
    act(() => button('Queue Scout').click());
    expect(container.textContent).toContain('Stalled');
    expect(container.textContent).toContain('no room for the new unit');
  });

  it.each([
    { stored: 30, gold: 160, faction: 'India' as const, cost: 160, disabled: false },
    { stored: 30, gold: 159, faction: 'India' as const, cost: 160, disabled: true },
    { stored: 30, gold: 140, faction: 'Switzerland' as const, cost: 140, disabled: false },
    { stored: 50, gold: 0, faction: 'India' as const, cost: 160, disabled: true },
  ])('quotes the full $cost with stored=$stored, gold=$gold, faction=$faction', async ({ stored, gold, faction, cost, disabled }) => {
    const { client } = await renderCity(stored, gold, faction);
    const buy = button(`Buy Spearman for ${cost} Gold`);
    expect(buy.disabled).toBe(disabled);
    if (!disabled) {
      act(() => buy.click());
      const orders = useGame.getState().orders[0];
      expect(client.validate(0, orders)).toEqual([]);
      expect(client.endTurn({ 0: orders }).events).toContainEqual(expect.objectContaining({ type: 'ItemBought', gold: cost }));
    } else {
      expect(container.querySelector('.purchase-status')?.textContent).toContain('to spend');
      expect(buy.getAttribute('aria-describedby')).toMatch(/^purchase-status-/);
    }
  });

  it('matches engine legality for Mill and Fertilizer Works queue moves and removes', async () => {
    const setup = wallsFixture();
    const f = setup.fixture;
    Object.assign(f.setup, { industry: true, rule_experiments: { industry: true } });
    f.players[0].techs = TECHS.slice(0, TECHS.indexOf('Industrialization') + 1);
    const rawCity = f.cities.find((c) => c.id === setup.own)!;
    Object.assign(rawCity, { population: 8, buildings: ['Granary'], producing: { kind: 'Unit', unit: 'Spearman' }, prod: 0, productionQueue: [] });
    f.resource ??= f.terrain.map(() => null);
    f.improved ??= f.terrain.map(() => 0);
    const farmTile = tileIndex(neighbors(rawCity.pos)[0]!, f.width, f.height);
    f.terrain[farmTile] = 'Grassland';
    f.owner[farmTile] = 0;
    f.tileCity[farmTile] = rawCity.id;
    f.resource[farmTile] = 'Wheat';
    f.improved[farmTile] = 1;

    const client = makeClient();
    client.load(coreFixture(f));
    const view = client.view(0);
    const city = view.cities.find((c) => c.id === setup.own)!;
    const spear = { kind: 'Unit', unit: 'Spearman' } as const;
    const mill = { kind: 'Building', building: 'Mill' } as const;
    const works = { kind: 'Building', building: 'FertilizerWorks' } as const;
    const queue = [spear, mill, works];
    expect(client.validate(0, [{ type: 'SetProductionQueue', city: city.id, queue }])).toEqual([]);
    // Confirm the engine itself rejects stranding Fertilizer Works before/without Mill.
    expect(client.validate(0, [{ type: 'SetProductionQueue', city: city.id, queue: [spear, works, mill] }]).length).toBeGreaterThan(0);
    expect(client.validate(0, [{ type: 'SetProductionQueue', city: city.id, queue: [spear, works] }]).length).toBeGreaterThan(0);
    expect(client.validate(0, [{ type: 'SetProductionQueue', city: city.id, queue: [works] }]).length).toBeGreaterThan(0);

    useGame.setState({ client, humans: [0], views: [view], seat: 0, orders: [[{ type: 'SetProductionQueue', city: city.id, queue }]], errors: [[]], ready: [false] });
    act(() => root.render(<CityPanel city={city} view={view} />));

    // Blocked moves and remove keep orders valid and explain why in place.
    for (const label of ['Move Mill down', 'Move Fertilizer Works up', 'Remove Mill from queue']) {
      expect(button(label).getAttribute('aria-disabled')).toBe('true');
      act(() => button(label).click());
      expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue }]);
      expect(container.querySelector('[data-testid="queue-edit-notice"]')?.textContent).toContain('Fertilizer Works needs Mill');
    }

    // Legal reorder (Mill before Spearman) and legal stop of Spearman stay valid in the real engine.
    act(() => button('Move Mill up').click());
    expect(client.validate(0, useGame.getState().orders[0])).toEqual([]);
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [mill, spear, works] }]);

    // Stopping Mill while Fertilizer Works stays queued is blocked; removing Fertilizer Works first unblocks it.
    const stop = container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!;
    expect(stop.getAttribute('aria-disabled')).toBe('true');
    act(() => stop.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [mill, spear, works] }]);
    act(() => button('Remove Fertilizer Works from queue').click());
    expect(client.validate(0, useGame.getState().orders[0])).toEqual([]);
    act(() => container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!.click());
    expect(client.validate(0, useGame.getState().orders[0])).toEqual([]);
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [spear] }]);
  });

  it('allows removing and stopping two stale Upgrade Walls when a city has lost its Walls', async () => {
    const spear = { kind: 'Unit', unit: 'Spearman' } as const;
    const scout = { kind: 'Unit', unit: 'Scout' } as const;
    const upWalls = { kind: 'Building', building: 'UpgradeWalls' } as const;

    // Standing queue [Spearman, Upgrade Walls, Upgrade Walls, Scout] after Walls were lost.
    const setup = wallsFixture();
    const f = setup.fixture;
    f.players[0].techs = TECHS.slice(0, TECHS.indexOf('Masonry') + 1);
    const rawCity = f.cities.find((c) => c.id === setup.own)!;
    Object.assign(rawCity, { buildings: [], wallsLevel: 0, producing: spear, prod: 0, productionQueue: [upWalls, upWalls, scout] });

    const client = makeClient();
    client.load(coreFixture(f));
    const view = client.view(0);
    const city = view.cities.find((c) => c.id === setup.own)!;
    expect(city.detail!.unavailable.some((u) => u.item.kind === 'Building' && u.item.building === 'UpgradeWalls' && u.prerequisite_building === 'Walls')).toBe(true);

    useGame.setState({ client, humans: [0], views: [view], seat: 0, orders: [[]], errors: [[]], ready: [false] });
    act(() => root.render(<CityPanel city={city} view={view} />));

    const removeButtons = () => [...container.querySelectorAll<HTMLButtonElement>('[data-testid="production-queue"] button.queue-remove')]
      .filter((b) => b.getAttribute('aria-label')?.includes('Upgrade Walls'));
    expect(removeButtons()).toHaveLength(2);
    expect(removeButtons().every((b) => b.getAttribute('aria-disabled') !== 'true')).toBe(true);

    // Removing both stale Upgrade Walls reaches a legal queue accepted by the engine.
    act(() => removeButtons()[0]!.click());
    expect(removeButtons()).toHaveLength(1);
    expect(removeButtons()[0]!.getAttribute('aria-disabled')).not.toBe('true');
    act(() => removeButtons()[0]!.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [spear, scout] }]);
    expect(client.validate(0, useGame.getState().orders[0])).toEqual([]);

    // Stopping Spearman now also succeeds and remains engine-valid.
    const stopSpear = container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!;
    expect(stopSpear.getAttribute('aria-disabled')).not.toBe('true');
    act(() => stopSpear.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: city.id, queue: [scout] }]);
    expect(client.validate(0, useGame.getState().orders[0])).toEqual([]);

    // Standing queue [Upgrade Walls, Upgrade Walls, Scout] where Upgrade Walls is at index 0: Stop and Remove both work.
    const setupHead = wallsFixture();
    const fHead = setupHead.fixture;
    fHead.players[0].techs = TECHS.slice(0, TECHS.indexOf('Masonry') + 1);
    Object.assign(fHead.cities.find((c) => c.id === setupHead.own)!, {
      buildings: [], wallsLevel: 0, producing: upWalls, prod: 0, productionQueue: [upWalls, scout],
    });
    const clientHead = makeClient();
    clientHead.load(coreFixture(fHead));
    const viewHead = clientHead.view(0);
    const cityHead = viewHead.cities.find((c) => c.id === setupHead.own)!;
    useGame.setState({ client: clientHead, humans: [0], views: [viewHead], seat: 0, orders: [[]], errors: [[]], ready: [false] });
    act(() => root.render(<CityPanel city={cityHead} view={viewHead} />));

    const stopHead = container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!;
    expect(stopHead.getAttribute('aria-disabled')).not.toBe('true');
    expect(removeButtons()).toHaveLength(1);
    expect(removeButtons()[0]!.getAttribute('aria-disabled')).not.toBe('true');
    act(() => stopHead.click());
    act(() => removeButtons()[0]!.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: cityHead.id, queue: [scout] }]);
    expect(clientHead.validate(0, useGame.getState().orders[0])).toEqual([]);
  });

  it('allows removing and stopping two Tanks when a city has no Factory', async () => {
    const spear = { kind: 'Unit', unit: 'Spearman' } as const;
    const scout = { kind: 'Unit', unit: 'Scout' } as const;
    const tank = { kind: 'Unit', unit: 'Tank' } as const;
    const tankTechs = TECHS.slice(0, TECHS.indexOf('ArmouredWarfare') + 1);

    // Case 1: no Factory in the city, queue [Tank, Tank, Scout].
    const setupNoFac = wallsFixture();
    const fNoFac = setupNoFac.fixture;
    Object.assign(fNoFac.setup, { industry: true, rule_experiments: { industry: true } });
    fNoFac.players[0].techs = tankTechs;
    Object.assign(fNoFac.cities.find((c) => c.id === setupNoFac.own)!, {
      population: 8, buildings: ['Granary', 'Workshop', 'Forge'], producing: tank, prod: 0, productionQueue: [tank, scout],
    });
    const clientNoFac = makeClient();
    clientNoFac.load(coreFixture(fNoFac));
    const viewNoFac = clientNoFac.view(0);
    const cityNoFac = viewNoFac.cities.find((c) => c.id === setupNoFac.own)!;
    expect(cityNoFac.detail!.unavailable.some((u) => u.item.kind === 'Unit' && u.item.unit === 'Tank' && u.reason === 'Needs a working Factory')).toBe(true);

    useGame.setState({ client: clientNoFac, humans: [0], views: [viewNoFac], seat: 0, orders: [[]], errors: [[]], ready: [false] });
    act(() => root.render(<CityPanel city={cityNoFac} view={viewNoFac} />));

    const stopTank = container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!;
    const removeTank = button('Remove Tank from queue');
    expect(stopTank.getAttribute('aria-disabled')).not.toBe('true');
    expect(removeTank.getAttribute('aria-disabled')).not.toBe('true');
    act(() => removeTank.click());
    act(() => container.querySelector<HTMLButtonElement>('[data-testid="production-stop"]')!.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: cityNoFac.id, queue: [scout] }]);
    expect(clientNoFac.validate(0, useGame.getState().orders[0])).toEqual([]);

    // Case 2: a Spearman under way there, queue [Tank, Tank, Scout].
    const setupBusy = wallsFixture();
    const fBusy = setupBusy.fixture;
    Object.assign(fBusy.setup, { industry: true, rule_experiments: { industry: true } });
    fBusy.players[0].techs = tankTechs;
    Object.assign(fBusy.cities.find((c) => c.id === setupBusy.own)!, {
      population: 8, buildings: ['Granary', 'Workshop', 'Forge'], producing: spear, prod: 0, productionQueue: [tank, tank, scout],
    });
    const clientBusy = makeClient();
    clientBusy.load(coreFixture(fBusy));
    const viewBusy = clientBusy.view(0);
    const cityBusy = viewBusy.cities.find((c) => c.id === setupBusy.own)!;
    expect(cityBusy.detail!.producing).toEqual(spear);
    expect(cityBusy.detail!.production_queue).toEqual([tank, tank, scout]);
    expect(cityBusy.detail!.unavailable.some((u) => u.item.kind === 'Unit' && u.item.unit === 'Tank' && u.reason === 'Needs a working Factory')).toBe(true);

    useGame.setState({ client: clientBusy, humans: [0], views: [viewBusy], seat: 0, orders: [[]], errors: [[]], ready: [false] });
    act(() => root.render(<CityPanel city={cityBusy} view={viewBusy} />));

    // Moving Tank up says what the city needs.
    const moveUp = button('Move Tank up');
    expect(moveUp.getAttribute('aria-disabled')).toBe('true');
    act(() => moveUp.click());
    expect(container.querySelector('[data-testid="queue-edit-notice"]')?.textContent).toBe('Tank needs Factory first.');

    // Both Remove Tank buttons stay enabled and reach a legal queue accepted by the engine.
    const tankRemoves = () => [...container.querySelectorAll<HTMLButtonElement>('button[aria-label="Remove Tank from queue"]')];
    expect(tankRemoves()).toHaveLength(2);
    expect(tankRemoves().every((b) => b.getAttribute('aria-disabled') !== 'true')).toBe(true);
    act(() => tankRemoves()[0]!.click());
    expect(tankRemoves()).toHaveLength(1);
    act(() => tankRemoves()[0]!.click());
    expect(useGame.getState().orders[0]).toEqual([{ type: 'SetProductionQueue', city: cityBusy.id, queue: [spear, scout] }]);
    expect(clientBusy.validate(0, useGame.getState().orders[0])).toEqual([]);
  });

  it('a unit bought with the last Iron leaves none for the same unit in the queue, while a bought Forge needs no more (#5098)', () => {
    const pikeman = { kind: 'Unit', unit: 'Pikeman' } as const, forge = { kind: 'Building', building: 'Forge' } as const, scout = { kind: 'Unit', unit: 'Scout' } as const;
    for (const [item, name, moves] of [[pikeman, 'Pikeman', false], [forge, 'Forge', true]] as const) {
      const { fixture, own } = wallsFixture(), me = fixture.players[0]!;
      Object.assign(me, { techs: [...TECHS], gold: 20_000, stock: { Iron: 10 } });
      Object.assign(fixture.cities.find((c) => c.id === own)!, { population: 8, buildings: ['Granary', 'Workshop'], producing: null, prod: 0, productionQueue: [scout, item] });
      const client = makeClient();
      client.load(coreFixture(fixture));
      const view = client.view(0), city = view.cities.find((c) => c.id === own)!, buy = { type: 'BuyItem', city: own, item } as const;
      expect(client.validate(0, [buy])).toEqual([]);
      const show = (errors: { index: number; message: string }[]) => {
        act(() => useGame.setState({ client, humans: [0], views: [view], seat: 0, orders: [[buy]], errors: [errors], ready: [false] }));
        act(() => root.render(<CityPanel city={city} view={view} />));
        return button(`Move ${name} up`);
      };
      // The engine takes the new order of the queue exactly when the button does.
      const moved: Order = { type: 'SetProductionQueue', city: own, queue: [item, scout] };
      expect(client.validate(0, [moved, buy]).length === 0).toBe(moves);
      expect(show([]).getAttribute('aria-disabled')).toBe(moves ? null : 'true');
      act(() => button(`Move ${name} up`).click());
      expect(useGame.getState().orders[0]).toEqual(moves ? [moved, buy] : [buy]);
      if (!moves) expect(container.querySelector('[data-testid="queue-edit-notice"]')!.textContent).toMatch(/^Pikeman can’t start yet: needs 10 Iron/);
    }
  });
});
