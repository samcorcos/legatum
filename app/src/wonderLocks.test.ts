import { describe, expect, it } from 'vitest';
import { lockedWonders, otherWonderSite, yamRelayHint } from './wonderLocks';
import type { CityView, PlayerView } from './types';

const city = (id: number, o: { buildings?: string[]; producing?: unknown; options?: unknown[]; owner?: number } = {}) => ({
  id, name: `C${id}`, owner: o.owner ?? 0,
  detail: { buildings: o.buildings ?? [], producing: o.producing ?? null, production_queue: [], options: o.options ?? [] },
}) as unknown as CityView;
const view = (cities: CityView[], o: { known?: string[]; works?: unknown[]; faction?: string; halls?: unknown[] } = {}) => ({
  me: 0, players: [{ id: 0, faction: o.faction ?? 'Sparta' }], cities, research: { known: o.known ?? [] }, great_works: o.works ?? [], courier_halls: o.halls,
}) as unknown as PlayerView;

describe('locked world wonders', () => {
  it('lists each wonder the city cannot start with why: a technology, a building here, or no tile', () => {
    const c = city(1);
    const locked = lockedWonders(view([c], { known: ['Masonry', 'Philosophy'] }), c);
    expect(locked.find((w) => w.building === 'MaribDam')).toMatchObject({ cost: 360, blocker: 'No eligible owned land tile within 3 tiles of this city.' });
    expect(locked.find((w) => w.building === 'GreatLibrary')!.blocker).toBe('Build Library in this city first.');
    expect(lockedWonders(view([c]), c).find((w) => w.building === 'MaribDam')!.blocker).toMatch(/^Needs /);
  });

  it('leaves out a wonder the city can place, one built anywhere, and every one once this empire has built its own', () => {
    const c = city(1, { options: [{ item: { kind: 'Wonder', building: 'MaribDam', tile: { q: 1, r: 0 } } }] });
    const names = (v: PlayerView) => lockedWonders(v, c).map((w) => w.building);
    expect(names(view([c]))).not.toContain('MaribDam');
    expect(names(view([c], { works: [{ player: 3, completed: 'GrandCanal' }] }))).not.toContain('GrandCanal');
    expect(names(view([c], { works: [{ player: 0, completed: 'GrandCanal' }] }))).toEqual([]);
  });

  it('says another of your cities holds the one wonder slot', () => {
    const here = city(1), there = city(2, { producing: { kind: 'Wonder', building: 'GrandCanal', tile: { q: 0, r: 0 } } });
    const v = view([here, there]);
    expect(otherWonderSite(v, here)).toMatchObject({ building: 'GrandCanal', now: true });
    expect(lockedWonders(v, here).every((w) => w.blocker === 'A world wonder is already being built or queued in C2.')).toBe(true);
  });
});

describe('the Yam Relay Station line', () => {
  it('says where the Station stands or is being built, and nothing when the city offers it or is not Mongol', () => {
    const here = city(1), there = city(2);
    expect(yamRelayHint(view([here, there], { faction: 'Mongols', halls: [{ of: 0, holder: 0, city: 2 }] }), here)).toBe('The Yam Relay Station already stands in C2.');
    expect(yamRelayHint(view([here, there], { faction: 'Mongols', halls: [{ of: 0, holder: 4, city: 2 }] }), here)).toBe('The Yam Relay Station stands in C2; retake the city instead.');
    const building = city(2, { producing: { kind: 'Wonder', building: 'YamRelayStation', tile: { q: 0, r: 0 } } });
    expect(yamRelayHint(view([here, building], { faction: 'Mongols' }), here)).toBe('The Yam Relay Station is already being built in C2.');
    expect(yamRelayHint(view([here], { faction: 'Mongols' }), here)).toBe('No eligible tile is available for the Yam Relay Station here.');
    const offers = city(1, { options: [{ item: { kind: 'Wonder', building: 'YamRelayStation', tile: { q: 1, r: 0 } } }] });
    expect(yamRelayHint(view([offers], { faction: 'Mongols' }), offers)).toBeNull();
    expect(yamRelayHint(view([here]), here)).toBeNull();
  });
});
