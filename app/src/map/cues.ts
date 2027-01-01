// Battle result cues: after a turn resolves, the units and cities that fought show what it cost
// ("−24", "Destroyed") for a few seconds, so the outcome reads on the map, not only in the report.
import { isDogfight } from '../airText';
import { attackerUnit, type Event, type Hex, type PlayerView } from '../types';
import { hexEq } from '../hex';
import { CUE_MIN_MS, interceptionHex, isInterception, type FxBeat } from './combatFx';

export interface MapCue {
  /** Where the blow landed. */
  hex: Hex;
  /** The unit that lost health. Null for a tile's own result, including a loss on the 2D map. */
  unit: number | null;
  /** The piece that falls on the 3D board. A city or camp can also say "Destroyed". */
  fallen?: Extract<Event, { type: 'UnitDestroyed' }>;
  /** On the 3D map, what this unit lost to a blow of its own: that blow. */
  blow?: Event;
  text: string;
  /** good: the player's side came out ahead here; bad: the player lost something. */
  tone: 'good' | 'bad' | 'neutral';
  /** Filled in per frame: opacity and upward drift in px. */
  alpha: number;
  rise: number;
  /** An interception's result: the combat playback says it on its own plate, so this cue is for a map without it. */
  air?: boolean;
  /** Shared by the frame copies of one 3D result, never by another turn or replay. */
  placement?: { tile?: Point; base?: Point & { above: boolean; side: number } };
}

export const CUE_HOLD_MS = 3500;
export const CUE_FADE_MS = 1500;

/**
 * The 2D map keeps one result per hex. In 3D a falling unit and the winner can share a hex:
 * each needs its own result, even if the winner ends the turn where the other fell.
 */
export function battleCues(events: Event[], view: PlayerView, map: '2d' | '3d' = '2d'): MapCue[] {
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const cues: MapCue[] = [];
  const stands = (hex: Hex, unit: number | null) => view.units.find((u) => u.id === unit)?.pos ?? hex;
  const put = (hex: Hex, text: string, mine: boolean, strong = false, unit: number | null = null) => {
    const cue: MapCue = { hex, unit, text, tone: mine ? 'bad' : 'good', alpha: 1, rise: 0 };
    const at = cues.findIndex((c) => map === '3d' && (unit != null || c.unit != null)
      ? c.unit === unit : hexEq(stands(c.hex, c.unit), stands(hex, unit)));
    if (at < 0) cues.push(cue);
    else if (strong) cues[at] = cue;
    return cue;
  };
  // Aircraft met in the air never stand on the map: their result goes where they met, not on their bases.
  const inAir = new Set<number>();
  for (const e of events) {
    if (e.type !== 'Battle' || !isInterception(e) || e.defender.kind !== 'Unit') continue;
    const striker = attackerUnit(e.attacker);
    if (striker != null) inAir.add(striker);
    inAir.add(e.defender.unit);
    const hex = interceptionHex(e);
    const fighterLost = e.defender_hp_after <= 0 && e.damage_to_defender > 0;
    const text = e.attacker_hp_after <= 0 || fighterLost ? 'Shot down' : isDogfight(e) ? 'Dogfight' : 'Intercepted';
    // The bad news is the side that lost an aircraft, or the striker whose strike did not land.
    const mine = e.attacker_hp_after <= 0 ? team.has(e.attacker_owner) : fighterLost ? team.has(e.defender.owner) : team.has(e.attacker_owner);
    const at = cues.findIndex((c) => hexEq(c.hex, hex));
    const cue: MapCue = { hex, unit: null, text, tone: text === 'Dogfight' || (fighterLost && e.attacker_hp_after <= 0) ? 'neutral' : mine ? 'bad' : 'good', alpha: 1, rise: 0, air: true };
    if (at >= 0) cues[at] = cue; else cues.push(cue);
  }
  for (const e of events) {
    if (e.type === 'Battle' && isInterception(e)) continue;
    if (e.type === 'UnitDestroyed' && inAir.has(e.unit)) continue;
    if (e.type === 'Battle') {
      const defenderOwner = e.defender.owner;
      if (e.damage_to_defender > 0) put(e.at, `−${e.damage_to_defender}`, team.has(defenderOwner), false, e.defender.kind === 'Unit' ? e.defender.unit : null);
      // A city's shot (cities fire back) takes no damage, so only a unit attacker gets a cue.
      const attacker = view.units.find((u) => u.id === attackerUnit(e.attacker));
      if (attacker && e.damage_to_attacker > 0) {
        const cue = put(map === '3d' ? e.attacker_at ?? attacker.pos : attacker.pos, `−${e.damage_to_attacker}`, team.has(e.attacker_owner), false, attacker.id);
        if (map === '3d' && !e.ranged) cue.blow = e;
      }
    } else if (e.type === 'UnitDestroyed') {
      if (map === '3d') put(e.at, 'Destroyed', team.has(e.owner), true, e.unit).fallen = e;
      else put(e.at, 'Destroyed', team.has(e.owner), true);
    } else if (e.type === 'CityBombarded') {
      if (e.population_lost === 0) continue;
      // Bombardment (rules 141): the hit costs people, not health.
      put(e.at, `−${e.population_lost} population`, team.has(e.owner), true);
    } else if (e.type === 'BarbarianCampCleared' && e.bombed) {
      put(e.at, 'Destroyed', false, true);
    }
  }
  if (map === '3d') for (const cue of cues) cue.placement = {};
  return cues;
}

