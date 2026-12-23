import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath, URL as NodeURL } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { projectedPopulationForRaze, projectedRazeLostAircraft, razeLosses } from './razeLosses';
import type { Order, PlayerView } from './types';
import { WasmClient } from './wasmClient';

const available = existsSync(fileURLToPath(new NodeURL('./wasm-pkg/legatum.js', import.meta.url)));
let makeClient: () => WasmClient;

describe.skipIf(!available)('razeLosses aircraft evacuation projection (WASM)', () => {
  beforeAll(async () => {
    const path = './wasm-pkg/legatum.js';
    const mod = await import(/* @vite-ignore */ path);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new NodeURL('./wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeClient = () => new WasmClient(mod.Game);
  });

  async function makeBaseView(): Promise<PlayerView> {
    const client = makeClient();
    const setup = await client.standardSetup('42', 'Germany', 'Rome', 'Ada', 'Bo');
    setup.players = setup.players.slice(0, 2);
    setup.players[1].team = 1;
    await client.newGame(setup);
    client.endTurn({});
    const view = structuredClone(client.view(0));
    const home = view.cities.find((c) => c.owner === 0)!;
    const captured = structuredClone(home);
    captured.id = home.id + 100;
    captured.name = 'Captured';
    captured.detail = { ...captured.detail!, captured: true, raze_blocker: undefined };
    view.cities = [home, captured];
    return view;
  }

  it('reports 0 lost for valid evacuation, 1 lost when destination hangar is full, and 1 lost on competing departures', async () => {
    const view = await makeBaseView();
    const [home, captured] = view.cities;

    // (a) Successful evacuation to a destination with hangar room -> 0 aircraft lost.
    view.aircraft = [{ id: 50, owner: 0, kind: 'JetBomber', city: captured.id, hp: 100 }];
    const rebaseOne: Order[] = [{ type: 'Rebase', plane: 50, to: home.id }];
    expect(projectedRazeLostAircraft(view, captured.id, rebaseOne)).toEqual([]);
    expect(razeLosses(view, captured, rebaseOne).aircraft).toBe(0);

    // (b) Failed evacuation to a full destination city (2 aircraft already in home) -> aircraft reported as lost!
    view.aircraft = [
      { id: 10, owner: 0, kind: 'Fighter', city: home.id, hp: 100 },
      { id: 11, owner: 0, kind: 'Bomber', city: home.id, hp: 100 },
      { id: 50, owner: 0, kind: 'JetBomber', city: captured.id, hp: 100 },
    ];
    expect(projectedRazeLostAircraft(view, captured.id, rebaseOne)).toEqual([50]);
    expect(razeLosses(view, captured, rebaseOne).aircraft).toBe(1);

    // (c) Competing departures to a destination with 1 slot left: lower ID evacuates, higher ID is lost.
    view.aircraft = [
      { id: 10, owner: 0, kind: 'Fighter', city: home.id, hp: 100 },
      { id: 50, owner: 0, kind: 'JetBomber', city: captured.id, hp: 100 },
      { id: 51, owner: 0, kind: 'JetFighter', city: captured.id, hp: 100 },
    ];
    const competing: Order[] = [
      { type: 'Rebase', plane: 51, to: home.id },
      { type: 'Rebase', plane: 50, to: home.id },
    ];
    expect(projectedRazeLostAircraft(view, captured.id, competing)).toEqual([51]);
    expect(razeLosses(view, captured, competing).aircraft).toBe(1);
  });

  it('while the Royal Tomb takes the Production, counts only a Settler already paid for (#2788)', async () => {
    const view = await makeBaseView();
    const [, captured] = view.cities;
    captured.population = 2;
    captured.occupation_lock = null;
    const d = captured.detail!;
    // The start's size-1 city can't train a Settler yet, so its option is made from another unit's.
    const settler = structuredClone(d.options.find((o) => o.item.kind === 'Unit')!);
    settler.item = { kind: 'Unit', unit: 'Settler' };
    d.options = [settler];
    d.resistance = 0;
    d.producing = settler.item;
    settler.consumes_population = true;
    // One Production short: it would finish this turn, but the tomb takes that Production.
    settler.production_stored = settler.cost - 1;
    settler.turns = 1;
    settler.yields.total.production = 5;
    for (const v of [undefined, view]) {
      expect(projectedPopulationForRaze(captured, [], false, v)).toBe(1);
      expect(projectedPopulationForRaze(captured, [], true, v)).toBe(2);
    }
    settler.production_stored = settler.cost;
    for (const v of [undefined, view]) expect(projectedPopulationForRaze(captured, [], true, v)).toBe(1);
  });

  it('counts queued Royal Tomb Build and Pause orders in projectedPopulationForRaze (#2810)', async () => {
    const view = await makeBaseView();
    const [, captured] = view.cities;
    captured.population = 2;
    captured.occupation_lock = null;
    const d = captured.detail!;
    const settler = structuredClone(d.options.find((o) => o.item.kind === 'Unit')!);
    settler.item = { kind: 'Unit', unit: 'Settler' };
    d.options = [settler];
    d.resistance = 0;
    d.producing = settler.item;
    settler.consumes_population = true;
    settler.production_stored = settler.cost - 1;
    // Standing tomb OFF -> queued Build stops Settler (pop stays 2).
    view.actions = { tomb: { working: false, turns: 0, target: 15, site: captured.id, tomb: null, blocker: null } };
    settler.turns = 1;
    settler.yields.total.production = 5;
    const buildTomb: Order[] = [{ type: 'Action', action: { action: 'Tomb', build: true } }];
    expect(projectedPopulationForRaze(captured, buildTomb, true, view)).toBe(2);
    // Standing tomb ON -> queued Pause restores production and completes Settler (pop drops to 1).
    view.actions = { tomb: { working: true, turns: 1, target: 15, site: captured.id, tomb: null, blocker: null } };
    settler.turns = -1;
    settler.yields = {
      ...settler.yields,
      total: { food: 4, production: 0, gold: 0, science: 0 },
      sources: [
        { label: 'Tiles', yields: { food: 4, production: 5, gold: 0, science: 0 } },
        { label: 'The Royal Tomb: this city works on it', yields: { food: 0, production: -5, gold: 0, science: 0 } },
      ],
    };
    const pauseTomb: Order[] = [{ type: 'Action', action: { action: 'Tomb', build: false } }];
    expect(projectedPopulationForRaze(captured, pauseTomb, false, view)).toBe(1);
  });

  it('deducts 0 VP when razing a captured foreign wonder and 1 VP for the builder', async () => {
    const view = await makeBaseView();
    const [, captured] = view.cities;
    const tileIdx = view.tiles.findIndex((t) => t.owner === captured.owner);
    view.tiles[tileIdx] = { ...view.tiles[tileIdx], landmark: { building: 'MaribDam', city: captured.id, of: 1 } };
    expect(razeLosses(view, captured).works).toEqual([{ name: 'Marib Dam', vp: 0 }]);

    view.tiles[tileIdx] = { ...view.tiles[tileIdx], landmark: { building: 'MaribDam', city: captured.id, of: 0 } };
    expect(razeLosses(view, captured).works).toEqual([{ name: 'Marib Dam', vp: 1 }]);
  });
});
