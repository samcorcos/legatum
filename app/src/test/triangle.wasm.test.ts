// The unit triangle ends at the Electronic Age (user, 2026-10-20; core combat::triangle_applies): a class bonus
// needs both units from before it. WASM checks of the forecast and the armour's moves.
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { beforeAll, describe, expect, it } from 'vitest';
import type { Hex } from '../types';
import { WasmClient } from '../wasmClient';
import { coreFixture } from '../test/coreFixture';
import { spawnUnit } from './fixtureEngine';
import { refreshVision } from './fixtureEngine';
import type { MState } from './fixtureState';
import { swissWarFixture } from './swissWarFixture';
import { AUTONOMOUS_ARMOUR_MOVES, RULES, TANK_MOVES, unitStatsFor } from '../data';
import { ARMOUR_CLOSE_TERRAIN_LABEL, MELEE_VS_MOUNTED_LABEL, MOUNTED_VS_RANGED_LABEL, armourCloseTerrainPenalty, classBonusStrength } from '../combat';

const available = existsSync(fileURLToPath(new URL('../wasm-pkg/legatum.js', import.meta.url)));
let makeCore: () => WasmClient;

const forecast = (s: MState, id: number, to: Hex) => {
  refreshVision(s);
  const core = makeCore(); core.load(coreFixture(s));
  return core.forecast(0, id, to, 'Melee')!;
};

describe.skipIf(!available)('triangle core behavior', () => {
  beforeAll(async () => {
    const pkg = '../wasm-pkg/legatum.js', mod = await import(/* @vite-ignore */ pkg);
    await mod.default({ module_or_path: readFileSync(fileURLToPath(new URL('../wasm-pkg/legatum_bg.wasm', import.meta.url))) });
    makeCore = () => new WasmClient(mod.Game);
  });

  it('melee-vs-mounted ends at the Electronic Age while mounted-vs-ranged persists across all eras, in the forecast', () => {
    const at = { q: 8, r: 5 }, there = { q: 9, r: 5 };
    for (const [meleeKind, other, melee, mounted] of [
      ['Rifleman', 'Cavalry', true, false], ['Rifleman', 'Tank', false, false], ['Infantry', 'Cavalry', false, false], ['Infantry', 'Tank', false, false],
      ['Cavalry', 'FieldCannon', false, true], ['Cavalry', 'Artillery', false, true], ['Tank', 'FieldCannon', false, true], ['Tank', 'Artillery', false, true],
    ] as const) {
      const s = swissWarFixture();
      const attacker = spawnUnit(s, 0, meleeKind, at, false);
      spawnUnit(s, 1, other, there, false);
      const parts = forecast(s, attacker.id, there).attacker_strength.parts;
      const label = `${meleeKind} vs ${other}`;
      const bonus = classBonusStrength(unitStatsFor('Switzerland', meleeKind).strength);
      expect(parts.some(([l, v]) => l === MELEE_VS_MOUNTED_LABEL && v === bonus), label).toBe(melee);
      expect(parts.some(([l, v]) => l === MOUNTED_VS_RANGED_LABEL && v === bonus), label).toBe(mounted);
    }
  });

  it('armour pays −25% attacking into Hills, Forest, or a city in the forecast', () => {
    const at = { q: 8, r: 5 }, there = { q: 9, r: 5 };
    const s = swissWarFixture();
    const t = s.tiles.find((tile) => tile.pos.q === there.q && tile.pos.r === there.r)!;
    t.terrain = 'Hills';
    const attacker = spawnUnit(s, 0, 'Tank', at, false);
    spawnUnit(s, 1, 'Infantry', there, false);
    const parts = forecast(s, attacker.id, there).attacker_strength.parts;
    const pen = armourCloseTerrainPenalty('Switzerland', 'Tank', false, 'Hills', false);
    expect(pen).toBeGreaterThan(0);
    expect(parts.some(([l, v]) => l === ARMOUR_CLOSE_TERRAIN_LABEL && v === -pen)).toBe(true);
  });

  it('the Tank has five moves, the Autonomous Armour six and the rest of the mounted class four', () => {
    expect(unitStatsFor('India', 'Tank').moves).toBe(TANK_MOVES);
    expect(TANK_MOVES).toBe(RULES.tankMoves);
    expect(unitStatsFor('India', 'AutonomousArmour').moves).toBe(AUTONOMOUS_ARMOUR_MOVES);
    expect(AUTONOMOUS_ARMOUR_MOVES).toBeGreaterThan(TANK_MOVES);
    expect(unitStatsFor('India', 'Cavalry').moves).toBe(RULES.mountedMoves);
  });
});
