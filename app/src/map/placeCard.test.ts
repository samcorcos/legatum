import { expect, it } from 'vitest';
import { closerForecast, placeCard } from './placeCard';

const area = { left: 0, top: 56, right: 1280, bottom: 800 };
const size = { width: 220, height: 160 };
const hits = (p: { left: number; top: number }, b: { left: number; top: number; right: number; bottom: number }) =>
  p.left < b.right && p.left + size.width > b.left && p.top < b.bottom && p.top + size.height > b.top;

it('never covers the hovered hex', () => {
  const hex = { x: 600, y: 400, r: 27 };
  const p = placeCard(hex, size, area);
  expect(hits(p, { left: 573, top: 373, right: 627, bottom: 427 })).toBe(false);
});

it('moves to another side rather than cover the selected unit', () => {
  // The user's report: the tile card sat beside the cursor, over the selected unit next door.
  const hex = { x: 600, y: 400, r: 27 };
  const unit = { left: 640, top: 360, right: 700, bottom: 420 };
  const p = placeCard(hex, size, area, [], { unit });
  expect(hits(p, unit)).toBe(false);
  expect(p.left + size.width).toBeLessThanOrEqual(573);
});

it('stays inside the map at the edges', () => {
  const p = placeCard({ x: 1260, y: 780, r: 27 }, size, area);
  expect(p.left + size.width).toBeLessThanOrEqual(area.right);
  expect(p.top + size.height).toBeLessThanOrEqual(area.bottom);
});

it('sits on the far side from the selected unit so the route line stays visible', () => {
  // The unit is to the right of the target: the default right-hand card would lie across the route.
  const hex = { x: 600, y: 400, r: 27 };
  const box = (x: number, y: number) => ({ left: x - 27, top: y - 27, right: x + 27, bottom: y + 27 });
  const route = { from: { x: 760, y: 400 }, tiles: [box(706, 400), box(653, 400)] };
  const p = placeCard(hex, size, area, [], { unit: box(760, 400), route });
  expect(p.left + size.width).toBeLessThanOrEqual(573);
  for (const t of route.tiles) expect(hits(p, t)).toBe(false);
});

it('takes the side covering the fewest route tiles when the far side does not fit', () => {
  // Unit below-right, target at the left edge: left is off the map, so the card goes where the route is not.
  const hex = { x: 40, y: 400, r: 27 };
  const box = (x: number, y: number) => ({ left: x - 27, top: y - 27, right: x + 27, bottom: y + 27 });
  const route = { from: { x: 200, y: 560 }, tiles: [box(150, 510), box(95, 455)] };
  const p = placeCard(hex, size, area, [], { unit: box(200, 560), route });
  for (const t of route.tiles) expect(hits(p, t)).toBe(false);
});

it('a tall card with the unit to the west of a target near the right edge slides off the route, never over the unit', () => {
  // The forecast card is about as tall as the map at 1000x600: above and below never fit, right is off the map.
  const tall = { width: 350, height: 375 };
  // The map runs under the race sidebar (x 820 on): covering the sidebar beats covering the unit.
  const small = { left: 0, top: 56, right: 1000, bottom: 600 };
  const hex = { x: 560, y: 330, r: 27 };
  const box = (x: number, y: number) => ({ left: x - 27, top: y - 27, right: x + 27, bottom: y + 27 });
  const unit = box(340, 330);
  const route = { from: { x: 340, y: 330 }, tiles: [box(395, 330), box(450, 330), box(505, 330)] };
  const panel = { left: 0, top: 420, right: 230, bottom: 600 };
  const p = placeCard(hex, tall, small, [panel], { unit, route, soft: [{ left: 820, top: 56, right: 1000, bottom: 600 }] });
  const b = { left: p.left, top: p.top, right: p.left + tall.width, bottom: p.top + tall.height };
  const over = (x: { left: number; top: number; right: number; bottom: number }) => b.left < x.right && b.right > x.left && b.top < x.bottom && b.bottom > x.top;
  expect(over(unit)).toBe(false);
  expect(over(panel)).toBe(false);
  for (const t of route.tiles) expect(over(t)).toBe(false);
});

