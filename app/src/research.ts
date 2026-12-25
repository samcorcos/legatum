import { BUILDING_STATS, hasBuilding } from './data';
import { empireOfPlayer, possessiveOf } from './empires';
import type { PlayerView, TechUnlock } from './types';

/** Conditional construction estimate: start after research, from zero stored Production. */
export function firstBuildForecast(view: PlayerView, unlock: TechUnlock, researchTime: number | null) {
  if (researchTime === null) return null;
  if (unlock.cities) {
    const best = [...unlock.cities].filter((c) => !c.blocker && c.build_turns !== null).sort((a,b) => a.build_turns! - b.build_turns! || a.city - b.city)[0];
    const city = best && view.cities.find((c) => c.id === best.city);
    return best && city ? { city: city.name, buildTurns: best.build_turns!, totalTurns: researchTime + best.build_turns! } : null;
  }
  const item = unlock.item;
  const candidates = view.cities.filter((c) => c.owner === view.me && c.detail && c.detail.resistance === 0
    && c.detail.yields.total.production > 0
    && !(item.kind === 'Building' && (hasBuilding(c.detail.buildings, item.building) || c.population < (BUILDING_STATS[item.building].minPopulation ?? 0) || (BUILDING_STATS[item.building].predecessor && !c.detail.buildings.includes(BUILDING_STATS[item.building].predecessor!)))))
    .map((city) => ({ city, turns: Math.max(1, Math.ceil(unlock.cost / city.detail!.yields.total.production)) }))
    .sort((a, b) => a.turns - b.turns || a.city.id - b.city.id);
  const best = candidates[0];
  return best ? { city: best.city.name, buildTurns: best.turns, totalTurns: researchTime + best.turns } : null;
}

/**
 * Explain zero income after losing a capital or during resistance.
 * Null once Science is flowing.
 */
export function firstScienceForecast(view: PlayerView, watching = false): string | null {
  if (view.economy.science_per_turn.total > 0) return null;
  if (watching) return 'No Science income.';
  const rule = 'Your capital makes +2 Science a turn from the day it is founded. Every city adds 1 Science for every 2 population, and Libraries and their upgrades add more.';
  const mine = view.cities.filter((c) => c.owner === view.me && c.detail);
  if (!mine.length) return `No Science income. ${rule}`;
  const recovery = mine.some((c) => c.detail!.resistance > 0)
    ? ' Cities in resistance produce nothing until resistance ends.' : '';
  const capital = mine.some((c) => c.is_capital)
    ? '' : ' You have no capital: the next city you found becomes your capital.';
  const growing = mine
    .filter((c) => c.detail!.resistance === 0 && c.population < 2 && c.detail!.turns_to_grow !== null)
    .sort((a, b) => a.detail!.turns_to_grow! - b.detail!.turns_to_grow!)[0];
  if (!growing) return `No Science income. ${rule}${capital}${recovery}`;
  const n = growing.detail!.turns_to_grow!;
  return `No Science income. ${rule}${capital}${recovery} ${growing.name} is forecast to reach population 2 in about ${n} turn${n === 1 ? '' : 's'}, adding 1 Science per turn afterward.`;
}

/** The Research page's title: someone only watching (`isReadOnlyObserver`) is told whose research it is.
 *  A seat's number stays with its name ("AI 2") when the phone's title wraps. */
export const researchTitle = (view: PlayerView, watching: boolean): string =>
  watching ? `${possessiveOf(empireOfPlayer(view, view.me)).replace(/ (?=\d)/g, '\u00a0')} research` : 'Research';
