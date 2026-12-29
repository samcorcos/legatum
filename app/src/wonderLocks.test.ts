import { describe, expect, it } from 'vitest';
import { otherWonderSite, yamRelayHint } from './wonderLocks';
import type { CityView, PlayerView } from './types';

const city = (id: number, o: { buildings?: string[]; producing?: unknown; options?: unknown[]; owner?: number } = {}) => ({
  id, name: `C${id}`, owner: o.owner ?? 0,
  detail: { buildings: o.buildings ?? [], producing: o.producing ?? null, production_queue: [], options: o.options ?? [] },
}) as unknown as CityView;
const view = (cities: CityView[], o: { known?: string[]; works?: unknown[]; faction?: string; halls?: unknown[] } = {}) => ({
  me: 0, players: [{ id: 0, faction: o.faction ?? 'Sparta' }], cities, research: { known: o.known ?? [] }, great_works: o.works ?? [], courier_halls: o.halls,
}) as unknown as PlayerView;

describe('the one world wonder', () => {
  it('says another of your cities holds the one wonder slot', () => {
    const here = city(1), there = city(2, { producing: { kind: 'Wonder', building: 'GrandCanal', tile: { q: 0, r: 0 } } });
    const v = view([here, there]);
    expect(otherWonderSite(v, here)).toMatchObject({ building: 'GrandCanal', now: true });
  });
});

describe('the Yam Relay Station line', () => {
  it('says where the Station stands or is being built, and nothing when the city offers it or is not Mongol', () => {
    const here = city(1), there = city(2);
    expect(yamRelayHint(view([here, there], { faction: 'Mongols', halls: [{ of: 0, holder: 0, city: 2 }] }), here)).toBe('The Yam Relay Station already stands in C2.');
    expect(yamRelayHint(view([here, there], { faction: 'Mongols', halls: [{ of: 0, holder: 4, city: 2 }] }), here)).toBe('The Yam Relay Station stands in C2; retake the city instead.');
    const building = city(2, { producing: { kind: 'Wonder', building: 'YamRelayStation', tile: { q: 0, r: 0 } } });
    expect(yamRelayHint(view([here, building], { faction: 'Mongols' }), here)).toBe('The Yam Relay Station is already being built in C2.');
    expect(yamRelayHint(view([here], { faction: 'Mongols' }), here)).toBe('No tile here can hold the Yam Relay Station.');
    const offers = city(1, { options: [{ item: { kind: 'Wonder', building: 'YamRelayStation', tile: { q: 1, r: 0 } } }] });
    expect(yamRelayHint(view([offers], { faction: 'Mongols' }), offers)).toBeNull();
    expect(yamRelayHint(view([here]), here)).toBeNull();
  });
});
