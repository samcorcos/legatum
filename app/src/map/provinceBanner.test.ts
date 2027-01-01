import { expect, it } from 'vitest';
import type { CityView, Order, PlayerView } from '../types';
import { cityPlansFor } from './orderMarks';
import { runsItself } from '../provinces';

it('stops calling a city a province’s on the map once you run it', () => {
  const y = { total: { food: 8, production: 5, gold: 2, science: 0 }, sources: [] };
  const city = { id: 3, owner: 0, population: 4, pos: { q: 0, r: 0 }, detail: { province: 1, governed: true, producing: { kind: 'Project', project: 'Gold' }, options: [], production_queue: [],
    yields: y, idle_yields: y, normal_speed: { yields: y, turns: null }, food_stored: 0, growth_threshold: 9, resistance: 0 } } as unknown as CityView;
  const view = { me: 0, cities: [city], players: [{ id: 0, faction: 'Rome' }], tiles: [] } as unknown as PlayerView;
  const run: Order = { type: 'RunByHand', city: 3 };
  const planned = cityPlansFor(view, [run]).get(3)!.city;
  expect(planned.detail!.producing).toBeNull();
  expect(runsItself(view, planned)).toBe(false);
  expect(cityPlansFor(view, []).has(3)).toBe(false);
});
