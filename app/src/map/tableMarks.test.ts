import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import { BUILDING_NAME } from '../data';
import { hexToPixel, tileIndex } from '../hex';
import type { BuildingKind, Faction, Hex, PlayerView, UnitView } from '../types';
import { CITY_TIERS, cityTier, type CityTier } from './cityArt';
import type { TownLook } from './cityOrigin';
import { AIR_BEHIND, AIR_BESIDE, BESIDE_AIR, HEX_SIZE, sealRadius, townStack } from './grid';
import { alarmBy } from './render';
import { badgeRadius, badgeRect, drawPieceBadge, leftMark, pieceHeight, pieceRise, pieceSpot, placePlates, plateStem, restingBadges, shotStart, slidePlate, TOWN_REACH, townBox, townCore, townReach, townTower, type PieceBox, type PlateSide, type PlateSlide, uncoverPieces, weaponSpot } from './tableMarks';
import { CONTACT } from './unitPoses';
import { drawUnitStandard, standardBox, symbolInk } from './unitStandard';
import { FACTION_PALETTE } from '../theme';
import { mapFactionColor, mapPlayerColor } from './style';
import { tableStandIn } from './tableStandIn';
import { drawWonderBadges, WONDER_HIGH, wonderBoxes } from './wonderArt';
import { Board, hexUnder, LEVEL_GROUND, worldToScreen, type Camera, type Point } from './view';

vi.mock('./unitStandard', async (original) => ({ ...await original<object>(), drawUnitStandard: vi.fn() }));
const none = {} as CanvasRenderingContext2D;
const drawn = () => vi.mocked(drawUnitStandard).mock.calls;

const W = 1000, H = 600, board = new Board(tableStandIn(20, 20, 0));
const cam = (lean = 50, turn = 0, zoom = 1.25): Camera => {
  const c = { ...hexToPixel({ q: 5, r: 5 }, HEX_SIZE), zoom, table: { lean, turn, board } };
  board.look(c, W, H);
  return c;
};
const view = (units: Partial<UnitView>[]) => ({
  me: 0, width: 20, height: 20, cities: [], units: units.map((u, id) => ({ id, kind: 'Spearman', owner: 0, hp: 100, military: true, ...u })),
  tiles: Array.from({ length: 400 }, () => ({ terrain: 'Grassland', visible: true, explored: true })),
}) as unknown as PlayerView;
const look = (size: CityTier, age = 0, walled = false): TownLook => ({ age, size, walled });
type Box = { x: number; y: number; w: number; h: number };
const meet = (a: Box, b: Box) => Math.max(0, Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x)) * Math.max(0, Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y));