/** A replayed fight's own cues. A beat also carries the whole turn's bombardments and camps, so those count only on its tiles. */
export function replayCues(beat: Pick<FxBeat, 'events' | 'hexes'>, view: PlayerView, map: '2d' | '3d' = '2d'): MapCue[] {
  return battleCues(beat.events.filter((e) => (e.type !== 'CityBombarded' && e.type !== 'BarbarianCampCleared') || beat.hexes.includes(`${e.at.q},${e.at.r}`)), view, map);
}

type Box = { x: number; y: number; w: number; h: number };
type Point = { x: number; y: number };
const overlap = (at: Box, boxes: readonly Box[]) => boxes.reduce((area, b) => area +
    Math.max(0, Math.min(at.x + at.w, b.x + b.w) - Math.max(at.x, b.x)) *
    Math.max(0, Math.min(at.y + at.h, b.y + b.h) - Math.max(at.y, b.y)), 0);

interface TableCueLayout {
  placement?: MapCue['placement'];
  bodies?: readonly Box[];
  markers?: readonly Box[];
  loss?: boolean;
  travel?: Point;
  now?: Point;
  /** What a fight shows (`fightSpace.ts`): all of it nearby, this unit's own, and the front of its base as it strikes. */
  fight?: readonly (Box & { most?: number })[];
  own?: readonly Box[];
  from?: Point | null;
}
/** The most of the space of a figure or a muzzle that a result may take. Their corners are empty: the figure itself loses about half as much. */
const FIGHT_SHOWS = 0.1;
/** A 3D loss stays beside the base, with the fallen unit's symbol, even when the winner enters.
 * Keep each result nearer to its own unit than to a bystander. Try below the base, then just above
 * the banner. In a crowd the result may cross a body but must leave the banners clear. */
