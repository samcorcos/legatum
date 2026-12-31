// What of a fight on the 3D map its words and numbers must leave in sight: whoever strikes, where he and his flag stand then, whoever is hit or falls, and where the weapon meets.
import type { Faction, UnitKind, UnitView } from '../types';
import { deathPos, LOSS_DELAY_MS, lossLabelAt, type CombatPlan, type FxClash, type FxDeath, type FxShot, type Pt } from './combatFx';
import { HEX_SIZE, isFar } from './grid';
import { groundScale } from './gunKind';
import type { RenderInput } from './render';
import { badgeRadius, badgeRect, pieceShape, pieceSpot, weaponOnScreen } from './tableMarks';
import { contactPlace, MACHINES } from './unitPoses';

/** `most`: the share of it that a label may take, where that is not the usual one. */
type Box = { x: number; y: number; w: number; h: number; most?: number };
/** One blow: when it lands, how long it is worth seeing, who takes part, who falls to it and how long the word for that waits, the front of the attacker's base then, and what to keep in sight. */
export interface FightSpace { t: number; until: number; attacker: number | null; defender: number | null; falls: number[]; late: number; front: Pt | null; boxes: Box[] }

/** Half the width of a figure with its weapon, of a machine before it is sized (`groundScale`), and of a body on the ground, and round the point of the blow (world units). */
const FIGURE = 15, MACHINE = 20, LYING = 19, POINT = 10;
/** How high a body on the ground reaches over the front of its base (world units). */
const LIES = 36;
/** How far a blow throws a body to its side (world units). */
const THROWN = 6;
/** How long a blow stays in sight, and the flash of a muzzle (ms). */
const FALL_MS = 700, FLASH_MS = 200;
/** A flag fills its box, so a label may take less of it. */
const FLAG_SHOWS = 0.05;