it('moves flush to the far map edge rather than cover the unit when nothing beside the target avoids it', () => {
  // 1000x600 with the camera centred on the unit: the target is mid-map, the unit 3 tiles west of it.
  const tall = { width: 368, height: 377 };
  const map = { left: 0, top: 56, right: 1000, bottom: 600 };
  const hex = { x: 700, y: 330, r: 27 };
  const box = (x: number, y: number) => ({ left: x - 27, top: y - 27, right: x + 27, bottom: y + 27 });
  const unit = box(540, 330);
  const route = { from: { x: 540, y: 330 }, tiles: [box(595, 330), box(650, 330)] };
  const panel = { left: 0, top: 420, right: 230, bottom: 600 };
  const p = placeCard(hex, tall, map, [panel], { unit, route, soft: [{ left: 820, top: 56, right: 1000, bottom: 600 }] });
  const b = { left: p.left, top: p.top, right: p.left + tall.width, bottom: p.top + tall.height };
  const over = (x: { left: number; top: number; right: number; bottom: number }) => b.left < x.right && b.right > x.left && b.top < x.bottom && b.bottom > x.top;
  expect(over(unit)).toBe(false);
  for (const t of route.tiles) expect(over(t)).toBe(false);
});

it('a spot beside the target that only overlaps the sidebar beats the far map edge', () => {
  // 1440x900: the card fits right of the target over the race sidebar; the unit and route are clear.
  const tall = { width: 320, height: 580 };
  const map = { left: 0, top: 56, right: 1440, bottom: 900 };
  const hex = { x: 1000, y: 470, r: 27 };
  const box = (x: number, y: number) => ({ left: x - 27, top: y - 27, right: x + 27, bottom: y + 27 });
  const unit = box(840, 470);
  const route = { from: { x: 840, y: 470 }, tiles: [box(895, 470), box(950, 470)] };
  // As in the app, the race table inside the sidebar is also listed as a panel.
  const p = placeCard(hex, tall, map, [{ left: 1210, top: 72, right: 1430, bottom: 680 }], { unit, route, soft: [{ left: 1200, top: 56, right: 1440, bottom: 900 }] });
  expect(p.left).toBeGreaterThan(hex.x);
});

it('goes to the far edge over the sidebar rather than cover the unit panel', () => {
  // 1440x900, a combined assault: the unit is right beside the target city, the unit panel is left of it.
  const tall = { width: 320, height: 670 };
  const map = { left: 0, top: 56, right: 1440, bottom: 900 };
  const hex = { x: 670, y: 450, r: 27 };
  const box = (x: number, y: number) => ({ left: x - 27, top: y - 27, right: x + 27, bottom: y + 27 });
  const unit = box(720, 450);
  const panel = { left: 16, top: 72, right: 368, bottom: 600 };
  const p = placeCard(hex, tall, map, [panel, { left: 1074, top: 72, right: 1424, bottom: 676 }], { unit, route: { from: { x: 720, y: 450 }, tiles: [] }, soft: [{ left: 1066, top: 56, right: 1440, bottom: 900 }] });
  const b = { left: p.left, top: p.top, right: p.left + tall.width, bottom: p.top + tall.height };
  const over = (x: { left: number; top: number; right: number; bottom: number }) => b.left < x.right && b.right > x.left && b.top < x.bottom && b.bottom > x.top;
  expect(over(panel)).toBe(false);
  expect(over(unit)).toBe(false);
});

