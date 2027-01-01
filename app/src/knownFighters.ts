import { isFighter, guardRange } from './airText';
import { FACTION_ADJECTIVE, itemName, ownedName } from './data';
import { atWar } from './diplomacy';
import { factionIfMet } from './empires';
import { distance } from './hex';
import type { Hex, PlayerView, UnitKind } from './types';

/**
 * The enemy Fighter your team has seen that could intercept this strike, in one sentence without its full stop, or null.
 * Of several it names the one seen last, then the one based nearest the target. Hangars are hidden, so it reads only
 * what was seen, and follows core `rules::air::superiority::covering` for who may intercept. `view` has this turn's
 * declared wars in force (`withQueuedWars`).
 */
export function knownFighterWarning(view: PlayerView, striker: UnitKind, target: Hex): string | null {
  const now = view.air_sightings ?? [];
  const seen = [...now.map((s) => ({ ...s, turn: view.turn })), ...view.air_contacts ?? []].flatMap(({ owner, kind, city, turn }) => {
    if (!kind || !isFighter(kind) || (striker === 'StealthBomber' && kind !== 'StealthFighter')) return [];
    const base = view.cities.find((c) => c.id === city), faction = factionIfMet(view, owner);
    // Aircraft are lost with their city, and a hangar in view shows whether the Fighter is still there.
    if (!base || base.owner !== owner || !faction || !atWar(view, owner)) return [];
    if (base.visible && !now.some((s) => s.owner === owner && s.kind === kind && s.city === city)) return [];
    const away = distance(base.pos, target);
    return away > guardRange(kind) ? [] : [{ name: ownedName(FACTION_ADJECTIVE[faction], itemName({ kind: 'Unit', unit: kind }, faction)), base, turn, away }];
  }).sort((a, b) => b.turn - a.turn || a.away - b.away)[0];
  return seen ? `${seen.name} seen at ${seen.base.name} on turn ${seen.turn} could intercept if still on guard` : null;
}
