// The siege gear a Siege unit shows on the map (siege study 2026-10-18; Siege upgrade 2026-10-22; melee and ranged only #5384):
// a melee or ranged unit that bought Siege fights a city as if it had no Walls, and wears the era's engine beside it so that
// reads at a glance. Archers get a catapult, trebuchet or bombard by the siege tier; melee units get scaling ladders (tier 1)
// or a siege tower (tiers 2 and 3). The tier mirrors core `data::siege_tier`: exact for your own empire (its technologies are in
// the view), and from a rival's era for the rest (a rival's technologies are private).
// The gear also belongs to the unit's own period (user, 2026-10-28: a Rifleman beside a siege tower, a Field Cannon beside a
// bombard): the gear is capped by the unit's own era (see `siegePropFor`); Renaissance units get the bombard or ladders.
// Industrial+ melee/ranged units and armour have Siege built in (core `data::built_in_siege`, designer 2026-10-28) and wear no gear: nothing is drawn for it.
import { siegeTier } from './combat';
import { BUILT_IN_SIEGE_ERA, unitClass, unitEraTier } from './data';
import type { PlayerView, UnitKind, UnitView } from './types';

export type SiegeProp = 'catapult' | 'trebuchet' | 'bombard' | 'ladders' | 'siege-tower';

/** The siege tier of `unit` in this view: 0 when it has no Siege. */
function coverTier(view: PlayerView, unit: UnitView): number {
  if (!unit.military || !unit.siege) return 0;
  if (unit.owner === view.me) return siegeTier(view.research.known);
  const era = view.players.find((p) => p.id === unit.owner)?.era ?? 1;
  return era >= 4 ? 3 : era === 3 ? 2 : 1;
}

/** The first era (0-based) with no period siege gear: Industrial, whose units have Siege built in. */
const GEARLESS_ERA = BUILT_IN_SIEGE_ERA;

/**
 * Which gear to draw beside `unit`, or null. The tier from the technologies is capped by the unit's own era (designer, 2026-10-28:
 * an Ancient Archer with Metallurgy wore a bombard): Ancient and Classical archers get the catapult, Medieval ones up to the
 * trebuchet, Renaissance ones the bombard; every other unit gets ladders, or the siege tower at tier 2 and above through Medieval
 * (Renaissance units keep ladders).
 * The prop is cosmetic: the combat tier still comes from the technologies.
 */
export function siegePropFor(view: PlayerView, unit: UnitView): SiegeProp | null {
  const tier = coverTier(view, unit);
  const era = unitEraTier(unit.kind as UnitKind);
  if (tier === 0 || era >= GEARLESS_ERA) return null;
  if (unitClass(unit.kind as UnitKind) === 'Ranged') {
    if (era <= 1) return 'catapult';
    if (era === 2) return tier === 1 ? 'catapult' : 'trebuchet';
    return 'bombard';
  }
  return era <= 2 && tier >= 2 ? 'siege-tower' : 'ladders';
}
