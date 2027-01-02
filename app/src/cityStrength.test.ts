// The city strength tooltip (#4160): the engine's own parts, so they add up to the strength shown in every era and under every rule.
import { describe, expect, it } from 'vitest';
import { cityStrengthParts } from './combat';
import { TECH_ERA, TECHS } from './data';
import { citiesFixture } from './test/citiesFixture';
import { FixtureClient, makeStandardSetup } from './test/fixtureEngine';
import type { CityView, Faction, PlayerView, RuleSwitches } from './types';

const city = (over: Partial<CityView>) => ({ owner: 0, population: 1, walls: false, walls_level: 0, hp: 200, max_hp: 200, ...over }) as CityView;
/** Seat 0 is `faction`, in `era` (0-based); this seat is on team 0, or on team 1 and has not met it. */
const view = (faction: Faction, era = 0, unmet = false) => ({
  me: unmet ? 1 : 0, team: unmet ? 1 : 0, diplomacy: { met: [], relations: [] },
  players: [{ id: 0, team: 0, faction, era: era + 1 }, { id: 1, team: 1, faction: 'Rome', era: 1 }],
}) as unknown as PlayerView;

describe('the parts of a city\'s strength', () => {
  it('names each part, with the damage and what caused it', () => {
    expect(cityStrengthParts(view('Switzerland'), city({ population: 15, walls: true, walls_level: 3, hp: 120 }))).toEqual({
      total: 51,
      parts: [['City', 10], ['15 population', 30], ['Alpine Redoubt', 15], ['Damage: 80 health lost', -4]],
    });
  });

  it.each([[1, 50], [3, 100]])('includes half the strength of unfinished level %i Walls', (walls_level, walls_hp) => {
    const result = cityStrengthParts(view('India'), city({ walls_level, walls_hp, walls_max_hp: walls_hp * 2, strength: 17 }));
    expect(result).toEqual({ total: 17, parts: [['City', 10], ['1 population', 2], ['Walls', 5]] });
  });

  it('leaves out Walls and damage the city does not have, and Walls upgrades, which add to the Walls bar', () => {
    expect(cityStrengthParts(view('Rome'), city({ population: 3 })).parts).toEqual([['City', 10], ['3 population', 6]]);
    const at = (walls_level: number) => cityStrengthParts(view('Rome'), city({ walls: true, walls_level }));
    expect(at(3)).toEqual(at(1));
  });

  it('calls an unmet empire\'s Walls just Walls', () => {
    const labels = cityStrengthParts(view('Switzerland', 0, true), city({ walls: true, walls_level: 1 })).parts.map(([label]) => label);
    expect(labels).toEqual(['City', '1 population', 'Walls']);
  });

  it('scales the whole population at once: 48 at population 20 in the Electronic Age, not 20 shares rounded to 2', () => {
    expect(cityStrengthParts(view('India', 6), city({ population: 20 })).parts[1]).toEqual(['20 population', 48]);
  });
});

function addsUp(v: PlayerView) {
  const mine = v.cities.filter((c) => c.owner === v.me);
  expect(mine.length).toBeGreaterThan(0);
  for (const c of mine) {
    const b = cityStrengthParts(v, c);
    expect(b.total).toBe(c.strength);
    expect(b.parts.reduce((sum, [, n]) => sum + n, 0)).toBe(c.strength);
  }
  return mine.map((c) => cityStrengthParts(v, c));
}

it('adds up to the strength the engine shows, in every era, with and without Walls and damage', () => {
  const client = new FixtureClient();
  for (let era = 0; era < 9; era++) {
    client.load(JSON.stringify(citiesFixture()));
    const live = client.debugState();
    live.players[0].techs = TECHS.filter((t) => TECH_ERA[t] < era);
    live.cities.filter((c) => c.owner === 0).forEach((c, i) => { c.population = 4 + 7 * i; c.hp = 200 - 45 * i; if (i % 2) { c.buildings = [...c.buildings, 'Walls']; c.wallsLevel = 2; } });
    const v = client.view(0);
    expect(v.players.find((p) => p.id === v.me)!.era).toBe(era + 1);
    expect(addsUp(v).filter((b) => b.parts.some(([label]) => label === 'Alpine Redoubt'))).toHaveLength(2);
  }
});

it.each<[string, RuleSwitches & Record<string, unknown>, boolean, [string, number][]]>([
  ['a small city without Walls', { frontier_cities: true }, false, [['City', 10], ['1 population', 2], ['Small city without Walls', -12]]],
  ['stronger Walls', { wall_masonry: true }, true, [['City', 10], ['1 population', 2], ['Alpine Redoubt', 15], ['Stronger Walls', 8]]],
  ['the Swiss Walls without their bonus', { faction_rules_off: ['swiss_redoubt'] }, true, [['City', 10], ['1 population', 2], ['Alpine Redoubt', 10]]],
])('adds up under a rule experiment: %s', async (_, rule_experiments, walls, parts) => {
  const client = new FixtureClient();
  const setup = makeStandardSetup('99124', 'Switzerland', 'Mongols', 'Ada', 'Bo');
  await client.newGame({ ...setup, rule_experiments } as typeof setup);
  if (walls) { const mine = client.debugState().cities.find((c) => c.owner === 0)!; mine.buildings = [...mine.buildings, 'Walls']; mine.wallsLevel = 1; }
  expect(addsUp(client.view(0))[0].parts).toEqual(parts);
});
