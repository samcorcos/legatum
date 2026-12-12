// A melee attack whose route reaches the enemy only next turn (#1551): a Spearman four plains
// tiles from an enemy Spearman, beside a second Spearman of ours that is already adjacent.
import { tileIndex } from '../hex';
import { createState, makeStandardSetup, refreshVision, spawnUnit } from './fixtureEngine';

export function laterAttackFixture() {
  const setup = makeStandardSetup('1551', 'Mongols', 'Switzerland', 'Player 1', 'AI 2');
  setup.players = setup.players.slice(0, 2).map((p, i) => ({ ...p, team: i, is_human: true }));
  const s = createState(setup);
  s.turn = 18;
  s.units = []; s.cities = []; s.nextUnitId = 0; s.nextCityId = 0;
  s.ruin.fill(0); s.wonder = undefined; s.owner.fill(-1); s.tileCity.fill(-1);
  for (let q = 16; q <= 26; q++) for (let r = 10; r <= 16; r++) s.terrain[tileIndex({ q, r }, s.width, s.height)] = 'Plains';
  for (const p of s.players) p.explored.fill(1);
  for (const relation of s.diplomacy!.relations) relation.state = 'War';
  const far = spawnUnit(s, 0, 'Spearman', { q: 18, r: 13 }, false);
  const near = spawnUnit(s, 0, 'Spearman', { q: 21, r: 12 }, false);
  spawnUnit(s, 1, 'Spearman', { q: 22, r: 13 }, false);
  refreshVision(s);
  return { fixture: s, far: far.id, near: near.id, target: { q: 22, r: 13 } };
}
