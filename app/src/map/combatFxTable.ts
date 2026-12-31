// Drawing the combat plan (combatFx.ts) over the 3D table. The board and its pieces are solid, so its fights are too: small shaded
// missiles with a soft shadow on the ground, a short warm flash, thrown earth, and smoke of its own. No ink,
// outline, spike or ring: those belong to the engraved 2D map, and over a painted miniature they look like a cartoon.
// Everything is small, so that a figure stays in sight while it's hit, and it all steps aside for the plates.
import { ARC, fallTimes, INTERCEPT_BURSTS, interceptImpacts, interceptPoses, rnd, type CombatPlan, type FxCapture, type FxClash, type FxDeath, type FxIntercept, type FxLoot, type FxShot, type Pt, type ShotKind } from './combatFx';
import { AIR_HEIGHT, GUNPOWDER, HEAVY, PER_SHOT, visibleAirAt, cachedSprite, drawAircraft, drawInterceptLabel, drawLootAmount, drawPlane, drawRazed, drawTrail, easeOut, playFx, washDab, type AirShade, type FxView } from './combatFxDraw';
import { airPlanImage } from '../unitArt';
import { AFLOAT, groundScale, lowered, onStone, STONE } from './gunKind';
import { MACHINES, type Poses } from './unitPoses';
import type { Missile } from './tableMarks';
import type { Rect } from './compass';
import { unitClass } from '../data';
import type { Faction, Terrain, UnitKind } from '../types';

/** What goes up in flames where it lands. A stone, a ball and small shot only hit. */
const BURSTS: ReadonlySet<ShotKind> = new Set(['shell', 'rocket', 'drone', 'bombs']);
// The throwers' first empty hand is at row 24, just after the firing cue.
const THROW_RELEASE = 1000 * (24 / 67 - 0.35);
export type Ground = 'earth' | 'sand' | 'snow' | 'stone' | 'water';
export interface TableView extends FxView {
  /** Where a point this high over the ground is on screen (world units). */
  up(p: Pt, rise: number, kind?: UnitKind): Pt;
  factionOf?: ReadonlyMap<number, Faction>;
  /** What a hit throws up here. */
  ground(p: Pt): Ground;
  /** The towns' plates: smoke thins out over them. */
  plates: readonly Rect[];
  /** The visible defender’s stand in world coordinates at the instant of the blow. */
  defender?(c: FxClash | FxShot): (Pt & { kind?: UnitKind; owner?: number }) | null;
  /** Includes painted stand-ins and the ghosts of units that die later this turn. */
  visibleShooter?(id: number): boolean;
  previousT?: number;
  badges?: readonly { rect: Rect }[];
  reducedMotion?: boolean;
}

/** How far a thing's shadow falls from it on the ground for each unit of height: the board's sun (`SUN` in crates/render/src/board/light.rs). */
const SHADE = { x: 1.3, y: -0.7 };
/** Heights in world units: a weapon in the hand, the middle of a struck figure, the top of a town's wall. A figure's are counted in its pack, from the foot of the stone that isn't drawn. */
const HAND = 26 - STONE, CHEST = 16 - STONE, WALL = 10;
/** Where a single shot meets a boat, a rider and a shield. */
const DECK = 9 - AFLOAT, SADDLE = 23 - STONE, SHIELD = 20 - STONE;

type Thrown = Ground | 'wood' | 'metal';
const THROWN: Record<Thrown, readonly [string, string, string]> = {
  earth: ['#9c8c69', '#61543c', '#352d22'], sand: ['#e2c793', '#b8965f', '#7d6038'], snow: ['#ffffff', '#d5dee2', '#94a4ae'],
  stone: ['#d2c6aa', '#968970', '#574c40'], water: ['#f4f8f6', '#bfd3d4', '#83a3aa'], wood: ['#b98d58', '#80592f', '#3d2817'], metal: ['#8b867c', '#3f3b36', '#191614'],
};
/** What hangs in the air after a hit, from its lit side to its shaded one. */
type Air = Ground | 'sunlit' | 'smoke' | 'soot' | 'fire';
const AIR: Record<Air, readonly [string, string, string]> = {
  earth: ['184,164,124', '112,95,67', '60,50,36'], sand: ['230,206,158', '190,160,112', '134,106,70'], snow: ['255,255,255', '226,233,237', '164,178,190'],
  stone: ['236,226,202', '196,182,154', '120,106,86'], water: ['252,254,253', '214,227,227', '150,176,182'],
  sunlit: ['250,238,208', '224,205,166', '126,102,72'],
  smoke: ['240,238,230', '203,202,196', '136,138,140'], soot: ['128,118,106', '74,67,60', '34,30,27'], fire: ['255,226,150', '240,146,54', '122,52,26'],
};

/** A rolling puff, lit from the upper left as the pieces are: rounded lobes over one another, solid in its middle and soft at its edge. */
const billow = (tone: Air, variant: number) => cachedSprite(`table-air-${tone}${variant}`, (g) => {
  const [light, body, dark] = AIR[tone];
  washDab(g, 49, 52, 44, 41, body, 0.62);
  washDab(g, 53, 59, 36, 31, dark, 0.6);
  for (let i = 0; i < 11; i++) {
    const a = i * 2.4 + variant * 1.9, d = 9 + 15 * rnd(variant, i + 800), r = 13 + 8 * rnd(variant, i + 810), x = 47 + Math.cos(a) * d, y = 47 + Math.sin(a) * d * 0.9, up = Math.max(0, Math.min(1, (112 - x * 0.7 - y * 1.1) / 60));
    washDab(g, x + r * 0.22, y + r * 0.3, r * 1.1, r, dark, 0.2);
    washDab(g, x, y, r, r * 0.94, body, 0.42);
    washDab(g, x - r * 0.24, y - r * 0.3, r * 0.72, r * 0.64, light, 0.1 + 0.42 * up);
  }
});

/** What a hit throws up out of a kind of land. */
export const groundUnder = (land: Terrain | null | undefined): Ground =>
  land === 'Coast' || land === 'Ocean' ? 'water' : land === 'Desert' ? 'sand' : land === 'Tundra' ? 'snow' : land === 'Mountains' ? 'stone' : 'earth';

/** A lump lit from the left, as the pieces are. */
function lump(kind: Thrown, variant: number): HTMLCanvasElement | null {
  return cachedSprite(`table-lump-${kind}${variant}`, (g) => {
    // A drop is a soft thing drawn out along its way, a plank a short straight one.
    if (kind === 'water') { washDab(g, 48, 48, 46, 17, '244,250,250', 0.6); return; }
    const [light, body, dark] = THROWN[kind], n = 7;
    g.beginPath();
    if (kind === 'wood') for (const [x, y] of [[4, 38], [90 - variant * 8, 36], [94 - variant * 8, 52], [8, 58]]) g.lineTo(x, y);
    // A torn plate, its corners bent.
    else if (kind === 'metal') for (const [x, y] of [[8, 34 + variant * 9], [40 + variant * 9, 20], [90, 36], [74 - variant * 8, 70], [30, 62]]) g.lineTo(x, y);
    else for (let i = 0; i < n; i++) {
      const a = i / n * Math.PI * 2, r = 26 + rnd(variant, i + 500) * 18;
      g.lineTo(48 + Math.cos(a) * r, 48 + Math.sin(a) * r * 0.8);
    }
    g.closePath();
    const shade = g.createLinearGradient(16, 26, 78, 70);
    shade.addColorStop(0, light); shade.addColorStop(0.5, body); shade.addColorStop(1, dark);
    g.fillStyle = shade;
    g.fill();
  });
}

/** A round shot: iron, or a dressed stone. */
function round(stone: boolean): HTMLCanvasElement | null {
  return cachedSprite(stone ? 'table-stone' : 'table-ball', (g) => {
    const shade = g.createRadialGradient(34, 34, 3, 46, 48, 44);
    for (const [at, color] of stone ? [[0, '#e0d3b8'], [0.35, '#b3a487'], [0.75, '#75695a'], [1, '#453d34']] as const : [[0, '#b9b4aa'], [0.22, '#6d6a66'], [0.6, '#35332f'], [1, '#171513']] as const) shade.addColorStop(at, color);
    g.fillStyle = shade;
    g.beginPath(); g.arc(48, 48, 42, 0, Math.PI * 2); g.fill();
    if (stone) for (let i = 0; i < 12; i++) washDab(g, 48 + (rnd(7, i) - 0.5) * 56, 48 + (rnd(8, i) - 0.5) * 56, 8, 6, i % 2 ? '222,210,184' : '78,68,56', 0.3);
  });
}

/** A shell, rocket or bomb lying nose to the right, its upper side lit. */
function shellSprite(kind: 'shell' | 'rocket' | 'bombs'): HTMLCanvasElement | null {
  return cachedSprite(`table-${kind}`, (g) => {
    const [light, body, dark] = kind === 'shell' ? ['#b9a67c', '#6f5a34', '#2c2214'] : kind === 'rocket' ? ['#b4b2a4', '#6a6a5e', '#292a25'] : ['#a3a68c', '#5d604c', '#23251d'];
    const half = kind === 'rocket' ? 8 : kind === 'shell' ? 13 : 16, tail = kind === 'shell' ? 14 : 10;
    const shade = g.createLinearGradient(0, 48 - half, 0, 48 + half);
    shade.addColorStop(0, body); shade.addColorStop(0.25, light); shade.addColorStop(0.55, body); shade.addColorStop(1, dark);
    if (kind !== 'shell') {
      g.fillStyle = dark; g.beginPath(); g.moveTo(8, 48 + half * 1.25); g.lineTo(26, 48); g.lineTo(8, 48 - half * 1.25); g.closePath(); g.fill();
      g.fillStyle = body; g.beginPath(); g.moveTo(8, 48 - half * 1.25); g.lineTo(30, 48 - half * 0.3); g.lineTo(12, 48); g.closePath(); g.fill();
    }
    g.fillStyle = shade;
    g.beginPath(); g.moveTo(tail, 48 - half * 0.7);
    g.bezierCurveTo(30, 48 - half * 1.15, 62, 48 - half * 1.1, 90, 48);
    g.bezierCurveTo(62, 48 + half * 1.1, 30, 48 + half * 1.15, tail, 48 + half * 0.7);
    g.closePath(); g.fill();
  });
}