it('at 1000x600 covers a city banner in the strip above the unit rather than the unit panel', () => {
  // Move preview to the tile just below the unit, with a two-line city-fire warning: every side of the
  // target covers the unit, the unit panel or the minimap, while the map above the unit is empty.
  const small = { left: 0, top: 56, right: 1000, bottom: 600 };
  const card = { width: 260, height: 160 };
  const r = 37;
  const box = (x: number, y: number) => ({ left: x - r, top: y - r, right: x + r, bottom: y + r });
  const unitPanel = { left: 16, top: 72, right: 335, bottom: 483 };
  const minimap = { left: 348, top: 440, right: 592, bottom: 582 };
  const diwan = { left: 762, top: 132, right: 982, bottom: 160 };
  const soft = [{ left: 742, top: 60, right: 989, bottom: 164 }, { left: 730, top: 496, right: 989, bottom: 594 }];
  // City name banners just above the unit and to the right.
  const banners = [{ left: 455, top: 204, right: 610, bottom: 228 }, { left: 905, top: 204, right: 1000, bottom: 228 }, { left: 697, top: 350, right: 862, bottom: 373 }, { left: 640, top: 240, right: 1000, bottom: 330 }];
  const p = placeCard({ x: 500, y: 395, r }, card, small, [unitPanel, minimap, diwan],
    { unit: box(500, 310), route: { from: { x: 500, y: 310 }, tiles: [box(500, 310)] }, soft, banners });
  const b = { left: p.left, top: p.top, right: p.left + card.width, bottom: p.top + card.height };
  const overlaps = (o: { left: number; top: number; right: number; bottom: number }) => b.left < o.right && b.right > o.left && b.top < o.bottom && b.bottom > o.top;
  expect(overlaps(unitPanel)).toBe(false);
  expect(overlaps(box(500, 310))).toBe(false);
  expect(overlaps(box(500, 395))).toBe(false);
  expect(b.bottom).toBeLessThanOrEqual(310 - r);
});

it('at 1000x600 keeps a hover attack card clear of the unit panel title (#1632 item 13)', () => {
  const small = { left: 0, top: 56, right: 1000, bottom: 600 };
  const card = { width: 320, height: 260 };
  const r = 37;
  const box = (x: number, y: number) => ({ left: x - r, top: y - r, right: x + r, bottom: y + r });
  const unitPanel = { left: 16, top: 72, right: 336, bottom: 483 };
  const minimap = { left: 348, top: 440, right: 592, bottom: 582 };
  const soft = [{ left: 742, top: 60, right: 989, bottom: 164 }, { left: 730, top: 496, right: 989, bottom: 594 }];
  // Target near the upper-left beside the unit panel with a tall 320x260 card and unit to the southeast:
  // centred/edge defaults overlap the unit panel, while panel-cleared lanes keep the card clear of the unit panel.
  const hex = { x: 380, y: 120, r };
  const unit = box(740, 300);
  const route = { from: { x: 740, y: 300 }, tiles: [box(560, 210)] };
  const p = placeCard(hex, card, small, [unitPanel, minimap], { unit, route, soft });
  const b = { left: p.left, top: p.top, right: p.left + card.width, bottom: p.top + card.height };
  const overlaps = (o: { left: number; top: number; right: number; bottom: number }) => b.left < o.right && b.right > o.left && b.top < o.bottom && b.bottom > o.top;
  expect(overlaps(unitPanel)).toBe(false);
  expect(overlaps(box(hex.x, hex.y))).toBe(false);
});

it('at 1000x600 covers the sidebar before the selected aircraft’s own card (#2532)', () => {
  const small = { left: 0, top: 56, right: 1000, bottom: 600 };
  const card = { width: 368, height: 346 };
  const airCard = { left: 16, top: 72, right: 336, bottom: 584 };
  // The boxes measured with a Bomber aimed at a city mid-map: every spot beside the city meets several of them.
  const avoid = [{ left: 348, top: 439, right: 592, bottom: 584 }, { left: 354, top: 444, right: 541, bottom: 470 },
    { left: 704, top: 62, right: 984, bottom: 590 }, { left: 747, top: 62, right: 984, bottom: 160 }, airCard];
  const soft = [{ left: 741, top: 58, right: 988, bottom: 130 }, { left: 730, top: 497, right: 988, bottom: 594 }];
  const missionsAndDock = [{ left: 730, top: 166, right: 988, bottom: 409 }, soft[1]];
  const at = (controls?: typeof avoid) => placeCard({ x: 500, y: 300, r: 30 }, card, small, avoid, { soft: [soft[0]], controls, missionsAndDock });
  expect(at().left).toBeLessThan(airCard.right);
  const p = at([airCard]);
  expect(p.left).toBeGreaterThanOrEqual(530);
  expect(p.left + card.width).toBeLessThanOrEqual(1000);
});

