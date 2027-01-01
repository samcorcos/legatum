import { itemName } from './data';
import { distance } from './hex';
import type { PendingDecision } from './turnFlow';
import type { Hex, PlayerView } from './types';

/** A place by the owner's nearest known city: "in Bern", "near Bern". Null if none is known. */
export function placeBy(view: PlayerView, at: Hex, owner = view.me): string | null {
  const near = view.cities.filter((c) => c.owner === owner)
    .map((c) => ({ c, at: distance(c.pos, at) })).sort((a, b) => a.at - b.at)[0];
  return near ? `${near.at === 0 ? 'in' : 'near'} ${near.c.name}` : null;
}

/**
 * The This Turn list names things as a player sees them on the map: a unit by its name and the nearest city ("Scout near
 * Bern"), research as the choice it is. Anything with more to say (a broken order, a healed unit) keeps its line.
 */
export function decisionRowLabel(view: PlayerView, d: PendingDecision): string {
  if (d.kind === 'research') return 'Choose what to research';
  if (d.kind !== 'unit' || d.fix || d.released || d.healed) return d.label;
  const unit = view.units.find((u) => u.id === d.id);
  if (!unit || unit.exit_path) return d.label;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === unit.owner)?.faction);
  const place = placeBy(view, unit.pos);
  return place ? `${name} ${place}` : name;
}
