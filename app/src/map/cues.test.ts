import { expect, it } from 'vitest';
import { battleCues, cueSpot, cuesAt, CUE_FADE_MS, CUE_HOLD_MS } from './cues';
import type { Event, PlayerView } from '../types';

const view = {
  team: 0,
  players: [{ id: 0, team: 0 }, { id: 2, team: 1 }],
  units: [{ id: 7, owner: 0, pos: { q: 3, r: 3 } }],
} as unknown as PlayerView;
const battle = (over: Partial<Extract<Event, { type: 'Battle' }>>) => ({
  type: 'Battle', attacker: 7, attacker_owner: 0, defender: { kind: 'Unit', unit: 9, owner: 2, unit_kind: 'Scout' }, at: { q: 4, r: 3 },
  damage_to_attacker: 6, damage_to_defender: 31, ...over,
}) as Event;

it('marks damage on both hexes, in the colour of who lost it', () => {
  const cues = battleCues([battle({})], view);
  expect(cues).toEqual([
    expect.objectContaining({ hex: { q: 4, r: 3 }, text: '−31', tone: 'good' }),
    expect.objectContaining({ hex: { q: 3, r: 3 }, text: '−6', tone: 'bad' }),
  ]);
});

it('a destroyed unit replaces the damage number on its hex', () => {
  const cues = battleCues([battle({}), { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Scout', at: { q: 4, r: 3 } } as Event], view);
  expect(cues.find((c) => c.hex.q === 4)).toMatchObject({ text: 'Destroyed', tone: 'good' });
});

it('holds, then fades out, and never drifts with reduced motion', () => {
  const cues = battleCues([battle({})], view);
  expect(cuesAt(cues, 1000, false)[0].alpha).toBe(1);
  expect(cuesAt(cues, CUE_HOLD_MS + CUE_FADE_MS / 2, false)[0].alpha).toBeCloseTo(0.5);
  expect(cuesAt(cues, CUE_HOLD_MS + CUE_FADE_MS + 1, false)).toEqual([]);
  expect(cuesAt(cues, 2000, true)[0].rise).toBe(0);
});

it('a city shot marks only the unit it hit', () => {
  const cues = battleCues([battle({ attacker: { city: 7 }, damage_to_attacker: 0 })], view);
  expect(cues).toEqual([expect.objectContaining({ hex: { q: 4, r: 3 }, text: '−31', tone: 'good' })]);
});

it('a bombarding hit marks the population it killed, and the last one marks the city destroyed', () => {
  const city = { kind: 'City', city: 3, owner: 2 } as unknown as Extract<Event, { type: 'Battle' }>['defender'];
  const hit = battle({ defender: city, damage_to_attacker: 0, damage_to_defender: 0 });
  const bombarded = { type: 'CityBombarded', city: 3, owner: 2, by: 0, at: { q: 4, r: 3 }, population_lost: 1, population_left: 2 } as Event;
  expect(battleCues([hit, bombarded], view)).toEqual([expect.objectContaining({ hex: { q: 4, r: 3 }, text: '−1 population', tone: 'good' })]);
  const razed = { type: 'CityRazed', city: 3, from: 2, by: 0, at: { q: 4, r: 3 }, bombed: true } as Event;
  expect(battleCues([hit, razed], view)).toEqual([expect.objectContaining({ text: 'Destroyed', tone: 'good' })]);
});

it('each figure belongs to the living unit that lost the health, wherever it now stands', () => {
  // The Scout fell back a tile and the attacker took its place: two figures, not one under the wrong unit.
  const after = { ...view, units: [{ id: 7, owner: 0, pos: { q: 4, r: 3 } }, { id: 9, owner: 2, pos: { q: 5, r: 3 } }] } as unknown as PlayerView;
  expect(battleCues([battle({})], after).map((c) => [c.unit, c.text])).toEqual([[9, '−31'], [7, '−6']]);
  // A city's loss and a fallen unit belong to their tile.
  const city = { kind: 'City', city: 3, owner: 2 } as unknown as Extract<Event, { type: 'Battle' }>['defender'];
  expect(battleCues([battle({ defender: city })], after)[0].unit).toBeNull();
});

it('a figure keeps clear of the banner, and of the unit it is about', () => {
  const size = 18, hexPx = 43, tile = { x: 100, y: 100 };
  // Over the unit as drawn, lunge and all.
  expect(cueSpot(size, hexPx, tile, { x: 120, y: 90, inCity: false }, undefined)).toEqual({ x: 120, y: 90 - hexPx * 0.95 });
  // Above the city's whole banner block.
  expect(cueSpot(size, hexPx, tile, undefined, { y: 40 }).y + size / 2).toBeLessThan(40);
  // Below a unit inside a city: its token ends about half a hex under its centre, and the figure drifts up 10 px.
  expect(cueSpot(size, hexPx, tile, { x: 100, y: 113, inCity: true }, { y: 40 }).y - size / 2 - 10).toBeGreaterThan(113 + hexPx * 0.5);
  expect(cueSpot(size, hexPx, tile, undefined, undefined)).toEqual({ x: 100, y: 100 - hexPx * 0.95 });
});
