// The era cues (user, 2026-10-11): the forecast headline's wording, and strength chips only on enemies the selected unit
// could attack this turn.
import { describe, expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { unitEraFixture } from '../test/unitEraFixture';
import { attackableEnemies, drawStrengthChip, eraDeltaWords, forecastEraHeadline, matchupStrength, outclasses, shoots, unitStrength } from './unitEra';
import { classBonusStrength, unitDefenseStrength } from '../combat';
import { UNIT_KINDS, UNIT_STATS, unitStatsFor } from '../data';
import type { UnitKind, UnitView } from '../types';
import { addUnit, arenaView } from '../test/arenaView';
import { distance } from '../hex';
import { ATLAS } from './style';

describe('era cues', () => {
  it('counts the ordinary unit when the owner is not known, and India\'s for barbarians as the core does', () => {
    const unit = (kind: UnitKind, owner: number) => ({ id: 1, owner, kind, hp: 100, level: 0, strength: 99, ranged: 99, handicap: 20 }) as unknown as UnitView;
    const cut = (n: number) => n - Math.floor((n * 20 + 50) / 100);
    for (const kind of UNIT_KINDS.filter((k) => UNIT_STATS[k].military)) {
      expect([kind, unitStrength(unit(kind, 1), undefined, 'defend').total]).toEqual([kind, cut(UNIT_STATS[kind].strength)]);
      if (UNIT_STATS[kind].ranged > 0) expect([kind, unitStrength(unit(kind, 1), undefined, 'shoot').total]).toEqual([kind, cut(UNIT_STATS[kind].ranged)]);
    }
    expect(unitStrength(unit('Knight', 255), undefined, 'defend').total).toBe(cut(unitStatsFor('India', 'Knight').strength));
  });
  it('uses neutral ink for a Celtic view of a barbarian strength chip', () => {
    const fills: string[] = [];
    const fake = {
      fillStyle: '', save() {}, restore() {}, measureText: () => ({ width: 8 }), beginPath() {}, roundRect() {},
      fill() { fills.push(this.fillStyle); }, stroke() {}, moveTo() {}, lineTo() {}, closePath() {}, rect() {}, fillText() {},
    };
    drawStrengthChip(fake as unknown as CanvasRenderingContext2D, 30, 20, 20, 20, 'sans-serif', 1, false, true);
    expect(fills).toContain(ATLAS.tone.ink);
    expect(fills).not.toContain(ATLAS.tone.bad);
  });
  it('words the era gap', () => {
    expect(eraDeltaWords('Phalangite', 'Spearman')).toBe('one era newer');
    expect(eraDeltaWords('Spearman', 'Musketman')).toBe('three eras older');
    expect(eraDeltaWords('Horseman', 'Spearman')).toBe('same era');
    expect(forecastEraHeadline('Phalangite', 'Athens', 'Spearman', 26, 22)).toBe('Phalangite is one era newer: strength 26 against your 22.');
    // Outclassed only by a newer unit that is stronger by its own kit, not by promotion or wounds.
    expect(outclasses('Phalangite', 'Athens', 'Spearman', 'Sparta', 26, 22)).toBe(true);
    expect(outclasses('Horseman', 'Athens', 'Spearman', 'Sparta', 20, 40)).toBe(false);
    expect(outclasses('Spearman', 'Athens', 'Phalangite', 'Sparta', 30, 26)).toBe(false);
    expect(outclasses('Phalangite', 'Athens', 'Spearman', 'Sparta', 18, 22)).toBe(false);
  });

  it('marks only enemies the selected unit could attack this turn', () => {
    const setup = unitEraFixture();
    const client = new FixtureClient();
    client.load(JSON.stringify(setup.fixture));
    const view = client.view(0);
    const hoplite = view.units.find((u) => u.id === setup.hoplite)!;
    const targets = attackableEnemies(view, hoplite);
    expect(targets.map((u) => u.id)).toContain(setup.phalangite);
    // Two moves: nothing more than two tiles away, and never your own units.
    expect(targets.every((u) => u.owner !== view.me && distance(u.pos, hoplite.pos) <= 2)).toBe(true);
    const far = view.units.filter((u) => u.owner !== view.me && u.military && distance(u.pos, hoplite.pos) > 2);
    expect(far.length).toBeGreaterThan(0);
    // A ranged unit marks enemies within its range of where it stands.
    const archer = view.units.find((u) => u.owner === view.me && u.kind === 'Archer')!;
    expect(attackableEnemies(view, archer).every((u) => distance(u.pos, archer.pos) <= archer.range)).toBe(true);
  });

  it('marks what a Keshig can shoot and what it can reach, and counts the spear line bonus only against its charge', async () => {
    const v = await arenaView('Mongols');
    const keshig = addUnit(v, 0, 'Cataphract', { q: 8, r: 5 });
    const near = addUnit(v, 2, 'Spearman', { q: 9, r: 5 });
    const far = addUnit(v, 2, 'Spearman', { q: 11, r: 5 });
    expect(shoots(keshig, near)).toBe(true);
    expect(shoots(keshig, far)).toBe(false);
    // An Archer shoots everything within its range and nothing else; a Cataphract never shoots.
    expect(attackableEnemies(v, keshig).map((u) => u.id).sort()).toEqual([near.id, far.id].sort());
    const base = unitDefenseStrength('Spearman', 100, 'Grassland', 0, 'Byzantium', 0).total;
    expect(matchupStrength(near, 'Byzantium', keshig, false)).toBe(base);
    expect(matchupStrength(far, 'Byzantium', keshig, false)).toBe(base + classBonusStrength(unitStatsFor('Byzantium', 'Spearman').strength));
  });

  it.each([['Easy', 'Very Easy level'], ['Normal', 'Easy level'], ['Hard', undefined]] as const)("counts a unit's own strength line by line as the forecast does (%s)", (difficulty, level) => {
    const setup = unitEraFixture();
    const { fixture } = setup;
    fixture.players[1].isHuman = false;
    Object.assign(fixture.setup.players[1], { is_human: false, difficulty });
    const foe = fixture.units.find((u) => u.id === setup.phalangite)!;
    foe.hp = 65; foe.xp = 60; foe.fortify = 6;
    const client = new FixtureClient();
    client.load(JSON.stringify(fixture));
    const view = client.view(0);
    const unit = view.units.find((u) => u.id === setup.phalangite)!;
    expect(unit.level).toBeGreaterThan(0);
    const forecast = client.forecast(0, setup.hoplite, unit.pos, 'Melee')!.defender_strength;
    const own = unitStrength(unit, 'Athens', 'defend');
    // Every line is the forecast's, name and number. The rest of the forecast is terrain, resting and class.
    expect(forecast.parts).toEqual(expect.arrayContaining(own.parts));
    expect(own.parts.map(([label]) => label)).toEqual(expect.arrayContaining(['Wounded']));
    expect(own.parts.length).toBe(level ? 4 : 3);
    expect(own.parts.some(([label]) => label.startsWith(`${level} (`))).toBe(!!level);
    expect(own.total).toBe(own.parts.reduce((sum, [, n]) => sum + n, 0));
  });

  it('memoizes matchupStrength and attackableEnemies across repeated frames without re-invoking WASM', async () => {
    const { Game } = await import('../wasm-pkg/legatum.js');
    const setup = unitEraFixture();
    const client = new FixtureClient();
    client.load(JSON.stringify(setup.fixture));
    const view = client.view(0);
    const hoplite = view.units.find((u) => u.id === setup.hoplite)!;
    const phalangite = view.units.find((u) => u.id === setup.phalangite)!;

    // First call computes reach once; repeated calls for the same (view, unit) hit the WeakMap cache.
    const reachCalls = { n: 0 };
    const { reachTiles } = await import('./reach');
    const getReach = () => { reachCalls.n++; return reachTiles(view, hoplite); };
    const firstTargets = attackableEnemies(view, hoplite, getReach);
    const secondTargets = attackableEnemies(view, hoplite, getReach);
    expect(secondTargets).toBe(firstTargets);
    expect(reachCalls.n).toBe(1);

    // Warm matchupStrength with a distinct hp value so prior tests cannot have cached it, then spy on WASM.
    const woundedHoplite = { ...hoplite, hp: 73 };
    const woundedPhalangite = { ...phalangite, hp: 67 };
    const spy = vi.spyOn(Game, 'combat_projection');
    try {
      const a1 = matchupStrength(woundedHoplite, 'Sparta', woundedPhalangite, true);
      const d1 = matchupStrength(woundedPhalangite, 'Athens', woundedHoplite, false);
      const callsAfterFirst = spy.mock.calls.length;
      expect(callsAfterFirst).toBeGreaterThan(0);

      // Repeated per-frame calls must execute zero additional WASM combat_projection calls.
      for (let i = 0; i < 10; i++) {
        expect(matchupStrength(woundedHoplite, 'Sparta', woundedPhalangite, true)).toBe(a1);
        expect(matchupStrength(woundedPhalangite, 'Athens', woundedHoplite, false)).toBe(d1);
      }
      expect(spy.mock.calls.length).toBe(callsAfterFirst);
    } finally {
      spy.mockRestore();
    }
  });
});