const STILL: Pt = { x: 0, y: 0 };
const softShadow = () => cachedSprite('table-shadow', (g) => washDab(g, 48, 48, 46, 46, '24,17,10', 0.8));

/** The light of a hit: hot low in its middle, amber licking out unevenly, and nothing at its edge. */
const glowSprite = (variant: number) => cachedSprite(`table-glow${variant}`, (g) => {
  washDab(g, 48, 52, 45, 40, '196,88,30', 0.42);
  for (let i = 0; i < 9; i++) {
    const a = i / 9 * Math.PI * 2 + rnd(variant, i + 700), d = 10 + 15 * rnd(variant, i + 710), r = 9 + 9 * rnd(variant, i + 720);
    washDab(g, 48 + Math.cos(a) * d, 50 + Math.sin(a) * d * 0.9, r, r * 1.15, i % 3 ? '236,142,56' : '250,190,104', 0.55);
  }
  washDab(g, 47, 52, 17, 15, '255,226,164', 0.85);
});

/** The shadows of arrows. */
const ARROW_SHADE = 'rgba(24,17,10,0.12)';
/** An arrow or a crossbow's bolt lying nose to the right, its upper side lit, a little stout for its length so that it reads from
 *  the usual height. One that stands in the ground has its head buried. */
function shaftSprite(kind: 'arrows' | 'bolts' | 'javelin', stuck: boolean): HTMLCanvasElement | null {
  return cachedSprite(`table-${kind}${stuck ? '-stuck' : ''}`, (g) => {
    const bolt = kind === 'bolts', half = bolt ? 4.6 : 3, vane = bolt ? 8.5 : 8, long = bolt ? 24 : 27, neck = bolt ? 72 : 78;
    const fill = (light: string, body: string, dark: string, high: number, points: readonly (readonly [number, number])[]) => {
      const shade = g.createLinearGradient(0, 48 - high, 0, 48 + high);
      shade.addColorStop(0, light); shade.addColorStop(0.5, body); shade.addColorStop(1, dark);
      g.fillStyle = shade;
      g.beginPath();
      for (const [x, y] of points) g.lineTo(x, 48 + y);
      g.closePath(); g.fill();
    };
    fill('#d3a86c', '#8d6238', '#3a2616', half, [[5, -half], [neck + 2, -half], [neck + 2, half], [5, half]]);
    if (kind === 'javelin') {
      // The Peltast's leaf-shaped iron head, with no feathers.
      fill('#eceded', '#9aa1a4', '#3f4447', 5, [[neck, -2], [84, -5], [95, 0], [84, 5], [neck, 2]]);
      return;
    }
    // Two feathers in sight, the lower in shade.
    fill('#f4ead0', '#dccba4', '#b39c72', vane, [[2, -vane], [long - 6, -vane * 0.9], [long + 5, -half * 0.7], [7, -half * 0.7]]);
    fill('#b8a47c', '#94805c', '#5d4c34', vane, [[7, half * 0.7], [long + 5, half * 0.7], [long - 6, vane * 0.9], [2, vane]]);
    if (stuck) return;
    const wide = bolt ? 8 : 6.5;
    fill('#eceded', '#9aa1a4', '#3f4447', wide, bolt ? [[neck, -half], [neck + 5, -wide], [95, 0], [neck + 5, wide], [neck, half]] : [[neck, -2], [neck + 4, -wide], [95, 0], [neck + 4, wide], [neck, 2]]);
  });
}
/** What the eye keeps of a fast thing: light where it is, nothing where it was. */
const streakSprite = () => cachedSprite('table-streak', (g) => {
  for (let i = 0; i < 24; i++) washDab(g, 92 - i * 3.6, 48, 7, 34 * (1 - i / 26), '244,235,212', 0.4 * (1 - i / 24));
});
/** How many a volley shows here, how long one is (hexes), and how long it stays in the ground (ms). */
const VOLLEY = { arrows: { n: 9, wall: 12, gap: 18, long: 0.43, release: 14, interval: 16, ink: 20 }, bolts: { n: 5, wall: 7, gap: 30, long: 0.36, release: 17, interval: 25, ink: 14 } }, STANDS = 950;
// The same landing poses on the two fall clocks. In unitPoses, k + k(1-k)² reaches
// 430/700 at 340 ms for people and horses, and 260/700 at 164 ms for machines.
const LANDS = { body: 430, machine: 260 }, MELEE_LANDS = { body: 340, machine: 164 };

const glintSprite = () => cachedSprite('table-glint', (g) => { washDab(g, 48, 48, 44, 40, '255,238,196', 0.5); washDab(g, 48, 48, 17, 15, '255,253,244', 0.95); });
// The spearhead and its brief steel underside share the glint's one draw.
const thrustSprite = () => cachedSprite('table-thrust', (g) => {
  for (const shade of [true, false]) for (let i = 0; i <= 38; i++) {
    const k = i / 38, r = 1 + 4 * Math.sin(k * 2.6);
    washDab(g, 8 + 76 * k, shade ? 50.5 : 48, 3.8, r, shade ? '49,63,69' : '242,235,216', (shade ? 0.36 : 0.54) * Math.sqrt(k));
  }
  washDab(g, 84, 48, 12, 10, '255,238,196', 0.55);
  washDab(g, 84, 48, 6, 5, '255,253,244', 0.95);
});
/** The flame at a gun's mouth, blown out to the right. */
const tongueSprite = () => cachedSprite('table-tongue', (g) => {
  for (let i = 0; i < 11; i++) washDab(g, 14 + i * 6.4, 48 + (rnd(5, i) - 0.5) * 7, 12, 16 * Math.sin(Math.PI * (0.22 + 0.72 * i / 11)), i < 7 ? '242,160,70' : '205,96,38', 0.5);
  for (let i = 0; i < 6; i++) washDab(g, 13 + i * 6, 48, 9, 7.5 - i * 0.7, '255,236,184', 0.75);
});

// The centre of the hull in the original pack. Drones fly above the stand.
const hullHeight = (kind: UnitKind, faction?: Faction) => onStone(kind === 'CombatDrone' ? 24 : kind === 'EarlyTank' || kind === 'MechanisedInfantry' ? 9 : 13, groundScale(kind, faction)) - lowered(kind);

/** How much of a machine there is to burn: a gun has only its powder, a rocket truck its whole load. Then the size of the flame that stays on
 *  the wreck, where that is smaller: a rocket truck's wreck is low, and would be lost behind its own fire. */
const BLAZE: Readonly<Record<string, readonly [all: number, flame?: number]>> = {
  FieldCannon: [0.62], CombatDrone: [0.68], Howitzer: [0.75], Artillery: [0.8], MainBattleTank: [1.08], AutonomousArmour: [1.08], RocketArtillery: [1.18, 0.6],
};
/** How many puffs make its column of smoke, and when the last is gone (ms after the loss). */
const COLUMN = 22, SMOKE_GONE = 1230;
/** Machines lost together share the air, or a turn with many losses would end in one cloud: how thick the smoke of each is. */
const pyres = new WeakMap<CombatPlan, number>();
function pyreOf(plan: CombatPlan): number {
  let known = pyres.get(plan);
  if (known === undefined) pyres.set(plan, known = 1 / (1 + 0.12 * Math.max(0, plan.deaths.filter((d) => MACHINES.has(d.unit.kind)).length - 1)));
  return known;
}

/** Several blows on one hex share its smoke, so that a crowd of them doesn't bury the piece. */
const shares = new WeakMap<CombatPlan, Map<FxShot | FxClash, number>>();
function shareOf(plan: CombatPlan): Map<FxShot | FxClash, number> {
  const known = shares.get(plan);
  if (known) return known;
  const out = new Map<FxShot | FxClash, number>(), at = new Map<string, number>();
  for (const blow of [...plan.shots, ...plan.clashes, ...plan.answers ?? []]) {
    const key = `${Math.round(blow.to.x)},${Math.round(blow.to.y)}`, n = at.get(key) ?? 0;
    out.set(blow, 1 / (1 + 0.6 * n));
    at.set(key, n + 1);
  }
  shares.set(plan, out);
  return out;
}

