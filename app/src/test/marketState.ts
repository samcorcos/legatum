// A Machine Age game for the world market: Germany (you) with some of most materials, Rome met, Sparta not met.
import { TECHS, treeTechs } from '../data';
import { fromOffset, within } from '../hex';
import type { Faction } from '../types';
import { connectForTrade, createState, idxOf, makeStandardSetup, meetAll, refreshVision, spawnUnit, blankMap } from './fixtureEngine';
import type { MState } from './fixtureState';

export function marketState({ faction = 'Germany', rivalHuman = false, meet = true, techs = treeTechs(true), change }: { faction?: Faction; rivalHuman?: boolean; meet?: boolean; techs?: typeof TECHS; change?: (s: MState) => void } = {}): MState {
  const setup = makeStandardSetup('700042', faction, 'Rome', 'Ada', 'Bo');
  setup.deals = true;
  setup.rule_experiments = { ...setup.rule_experiments, industry: true };
  setup.width = 28;
  setup.height = 18;
  setup.players = setup.players.slice(0, 3).map((p, id) => ({
    ...p, team: id, is_human: id === 0 || rivalHuman, ...(id === 2 ? { faction: 'Sparta' as const, name: 'Leonidas' } : {}),
  }));
  const s = createState(setup);
  blankMap(s, 'Grassland');
  s.owner.fill(-1);
  s.tileCity.fill(-1);
  s.ruin.fill(0);
  s.wonder = undefined;
  s.units = [];
  s.nextUnitId = 0;
  s.resource = Array(s.width * s.height).fill(null);
  s.cities = [fromOffset(5, 8), fromOffset(13, 5), fromOffset(24, 13)].map((pos, owner) => ({
    id: owner, owner, founder: owner, name: ['Berlin', 'Ostia', 'Gytheio'][owner]!, pos, population: 4, food: 0, prod: 0,
    producing: null, bought: null, buildings: owner === 0 ? ['Workshop', 'Forge'] : [], hp: 200, grownTiles: [], tilesClaimed: 0, isCapital: true, foundedTurn: 1, resistance: 0,
  }));
  s.nextCityId = 3;
  for (const c of s.cities) for (const h of within(c.pos, 1)) { s.owner[idxOf(s, h)] = c.owner; s.tileCity[idxOf(s, h)] = c.id; }
  for (const p of s.players) { p.gold = 6_200; p.techs = [...techs]; }
  s.players[0]!.stock = { Iron: 160, Niter: 45, Coal: 60, Oil: 30, Steel: 40, Machines: 4 };
  s.players[1]!.stock = { Iron: 80, Machines: 300 };
  s.resource[idxOf(s, fromOffset(4, 8))] = 'Iron';
  s.cities.forEach((c, owner) => spawnUnit(s, owner, 'Spearman', c.pos, false));
  change?.(s);
  connectForTrade(s);
  refreshVision(s);
  if (meet) meetAll(s);
  s.turn = 120;
  s.world_age = 6;
  return s;
}
