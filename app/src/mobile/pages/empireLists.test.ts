import { describe, expect, it } from 'vitest';
import { armyList, citySort, citySorts, nextArmySort, nextCitySort, sortArmy } from './empireLists';
import type { Order, PlayerView } from '../../types';

const unit = (id: number, kind: string, extra: Record<string, unknown> = {}) => ({ id, owner: 1, kind, hp: 100, fortify: 0, pos: { q: 0, r: 0 }, ...extra });
const view = () => ({
  me: 1, width: 10, height: 10, players: [{ id: 1, faction: 'Switzerland' }],
  cities: [{ id: 10, name: 'Bern', owner: 1, pos: { q: 0, r: 0 } }],
  units: [unit(1, 'Musketman'), unit(2, 'Spearman', { hp: 40, fortify: 1, pos: { q: 2, r: 0 } }), unit(3, 'Scout', { owner: 2 }), unit(4, 'Archer', { name: 'Old Guard', level: 6, pos: { q: 9, r: 9 } })],
  aircraft: [{ id: 7, owner: 1, kind: 'Fighter', city: 10, hp: 80 }],
}) as unknown as PlayerView;

describe('the phone city list sort', () => {
  it('steps through one key at a time, in each key natural direction, skipping Gold for a people without it', () => {
    expect(nextCitySort('production', false)).toBe('population');
    expect(nextCitySort('name', false)).toBe('production');
    expect(citySorts(true).map((s) => s.key)).not.toContain('gold');
    expect(nextCitySort('food', true)).toBe('science');
    expect(citySort('production')).toEqual({ key: 'production', dir: 'desc' });
    expect(citySort('name')).toEqual({ key: 'name', dir: 'asc' });
    expect(citySort('build')).toEqual({ key: 'build', dir: 'asc' });
  });
});

describe('the phone army list', () => {
  it('has a row per unit and aircraft of yours, with its status and where it is', () => {
    const rows = armyList(view(), []);
    expect(rows.map((r) => r.id)).toEqual([1, 2, 4, 7]);
    expect(rows.find((r) => r.id === 1)).toMatchObject({ status: 'Idle', where: 'In Bern', air: false, named: null });
    expect(rows.find((r) => r.id === 2)).toMatchObject({ status: 'Fortified', where: '2 tiles E of Bern' });
    expect(rows.find((r) => r.id === 4)).toMatchObject({ named: 'Old Guard', where: null, level: 6 });
    expect(rows.find((r) => r.id === 7)).toMatchObject({ air: true, status: 'At base', where: 'In Bern' });
    const ordered: Order[] = [{ type: 'MoveUnit', unit: 1, to: { q: 1, r: 0 } } as Order];
    expect(armyList(view(), ordered).find((r) => r.id === 1)?.status).toBe('Order queued');
  });

  it('sorts what needs you first, the most hurt first, or the oldest first', () => {
    const rows = armyList(view(), []);
    expect(sortArmy(rows, 'idle')[0]?.status).toBe('Idle');
    expect(sortArmy(rows, 'health')[0]?.id).toBe(2);
    expect(sortArmy(rows, 'name').map((r) => r.name)).toEqual([...rows.map((r) => r.name)].sort());
    expect(nextArmySort('name')).toBe('idle');
  });
});
