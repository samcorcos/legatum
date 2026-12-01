import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import { RULES, buildingStatsFor } from '../data';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { forgeWallsFixture } from './forgeWallsFixture';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

describe.skipIf(!available)('Germany Foundry and Byzantium Walls goals in the core', () => {
  beforeAll(async () => {
    const mod = await import(/* @vite-ignore */ '../wasm-pkg/legatum.js');
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('exports a live two-point Germany goal and the Ruhr Foundry yield', () => {
    expect(RULES.factionGoals.Germany).toMatchObject({ kind: 'Live', target: 5, label: 'Ruhr Foundries', vp: 2 });
    expect(buildingStatsFor('Germany', 'Forge').yields.production).toBe(6);
  });

  it('counts five German Foundries', () => {
    const { fixture, capital } = forgeWallsFixture('Germany');
    const core = makeCore();
    core.load(coreFixture(fixture));
    expect(core.view(0).faction_goal).toMatchObject({ value: 4, target: 5, done: false, label: '4 of 5 Ruhr Foundries' });
    fixture.cities.find((c) => c.id === capital)!.buildings = ['Forge'];
    core.load(coreFixture(fixture));
    expect(core.view(0).faction_goal).toMatchObject({ value: 5, target: 5 });
  });

  it('scores the Walls of Constantinople while they stand in Byzantium’s first capital, and offers them there', () => {
    expect(RULES.factionGoals.Byzantium).toMatchObject({ kind: 'Live', rule: 'Walls', vp: 2 });
    const built = forgeWallsFixture('Byzantium', 'built');
    const core = makeCore();
    core.load(coreFixture(built.fixture));
    const view = core.view(0);
    expect(view.faction_goal).toMatchObject({ value: 1, target: 1 });
    const city = view.cities.find((c) => c.id === built.capital)!;
    expect(city.constantinople_walls).toBe(true);
    expect(city.walls_max_hp).toBeGreaterThan(300);
    const none = forgeWallsFixture('Byzantium', 'none');
    core.load(coreFixture(none.fixture));
    expect(core.view(0).faction_goal).toMatchObject({ value: 0, target: 1 });
    const options = core.view(0).cities.find((c) => c.id === none.capital)!.detail!.options;
    expect(options.some((o) => o.item.kind === 'Building' && o.item.building === 'WallsOfConstantinople')).toBe(true);
  });
});
