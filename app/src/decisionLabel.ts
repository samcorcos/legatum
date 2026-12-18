import { itemName } from './data';
import { distance } from './hex';
import type { PendingDecision } from './turnFlow';
import type { PlayerView } from './types';

/**
 * The This Turn list names things as a player sees them on the map: a unit by its name and the nearest city ("Scout near
 * Bern"), research as the choice it is. Anything with more to say (a broken order, a healed unit) keeps its line.
 */
export function decisionRowLabel(view: PlayerView, d: PendingDecision): string {
  if (d.kind === 'research') return 'Choose what to research';
  if (d.kind !== 'unit' || d.fix || d.released || d.healed) return d.label;
  const unit = view.units.find((u) => u.id === d.id);
  if (!unit) return d.label;
  const name = itemName({ kind: 'Unit', unit: unit.kind }, view.players.find((p) => p.id === unit.owner)?.faction);
  const near = view.cities.filter((c) => c.owner === view.me)
    .map((c) => ({ c, at: distance(c.pos, unit.pos) })).sort((a, b) => a.at - b.at)[0];
  if (!near) return name;
  return `${name} ${near.at === 0 ? 'in' : 'near'} ${near.c.name}`;
}