export function drawTableFx(ctx: CanvasRenderingContext2D, plan: CombatPlan, t: number, v: TableView, deathAt: (d: FxDeath) => Pt) {
  // From the usual height of the view the marks are a third larger for their hex than close up, so that they still read. Arrows grow slower still.
  const hp = v.hexPx, more = Math.max(1, Math.min(1.35, 1.6 - hp / 180)), mark = hp * more, shaft = Math.min(mark, 47 + hp * 0.3), share = shareOf(plan);
  const shades = new Path2D();

  /** How much of a puff of this size may show here: none of it over a town's sign. */
  const clearOf = (rects: readonly Rect[], x: number, y: number, r: number) => {
    let k = 1;
    for (const p of rects) {
      if (x + r < p.x || y + r < p.y || x - r > p.x + p.w || y - r > p.y + p.h) continue;
      const d = Math.hypot(Math.max(p.x - x, 0, x - p.x - p.w), Math.max(p.y - y, 0, y - p.y - p.h));
      k = Math.min(k, Math.max(0, (d - r * 0.4) / (r * 0.45)));
    }
    return k;
  };
  const veil = (x: number, y: number, r: number) => clearOf(v.plates, x, y, r);
  const overBadge = (px: number, py: number, r: number) => v.badges?.some(({ rect: b }) => px + r > b.x && px - r < b.x + b.w && py + r > b.y && py - r < b.y + b.h);
  // All round an explosion, or in a fan away from the attacker for a melee blow.
  const scatter = (share: number, away?: number) => away == null ? share * Math.PI * 2 : away + (share - 0.5) * 2.4;
  /** Puffs that set out from one place: each goes its own way out and up, quickly and then slower, swelling and thinning. Sizes in hexes. */
  const air = (tone: Air, seed: number, t0: number, life: number, x: number, y: number, n: number, small: number, big: number, out: number, up: number, alpha: number, lean: Pt = STILL, away?: number, flash = false, guardBadges = false) => {
    const dt = t - t0;
    if (dt < 0 || dt > life * 1.2) return;
    for (let i = 0; i < n; i++) {
      const k = dt / (life * (0.7 + 0.5 * rnd(seed, i * 5 + 1)));
      if (k >= 1) continue;
      const a = scatter((i + rnd(seed, i * 5 + 2)) / n, away), e = 1 - (1 - k) ** 3, d = out * (0.5 + 0.5 * rnd(seed, i * 5 + 3)) * e * mark, h = up * (0.35 + 0.65 * rnd(seed, i * 5 + 4)) * (0.75 * e + 0.25 * k) * mark;
      const px = x + Math.cos(a) * d + lean.x * k * mark, py = y + Math.sin(a) * d * 0.55 - h + lean.y * k * mark, r = (small + (big - small) * easeOut(k)) * mark;
      if (guardBadges && overBadge(px, py, r)) continue;
      const opacity = alpha * Math.min(1, dt / 40) * (1 - k) ** 1.2 * veil(px, py, r);
      const fleck = flash && tone !== 'water' && i === 0 && dt < 100;
      stamp(fleck ? glowSprite(seed % 3) : billow(tone, (seed + i) % 3), px, py, r, r, opacity);
    }
  };
  const stamp = (sprite: HTMLCanvasElement | null, x: number, y: number, w: number, h: number, alpha: number) => {
    if (!sprite || alpha <= 0.01) return;
    ctx.globalAlpha = Math.min(1, alpha);
    ctx.drawImage(sprite, x - w, y - h, w * 2, h * 2);
  };
  /** An aircraft's own shape on the ground, seen on the slant. */
  const airShade: AirShade = (craft, x, y, ang, size, alpha) => {
    const img = airPlanImage(craft);
    if (!img) return;
    const sprite = cachedSprite(`table-shade-${craft}`, (g) => {
      const k = 88 / Math.max(img.naturalWidth, img.naturalHeight), iw = img.naturalWidth * k, ih = img.naturalHeight * k;
      g.drawImage(img, 48 - iw / 2, 48 - ih / 2, iw, ih);
      g.globalCompositeOperation = 'source-in';
      g.fillStyle = '#18110a'; g.fillRect(0, 0, 96, 96);
    });
    if (!sprite) return;
    const r = size / 2 * 96 / 88;
    ctx.save();
    ctx.translate(x, y); ctx.scale(1, 0.72); ctx.rotate(ang);
    ctx.globalAlpha = 0.34 * alpha;
    ctx.drawImage(sprite, -r, -r, r * 2, r * 2);
    ctx.restore();
  };
  const glow = (t0: number, x: number, y: number, r: number, life = 130) => {
    const k = (t - t0) / life;
    const wide = r * more * (0.75 + 0.4 * k);
    if (k >= 0 && k < 1) stamp(glowSprite(Math.floor(t0) % 3), x, y, wide, wide, (1 - k * k) * veil(x, y, r));
  };
  /** A few puffs seen from far away: powder where it was fired, what is lost, looted or breached, and a dogfight. All of it scales with the hex. */
  const speck = (tone: Air, seed: number, t0: number, life: number, p: Pt, n: number, big: number, climb: number, thick: number) => air(tone, seed, t0, life, p.x, p.y, n, big * 0.4, big, 0.3, climb, thick);
  /** A blow from far away: sunlit dust that rolls out low, most of it on the near side, and leaves the struck piece in sight. A dark foot sets it off from
   *  pale land, snow and sea. It is gone when the shortest turn ends (`total` in combatFx.ts). */
  const wave = (on: Ground, seed: number, t0: number, p: Pt, thick: number, flash: boolean) => {
    const k = (t - t0) / 780;
    if (k < 0 || k >= 1) return;
    const e = easeOut(k), show = thick * Math.min(1, (t - t0) / 40) * (1 - k ** 1.6), tone = on === 'earth' || on === 'sand' ? 'sunlit' : on;
    stamp(softShadow(), p.x, p.y + hp * 0.14, hp * (0.3 + 0.5 * e), hp * (0.18 + 0.27 * e), 0.75 * show * veil(p.x, p.y, hp * 0.6));
    if (flash) glow(t0, p.x, p.y, Math.min(8, hp * 0.5), 220);
    for (let i = 0; i < 13; i++) {
      // From a little behind it on one side, round the front, to a little behind it on the other. The far ones go first, under the near.
      const turn = (i % 2 ? 1 : -1) * (1 - (i + rnd(seed, i * 4 + 1)) / 13) * 1.95, out = hp * (0.12 + (0.3 + 0.38 * rnd(seed, i * 4 + 2)) * e), r = hp * (0.12 + (0.13 + 0.2 * rnd(seed, i * 4 + 3) ** 2) * (0.35 + 0.65 * e));
      const x = p.x + Math.sin(turn) * out * 1.15, y = p.y + hp * 0.1 + Math.cos(turn) * out * 0.55 - hp * 0.2 * rnd(seed, i * 4) * e;
      stamp(billow(tone, (seed + i) % 3), x, y, r * 1.2, r, show * (0.65 + 0.35 * rnd(seed, i * 4 + 2)) * veil(x, y, r));
    }
  };
  /** The middle of a shaft `len` long that points along `d`, when a share `k` of its way is behind it and `p` is there on its path. Its point is on the path.
   *  But out of a bow held up at `tail` the feathers leave the hand, whatever way the shaft points, and the point is back on the path as it lands. */
  const laid = (p: Pt, d: Pt, len: number, k: number, tail?: boolean) => {
    const lead = tail ? len * 0.95 * (1 - k) : 0;
    return { x: p.x + d.x * (lead - len * 0.45), y: p.y + d.y * (lead - len * 0.45), lead };
  };
  /** Something on its way from far away: no smaller than the eye can hold, and the light it leaves behind. Three arrows stand for a volley. They leave the
   *  weapon `held` one after another, and spread out on their way. Where nothing holds one, they start side by side over the middle of the hex. */
  const flying = (s: FxShot, a: Pt, b: Pt, held?: { tail?: boolean; missile?: Missile } | null) => {
    const high = Math.hypot(b.x - a.x, b.y - a.y) * (s.fieldCannon ? 0.05 : ARC[s.kind]) * 4;
    const delay = held?.missile ? THROW_RELEASE : 0, volley = !held?.missile && (s.kind === 'arrows' || s.kind === 'bolts') ? s.kind : null;
    for (let j = 0; j < (volley ? 3 : 1); j++) {
      const k = (t - s.launch - delay) / (s.flight - delay) - j * 0.07, off = volley ? (j - 1) * hp * 0.2 : 0;
      if (s.fieldCannon && holdBall(s)) {
        const r = Math.max(1.8, hp * 0.11);
        stamp(round(false), b.x, b.y, r, r, 1);
      }
      if (k < 0 || k >= 1) continue;
      const path = (q: number) => { const out = off * (held ? 1 - (1 - q) ** 2 : 1); return { x: a.x + (b.x - a.x) * q + out * 0.5, y: a.y + (b.y - a.y) * q + out - high * q * (1 - q) }; };
      const p = path(k), r = Math.max(1.8, hp * 0.11), back = path(Math.max(0, k - 0.3)), long = Math.min(1, hp * 1.4 / (Math.hypot(p.x - back.x, p.y - back.y) || 1));
      const was = path(Math.max(0, k - 0.02)), next = path(Math.max(k, 0.001)), one = Math.hypot(next.x - was.x, next.y - was.y) || 1, d = { x: (next.x - was.x) / one, y: (next.y - was.y) / one };
      const at = volley ? laid(p, d, hp * 0.84, k, held?.tail) : p;
      streak({ x: at.x + (back.x - p.x) * long, y: at.y + (back.y - p.y) * long }, at, r * 1.2);
      if (volley) turned(shaftSprite(volley, false), at.x, at.y, hp * 0.42, Math.atan2(d.y, d.x), d.x < 0);
      else if (held?.missile === 'javelin') turned(shaftSprite('javelin', false), p.x - d.x * hp * 0.45, p.y - d.y * hp * 0.45, hp * 0.48, Math.atan2(d.y, d.x), d.x < 0);
      else stamp(round(held?.missile === 'sling'), p.x, p.y, r, r, 1);
    }
  };
  const glintAlpha = (k: number, x: number, y: number) => (1 - k) * veil(x, y, hp * 0.17);
  const glint = (t0: number, x: number, y: number) => {
    const k = (t - t0) / 110;
    if (k >= 0 && k < 1) stamp(glintSprite(), x, y, hp * 0.17, hp * 0.17, glintAlpha(k, x, y));
  };
  /** Lumps thrown up out of the ground at (x, y), falling back and lying there a moment. `low` ones are only kicked aside, and gone sooner. */
  const thrown = (kind: Thrown, seed: number, t0: number, x: number, y: number, reach: number, n: number, low = false, away?: number, chips = false) => {
    const dt = t - t0, lies = low ? 200 : 400, life = low ? 320 : 700;
    if (dt < 0 || dt > life) return;
    for (let i = 0; i < n; i++) {
      const own = (280 + rnd(seed, i + 610) * 200) * (low ? 0.6 : 1), k = Math.min(1, dt / own);
      // Water falls back into the water.
      if (kind === 'water' && k === 1) continue;
      // Space the four chips across a narrower fan so they clear the dust and stay on the gun side.
      const angle = rnd(seed, i + 620), travel = rnd(seed, i + 630);
      const a = scatter(chips ? 0.25 + (i + angle) / (2 * n) : angle, away);
      const d = reach * (chips ? 0.6 + 0.4 * travel : 0.3 + 0.7 * travel) * mark, high = reach * (0.45 + 0.75 * rnd(seed, i + 640)) * mark * (low ? 0.3 : 1);
      const px = x + Math.cos(a) * d * k, py = y + Math.sin(a) * d * 0.6 * k, r = Math.max(1, mark * (chips ? 0.036 + 0.03 * rnd(seed, i + 650) : 0.026 + 0.075 * rnd(seed, i + 650) ** 2));
      const ly = py - 4 * high * k * (1 - k), show = (dt < lies ? 1 : (life - dt) / (life - lies)) * veil(px, ly, r);
      if (chips && overBadge(px, ly, r)) continue;
      if (kind === 'water') turned(lump(kind, 0), px, ly, r * 1.25, Math.atan2(Math.sin(a) * d * 0.6 - 4 * high * (1 - 2 * k), Math.cos(a) * d), false, show);
      else if (kind === 'wood' || kind === 'metal') turned(lump(kind, i % 3), px, ly, mark * (kind === 'wood' ? 0.09 : 0.075 + 0.055 * rnd(seed, i + 650)), a + k * (kind === 'wood' ? 2 : 5), false, show);
      else stamp(lump(kind, i % 3), px, ly, r, r, show);
    }
  };
  /** The little one arrow throws up where it goes into the ground. */
  const kick = (seed: number, t0: number, at: Pt, x: number, y: number, dustOnly: boolean) => {
    // Beside a short shaft a clod looks like another arrowhead.
    if (!dustOnly) thrown(v.ground(at), seed, t0, x, y, 0.16, 2);
    air(v.ground(at), seed, t0, 420, x, y, 2, 0.04, 0.12, 0.05, 0.12, 0.8);
  };
  /** A heavy thing comes down at the ground point (x, y): what lies there goes up beside the piece and rolls out low over the ground. Powder burns first, and its `fumes` drift `away` from the piece and its banner. */
  const burst = (seed: number, t0: number, on: Ground, x: number, y: number, size: number, powder: boolean, thick: number, along: Pt, away = 1, fumes: Air = 'soot', fieldCannon = false, flash?: Pt) => {
    if (t < t0 || t > t0 + 1700) return;
    // Keep all the pieces. Reserve one of the Field Cannon's 31 stamps for the held ball.
    const wet = on === 'water', pieces = Math.round(13 * size), puffs = fieldCannon ? 30 - pieces : 21;
    air(on, seed + 1, t0, wet ? 640 : 950, x, y + mark * 0.03, Math.ceil(puffs / 2), 0.1 * size, 0.3 * size, 0.66 * size, 0.07, thick);
    // What it dug out goes up in a sheaf, widest at the top, and drops back.
    air(on, seed + 2, t0, wet ? 600 : 780, x, y - mark * 0.05, Math.floor(puffs / 2), 0.1 * size, 0.23 * size, 0.24 * size, 1.05 * size, thick, along);
    thrown(on, seed, t0, x, y, 0.85 * size, pieces);
    if (!powder) return;
    if (!wet) air(fumes, seed + 3, t0 + 90, 1350, x, y - mark * 0.16, 11, 0.13 * size, 0.34 * size, 0.2 * size, 0.8 * size, 0.72 * thick, { x: away * 0.5, y: -0.05 });
    air('fire', seed + 4, t0, 260, flash?.x ?? x, flash?.y ?? y - mark * 0.12, 5, 0.1 * size, 0.22 * size, 0.17 * size, 0.26 * size, 1);
    glow(t0, flash?.x ?? x, flash?.y ?? y - hp * 0.12, hp * 0.52 * Math.min(1, size), 120);
  };
  /** Bodies meet at (x, y), `rise` over the ground: a jolt of dust, and earth from under their feet. */
  const jolt = (seed: number, t0: number, on: Ground, x: number, y: number, rise: number, size: number, thick: number, along: Pt, away?: number, flash = false) => {
    air(on, seed + 5, t0, 620, x, y, 5, 0.06 * size, 0.2 * size, 0.4 * size, 0.08, 0.7 * thick, along, away);
    air(on === 'water' ? 'water' : 'earth', seed + 6, t0, 380, x, y - rise, 3, 0.04 * size, 0.13 * size, 0.12 * size, 0.06, 0.75 * thick, along, away, flash);
    thrown(on, seed, t0, x, y, 0.5 * size, Math.round(7 * size), true, away);
  };
  /** Powder going off at a weapon's mouth: a tongue of flame, and a bank of smoke that rolls out ahead and hangs there. */
  const report = (seed: number, t0: number, x: number, y: number, dx: number, dy: number, size: number) => {
    const k = (t - t0) / 110;
    if (k >= 0 && k < 1) turned(tongueSprite(), x + dx * hp * 0.3 * size, y + dy * hp * 0.3 * size, hp * 0.42 * size * (0.7 + 0.3 * k), Math.atan2(dy, dx), dx < 0, 1 - k * k);
    air('smoke', seed, t0, 1150, x + dx * hp * 0.16 * size, y + dy * hp * 0.16 * size, size > 0.8 ? 10 : 6, 0.08 * size, 0.27 * size, 0.18 * size, 0.12, 0.8, { x: dx * 0.5 * size, y: dy * 0.5 * size - 0.12 });
  };

  // The endpoint is also the origin of the burst. Hold it for one frame at 30 Hz or two at
  // 60 Hz. If a slow frame skipped the hold, show it once as the flight crosses impact.
  function holdBall(s: FxShot) {
    const hit = s.launch + s.flight, last = v.previousT;
    return t >= hit && (t < hit + 1000 / 30 || last != null && last >= s.launch && last < hit);
  }

  // Mask just the markers near this flight. Separate clips keep overlapping labels covered.
  function underLabels(a: Pt, b: Pt) {
    ctx.save();
    const pad = 2 * hp + Math.hypot(b.x - a.x, b.y - a.y) / 2;
    const mask = ({ x, y, w, h }: Rect) => {
      if (x > Math.max(a.x, b.x) + pad || x + w < Math.min(a.x, b.x) - pad ||
          y > Math.max(a.y, b.y) + pad || y + h < Math.min(a.y, b.y) - pad) return;
      const path = new Path2D();
      path.rect(0, 0, v.w, v.h);
      path.rect(x, y, w, h);
      ctx.clip(path, 'evenodd');
    };
    v.badges?.forEach(badge => mask(badge.rect));
    v.figures?.forEach(mask);
  }

  const droneBob = (k: number) => Math.sin(k * 18) * hp * 0.03;
  function shot(s: FxShot) {
    const b = v.toScreen(s.to), thick = share.get(s) ?? 1, on: Ground = s.atCity ? 'stone' : v.ground(s.to), lands = s.launch + s.flight;
    const volleyHit = (sx: number) => {
      if (s.hit) air(s.atCity ? 'stone' : 'earth', s.seed + 3, lands, 420, b.x - sx * hp * 0.05, b.y - hp * (s.atCity ? 0.2 : 0.36), 4, 0.03, 0.12, 0.12, 0.08, 0.8 * thick, { x: sx * 0.12, y: 0 });
      if (s.atCity) thrown('stone', s.seed, lands, b.x, b.y, 0.34, 8);
    };
    const puff = (at: Pt, sx: number) => air(on === 'water' || s.atCity ? on : 'earth', s.seed + 6, lands, 380, at.x, at.y, 3, 0.032, 0.104, 0.096, 0.06, 0.75 * thick, { x: sx * 0.12, y: 0 });
    // A hit can be reported without showing its source. Don't trace a flight back into fog.
    // Cities fire from their walls and aircraft check visibility at release below.
    if (!s.city && s.kind !== 'bombs' && v.visibleShooter && (s.shooter == null || !v.visibleShooter(s.shooter))) {
      if (t < lands) return;
      if (v.far) wave(on, s.seed, lands, b, thick, false);
      else if (s.kind === 'arrows' || s.kind === 'bolts') volleyHit(0);
      else if (s.kind === 'shot') puff(b, 0);
      else burst(s.seed, lands, on, b.x, b.y, s.kind === 'drone' ? 0.7 : (BURSTS.has(s.kind) ? 1 : 0.8) * (s.atCity ? 1.25 : 1), false, thick, STILL);
      return;
    }
    const held = v.muzzle?.(s), missile = s.kind === 'arrows' ? held?.missile : undefined;
    const volley = !missile && (s.kind === 'arrows' || s.kind === 'bolts') ? VOLLEY[s.kind] : null;
    const a = v.toScreen(s.from);
    const plane = s.kind === 'bombs' ? v.plane?.(s, 'striker', t) : undefined, solid = !!plane?.solid;
    // Bombs let go out of this seat's sight fall unseen, and the others all the way, wherever the aircraft goes meanwhile.
    const release = plane && v.plane?.(s, 'striker', s.launch), dropped = solid && release?.at, unseen = !!release && release.share <= 0;
    const dist = Math.hypot(b.x - a.x, b.y - a.y) || 1, sx = (b.x - a.x) / dist, sy = (b.y - a.y) / dist;
    // One missile from a hand or an arquebus. Siege engines keep their own heavy shots.
    const single = s.kind === 'shot' || !!missile;
    const n = single ? 1 : volley ? volley[s.city ? 'wall' : 'n'] : PER_SHOT[s.kind];
    const target = (s.fieldCannon || single) && s.hit && !s.atCity ? v.defender?.(s) : null;
    const height = on === 'water' ? DECK : target?.kind && MACHINES.has(target.kind) ? hullHeight(target.kind, v.factionOf?.get(target.owner ?? -1))
      : target?.kind && unitClass(target.kind) === 'Mounted' ? SADDLE : SHIELD;
    const struck = target && v.up(target, height, on === 'water' ? undefined : target.kind);
    const contact = struck ? { x: struck.x - sx * hp / 6, y: struck.y - sy * hp / 6 } : null;
    if (v.far) {
      // From the weapon, also where the piece stands beside the middle of its hex.
      const out = held ?? { x: a.x, y: a.y - hp * 0.5 };
      if (!unseen && (!solid || dropped)) flying(s, dropped || out, contact ?? b, held);
      if (GUNPOWDER.has(s.kind)) speck('smoke', s.seed + 9, s.launch, 800, { x: out.x + (b.x - out.x) * 0.12, y: out.y + (b.y - out.y) * 0.12 + hp * 0.14 }, 3, 0.34, 0.2, 0.85);
      wave(on, s.seed, s.launch + s.flight, b, thick, s.hit && BURSTS.has(s.kind));
      return;
    }
    // On screen, one unit of height at each end, and where its shadow falls. In between they change evenly enough.
    const rise = (p: Pt, g: Pt) => { const q = v.up(p, 10); return { x: (q.x - g.x) / 10, y: (q.y - g.y) / 10 }; };
    const shade = (p: Pt, g: Pt) => { const q = v.toScreen({ x: p.x + SHADE.x * 10, y: p.y + SHADE.y * 10 }); return { x: (q.x - g.x) / 10, y: (q.y - g.y) / 10 }; };
    const upA = rise(s.from, a), upB = rise(s.to, b), shA = shade(s.from, a), shB = shade(s.to, b);
    const span = Math.hypot(s.to.x - s.from.x, s.to.y - s.from.y);
    const arc = missile ? span * (missile === 'sling' ? 0.18 : 0.12) : s.fieldCannon ? 0.05 * span : ARC[s.kind] * span + (s.kind === 'shot' ? 0 : 4);
    const z0 = s.city ? WALL : HAND, z1 = s.atCity ? WALL * 0.6 : n > 1 || HEAVY.has(s.kind) ? 0 : CHEST;
    // A shot leaves the weapon itself where the piece has one in its hands.
    const slip = held ? { x: held.x - a.x - upA.x * z0, y: held.y - a.y - upA.y * z0 } : { x: 0, y: 0 };
    const mouth = { x: a.x + upA.x * z0 + slip.x, y: a.y + upA.y * z0 + slip.y };
    if (GUNPOWDER.has(s.kind)) {
      const big = s.kind !== 'shot';
      // The barrel points up along the arc.
      const lift = 4 * arc * (upA.y / Math.max(1, dist)), aim = Math.hypot(sx, sy + lift) || 1;
      report(s.seed, s.launch, mouth.x, mouth.y, sx / aim, (sy + lift) / aim, big ? 1.15 : 0.7);
      // A gun's own blast lifts the dust from under it.
      if (big && !s.city) air(v.ground(s.from), s.seed + 40, s.launch, 700, a.x + sx * hp * 0.2, a.y + sy * hp * 0.2, 5, 0.05, 0.17, 0.42, 0.03, 0.5);
    }
    const heavy = HEAVY.has(s.kind), edge = s.kind === 'ball' || s.kind === 'stone' ? 0.62 : 0.4, side = Math.abs(sx) > 0.35 ? -Math.sign(sx) : rnd(s.seed, 16) < 0.5 ? -1 : 1;
    // At the near foot, still beside the piece (#3484): "The struck piece, its banner and the damage number stay in sight."
    const foot = s.kind === 'shell' && !s.city && !s.atCity && s.hit ? v.defender?.(s) : null;
    const stand = foot && v.toScreen(foot);
    // A rocket's smoke stays in the air where it went, and thins there.
    const trail = (path: (q: number) => Pt, t0: number, long: number) => {
      for (let i = 0; i < 30; i++) { const q = (i + 0.4) / 30.6, at = path(q); air('smoke', s.seed + 60 + i, t0 + long * q, 800, at.x, at.y, 1, 0.075, 0.18, 0.04, 0.05, 0.62); }
    };
    const aimed = held?.rear && volley, rear = (volley || missile) && held?.rear;
    const heldLength = rear ? Math.hypot(mouth.x - rear.x, mouth.y - rear.y) : 0;
    // Keep the original thickness. The painted part spans 93 of the sprite's 96 pixels.
    const length = !volley ? 0 : shaft * (rear ? volley.ink * 96 / (93 * 60.5) : volley.long);
    const aim = rear ? Math.atan2(mouth.y - rear.y, Math.abs(mouth.x - rear.x)) : 0;
    const droneHit = s.kind === 'drone' && s.hit && !s.atCity && t >= s.launch + s.flight;
    if (single || rear || droneHit) underLabels(a, b);
    // In water they are gone at once, and among the roofs of a town nearly so.
    const stands = on === 'water' ? 320 : s.atCity ? 220 : STANDS;
    for (let j = 0; j < n; j++) {
      // The first shaft reaches the body at the planned hit. Scatter only the later landings.
      const lj = s.launch + (missile ? THROW_RELEASE : aimed ? aimed.release + j * aimed.interval : n > 1 ? j * (volley?.gap ?? 26) + rnd(s.seed, j + 10) * 40 : 0);
      // The lead shaft hits on cue. The rest arrive from 20 ms before to 52 ms after.
      const landAt = single || aimed ? s.launch + s.flight + (j ? 72 * (j - 1) / (n - 2) - 20 : 0) : undefined;
      const fj = landAt == null ? s.flight * (n > 1 ? 0.94 + rnd(s.seed, j + 11) * 0.12 : 1) : landAt - lj, k = (t - lj) / fj;
      if (k < 0) continue;
      // Each missile leaves from across the shooter's figure (or along the wall) and lands across the target hex.
      const off = (rnd(s.seed, j + 12) - 0.5) * 2 * (s.city ? 0.42 : n > 1 && !held ? 0.22 : 0) * hp, bow = volley ? ((j * 2 + 1) / n - 1) * 0.3 * hp : 0, land = n > 1 ? 0.34 : 0.06, tall = arc * (0.9 + rnd(s.seed, j + 15) * 0.2);
      // One in three finds the piece itself: only the others are left standing in the ground.
      const body = !!volley && s.hit && !s.atCity && j % 3 === 0, stop = contact ? height : body ? CHEST : z1;
      const from = { x: -sy * off, y: sx * off }, about = (j + rnd(s.seed, j + 13)) / n * Math.PI * 2, wide = 0.42 + 0.3 * rnd(s.seed, j + 14), to = contact ? { x: contact.x - b.x - upB.x * height, y: contact.y - b.y - upB.y * height }
        : stand ? { x: stand.x - b.x + side * 0.25 * hp, y: stand.y - b.y + 0.05 * hp }
        : body ? { x: (rnd(s.seed, j + 13) - 0.5) * 0.16 * hp, y: 0 }
        // The rest go in round its base, so that it stays in sight between them. Bombs keep to its near side: their smoke would rise over its banner.
        : (volley || s.kind === 'bombs') && !s.atCity ? { x: Math.cos(about) * wide * hp, y: ((s.kind === 'bombs' ? Math.abs(Math.sin(about)) : Math.sin(about)) * wide * 0.62 + 0.06) * hp } 
        // A heavy one comes down beside the piece, on the side it came from, and against a town on the side that faces it: a ball or a stone at the wall itself.
        : heavy && n === 1 ? s.atCity ? { x: -sx * edge * hp, y: -sy * edge * 0.76 * hp } : { x: side * 0.36 * hp, y: 0.05 * hp }
        : { x: (rnd(s.seed, j + 13) - 0.5) * 2 * land * hp, y: (rnd(s.seed, j + 14) - 0.5) * 1.2 * land * hp };
      const ground = (q: number, z: number, unitA: Pt, unitB: Pt) => ({
        x: a.x + (b.x - a.x) * q + from.x * (1 - q) + to.x * q + (unitA.x + (unitB.x - unitA.x) * q) * z,
        y: a.y + (b.y - a.y) * q + from.y * (1 - q) + to.y * q + (unitA.y + (unitB.y - unitA.y) * q) * z,
      });
      const high = (q: number) => z0 + (stop - z0) * q + 4 * tall * q * (1 - q);
      const end = ground(1, 0, upA, upB);
      // One parabola from the hand. Fan the shafts by up to 3.4 degrees either way.
      // Slide a stray landing to the nearest point on that line. Keep direct hits fixed.
      const hit = (rear || single) && ground(1, stop, upA, upB);
      let drop = -4 * tall * upB.y;
      if (rear && hit) {
        if (volley && !body && !s.atCity) {
          const slope = Math.sign(hit.x - mouth.x) * Math.tan(aim - 0.06);
          const low = Math.max(0, slope * (hit.x - mouth.x) - (hit.y - mouth.y)) / (1 + slope * slope);
          end.x = hit.x -= slope * low;
          end.y = hit.y += low;
        }
        const fan = n > 1 ? 0.06 * (2 * j / (n - 1) - 1) : 0;
        drop = Math.max(0, hit.y - mouth.y - Math.abs(hit.x - mouth.x) * Math.tan(aim + fan));
      }
      const path = (q: number) => {
        if (hit) return { x: mouth.x + (hit.x - mouth.x) * q, y: mouth.y + (hit.y - mouth.y) * q - drop * q * (1 - q) };
        const p = ground(q, high(q), upA, upB), out = bow * 4 * q * (1 - q);
        return { x: p.x + slip.x * (1 - q) - sy * out, y: p.y + slip.y * (1 - q) + sx * out };
      };
      if (single && t >= s.launch + s.flight) {
        // Keep only the upper puff of the old hit, at the end of the flight.
        puff(path(1), sx);
        continue;
      }
      if (s.kind === 'rocket') trail(path, lj, fj);
      if (s.kind === 'drone' && t >= lj + fj) {
        // Only the flash meets the drone at shield height. Earth and fragments still rise at the feet.
        const tip = path(1), flash = droneHit ? { x: tip.x, y: tip.y + droneBob(1) } : undefined;
        burst(s.seed, lj + fj, on, b.x, b.y, 0.7, true, thick, STILL, 1, 'soot', false, flash);
      }
      if (heavy && t >= lj + fj) {
        if (contact && target) {
          // A fan of the local earth or spray, with a few chips driven back towards the gun.
          const back = Math.atan2(-sy, -sx), base = v.toScreen(target);
          air(on, s.seed + 2, lj + fj, 620, contact.x, contact.y, 10, 0.1, 0.25, 0.46, 0.17, thick, STILL, back, false, true);
          air(on, s.seed + 1, lj + fj, 510, contact.x, contact.y, 8, 0.07, 0.18, 0.42, 0.42, thick, STILL, back, false, true);
          air(on, s.seed + 5, lj + fj, 480, base.x - sx * hp / 3, base.y - sy * hp / 3, 4, 0.06, 0.14, 0.2, 0.08, 0.76 * thick, STILL, back, false, true);
          thrown(on, s.seed, lj + fj, contact.x, contact.y, 0.65, 4, true, back, true);
        } else {
          const wallHit = !!s.fieldCannon && s.hit && s.atCity, at = wallHit ? path(1) : end;
          const powder = BURSTS.has(s.kind);
          burst(s.seed + j * 17, lj + fj, on, at.x, at.y, (s.kind === 'bombs' ? 0.85 : powder ? 1 : 0.8) * (s.atCity ? 1.25 : 1), powder, thick, { x: sx * (powder ? 0.08 : 0.3), y: 0 }, at.x < b.x ? -1 : 1, 'soot', s.fieldCannon);
        }
        // Keep the contact frame legible as the first fragments come off.
        if (s.fieldCannon && holdBall(s)) {
          const p = path(1);
          stamp(round(false), p.x, p.y, mark * 0.063, mark * 0.063, veil(p.x, p.y, mark * 0.063));
        }
        continue;
      }
      if (landAt == null ? k >= 1 : t >= landAt) {
        const age = t - lj - fj;
        if (!volley || age > stands) continue;
        // Landed: it kicks up a little earth, quivers and stands there a moment.
        if (!body) {
          const back = path(0.96), slope = Math.atan2(end.y - back.y, end.x - back.x) + Math.sin(age / 16) * 0.09 * Math.exp(-age / 90), r = length / 2, show = veil(end.x, end.y - r, r * 0.6);
          turned(shaftSprite(s.kind as 'arrows' | 'bolts', true), end.x - Math.cos(slope) * r * 0.52, end.y - Math.sin(slope) * r * 0.52, r, slope, Math.cos(slope) < 0, show * Math.min(1, (stands - age) / Math.min(300, stands)), shaft * volley.long / 2);
          if (!s.atCity) kick(s.seed + j * 7, lj + fj, s.to, end.x, end.y, !!aimed);
        }
        continue;
      }
      if (s.kind === 'bombs') {
        if (unseen) continue;
        // Bombs fall from the aircraft overhead, tipping nose down.
        const near = 0.35 + 0.65 * k, over = dropped || { x: end.x, y: end.y - hp * AIR_HEIGHT };
        stamp(softShadow(), end.x + hp * 0.5 * (1 - k), end.y, hp * 0.12 * (1.5 - 0.5 * k), hp * 0.06 * (1.5 - 0.5 * k), 0.55 * near);
        turned(shellSprite('bombs'), over.x + (end.x - over.x) * k, over.y + (end.y - over.y) * k * k, mark * (solid ? 0.11 : 0.19), 0.5 + 1.0 * Math.min(1, k * 1.3), sx < 0);
        continue;
      }
      // At the very moment of launch there is no way behind it to point along: out of a raised bow it points the way it is about to go.
      const p = path(k), q = path(Math.max(0, k - 0.03)), next = k === 0 && (held?.tail || rear) ? path(0.001) : p, dl = Math.hypot(next.x - q.x, next.y - q.y) || 1, d = { x: (next.x - q.x) / dl, y: (next.y - q.y) / dl }, z = high(k), under = ground(k, z, shA, shB);
      if (missile === 'javelin') {
        // The painted shaft runs from pixel 5 to 95. Put its point at the hit.
        const r = heldLength * 48 / 90, back = heldLength * 47 / 90;
        turned(shaftSprite('javelin', false), p.x - d.x * back, p.y - d.y * back, r, Math.atan2(d.y, d.x), d.x < 0, veil(p.x, p.y, r), mark * 0.17);
      } else if (missile === 'sling' || s.kind === 'shot') {
        const stone = missile === 'sling', r = Math.max(1.4, mark * (stone ? 0.058 : 0.032));
        streak(path(Math.max(0, k - 0.095)), p, r * 1.5);
        stamp(round(stone), p.x, p.y, r, r, veil(p.x, p.y, r));
      } else if (s.kind === 'arrows' || s.kind === 'bolts') {
        const len = length, mid = laid(p, d, len, k, held?.tail), lead = mid.lead, show = veil(mid.x, mid.y, len * 0.4), back = path(Math.max(0, k - (s.kind === 'bolts' ? 0.3 : 0.17))), ang = Math.atan2(d.y, d.x);
        shades.moveTo(under.x + sx * (lead - len * 0.75), under.y + sy * (lead - len * 0.75)); shades.lineTo(under.x + sx * lead, under.y + sy * lead);
        // Overlapping streaks at the bow hand would hide the individual shafts.
        streak(back, { x: mid.x - d.x * len * 0.05, y: mid.y - d.y * len * 0.05 }, len * 0.13, aimed ? show * Math.min(1, k * 3) : show);
        turned(shaftSprite(s.kind, false), mid.x, mid.y, len / 2, ang, d.x < 0, show, shaft * volley!.long / 2);
      } else if (s.kind === 'drone') {
        const img = airPlanImage('drone');
        if (!img) continue;
        const bob = droneBob(k), w = hp * 0.5, h = w * img.naturalHeight / img.naturalWidth;
        stamp(softShadow(), under.x, under.y, w * 0.4, w * 0.16, 0.4);
        ctx.globalAlpha = 1;
        ctx.drawImage(img, p.x - w / 2, p.y + bob - h / 2, w, h);
      } else {
        const r = mark * (s.fieldCannon ? 0.063 : s.kind === 'stone' ? 0.13 : s.kind === 'ball' ? 0.1 : s.kind === 'shell' ? 0.16 : 0.24);
        const shadow = hp * (s.fieldCannon ? 0.1 : 0.16);
        stamp(softShadow(), under.x, under.y, shadow, shadow / 2, 0.7);
        if (s.kind === 'shell' || s.kind === 'rocket') {
          streak(path(Math.max(0, k - 0.12)), p, r * 0.42);
          if (s.kind === 'rocket') stamp(glowSprite(0), p.x - d.x * r, p.y - d.y * r, hp * 0.13, hp * 0.13, 0.95);
          turned(shellSprite(s.kind), p.x, p.y, r, Math.atan2(d.y, d.x), d.x < 0);
        } else {
          streak(path(Math.max(0, k - 0.1)), p, r * 0.9);
          stamp(round(s.kind === 'stone'), p.x, p.y, r, r, 1);
        }
      }
    }
    if (single || rear || droneHit) ctx.restore();
    if (s.kind === 'bombs' && !solid) drawAircraft(ctx, s, t, b, hp, airShade, plane?.share);
    if (volley) volleyHit(sx);
  }

  /** A long thing pointing along `angle`, its lit side kept up. */
  function turned(sprite: HTMLCanvasElement | null, x: number, y: number, r: number, angle: number, back: boolean, alpha = 1, halfHeight = r) {
    if (!sprite) return;
    ctx.save();
    ctx.translate(x, y);
    if (back && Math.abs(angle) < Math.PI / 2) ctx.scale(-1, 1);
    ctx.rotate(angle);
    if (Math.abs(angle) > Math.PI / 2) ctx.scale(1, -1);
    ctx.globalAlpha = alpha;
    ctx.drawImage(sprite, -r, -halfHeight, r * 2, halfHeight * 2);
    ctx.restore();
  }

  /** The light left in the air between where a thing was and where it is. */
  function streak(from: Pt, to: Pt, half: number, alpha = 1) {
    const sprite = streakSprite(), long = Math.hypot(to.x - from.x, to.y - from.y);
    if (!sprite || long < 2) return;
    ctx.save();
    ctx.translate(to.x, to.y);
    ctx.rotate(Math.atan2(to.y - from.y, to.x - from.x));
    ctx.globalAlpha = alpha;
    ctx.drawImage(sprite, -long, -half, long, half * 2);
    ctx.restore();
  }

  // Fade along the shaft as the hand draws back.
  function thrust(tip: Pt, ux: number, uy: number, age: number) {
    const k = age / 70;
    const length = hp * 0.45, r = hp * 0.06;
    // Keep at least half the mark clear of badges and town plates. Try up to
    // a third of its length back towards the hand, then leave the usual glint.
    for (let step = 0; step <= 2; step++) {
      const shift = step * length / 6, x = tip.x - shift * ux, y = tip.y - shift * uy;
      let i = 0;
      for (; i <= 6; i++) {
        const px = x - length * i / 6 * ux, py = y - length * i / 6 * uy;
        if (veil(px, py, r) < 1 || overBadge(px, py, r)) break;
      }
      if (i < 4) continue;
      if (k >= 1) return;
      const left = Math.max(76 * k, i > 6 ? 0 : 84 - 76 * (i - 1) / 6), sprite = thrustSprite();
      if (!sprite) return;
      ctx.save();
      ctx.translate(x, y);
      ctx.rotate(Math.atan2(uy, ux));
      ctx.scale(length / 76, hp / 116);
      ctx.globalAlpha = glintAlpha(k, x, y);
      ctx.drawImage(sprite, left, 0, 96 - left, 96, left - 84, -48, 96 - left, 96);
      ctx.restore();
      return;
    }
    glint(t - age, tip.x, tip.y);
  }

  function clash(c: FxClash, stepMs: number) {
    const a = v.toScreen(c.from), b = v.toScreen(c.to), dx = b.x - a.x, dy = b.y - a.y, d = Math.hypot(dx, dy) || 1, thick = share.get(c) ?? 1, on: Ground = c.atCity ? 'stone' : v.ground(c.to), under = v.ground(c.from);
    if (v.far) {
      const p = { x: a.x + dx * 0.62, y: a.y + dy * 0.62 };
      wave(on, c.seed, c.t, p, thick, c.hit && !!c.armour);
      return;
    }
    const ux = dx / d, uy = dy / d;
    // The approach is over the attacker's own ground, the blow on the ground of what it strikes.
    if (c.mounted && under !== 'water') air(under, c.seed + 3, c.t - stepMs * 0.45, 800, a.x + dx * 0.25, a.y + dy * 0.25 + hp * 0.1, 7, 0.06, 0.2, 0.32, 0.12, 0.7, { x: -ux * 0.3, y: 0 });
    // The shared plan uses the era for sound and the 2D map. Here the piece can strike by hand instead.
    const age = t - c.t;
    const defender = c.hit && !c.atCity && age >= 0 ? v.defender?.(c) : null;
    const tip = c.guns || (c.hit && age >= 0 && age < 110) ? v.muzzle?.(c, defender ?? c.to) : null;
    // Turn the line of fire on the board before projecting it. A long barrel aims just off centre.
    const slope = tip?.turn ? Math.tan(tip.turn) : 0;
    const aim = slope ? v.toScreen({ x: c.to.x - (c.to.y - c.from.y) * slope, y: c.to.y + (c.to.x - c.from.x) * slope }) : b;
    const distance = Math.hypot(aim.x - a.x, aim.y - a.y) || 1, ax = (aim.x - a.x) / distance, ay = (aim.y - a.y) / distance;
    if (c.guns && !tip?.strike) {
      const mouth = tip ?? { x: a.x + dx * 0.2, y: a.y + dy * 0.2 - hp * 0.45 };
      report(c.seed + 4, c.t, mouth.x, mouth.y, ax, ay, c.armour ? 1.15 : 0.7);
    }
    // Tanks hit the facing wall or the hull. Lighter blows kick up dirt at the base.
    const hull = c.armour && on !== 'water' && defender?.kind && MACHINES.has(defender.kind) ? v.up(defender, hullHeight(defender.kind, v.factionOf?.get(defender.owner ?? -1)), defender.kind) : null;
    const base = hull ?? (defender ? v.toScreen(defender) : b), edge = c.armour ? hp / 6 : hp / 3;
    const p = c.atCity ? { x: aim.x - ax * hp * 0.62, y: aim.y - ay * hp * 0.62 * 0.76 }
      : { x: base.x + (aim.x - b.x) - ax * edge, y: base.y + (aim.y - b.y) - ay * edge };
    // Its smoke is pale: a dark cloud this near the struck piece would look like a loss.
    if (c.armour) { burst(c.seed, c.t, on, p.x, p.y, 0.8, true, thick, STILL, ux > 0 ? -1 : 1, 'smoke'); return; }
    const fleck = c.hit && c.guns && !!tip && !tip.strike && !v.reducedMotion;
    jolt(c.seed, c.t, on, p.x, p.y, hp * 0.32, 1, thick, { x: ux * 0.15, y: uy * 0.15 }, Math.atan2(uy, ux), fleck);
    if (!c.hit || age < 0 || age >= 110) return;
    const contact = c.atCity ? { x: p.x, y: p.y + v.up(c.to, WALL).y - b.y }
      : tip?.strike ? tip : { x: p.x, y: p.y - hp * 0.36 };
    if (tip?.strike === 'thrust' && !v.reducedMotion && glintAlpha(age / 110, contact.x, contact.y) > 0.01) thrust(contact, ux, uy, age);
    else if (tip?.strike === 'cut' || tip?.strike === 'thrust') glint(c.t, contact.x, contact.y);
    else if (!c.guns) glint(c.t, contact.x, contact.y);
  }

  /** A loss. A man is seen to fall, and raises the dust as he lands; a machine burns under a dark column; a boat goes down in foam. */
  function death(d: FxDeath, at: Pt) {
    const p = v.toScreen(at), on = v.ground(at), wet = on === 'water', machine = !wet && MACHINES.has(d.unit.kind);
    if (v.far) {
      // Pale and a little larger than a blow, so that the eye finds it among the pieces.
      speck(wet ? on : 'smoke', d.seed, d.t, 900, p, 4, 0.5, 0.25, 1);
      if (machine) speck('soot', d.seed + 3, d.t + 80, 1000, p, 3, 0.38, 1, 0.95);
      return;
    }
    if (wet) {
      air(on, d.seed, d.t + 60, 720, p.x, p.y, 9, 0.1, 0.26, 0.22, 0.6, 0.95);
      air(on, d.seed + 2, d.t + 160, 1000, p.x, p.y + hp * 0.06, 16, 0.07, 0.16, 0.85, 0.01, 0.85);
      // The water closes over its stand (`Pose::sunk` in board.rs), which would else be gone from one frame to the next.
      air(on, d.seed + 5, d.t + fallTimes(plan).lies - 60, 560, p.x, p.y + hp * 0.06, 12, 0.14, 0.26, 0.42, 0.01, 1);
      thrown(on, d.seed, d.t + 60, p.x, p.y, 0.6, 12);
      thrown('wood', d.seed + 3, d.t + 120, p.x, p.y, 0.45, 5);
      return;
    }
    const lands = d.t + (d.atContact ? MELEE_LANDS : LANDS)[machine ? 'machine' : 'body'];
    if (machine) { blaze(d, p, on, lands, v.up(at, hullHeight(d.unit.kind, v.factionOf?.get(d.unit.owner)), d.unit.kind)); return; }
    air(on, d.seed + 2, lands, 480, p.x, p.y + hp * 0.06, 14, 0.09, 0.27, 0.8, 0.1, 1);
    thrown(on, d.seed, lands, p.x, p.y + hp * 0.05, 0.55, 5, true);
  }

  /** A machine blows up before anything of it breaks: fire and torn plates fly out past its base, it burns for as long as it lies there, and a
   *  dark column climbs from it and clears as it goes. */
  function blaze(d: FxDeath, p: Pt, on: Ground, lands: number, hull: Pt) {
    const [big, flame = big] = BLAZE[d.unit.kind] ?? [1], thick = pyreOf(plan), dt = t - d.t, lies = fallTimes(plan).lies, badges = (v.badges ?? []).map((b) => b.rect);
    // The column stands behind the fire and mostly over its own hex. It is fed while the wreck burns, and clears with it and with the word
    // "Destroyed" (`lossAlpha` in cues.ts). Its puffs go up in no pattern, of unlike sizes and shapes, or they show as rows of balls.
    // Over the badge of anyone behind it is only a breath.
    const clears = Math.min(1, (SMOKE_GONE - dt) / 430);
    for (let i = 0; i < COLUMN; i++) {
      const own = (n: number) => rnd(d.seed, i + n), born = 50 + i * 30, k = (dt - born) / (600 + 90 * own(100));
      if (k < 0 || k >= 1 || clears <= 0) continue;
      const e = 1 - (1 - k) ** 2.2, r = (0.15 + 0.25 * e) * (0.6 + 0.8 * own(190)) * big * mark, flat = own(220);
      const x = p.x + ((i * 0.618 + rnd(d.seed, 130)) % 1 - 0.5) * (0.35 + 0.75 * e) * big * mark + 0.2 * k * k * mark, y = p.y - (0.1 + (0.85 + 0.5 * own(160)) * e * big) * mark;
      stamp(billow('soot', i % 3), x, y, r * (0.85 + 0.4 * flat), r * (1.1 - 0.35 * flat), 0.62 * thick * clears * Math.min(1, (dt - born) / 70) * Math.min(1, (1 - k) / 0.6) * veil(x, y, r) * Math.max(0.1, clearOf(badges, x, y, r)));
    }
    // The dust rises as the wreck comes down.
    air(on, d.seed + 2, lands, 820, p.x, p.y + hp * 0.06, 12, 0.1 * big, 0.25 * big, 0.95 * big, 0.06, 0.8);
    // The burst itself.
    glow(d.t, hull.x, hull.y, hp * 0.95 * big, 240);
    air('fire', d.seed + 4, d.t, 430, hull.x, hull.y, 13, 0.14 * big, 0.33 * big, 0.85 * big, 0.5 * big, 1);
    glow(d.t, hull.x, hull.y, hp * 0.5 * big, 150);
    thrown(on, d.seed, d.t + 30, p.x, p.y + hp * 0.05, 0.7 * big, 8);
    thrown('metal', d.seed + 9, d.t + 20, hull.x, hull.y, 1.05 * big, Math.round(7 * big));
    // Flames on the wreck, until it goes.
    for (let i = 0; 160 + i * 95 < lies + 60; i++) air('fire', d.seed + 60 + i * 3, d.t + 160 + i * 95, 330, p.x + (rnd(d.seed, i + 90) - 0.5) * hp * 0.4 * flame, p.y - hp * 0.06, 3, 0.09 * flame, 0.19 * flame, 0.14 * flame, 0.42 * flame, 0.95);
    if (dt > 120 && dt < lies + 250) { const r = hp * 0.42 * (big + (flame - big) * Math.min(1, (dt - 120) / 130)) * (1 + 0.12 * Math.sin(dt / 37)); stamp(glowSprite(Math.floor(dt / 90) % 3), p.x, p.y - hp * 0.08, r, r * 0.8, 0.7 * Math.min(1, (lies + 250 - dt) / 250) * veil(p.x, p.y, r)); }
  }

  function intercept(x: FxIntercept) {
    /** Whether this seat saw them meet: its smoke far out and its caption tell where that was. */
    const met = (['striker', 'fighter'] as const).some((which) => x[which] && (v.plane?.(x, which, x.tMeet).share ?? 1) > 0);
    if (v.far) { if (!met) return; const m = v.toScreen(x.meet); speck('soot', x.seed, x.tMeet, 700, m, 3, 0.38, 0.35, 0.8); drawInterceptLabel(ctx, x, t, v); return; }
    const now = interceptPoses(x, t), planes = { striker: v.plane?.(x, 'striker', t), fighter: v.plane?.(x, 'fighter', t) };
    const sAir = visibleAirAt(now.striker, v, planes.striker), fAir = visibleAirAt(now.fighter, v, planes.fighter);
    drawTrail(ctx, x, 'striker', t, v, x.seed);
    if (x.fighter) drawTrail(ctx, x, 'fighter', t, v, x.seed + 50);
    for (const [i, b] of INTERCEPT_BURSTS.entries()) {
      const t0 = x.tMeet + b;
      if (t < t0 || t > t0 + 400 || !sAir) continue;
      if (x.fighter) {
        if (!now.fighter || !fAir) continue;
        const nose = { x: fAir.x + Math.cos(now.fighter.ang) * hp * 0.3, y: fAir.y + Math.sin(now.fighter.ang) * hp * 0.3 };
        tracers(nose, sAir, t0, x.seed + i * 11);
        if (x.fighterHit && i > 0) { tracers(sAir, fAir, t0 + 120, x.seed + i * 13); glow(t0 + 290, fAir.x, fAir.y, hp * 0.12); }
      } else {
        const g = v.toScreen(x.base);
        tracers({ x: g.x, y: g.y - hp * 0.2 }, sAir, t0, x.seed + i * 11);
        // Flak bursting around the striker.
        for (let j = 0; j < 3; j++) {
          const ft = t0 + 140 + j * 80, fx = sAir.x + (rnd(x.seed, i * 9 + j) - 0.5) * hp * 0.9, fy = sAir.y + (rnd(x.seed, i * 9 + j + 3) - 0.5) * hp * 0.6;
          air('soot', x.seed + i * 5 + j, ft, 700, fx, fy, 3, 0.05, 0.13, 0.08, 0.05, 0.8);
          glow(ft, fx, fy, hp * 0.09, 100);
        }
      }
      if (x.strikerHit && i > 0) glow(t0 + 170, sAir.x, sAir.y, hp * 0.13);
    }
    for (const which of ['fighter', 'striker'] as const) {
      const pose = now[which], own = planes[which], craft = x[which];
      if (craft && pose && !own?.solid) drawPlane(ctx, craft, own ? { ...pose, alpha: pose.alpha * own.share } : pose, v, airShade);
    }
    for (const [k, im] of interceptImpacts(x).entries()) {
      // Who comes down out of this seat's sight burns there unseen too.
      const seen = v.plane?.(x, im.which, im.t - 1).share ?? 1;
      if (seen <= 0) continue;
      const g = v.toScreen(im.at);
      burst(x.seed + k, im.t, v.ground(im.at), g.x, g.y, 1, true, seen, STILL);
      air('soot', x.seed + 70 + k, im.t, 1800, g.x, g.y - hp * 0.05, 7, 0.08, 0.3, 0.12, 1.5, 0.85 * seen, { x: 0.2, y: 0 });
    }
    if (met) drawInterceptLabel(ctx, x, t, v);
  }

  /** Short streaks of light from one aircraft (or the ground) to another. */
  function tracers(from: Pt, to: Pt, t0: number, seed: number) {
    ctx.strokeStyle = '#f3b562'; ctx.lineWidth = Math.max(1, hp * 0.024); ctx.lineCap = 'round';
    for (let j = 0; j < 4; j++) {
      const k = (t - t0 - j * 55) / 170;
      if (k < 0 || k > 1) continue;
      const dx = to.x + (rnd(seed, j) - 0.5) * hp * 0.22 - from.x, dy = to.y + (rnd(seed, j + 7) - 0.5) * hp * 0.16 - from.y, back = Math.max(0, k - Math.min(0.4, hp * 0.2 / (Math.hypot(dx, dy) || 1)));
      ctx.globalAlpha = 0.9;
      ctx.beginPath(); ctx.moveTo(from.x + dx * back, from.y + dy * back); ctx.lineTo(from.x + dx * k, from.y + dy * k); ctx.stroke();
    }
    glow(t0, from.x, from.y, hp * 0.08, 90);
  }

  function capture(c: FxCapture) {
    const p = v.toScreen(c.at);
    if (v.far) { speck('stone', c.city, c.t, 900, p, 5, 0.42, 0.25, 0.8); return; }
    if (c.razed) {
      air('soot', c.city + 31, c.t, 1900, p.x, p.y - hp * 0.05, 12, 0.12, 0.42, 0.5, 1.8, 0.88, { x: 0.3, y: 0 });
      air('stone', c.city + 32, c.t, 1300, p.x, p.y, 12, 0.1, 0.32, 0.95, 0.1, 0.8);
      thrown('stone', c.city, c.t, p.x, p.y, 0.7, 14);
      if (c.orderedRaze) drawRazed(ctx, c, t, p, hp);
      return;
    }
    // The plate and the borders say who holds it now. Here only the dust comes off the walls.
    air('stone', c.city + 21, c.t, 1200, p.x, p.y + hp * 0.1, 12, 0.09, 0.28, 0.9, 0.12, 0.72);
    thrown('stone', c.city, c.t, p.x, p.y, 0.6, 9);
  }

  function loot(l: FxLoot) {
    const a = v.toScreen(l.at), b = v.toScreen(l.to);
    if (v.far) { speck('earth', l.seed, l.t, 800, a, 4, 0.36, 0.2, 0.8); return; }
    air('earth', l.seed, l.t, 1000, a.x, a.y + hp * 0.12, 7, 0.08, 0.24, 0.45, 0.12, 0.7, { x: (b.x - a.x) * 0.25 / hp, y: 0 });
    if (l.gold <= 0) return;
    const r = Math.max(2.5, hp * 0.06);
    for (let i = 0; i < 6; i++) {
      const t0 = l.t + 120 + i * 95 + rnd(l.seed, i) * 40, k = (t - t0) / 850;
      if (k < 0 || k > 1.2) continue;
      const kk = easeOut(Math.min(1, k)), sy = a.y + hp * 0.2;
      const x = a.x + (b.x + (rnd(l.seed, i + 10) - 0.5) * hp * 0.3 - a.x) * kk, y = sy + (b.y + (rnd(l.seed, i + 20) - 0.5) * hp * 0.2 - sy) * kk;
      const high = Math.sin(Math.PI * kk) * hp * (0.22 + rnd(l.seed, i + 30) * 0.1), alpha = k <= 1 ? Math.min(1, k * 6) : Math.max(0, 1 - (k - 1) / 0.2);
      stamp(softShadow(), x + high * 0.6, y, r * 1.2, r * 0.6, 0.55 * alpha);
      stamp(coinSprite(), x, y - high, r * (0.3 + 0.7 * Math.abs(Math.cos((t - t0) / 90 + i))), r, alpha);
    }
    ctx.save();
    drawLootAmount(ctx, l, t, a, hp);
    ctx.restore();
  }

  ctx.save();
  ctx.lineCap = 'round';
  ctx.lineJoin = 'round';
  playFx(plan, t, v, deathAt, {
    shot, clash, death, intercept, capture, loot,
    breach: (b) => {
      const p = v.cityGround?.(b.city);
      if (!p || v.far) return;
      thrown('stone', b.city, b.t + 60, p.x, p.y, 0.4, 10);
      air('stone', b.city + 11, b.t, 850, p.x, p.y, 8, 0.07, 0.25, 0.45, 0.2, 0.85);
    },
  });
  // The shadows of arrows, all in one stroke.
  const thin = Math.max(1.2, mark * 0.028);
  ctx.globalAlpha = 1;
  ctx.strokeStyle = ARROW_SHADE;
  // Soft at the edge, like the pieces' own.
  for (const wide of [3.4, 1.5]) { ctx.lineWidth = thin * wide; ctx.stroke(shades); }
  ctx.restore();
}