/** Every blow of the plan. Nothing here depends on the time, so that no label moves during a fight. */
export function fightSpaces(inp: RenderInput, plan: CombatPlan, factionOf: ReadonlyMap<number, Faction>): FightSpace[] {
  const { view, cam, width: w, height: h } = inp, z = cam.zoom, board = cam.table!.board, at = { ...inp, fx: { plan, t: 0 } };
  // A rival that went out of sight after its blow is not in the new view.
  const unit = (id: number | null) => id === null ? undefined : view.units.find((u) => u.id === id) ?? plan.ghosts.get(id) ?? plan.crossings?.get(id)?.unit;
  const spot = (u: UnitView, p: Pt, home?: number) => pieceSpot(cam, w, h, p, pieceShape(view, u, factionOf.get(u.owner), home));
  /** Half the width of a unit: a ship and an aircraft bring their own. */
  const wide = (u: UnitView, home?: number) => { const f = factionOf.get(u.owner), shape = pieceShape(view, u, f, home); return typeof shape !== 'number' ? shape.half : MACHINES.has(u.kind) ? MACHINE * groundScale(u.kind as UnitKind, f) : FIGURE; };
  const body = (u: UnitView, p: Pt, half?: number, home?: number, aside = 0): Box => {
    const s = spot(u, p, home), head = s.badge.y + badgeRadius(HEX_SIZE * z), top = Math.min(s.front.y - 1, half === LYING ? Math.max(head, s.front.y - LIES * z) : head);
    const reach = half ?? wide(u, home);
    return { x: s.foot.x + (aside - reach) * z, y: top, w: 2 * reach * z, h: s.front.y - top };
  };
  const point = (u: UnitView, from: Pt & { home?: number }, blow: FxClash | FxShot, hit?: Pt): Box => {
    const { position: p } = weaponOnScreen(cam, w, h, view, u, factionOf.get(u.owner), blow, from, !isFar(HEX_SIZE * z), hit && board.stand(cam, w, h, hit));
    return { x: p.x - POINT * z, y: p.y - POINT * z, w: 2 * POINT * z, h: 2 * POINT * z };
  };
  /** Whether a unit falls to the blow landing at `t`: at once, or a moment after it, once he is struck back (`combatFx.ts`). */
  const fallsAt = (d: FxDeath, t: number) => Math.abs(lossLabelAt(d) - LOSS_DELAY_MS - t) < 1;
  const falls = (t: number, ids: (number | null)[]) => plan.deaths.flatMap((d) => ids.includes(d.unit.id) && fallsAt(d, t) ? [d.unit.id] : []);
  const late = (t: number, id: number | null) => plan.deaths.find((d) => d.unit.id === id && fallsAt(d, t))?.late ?? 0;
  const struck = (blow: FxClash | FxShot, from: Pt, id: number | null, t: number): { place: Pt | null; box: Box[] } => {
    const u = unit(id), death = plan.deaths.find((d) => d.unit.id === id && fallsAt(d, t));
    const place: Pt & { home?: number } | null = u ? contactPlace(at, blow, 'defender') ?? (death ? deathPos(plan, death) : null) : null, home = place?.home;
    // On the water he sinks with his boat.
    const lies = u && death && !MACHINES.has(u.kind) && typeof pieceShape(view, u, factionOf.get(u.owner), home) === 'number';
    return { place, box: u && place ? [lies ? body(u, place, LYING, home, THROWN * (place.x - from.x) / (Math.hypot(place.x - from.x, place.y - from.y) || 1)) : body(u, place, undefined, home)] : [] };
  };
  /** The boat that has let him off, or waits for him. */
  const boat = (u: UnitView, stand: NonNullable<ReturnType<typeof contactPlace>>): Box[] => stand.boat ? [body(u, stand.boat, undefined, stand.boat.home)] : [];
  const flag = (u: UnitView, p: Pt, home?: number): Box => ({ ...badgeRect(spot(u, p, home).badge, badgeRadius(HEX_SIZE * z), u, factionOf.get(u.owner), u.owner === view.me, false), most: FLAG_SHOWS });
  // Only what is on the screen can be hidden.
  const seen = (boxes: Box[]) => boxes.flatMap((b) => {
    const x = Math.max(0, b.x), y = Math.max(0, b.y), right = Math.min(w, b.x + b.w), low = Math.min(h, b.y + b.h);
    return right > x && low > y ? [{ ...b, x, y, w: right - x, h: low - y }] : [];
  });
  const out: FightSpace[] = [];
  for (const c of plan.clashes) {
    const u = unit(c.attacker), stand = u ? contactPlace(at, c) : null, hit = struck(c, c.from, c.defender, c.t), boxes = hit.box;
    if (u && stand) boxes.push(body(u, stand, undefined, stand.home), point(u, stand, c, hit.place ?? undefined), flag(u, stand, stand.home), ...boat(u, stand));
    out.push({ t: c.t, until: c.t + FALL_MS, attacker: c.attacker, defender: c.defender, falls: falls(c.t, [c.attacker, c.defender]), late: late(c.t, c.attacker), front: u && stand ? spot(u, stand, stand.home).front : null, boxes: seen(boxes) });
  }
  for (const s of plan.shots) {
    const u = s.city || s.kind === 'stone' || s.kind === 'drone' || s.kind === 'bombs' ? undefined : unit(s.shooter), stand = u ? contactPlace(at, s) : null, t = s.launch + s.flight;
    out.push({ t, until: t + FALL_MS, attacker: s.shooter, defender: s.target, falls: falls(t, [s.shooter, s.target]), late: 0, front: null, boxes: seen(struck(s, s.from, s.target, t).box) });
    if (u && stand) out.push({ t: s.launch, until: s.launch + FLASH_MS, attacker: null, defender: null, falls: [], late: 0, front: null, boxes: seen([point(u, stand, s)]) });
  }
  return out;
}

/** What is going on around a unit's own blow while its label is new: from a fall that still lies there to the next blow.
 * A loss belongs to the blow the unit fell to, whichever side it was on: the last, if two land together. Its word stays where the unit fell. */
export function besideFight(fights: readonly FightSpace[], id: number, loss: boolean): { fight: Box[]; own: Box[]; from: Pt | null } {
  const mine = fights.filter((f) => loss ? f.falls.includes(id) : f.attacker === id || f.defender === id).sort((a, b) => a.t - b.t), first = mine.at(loss ? -1 : 0);
  if (!first) return { fight: [], own: [], from: null };
  return { fight: fights.filter((f) => f.until > first.t && f.t < first.t + 1260 + (loss && first.attacker === id ? first.late : 0)).flatMap((f) => f.boxes), own: first.boxes, from: !loss && first.attacker === id ? first.front : null };
}
