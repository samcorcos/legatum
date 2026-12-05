import { expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { distance, neighbors } from '../hex';
import type { Hex } from '../types';
import { reachesThisTurn } from './battlePreview';

it('counts a queued charge in the whole fight only when it reaches the target this turn', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(unit.pos)[0];
  // Next to the target with moves left: it strikes this turn.
  expect(reachesThisTurn(view, unit.id, target, [])).toBe(true);
  // Out of moves: it waits for next turn.
  unit.moves_left = 0;
  expect(reachesThisTurn(view, unit.id, target, [])).toBe(false);
  unit.moves_left = unit.max_moves;
  // Far beyond its moves: it arrives on a later turn.
  const far: Hex = { q: unit.pos.q + 4 * unit.max_moves + 4, r: unit.pos.r };
  expect(distance(unit.pos, far)).toBeGreaterThan(unit.max_moves + 1);
  expect(reachesThisTurn(view, unit.id, far, [])).toBe(false);
});