export function tableCueSpot(front: Point, piece: Box, width: number, size: number, w: number, h: number,
  banners: readonly Box[], { placement, bodies = [], markers = [], loss, travel = { x: 0, y: 0 }, now = front, fight = [], own = fight, from }: TableCueLayout = {}) {
  if (now.x < 0 || now.x > w || now.y < 0 || now.y - piece.h > h) return;
  const half = width / 2 + 3, high = size / 2 + 3;
  const fitX = (x: number) => Math.max(half, Math.min(w - half, x));
  const fitY = (y: number) => Math.max(high, Math.min(h - high, y));
  const reserve = (x: number, y: number) => ({
    x: x - half + Math.min(0, travel.x), y: y - high + Math.min(0, travel.y),
    w: half * 2 + Math.abs(travel.x), h: high * 2 + Math.abs(travel.y),
  });
  // Keep the offset from the projected base, not a screen position. The charge still moves
  // the number, and the space it reserves follows both ends of the charge as the view turns.
  if (placement?.base) {
    const { base } = placement;
    const x = base.x + base.side * piece.w / 2, y = base.y - (base.above ? piece.h : 0);
    return { x: fitX(now.x + x), y: fitY(now.y + y), box: reserve(fitX(front.x + x), fitY(front.y + y)) };
  }
  const x = front.x, y = front.y + high + 2;
  const beside = front.y - high;
  // Measure to the upright line from the base to the banner. A casualty and a winner sharing a
  // base are told apart by the symbol. Check both ends of the charge before choosing a side.
  const neighbours = bodies.filter((b) => Math.abs(b.x + b.w / 2 - front.x) > b.w / 2 || Math.abs(b.y + b.h - front.y) > high);
  const distance = (x: number, y: number, b: Box) =>
    Math.hypot(x - b.x - b.w / 2, Math.max(0, b.y - y, y - b.y - b.h));
  const nearerOther = (x: number, y: number) => {
    const own = Math.hypot(x - front.x, Math.max(0, piece.y - y, y - front.y));
    return neighbours.some((b) => distance(x, y, b) <= own || distance(x + travel.x, y + travel.y, b) <= own);
  };
  // `best` rests by the base. Only the drawing below moves it with its unit: near an edge a moved place, once clamped, no longer tells where it rests.
  let best: { x: number; y: number; box: Box; raw: Point } | undefined, blocked = Infinity, detached = true, least = Infinity;
  const tryAt = (cx: number, cy: number) => {
    const x = fitX(cx), y = fitY(cy);
    // Reserve the entire line a winner's number travels, so another label never has to jump aside.
    const box = reserve(x, y);
    const ink = overlap(box, banners), away = nearerOther(x, y), score = overlap(box, bodies) + overlap(box, markers);
    if (ink < blocked || ink === blocked && (away !== detached ? !away : score < least)) {
      best = { x, y, box, raw: { x: cx, y: cy } };
      blocked = ink;
      detached = away;
      least = score;
    }
  };
  if (loss) { tryAt(x + half - high, y); tryAt(x - half + high, y); }
  if (blocked || detached || least) tryAt(x, y);
  if (blocked || detached || least) {
    if (loss) tryAt(x, y + high * 2);
    // If a bystander would inherit the result, try immediately above the unit's own banner.
    const above = detached;
    if (above) tryAt(x, piece.y - high - 2);
    tryAt(piece.x + piece.w + half + 2, beside);
    tryAt(piece.x - half - 2, beside);
    if (!loss && (blocked || detached)) {
      // Neighbours in the next row can leave room beside the figure, just above their badges.
      tryAt(piece.x + piece.w + half + high, beside - high * 3);
      tryAt(piece.x - half - high, beside - high * 3);
    }
    if (!above && (loss || blocked || detached)) tryAt(x, piece.y - high - 2);
  }
  // Keep the result with its row, even if a body or resource has to share that space.
  if (blocked || detached) {
    if (!loss) tryAt(x, y + high * 2);
    tryAt(x, y + high);
    tryAt(x, y - high);
    tryAt(x, y - high * 2);
  }
  // Most results keep that place. One that would hide the fight takes the nearest spot that shows it, or the one that hides the least.
  const step = from ? { x: from.x - front.x, y: from.y - front.y } : { x: 0, y: 0 };
  const hides = (x: number, y: number) => {
    // The words themselves, without the room round them.
    const words = { x: fitX(x + step.x) - width / 2, y: fitY(y + step.y) - size * 0.42, w: width, h: size * 0.84 };
    return Math.max(0, ...fight.map((b) => { const share = overlap(words, [b]) / (b.w * b.h); return share < (b.most ?? FIGHT_SHOWS) ? 0 : share; }));
  };
  if (!best) return;
  const drawn = (at: { raw: Point; box: Box }) => {
    const x = at.raw.x - front.x, y = at.raw.y - front.y;
    if (placement) {
      // A spot outside the silhouette follows that edge as the piece grows or shrinks.
      const above = at.raw.y < piece.y, side = !loss && Math.abs(x) > piece.w / 2 ? Math.sign(x) : 0;
      placement.base = { x: x - side * piece.w / 2, y: y + (above ? piece.h : 0), above, side };
    }
    return { x: fitX(now.x + x), y: fitY(now.y + y), box: at.box };
  };
  let hidden = hides(best.x, best.y), nearest = Infinity;
  if (!hidden) return drawn(best);
  const all = own.map((b) => ({ ...b, x: b.x - step.x, y: b.y - step.y }));
  const left = Math.min(piece.x, ...all.map((b) => b.x)) - half - 2, right = Math.max(piece.x + piece.w, ...all.map((b) => b.x + b.w)) + half + 2;
  const under = Math.max(front.y, ...all.map((b) => b.y + b.h)) + high + 2;
  for (const [cx, cy] of [[x, y], [x + half - high, y], [x - half + high, y], [x, under], ...[piece.x + piece.w + half + 2, piece.x - half - 2, right, left].flatMap((x) => [[x, beside], [x, beside - high * 2]]), [x, piece.y - high - 2]] as [number, number][]) {
    const x = fitX(cx), y = fitY(cy), box = reserve(x, y);
    if (overlap(box, banners) || nearerOther(x, y)) continue;
    const hide = hides(x, y), far = Math.hypot(Math.max(0, Math.abs(x - front.x) - half), Math.max(0, piece.y - y, y - front.y)) + (overlap(box, neighbours) + overlap(box, markers)) / 20;
    if (hide > hidden || hide === hidden && far >= nearest) continue;
    best = { x, y, box, raw: { x: cx, y: cy } };
    hidden = hide; nearest = far;
  }
  return drawn(best);
}

