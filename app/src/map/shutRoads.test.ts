import { expect, it } from 'vitest';
import { hexAt } from '../hex';
import type { Event, PlayerView } from '../types';
import { shutTiles } from './shutRoads';

const hex = (i: number) => hexAt(i, 16);
const unit = (owner: number, tile: number, more: object = {}) => ({ id: tile, kind: 'Spearman', owner, pos: hex(tile), hp: 100, military: true, ...more });
const town = (id: number, owner: number, tile: number, more: object = {}) => ({ id, owner, pos: hex(tile), ...more });
const war = (a: number, b: number, more: object = {}) => ({ a, b, state: 'War', guarantee_until: 0, ...more });
/** Seat 0 at War with seat 1 and at Peace with seat 2. Its town stands on tile 70, one of seat 2 on tile 100. */
function view(units: object[], more: object = {}): PlayerView {
  return {
    width: 16, height: 9, me: 0, team: 0, turn: 4,
    tiles: Array.from({ length: 144 }, () => ({ visible: true, explored: true, terrain: 'Grassland' })),
    players: [0, 1, 2].map((id) => ({ id, team: id, faction: ['Rome', 'Mongols', 'Sparta'][id], era: 2 })),
    diplomacy: { met: [0, 1, 2], relations: [war(0, 1)] }, cities: [town(1, 0, 70), town(2, 2, 100)], units, ...more,
  } as unknown as PlayerView;
}
const battle = (at: number, from: number | null, more: object = {}) => ({ type: 'Battle', at: hex(at), attacker_at: from === null ? null : hex(from), ...more }) as unknown as Event;

it('closes a town with an enemy army in sight beside it, and no other', () => {
  expect(shutTiles(view([unit(1, 71)]), [])).toEqual([70]);
  expect(shutTiles(view([unit(1, 72)]), []), 'two tiles away').toEqual([]);
  expect(shutTiles(view([unit(2, 71)]), []), 'at Peace').toEqual([]);
  expect(shutTiles(view([unit(1, 71, { military: false })]), []), 'a Settler').toEqual([]);
  expect(shutTiles(view([unit(1, 101)]), []), 'a town that is not at War with it').toEqual([]);
});

it('does not act on a War that is only queued, or on that of an empire nobody has met', () => {
  expect(shutTiles(view([unit(2, 71)], { diplomacy: { met: [0, 1, 2], relations: [war(0, 2, { queued: true })] } }), [])).toEqual([]);
  expect(shutTiles(view([unit(1, 101)], { diplomacy: { met: [0, 1], relations: [war(1, 2)] } }), [])).toEqual([]);
});

it('closes the hexes of a fight, and the town it was beside', () => {
  expect(shutTiles(view([]), [battle(30, 31)])).toEqual([30, 31]);
  expect(shutTiles(view([]), [battle(71, 72)])).toEqual([70, 71, 72]);
  expect(shutTiles(view([]), [battle(70, null)]), 'an attacker nobody saw').toEqual([70]);
  expect(shutTiles(view([]), [battle(70, 5, { air_strike: true })]), 'not the home of the aircraft').toEqual([70]);
});

it('closes a town attacked last turn, taken or razed', () => {
  expect(shutTiles(view([], { cities: [town(1, 0, 70, { detail: { attacked_last_turn: true } })] }), [])).toEqual([70]);
  expect(shutTiles(view([]), [{ type: 'CityCaptured', city: 2, from: 2, to: 1 } as unknown as Event])).toEqual([100]);
  expect(shutTiles(view([], { cities: [] }), [{ type: 'CityRazed', city: 9, at: hex(40) } as unknown as Event])).toEqual([40]);
});

it('says nothing of a hex the seat has not explored', () => {
  const dark = view([]);
  dark.tiles[31]!.explored = false;
  expect(shutTiles(dark, [battle(30, 31)])).toEqual([30]);
});
