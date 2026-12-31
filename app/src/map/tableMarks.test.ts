import sizes from '../../../crates/render/unitScale.json';
import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import { BUILDING_NAME, FACTIONS, UNIT_KINDS } from '../data';
import { hexToPixel, tileIndex } from '../hex';
import type { BuildingKind, Faction, PlayerView, UnitView } from '../types';
import { CITY_TIERS, cityTier, type CityTier } from './cityArt';
import type { TownLook } from './cityOrigin';
import { AIR_BEHIND, AIR_BESIDE, AIR_BESIDE_HEADING, BESIDE_AIR, HEX_SIZE, sealRadius, townStack } from './grid';
import { AFLOAT, STONE } from './gunKind';
import { alarmBy } from './render';
import { badgeRadius, badgeRect, clashStart, drawPieceBadge, leftMark, pieceHeight, pieceShape, pieceRise, pieceSpot, townPlate, restingBadges, shotStart, TOWN_REACH, townBox, townCore, townReach, townTower, uncoverPieces, weaponSpot } from './tableMarks';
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
    const ship = pieceShape(v, at, 'Rome'), high = pieceHeight(v, at, 'Rome');
    expect(high).toBeLessThan(afoot);
    const c = cam(), place = hexToPixel(at.pos, HEX_SIZE);
    expect(pieceSpot(c, W, H, place, ship).half).toBe(22.5 * sizes['unit-ship']);
    expect(pieceSpot(c, W, H, place, high).half).toBeLessThan(22.5 * sizes['unit-ship']);
  });

  it('uses the hand and drawn aim only for the two foot bows in the near view', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Archer', owner: 0 }]), at = v.units[0];
    const composite = { ...at, kind: 'CompositeArcher' as const };
    for (const bow of [at, composite]) {
      expect(shotStart(v, bow, 'Rome', -1, true).rear).toBeDefined();
      expect(shotStart(v, bow, 'Rome').rear).toBeUndefined();
    }
    expect(shotStart(v, composite, 'Athens', -1, true)).toEqual(shotStart(v, composite, 'Athens'));
    expect(shotStart(v, at, 'Egypt', -1, true)).toEqual(shotStart(v, at, 'Egypt'));
    expect(shotStart(v, { ...at, owner: 255 }, undefined, -1, true).rear).toBeUndefined();
    v.tiles[21].terrain = 'Coast';
    expect(shotStart(v, at, 'Rome', -1, true).rear).toBeUndefined();
  });

  it('matches each throw to the visible figure, even though the Inca use the Archer icon', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Archer', owner: 0 }]);
    for (const [kind, faction, missile] of [['Archer', 'Inca', 'sling'], ['CompositeArcher', 'Athens', 'javelin']] as const) {
      const man = { ...v.units[0], kind };
      expect(clashStart(v, man, faction).missile).toBe(missile);
      expect(clashStart(v, man, undefined).missile).toBeUndefined();
      for (const near of [false, true]) {
        expect(shotStart(v, man, faction, -1, near).missile).toBe(missile);
        expect(shotStart(v, man, undefined, -1, near).missile).toBeUndefined();
        expect(shotStart(v, { ...man, owner: 255 }, faction, -1, near).missile).toBeUndefined();
        const water = view([{ pos: { q: 1, r: 1 }, kind, owner: 0 }]);
        water.tiles[21].terrain = 'Coast';
        expect(shotStart(water, man, faction, -1, near).missile).toBeUndefined();
      }
    }
  });

  it('lets a shot go from the weapon itself, and from the deck on the water', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Archer' }]), at = v.units[0], usual = { reach: 14, side: 0, high: pieceHeight(v, at, 'Rome') * 0.6, tail: false };
    expect(shotStart(v, at, 'Rome')).toEqual(usual);
    // The Chariot's bow is behind its horses, not over them, and its arrows leave by the feathers so the shafts don't lie over the cart.
    expect(shotStart(v, at, 'Egypt')).toEqual({ reach: -1, side: 2, high: 27, tail: true });
    expect(shotStart(v, { ...at, kind: 'Artillery' }, 'Egypt').reach).toBe(25 * sizes['unit-artillery']);
    v.tiles[21].terrain = 'Coast';
    for (const kind of ['Archer', 'Artillery'] as const) expect(shotStart(v, { ...at, kind }, 'Egypt')).toEqual({ ...usual, reach: 14 * sizes['unit-ship'], high: 17 * 0.6 * sizes['unit-ship'] - 2.772 * (sizes['unit-ship'] - 1) });
  });

  it('lets a Keshig shoot over his horse\'s head, and from the deck afloat like everyone else', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Cataphract' }]), at = v.units[0], usual = { reach: 14, side: 0, high: pieceHeight(v, at, 'Rome') * 0.6, tail: false };
    expect(shotStart(v, at, 'Mongols')).toEqual({ reach: 15, side: -3, high: 38.5, tail: true });
    expect(shotStart(v, at, 'Rome')).toEqual(usual);
    expect(shotStart(v, { ...at, kind: 'CompositeArcher' }, 'Mongols')).toEqual(usual);
    v.tiles[21].terrain = 'Coast';
    expect(shotStart(v, at, 'Mongols')).toEqual(shotStart(v, at, 'Rome'));
  });

  it('keeps every shot at the shooter, even when a Keshig looks like a lancer', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Cataphract' }]), at = v.units[0];
    const from = { x: 0, y: 0 }, to = { x: 200, y: 0 };
    expect(clashStart(v, at, undefined).strike).toBe('thrust');
    expect(weaponSpot(from, { from, to }, shotStart(v, at, undefined))).toEqual({ x: 14, y: 0 });
    for (const kind of UNIT_KINDS) for (const faction of [undefined, ...FACTIONS]) {
      expect(shotStart(v, { ...at, kind }, faction).strike, `${kind} of ${faction}`).toBeUndefined();
    }
  });

  it('brings a short hand weapon to the defender’s rim but leaves a reaching point and a gun at their measured tips', () => {
    const from = { x: 0, y: 0 }, to = { x: 60, y: 0 };
    const point = (reach: number, side = 0) => weaponSpot(from, { from, to }, { reach, side, strike: 'thrust' });
    expect(point(36)).toEqual({ x: 48, y: 0 });
    const oblique = point(30, 8);
    expect(Math.hypot(oblique.x - to.x, oblique.y - to.y)).toBeCloseTo(12);
    expect(point(54)).toEqual({ x: 54, y: 0 });
    expect(weaponSpot(from, { from, to }, { reach: 30, side: 5 })).toEqual({ x: 30, y: 5 });
  });

  it('measures reach from the defender’s stand without turning the weapon towards its stack slot', () => {
    const to = { x: 0, y: 0 }, defender = { x: 16.704, y: -4.32 };
    const spear = { reach: 32.1, side: 0.5, strike: 'thrust' as const };
    const west = weaponSpot({ x: 37.4, y: 0 }, { from: { x: 62, y: 0 }, to }, spear, defender);
    expect(west).toEqual({ x: defender.x + 12, y: defender.y });
    const east = weaponSpot({ x: -37.4, y: 0 }, { from: { x: -62, y: 0 }, to }, spear, defender);
    expect(east.x).toBeLessThan(defender.x);
    expect(Math.hypot(east.x - defender.x, east.y - defender.y)).toBeCloseTo(12);
  });

  it('keeps an overshooting hand weapon on the struck side even for a diagonal attack', () => {
    const from = { x: 0, y: 0 }, to = { x: -36, y: 48 }, stand = { x: -18, y: 24 };
    for (const strike of ['thrust', 'cut'] as const) {
      const p = weaponSpot(stand, { from, to }, { reach: 54, side: 3.7, strike });
      expect(p.x).toBeCloseTo(-28.8);
      expect(p.y).toBeCloseTo(38.4);
    }
    expect(weaponSpot(stand, { from, to }, { reach: 54, side: 0 }).x).toBeCloseTo(-50.4);
  });

  /** Return a corner as the renderer sees it. Row zero can differ from the mesh. */
  const posed = (mesh: Buffer, skin: Buffer, poses: Buffer, bones: number, row = 0) => {
    const whole = Math.floor(row), part = row - whole;
    const frames = part ? [[whole, 1 - part], [whole + 1, part]] as const : [[whole, 1]] as const;
    return (k: number) => {
      const from = [mesh.readFloatLE(k * 24), mesh.readFloatLE(k * 24 + 4), mesh.readFloatLE(k * 24 + 8)] as const;
      if (!bones) return from;
      const to: [number, number, number] = [0, 0, 0];
      for (let j = 0; j < 4; j++) for (const [frame, share] of frames) {
        const by = skin[k * 8 + 4 + j]! / 255 * share;
        if (!by) continue;
        for (let axis = 0; axis < 3; axis++) {
          const m = ((frame * bones + skin[k * 8 + j]!) * 12 + axis * 4) * 4;
          to[axis]! += by * (from[0] * poses.readFloatLE(m) + from[1] * poses.readFloatLE(m + 4) + from[2] * poses.readFloatLE(m + 8) + poses.readFloatLE(m + 12));
        }
      }
      return to;
    };
  };

  it.each([
    ['crossbowman', 'Crossbowman', 'Rome', true], ['arquebusier', 'Arquebusier', 'Rome', true], ['musketman', 'Musketman', 'Rome', true],
    ['rifleman', 'Rifleman', 'Rome', true],
    ['scout', 'Scout', 'Rome', 20],
    ['foot', 'Spearman', 'Rome', 19],
    ['barbarian-spearman', 'Spearman', 'Rome', 19],
    ['spartan-hoplite', 'Spearman', 'Sparta', 19],
    ['eagle-warrior', 'Spearman', 'Aztecs', 19],
    ['phalangite', 'Phalangite', 'Russia', 19],
    ['legionary', 'Phalangite', 'Rome', 19],
    ['gaesatae', 'Phalangite', 'Celts', 19],
    ['pikeman', 'Pikeman', 'Rome', 19],
    ['reislaufer', 'Pikeman', 'Switzerland', 19],
    ['tagmatic-soldier', 'Pikeman', 'Byzantium', 19],
    ['horseman', 'Horseman', 'Rome', 30],
    ['cataphract', 'Cataphract', 'Rome', 30],
    ['rider', 'Knight', 'Rome', 26],
    ['elephant', 'Knight', 'India', 34],
    ['cavalry', 'Cavalry', 'Russia', 30],
    ['trench-infantry', 'TrenchInfantry', 'Rome', 19],
    ['gun', 'FieldCannon', 'Rome', true], ['howitzer', 'Howitzer', 'Rome', true], ['artillery', 'Artillery', 'Rome', true],
    ['landship', 'EarlyTank', 'Rome', false], ['carrier', 'MechanisedInfantry', 'Rome', 3],
    ['tank', 'Tank', 'Rome', 3], ['panzer', 'Tank', 'Germany', 3], ['main-battle-tank', 'MainBattleTank', 'Rome', 3], ['autonomous-armour', 'AutonomousArmour', 'Rome', 3],
    ['rockets', 'RocketArtillery', 'Rome', false], ['chariot', 'Archer', 'Egypt', false], ['keshig', 'Cataphract', 'Mongols', false], ['walker', 'HunterKiller', 'Rome', 3],
  ] as const)('lets a shot go from where the weapon is on the model: %s', (pack, kind, faction, barrel) => {
    const at = `../assets/tabletop/unit-${pack}/`, { bones, clips: { strike }, models, base } = JSON.parse(readFileSync(`${at}manifest.json`, 'utf8'));
    const mesh = readFileSync(`${at}mesh.v`), skin = readFileSync(`${at}skin.v`), poses = readFileSync(`${at}poses.f32`);
    const corner = posed(mesh, skin, poses, bones, strike.first + CONTACT * (strike.count - 1));
    // Every corner of the finest model as the shot goes: how far ahead, to the right, and up. A model faces along its y, with its right at -x.
    const [first, count] = models[pack].levels[0].corners as [number, number];
    // Of the rocket truck only its tubes (bone 2) count, or a part of the cab nearby would do.
    const scale = (sizes as Record<string, number>)[`unit-${pack}`] ?? 1;
    const own = (i: number) => pack !== 'rockets' || skin[(first + i) * 8] === 2;
    const corners = Array.from({ length: count }, (_, i) => {
      const k = first + i, to = corner(k);
      return { ahead: to[1]! * scale, right: -to[0]! * scale, up: to[2]! * scale - base.high * (scale - 1), bone: skin[k * 8]! };
    }).filter((_, i) => own(i));
    const v = view([{ pos: { q: 1, r: 1 }, kind, owner: pack === 'barbarian-spearman' ? 255 : 0 }]), { reach, side, high } = clashStart(v, v.units[0], faction);
    const turn = pack === 'panzer' || pack === 'main-battle-tank' ? Math.PI / 36 : 0;
    const off = (c: Omit<typeof corners[number], 'bone'>) => Math.hypot(c.ahead * Math.cos(turn) - c.right * Math.sin(turn) - reach,
      c.ahead * Math.sin(turn) + c.right * Math.cos(turn) - side, c.up - high);
    // A number is the weapon's bone, where the stone or the Hunter-Killer's feet reach as far as the gun: the middle of the muzzle's rim, where that bone ends.
    const gun = corners.filter((c) => c.bone === barrel), end = Math.max(...gun.map((c) => c.ahead)), rim = gun.filter((c) => c.ahead > end - 0.2);
    const middle = (of: (c: typeof corners[number]) => number) => (Math.max(...rim.map(of)) + Math.min(...rim.map(of))) / 2;
    const tip = typeof barrel === 'number' ? { ahead: end, right: middle((c) => c.right), up: middle((c) => c.up) }
      : barrel ? corners.reduce((a, b) => b.ahead > a.ahead ? b : a) : corners.reduce((a, b) => off(b) < off(a) ? b : a), now = [tip.ahead, tip.right, tip.up].map((n) => n.toFixed(1)).join(', ');
    // The two bows have no such end, and the tubes lie behind the cab: there something of the model must be where the arrow starts.
    expect(off(tip), `unit-${pack} has changed: ${barrel ? 'its weapon ends' : 'the nearest part of it is'} at from(${now}), and its row in tableMarks.ts says ${reach}, ${side}, ${high}`).toBeLessThan(typeof barrel === 'number' ? 0.5 : barrel ? 3 : 2.5);
  });

  it.each(['tank', 'panzer', 'main-battle-tank', 'autonomous-armour'])('holds the muzzle on target across the two release samples of %s', (pack) => {
    const at = `../assets/tabletop/unit-${pack}/`;
    const { bones, clips: { strike } } = JSON.parse(readFileSync(`${at}manifest.json`, 'utf8'));
    const poses = readFileSync(`${at}poses.f32`);
    const gun = (row: number) => poses.subarray((row * bones + 3) * 48, (row * bones + 4) * 48);
    const first = strike.first + Math.floor(CONTACT * (strike.count - 1));
    expect(strike.hit).toBe(CONTACT);
    expect(gun(first)).toEqual(gun(first + 1));
    expect(gun(first + 2)).not.toEqual(gun(first));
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

  const AIRCRAFT = { biplane: 'Biplane', fighter: 'Fighter', 'jet-fighter': 'JetFighter', 'stealth-fighter': 'StealthFighter',
    bomber: 'Bomber', 'jet-bomber': 'JetBomber', 'stealth-bomber': 'StealthBomber', drones: 'CombatDrone' } as const;
  /** Scale about the top of the stone. The foot of a rod within the stone cannot affect its outline. */
  const corners = (pack: string) => {
    const at = `../assets/tabletop/unit-${pack}/`, mesh = readFileSync(`${at}mesh.v`);
    const { base: { rest, high }, bones = 0 } = JSON.parse(readFileSync(`${at}manifest.json`, 'utf8'));
    const skin = bones ? readFileSync(`${at}skin.v`) : Buffer.alloc(0);
    const corner = posed(mesh, skin, bones ? readFileSync(`${at}poses.f32`) : Buffer.alloc(0), bones);
    const scale = (sizes as Record<string, number>)[`unit-${pack}`] ?? 1;
    const points = Array.from({ length: mesh.length / 24 }, (_, i) => {
      const [x, y, z] = corner(i), width = skin[i * 8] === 0 && z <= Math.fround(high) ? 1 : scale;
      return [x * width, y * width, high + (z - high) * scale] as const;
    });
    return { rest, points };
  };
  /** The outermost corners of an aircraft, without its stone. */
  const plane = (pack: string) => {
    const body = corners(pack).points.filter((p) => p[2] > 6), outer = new Set<typeof body[number]>();
    for (let k = 0; k < 600; k++) {
      const z = 1 - (2 * k + 1) / 600, r = Math.sqrt(1 - z * z), a = k * 2.39996, far = (p: readonly number[]) => p[0]! * r * Math.cos(a) + p[1]! * r * Math.sin(a) + p[2]! * z;
      outer.add(body.reduce((best, p) => far(p) > far(best) ? p : best));
    }
    return [...outer];
  };
  it.each(Object.entries(AIRCRAFT))('stands clear of the %s, low on the screen and from straight above, whichever way it flies', (pack, kind) => {
    const v = view([{ pos: { q: 1, r: 1 }, kind }]), high = pieceShape(v, v.units[0]!, 'Rome'), points = plane(pack), aim = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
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
    expect(least, where).toBeGreaterThan(0);
  });
  /** How far a model at rest comes out in each of 48 directions, for every 2 units of its height and what is next to them. */
  const outline = (pack: string, heading?: number) => {
    const { rest, points } = corners(pack);
    const cos = Math.cos(heading ?? rest), sin = Math.sin(heading ?? rest), ways = Array.from({ length: 48 }, (_, k) => [Math.cos(k * Math.PI / 24), Math.sin(k * Math.PI / 24)] as const), bands = new Map<number, number[]>();
    for (const [x, y, z] of points) {
      const band = Math.floor(z / 2), east = cos * x - sin * y, south = sin * x + cos * y;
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
    const planes = Object.keys(AIRCRAFT).filter((p) => p !== 'drones').map((p) => [p, outline(p), outline(p, AIR_BESIDE_HEADING)] as const), apart = (a: number, b: number) => { const p = townStack(a), q = townStack(b); return { x: q.x - p.x, y: q.y - p.y }; };
    for (const pack of readdirSync('../assets/tabletop').filter((p) => p.startsWith('unit-') && !p.endsWith('-close')).map((p) => p.slice(5))) {
      if (planes.some(([p]) => p === pack)) continue;
      const piece = outline(pack);
      for (const [name, plane, beside] of planes) for (const [place, back] of [[BESIDE_AIR, AIR_BESIDE], [0, AIR_BEHIND], ...pack === 'settler' ? [[1, AIR_BEHIND]] : []] as const)
        expect(gap(piece, back === AIR_BESIDE ? beside : plane, apart(place!, back!)), `${name} at ${back}, ${pack} at ${place}`).toBeGreaterThan(0.3);
    }
    // No stone beside one unit goes farther over the edge of the hex than one of two units, the first with the largest stone there is. Behind two there is only room farther out, where a large city goes on.
    const over = (i: number, stone: number) => { const { x, y } = townStack(i); return Math.max(Math.abs(x), Math.abs(x) / 2 + Math.abs(y) * Math.sqrt(3) / 2) + stone - HEX_SIZE * Math.sqrt(3) / 2; };
    for (const [place, stone] of [[BESIDE_AIR, 20], [AIR_BESIDE, 13]] as const) expect(over(place, stone), `${place}`).toBeLessThanOrEqual(over(0, 20));
  }, 20_000);
  it('of an aircraft covers nothing of its neighbours, and little of the one straight behind a shared city on a turned table', () => {
    const v = view([{ pos: { q: 1, r: 1 }, kind: 'Fighter' }]), at = hexToPixel({ q: 5, r: 5 }, HEX_SIZE);
    const ring = [[1, 0], [1, -1], [0, -1], [-1, 0], [-1, 1], [0, 1]].map(([q, r]) => hexToPixel({ q: 5 + q!, r: 5 + r! }, HEX_SIZE));
    const [plane, man] = (['Fighter', 'Archer'] as const).map((kind) => pieceShape(v, { ...v.units[0]!, kind }, 'Rome'));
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
      const c = cam(50, 0, zoom), boxes = restingBadges(v, c, W, H, new Map([[0, 'Rome']]), new Map([['5,5', { sorted: v.units }]]), plane, besieged).map((b) => b.badge);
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
    const { base, bones: count } = JSON.parse(readFileSync(`${at}manifest.json`, 'utf8')) as { base: { rest: number }, bones: number };
    const mesh = readFileSync(`${at}mesh.v`), skin = readFileSync(`${at}skin.v`), all: number[][] = [];
    const corner = posed(mesh, skin, readFileSync(`${at}poses.f32`), count);
    for (let k = 0; k < mesh.length / 24; k++) {
      const shares = [...skin.subarray(k * 8 + 4, k * 8 + 8)], bone = bones[skin[k * 8 + shares.indexOf(Math.max(...shares))]!];
      if (/^(mahout|warrior)(\.head)?$/.test(bone!)) all.push([...corner(k)]);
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
  it('knows the stone that the board leaves out, and how deep a boat lies', () => {
    expect(STONE).toBe(rust('rings', 'STONE'));
    expect(AFLOAT).toBeCloseTo(STONE + rust('afloat', 'DRAFT') * sizes['unit-ship']);
  });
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
    expect(pieceHeight(v, { ...at, kind: 'Tank' }, 'India')).toBeCloseTo(27 * sizes['unit-tank'] - 2.772 * (sizes['unit-tank'] - 1));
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
      const [piece] = restingBadges(view([{ pos: { q: 5, r: 5 } }]), cam(50, 0, zoom), W, H, new Map([[0, 'Rome']]), new Map([['5,5', { sorted: view([{ pos: { q: 5, r: 5 } }]).units }]]));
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
      const c = cam(lean, turn, zoom), as = look(size, Number(age)), reach = townReach(as), room = seen(c, as), plate = townPlate(room.town, room.tower, room.forms[0]!);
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

  it.each([0.7, 0.9, 1.25, 2].flatMap((zoom) => [[zoom, false], [zoom, true]] as const))('leave the room a natural wonder\'s label takes, at %sx, with a unit on it: %s', (zoom, manned) => {
    const c = cam(50, 0, zoom), v = view(manned ? [{ pos: { q: 5, r: 5 } }] : []);
    (v.tiles[tileIndex({ q: 5, r: 5 }, 20, 20)] as { wonder?: string }).wonder = 'Uluru';
    const pills: Box[] = [], ctx = new Proxy({ measureText: () => ({ width: 27 }), roundRect: (x: number, y: number, w: number, h: number) => pills.push({ x, y, w, h }) }, { get: (o, k) => (o as Record<PropertyKey, unknown>)[k] ?? (() => {}), set: () => true });
    drawWonderBadges(ctx as unknown as CanvasRenderingContext2D, v, c, W, H, 1, false, [])();
    expect(pills).toHaveLength(1);
    expect(Math.max(...wonderBoxes(v, c, W, H).map((b) => meet(b, pills[0]!)))).toBeGreaterThan(0.9 * pills[0]!.w * pills[0]!.h);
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

});