/** Keep a town's number within its tile, including when a garrison occupies the centre.
 * The sign can be well behind the town, over the attackers in the next row. */
export function townCueSpot(cue: MapCue, tile: Point, hexPx: number, size: number, width: number,
  covers: readonly Box[], bodies: readonly Box[], w: number, h: number, garrison?: { front: number; width: number }, held: readonly Box[] = []) {
  // Fit the whole pop and drift on screen. Keep the original tile offset for later pans.
  const half = width / 2 + 2, high = size / 2 + 2;
  const spot = (offset: Point) => ({
    x: Math.max(half, Math.min(w - half, tile.x + offset.x * hexPx)),
    y: Math.max(high + CUE_DRIFT, Math.min(h - high - 6, tile.y + offset.y * hexPx)),
    down: true, under: null,
  });
  if (cue.placement?.tile) return spot(cue.placement.tile);
  // Reserve the entire line under the base, including the margin used by tableCueSpot.
  const below = garrison && { x: tile.x - garrison.width / 2 - 3, y: garrison.front + 2, w: garrison.width + 6, h: size + 6 };
  const reserved = below ? [...held, below] : held;
  let best = { x: 0, y: 0 }, least = Infinity, blocked = Infinity;
  for (const y of [0, 0.3, -0.3, 0.55, -0.75]) for (const x of [0, -0.35, 0.35, -0.65, 0.65]) {
    // Use the back edge only if a result blocks every nearer place.
    if (y === -0.75 && !blocked) break;
    if (garrison && x === 0) continue;
    const at = spot({ x, y });
    const box = { x: at.x - width / 2 - 2, y: at.y - size / 2 - CUE_DRIFT, w: width + 4, h: size + CUE_DRIFT + 6 };
    const score = overlap(box, covers) * 10 + overlap(box, bodies) + Math.hypot(x, 2 * y);
    const ink = overlap(box, reserved);
    if (ink < blocked || ink === blocked && score < least) {
      best = { x, y };
      least = score;
      blocked = ink;
    }
  }
  if (cue.placement && cue.alpha > 0) cue.placement.tile = best;
  return spot(best);
}