it('at 1000x600 covers as little as it can of the selected unit’s card when no spot clears it (#2539)', () => {
  // A 368 px forecast fits neither between the unit's card and the target nor to the target's right.
  const small = { left: 0, top: 56, right: 1000, bottom: 600 };
  const card = { width: 368, height: 346 };
  const unitCard = { left: 16, top: 72, right: 336, bottom: 483 };
  const minimap = { left: 348, top: 439, right: 592, bottom: 584 };
  const tile = (x: number, y: number) => ({ left: x - 30, top: y - 30, right: x + 30, bottom: y + 30 });
  const soft = [{ left: 741, top: 58, right: 988, bottom: 130 }, { left: 730, top: 497, right: 988, bottom: 594 }];
  const at = (hex: number, unit: number) => placeCard({ x: hex, y: 300, r: 30 }, card, small, [unitCard, minimap],
    { unit: tile(unit, 300), route: { from: { x: unit, y: 300 }, tiles: [] }, soft, controls: [unitCard] });
  // The unit is right of its target: the forecast sits flush against the target.
  expect(at(640, 692).left).toBe(640 - 30 - 10 - card.width);
  // The unit is between its card and the target: flush against the unit, never over it.
  expect(at(640, 588).left).toBe(588 - 30 - 10 - card.width);
});

it('with lit picker tiles all round the hex, covers a few beside it rather than sliding far off to cover none', () => {
  // Three rows of three lit tiles, 60 px apart, the hovered one in the middle: every spot beside it covers some, a
  // spot slid to the map's top covers none but stands 166 px off. Distance counts, so the card stays beside the hex.
  const hex = { x: 640, y: 420, r: 30 };
  const tile = (x: number, y: number) => ({ left: x - 30, top: y - 30, right: x + 30, bottom: y + 30 });
  const picks = [];
  for (const y of [360, 420, 480]) for (const x of [580, 640, 700]) if (x !== 640 || y !== 420) picks.push(tile(x, y));
  const p = placeCard(hex, size, area, [], { picks });
  const gap = Math.hypot(Math.max(0, p.left - (hex.x + hex.r), hex.x - hex.r - (p.left + size.width)), Math.max(0, p.top - (hex.y + hex.r), hex.y - hex.r - (p.top + size.height)));
  expect(gap).toBeLessThanOrEqual(20);
  expect(picks.filter((b) => hits(p, b)).length).toBeLessThanOrEqual(3);
  // Fewer lit tiles to its right: it goes there, off all of them.
  const left = picks.filter((b) => b.left < hex.x - 30);
  const q = placeCard(hex, size, area, [], { picks: left });
  expect(left.some((b) => hits(q, b))).toBe(false);
  expect(q.left).toBeGreaterThan(hex.x);
});

it('an empty picker list is the same as no picker', () => {
  const hex = { x: 640, y: 420, r: 30 };
  const banners = [{ left: 680, top: 300, right: 1000, bottom: 560 }, { left: 300, top: 300, right: 600, bottom: 560 }];
  expect(placeCard(hex, size, area, [], { banners })).toEqual(placeCard(hex, size, area, [], { banners, picks: [] }));
});

it('counts a panel inside another panel once, so a narrow forecast stays beside the unit', () => {
  // Measured at 1000x600, a Spearman aimed at a walled city one tile east (#2539). The framed button row at the bottom
  // counted as two panels, which outweighed most of the unit's card: the 300 px forecast went over that card.
  const box = (left: number, top: number, right: number, bottom: number) => ({ left, top, right, bottom });
  const unit = box(580, 268, 645, 332), card = box(10, 68, 340, 431);
  const avoid = [box(348, 439, 592, 584), box(354, 444, 541, 470), box(0, 0, 1000, 52), box(704, 62, 984, 590), box(747, 62, 984, 160), box(16, 72, 336, 427)];
  const p = placeCard({ x: 668, y: 300, r: 32.4 }, { width: 300, height: 469 }, box(0, 56, 1000, 600), avoid, {
    unit,
    controls: [card],
    banners: [box(258, 279, 461, 331), box(562, 247, 774, 282), box(838, 398, 1004, 423)],
    soft: [box(741, 58, 988, 130), box(730, 497, 988, 594)],
    route: { from: { x: 612, y: 300 }, tiles: [] },
  });
  expect(p.left).toBe(unit.left - 10 - 300);
});

