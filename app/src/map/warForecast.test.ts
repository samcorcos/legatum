import { describe, expect, it, vi } from 'vitest';
import type { BattleForecast, Order, PlayerView, UnitView } from '../types';
import { strikeOutcome } from '../forecastModel';
import { warForecast } from './warForecast';

const hit = (dealt: number, win = 0): BattleForecast => ({
  attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 30, parts: [] }, win_chance: win, loss_chance: 0,
  expected_damage_to_attacker: 0, expected_damage_to_defender: dealt, attacker_hp: 100, defender_hp: 100, ranged: true,
});

describe('a forecast for the planned turn', () => {
  const unit = (id: number, owner: number, q: number) =>
    ({ id, owner, kind: 'Spearman', pos: { q, r: 3 }, hp: 100, military: true, ranged: 0, range: 0, moves_left: 2, max_moves: 2 }) as unknown as UnitView;
  const peaceView = () => ({
    me: 0, team: 0, turn: 4, width: 7, height: 7,
    players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
    units: [unit(1, 0, 2), unit(2, 1, 3)], cities: [],
    tiles: Array.from({ length: 49 }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: null })),
    diplomacy: { legacy: false, queued: [], proposals: [], superseded: [], peace_cooldowns: [],
      actions: [{ order: { type: 'DeclareWar', against: 1, breach: false }, effective_turn: 4, cost: 0, blocked_reason: null }],
      relations: [{ a: 0, b: 1, state: 'Peace', effective_turn: 1, guarantee_until: 0, version: 0, war_id: null, declarers: [] }] },
  }) as unknown as PlayerView;

  it('counts a War declared this turn as in force (#2099)', () => {
    const v = peaceView();
    const client = { forecast: vi.fn(() => hit(30)) };
    // At Peace the core is asked with no wars.
    warForecast(client, v, []).forecast(1, v.units[1].pos, 'Melee');
    expect(client.forecast).toHaveBeenLastCalledWith(0, 1, v.units[1].pos, 'Melee', undefined);
    const orders: Order[] = [{ type: 'DeclareWar', against: 1, breach: false }];
    expect(warForecast(client, v, orders).forecast(1, v.units[1].pos, 'Melee')).toEqual(hit(30));
    expect(client.forecast).toHaveBeenLastCalledWith(0, 1, v.units[1].pos, 'Melee', undefined, [1]);
  });

  it('asks for the whole fight at a garrisoned city, for one strike too, and nowhere else (#5029)', () => {
    const v = peaceView();
    const target = v.units[1]!.pos;
    v.aircraft = [7, 8].map((id) => ({ id, kind: 'Bomber' as const, owner: 0, city: 1, hp: 100 }));
    const client = {
      forecast: () => hit(30),
      assault: vi.fn((_me: number, _unit: number, _at: unknown, _mode: string, queue: readonly unknown[]) => ({ attacks: queue.length + 1, city_hp: 0, city_hp_after: 0, walls_hp: 0, walls_hp_after: 0, can_capture: false, capture_chance: 0 })),
    };
    const pooled = (orders: Order[] = []) => warForecast(client, v, orders).forecast(8, target, 'Ranged')?.air_assault?.attacks;
    expect(pooled()).toBeUndefined(); // A unit in the field.
    v.cities = [{ id: 3, owner: 1, pos: target, hp: 100 }] as never;
    expect(pooled()).toBe(1);
    expect(pooled([{ type: 'AirStrike', plane: 7, target }])).toBe(2);
    v.units = [v.units[0]!];
    expect(pooled()).toBeUndefined(); // Nobody inside.
  });

  it('one Air Defence stops one of your strikes: the lowest aircraft id, whichever was ordered first (#2509)', () => {
    const plane = (id: number, kind = 'Bomber', owner = 0) => ({ id, kind, owner, city: 1, hp: 100 });
    const v = { ...peaceView(), aircraft: [plane(7), plane(8), plane(9, 'StealthBomber'), plane(3, 'StealthBomber'), plane(2, 'Bomber', 1)] } as unknown as PlayerView;
    const duel = { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance: 0 };
    const client = { forecast: vi.fn(() => ({ ...hit(30), air_defence: duel })) };
    const city = { q: 5, r: 3 };
    const strike = (id: number, target = city): Order => ({ type: 'AirStrike', plane: id, target });
    const stopped = (id: number, orders: Order[], errors: { index: number }[] = []) => !!warForecast(client, v, orders, errors).forecast(id, city, 'Ranged')?.air_defence;
    expect(stopped(8, [])).toBe(true);
    expect(stopped(8, [strike(7)])).toBe(false);
    expect(warForecast(client, v, [strike(7)]).forecast(8, city, 'Ranged')?.expected_damage_to_defender).toBe(30);
    expect(warForecast(client, v, [strike(7)]).forecast(8, city, 'Ranged')?.air_defence_spent).toBe(true);
    // A stopped strike does nothing to a fallen city's people, whatever the core says one that lands would do.
    const fallen = { forecast: vi.fn(() => ({ ...hit(0), air_defence: duel, bombard: { population: 3, population_lost: 1, camp: false } })) };
    expect(warForecast(fallen, v, []).forecast(8, city, 'Ranged')?.bombard).toBeUndefined();
    // One a teammate's may shield keeps it aside, for the list that says both outcomes (#2539); a certain stop keeps nothing.
    const near = { ...v, cities: [{ id: 1, owner: 1, pos: { q: 5, r: 2 } }] } as unknown as PlayerView;
    const may = warForecast(fallen, near, []).forecast(8, city, 'Ranged');
    expect([may?.air_defence_teammate, may?.bombard, may?.landed?.bombard?.population_lost]).toEqual([true, undefined, 1]);
    expect(warForecast(fallen, v, []).forecast(8, city, 'Ranged')?.landed).toBeUndefined();
    expect([stopped(7, [strike(8), strike(7)]), stopped(8, [strike(8), strike(7)])]).toEqual([true, false]);
    // These don't use the Air Defence up: its own strike, one elsewhere, a Stealth Bomber's, a rival's, a refused one.
    expect(stopped(8, [strike(8)])).toBe(true);
    expect(stopped(8, [strike(7, { q: 5, r: 4 })])).toBe(true);
    expect(stopped(8, [strike(3), strike(2)])).toBe(true);
    expect(stopped(8, [strike(7)], [{ index: 0 }])).toBe(true);
  });

  it('a second hit on an empty city of 2 population is wasted, unless the first order was refused (#4380)', () => {
    const v = peaceView(), at = { q: 5, r: 3 };
    const client = { forecast: () => ({ ...hit(0), bombard: { population: 2, population_lost: 1 } }) };
    const orders: Order[] = [{ type: 'RangedAttack', unit: 9, target: at }];
    const lost = (errors: { index: number }[] = []) => warForecast(client, v, orders, errors).forecast(1, at, 'Ranged')?.bombard?.population_lost;
    expect([lost(), lost([{ index: 0 }])]).toEqual([0, 1]);
  });

  it('a second Bomber over a garrison the first one kills finds an empty city (#4380)', () => {
    const at = { q: 5, r: 3 };
    const second = (population: number, ordered: boolean, guardLeft = 0, liberated_to?: number) => {
      const v = { ...peaceView(), aircraft: [7, 8].map((id) => ({ id, kind: 'Bomber', owner: 0, city: 1, hp: 100 })),
        cities: [{ id: 2, owner: 1, pos: at, hp: 0, walls_hp: 0, population }],
        units: liberated_to === undefined ? [] : [{ ...unit(9, 1, 5), pos: at, hp: 1, occupation_lock: 0 }] } as unknown as PlayerView;
      const client = {
        forecast: () => ({ ...hit(1, 100), garrison: { shielded: false, hp: 1 }, ...(population > 1 ? { spill: { population, population_lost: 1 } } : {}) }),
        assault: () => ({ liberated_to, garrison: { hp_after: guardLeft }, shares: [{ unit: 7, population: guardLeft === 0 && population > 1 ? 1 : 0 }] }),
      } as unknown as Parameters<typeof warForecast>[0];
      return warForecast(client, v, ordered ? [{ type: 'AirStrike', plane: 7, target: at }] : []).forecast(8, at, 'Ranged');
    };
    const shown = (population: number, ordered: boolean, guardLeft = 0) => strikeOutcome(second(population, ordered, guardLeft)!, true);
    expect(shown(2, false)).toBe('Destroys the garrison · −1 population');
    expect(shown(2, true)).toBe('No effect: your other attacks already take it to 1 population');
    expect(shown(3, true)).toBe('−1 population');
    expect(shown(1, true)).toBe("No effect: a strike can't kill the last population");
    // A locked garrison: the city still goes home, and the second Bomber promises nothing more.
    const freed = second(2, true, 0, 0)!;
    expect([freed.liberated_to, freed.spill, freed.bombard]).toEqual([0, undefined, { population: 2, population_lost: 0, earlier: 1 }]);
    // The garrison outlives the other strike, so this one still has it to kill.
    expect(shown(2, true, 40)).toBe('Destroys the garrison · −1 population');
  });
});
