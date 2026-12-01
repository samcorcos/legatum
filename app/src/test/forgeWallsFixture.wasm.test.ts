// The tour fixtures load into the real core: Ruhr Foundries count, the Walls of Constantinople stand in Byzantium's capital.
import { describe, expect, it } from 'vitest';
import { coreFixture } from './coreFixture';
import { forgeWallsFixture } from './forgeWallsFixture';

describe('forgeWallsFixture', () => {
  it('builds five German cities, four with a Ruhr Foundry', () => {
    const { fixture, capital } = forgeWallsFixture('Germany');
    const own = fixture.cities.filter((c) => c.owner === 0);
    expect(own).toHaveLength(5);
    expect(fixture.turn).toBeGreaterThanOrEqual(100);
    expect(fixture.players[0].techs).toContain('IronWorking');
    expect(own.every((c) => c.population >= 6)).toBe(true);
    expect(own.filter((c) => c.buildings.includes('Forge'))).toHaveLength(4);
    expect(own.find((c) => c.id === capital)!.buildings).toEqual([]);
    expect(coreFixture(fixture)).toContain('"Forge"');
  });
  it('puts the Walls of Constantinople in Byzantium’s first capital, or leaves them to build', () => {
    const built = forgeWallsFixture('Byzantium', 'built');
    const core = JSON.parse(coreFixture(built.fixture));
    expect(core.cities[built.capital].buildings).toEqual(['Walls', 'WallsOfConstantinople']);
    expect(core.cities[built.capital].walls_level).toBe(2);
    const none = forgeWallsFixture('Byzantium', 'none');
    expect(none.fixture.cities.find((c) => c.id === none.capital)!.buildings).toEqual([]);
    expect(none.fixture.players[0].techs).toContain('Engineering');
  });
});
