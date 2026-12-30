// Stockpile scenes for the screen tour: the improvements capital (population 5, with a Workshop and an Iron deposit it
// owns, so +2 Iron a turn) holding `iron` Iron. Below 10, its Forge card is greyed out with the core's reason.
import type { TechId } from '../types';
import { UPGRADE_TECHS, improvementCity } from './improvementsFixture';

const TECHS: TechId[] = [...UPGRADE_TECHS, 'Feudalism', 'Industrialization', 'Metallurgy'];

export function supplyCity(iron: number) {
  const s = improvementCity({ techs: TECHS });
  s.cities[0].buildings.push('Workshop');
  s.players[0].stock = { Iron: iron };
  return s;
}
