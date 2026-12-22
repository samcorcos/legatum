// Battle result cues: after a turn resolves, the hexes where fighting happened show what it cost
// ("−24", "Destroyed") for a few seconds, so the outcome reads on the map, not only in the report.
import { attackerUnit, type Event, type Hex, type PlayerView } from '../types';
import { hexEq } from '../hex';
import { interceptionHex, isInterception } from './combatFx';

export interface MapCue {
  /** Where the blow landed. */
  hex: Hex;
  /** The living unit that lost the health: the figure goes where it goes. Null: the tile's own (a city, a fallen unit). */
  unit: number | null;
  text: string;
  /** good: the player's side came out ahead here; bad: the player lost something. */
  tone: 'good' | 'bad' | 'neutral';
  /** Filled in per frame: opacity and upward drift in px. */
  alpha: number;
  rise: number;
  /** An interception's result: the combat playback says it on its own plate, so this cue is for a map without it. */
  air?: boolean;
}

export const CUE_HOLD_MS = 3500;
export const CUE_FADE_MS = 1500;

/**
 * One cue per hex, counting a living unit where it now stands (damage, or "Destroyed", which wins), from this viewer's visible events.
 */
export function battleCues(events: Event[], view: PlayerView): MapCue[] {
  const team = new Set(view.players.filter((p) => p.team === view.team).map((p) => p.id));
  const cues: MapCue[] = [];
  const stands = (hex: Hex, unit: number | null) => view.units.find((u) => u.id === unit)?.pos ?? hex;
  const put = (hex: Hex, text: string, mine: boolean, strong = false, unit: number | null = null) => {
    const cue: MapCue = { hex, unit, text, tone: mine ? 'bad' : 'good', alpha: 1, rise: 0 };
    const at = cues.findIndex((c) => hexEq(stands(c.hex, c.unit), stands(hex, unit)));
    if (at < 0) cues.push(cue);
    else if (strong) cues[at] = cue;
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
    const text = e.attacker_hp_after <= 0 || fighterLost ? 'Shot down' : 'Intercepted';
    // The bad news is the side that lost an aircraft, or the striker whose strike did not land.
    const mine = e.attacker_hp_after <= 0 ? team.has(e.attacker_owner) : fighterLost ? team.has(e.defender.owner) : team.has(e.attacker_owner);
    const at = cues.findIndex((c) => hexEq(c.hex, hex));
    const cue: MapCue = { hex, unit: null, text, tone: mine ? 'bad' : 'good', alpha: 1, rise: 0, air: true };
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
      if (attacker && e.damage_to_attacker > 0) put(attacker.pos, `−${e.damage_to_attacker}`, team.has(e.attacker_owner), false, attacker.id);
    } else if (e.type === 'UnitDestroyed') {
      put(e.at, 'Destroyed', team.has(e.owner), true);
    } else if (e.type === 'CityBombarded') {
      // Bombardment (rules 141): the hit costs people, not health.
      put(e.at, `−${e.population_lost} population`, team.has(e.owner), true);
    } else if (e.type === 'CityRazed' && e.bombed) {
      put(e.at, 'Destroyed', team.has(e.from), true);
    } else if (e.type === 'BarbarianCampCleared' && e.bombed) {
      put(e.at, 'Destroyed', false, true);
    }
  }
  return cues;
}

/**
 * Where a cue's middle is drawn (screen px, before its drift): over the unit that lost the health (`unit`: its token's
 * centre as drawn), above a city's whole banner block (`cover`: the banner on the cue's tile), or over the bare tile
 * (`tile`: its centre). A unit inside a city wears it below, where it covers neither the unit nor the banner.
 */
export function cueSpot(size: number, hexPx: number, tile: { x: number; y: number }, unit: { x: number; y: number; inCity: boolean } | undefined, cover: { y: number } | undefined): { x: number; y: number } {
  if (unit) return { x: unit.x, y: unit.y + (unit.inCity ? hexPx * CITY_UNIT_CUE_DROP + size / 2 : -hexPx * CUE_LIFT) };
  if (cover) return { x: tile.x, y: cover.y - size / 2 - 5 };
  return { x: tile.x, y: tile.y - hexPx * CUE_LIFT };
}
const CUE_LIFT = 0.95;
const CITY_UNIT_CUE_DROP = 1.1;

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

/**
 * The cues as drawn `elapsed` ms after the turn resolved (reduced motion: no drift). With combat animations on, each
 * cue waits for its blow to land: `delay` gives the ms from the turn's start (0 when the hex has none).
 */
export function cuesAt(cues: MapCue[], elapsed: number, reducedMotion: boolean, delay?: (hex: Hex) => number): MapCue[] {
  const out: MapCue[] = [];
  for (const c of cues) {
    const e = elapsed - (delay?.(c.hex) ?? 0);
    if (e < 0 || e > CUE_HOLD_MS + CUE_FADE_MS) continue;
    const alpha = e <= CUE_HOLD_MS ? 1 : 1 - (e - CUE_HOLD_MS) / CUE_FADE_MS;
    // A delayed cue pops in: a quick lift as its blow lands, then the usual slow drift.
    const pop = delay && e < 160 ? (1 - e / 160) * -6 : 0;
    out.push({ ...c, alpha, rise: reducedMotion ? 0 : Math.min(10, e / 60) + pop });
  }
  return out;
}
