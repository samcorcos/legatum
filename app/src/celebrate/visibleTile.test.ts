import { expect, it } from 'vitest';
import { nearestWithRoom, visibleTilePoint } from './visibleTile';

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
