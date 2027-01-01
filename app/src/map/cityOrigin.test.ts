import { CITY_TIERS } from './cityArt';
import { cityRow, townLook } from './cityOrigin';
import { ownerColor } from './unitModel';
import { expect, it } from 'vitest';
import type { PlayerView } from '../types';

const scene = () => ({
  me: 0, width: 10, height: 9, players: [{id:0, faction:'Byzantium', era:1}],
  tiles: Array.from({length:90}, (_,i) => ({terrain:'Grassland', visible:true, explored:true, owner:i===44?0:null})),
  cities: [{id:14, pos:{q:2,r:4}, owner:0, visible:true, population:13, hp:100, max_hp:100, walls:true, walls_level:2, walls_hp:100}],
}) as unknown as PlayerView;

it('says which Walls stand and which are being built', () => {
  const v = scene(), walls = (patch: object) => cityRow(v, { ...v.cities[0], ...patch }, 44)?.[5];
  expect(walls({ walls: false })).toBe(0);
  expect([1, 2, 3, 4, 8].map((walls_level) => walls({ walls_level }))).toEqual([1, 2, 3, 4, 4]);
  expect(walls({ walls: false, walls_building: true })).toBe(5);
  expect(walls({ walls_building: true })).toBe(2);
  const stages = (standing: boolean) => [1, 2, 3].map((constantinople_walls_stage) => walls({ constantinople_walls_stage, walls: standing }));
  expect([...stages(false), ...stages(true)]).toEqual([6, 7, 8, 10, 11, 12]);
  expect(walls({ constantinople_walls: true })).toBe(9);
  // Breached: the town stands without its ring.
  expect(walls({ constantinople_walls: true, walls: false, walls_level: 0, walls_hp: 0 })).toBe(0);
});

it('burns further all the way to its fall, and a remembered town as it was last seen', () => {
  const v = scene(), burnt = (hp: number, visible = true) => cityRow(v, { ...v.cities[0], hp, visible }, 44)?.[7];
  expect([100, 98, 97, 65, 64, 50, 35, 34, 10, 9, 1, 0].map((hp) => burnt(hp))).toEqual([0, 0, 1, 1, 2, 2, 2, 3, 3, 4, 4, 4]);
  expect(burnt(30, false)).toBe(3);
});

it('knows a remembered town by what the view holds, and nothing of one on unexplored land', () => {
  const v = scene();
  v.tiles[44].visible = false;
  expect(cityRow(v, { ...v.cities[0], visible: false }, 44)).toEqual([44, 14, 3, 1, 'Byzantium', 2, 0, 0, ownerColor(v, 0), 13]);
  v.tiles[44].explored = false;
  expect(cityRow(v, v.cities[0], 44)).toBeUndefined();
});

it('gives the marks the age and size it sends the renderer', () => {
  const v = scene(), c = v.cities[0]!;
  for (const [era, population, look] of [[1, 3, { age: 0, size: 'hamlet' }], [6, 8, { age: 5, size: 'city' }], [9, 30, { age: 8, size: 'metropolis' }]] as const) {
    v.players[0]!.era = era;
    const row = cityRow(v, { ...c, population }, 44)!, as = townLook(v, { ...c, population });
    expect(as).toEqual({ ...look, walled: true });
    expect([row[2], row[3]]).toEqual([CITY_TIERS.indexOf(as.size), as.age + 1]);
  }
  expect(townLook(v, { ...c, walls: false }).walled).toBe(false);
  expect(townLook(v, { ...c, walls: false, walls_building: true }).walled).toBe(true);
});
