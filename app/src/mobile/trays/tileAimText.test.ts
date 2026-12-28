import { describe, expect, it } from 'vitest';
import { tileAim } from './tileAimText';
import type { CityView, PlayerView } from '../../types';

const city = (detail: Record<string, unknown> = {}) => ({
  id: 10, name: 'Bern', owner: 1, pos: { q: 0, r: 0 },
  detail: {
    options: [
      { item: { kind: 'Wonder', building: 'GreatLibrary', tile: { q: 1, r: 0 } }, cost: 200, turns: 20, wonder: { tile: { q: 1, r: 0 }, lost: { food: 2, production: 1, gold: 0, science: 0 } } },
      { item: { kind: 'Wonder', building: 'GreatLibrary', tile: { q: 0, r: 1 } }, cost: 200, turns: 20, wonder: { tile: { q: 0, r: 1 }, lost: { food: 0, production: 0, gold: 0, science: 0 } } },
    ],
    buyable_tiles: [{ tile: { q: 2, r: 0 }, price: 60, ring: 2 }, { tile: { q: 0, r: 2 }, price: 1290, ring: 2 }], ...detail,
  },
}) as unknown as CityView;
const view = (gold: number, c: CityView) => ({
  me: 1, width: 10, height: 10, economy: { gold }, players: [{ id: 1, faction: 'Switzerland' }], cities: [c], units: [], aircraft: [],
  tiles: Array.from({ length: 100 }, (_, i) => (i === 2 ? { terrain: 'Hills', resource: 'Iron' } : { terrain: 'Grassland' })),
}) as unknown as PlayerView;

describe('the phone aim tray', () => {
  it('asks for a tile with the city page price line, then prices the tapped tile and offers Buy', () => {
    const c = city();
    const open = tileAim(view(1226, c), c, { city: 10, building: null, intent: 'tile', preview: null }, [], []);
    expect(open).toMatchObject({ title: 'Tap a priced tile', sub: 'From 60 Gold (you have 1,226)', confirm: null, ready: false });
    const aimed = tileAim(view(1226, c), c, { city: 10, building: null, intent: 'tile', preview: { q: 2, r: 0 } }, [], []);
    expect(aimed).toMatchObject({ title: 'Buy Hills (Iron), 2 tiles E', price: 60, confirm: 'Buy', ready: true, short: false });
    expect(aimed.sub).toMatch(/Production.* · tap the tile again to buy$/);
  });

  it('says how much Gold is missing for a tile the treasury cannot pay, with Buy off', () => {
    const c = city();
    const aimed = tileAim(view(1226, c), c, { city: 10, building: null, intent: 'tile', preview: { q: 0, r: 2 } }, [], []);
    expect(aimed).toMatchObject({ price: 1290, ready: false, short: true, sub: 'You need 64 more Gold' });
  });

  it('names a wonder site and what it gives up, with the placement verb', () => {
    const c = city();
    const open = tileAim(view(0, c), c, { city: 10, building: 'GreatLibrary', intent: 'queue', preview: null }, [], []);
    expect(open).toMatchObject({ title: 'Tap a marked tile for the Library of Alexandria', sub: 'Queue in Bern · 2 tiles to choose from', confirm: null });
    const aimed = tileAim(view(0, c), c, { city: 10, building: 'GreatLibrary', intent: 'build', preview: { q: 1, r: 0 } }, [], []);
    expect(aimed).toMatchObject({ title: 'Library of Alexandria: Grassland, 1 tile E', confirm: 'Build', ready: true, sub: 'Gives up 2 Food, 1 Production · tap the tile again to build' });
    const bare = tileAim(view(0, c), c, { city: 10, building: 'GreatLibrary', intent: 'build', preview: { q: 0, r: 1 } }, [], []);
    expect(bare.sub).toBe('Gives up nothing · tap the tile again to build');
  });
  it('gives up Food alone for Egypt, whose tiles make no Production', () => {
    const c = city(), v = view(0, c);
    v.players[0]!.faction = 'Egypt';
    const aimed = tileAim(v, c, { city: 10, building: 'GreatLibrary', intent: 'build', preview: { q: 1, r: 0 } }, [], []);
    expect(aimed.sub).toBe('Gives up 3 Food · tap the tile again to build');
  });
  it('says which tile holds a wonder\'s progress before one is tapped', () => {
    const c = city();
    Object.assign(c.detail!.options[1]!, { production_stored: 80, production_banked: 60 });
    const open = tileAim(view(0, c), c, { city: 10, building: 'GreatLibrary', intent: 'build', preview: null }, [], []);
    expect(open.sub).toMatch(/^80 of 200 kept on Grassland, 1 tile [NESW]+$/);
    // Tapped, that tile says so; another tile does not.
    const place = { city: 10, building: 'GreatLibrary', intent: 'build' as const };
    const tile = (o: { item: unknown }) => (o.item as { tile: { q: number; r: number } }).tile;
    const [kept, other] = [c.detail!.options[1]!, c.detail!.options.find((o) => o.item.kind === 'Wonder' && o !== c.detail!.options[1])!];
    expect(tileAim(view(0, c), c, { ...place, preview: tile(kept) }, [], []).sub).toMatch(/^80 of 200 kept here · gives up /);
    expect(tileAim(view(0, c), c, { ...place, preview: tile(other) }, [], []).sub).not.toMatch(/kept/);
  });
  it('marks the free tiles of a terrain improvement, then names the tapped one and what it adds', () => {
    const farm = (q: number) => ({ item: { kind: 'Improvement', improvement: 'Farm', tile: { q, r: 0 } }, cost: 30, turns: 5,
      improvement: { gain: { food: 1, production: 0, gold: 0, science: 0 }, resource: null, repair: false } });
    const c = city({ options: [farm(1), farm(2)] });
    const queued = [{ type: 'SetProductionQueue', city: 10, queue: [{ kind: 'Improvement', improvement: 'Farm', tile: { q: 2, r: 0 } }] }] as never;
    const open = tileAim(view(0, c), c, { city: 10, building: null, intent: 'queue', preview: null, improvement: 'Farm' }, queued, []);
    expect(open).toMatchObject({ title: 'Tap a marked tile for the Farm', sub: 'Queue in Bern · 1 tile to choose from', confirm: null, ready: false });
    const aimed = tileAim(view(0, c), c, { city: 10, building: null, intent: 'build', preview: { q: 1, r: 0 }, improvement: 'Farm' }, [], []);
    expect(aimed).toMatchObject({ confirm: 'Build', ready: true });
    expect(aimed.title).toMatch(/^Farm: /);
    expect(aimed.sub).toMatch(/^Adds .*Food.* · tap the tile again to build$/);
  });
});
