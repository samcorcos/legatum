import { describe, expect, it } from 'vitest';
import { tileBuyShortReason, tileBuyState } from './cityTileBuy';
import type { CityView, Order, PlayerView } from './types';

const city = (detail: Record<string, unknown> = {}) => ({
  id: 10, name: 'Bern', owner: 1, pos: { q: 0, r: 0 },
  detail: { options: [{ item: { kind: 'Unit', unit: 'Spearman' }, cost: 40, buy_cost: 80, turns: 10 }], buyable_tiles: [{ tile: { q: 2, r: 0 }, price: 60, ring: 2 }, { tile: { q: 0, r: 2 }, price: 90, ring: 2 }], ...detail },
}) as unknown as CityView;
const view = (gold: number, c: CityView) => ({
  me: 1, width: 10, height: 10, economy: { gold }, players: [{ id: 1, faction: 'Switzerland' }], cities: [c], units: [], aircraft: [],
  tiles: Array.from({ length: 100 }, (_, i) => (i === 2 ? { terrain: 'Hills', resource: 'Iron' } : { terrain: 'Grassland' })),
}) as unknown as PlayerView;

describe('Buy a tile', () => {
  it('opens the map when a tile is affordable, from the cheapest price', () => {
    const c = city();
    expect(tileBuyState(c, view(100, c), [], [])).toMatchObject({ reason: null, cheapest: 60, queued: null });
  });

  it('says how much Gold is missing, or that there is no free tile', () => {
    const c = city();
    expect(tileBuyState(c, view(40, c), [], []).reason).toBe('Need 20 more Gold');
    const none = city({ buyable_tiles: [] });
    expect(tileBuyState(none, view(400, none), [], []).reason).toBe('No free tile in reach');
  });

  it('names the queued tile with its price, and a queued item purchase blocks it', () => {
    const c = city();
    const tile: Order[] = [{ type: 'BuyTile', city: 10, tile: { q: 2, r: 0 } }];
    expect(tileBuyState(c, view(100, c), tile, []).queued).toMatchObject({ price: 60, what: 'Hills (Iron), 2 tiles E', goldBefore: 100 });
    const item: Order[] = [{ type: 'BuyItem', city: 10, item: { kind: 'Unit', unit: 'Spearman' } }];
    expect(tileBuyState(c, view(400, c), item, []).reason).toBe('Cancel the Spearman purchase first');
  });

  it('shortens the core refusals', () => {
    expect(tileBuyShortReason('This city already bought a tile this turn')).toBe('Already bought this turn');
    expect(tileBuyShortReason('Occupied cities buy nothing')).toBe('Occupied');
  });
});
