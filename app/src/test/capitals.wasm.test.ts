// The capitals victory (core scoring::holds_own_capital): the only team still holding an original capital of its
// own wins at the end of the turn, and the public view says which empires' capitals stand.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Hex } from '../types';
import { fromOffset } from '../hex';
import { WasmClient } from '../wasmClient';
import { coreFixture } from './coreFixture';
import { idxOf, refreshVision } from './fixtureEngine';
import type { MCity, MState } from './fixtureState';
import { swissWarFixture } from './swissWarFixture';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

function addCapital(s: MState, owner: number, pos: Hex) {
  s.nextCityId += 1;
  const c: MCity = { id: s.nextCityId, owner, founder: owner, name: `City ${s.nextCityId}`, pos, population: 3, food: 0, prod: 0, producing: null,
    bought: null, buildings: [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, originalCapital: true, foundedTurn: 1, resistance: 0 };
  s.cities.push(c); s.owner[idxOf(s, pos)] = owner; s.tileCity[idxOf(s, pos)] = c.id;
  return c;
}

/** The fixture's keep-alive cities stay as plain cities here (each empire survives on one), so
 *  only the capitals a test places count. */
function fixture() {
  const s = swissWarFixture();
  for (const c of s.cities) c.originalCapital = false;
  return s;
}

describe.skipIf(!available)('capitals victory core behavior', () => {
  beforeAll(async () => {
    const pkg = '../wasm-pkg/legatum.js', mod = await import(/* @vite-ignore */ pkg);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('both capitals standing: the public view says so and nobody wins', () => {
    const s = fixture(); addCapital(s, 0, fromOffset(4, 5)); addCapital(s, 1, fromOffset(14, 5));
    refreshVision(s);
    const core = makeCore(); core.load(coreFixture(s));
    expect(core.view(0).players.map((p) => p.capital_stands)).toEqual([true, true]);
    const r = core.endTurn({});
    expect(r.finished).toBe(false);
    expect(r.events.some((e) => e.type === 'GameWon')).toBe(false);
  });

  it('taking the last rival capital ends the game with the new reason, and the view shows it fallen', () => {
    const s = fixture(); addCapital(s, 0, fromOffset(4, 5)); const rival = addCapital(s, 1, fromOffset(14, 5));
    rival.owner = 0;
    s.fought = [0];
    refreshVision(s);
    const core = makeCore(); core.load(coreFixture(s));
    expect(core.view(0).players.map((p) => p.capital_stands)).toEqual([true, false]);
    const r = core.endTurn({});
    expect(r.finished).toBe(true);
    expect(r.winner).toBe(0);
    expect(r.events.find((e) => e.type === 'GameWon')).toMatchObject({ team: 0, reason: expect.stringContaining('holds the last capital') });
  });
});