it('slides just clear of a panel instead of sending the forecast to the map edge (#2539)', () => {
  const map = { left: 0, top: 56, right: 1440, bottom: 900 };
  const panel = { left: 0, top: 400, right: 1440, bottom: 510 };
  const hex = { x: 720, y: 450, r: 30 };
  const p = placeCard(hex, { width: 368, height: 300 }, map, [panel]);
  expect(p.top + 300).toBe(panel.top - 10);
  expect(p.left).toBe(hex.x + hex.r + 10);
});

it('keeps the preferred side when equal gaps round differently on a fractional hex', () => {
  const hex = { x: 470.91574478937116, y: 547.4785208224685, r: 34.29989264546889 };
  const map = { left: 0, top: 56, right: 1440, bottom: 900 };
  const card = { width: 368, height: 300 };
  expect(placeCard(hex, card, map).left).toBeCloseTo(hex.x + hex.r + 10);
  const route = { from: { x: 400, y: hex.y }, tiles: [] };
  expect(placeCard(hex, card, map, [], { route }).left).toBeCloseTo(hex.x + hex.r + 10);
});

// The two-Spearman city assault in Chromium at 1440×900 (#3867). Panning moves the map boxes together.
const rect = (left: number, top: number, right: number, bottom: number) => ({ left, top, right, bottom });
it.each([
  ['unwalled', 420, 814, 704],
  ['unwalled', 600, 814, 814],
  ['unwalled', 640, 814, 734],
  ['Swiss', 420, 766, 766],
  ['Swiss', 800, 1064, 1064],
  ['Swiss', 900, 378, 442],
] as const)('checks the %s forecast at x=%i against its original obstacles', (city, x, before, after) => {
  const swiss = city === 'Swiss';
  const hex = { x: x + (swiss ? 0.059223 : 0.118446), y: swiss ? 401.4 : 450, r: 32.4 };
  const card = swiss ? { width: 368, height: 682 } : { width: 320, height: 771 };
  const map = rect(0, 56, 1440, 900);
  const bottom = swiss ? 623.828125 : 583.453125;
  const panels = [rect(380, 728, 648, 884), rect(386, 733, 574, 759), rect(0, 0, 1440, 52),
    rect(1177.46875, 72, 1424, 174), rect(1144, 721.3125, 1424, 884), rect(16, 72, 368, bottom)];
  const from = x - (swiss ? 28 : 56);
  const obstacles = {
    unit: rect(from - 32.4, 417.6, from + 32.4, 482.4),
    route: { from: { x: from, y: 450 }, tiles: [] },
    controls: [rect(10, 68, 372, bottom + 4)],
    soft: [rect(1171.46875, 68, 1428, 144), rect(1170, 783, 1428, 888)],
    banners: swiss
      ? [rect(x - 392, 380, x - 225, 432), rect(x - 80, 349, x + 81, 384), rect(x + 169, 494, x + 336, 525), rect(x + 372, 349, x + 526, 384)]
      : [rect(x - 645, 283, x - 478, 335), rect(x - 333, 252, x - 172, 287), rect(x - 83, 396, x + 84, 427), rect(x + 120, 252, x + 274, 287)],
  };
  const original = placeCard(hex, card, map, panels, obstacles);
  expect(original.left).toBe(before);
  expect(closerForecast(original, hex, card, map, panels, obstacles).left).toBe(after);
});

it('does not swap one covered name for another or cover more of a control', () => {
  const at = { left: 970, top: 320 }, hex = { x: 600, y: 400, r: 30 };
  const target = rect(8, 56, 660, 800), old = rect(980, 56, 1280, 800), other = rect(750, 56, 950, 800);
  expect(closerForecast(at, hex, size, area, [], { banners: [target, old, other] })).toEqual(at);
  expect(closerForecast(at, hex, size, area, [], { banners: [target], controls: [rect(700, 56, 980, 800)] })).toEqual(at);
});

it('keeps the first banner lane within half a pixel and requires a full radius of improvement', () => {
  const hex = { x: 600.2, y: 400, r: 30 };
  const banners = [rect(500.3, 300, 700.3, 500)];
  expect(closerForecast({ left: 970, top: 320 }, hex, size, area, [], { banners }).left).toBe(710.3);
  const at = { left: 739.9, top: 320 };
  expect(closerForecast(at, hex, size, area, [], { banners })).toEqual(at);
});
