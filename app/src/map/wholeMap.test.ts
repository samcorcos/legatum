import { beforeEach, describe, expect, it } from 'vitest';
import { fitWorldCamera } from './gestures';
import { glidePlace } from './tableMotion';
import { worldToScreen } from './view';
import { clearArea, forgetWholeMap, leaveWholeMap, movedFromWholeMap, useWholeMap, wholeMapShown } from './wholeMap';

const size = { w: 1000, h: 600 }, home = { x: 10, y: 20, zoom: 1.2 };
beforeEach(forgetWholeMap);

describe('what the Whole map button remembers', () => {
  it('a look round from far out keeps the place the player left first, also on a wide screen where the whole map is not so small', () => {
    for (const fitted of [0.15, 0.4]) {
      forgetWholeMap();
      wholeMapShown(home, fitted);
      movedFromWholeMap(fitted, false);
      movedFromWholeMap(fitted * 1.1, true);
      expect(useWholeMap.getState()).toMatchObject({ on: false, home, zoom: 1.2 });
      wholeMapShown({ x: 99, y: 99, zoom: fitted }, fitted);
      expect(useWholeMap.getState()).toMatchObject({ on: true, home, zoom: 1.2 });
    }
  });
  it('a player who pans close enough to play is at a new place, and one who zooms has a zoom of their own', () => {
    wholeMapShown(home, 0.2);
    movedFromWholeMap(0.8, false);
    expect(useWholeMap.getState()).toMatchObject({ on: false, home: null, zoom: 1.2 });
    movedFromWholeMap(0.8, true);
    expect(useWholeMap.getState().zoom).toBeNull();
  });
  it('early on, when the whole map is closer than the view was, any zoom the player picks is theirs', () => {
    wholeMapShown(home, 1.8);
    movedFromWholeMap(0.7, true);
    expect(useWholeMap.getState()).toMatchObject({ on: false, home: null, zoom: null });
  });
  it('a move of the game ends it, and does nothing without it', () => {
    leaveWholeMap();
    expect(useWholeMap.getState()).toMatchObject({ on: false, home: null, zoom: null });
    wholeMapShown(home, 0.2);
    leaveWholeMap();
    expect(useWholeMap.getState()).toMatchObject({ on: false, home: null, zoom: 1.2 });
  });
});

it('finds the open part of the screen where the land shows largest', () => {
  const bar = { left: 0, top: 0, right: 1000, bottom: 40 }, side = { left: 760, top: 40, right: 1000, bottom: 600 }, mini = { left: 0, top: 420, right: 260, bottom: 600 };
  expect(clearArea(size, [], { w: 2, h: 1 })).toEqual({ left: 0, top: 0, right: 1000, bottom: 600 });
  // Wide land goes above the minimap, tall land beside it.
  expect(clearArea(size, [bar, side, mini], { w: 2, h: 1 })).toEqual({ left: 0, top: 40, right: 760, bottom: 420 });
  expect(clearArea(size, [bar, side, mini], { w: 1, h: 2 })).toMatchObject({ left: 260, top: 40, bottom: 600 });
  expect(clearArea(size, [{ left: -5, top: -5, right: 1005, bottom: 605 }], { w: 1, h: 1 })).toEqual({ left: 0, top: 0, right: 1000, bottom: 600 });
});

it('fits the land into that part of the screen', () => {
  const area = { left: 100, top: 40, right: 700, bottom: 400 }, b = { minX: 0, maxX: 2000, minY: 0, maxY: 1000 };
  const c = fitWorldCamera(b, size, 10, undefined, area);
  const [p, q] = [worldToScreen(c, size.w, size.h, 0, 0), worldToScreen(c, size.w, size.h, 2000, 1000)];
  expect([p.x, q.x]).toEqual([expect.closeTo(110), expect.closeTo(690)]);
  expect((p.y + q.y) / 2).toBeCloseTo(220);
});

it('glides about one fixed point and ends exactly there', () => {
  const to = { x: 0.1, y: 0.7, zoom: 0.13 };
  expect(glidePlace(home, to, 1)).toEqual(to);
  // The world point that stands still on the screen stands still all the way.
  const fixed = (home.x * home.zoom - to.x * to.zoom) / (home.zoom - to.zoom), at = (c: typeof to) => (fixed - c.x) * c.zoom;
  for (const e of [0, 0.3, 0.8]) expect(at(glidePlace(home, to, e))).toBeCloseTo(at(home));
});
