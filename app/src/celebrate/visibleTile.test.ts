import { expect, it } from 'vitest';
import { coverRails, firstWithRoom, nearestWithRoom, visibleTilePoint } from './visibleTile';

const area = { left: 8, top: 8, right: 1432, bottom: 892 };
it('clears the full celebrated tile below a 1440px legendary banner with the shortest pan', () => {
  const point = visibleTilePoint({ x: 720, y: 450 }, 60, area, [
    { left: 384, top: 72, right: 1088, bottom: 486 },
    { left: 1104, top: 72, right: 1424, bottom: 450 },
  ]);
  expect(point).toEqual({ x: 720, y: 546 });
});

it('keeps an already-visible tile stationary, including near a map edge', () => {
  expect(visibleTilePoint({ x: 80, y: 750 }, 60, area, [])).toEqual({ x: 80, y: 750 });
});

it('finds a clear tile on a narrow map between the banner and turn controls, including an offscreen tile', () => {
  const narrow = { left: 8, top: 8, right: 382, bottom: 836 };
  expect(visibleTilePoint({ x: -200, y: -100 }, 48, narrow, [
    { left: 0, top: 0, right: 390, bottom: 352 },
    { left: 8, top: 600, right: 382, bottom: 844 },
  ])).toEqual({ x: 56, y: 400 });
});

it('never chooses a tile under the report or a selection panel, and declines a fully covered map', () => {
  const cover = { left: 0, top: 0, right: 1440, bottom: 900 };
  expect(visibleTilePoint({ x: 720, y: 450 }, 60, area, [cover])).toBeNull();
  expect(visibleTilePoint({ x: 720, y: 450 }, 60, area, [
    { ...cover, right: 368 }, { ...cover, left: 728 }, { ...cover, bottom: 486 },
  ])).toEqual({ x: 668, y: 546 });
});

it('keeps a margin of its own on each side, for a banner that is wide and stands above the tile', () => {
  const report = { left: 0, top: 0, right: 500, bottom: 900 };
  const banner = { left: 120, top: 90, right: 100, bottom: 48 };
  expect(visibleTilePoint({ x: 400, y: 450 }, banner, area, [report])).toEqual({ x: 620, y: 450 });
  expect(visibleTilePoint({ x: 1400, y: 20 }, banner, area, [report])).toEqual({ x: 1332, y: 98 });
});

it('takes a near spot with a little less room before a far corner with all of it', () => {
  // The user's laptop with a Settler selected on the 3D table: its panel, the Settle legend over the minimap, the top bar and the sidebar.
  const laptop = { left: 8, top: 8, right: 992, bottom: 592 }, from = { x: 500, y: 298 };
  const panels = [{ left: 7, top: 62, right: 345, bottom: 368 }, { left: 338, top: 241, right: 662, bottom: 592 }, { left: 0, top: 0, right: 1000, bottom: 65 }, { left: 662, top: 52, right: 1000, bottom: 592 }];
  const spot = (room: number) => visibleTilePoint(from, { left: room, right: room, bottom: room, top: Math.max(room, 80) }, laptop, panels);
  expect(Math.hypot(spot(100)!.x - from.x, spot(100)!.y - from.y)).toBeGreaterThan(250);
  const near = nearestWithRoom(from, 100, 44, spot)!;
  expect(near.x).toBe(500);
  expect(from.y - near.y).toBeLessThan(150);
  // With all the room at hand it takes that, and stays where it is.
  expect(nearestWithRoom(from, 100, 44, (room) => visibleTilePoint(from, room, laptop, []))).toEqual(from);
  expect(nearestWithRoom(from, 100, 44, () => null)).toBeNull();
});

it('takes a tighter place that shows the city\'s banner before a roomier one that shows only its tile', () => {
  // The Age cards lie over the banner, and a panel below leaves too little height for the banner with the most room.
  const from = { x: 500, y: 190 }, laptop = { left: 8, top: 8, right: 992, bottom: 592 };
  const covers = [{ left: 0, top: 0, right: 1000, bottom: 126 }, { left: 0, top: 386, right: 1000, bottom: 600 }];
  const tile = (room: number) => visibleTilePoint(from, { left: room, right: room, top: Math.min(room, 60), bottom: Math.min(room, 60) }, laptop, covers);
  const banner = (room: number) => visibleTilePoint(from, { left: 106, right: 106, top: Math.max(room, 150), bottom: room }, laptop, covers);
  expect(banner(114)).toBeNull();
  expect(tile(114)).toEqual(from);
  const at = firstWithRoom(from, 114, 57, [banner, tile])!;
  expect(at.y - 150).toBeGreaterThanOrEqual(126);
  // Nowhere for the banner: the tile alone.
  expect(firstWithRoom(from, 114, 57, [() => null, tile])).toEqual(from);
  expect(firstWithRoom(from, 114, 57, [() => null])).toBeNull();
});

it('counts the Age cards and Missions apart on the 3D map, so a city under attack finds room beside Missions', () => {
  // The laptop with Lucerne selected: its panel, the minimap, the turn dock, and the alarmed sign round its tile.
  const laptop = { left: 8, top: 8, right: 992, bottom: 592 }, sign = { left: 97, right: 97, top: 128, bottom: 57 };
  const rest = [{ left: 0, top: 0, right: 1000, bottom: 62 }, { left: 6, top: 62, right: 346, bottom: 592 }, { left: 338, top: 376, right: 643, bottom: 594 }, { left: 694, top: 316, right: 994, bottom: 598 }];
  const cards = { left: 476, top: 52, right: 994, bottom: 136 }, missions = { left: 662, top: 122, right: 994, bottom: 218 };
  const place = (covers: typeof rest) => visibleTilePoint({ x: 620, y: 204 }, sign, laptop, [...rest, ...covers]);
  expect(place([{ ...cards, bottom: missions.bottom }])).toBeNull();
  expect(place([cards, missions])).toEqual({ x: 565, y: 264 });
  // Neither transparent wrapper: `.vp`, nor the `.hud-top-right` round it, a child of the seat bar.
  expect(coverRails(true)).toBe('.leader-ribbon, .sidebar-scroll, .hud-bottom-right');
  expect(coverRails(false)).toBe('.vp, .seatbar > *');
});
