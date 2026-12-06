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

it('follows a confirmed route\'s stored waypoints and the moves the unit has left', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.military && u.max_moves >= 2)!;
  expect(unit).toBeTruthy();
  const order = (path: Hex[]) => [{ type: 'MoveUnitPath' as const, unit: unit.id, to: path[path.length - 1], path }];
  // A two-step route the unit covers this turn with full moves.
  const route = neighbors(unit.pos).flatMap((a) => neighbors(a).filter((t) => distance(unit.pos, t) === 2).map((t) => [a, t]))
    .find((p) => reachesThisTurn(view, unit.id, p[1], order(p)));
  expect(route).toBeTruthy();
  const [, target] = route!;
  // With one move left, the second step waits for next turn.
  unit.moves_left = 1;
  expect(reachesThisTurn(view, unit.id, target, order(route!))).toBe(false);
  unit.moves_left = unit.max_moves;
  // The same target two tiles away, but the stored waypoints go the long way round: it arrives later.
  const away = { q: unit.pos.q - (target.q - unit.pos.q), r: unit.pos.r - (target.r - unit.pos.r) };
  const detour: Hex[] = [...Array.from({ length: unit.max_moves + 1 }, () => away), target];
  expect(reachesThisTurn(view, unit.id, target, order(detour))).toBe(false);
});