/** Start at this unit's fatal blow, even if another blow landed on the same hex first. */
export function lossAlpha(age: number) {
  return age < 0 ? 0 : Math.min(1, Math.max(0, 1 - (age - CUE_MIN_MS) / CUE_LEAVE_FADE_MS));
}

/** A figure's middle on screen; `down`: it hangs below what it is about; `under`: how far down that is (null: a city's own, which never changes sides). */
export interface CueSpot { x: number; y: number; down: boolean; under: number | null }
/** Whether a figure `half` as wide as its words, its middle at `x`, `y`, would meet a banner, drift and all. */
const meetsBanner = (banners: readonly Box[], x: number, y: number, half: number, size: number) =>
  banners.some((b) => x + half > b.x && x - half < b.x + b.w && y + size / 2 > b.y && y - size / 2 - CUE_DRIFT < b.y + b.h);
/**
 * Where a cue's middle is drawn (screen px, before its drift): over the unit that lost the health (`unit`: where its
 * token stands), or by a city's whole banner block (`own`: the banner on the cue's tile), or over the tile where a unit
 * fell (`tile`: its centre, raised behind a banner as a token is). A figure over a unit or a tile that would meet a city's banner (`banners`) goes below
 * instead, under the token there (`reach`: how far down one goes; the victor may hold the fallen's tile by now).
 * Zoomed out (`far`) a city's figure goes below its seal: above it is the row of its attackers' own figures.
 */
export function cueSpot(text: string, size: number, hexPx: number, tile: { x: number; y: number }, unit: { x: number; y: number } | undefined, reach: number, own: Box | undefined, banners: readonly Box[], far: boolean): CueSpot {
  if (!unit && own) return { x: tile.x, y: far ? own.y + own.h + size / 2 + CUE_DRIFT : own.y - size / 2 - 5, down: far, under: null };
  const at = unit ?? tile;
  const y = at.y - hexPx * CUE_LIFT, under = at.y + reach + size / 2 + CUE_DRIFT;
  const down = meetsBanner(banners, at.x, y, text.length * size * 0.3, size);
  return { x: at.x, y: down ? under : y, down, under };
}
/** The nearest place clear of the banners for a figure that hangs below what it is about (`x`, `y`: its middle): under the one it meets or past its side, whichever is nearer. */
function pastBanner(banners: readonly Box[], x: number, y: number, half: number, size: number): { x: number; y: number } {
  const met = banners.filter((b) => meetsBanner([b], x, y, half, size));
  const spots = met.flatMap((b) => [{ x, y: b.y + b.h + size / 2 + CUE_DRIFT + CLEAR }, { x: b.x - half - CLEAR, y }, { x: b.x + b.w + half + CLEAR, y }]);
  const far = (p: { x: number; y: number }) => Math.abs(p.x - x) + Math.abs(p.y - y);
  return spots.filter((p) => !meetsBanner(banners, p.x, p.y, half, size)).sort((a, b) => far(a) - far(b))[0] ?? { x, y };
}
/**
 * Figures that would cover one another step apart, a line at a time, away from what they are about. The first ones keep
 * their place. One that would step up into a city's banner goes below instead, and one below steps past a banner there.
 * Pass every figure of the turn, shown or not: then none jumps when its neighbour appears or fades.
 */
