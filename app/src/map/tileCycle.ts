/**
 * What successive clicks on one map tile select, in order: your own selectable units (military first), then your
 * aircraft in the city's hangar, then the city, then other players' units. The map's click handler and the advisor's
 * "click the city" steps share it, so a step's click count always matches what the clicks do.
 */
import { hexEq } from '../hex';
import { campId, hireSiteAt } from '../hire';
import type { Hex, PlayerView } from '../types';

export type CycleEntry = { kind: 'unit' | 'air' | 'city' | 'camp'; id: number };

export function tileCycle(v: PlayerView, h: Hex): CycleEntry[] {
  const here = v.units.filter((u) => hexEq(u.pos, h));
  const city = v.cities.find((c) => hexEq(c.pos, h));
  // Occupation-locked own units are never entered into unit-order selection.
  const unitCands = (own: boolean) => here.filter((u) => (u.owner === v.me) === own && (!own || u.occupation_lock == null))
    .sort((a, b) => Number(b.military) - Number(a.military)).map((u) => ({ kind: 'unit' as const, id: u.id }));
  return [
    ...unitCands(true),
    ...(city && city.owner === v.me ? (v.aircraft ?? []).filter((a) => a.city === city.id).map((a) => ({ kind: 'air' as const, id: a.id })) : []),
    ...(city ? [{ kind: 'city' as const, id: city.id }] : []),
    // A camp that hires out soldiers to you opens its list; the next click is its guard.
    ...(!city && hireSiteAt(v, h) ? [{ kind: 'camp' as const, id: campId(v, h) }] : []),
    ...unitCands(false),
  ];
}

/** Clicks on the tile still needed to select its city from the current selection (0 when the city is selected). */
export function clicksToCity(v: PlayerView, h: Hex, selection: { kind: string; id: number } | null): number {
  return clicksTo(v, h, selection, (c) => c.kind === 'city');
}

/** Clicks on the tile still needed to select the first thing there that `wanted` picks (0 when it is selected). */
export function clicksTo(v: PlayerView, h: Hex, selection: { kind: string; id: number } | null, wanted: (c: CycleEntry) => boolean): number {
  const cands = tileCycle(v, h);
  const target = cands.findIndex(wanted);
  if (target < 0) return 0;
  const cur = selection ? cands.findIndex((c) => c.kind === selection.kind && c.id === selection.id) : -1;
  return cur < 0 ? target + 1 : (target - cur + cands.length) % cands.length;
}
