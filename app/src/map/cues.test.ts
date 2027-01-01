import { expect, it } from 'vitest';
import { battleCues, cueSpot, cuesAt, replayCues, spreadCues, tableCueSpot, townCueSpot, CUE_FADE_MS, CUE_HOLD_MS } from './cues';
import { buildCombatPlan } from './combatFx';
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
  expect(cues.find((c) => c.hex.q === 4)).toMatchObject({ text: 'Destroyed', tone: 'good', unit: null });
});

it('holds, then fades out, and never drifts with reduced motion', () => {
  const cues = battleCues([battle({})], view);
  expect(cuesAt(cues, 1000, false)[0].alpha).toBe(1);
  expect(cuesAt(cues, CUE_HOLD_MS + CUE_FADE_MS / 2, false)[0].alpha).toBeCloseTo(0.5);
  expect(cuesAt(cues, CUE_HOLD_MS + CUE_FADE_MS + 1, false).map((c) => c.alpha)).toEqual([0, 0]);
  expect(cuesAt(cues, 2000, true)[0].rise).toBe(0);
});

it('a replayed fight shows its own results and none of the turn\'s others (#2428)', () => {
  // Unit 7 fought from (5,3) and has since moved to (3,3); a second fight and a bombing are far away.
  const events = [
    battle({ attacker_at: { q: 5, r: 3 }, attacker_hp_after: 94, defender_hp_after: 0 }),
    { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Scout', at: { q: 4, r: 3 } } as Event,
    battle({ attacker: 8, attacker_at: { q: 20, r: 9 }, defender: { kind: 'Unit', unit: 10, owner: 2, unit_kind: 'Scout' }, at: { q: 21, r: 9 }, damage_to_attacker: 0, damage_to_defender: 40, attacker_hp_after: 100, defender_hp_after: 60 }),
    { type: 'CityBombarded', city: 5, owner: 2, population_lost: 1, at: { q: 30, r: 5 } } as unknown as Event,
  ];
  const map = { ...view, me: 0, width: 40, height: 30, cities: [], aircraft: [] } as unknown as PlayerView;
  const beats = buildCombatPlan(events, map, map, { queue: true })!.queue!.beats;
  const texts = beats.map((b) => replayCues(b, map).map((c) => c.text));
  expect(texts).toEqual([['Destroyed', '−6'], ['−40']]);
  expect(battleCues(events, map)).toHaveLength(4);
});

it('a city shot marks only the unit it hit', () => {
  const cues = battleCues([battle({ attacker: { city: 7 }, damage_to_attacker: 0 })], view);
  expect(cues).toEqual([expect.objectContaining({ hex: { q: 4, r: 3 }, text: '−31', tone: 'good' })]);
});

it('a bombarding hit marks the population it killed, and one that killed nobody marks nothing', () => {
  const city = { kind: 'City', city: 3, owner: 2 } as unknown as Extract<Event, { type: 'Battle' }>['defender'];
  const hit = battle({ defender: city, damage_to_attacker: 0, damage_to_defender: 0 });
  const bombarded = { type: 'CityBombarded', city: 3, owner: 2, by: 0, at: { q: 4, r: 3 }, population_lost: 1, population_left: 2 } as Event;
  expect(battleCues([hit, bombarded], view)).toEqual([expect.objectContaining({ hex: { q: 4, r: 3 }, text: '−1 population', tone: 'good' })]);
  expect(battleCues([hit, { ...bombarded, population_lost: 0, population_left: 1 } as Event], view)).toEqual([]);
});

it('each figure belongs to the living unit that lost the health, wherever it now stands', () => {
  // The Scout fell back a tile and the attacker took its place: two figures, not one under the wrong unit.
  const after = { ...view, units: [{ id: 7, owner: 0, pos: { q: 4, r: 3 } }, { id: 9, owner: 2, pos: { q: 5, r: 3 } }] } as unknown as PlayerView;
  expect(battleCues([battle({})], after).map((c) => [c.unit, c.text])).toEqual([[9, '−31'], [7, '−6']]);
  // A city's loss and a fallen unit belong to their tile.
  const city = { kind: 'City', city: 3, owner: 2 } as unknown as Extract<Event, { type: 'Battle' }>['defender'];
  expect(battleCues([battle({ defender: city })], after)[0].unit).toBeNull();
});

it('a figure keeps clear of every banner, and of the unit it is about', () => {
  const size = 18, hexPx = 43, tile = { x: 100, y: 100 }, unit = { x: 120, y: 90 }, reach = 44;
  const spot = (u: typeof unit | undefined, own?: { x: number; y: number; w: number; h: number }, all = own ? [own] : [], far = false) => cueSpot('−35', size, hexPx, tile, u, reach, own, all, far);
  expect(spot(unit)).toEqual({ x: 120, y: 90 - hexPx * 0.95, down: false, under: 90 + reach + size / 2 + 10 });
  expect(spot(undefined)).toEqual({ x: 100, y: 100 - hexPx * 0.95, down: false, under: 100 + reach + size / 2 + 10 });
  // A city's own loss: above its whole banner block.
  const banner = { x: 40, y: 20, w: 120, h: 50 };
  expect(spot(undefined, banner).y + size / 2).toBeLessThan(banner.y);
  // Zoomed out, below its seal: its attackers' figures fill the row above.
  expect(spot(undefined, banner, [banner], true).y - size / 2 - 10).toBeGreaterThanOrEqual(banner.y + banner.h);
  // A unit in the city or just below it: its figure would sit on the banner's meters, so it goes under the unit, drift and all.
  expect(spot(unit, undefined, [banner]).y - size / 2 - 10).toBeGreaterThanOrEqual(unit.y + reach);
  // So does the word over a unit that fell there, clear of the victor's token on that tile.
  expect(spot(undefined, undefined, [banner]).y - size / 2 - 10).toBeGreaterThanOrEqual(tile.y + reach);
  // Beside the banner there is room above.
  expect(spot({ ...unit, x: 200 }, undefined, [banner]).y).toBe(90 - hexPx * 0.95);
});

it('figures that would cover one another step apart, and the first keeps its place', () => {
  const at = (x: number, y: number, down = false) => ({ x, y, down, under: y + 90 });
  const [city, beside, over, clear, below] = spreadCues([
    { text: '−35', spot: at(100, 50) }, { text: '−8', spot: at(112, 48) }, { text: 'Destroyed', spot: at(120, 45) },
    { text: '−10', spot: at(300, 50) }, { text: '−12', spot: at(300, 55, true) },
  ], 14, []);
  expect(city).toEqual(at(100, 50));
  expect([beside.y, over.y]).toEqual([36, 22]);
  expect(clear).toEqual(at(300, 50));
  expect(below.y).toBe(64);
});

it('a figure that would step up into a banner goes below what it is about instead', () => {
  const own = { x: 100, y: 100, down: false, under: null }, beside = { x: 110, y: 100, down: false, under: 180 };
  const figures = [{ text: '−35', spot: own }, { text: 'Destroyed', spot: beside }];
  expect(spreadCues(figures, 14, [])[1]).toMatchObject({ y: 86, down: false });
  const banner = { x: 60, y: 40, w: 90, h: 38 };
  expect(spreadCues(figures, 14, [banner])).toEqual([own, { ...beside, y: 180, down: true }]);
  // Another figure is already down there: a line lower still.
  const under = { text: '−9', spot: { x: 110, y: 175, down: true, under: 175 } };
  expect(spreadCues([under, ...figures], 14, [banner])[2]).toMatchObject({ y: 189, down: true });
});

it('a figure below its unit keeps clear of a banner there too (#2428)', () => {
  const clear = (p: { x: number; y: number }, half: number, size: number, b: { x: number; y: number; w: number; h: number }) => p.x + half <= b.x || p.x - half >= b.x + b.w || p.y - size / 2 - 10 >= b.y + b.h || p.y + size / 2 <= b.y;
  // Zoomed far out, "Destroyed" just east of a city: the seal, its name and its health bar are one block, and the word goes under it.
  const size = 12, seal = { x: 85, y: 85, w: 110, h: 40 }, half = 'Destroyed'.length * size * 0.3;
  const spot = cueSpot('Destroyed', size, 18, { x: 131, y: 100 }, undefined, 9, undefined, [seal], true);
  expect(clear(spot, half, size, seal)).toBe(false);
  const [word] = spreadCues([{ text: 'Destroyed', spot }], size, [seal]);
  expect(word).toMatchObject({ x: 131, y: seal.y + seal.h + size / 2 + 10.5, down: true });
  // One that only grazes the seal steps aside, and never onto a second banner.
  const small = { x: 85, y: 85, w: 24, h: 40 }, second = { x: 141, y: 85, w: 60, h: 40 };
  expect(spreadCues([{ text: 'Destroyed', spot }], size, [small])[0]).toMatchObject({ x: 109.5 + half, y: spot.y });
  const between = spreadCues([{ text: 'Destroyed', spot }], size, [small, second])[0];
  for (const b of [small, second]) expect(clear(between, half, size, b)).toBe(true);
  // A city's own figure never changes sides, whatever is there.
  const own = { x: 100, y: 100, down: true, under: null };
  expect(spreadCues([{ text: '−35', spot: own }], size, [seal])[0]).toEqual(own);
});

it('a figure past a banner does not jump as the view pans (#2428)', () => {
  // Whatever fractions of a pixel the banner lies at, the figure goes the same way: under it, or past the side it is nearer.
  const size = 13, jumps: string[] = [];
  for (let i = 0; i < 4000; i++) {
    const b = { x: 385.3 + i * 0.0371, y: 380.7 + i * 0.0259, w: 151.4, h: 40.3 };
    for (const [way, dx, dy] of [['under', 60, 45], ['left', -25, 20], ['right', 176, 20]] as const) {
      const spot = { x: b.x + dx, y: b.y + dy, down: true, under: b.y + dy };
      const [at] = spreadCues([{ text: 'Destroyed', spot }], size, [b]);
      const went = Math.abs(at.x - spot.x) < 1 ? 'under' : at.x < spot.x ? 'left' : 'right';
      if (went !== way) jumps.push(`${way} went ${went}`);
    }
  }
  expect([...new Set(jumps)]).toEqual([]);
});

it('a figure keeps its place when its neighbour appears or fades', () => {
  const cues = battleCues([battle({})], view);
  const at = (elapsed: number) => {
    const now = cuesAt(cues, elapsed, false, (h) => (h.q === 4 ? 2000 : 0));
    const spots = spreadCues(now.map((c, i) => ({ text: c.text, spot: { x: 100 + i * 5, y: 50, down: false, under: null } })), 14, []);
    return { alphas: now.map((c) => c.alpha), spots };
  };
  const [before, both, after] = [1000, 3000, 5400].map(at);
  expect(before.alphas).toEqual([0, 1]);
  expect(both.alphas).toEqual([1, 1]);
  expect(after.alphas).toEqual([1, 0]);
  expect(before.spots).toEqual(both.spots);
  expect(after.spots).toEqual(both.spots);
});

it.each([[1000, 600], [1440, 900]])('keeps 3D results by the base, clear of banners and inside %i by %i', (w, h) => {
  const box = (x: number, y: number) => ({ x: x - 16, y: y - 80, w: 32, h: 80 });
  const x = w / 2, y = h / 2;
  const place = (x: number, y: number, width: number, covers = [box(x, y)]) =>
    tableCueSpot({ x, y }, box(x, y), width, 18, w, h, covers)!;
  // A full word spans the banners of both units as the attacker closes.
  const word = place(x, y, 98, [box(x, y), box(x - 40, y)]);
  expect(word.x).toBe(x);
  expect(word.box.y).toBeGreaterThan(y);
  expect(place(x, y, 36).y - y).toBeLessThan(18);
  const marker = { x: x - 30, y: y - 10, w: 26, h: 26 };
  expect(tableCueSpot({ x, y }, box(x, y), 98, 18, w, h, [box(x, y)], { loss: true, markers: [marker] })!.box.y).toBeGreaterThan(marker.y + marker.h);
  // Another result already there keeps its space.
  const number = place(x, y, 36, [box(x, y), word.box]);
  expect(number.box.x > x + 16 || number.box.y >= word.box.y + word.box.h).toBe(true);
  for (const edge of [2, w - 2]) for (const bottom of [2, h - 2]) {
    const b = place(edge, bottom, 98).box;
    expect(b.x).toBeGreaterThanOrEqual(0);
    expect(b.x + b.w).toBeLessThanOrEqual(w);
    expect(b.y).toBeGreaterThanOrEqual(0);
    expect(b.y + b.h).toBeLessThanOrEqual(h);
  }
  expect(tableCueSpot({ x: -100, y }, box(-100, y), 98, 18, w, h, [])).toBeUndefined();
});

it('keeps both results by the winner and casualty when the charge crosses diagonally between rows', () => {
  const front = { x: 500, y: 308 }, piece = { x: 485, y: 226, w: 30, h: 82 };
  // At normal zoom the next row's banners are only 25px wide. The base is 30px across.
  const flags = [[487.5, 226], [563.3, 128], [529.2, 279.5], [445.8, 280.4]]
    .map(([x, y]) => ({ x, y, w: 25, h: 25 }));
  const bodies = flags.map((b) => ({ ...b, x: b.x - 2.5, w: 30, h: 82 }));
  const banners = [...flags, { ...flags[0], w: 35 }, { x: 486, y: 62, w: 498, h: 64 }, { x: 672, y: 132, w: 312, h: 74 }];
  const number = tableCueSpot(front, piece, 35, 18, 1000, 600, banners, { bodies, travel: { x: 39, y: -52 } })!;
  const loss = tableCueSpot(front, piece, 116, 18, 1000, 600, [...banners, number.box], { bodies, loss: true })!;
  for (const at of [number, loss]) {
    const distance = (x: number, y: number, b: typeof piece) => Math.hypot(x - b.x - b.w / 2, Math.max(0, b.y - y, y - b.y - b.h));
    const own = distance(at.x, at.y, piece);
    expect(own).toBeLessThan(54);
    for (const other of bodies.slice(1)) {
      expect(own).toBeLessThan(distance(at.x, at.y, other));
      if (at === number) expect(own).toBeLessThan(distance(at.x + 39, at.y - 52, other));
    }
    expect(banners.every((b) => b.x >= at.box.x + at.box.w || b.x + b.w <= at.box.x ||
      b.y >= at.box.y + at.box.h || b.y + b.h <= at.box.y)).toBe(true);
  }
  expect(number.box.y + number.box.h).toBeLessThanOrEqual(loss.box.y);
});

it('accepts a little overlap with a marker but goes above the banner to avoid pointing at a different unit', () => {
  const piece = { x: 470, y: 210, w: 60, h: 90 };
  const banner = { ...piece, h: 30 }, crowd = { x: 350, y: 260, w: 300, h: 85 };
  const place = (covers: { bodies?: typeof crowd[]; markers?: typeof crowd[] }) =>
    tableCueSpot({ x: 500, y: 300 }, piece, 36, 18, 1000, 600, [banner], covers)!;
  expect(Math.abs(place({ markers: [crowd] }).y - 300)).toBeLessThan(40);
  const { box } = place({ bodies: [crowd] });
  expect(box.y + box.h).toBeLessThan(banner.y);
});

it('goes beside a fight only when its usual place would hide it, and never at the cost of a banner', () => {
  const front = { x: 500, y: 308 }, piece = { x: 485, y: 242, w: 30, h: 66 };
  const place = (fight: { x: number; y: number; w: number; h: number }[], banners: typeof fight = [piece]) => tableCueSpot(front, piece, 116, 18, 1000, 600, banners, { bodies: [piece], loss: true, fight })!;
  const usual = place([]), clear = { x: 440, y: 200, w: 30, h: 40 }, hidden = { x: 520, y: 290, w: 40, h: 60 };
  expect(place([clear])).toEqual(usual);
  const moved = place([hidden]).box;
  expect(moved).not.toEqual(usual.box);
  expect(moved.x + moved.w <= hidden.x || moved.y >= hidden.y + hidden.h).toBe(true);
  // Banners everywhere else: it stays.
  expect(place([hidden], [piece, { x: 300, y: 100, w: 400, h: 210 }, { x: 300, y: 340, w: 400, h: 200 }, { x: 300, y: 310, w: 190, h: 40 }])).toEqual(place([], [piece, { x: 300, y: 100, w: 400, h: 210 }, { x: 300, y: 340, w: 400, h: 200 }, { x: 300, y: 310, w: 190, h: 40 }]));
});

it.each([['left', 30, 300, -30, 0], ['right', 970, 300, 30, 0], ['top', 500, 40, 0, -40], ['bottom', 500, 560, 0, 40]] as const)('keeps the reserved place of a number while its unit moves at the %s edge of the screen', (_, x, y, dx, dy) => {
  // The unit charges in from the edge, strikes half-way and rests just inside. One after another, a figure stands in every place around it.
  const front = { x, y }, piece = { x: x - 15, y: y - 36, w: 30, h: 36 }, from = { x: x + dx / 2, y: y + dy / 2 }, places = new Set<string>();
  for (let ox = -70; ox <= 70; ox += 10) for (let oy = -50; oy <= 50; oy += 10) {
    const at = [0, 0.25, 0.5, 0.75, 1].map((k) => tableCueSpot(front, piece, 36, 18, 1000, 600, [piece], { bodies: [piece], travel: { x: dx, y: dy }, now: { x: x + dx * k, y: y + dy * k }, fight: [{ x: x + ox - 10, y: y + oy - 10, w: 20, h: 20 }], from })!);
    for (const p of at) {
      expect(p.box, `a figure at ${ox},${oy}`).toEqual(at[0]!.box);
      expect(p.x >= 18 && p.x <= 982 && p.y >= 9 && p.y <= 591).toBe(true);
    }
    places.add(JSON.stringify(at[0]!.box));
  }
  expect(places.size).toBeGreaterThan(1);
});

it('starts a striker’s own number later than the rest', () => {
  const cues = battleCues([battle({ attacker_at: view.units[0].pos })], view, '3d');
  const at = (ms: number) => cuesAt(cues, ms, false, (_, blow) => 500 + (blow ? 200 : 0)).map((c) => [c.unit, c.alpha]);
  expect(at(600)).toEqual([[9, 1], [7, 0]]);
  expect(at(701)).toEqual([[9, 1], [7, 1]]);
});

it('keeps a surrounded loss visible, giving banners priority over crowded bodies', () => {
  const piece = { x: 470, y: 210, w: 60, h: 90 };
  const banners = [{ x: 340, y: 240, w: 320, h: 110 }];
  const bodies = [{ x: 300, y: 100, w: 400, h: 400 }];
  const { box } = tableCueSpot({ x: 500, y: 300 }, piece, 120, 18, 1000, 600, banners, { bodies, loss: true })!;
  expect(box.y + box.h <= 240 || box.y >= 350).toBe(true);
});

it('keeps the injured winner and the fallen defender separate in 3D, even on the same hex', () => {
  const at = { q: 4, r: 3 }, from = view.units[0].pos;
  const after = { ...view, units: [{ ...view.units[0], pos: at }] };
  const events = [battle({ attacker_at: from }), { type: 'UnitDestroyed', unit: 9, owner: 2, unit_kind: 'Scout', at } as Event];
  const replay = { events, hexes: ['4,3'] };
  expect(replayCues(replay, after, '3d')).toMatchObject([
    { text: 'Destroyed', unit: 9, fallen: events[1], hex: at },
    { text: '−6', unit: 7, hex: from },
  ]);
  expect(replayCues(replay, after)).toEqual([expect.objectContaining({ text: 'Destroyed', unit: null, hex: at })]);
});

it('holds a 3D number by the moving base when Occupied appears, independently for each playback', () => {
  const events = [battle({})], cues = battleCues(events, view, '3d');
  const at = (ms: number, x: number, y: number, occupied: boolean, list = cues) => {
    const { placement } = cuesAt(list, ms, false)[0];
    const piece = { x: x - 15, y: y - 70, w: 30, h: 70 };
    return tableCueSpot({ x, y }, piece, 36, 18, 1000, 600,
      occupied ? [{ x: x - 40, y, w: 80, h: 25 }] : [], { placement })!;
  };
  const first = at(500, 300, 240, false);
  expect(at(900, 300, 240, true)).toEqual(first);
  expect(at(4000, 450, 180, true)).toMatchObject({ x: first.x + 150, y: first.y - 60 });
  expect(at(500, 300, 240, true, battleCues(events, view, '3d'))).not.toEqual(first);
});

it('keeps city damage inside the town, clear of the garrison and the attacker behind its sign', () => {
  const [cue] = battleCues([battle({ defender: { kind: 'City', city: 3, owner: 2 } })], view, '3d');
  const plate = { x: 400, y: 170, w: 200, h: 40 }, tank = { x: 466, y: 95, w: 68, h: 75 };
  const garrison = { x: 475, y: 250, w: 50, h: 75 };
  const first = townCueSpot(cue, { x: 500, y: 300 }, 90, 18, 48, [plate], [tank, garrison], 1000, 600, { front: 325, width: 35 });
  expect(Math.abs(first.x - 500)).toBeGreaterThan(49);
  expect(Math.hypot(first.x - 500, first.y - 300)).toBeLessThan(90);
  const moved = townCueSpot(cue, { x: 420, y: 230 }, 45, 18, 48, [], [], 1000, 600, { front: 325, width: 35 });
  expect(moved.x - 420).toBeCloseTo((first.x - 500) / 2);
  expect(moved.y - 230).toBeCloseTo((first.y - 300) / 2);
});

it('keeps two numbers on a shared base apart as the view turns and zooms', () => {
  const [first, second] = battleCues([battle({})], view, '3d');
  for (const [x, y, w, h] of [[500, 300, 30, 70], [430, 250, 58, 126], [370, 290, 100, 236]]) {
    const piece = { x: x - w / 2, y: y - h, w, h };
    const banners = [{ ...piece, h: 24 }];
    const a = tableCueSpot({ x, y }, piece, 36, 18, 1000, 600, banners, { placement: first.placement })!;
    const b = tableCueSpot({ x, y }, piece, 36, 18, 1000, 600, [...banners, a.box], { placement: second.placement })!;
    expect(a.y).toBe(y + 14);
    expect(b.box.x).toBeGreaterThanOrEqual(piece.x + w);
    expect(b.box.y + b.box.h).toBeLessThanOrEqual(a.box.y);
  }
});

it('reserves separate rows for two fallen units and their badges on the same tile', () => {
  const events = [7, 9].map((unit) => ({ type: 'UnitDestroyed', unit, owner: 2, unit_kind: 'Scout', at: { q: 4, r: 3 } } as Event));
  const cues = battleCues(events, view, '3d');
  expect(cues.map((c) => c.fallen?.unit)).toEqual([7, 9]);
  const front = { x: 500, y: 300 }, piece = { x: 485, y: 230, w: 30, h: 70 };
  const boxes = [piece];
  for (const { placement } of cues) {
    const at = tableCueSpot(front, piece, 116, 18, 1000, 600, boxes, { placement, loss: true })!;
    expect(boxes.every((b) => b.y + b.h <= at.box.y || at.box.y + at.box.h <= b.y ||
      b.x + b.w <= at.box.x || at.box.x + at.box.w <= b.x)).toBe(true);
    boxes.push(at.box);
  }
});

it('releases the viewport adjustment when a unit comes back from the edge', () => {
  const placement = {};
  const at = (x: number) => tableCueSpot({ x, y: 300 }, { x: x - 15, y: 230, w: 30, h: 70 },
    36, 18, 1000, 600, [], { placement })!;
  expect(at(3).x).toBe(21);
  expect(at(500).x).toBe(500);
});