export function spreadCues(figures: readonly { text: string; spot: CueSpot }[], size: number, banners: readonly Box[]): CueSpot[] {
  const out: { half: number; spot: CueSpot }[] = [];
  for (const { text, spot } of figures) {
    const half = text.length * size * 0.3, at = { ...spot };
    for (let i = 0; i < 8; i++) {
      const hit = out.find((o) => Math.abs(o.spot.x - at.x) < o.half + half && Math.abs(o.spot.y - at.y) < size);
      if (hit) at.y = hit.spot.y + (at.down ? size : -size);
      else if (at.under == null || !meetsBanner(banners, at.x, at.y, half, size)) break;
      else if (at.down) Object.assign(at, pastBanner(banners, at.x, at.y, half, size));
      else { at.y = at.under; at.down = true; }
    }
    out.push({ half, spot: at });
  }
  return out.map((o) => o.spot);
}
const CUE_LIFT = 0.95;
/** How far a cue drifts up (px). */
export const CUE_DRIFT = 10;
/** The gap left beside a banner (px): exactly on its edge, rounding would sometimes count as touching, and the figure would jump as the view pans. */
const CLEAR = 0.5;
/** All a figure covers from its pop to the end of its drift, for the captions that keep clear of it. */
export const cueBox = (text: string, size: number, at: { x: number; y: number }): Box => {
  const half = text.length * size * 0.3;
  return { x: at.x - half, y: at.y - size / 2 - CUE_DRIFT, w: half * 2, h: size + CUE_DRIFT + 6 };
};

/** A clicked combat line's arrow: attacker (when the viewer saw it) to target, then it fades. */
export interface ReportArrow {
  from: Hex | null;
  to: Hex;
  alpha: number;
}
export const ARROW_HOLD_MS = 3000;
export const ARROW_FADE_MS = 800;

/** The arrow as drawn `elapsed` ms after the line was clicked; null once it has faded. */
export function arrowAt(arrow: { from: Hex | null; to: Hex }, elapsed: number): ReportArrow | null {
  if (elapsed > ARROW_HOLD_MS + ARROW_FADE_MS) return null;
  const alpha = elapsed <= ARROW_HOLD_MS ? 1 : 1 - (elapsed - ARROW_HOLD_MS) / ARROW_FADE_MS;
  return { from: arrow.from, to: arrow.to, alpha };
}

/** How fast a figure goes when the next fight takes the stage (ms), after its `CUE_MIN_MS`. */
export const CUE_LEAVE_FADE_MS = 300;

/**
 * The cues as drawn `elapsed` ms after the turn resolved (reduced motion: no drift). With combat animations on, each
 * cue waits for its blow to land: `delay` gives the ms from the turn's start (0 when the hex has none). A cue that is
 * not showing yet, or any more, is there at alpha 0: it keeps its place among the others (`spreadCues`).
 * In the engagement queue a figure goes with its fight: `leave` gives when the next one takes the stage (`combatFx.ts::cueLeave`).
 */
export function cuesAt(cues: MapCue[], elapsed: number, reducedMotion: boolean, delay?: (hex: Hex, blow?: Event) => number, leave?: (hex: Hex) => number | undefined): MapCue[] {
  return cues.map((c) => {
    const d = delay?.(c.hex, c.blow) ?? 0, e = elapsed - d, next = leave?.(c.hex);
    const out = next == null ? CUE_HOLD_MS : Math.max(next - d, CUE_MIN_MS);
    const [hold, fade] = out < CUE_HOLD_MS ? [out, CUE_LEAVE_FADE_MS] : [CUE_HOLD_MS, CUE_FADE_MS];
    if (e < 0 || e > hold + fade) return { ...c, alpha: 0, rise: 0 };
    const alpha = e <= hold ? 1 : 1 - (e - hold) / fade;
    // A delayed cue pops in: a quick lift as its blow lands, then the usual slow drift.
    const pop = delay && e < 160 ? (1 - e / 160) * -6 : 0;
    return { ...c, alpha, rise: reducedMotion ? 0 : Math.min(CUE_DRIFT, e / 60) + pop };
  });
}
