// Barbarians in the UI: core `PlayerId::BARBARIAN` / `TeamId::BARBARIAN` (rules/barbarians.rs).
// They own units but are never an empire: not in `view.players`, no diplomacy, always hostile.
import type { Hex, PlayerId, PlayerView, TechId, UnitView } from './types';
import { distance, hexEq } from './hex';
import { BARBARIAN_COLOR } from './theme';
import { firesIndirect, RULES, UNIT_STATS } from './data';
import { empireOfPlayer } from './empires';

/** Core `PlayerId::BARBARIAN` and `TeamId::BARBARIAN` (u8::MAX). */
export const BARBARIAN = 255;

export const isBarbarian = (id: PlayerId | null | undefined): boolean => id === BARBARIAN;

/** Token and banner inks: black and brick red, deliberately unlike any player color. */
export const BARBARIAN_INK = { field: '#1a1411', blood: BARBARIAN_COLOR, bone: '#efe6d2' } as const;

/** Gold for clearing a camp (core `barbarians::CAMP_CLEAR_GOLD`, exported to JSON). */
export const CAMP_CLEAR_GOLD: number = RULES.campClearGold;

/** An owner's display name: "You", the empire's name (as everywhere else in the UI), or "Barbarians". */
export function ownerName(view: PlayerView, id: PlayerId): string {
  return isBarbarian(id) ? 'Barbarians' : id === view.me ? 'You' : empireOfPlayer(view, id);
}

/** The camp the viewer knows on this tile, if any (seen now or remembered). */
export function campAt(view: PlayerView, hex: Hex) {
  return view.barbarian_camps?.find((c) => hexEq(c.pos, hex)) ?? null;
}

/**
 * Core `rules::barbarians::knows_tech`: camps field a unit, and their guns fire over terrain (Steel), once at least half
 * the living empires know the technology. Counted from the public diffusion number (`TechOption::known_by`) plus your own.
 */
export function campsKnow(view: PlayerView, tech: TechId): boolean {
  const alive = view.players.filter((p) => p.alive);
  const others = view.research.catalog.find((t) => t.tech === tech)?.known_by ?? 0;
  const mine = alive.some((p) => p.id === view.me) && view.research.known.includes(tech) ? 1 : 0;
  return alive.length > 0 && (others + mine) * 2 >= alive.length;
}

/** Core `barbarians::ROAM_RADIUS`: how far a camp's raiders wander from it. */
const CAMP_ROAM = 3;

/**
 * Your military unit nearest a barbarian gun that can fire over terrain at it, once camps know Steel: within a known
 * camp's roam plus a Howitzer's range, or within a seen indirect-fire gun's move plus range. None for the Celts.
 */
export function campGunsInReach(view: PlayerView): { unit: UnitView; at: Hex } | null {
  if (view.players.find((p) => p.id === view.me)?.faction === 'Celts' || !campsKnow(view, 'Steel')) return null;
  const sources = [
    ...(view.barbarian_camps ?? []).map((c) => ({ at: c.pos, reach: CAMP_ROAM + UNIT_STATS.Howitzer.range })),
    ...view.units.filter((u) => isBarbarian(u.owner) && firesIndirect(u.kind))
      .map((u) => ({ at: u.pos, reach: UNIT_STATS[u.kind].moves + UNIT_STATS[u.kind].range })),
  ];
  const hits = view.units.filter((u) => u.owner === view.me && u.military && u.hp > 0)
    .flatMap((unit) => sources.filter((s) => distance(unit.pos, s.at) <= s.reach).map((s) => ({ unit, at: s.at, d: distance(unit.pos, s.at) })));
  const best = hits.sort((a, b) => a.d - b.d || a.unit.id - b.unit.id)[0];
  return best ? { unit: best.unit, at: best.at } : null;
}
