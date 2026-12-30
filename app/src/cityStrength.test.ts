// The city strength tooltip (#4160): the engine's own parts, so they add up to the strength shown in every era.
import { describe, expect, it } from 'vitest';
import { cityStrengthParts } from './combat';
import { itemName, TECH_ERA, TECHS } from './data';
import { citiesFixture } from './test/citiesFixture';
import { FixtureClient } from './test/fixtureEngine';
import type { CityView, Faction } from './types';

const city = (over: Partial<CityView>) => ({ population: 1, walls: false, walls_level: 0, hp: 200, max_hp: 200, ...over }) as CityView;
const walls = (f: Faction) => itemName({ kind: 'Building', building: 'Walls' }, f);

describe('the parts of a city\'s strength', () => {
  it('names each part, with the damage and what caused it', () => {
    expect(cityStrengthParts(city({ population: 15, walls: true, walls_level: 3, hp: 120 }), 'Switzerland', 0, walls('Switzerland'))).toEqual({
      total: 51,
      parts: [['City', 10], ['15 population', 30], ['Alpine Redoubt', 15], ['Damage: 80 health lost', -4]],
    });
  });

  it('leaves out Walls and damage the city does not have, and Walls upgrades, which add to the Walls bar', () => {
    expect(cityStrengthParts(city({ population: 3 }), 'Rome', 0, 'Castrum').parts).toEqual([['City', 10], ['3 population', 6]]);
    const at = (walls_level: number) => cityStrengthParts(city({ walls: true, walls_level }), 'Rome', 0, 'Castrum');
    expect(at(3)).toEqual(at(1));
  });

  it('calls an unmet empire\'s Walls just Walls', () => {
    expect(cityStrengthParts(city({ walls: true, walls_level: 1 }), 'Switzerland', 0, 'Walls').parts.map(([label]) => label)).toEqual(['City', '1 population', 'Walls']);
  });

  it('scales the whole population at once: 48 at population 20 in the World War era, not 20 shares rounded to 2', () => {
    expect(cityStrengthParts(city({ population: 20 }), 'India', 6, 'Walls').parts[1]).toEqual(['20 population', 48]);
  });
});

it('adds up to the strength the engine shows, in every era, with and without Walls and damage', () => {
  const client = new FixtureClient();
  for (let era = 0; era < 9; era++) {
    const state = citiesFixture();
    client.load(JSON.stringify(state));
    const live = client.debugState();
    live.cities.filter((c) => c.owner === 0).forEach((c, i) => { c.population = 4 + 7 * i; c.hp = 200 - 45 * i; c.wallsLevel = i % 2 ? 2 : 0; });
    live.players[0].techs = TECHS.filter((t) => TECH_ERA[t] < era);
    const view = client.view(0);
    const owner = view.players.find((p) => p.id === view.me)!;
    expect(owner.era).toBe(era + 1);
    for (const c of view.cities.filter((x) => x.owner === view.me)) {
      const b = cityStrengthParts(c, owner.faction, owner.era - 1, 'Walls');
      expect(b.total).toBe(c.strength);
      expect(b.parts.reduce((sum, [, n]) => sum + n, 0)).toBe(c.strength);
    }
  }
});
