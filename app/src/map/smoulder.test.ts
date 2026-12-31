import { expect, it } from 'vitest';
import type { CityView } from '../types';
import { smoulderVisible } from './smoulder';

const city = { id: 1, pos: { q: 0, r: 0 }, visible: true, hp: 97, max_hp: 100 } as CityView;
const camera = { x: 0, y: 0, zoom: 1 };

it('shows only when damaged-city smoke can actually be drawn', () => {
  expect(smoulderVisible(city, city.hp, camera, 1000, 600)).toBe(true);
  expect(smoulderVisible(city, city.hp, camera, 1000, 600)).toBe(true);
  expect(smoulderVisible({ ...city, hp: 98 }, { ...city, hp: 98 }.hp, camera, 1000, 600)).toBe(false);
  expect(smoulderVisible({ ...city, visible: false }, { ...city, visible: false }.hp, camera, 1000, 600)).toBe(false);
  expect(smoulderVisible({ ...city, max_hp: 0 }, { ...city, max_hp: 0 }.hp, camera, 1000, 600)).toBe(false);
  expect(smoulderVisible(city, city.hp, { ...camera, zoom: 0.5 }, 1000, 600)).toBe(false);
  expect(smoulderVisible(city, city.hp, { ...camera, x: 2000 }, 1000, 600)).toBe(false);
  expect(smoulderVisible(city, city.hp, { ...camera, y: 2000 }, 1000, 600)).toBe(false);
  expect(smoulderVisible(city, 100, camera, 1000, 600)).toBe(false);
});