describe('a unit\'s badge', () => {
  it.each([[50, 0], [20, 40], [35, -120], [90, 0]])('stays above its own piece at lean %i, turn %i', (lean, turn) => {
    const c = cam(lean, turn), at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    const { foot, badge } = pieceSpot(c, W, H, at, 42), head = worldToScreen(c, W, H, at.x, at.y, 42);
    expect(badge.x).toBeCloseTo(head.x, 0);
    expect(badge.y).toBeLessThanOrEqual(head.y);
    expect(foot.y - badge.y).toBeGreaterThanOrEqual(0);
    expect(head.y - badge.y).toBeLessThan(30);
  });

  it('goes with a garrison that steps out in front of its town', () => {
    const c = cam(), at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE), home = pieceSpot(c, W, H, at, 42);
    const step = vi.spyOn(board, 'stand').mockImplementation((_, __, ___, p) => ({ x: p.x, y: p.y + 24 }));
    const out = pieceSpot(c, W, H, at, 42);
    step.mockRestore();
    expect(out.foot.y - home.foot.y).toBeGreaterThan(15);
    expect(out.badge.y - home.badge.y).toBeGreaterThan(15);
  });

  it('and its piece show through a flat picture, wherever the piece stands now', () => {
    const c = cam(), v = view([{ pos: { q: 5, r: 5 } }, { pos: { q: 6, r: 5 } }]), at = hexToPixel({ q: 4, r: 5 }, HEX_SIZE), holes: number[][] = [];
    const ctx = { save() {}, restore() {}, beginPath() {}, arc() {}, fill() {}, createRadialGradient: () => ({ addColorStop() {} }), setTransform: (...m: number[]) => holes.push(m) };
    uncoverPieces(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 2, new Map([[0, at]]), new Map());
    const { front, badge } = pieceSpot(c, W, H, at, 42), [rx, , , ry, x, y] = holes[0]!;
    expect(holes).toHaveLength(1);
    expect(x).toBeCloseTo(2 * front.x);
    // Solid well past the badge's middle and the front of the base.
    expect(y - ry).toBeLessThan(2 * badge.y);
    expect(y + ry).toBeGreaterThan(2 * front.y);
    expect(rx).toBeGreaterThan(2 * 12 * 1.25);
  });

  it('is never smaller than can be read, nor larger than a piece', () => {
    expect([0.4, 0.62, 1.25, 4.8].map((z) => badgeRadius(HEX_SIZE * z))).toEqual([8, 8, 11.5, 13]);
  });

  it('needs only a few pictures for a zoom through its whole range', () => {
    const v = view([{ pos: { q: 1, r: 1 } }]);
    vi.mocked(drawUnitStandard).mockClear();
    for (let z = 0.3; z < 5; z += 0.002) drawPieceBadge(none, v.units[0]!, { x: 0, y: 0 }, badgeRadius(HEX_SIZE * z), 2, 'Rome');
    expect(new Set(drawn().map(([, , , r]) => r)).size).toBeLessThanOrEqual(11);
  });

  it('sits lower over a ship than over a man', () => {
    const v = view([{ pos: { q: 1, r: 1 } }]), at = v.units[0];
    const afoot = pieceHeight(v, at, 'Rome');
    v.tiles[21].terrain = 'Coast';
    expect(pieceHeight(v, at, 'Rome')).toBeLessThan(afoot);
  });

  it('lets a shot go from the weapon itself, and from the deck on the water', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Archer' }]), at = v.units[0], usual = { reach: 14, side: 0, high: pieceHeight(v, at, 'Rome') * 0.6, tail: false };
    expect(shotStart(v, at, 'Rome')).toEqual(usual);
    // The Chariot's bow is behind its horses, not over them.
    expect(shotStart(v, at, 'Egypt').reach).toBeLessThan(0);
    expect(shotStart(v, { ...at, kind: 'Artillery' }, 'Egypt').reach).toBe(25);
    v.tiles[21].terrain = 'Coast';
    for (const kind of ['Archer', 'Artillery'] as const) expect(shotStart(v, { ...at, kind }, 'Egypt')).toEqual({ ...usual, high: 17 * 0.6 });
  });

  it('lets a Keshig shoot over his horse\'s head, and from the deck afloat like everyone else', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Cataphract' }]), at = v.units[0], usual = { reach: 14, side: 0, high: pieceHeight(v, at, 'Rome') * 0.6, tail: false };
    expect(shotStart(v, at, 'Mongols')).toEqual({ reach: 15, side: -3, high: 38.5, tail: true });
    expect(shotStart(v, at, 'Rome')).toEqual(usual);
    expect(shotStart(v, { ...at, kind: 'CompositeArcher' }, 'Mongols')).toEqual(usual);
    v.tiles[21].terrain = 'Coast';
    expect(shotStart(v, at, 'Mongols')).toEqual(shotStart(v, at, 'Rome'));
  });

  it.each([
    ['crossbowman', 'Crossbowman', 'Rome', true], ['arquebusier', 'Arquebusier', 'Rome', true], ['gun', 'FieldCannon', 'Rome', true], ['howitzer', 'Howitzer', 'Rome', true], ['artillery', 'Artillery', 'Rome', true],
    ['main-battle-tank', 'MainBattleTank', 'Rome', 3], ['autonomous-armour', 'AutonomousArmour', 'Rome', 3],
    ['rockets', 'RocketArtillery', 'Rome', false], ['chariot', 'Archer', 'Egypt', false], ['keshig', 'Cataphract', 'Mongols', false], ['walker', 'HunterKiller', 'Rome', 3],
  ] as const)('lets a shot go from where the weapon is on the model: %s', (pack, kind, faction, barrel) => {
    const at = `../assets/tabletop/unit-${pack}/`, { bones, clips: { strike }, models } = JSON.parse(readFileSync(`${at}manifest.json`, 'utf8'));
    const mesh = readFileSync(`${at}mesh.v`), skin = readFileSync(`${at}skin.v`), poses = readFileSync(`${at}poses.f32`);
    const row = strike.first + CONTACT * (strike.count - 1), whole = Math.floor(row), part = row - whole;
    // Every corner of the finest model as the shot goes: how far ahead, to the right, and up. A model faces along its y, with its right at -x.
    const [first, count] = models[pack].levels[0].corners as [number, number];
    // Of the rocket truck only its tubes (bone 2) count, or a part of the cab nearby would do.
    const own = (i: number) => pack !== 'rockets' || skin[(first + i) * 8] === 2;
    const corners = Array.from({ length: count }, (_, i) => {
      const k = first + i, from = [0, 4, 8].map((o) => mesh.readFloatLE(k * 24 + o)), to = [0, 0, 0];
      for (let j = 0; j < 4; j++) for (let axis = 0; axis < 3; axis++) for (const [frame, share] of [[whole, 1 - part], [whole + 1, part]] as const) {
        const m = ((frame * bones + skin[k * 8 + j]!) * 12 + axis * 4) * 4, by = skin[k * 8 + 4 + j]! / 255 * share;
        if (by) to[axis]! += by * (from[0]! * poses.readFloatLE(m) + from[1]! * poses.readFloatLE(m + 4) + from[2]! * poses.readFloatLE(m + 8) + poses.readFloatLE(m + 12));
      }
      return { ahead: to[1]!, right: -to[0]!, up: to[2]!, bone: skin[k * 8]! };
    }).filter((_, i) => own(i));
    const v = view([{ pos: { q: 1, r: 1 }, kind }]), { reach, side, high } = shotStart(v, v.units[0], faction);
    const off = (c: Omit<typeof corners[number], 'bone'>) => Math.hypot(c.ahead - reach, c.right - side, c.up - high);
    // A number is the gun's bone, where the stone or the Hunter-Killer's feet reach as far as the gun: the middle of the muzzle's rim, where that bone ends.
    const gun = corners.filter((c) => c.bone === barrel), end = Math.max(...gun.map((c) => c.ahead)), rim = gun.filter((c) => c.ahead > end - 0.2);
    const middle = (of: (c: typeof corners[number]) => number) => (Math.max(...rim.map(of)) + Math.min(...rim.map(of))) / 2;
    const tip = typeof barrel === 'number' ? { ahead: end, right: middle((c) => c.right), up: middle((c) => c.up) }
      : barrel ? corners.reduce((a, b) => b.ahead > a.ahead ? b : a) : corners.reduce((a, b) => off(b) < off(a) ? b : a), now = [tip.ahead, tip.right, tip.up].map((n) => n.toFixed(1)).join(', ');
    // The two bows have no such end, and the tubes lie behind the cab: there something of the model must be where the arrow starts.
    expect(off(tip), `unit-${pack} has changed: ${barrel ? 'its weapon ends' : 'the nearest part of it is'} at from(${now}), and its row in tableMarks.ts says ${reach}, ${side}, ${high}`).toBeLessThan(typeof barrel === 'number' ? 0.5 : barrel ? 3 : 2.5);
  });

  it('turns a weapon the way its piece faces, also where the piece stands beside the middle of its hex', () => {
    const from = { x: 0, y: 0 }, crossbow = { reach: 24, side: 5 };
    for (const to of [{ x: 31.2, y: 54 }, { x: -62.4, y: 0 }, { x: 0, y: 108 }]) {
      const middle = weaponSpot(from, { from, to }, crossbow), far = Math.hypot(to.x, to.y);
      expect((middle.x * to.x + middle.y * to.y) / far).toBeCloseTo(24, 9);
      // To its right: west for one who faces south.
      expect((middle.y * to.x - middle.x * to.y) / far).toBeCloseTo(5, 9);
      const stand = { x: 16.7, y: -4.32 }, beside = weaponSpot(stand, { from, to }, crossbow);
      expect(beside.x - stand.x).toBeCloseTo(middle.x, 9);
      expect(beside.y - stand.y).toBeCloseTo(middle.y, 9);
    }
  });

  const AIRCRAFT = ['biplane', 'fighter', 'jet-fighter', 'stealth-fighter', 'bomber', 'jet-bomber', 'stealth-bomber', 'drones'];
  /** The outermost corners of an aircraft, without its stone. */
  const plane = (pack: string) => {
    const mesh = readFileSync(`../assets/tabletop/unit-${pack}/mesh.v`), all: number[][] = [], outer = new Set<number[]>();
    for (let k = 0; k < mesh.length / 24; k++) all.push([0, 4, 8].map((o) => mesh.readFloatLE(k * 24 + o)));
    const body = all.filter((p) => p[2]! > 6);
    for (let k = 0; k < 600; k++) {
      const z = 1 - (2 * k + 1) / 600, r = Math.sqrt(1 - z * z), a = k * 2.39996, far = (p: number[]) => p[0]! * r * Math.cos(a) + p[1]! * r * Math.sin(a) + p[2]! * z;
      outer.add(body.reduce((best, p) => far(p) > far(best) ? p : best));
    }
    return [...outer];
  };
  it.each(AIRCRAFT)('stands clear of the %s, low on the screen and from straight above, whichever way it flies', (pack) => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: pack === 'drones' ? 'CombatDrone' : 'Fighter' }]), high = pieceHeight(v, v.units[0]!, 'Rome'), points = plane(pack), aim = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    const land = new Board(tableStandIn(20, 20, 0, undefined, true));
    let least = Infinity, where = '';
    for (const [w, h] of [[1000, 600], [1440, 900]] as const) for (const zoom of [0.62, 1.25, 2.4, 4.8]) for (const lean of [20, 35, 50, 70, 90]) for (const low of [0.5, 0.87]) {
      const c = { ...aim, zoom, table: { lean, turn: 0, board: land } }, at = land.level(c, w, h, w / 2, h * low), stone = land.under(at.x, at.y, 20), r = badgeRadius(HEX_SIZE * zoom);
      const cloth = pieceSpot(c, w, h, at, high).badge.y + 1 + Math.max(...[0, 1, 2, 3, 4, 5, 6].map((rank) => standardBox(r, rank).bottom));
      for (let k = 0; k < 12; k++) for (const [x, y, z] of points) {
        const cos = Math.cos(k * Math.PI / 6), sin = Math.sin(k * Math.PI / 6), clear = land.at(c, w, h, at.x + cos * x! - sin * y!, at.y + sin * x! + cos * y!, stone + z!).y - cloth;
        if (clear < least) { least = clear; where = `zoom ${zoom}, lean ${lean}, turned ${k * 30}, at ${low} of ${h}`; }
      }
    }
    // The reach of an aircraft is `AIRCRAFT_REACH`: a larger model needs a larger one.
    expect(least, where).toBeGreaterThan(0);
  });
  /** How far a model at rest comes out in each of 48 directions, for every 2 units of its height and what is next to them. */
  const outline = (pack: string) => {
    const at = `../assets/tabletop/unit-${pack}/`, mesh = readFileSync(`${at}mesh.v`), { rest } = JSON.parse(readFileSync(`${at}manifest.json`, 'utf8')).base as { rest: number };
    const cos = Math.cos(rest), sin = Math.sin(rest), ways = Array.from({ length: 48 }, (_, k) => [Math.cos(k * Math.PI / 24), Math.sin(k * Math.PI / 24)] as const), bands = new Map<number, number[]>();
    for (let k = 0; k < mesh.length; k += 24) {
      const x = mesh.readFloatLE(k), y = mesh.readFloatLE(k + 4), band = Math.floor(mesh.readFloatLE(k + 8) / 2), east = cos * x - sin * y, south = sin * x + cos * y;
      for (const b of [band - 1, band, band + 1]) {
        let out = bands.get(b);
        if (!out) bands.set(b, out = ways.map(() => -Infinity));
        for (let i = 0; i < 48; i++) out[i] = Math.max(out[i]!, east * ways[i]![0] + south * ways[i]![1]);
      }
    }
    return { ways, bands };
  };
  /** The narrowest gap between two such models, `b` at `d` from `a`. Below zero they run into each other. */
  const gap = (a: ReturnType<typeof outline>, b: ReturnType<typeof outline>, d: Point) => {
    let least = Infinity;
    for (const [band, out] of a.bands) {
      const other = b.bands.get(band);
      if (other) least = Math.min(least, Math.max(...a.ways.map(([x, y], i) => d.x * x + d.y * y - out[i]! - other[(i + 24) % 48]!)));
    }
    return least;
  };
  it('goes with an aircraft that clears every piece it shares its city with, stone and wings', () => {
    const planes = AIRCRAFT.filter((p) => p !== 'drones').map((p) => [p, outline(p)] as const), apart = (a: number, b: number) => { const p = townStack(a), q = townStack(b); return { x: q.x - p.x, y: q.y - p.y }; };
    for (const pack of readdirSync('../assets/tabletop').filter((p) => p.startsWith('unit-')).map((p) => p.slice(5))) {
      if (planes.some(([p]) => p === pack)) continue;
      const piece = outline(pack);
      for (const [name, plane] of planes) for (const [place, back] of [[BESIDE_AIR, AIR_BESIDE], [0, AIR_BEHIND], ...pack === 'settler' ? [[1, AIR_BEHIND]] : []] as const)
        expect(gap(piece, plane, apart(place!, back!)), `${name} at ${back}, ${pack} at ${place}`).toBeGreaterThan(0.3);
    }
    // No stone beside one unit goes farther over the edge of the hex than one of two units, the first with the largest stone there is. Behind two there is only room farther out, where a large city goes on.
    const over = (i: number, stone: number) => { const { x, y } = townStack(i); return Math.max(Math.abs(x), Math.abs(x) / 2 + Math.abs(y) * Math.sqrt(3) / 2) + stone - HEX_SIZE * Math.sqrt(3) / 2; };
    for (const [place, stone] of [[BESIDE_AIR, 20], [AIR_BESIDE, 13]] as const) expect(over(place, stone), `${place}`).toBeLessThanOrEqual(over(0, 20));
  }, 20_000);
  it('of an aircraft covers nothing of its neighbours, and little of the one straight behind a shared city on a turned table', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Fighter' }]), at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    const ring = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]].map(([q, r]) => hexToPixel({ q: 5 + q!, r: 5 + r! }, HEX_SIZE));
    const [plane, man] = (['Fighter', 'Archer'] as const).map((kind) => pieceHeight(v, { ...v.units[0]!, kind }, 'Rome'));
    /** The most of any neighbour, from his feet to the top of his head, that the badge hides. */
    const hidden = (zoom: number, turn: number, place: Point) => {
      const c = cam(50, turn, zoom), r = badgeRadius(HEX_SIZE * zoom), cloth = standardBox(r, 0), { x, y } = pieceSpot(c, W, H, { x: at.x + place.x, y: at.y + place.y }, plane!).badge;
      const badge = { x: x - cloth.half, y: y + cloth.top, w: 2 * cloth.half, h: cloth.bottom - cloth.top };
      return Math.max(...ring.map((p) => { const { foot, front, badge: his } = pieceSpot(c, W, H, p, man!), top = his.y + r + 7, box = { x: foot.x - 9 * zoom, y: top, w: 18 * zoom, h: front.y - top }; return meet(badge, box) / (box.w * box.h); }));
    };
    for (const zoom of [0.8, 1.25, 2.4, 4.8]) expect(hidden(zoom, 0, { x: 0, y: 0 }), `zoom ${zoom}`).toBe(0);
    // Turned so, one hex lies straight behind another. A badge hides 42% of a man where it lies wholly over him, as that of a lone piece does here.
    expect(hidden(1.25, -30, { x: 0, y: 0 })).toBeGreaterThan(0.4);
    expect(hidden(1.25, -30, townStack(AIR_BEHIND))).toBeLessThan(0.2);
    expect(hidden(1.25, -30, townStack(AIR_BESIDE))).toBeLessThan(0.02);
  });
  it('of the aircraft shown over a city stands apart from its units\' and from the alarm beside the seal, zoomed out', () => {
    const pos = { q: 5, r: 5 }, v = { ...view([{ pos, kind: 'FieldCannon', occupation_lock: 3 }, { pos, kind: 'Settler', military: false }]), cities: [{ id: 9, pos, owner: 0 }] } as unknown as PlayerView;
    const plane = { ...v.units[0]!, id: 7, kind: 'Fighter' } as UnitView, seal = hexToPixel(pos, HEX_SIZE);
    for (const zoom of [0.3, 0.5, 0.6]) for (const besieged of [false, true]) {
      const c = cam(50, 0, zoom), boxes = restingBadges(v, c, W, H, new Map([[0, 'Rome']]), new Map([['5,5', { sorted: v.units }]]), null, plane, besieged).map((b) => b.badge);
      expect(boxes).toHaveLength(3);
      for (const other of boxes.slice(0, 2)) expect(meet(boxes[2]!, other), `zoom ${zoom}`).toBe(0);
      if (!besieged) continue;
      // The city's name above its seal sends the alarm to the lower left.
      const p = worldToScreen(c, W, H, seal.x, seal.y), middle = { x: p.x, y: p.y - HEX_SIZE * zoom * 0.1 }, corner = alarmBy({ ...middle, name: { x: middle.x, y: middle.y - 20 } }), r = sealRadius(HEX_SIZE * zoom) * 0.85;
      expect(corner).toEqual({ x: -1, y: 1 });
      // The disc with its halo, and round the badge the outline of the selected one.
      expect(meet(boxes[2]!, { x: middle.x + corner.x * r - 14, y: middle.y + corner.y * r - 14, w: 28, h: 28 }), `alarm, zoom ${zoom}`).toBe(0);
    }
  });

  /** The outermost corners of both men on the War Elephant, arms and weapons aside, at every level. No other corner can be the highest on a screen. */
  const men = () => {
    const at = '../assets/tabletop/unit-elephant/', { bones } = JSON.parse(readFileSync('../tools/art/war-elephant/parts.json', 'utf8')) as { bones: string[] };
    const { base } = JSON.parse(readFileSync(`${at}manifest.json`, 'utf8')) as { base: { rest: number } };
    const mesh = readFileSync(`${at}mesh.v`), skin = readFileSync(`${at}skin.v`), all: number[][] = [];
    for (let k = 0; k < mesh.length / 24; k++) {
      const shares = [...skin.subarray(k * 8 + 4, k * 8 + 8)], bone = bones[skin[k * 8 + shares.indexOf(Math.max(...shares))]!];
      if (/^(mahout|warrior)(\.head)?$/.test(bone!)) all.push([0, 4, 8].map((o) => mesh.readFloatLE(k * 24 + o)));
    }
    expect(all.length).toBeGreaterThan(1000);
    const outer = new Set<number[]>();
    for (let k = 0; k < 2000; k++) {
      const z = 1 - (2 * k + 1) / 2000, r = Math.sqrt(1 - z * z), a = k * 2.39996, far = (p: number[]) => p[0]! * r * Math.cos(a) + p[1]! * r * Math.sin(a) + p[2]! * z;
      outer.add(all.reduce((best, p) => far(p) > far(best) ? p : best));
    }
    return { rest: base.rest, points: [...outer] };
  };

  // How board.rs lifts a stone: over a river's banks on a bridge, and onto a landmark by its pack's own number.
  const rust = (file: string, name: string) => Number(new RegExp(`const ${name}: f32 = ([\\d.]+);`).exec(readFileSync(`../crates/render/src/board/${file}.rs`, 'utf8'))![1]);
  const BANK = rust('land', 'BANK'), OVER = rust('bridges', 'OVER');
  const lifts = (building: string) => (JSON.parse(readFileSync(`../assets/tabletop/landmark-${building.toLowerCase()}/manifest.json`, 'utf8')) as { place?: [number[], number] }).place?.[1] ?? 0;

  it('counts every landmark and natural wonder that lifts a War Elephant', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Knight' }]), u = v.units[0]!, flat = pieceHeight(v, u, 'India');
    const packs = readdirSync('../assets/tabletop').filter((p) => p.startsWith('landmark-')).map((p) => p.slice(9)), known = new Map((Object.keys(BUILDING_NAME) as BuildingKind[]).map((b) => [b.toLowerCase(), b]));
    for (const pack of packs) {
      v.tiles[21]!.landmark = { building: known.get(pack) ?? 'GreatLibrary', city: 0, of: 0 };
      expect(pieceHeight(v, u, 'India') - flat, pack).toBeGreaterThanOrEqual(lifts(pack) - 1e-9);
      expect(pieceHeight(v, u, 'Rome')).toBe(46);
    }
    delete v.tiles[21]!.landmark; v.tiles[21]!.wonder = 'HaLongBay';
    const sunk = /pub fn sunk[\s\S]*?\n}/.exec(readFileSync('../crates/render/src/board/wonders.rs', 'utf8'))![0];
    expect(pieceHeight(v, u, 'India') - flat).toBeGreaterThanOrEqual(Math.max(...[...sunk.matchAll(/=> ([\d.]+)/g)].map((m) => Number(m[1]))));
  });

  it.each([[1000, 600, 0, ''], [1000, 600, 40, ''], [1440, 900, 0, ''], [1440, 900, 40, ''], [1000, 600, 0, 'bridge'], [1000, 600, 40, 'MaribDam'], [1440, 900, 0, 'HighlandParkFordPlant'], [1000, 600, 0, 'GreatLibrary']])('covers neither man on a War Elephant anywhere on a %ix%i screen, whichever way it and the table are turned, on hills of %i %s', (w, h, hills, on) => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Knight' }]);
    if (on && on !== 'bridge') v.tiles[21]!.landmark = { building: on as BuildingKind, city: 0, of: 0 };
    const high = pieceHeight(v, v.units[0]!, 'India'), { rest, points } = men();
    const land = new Board(tableStandIn(20, 20, hills, undefined, true)), aim = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    let least = Infinity, where = '';
    for (const zoom of [0.62, 1.25, 2.4]) for (const lean of [20, 50, 70, 81, 90]) for (const turn of [0, 90, 180, 270, 334]) {
      const c = { ...aim, zoom, table: { lean, turn, board: land } }, r = badgeRadius(HEX_SIZE * zoom);
      for (const [x, y] of [[w / 2, h / 2], [w / 2, h * 0.87], [w * 0.1, h * 0.87], [w * 0.9, h * 0.3]] as const) {
        const at = land.level(c, w, h, x, y), { badge } = pieceSpot(c, w, h, at, high), stone = on === 'bridge' ? BANK + OVER : land.under(at.x, at.y, 20) + (on ? lifts(on) : 0);
        // On whole pixels a cloth can hang one lower.
        const cloth = badge.y + 1 + Math.max(...[0, 1, 2, 3, 4, 5, 6].map((rank) => standardBox(r, rank).bottom));
        // As models.wgsl turns it, at rest and to fight.
        for (const heading of [rest, rest + 2, rest + 4]) for (const [px, py, pz] of points) {
          const cos = Math.cos(heading), sin = Math.sin(heading);
          const clear = land.at(c, w, h, at.x + cos * px! - sin * py!, at.y + sin * px! + cos * py!, stone + pz!).y - cloth;
          if (clear < least) { least = clear; where = `zoom ${zoom}, lean ${lean}, turn ${turn}, heading ${heading}, at ${x},${y}`; }
        }
      }
    }
    expect(least, where).toBeGreaterThan(0);
  });

  it('goes no higher than before over the other teams and guns', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Knight' }]), at = v.units[0]!;
    expect(pieceHeight(v, at, 'Rome')).toBe(46);
    expect(pieceHeight(v, { ...at, kind: 'Archer' }, 'Egypt')).toBe(27);
    expect(pieceHeight(v, { ...at, kind: 'Tank' }, 'India')).toBe(27);
    // Turning the table moves only the War Elephant's.
    const c = cam(50, 0), p = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    for (const high of [12, 27, 40, 46]) expect(pieceSpot(c, W, H, p, high).badge.y).toBeCloseTo(worldToScreen(c, W, H, p.x, p.y, high).y - badgeRadius(HEX_SIZE * 1.25) - 7);
  });

  it.each([0, 1, 5, 6])('ends above the head at rank %i, however long its cloth', (rank) => {
    for (const zoom of [0.62, 1.25, 2.4]) {
      const c = cam(50, 0, zoom), at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
      const { badge } = pieceSpot(c, W, H, at, 46), head = worldToScreen(c, W, H, at.x, at.y, 46);
      expect(badge.y + standardBox(badgeRadius(HEX_SIZE * zoom), rank).bottom).toBeLessThan(head.y);
    }
  });

  it('has a padlock or a founder\'s laurel on its left, and the padlock first', () => {
    const v = { ...view([{ pos: { q: 1, r: 1 } }]), actions: { colonia: { founders: [0] } } } as unknown as PlayerView, u = v.units[0]!;
    expect(leftMark(v, u)).toBe('goal-colonia');
    expect(leftMark(v, { ...u, occupation_lock: 1 })).toBe('mark-lock');
    expect(leftMark(v, { ...u, id: 9 })).toBeNull();
  });

  it('is inside its piece\'s whole box, an order with it, so that a plate over any of it fades', () => {
    for (const zoom of [0.62, 1.25, 1.5, 2.4]) {
      const [piece] = restingBadges(view([{ pos: { q: 5, r: 5 } }]), cam(50, 0, zoom), W, H, new Map([[0, 'Rome']]), new Map([['5,5', { sorted: view([{ pos: { q: 5, r: 5 } }]).units }]]), 0);
      const { rect, badge } = piece!;
      expect(rect.x).toBeLessThanOrEqual(badge.x);
      expect(rect.x + rect.w).toBeGreaterThanOrEqual(badge.x + badge.w);
    }
  });

  it('stands with a War Elephant that made room for its siege gear', () => {
    const pos = { q: 5, r: 5 }, at = (siege: boolean, faction: Faction, alone = true, town = false, tile = {}, met = true) => {
      const v = { ...view([{ pos, kind: 'Knight', owner: 1, siege }, ...(alone ? [] : [{ pos }])]), players: [{ id: 1, team: 1, faction, era: 3 }], team: 0, finished: false, diplomacy: { met: met ? [0, 1] : [0], strangers: met ? [] : [1], relations: [] }, ...(town && { cities: [{ pos }] }) } as unknown as PlayerView;
      Object.assign(v.tiles[tileIndex(pos, 20, 20)]!, tile);
      return restingBadges(v, cam(), W, H, new Map(met ? [[1, faction]] : []), new Map([['5,5', { sorted: v.units }]]))[0]!.badge;
    };
    const usual = at(false, 'India'), aside = at(true, 'India');
    expect(aside.x - usual.x).toBeCloseTo(-6 * 1.25, 0);
    expect(aside.y).toBeLessThan(usual.y);
    expect(at(true, 'India', false)).toEqual(at(false, 'India', false));
    // Of an empire not met, it is any Knight. In a town, at sea, on a wonder or on a landmark it keeps any other rider's place.
    expect(at(true, 'India', true, true)).toEqual(at(false, 'India', true, true));
    expect(at(true, 'India', true, false, {}, false)).toEqual(at(true, 'Rome', true, false, {}, false));
    expect(at(true, 'India', true, false, { terrain: 'Coast' })).toEqual(at(true, 'Rome', true, false, { terrain: 'Coast' }));
    for (const tile of [{ wonder: 'Uluru' }, { landmark: { building: 'MaribDam', city: 1, of: 1 } }]) expect(at(true, 'India', true, false, tile)).toEqual(at(false, 'India', true, false, tile));
    expect(at(true, 'Rome')).toEqual(at(false, 'Rome'));
  });

  it('changes its symbol when the unit is upgraded within its class', () => {
    const u = view([{ pos: { q: 1, r: 1 } }]).units[0]!;
    vi.mocked(drawUnitStandard).mockClear();
    for (const kind of ['Spearman', 'Phalangite', 'Archer', 'CompositeArcher'] as const) drawPieceBadge(none, { ...u, kind }, { x: 50, y: 50 }, 10, 1, 'Russia');
    expect(drawn().map(([, s]) => s.symbol)).toEqual(['unit-spearman', 'unit-phalangite', 'unit-archer', 'unit-compositearcher']);
  });

  it('is clicked wherever it is drawn, small cloths too, and nowhere else', () => {
    const u = view([{ pos: { q: 1, r: 1 } }]).units[0]!, at = { x: 50, y: 50 }, { half, side } = standardBox(8, null);
    const bare = badgeRect(at, 8, u, 'Rome', false, false), ordered = badgeRect(at, 8, u, 'Rome', true, false), held = badgeRect(at, 8, u, 'Rome', false, true);
    expect(bare.x + bare.w).toBeLessThan(50 + half + 4);
    expect(ordered.x + ordered.w).toBeGreaterThanOrEqual(50 + half + side);
    expect(ordered.x).toBe(bare.x);
    expect(held.x).toBeLessThanOrEqual(50 - half - side);
  });

  it.each([false, true])('is in the room the camera leaves over a piece, with the longest cloth, at every zoom (the renderer\'s lens: %s)', (real) => {
    const land = real ? new Board(tableStandIn(20, 20, 0, undefined, true)) : board;
    for (const zoom of [0.28, 0.62, 1.25, 2.4]) for (const lean of [20, 50, 90]) for (const turn of [0, 90, 200]) {
      const c = { ...cam(lean, turn, zoom), table: { lean, turn, board: land } }, room = pieceRise(c, W, H), top = standardBox(badgeRadius(HEX_SIZE * zoom), 6).top;
      // The room matters only where the piece is in the upper half of the screen: below that there is always enough.
      for (const y of [H / 2, H / 3, room + 8]) if (y <= H / 2) for (const x of [W / 4, W / 2, W * 0.75]) for (const high of [27, 46, 50]) {
        const { foot, badge } = pieceSpot(c, W, H, land.level(c, W, H, x, y), high);
        expect(foot.y - badge.y - top, `zoom ${zoom}, lean ${lean}, turn ${turn}, at ${x},${y}`).toBeLessThanOrEqual(room + 1);
      }
    }
  });

  it('has a symbol that stands out on every empire\'s cloth', () => {
    const light = (c: string) => [0.2126, 0.7152, 0.0722].reduce((sum, k, i) => { const v = parseInt(c.slice(1 + 2 * i, 3 + 2 * i), 16) / 255; return sum + k * (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4); }, 0.05);
    for (const color of [...(Object.keys(FACTION_PALETTE) as Faction[]).map(mapFactionColor), mapPlayerColor(99)]) {
      const a = light(color), b = light(symbolInk(color));
      expect(Math.max(a, b) / Math.min(a, b), color).toBeGreaterThan(3);
    }
  });
});

