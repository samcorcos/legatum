// What walking into an empty Barbarian camp gives this player (core `barbarians::clear_camps`), for the cards that say it.
import { CAMP_CLEAR_GOLD } from './barbarians';
import { isNoGoldPlayer } from './data';
import { ownedCityCount } from './limitedWars';
import { siteBlocker } from './settlement';
import type { Hex, PlayerView, UnitKind } from './types';

/**
 * 'city': a Roman soldier's legal site becomes a city instead of paying. A string is the reward ("50 Gold"). Null: none to
 * promise. The view never says who raised a camp, and one your own team's Celts raised pays nothing, so a team with the Celts
 * gets no figure; nor do the Inca with no city to take the Food.
 */
export function campPrize(view: PlayerView, camp: Hex, kind?: UnitKind): 'city' | string | null {
  const me = view.players.find((p) => p.id === view.me);
  if (view.players.some((p) => p.faction === 'Celts' && p.team === me?.team)) return null;
  if (isNoGoldPlayer(view)) return ownedCityCount(view) > 0 ? `${CAMP_CLEAR_GOLD} Food in your nearest city` : null;
  if (me?.faction === 'Rome' && kind !== 'Scout' && !view.rule_experiments?.faction_rules_off?.includes('rome_barbarian_bonus')) {
    const blocker = siteBlocker(view, camp);
    // A site that failed before is still legal: the camp becomes a city if nothing hidden stands in the way.
    if (blocker === null || blocker === 'FailedBefore') return 'city';
  }
  return `${CAMP_CLEAR_GOLD} Gold`;
}

/** The move preview's line: "Clears the camp for 50 Gold." */
export function campClearLine(view: PlayerView, camp: Hex, kind: UnitKind): string {
  const prize = campPrize(view, camp, kind);
  return prize === 'city' ? 'Clears the camp and founds a city there.' : `Clears the camp${prize ? ` for ${prize}` : ''}.`;
}

/** The hover card's line for a camp in sight with nobody on it: "Nobody guards it. Move a military unit in for 50 Gold." */
export function emptyCampLine(view: PlayerView, camp: Hex): string {
  const prize = campPrize(view, camp);
  if (prize === 'city') return 'Nobody guards it. Move in any military unit except a Scout to found a city there.';
  return `Nobody guards it. Move a military unit in ${prize ? `for ${prize}` : 'to clear it'}.`;
}

/** The same card's line for a camp with a guard, or out of sight. */
export function guardedCampLine(view: PlayerView, camp: Hex): string {
  const prize = campPrize(view, camp);
  if (prize === 'city') return `Once the guard falls, a soldier who moves in founds a city here if the site is legal. A Scout takes ${CAMP_CLEAR_GOLD} Gold instead.`;
  return `Clear it with a military unit ${prize ? `for ${prize} ` : ''}once its guard is gone.`;
}

/** Who moves into a cleared camp and what clearing it gives, for combined attack previews. */
export function campEntryText(view: PlayerView, camp: Hex, kind: UnitKind, who: string, first: boolean): string {
  const prize = campPrize(view, camp, kind);
  const move = first ? 'moves in first' : 'moves in';
  return prize === 'city'
    ? `${who} ${move} and founds a city there.`
    : `${who} ${move} and clears the camp${prize ? ` for ${prize}` : ''}.`;
}