/** Struck brass, seen face on. */
const coinSprite = () => cachedSprite('table-coin', (g) => {
  const shade = g.createLinearGradient(14, 14, 82, 82);
  shade.addColorStop(0, '#f0dc9c'); shade.addColorStop(0.45, '#c1973b'); shade.addColorStop(1, '#6e4f18');
  g.fillStyle = shade;
  g.beginPath(); g.arc(48, 48, 45, 0, Math.PI * 2); g.fill();
  g.strokeStyle = 'rgba(94,66,20,0.55)'; g.lineWidth = 5;
  g.beginPath(); g.arc(48, 48, 35, 0, Math.PI * 2); g.stroke();
});

/** The dust behind a machine: one low cloud with a lit top and a dark foot, made of soft puffs that lie so close that none can be told from the next. */
export function drawWheelDust(ctx: CanvasRenderingContext2D, dust: Poses['dust'], to: (p: Pt) => Pt, hexPx: number, dpr: number) {
  ctx.save();
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  for (const { x, y, big, k, seed, land } of dust) {
    const on = groundUnder(land), tone = on === 'earth' || on === 'sand' ? 'sunlit' : on, [light, body, dark] = AIR[tone];
    const puff = cachedSprite(`table-dust-${tone}`, (g) => { washDab(g, 48, 60, 46, 34, dark, 0.55); washDab(g, 47, 46, 42, 38, body, 0.8); washDab(g, 40, 36, 28, 22, light, 0.6); });
    if (!puff) break;
    const at = to({ x, y }), e = easeOut(k), r = hexPx * (0.2 + 0.32 * e * (0.5 + rnd(seed, 1))) * (0.75 + 0.25 * big), aside = hexPx * 0.09 * (rnd(seed, 2) - 0.5);
    ctx.globalAlpha = 0.8 * Math.min(1, 0.4 + k * 5) * (1 - k) ** 1.5 * (0.75 + 0.25 * rnd(seed, 3));
    ctx.drawImage(puff, at.x - r * 1.25, at.y + aside - r * 0.75 - hexPx * 0.12 * e, r * 2.5, r * 1.4);
  }
  ctx.restore();
}