describe('the plates of towns', () => {
  /** A town at each hex, a plate each, and units round them. */
  function place(towns: Hex[], units: Hex[], c: Camera, sides = new Map<number, PlateSide | null>()) {
    const v = view(units.map((pos) => ({ pos })));
    const rests = restingBadges(v, c, W, H, new Map([[0, 'Rome']]), new Map());
    const rooms = towns.map((pos, id) => ({ id, pos, town: townBox(c, W, H, pos, look('town')), forms: [{ w: 120, h: 30 }], must: true }));
    return { rooms, rests, sides, at: placePlates(rooms, rests, sides) };
  }

  it('know how large the renderer draws each size of town', () => {
    const rust = readFileSync('../crates/render/src/board/towns.rs', 'utf8'), list = (from: RegExp) => from.exec(rust)![1]!.split(',').map(Number);
    const most = list(/pub const MOST: f32 = ([\d.]+);/)[0]!, from = list(/const SIZES: \[u32; 4\] = \[([^\]]+)\]/);
    const table = /const REACH: \[\[\[f32; 2\]; 4\]; 5\] = \[([^;]+)\];/.exec(rust)![1]!;
    const reach = [...table.matchAll(/\[([\d.]+), ([\d.]+|MOST)\]/g)].map(([, open, walled]) => [Number(open), walled === 'MOST' ? most : Number(walled)]);
    expect(TOWN_REACH.flat()).toEqual(reach);
    expect(Math.max(...TOWN_REACH.flat(2))).toBe(most);
    expect(from.map(cityTier)).toEqual(CITY_TIERS);
    // The ages that share a row, and one past the last.
    expect(Array.from({ length: 10 }, (_, age) => TOWN_REACH.findIndex((row) => row[3]![0] === townReach(look('metropolis', age))))).toEqual([0, 0, 0, 0, 1, 1, 2, 3, 4, 4]);
    for (const age of [0, 5, 6, 7, 8]) for (const [i, size] of CITY_TIERS.entries()) for (const walled of [false, true]) {
      expect(townBox(cam(90), W, H, { q: 5, r: 5 }, look(size, age, walled)).w).toBeCloseTo(2 * TOWN_REACH[[0, 0, 0, 0, 1, 1, 2, 3, 4][age]!]![i]![walled ? 1 : 0]! * cam(90).zoom);
    }
  });

  /** One town of this look, seen so, with what its plate needs. */
  const seen = (c: Camera, as: TownLook, pos = { q: 5, r: 5 }) => { const town = townBox(c, W, H, pos, as); return { id: 0, pos, town, tower: townTower(c, W, H, pos, as, town), forms: [{ w: 120, h: 30 }], must: true }; };
  const HIGH = { 0: [7, 7, 9, 11], 4: [10, 13, 18, 22], 6: [10, 18, 30, 46], 7: [10, 22, 40, 62], 8: [10, 24, 44, 69] };
  it.each([20, 35, 50, 70, 90].flatMap((lean) => [0, 45, 180, -100].map((turn) => [lean, turn] as const)))('lie close over the skyline and cover none of it, at lean %i and turn %i', (lean, turn) => {
    const at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    for (const zoom of [0.75, 1.25, 2.6]) for (const [age, highs] of Object.entries(HIGH)) for (const [i, size] of CITY_TIERS.entries()) {
      const c = cam(lean, turn, zoom), as = look(size, Number(age)), reach = townReach(as), room = seen(c, as), plate = placePlates([room], [], new Map()).get(0)!;
      // Its tallest roofs near the middle, then lower ones down to the houses at the edge.
      let top = Infinity;
      for (let out = 0; out <= 1; out += 0.05) for (let k = 0; k < 24; k++) {
        const a = k * Math.PI / 12, high = 7 + (highs[i]! - 7) * Math.min(1, (1 - out) / 0.7);
        top = Math.min(top, worldToScreen(c, W, H, at.x + out * reach * Math.cos(a), at.y + out * reach * Math.sin(a), high).y);
      }
      const gap = top - (plate.y + plate.h), what = `age ${age}, ${size}, ${zoom}x`;
      expect(gap, what).toBeGreaterThan(-1);
      // Beside a skyline 69 high, this is little.
      expect(gap / zoom, what).toBeLessThan(16);
      expect(plate.x + 60, what).toBeCloseTo(room.town.x + room.town.w / 2, 0);
    }
  });

  it('see towers only where they rise over the far houses: over no low town, and never from above', () => {
    for (const turn of [0, 70]) for (const size of CITY_TIERS) {
      for (const lean of [20, 50, 90]) for (const age of [0, 3]) expect(seen(cam(lean, turn), look(size, age)).tower).toBeNull();
      expect(seen(cam(90, turn), look(size, 8)).tower).toBeNull();
    }
    const { town, tower } = seen(cam(30), look('metropolis', 8));
    // Narrower than the town, and right on top of its houses.
    expect(tower!.w).toBeLessThan(0.4 * town.w);
    expect(tower!.y + tower!.h).toBeCloseTo(town.y);
    expect(tower!.h).toBeGreaterThan(30);
  });

  it.each([20, 35, 50])('keep off the badge of a unit behind the skyline, and off a neighbour\'s towers, at lean %i', (lean) => {
    for (const turn of [0, 30, 90, 200]) {
      const c = cam(lean, turn), v = view([[5, 4], [6, 4], [4, 5], [6, 5], [5, 6], [6, 6]].map(([q, r]) => ({ pos: { q: q!, r: r! } })));
      const rests = restingBadges(v, c, W, H, new Map([[0, 'Rome']]), new Map(v.units.map((u) => [`${u.pos.q},${u.pos.r}`, { sorted: [u] }])));
      expect(rests).toHaveLength(6);
      const plate = placePlates([seen(c, look('metropolis', 8))], rests, new Map()).get(0)!;
      for (const { badge } of rests) expect(meet(plate, badge)).toBe(0);
    }
    // The plate of the town behind would lie in front of the towers.
    const c = cam(lean), near = seen(c, look('metropolis', 8), { q: 5, r: 6 }), far = { ...seen(c, look('hamlet'), { q: 5, r: 4 }), id: 1 };
    expect(meet(placePlates([near, far], [], new Map()).get(1)!, near.tower!)).toBe(0);
  });

  it('that stand off from a skyline have a stem from its top, not across it', () => {
    const { town, tower } = seen(cam(30), look('metropolis', 8)), plate = { x: town.x, y: tower!.y - 80, w: town.w, h: 30 };
    expect(plateStem(town, plate, [tower!])!.from.y).toBeLessThan(tower!.y);
  });

  it('keep to their own town at every lean and turn', () => {
    for (const lean of [20, 50, 90]) for (const turn of [0, 45, 180, -100]) {
      const { rooms, at } = place([{ q: 5, r: 5 }], [], cam(lean, turn));
      const { town } = rooms[0], plate = at.get(0)!;
      const gap = Math.max(plate.y - (town.y + town.h), town.y - (plate.y + 30), 0);
      expect(gap).toBeLessThan(16);
      expect(Math.abs(plate.x + 60 - (town.x + town.w / 2))).toBeLessThan(2);
    }
  });

  it('step off a neighbour\'s badge and off each other', () => {
    const { rests, at, rooms } = place([{ q: 5, r: 5 }, { q: 7, r: 5 }], [{ q: 5, r: 4 }, { q: 6, r: 4 }], cam());
    const plates = rooms.map(({ id }) => at.get(id)!);
    expect(meet(plates[0], plates[1])).toBe(0);
    for (const plate of plates) for (const { badge } of rests) expect(meet(plate, badge)).toBe(0);
  });

  it('lie over their town wherever there is room, and come back there', () => {
    const under: PlateSide = { side: 'below', push: 0, lift: 22, form: 0 }, sides = new Map([[0, under]]);
    const { rooms, at } = place([{ q: 5, r: 5 }], [], cam(), sides);
    expect(sides.get(0)).toEqual({ ...under, side: 'above', lift: 0 });
    expect(at.get(0)!.y).toBeLessThan(rooms[0].town.y);
  });

  it('keep the push they took while it is as good', () => {
    const pushed: PlateSide = { side: 'above', push: 0.35, lift: 0, form: 0 }, sides = new Map([[0, pushed]]);
    place([{ q: 5, r: 5 }], [], cam(), sides);
    expect(sides.get(0)).toEqual(pushed);
  });

  /** Seven towns and a crowd of units round them, seen low. */
  function crowd(short: boolean, sides = new Map<number, PlateSide | null>()) {
    const c = cam(25, 20, 1), towns = [[5, 5], [6, 5], [4, 6], [5, 4], [7, 4], [3, 6], [6, 6]].map(([q, r]) => ({ q, r }));
    const v = view([[5, 3], [6, 3], [4, 5], [7, 5], [5, 6], [4, 7], [8, 4]].map(([q, r]) => ({ pos: { q, r } })));
    const rests = restingBadges(v, c, W, H, new Map([[0, 'Rome']]), new Map(v.units.map((u) => [`${u.pos.q},${u.pos.r}`, { sorted: [u] }])));
    const rooms = towns.map((pos, id) => ({ id, pos, town: townBox(c, W, H, pos, look('town')), forms: [{ w: 150, h: id < 2 ? 46 : 28 }, ...(short && id >= 2 ? [{ w: 80, h: 28 }, { w: 40, h: 28 }] : [])], must: id < 2 }));
    return { rooms, rests, sides, at: placePlates(rooms, rests, sides) };
  }

  it.each([true, false])('never cover a badge or each other in a crowd (names may stand alone: %s)', (short) => {
    const { rests, at } = crowd(short), plates = [...at.values()];
    expect(rests).toHaveLength(7);
    plates.forEach((p, i) => {
      for (const { badge } of rests) expect(meet(p, badge)).toBe(0);
      for (const q of plates.slice(i + 1)) expect(meet(p, q)).toBe(0);
    });
  });

  it('shrink only where they may, and only in a crowd', () => {
    const { at } = crowd(true);
    expect([0, 1].map((id) => at.get(id)!.form)).toEqual([0, 0]);
    expect([...at.values()].some((p) => p.form)).toBe(true);
    const c = cam(), pos = { q: 5, r: 5 };
    expect(placePlates([{ id: 0, pos, town: townBox(c, W, H, pos, look('town')), forms: [{ w: 150, h: 28 }, { w: 80, h: 28 }], must: false }], [], new Map()).get(0)!.form).toBe(0);
  });

  it('come back whole and close once the crowd has gone', () => {
    const { rooms, sides } = crowd(true);
    const at = placePlates([rooms[4]], [], sides);
    expect(at.get(4)!.form).toBe(0);
    expect(sides.get(4)).toMatchObject({ side: 'above', lift: 0, form: 0 });
  });

  it('of the ones that must show never make way for the others', () => {
    const { rooms, rests, at } = crowd(true);
    const small = placePlates(rooms.map((r) => (r.must ? r : { ...r, forms: r.forms.slice(-1) })), rests, new Map());
    for (const id of [0, 1]) expect(at.get(id)).toEqual(small.get(id));
  });

  it('go without only where they need not show, and never far off', () => {
    // One town walled in by the plates of its neighbours.
    const c = cam(), hex = { q: 5, r: 5 }, town = townBox(c, W, H, hex, look('town')), mid = town.x + town.w / 2;
    const wall = [-80, 80].flatMap((dx) => [-90, -45, 0, 45, 90].map((dy) => ({ dx, dy }))).concat([-90, -45, 45, 90].map((dy) => ({ dx: 0, dy })))
      .map(({ dx, dy }) => ({ pos: { q: 1, r: 1 }, rect: { x: mid + dx - 40, y: town.y + dy, w: 80, h: 45 }, badge: { x: mid + dx - 40, y: town.y + dy, w: 80, h: 45 } }));
    const room = { id: 0, pos: hex, town, forms: [{ w: 150, h: 28 }, { w: 80, h: 28 }, { w: 40, h: 28 }] }, sides = new Map<number, PlateSide | null>();
    expect(placePlates([{ ...room, must: false }], wall, sides).has(0)).toBe(false);
    expect(placePlates([{ ...room, must: true }], wall, new Map()).has(0)).toBe(true);
    // It comes back once there is a clear place.
    expect(placePlates([{ ...room, must: false }], [], sides).get(0)).toMatchObject({ form: 0 });
    const { at, rooms } = crowd(true);
    for (const [id, p] of at) if (id >= 2) {
      const { town } = rooms[id];
      expect(Math.max(town.x - p.x - p.w, p.x - town.x - town.w, town.y - p.y - p.h, p.y - town.y - town.h)).toBeLessThanOrEqual(50);
    }
  });

  /** Two towns, one plate's height apart up the screen, and a unit over the near one whose plate has to stand off. */
  const box = (x: number, y: number, w: number, h: number): Box => ({ x, y, w, h });
  const own = [{ w: 140, h: 40 }, { w: 140, h: 24 }, { w: 40, h: 24 }];
  const pieceAt = (b: Box, held = false): PieceBox => ({ pos: { q: 9, r: 9 }, rect: b, badge: b, held });
  const gap = (a: Box, b: Box) => Math.hypot(Math.max(b.x - a.x - a.w, a.x - b.x - b.w, 0), Math.max(b.y - a.y - a.h, a.y - b.y - b.h, 0));

  it('never stand off by another town, which they would seem to name', () => {
    const calm = { id: 0, pos: { q: 1, r: 1 }, town: box(300, 200, 40, 30), forms: own, must: true }, other = { id: 1, pos: { q: 5, r: 1 }, town: box(400, 290, 40, 30), forms: [{ w: 150, h: 70 }], must: true, alarm: true };
    // Units over and beside the calm town drive its plate off towards the other town.
    const crowd = [box(220, 130, 200, 66), box(200, 196, 96, 60), box(344, 196, 90, 30), box(200, 234, 150, 20)].map((b) => pieceAt(b));
    for (const kept of [undefined, { side: 'below', push: 0.7, lift: 44, form: 0 } as PlateSide]) for (const motion of ['rests', 'still'] as const) {
      const sides = new Map<number, PlateSide | null>(kept ? [[0, kept]] : []), at = placePlates([other, calm], crowd, sides, [], motion).get(0);
      if (at) expect(gap(at, other.town)).toBeGreaterThanOrEqual(Math.min(gap(at, calm.town), 12));
    }
  });

  it('of a city under attack choose first, and the others go elsewhere, shrink or go', () => {
    const attacked = { id: 0, pos: { q: 1, r: 1 }, town: box(300, 200, 40, 30), forms: [{ w: 150, h: 70 }], must: true, alarm: true };
    const calm = { id: 1, pos: { q: 1, r: 3 }, town: box(300, 275, 40, 30), forms: own, must: true };
    const best = placePlates([attacked], [], new Map()).get(0)!;
    // The other plate lies there already, and still makes way.
    const there: PlateSide = { side: 'above', push: 0, lift: 44, form: 0 }, sides = new Map<number, PlateSide | null>([[1, there]]);
    const at = placePlates([attacked, calm], [], sides);
    expect(at.get(0)).toEqual(best);
    expect(meet(at.get(1)!, best)).toBe(0);
    expect(at.get(1)!.form).toBe(0);
    // Hemmed in, it is cut down.
    const wall = [box(0, 306, 640, 300), box(0, 0, 640, 199), box(0, 199, 296, 107), box(420, 199, 220, 107)].map((b) => pieceAt(b));
    const small = placePlates([attacked, calm], wall, new Map());
    expect(small.get(1)!.form).toBeGreaterThan(0);
    expect(meet(small.get(1)!, small.get(0)!)).toBe(0);
    // With the plates of attacked cities all round it, it goes, and does not come back while the view moves.
    const front = Array.from({ length: 70 }, (_, i) => ({ ...attacked, id: 10 + i, town: box(48 + 100 * (i % 7), 63 + 64 * Math.floor(i / 7), 4, 1), forms: [{ w: 100, h: 60 }] }));
    const between = { ...calm, town: box(330, 319, 4, 1) }, gone = new Map<number, PlateSide | null>();
    expect(placePlates([...front, between], [], gone).has(1)).toBe(false);
    expect([placePlates([between], [], gone, [], 'moves').has(1), placePlates([between], [], gone).has(1)]).toEqual([false, true]);
    // Without an attack they keep to the rules of before: both whole.
    expect([...placePlates([{ ...attacked, alarm: false }, calm], [], new Map()).values()].map((p) => p.form)).toEqual([0, 0]);
  });

  it('keep off the whole piece the player has in hand', () => {
    const { rooms } = place([{ q: 5, r: 5 }], [], cam()), free = placePlates(rooms, [], new Map()).get(0)!;
    // The plate lies over its feet only.
    const rect = box(free.x + 50, free.y + 24, 20, 60), piece = { pos: { q: 9, r: 9 }, rect, badge: box(rect.x, rect.y + 45, 20, 15) }, sides = new Map<number, PlateSide | null>();
    expect(placePlates(rooms, [piece], sides).get(0)).toEqual(free);
    expect(meet(placePlates(rooms, [{ ...piece, held: true }], sides, [], 'still').get(0)!, rect)).toBe(0);
  });

  it('stay where they are while the view lies still, until something comes to lie under them', () => {
    const under: PlateSide = { side: 'below', push: 0, lift: 0, form: 0 }, sides = new Map<number, PlateSide | null>([[0, under]]);
    const { rooms } = place([{ q: 5, r: 5 }], [], cam()), low = placePlates(rooms, [], sides, [], 'still').get(0)!;
    expect(sides.get(0)).toEqual(under);
    const piece = { pos: { q: 5, r: 6 }, rect: low, badge: { x: low.x + 50, y: low.y, w: 20, h: 20 } };
    expect(meet(placePlates(rooms, [piece], sides, [], 'still').get(0)!, piece.badge)).toBe(0);
    // Gone again, and it still does not hop.
    const moved = sides.get(0);
    placePlates(rooms, [], sides, [], 'still');
    expect(sides.get(0)).toEqual(moved);
  });

  it('are as long at rest whichever view the player came from', () => {
    const { rooms } = place([{ q: 5, r: 5 }], [], cam()), room = [{ ...rooms[0], must: false, forms: [{ w: 120, h: 30 }, { w: 80, h: 30 }] }], fresh = placePlates(room, [], new Map()).get(0)!;
    // A badge right beside the whole plate, but not on it.
    const badge = { x: fresh.x + fresh.w + 2, y: fresh.y, w: 20, h: 20 }, units = [{ pos: { q: 9, r: 9 }, rect: badge, badge }];
    const short = new Map<number, PlateSide | null>([[0, { side: 'above', push: 0, lift: 0, form: 1 }]]);
    expect(placePlates(room, units, new Map()).get(0)).toEqual(fresh);
    expect(placePlates(room, units, short).get(0)).toEqual(fresh);
  });

  it('one cut short stays short while the view lies still, and is whole again after the next move', () => {
    const { rooms } = place([{ q: 5, r: 5 }], [], cam()), calm = [{ ...rooms[0], must: true, forms: [{ w: 120, h: 30 }, { w: 40, h: 20 }] }];
    const short: PlateSide = { side: 'above', push: 0, lift: 0, form: 1 }, sides = new Map<number, PlateSide | null>([[0, short]]);
    for (const motion of ['still', 'moves', 'still'] as const) { placePlates(calm, [], sides, [], motion); expect(sides.get(0)).toEqual(short); }
    expect(placePlates(calm, [], sides).get(0)).toMatchObject({ form: 0, w: 120 });
  });

  it('keep clear of a garrison\'s badge where it stands zoomed out, at the lower right of the seal', () => {
    const v = { ...view([{ pos: { q: 5, r: 5 } }]), cities: [{ id: 0, pos: { q: 5, r: 5 } }] } as unknown as PlayerView, c = cam(50, 0, 0.6), p = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    const [{ badge }] = restingBadges(v, c, W, H, new Map(), new Map([['5,5', { sorted: v.units }]])), seal = worldToScreen(c, W, H, p.x, p.y);
    expect(badge.x + badge.w / 2).toBeGreaterThan(seal.x); expect(badge.y + badge.h / 2).toBeGreaterThan(seal.y);
    expect(badge.x).toBeLessThan(seal.x + 20);
  });

  it('go along with their towns while the view moves, and take their best places once it rests', () => {
    const under: PlateSide = { side: 'below', push: 0.7, lift: 22, form: 0 }, sides = new Map<number, PlateSide | null>([[0, under], [9, under]]);
    const { rooms } = place([{ q: 5, r: 5 }], [], cam()), low = placePlates(rooms, [], sides, [{ x: 0, y: 0, w: W, h: H }], 'moves').get(0)!;
    // Not even a panel sends it elsewhere, nor a badge right under it, until the view rests.
    expect(sides).toEqual(new Map([[0, under]]));
    const piece = (x: number) => { const badge = { x, y: low.y, w: 20, h: 20 }; return { pos: { q: 5, r: 6 }, rect: badge, badge }; };
    expect(placePlates(rooms, [piece(low.x + 50)], sides, [], 'moves').get(0)).toEqual(low);
    expect(meet(placePlates(rooms, [piece(low.x + 50)], new Map(sides)).get(0)!, piece(low.x + 50).badge)).toBe(0);
    placePlates(rooms, [], sides);
    expect(sides.get(0)).toMatchObject({ side: 'above' });
    // One that went without waits for the rest too.
    const spare = [{ ...rooms[0], must: false }], gone = new Map<number, PlateSide | null>([[0, null]]);
    expect([placePlates(spare, [], gone, [], 'moves').has(0), placePlates(spare, [], gone).has(0)]).toEqual([false, true]);
  });

  it('stay at rest where they are unless they cover something, are cut short or are not over their town', () => {
    const { rooms } = place([{ q: 5, r: 5 }], [], cam()), aside: PlateSide = { side: 'above', push: 0.7, lift: 0, form: 0 }, below: PlateSide = { ...aside, side: 'below' };
    const rest = (kept: PlateSide, units: PieceBox[] = [], built: Box[] = [], motion: 'rests' | 'still' = 'rests') => { const sides = new Map<number, PlateSide | null>([[0, kept]]); const at = placePlates(rooms, units, sides, [], motion, built).get(0)!; return { at, side: sides.get(0) }; };
    const { at } = rest(aside), badge = { x: at.x + 50, y: at.y, w: 20, h: 20 }, piece = { pos: { q: 5, r: 6 }, rect: badge, badge };
    expect(rest(aside).side).toEqual(aside);
    // One a panel sent under its town goes back over it after the next move, not under the player's pointer.
    expect(rest(below).side).toMatchObject({ side: 'above', push: 0, lift: 0 });
    expect(rest(below, [], [], 'still').side).toEqual(below);
    // Nor does it make way for an edge it only grazes.
    const edge = { ...badge, x: at.x + 5, y: at.y - 17 };
    expect(rest(aside, [{ ...piece, rect: edge, badge: edge }]).side).toEqual(aside);
    for (const { side } of [rest(aside, [piece]), rest(aside, [], [badge]), rest({ ...below, lift: 44 })]) { expect(side).toMatchObject({ side: 'above', lift: 0 }); expect(side).not.toEqual(aside); }
  });

  it('slide to another side, also while the map moves, and are there at once without a clock', () => {
    const town = { x: 100, y: 100, w: 40, h: 30 }, over: PlateSide = { side: 'above', push: 0, lift: 0, form: 0 }, under: PlateSide = { ...over, side: 'below' };
    const slides = new Map<number, PlateSlide>(), put = (side: PlateSide, now: number | null, dx = 0, to = slides) => slidePlate(to, 4, side, { ...town, x: 100 + dx }, { x: 60 + dx, y: side === over ? 70 : 133, w: 120, h: 28 }, now);
    expect(put(over, 1000)).toBeNull();
    expect(put(under, 1016)).toEqual({ x: 0, y: -63 });
    const half = put(under, 1091, 30)!;
    expect(half.x).toBeCloseTo(0);
    expect(half.y).toBeLessThan(0);
    expect(half.y).toBeGreaterThan(-32);
    expect(put(under, 1170, 30)).toBeNull();
    const still = new Map<number, PlateSlide>();
    expect([put(over, null, 0, still), put(under, null, 0, still)]).toEqual([null, null]);
  });

  it('step out from under a panel, but not when their town is under it too', () => {
    const { rooms, at } = place([{ q: 5, r: 5 }], [], cam()), { town } = rooms[0], free = at.get(0)!;
    const bar = { x: 0, y: 0, w: W, h: free.y + 10 }, all = { ...bar, h: town.y + town.h };
    expect(meet({ ...placePlates(rooms, [], new Map(), [bar]).get(0)!, w: 120, h: 30 }, bar)).toBe(0);
    // One already placed moves once most of it is under the panel.
    const over: PlateSide = { side: 'above', push: 0, lift: 0, form: 0 }, deep = { ...bar, h: free.y + 20 };
    for (const motion of ['rests', 'still'] as const) {
      expect(placePlates(rooms, [], new Map([[0, over]]), [bar], motion).get(0)).toEqual(free);
      // A town that asks for something shows all of its plate.
      expect(meet({ ...placePlates([{ ...rooms[0], asks: true }], [], new Map([[0, over]]), [bar], motion).get(0)!, w: 120, h: 30 }, bar)).toBe(0);
      expect(meet({ ...placePlates(rooms, [], new Map([[0, over]]), [deep], motion).get(0)!, w: 120, h: 30 }, deep)).toBe(0);
    }
    // More than half the town under it, and the rest still in the open.
    const most = { ...bar, h: town.y + 0.7 * town.h };
    expect(meet({ ...placePlates(rooms, [], new Map(), [most]).get(0)!, w: 120, h: 30 }, most)).toBe(0);
    expect(placePlates(rooms, [], new Map(), [all]).get(0)).toEqual(free);
  });

  it.each([0.7, 0.9, 1.25, 2].flatMap((zoom) => [[zoom, false], [zoom, true]] as const))('leave the room a natural wonder\'s label takes, at %sx, with a unit on it: %s', (zoom, manned) => {
    const c = cam(50, 0, zoom), v = view(manned ? [{ pos: { q: 5, r: 5 } }] : []);
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'Uluru';
    const pills: Box[] = [], ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
    drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, [])();
    expect(pills).toHaveLength(1);
    expect(Math.max(...wonderBoxes(v, c, W, H).map((b) => meet(b.badge, pills[0]!)))).toBeGreaterThan(0.9 * pills[0]!.w * pills[0]!.h);
  });

  it('leaves a built wonder in sight where a place as near its town is free, and covers it before a unit', () => {
    const { rooms } = place([{ q: 5, r: 5 }], [], cam()), sides = new Map<number, PlateSide | null>(), put = (units: PieceBox[], built: Box[], kept = sides, still = false) => placePlates(rooms, units, kept, [], still ? 'still' : 'rests', built).get(0)!;
    const free = put([], []), left = { x: free.x, y: free.y - 10, w: 40, h: 40 };
    // It comes to stand while the view lies still.
    const aside = put([], [left], sides, true);
    expect(meet(aside, left)).toBeLessThan(0.1 * left.w * left.h);
    expect(aside.y).toBe(free.y);
    // It stays there, and does not go back and forth.
    for (const still of [false, true, false]) expect(put([], [left], sides, still)).toEqual(aside);
    // With wonders all round, the plate stays over its town.
    const all = { x: free.x - 400, y: free.y - 400, w: 1000, h: 800 }, round = new Map<number, PlateSide | null>();
    expect([put([], [all], round), put([], [all], round)]).toEqual([free, free]);
    // A piece on the free side sends it over the wonder.
    const box = { x: aside.x + aside.w - 25, y: aside.y - 10, w: 50, h: 50 }, piece = { pos: { q: 9, r: 9 }, rect: box, badge: box };
    expect(meet(put([piece], [left], new Map()), box)).toBe(0);
  });

  const SHAPES = ['Uluru', 'GrandCanyon', 'VictoriaFalls', 'MountFuji', 'GiantsCauseway', 'IguazuFalls', 'HaLongBay', 'GreatBarrierReef'] as const;
  it.each(SHAPES.flatMap((kind, k) => [[50, 0.9], [50, 1.25], [30, 1.25], [75, 1.25]].map(([lean, zoom]) => [kind, lean, zoom, k] as const)))('the label of %s stands just over the wonder\'s own shape, at lean %i and %fx', (kind, lean, zoom, k) => {
    // The renderer's own ground there, wonder and all (`land.rs`, `wonders.rs`): its shape over level ground, 256 heights across two hex sizes.
    expect(readFileSync('../crates/render/src/board/land.rs', 'utf8')).toContain(`pub const OPEN: f32 = ${LEVEL_GROUND};`);
    const raw = readFileSync('../assets/tabletop/wonders/high.u16'), at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE), side = 256;
    const texel = (v: number) => Math.max(0, Math.min(side - 1, Math.round((v / (2 * HEX_SIZE) + 0.5) * side - 0.5)));
    const high = (dx: number, dy: number) => (2 * raw.readUInt16LE(2 * ((k * side + texel(dy)) * side + texel(dx))) / 65535 - 0.5) * HEX_SIZE;
    const inside = (dx: number, dy: number) => Math.max(Math.abs(dx), Math.abs(dx) / 2 + Math.sqrt(3) / 2 * Math.abs(dy)) < 0.93 * Math.sqrt(3) / 2 * HEX_SIZE;
    const on = new Board(tableStandIn(20, 20, 80, (x, y) => LEVEL_GROUND + (inside(x - at.x, y - at.y) ? high(x - at.x, y - at.y) : 0)));
    const c: Camera = { ...at, zoom, table: { lean, turn: 0, board: on } }, v = view([]), pills: Box[] = [], ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = kind;
    drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, [])();
    // The highest point of the hex on the screen, wonder or bare edge, right under the label.
    let top = Infinity;
    for (let dy = -HEX_SIZE; dy <= HEX_SIZE; dy++) for (let dx = -HEX_SIZE; dx <= HEX_SIZE; dx++) if (inside(dx, dy) && Math.abs(dx * zoom) < pills[0]!.w / 2) top = Math.min(top, worldToScreen(c, W, H, at.x + dx, at.y + dy).y);
    const gap = top - (pills[0]!.y + pills[0]!.h);
    // The falls and the Causeway have a crest along the far edge, which may stand up behind the lower half of the label.
    expect(gap).toBeGreaterThan(['VictoriaFalls', 'GiantsCauseway', 'IguazuFalls'].includes(kind) ? -13 : -2);
    expect(gap).toBeLessThan(12);
  });

  it.each([1, 1.25, 1.9, 2.6].flatMap((zoom) => (['hamlet', 'town', 'city', 'metropolis'] as const).flatMap((size) => [[6, 4], [5, 4]].map(([q, r]) => [zoom, size, q, r] as const))))('the label of Mount Fuji stays over the peak beside a town, at %fx beside a %s on %i,%i', (zoom, size, q, r) => {
    const at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE), on = new Board(tableStandIn(20, 20, 80, (x, y) => LEVEL_GROUND + Math.max(0, 50 - 2 * Math.hypot(x - at.x, y - at.y))));
    const c: Camera = { ...at, zoom, table: { lean: 50, turn: 0, board: on } }, v = view([]), pills: Box[] = [], ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'MountFuji';
    const town = townCore(c, W, H, { q, r }, look(size)), peak = worldToScreen(c, W, H, at.x, at.y);
    drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, [], [], new Set(), undefined, false, [town])();
    const [pill] = pills;
    expect(meet(pill!, town)).toBe(0);
    expect(pill!.y + pill!.h).toBeLessThan(peak.y + 2);
    expect(Math.abs(pill!.x + pill!.w / 2 - peak.x)).toBeLessThanOrEqual(pill!.w / 2 + 1e-9);
  });

  it('a wonder\'s label has a short pin at the foot of its hex where a town sent it there, and only then', () => {
    const c = cam();
    const draw = (covers: Box[], towns: Box[], units: Parameters<typeof view>[0] = [], spots = new Map(), moves = false) => {
      const v = view(units);
      (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'Uluru';
      const pills: Box[] = [], lines: { x: number; y: number }[] = [], ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }), lineTo: (x: number, y: number) => lines.push({ x, y }), moveTo: (x: number, y: number) => lines.push({ x, y }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
      drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, covers, [], new Set(), spots, moves, towns)();
      return { pill: pills[0]!, lines };
    };
    const free = draw([], []), wall = [{ x: free.pill.x - 60, y: free.pill.y - 5, w: free.pill.w + 120, h: free.pill.h + 10 }], spots = new Map();
    expect(free.lines).toHaveLength(0);
    const { pill, lines: [from, to] } = draw([], wall, [], spots);
    // From the wonder's own hex to the label, and no further than that hex is deep.
    expect(hexUnder(c, W, H, from!.x, from!.y)).toEqual({ q: 5, r: 5 });
    expect(from!.y).toBeLessThan(pill.y); expect(pill.y - from!.y).toBeLessThan(20);
    expect(to!.y).toBeGreaterThanOrEqual(pill.y);
    // It keeps the pin while the view moves on, away from the town.
    expect(draw([], [], [], spots, true).lines).not.toHaveLength(0);
    // Sent down by a banner or a panel, or for a piece, it has none.
    const banner = draw(wall, []), piece = draw([], [], [{ pos: { q: 5, r: 5 } }]);
    for (const { pill: at, lines } of [banner, piece]) { expect(at.y).toBe(pill.y); expect(lines).toHaveLength(0); }
  });

  it('the pin of a wonder\'s label shows at every lean and zoom, and moves smoothly with the view', () => {
    const v = view([]), spots = new Map(), base = cam();
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'Uluru';
    const middle = hexToPixel({ q: 5, r: 5 }, HEX_SIZE), board = new Board(tableStandIn(20, 20, LEVEL_GROUND, () => LEVEL_GROUND));
    for (const lean of [20, 25, 35, 50, 70, 90]) for (const zoom of [0.75, 1, 1.25, 2, 2.6]) {
      let last: { x: number; y: number } | null = null;
      for (let turn = 25; turn <= 65; turn += 0.5) {
        const c: Camera = { ...base, ...middle, zoom, table: { lean, turn, board } }, pills: Box[] = [], ends: { x: number; y: number }[] = [];
        const ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }), moveTo: (x: number, y: number) => ends.push({ x, y }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
        const wall = turn === 25 ? [{ x: 0, y: 0, w: W, h: worldToScreen(c, W, H, middle.x, middle.y).y - 8 }] : [];
        drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, [], [], new Set(), spots, turn !== 25, wall)();
        const [dot] = ends, [pill] = pills;
        expect(hexUnder(c, W, H, dot!.x, dot!.y)).toEqual({ q: 5, r: 5 });
        // Its dot is clear of the label, with some line between them.
        expect(pill!.y - dot!.y).toBeGreaterThan(8);
        if (last) expect(Math.hypot(dot!.x - last.x, dot!.y - last.y)).toBeLessThan(1.5);
        last = dot!;
      }
    }
  });

  it('a wonder\'s label lowered for its pin steps aside from a second town below', () => {
    const c: Camera = { ...hexToPixel({ q: 5, r: 5 }, HEX_SIZE), zoom: 0.75, table: { lean: 20, turn: 28, board: new Board(tableStandIn(20, 20, LEVEL_GROUND, () => LEVEL_GROUND)) } }, v = view([]), pills: Box[] = [], ends: { x: number; y: number }[] = [];
    c.y += 280;
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'Uluru';
    const ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }), moveTo: (x: number, y: number) => ends.push({ x, y }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
    const towns = [townCore(c, W, H, { q: 6, r: 4 }, look('hamlet')), townCore(c, W, H, { q: 3, r: 8 }, look('city'))];
    drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, [], [], new Set(), undefined, false, towns)();
    expect(ends).not.toHaveLength(0);
    for (const town of towns) expect(meet(pills[0]!, town)).toBe(0);
  });

  it('a wonder\'s label stands clear over its peak, and not far over the wonder\'s own shape', () => {
    const raw = readFileSync('../assets/tabletop/wonders/high.u16'), size = raw.length / SHAPES.length;
    SHAPES.forEach((kind, k) => {
      let top = 0;
      for (let i = k * size; i < (k + 1) * size; i += 2) top = Math.max(top, raw.readUInt16LE(i));
      const room = WONDER_HIGH[kind] - (2 * top / 65535 - 0.5) * HEX_SIZE;
      expect(room, kind).toBeGreaterThan(0);
      expect(room, kind).toBeLessThan(6);
    });
    const c = cam(), v = view([]), pills: Box[] = [], ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'MountFuji';
    drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, [])();
    const at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    expect(pills[0]!.y + pills[0]!.h).toBeLessThan(board.at(c, W, H, at.x, at.y, LEVEL_GROUND + WONDER_HIGH.MountFuji).y);
  });

  it('a wonder\'s label goes to the foot of its hex when something lies over it', () => {
    const c = cam(), v = view([]), at = (covers: Box[]) => { const pills: Box[] = [], ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true }); drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, covers)(); return pills[0]!; };
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'Uluru';
    const free = at([]), compass = { x: free.x - 20, y: free.y - 50, w: 80, h: 80 };
    expect(meet(at([compass]), compass)).toBe(0);
    expect(at([compass]).y).toBeGreaterThan(free.y);
  });

  it('keep a stem to a town they do not lie right over', () => {
    const town = { x: 100, y: 100, w: 40, h: 20 };
    expect(plateStem(town, { x: 60, y: 70, w: 120, h: 27 }, [])).toBeNull();
    expect(plateStem(town, { x: 60, y: 20, w: 120, h: 27 }, [])).toEqual({ from: { x: 120, y: 100 }, to: { x: 120, y: 47 } });
    // It starts at the walls, never among the houses, and a plate right against them needs none.
    expect(plateStem(town, { x: 60, y: 145, w: 120, h: 27 }, [])).toEqual({ from: { x: 120, y: 120 }, to: { x: 120, y: 145 } });
    expect(plateStem(town, { x: 165, y: 96, w: 120, h: 28 }, [])).toEqual({ from: { x: 140, y: 110 }, to: { x: 165, y: 110 } });
    for (const at of [{ x: 60, y: 123 }, { x: 143, y: 96 }, { x: 60, y: 96 }]) expect(plateStem(town, { ...at, w: 120, h: 28 }, [])).toBeNull();
  });

  it('draw no stem across a piece that stands in the town', () => {
    const town = { x: 100, y: 100, w: 40, h: 20 }, piece = { x: 108, y: 70, w: 24, h: 60 };
    // Right under the piece there is no line. Further off it starts below the base.
    expect(plateStem(town, { x: 60, y: 133, w: 120, h: 27 }, [piece])).toBeNull();
    expect(plateStem(town, { x: 60, y: 160, w: 120, h: 27 }, [piece])).toEqual({ from: { x: 120, y: 133 }, to: { x: 120, y: 160 } });
    expect(plateStem(town, { x: 170, y: 96, w: 120, h: 28 }, [piece])).toEqual({ from: { x: 140, y: 110 }, to: { x: 170, y: 110 } });
    expect(plateStem(town, { x: 170, y: 96, w: 120, h: 28 }, [{ x: 300, y: 70, w: 24, h: 60 }])).toEqual({ from: { x: 140, y: 110 }, to: { x: 170, y: 110 } });
  });
});
