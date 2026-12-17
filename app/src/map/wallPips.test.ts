import { describe, expect, it } from 'vitest';
import { bannerSpec } from './render';
import { wallPipLayout } from './sprites';
import { MAX_WALL_UPGRADES } from '../data';
import type { CityView, PlayerView } from '../types';

// #2103: the banner shows how many Walls upgrades a city has, for your own cities and the rivals' you can see.
const view = { me: 0, team: 0, players: [{ id: 0, team: 0, faction: 'India', capitals_taken: [] }, { id: 1, team: 1, faction: 'Germany', capitals_taken: [] }] } as unknown as PlayerView;
const city = (owner: number, extra: Partial<CityView> = {}) =>
  ({ id: owner + 1, owner, name: 'Delhi', population: 4, visible: true, walls: true, walls_level: 3, is_capital: false, ...extra }) as CityView;

describe('Walls upgrades on the city banner (#2103)', () => {
  it('carries the upgrade count for your own walled city and a visible rival one', () => {
    expect(bannerSpec(view, city(0, { walls_upgrades: 3 }), null, false)).toMatchObject({ wallTier: 3, wallUpgrades: 3 });
    expect(bannerSpec(view, city(1, { walls_upgrades: 5 }), null, false)).toMatchObject({ wallTier: 3, wallUpgrades: 5 });
  });

  it('adds nothing for Walls with no upgrades, or a city without Walls', () => {
    expect(bannerSpec(view, city(0, { walls_upgrades: 0 }), null, false).wallUpgrades).toBeUndefined();
    expect(bannerSpec(view, city(0, { walls: false, walls_level: 0, walls_upgrades: 2 }), null, false).wallUpgrades).toBeUndefined();
  });

  it('draws one whole-pixel pip per possible upgrade, and none before the first', () => {
    expect(wallPipLayout(0, 14).width).toBe(0);
    for (const fs of [9, 11, 13.5, 16]) {
      const p = wallPipLayout(2, fs);
      expect(p.count).toBe(MAX_WALL_UPGRADES);
      expect(Number.isInteger(p.size) && Number.isInteger(p.gap)).toBe(true);
      expect(p.size).toBeGreaterThanOrEqual(4);
      expect(p.gap).toBeGreaterThanOrEqual(2);
      expect(p.width).toBe(p.count * p.size + (p.count - 1) * p.gap);
    }
  });
});

describe('Walls tip first sentence (#2103)', async () => {
  const { wallsBarLine } = await import('../format');
  it('puts the bar first, with the level and upgrades in brackets', () => {
    expect(wallsBarLine(city(0, { walls_level: 2, walls_upgrades: 2, walls_hp: 130, walls_max_hp: 180 }))).toBe('Walls 130 of 180 (level II, 2 of 5 upgrades).');
    expect(wallsBarLine(city(0, { walls_level: 1, walls_upgrades: 0, walls_hp: 100, walls_max_hp: 100 }))).toBe('Walls 100 of 100 (level I, 0 of 5 upgrades).');
    expect(wallsBarLine(city(0, { walls_upgrades: 1, walls_hp: 90, walls_max_hp: 120 }), 'Castrum')).toBe('Castrum 90 of 120 (level III, 1 of 5 upgrades).');
    expect(wallsBarLine(city(0, { walls: false, walls_hp: 0, walls_max_hp: 0 }))).toBe('');
  });
  it('keeps the Walls tip rule to one sentence when the bar is full', async () => {
    const { wallsBarRule } = await import('../format');
    expect(wallsBarRule(city(0, { walls_hp: 200, walls_max_hp: 200 }))).toBe('Hits land on the Walls first.');
  });
  it('swaps the rule for the repair status when the Walls are damaged, so the tip stays at two sentences', async () => {
    const { wallsBarRule } = await import('../format');
    const hurt = city(0, { walls_hp: 150, walls_max_hp: 200, detail: { walls_repair_blocked: true } as never });
    expect(wallsBarRule(hurt)).toBe('Repair paused: an enemy military unit is next to the city.');
  });
});
