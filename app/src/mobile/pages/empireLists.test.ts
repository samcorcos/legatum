import { describe, expect, it } from 'vitest';
import { armyList, citySort, citySorts, doingOf, needYou, nextArmySort, nextCitySort, sortArmy, sortCityList, type CityListRow } from './empireLists';
import type { CityRow } from '../../citiesOverview';
import type { Order, PlayerView, ProductionItem } from '../../types';

const unit = (id: number, kind: string, extra: Record<string, unknown> = {}) => ({ id, owner: 1, kind, hp: 100, fortify: 0, pos: { q: 0, r: 0 }, ...extra });
const view = () => ({
  me: 1, width: 10, height: 10, players: [{ id: 1, faction: 'Switzerland' }],
  cities: [{ id: 10, name: 'Bern', owner: 1, pos: { q: 0, r: 0 } }],
  units: [unit(1, 'Musketman'), unit(2, 'Spearman', { hp: 40, fortify: 1, pos: { q: 2, r: 0 } }), unit(3, 'Scout', { owner: 2 }), unit(4, 'Archer', { name: 'Old Guard', level: 6, pos: { q: 9, r: 9 } })],
  aircraft: [{ id: 7, owner: 1, kind: 'Fighter', city: 10, hp: 80 }],
  economy: { gold: 500 }, research: { known: [] }, supply: [],
  tiles: Array.from({ length: 100 }, () => ({ owner: 1 })),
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

describe('the phone city list: what needs you', () => {
  const castle = { kind: 'Building', building: 'Castle' } as unknown as ProductionItem;
  const granary = { kind: 'Building', building: 'Granary' } as ProductionItem;
  const row = (id: number, name: string, now: { item: ProductionItem | null; name: string; status: string }, automated = false): CityListRow =>
    ({ row: { id, name, production: 10 - id } as unknown as CityRow, doing: doingOf(now, automated, false) });
  const rows = [
    row(1, 'Bern', { item: castle, name: 'Castle', status: '3 turns' }),
    row(2, 'Thun', { item: castle, name: 'Castle', status: 'No output' }),
    row(3, 'Lucerne', { item: granary, name: 'Granary', status: 'Waiting: starts at turn end' }),
    row(4, 'Biel', { item: null, name: '', status: '' }),
    row(5, 'Basel', { item: castle, name: 'Castle', status: '8 turns' }),
    row(6, 'Zug', { item: null, name: '', status: '' }, true),
  ];

  it('names the Royal Tomb without asking the player to restart the build', () => {
    const now = { item: granary, name: 'Royal Granary', status: 'Waits for the Royal Tomb' };
    expect(doingOf(now, false, true)).toMatchObject({ text: 'Royal Granary · Waits for the Royal Tomb', turns: null, bad: false });
  });

  it('draws red exactly the cities that need you, and counts those', () => {
    expect(rows.map((r) => r.doing)).toMatchObject([
      { text: 'Castle', turns: 3, bad: false },
      { text: 'Castle · No output', bad: true },
      { text: 'Granary · starts at turn end', bad: false },
      { text: 'Idle', bad: true },
      { turns: 8, bad: false },
      { text: 'Automated', bad: false },
    ]);
    expect(needYou(rows)).toBe(2);
  });

  it('puts the red rows first under Needs you, then the soonest done', () => {
    expect(sortCityList(rows, 'build').map((r) => r.row.name)).toEqual(['Biel', 'Thun', 'Bern', 'Basel', 'Lucerne', 'Zug']);
  });

  it('uses disposition, outpost, and province status without false Idle alerts', () => {
    const empty = { item: null, name: '', status: '' };
    expect(doingOf(empty, false, false, { disposition: 'Pending', pendingDisposition: null })).toEqual({ item: null, text: 'Choose disposition', turns: null, bad: true });
    expect(doingOf(empty, false, false, { disposition: 'Pending', pendingDisposition: 'Occupy' })).toEqual({ item: null, text: 'Occupy', turns: null, bad: false });
    expect(doingOf(empty, false, false, { disposition: 'Occupied', pendingDisposition: null })).toEqual({ item: null, text: 'Outpost', turns: null, bad: false });
    expect(doingOf(empty, false, false, { disposition: 'Occupied', pendingDisposition: null, occupied: true })).toEqual({ item: null, text: 'Occupied', turns: null, bad: false });
    expect(doingOf(empty, false, false, { disposition: 'Occupied', pendingDisposition: 'Annex' })).toEqual({ item: null, text: 'Annex', turns: null, bad: false });
    expect(doingOf(empty, false, false, { disposition: 'Annexed', provinceManaged: true })).toEqual({ item: null, text: 'Province', turns: null, bad: false });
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

  it('offers a unit\'s upgrade it can take now on its row, and keeps it pressed once queued', () => {
    const v = view();
    Object.assign(v.units[0]!, { upgrade_to: 'Spearman', upgrade_cost: 120 });
    const row = armyList(v, []).find((r) => r.id === 1)!;
    expect(row.upgrade).toMatchObject({ to: 'Spearman', cost: 120, queued: false });
    const queued = armyList(v, [row.upgrade!.offer.order]).find((r) => r.id === 1)!;
    expect(queued.upgrade).toMatchObject({ queued: true });
    // One it cannot afford offers nothing on the row (the unit's card says why).
    Object.assign(v.units[0]!, { upgrade_cost: 900 });
    expect(armyList(v, []).find((r) => r.id === 1)!.upgrade).toBeNull();
  });

  it('sorts what needs you first, the most hurt first, or by era, the oldest first', () => {
    const rows = armyList(view(), []);
    expect(sortArmy(rows, 'idle')[0]?.status).toBe('Idle');
    expect(sortArmy(rows, 'health')[0]?.id).toBe(2);
    expect(sortArmy(rows, 'name').map((r) => r.name)).toEqual([...rows.map((r) => r.name)].sort());
    expect(nextArmySort('name')).toBe('idle');
  });
});
