import { expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { distance, neighbors, tileIndex } from '../hex';
import type { Hex } from '../types';
import { turnMaxMoves } from '../movePreview';
import { assaultAlongside, combinedAttacksAt, departingFriendlyUnits, reachesThisTurn, stayingFriendlyUnits } from './battlePreview';

it('counts a default withdrawal as a departure, never a charge or a second move', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  const here = view.tiles[tileIndex(unit.pos, view.width, view.height)]!;
  here.owner = view.players.find((p) => p.team !== view.team)!.id;
  const to = neighbors(unit.pos)[0];
  unit.exit_path = [to];
  expect(departingFriendlyUnits(view, [])).toEqual([unit.id]);
  expect(departingFriendlyUnits(view, [], false)).toEqual([]);
  expect(assaultAlongside(view, -1, to, [])).toEqual([]);
  expect(departingFriendlyUnits(view, [{ type: 'MoveUnit', unit: unit.id, to }])).toEqual([unit.id]);
  expect(departingFriendlyUnits(view, [{ type: 'MoveUnit', unit: unit.id, to }], false)).toEqual([unit.id]);
  expect(departingFriendlyUnits(view, [{ type: 'DisbandUnit', unit: unit.id }])).toEqual([]);
  expect(stayingFriendlyUnits(view, [{ type: 'DisbandUnit', unit: unit.id }])).toEqual([unit.id]);
  expect(stayingFriendlyUnits(view, [{ type: 'MoveUnit', unit: unit.id, to }])).toEqual([]);
  unit.exit_path = [];
  expect(departingFriendlyUnits(view, [])).toEqual([]);
  unit.exit_path = [to];
  here.owner = view.me;
  expect(departingFriendlyUnits(view, [])).toEqual([]);
});

it('counts a queued charge in the whole fight only when it reaches the target on the coming turn', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(unit.pos)[0];
  // Next to the target: it strikes on the coming turn.
  expect(reachesThisTurn(view, unit.id, target, [])).toBe(true);
  // `moves_left == 0` is what remained after *last* turn's resolution; `reset_turn` refreshes it.
  unit.moves_left = 0;
  expect(reachesThisTurn(view, unit.id, target, [])).toBe(true);
  expect(departingFriendlyUnits(view, [{ type: 'MoveUnit', unit: unit.id, to: target }])).toEqual([unit.id]);
  // Zero max_moves cannot move.
  const origMax = unit.max_moves;
  unit.max_moves = 0;
  expect(reachesThisTurn(view, unit.id, target, [])).toBe(false);
  unit.max_moves = origMax;
  // Far beyond its moves: it arrives on a later turn.
  const far: Hex = { q: unit.pos.q + 4 * unit.max_moves + 4, r: unit.pos.r };
  expect(distance(unit.pos, far)).toBeGreaterThan(unit.max_moves + 1);
  expect(reachesThisTurn(view, unit.id, far, [])).toBe(false);
});

it('follows a confirmed route\'s stored waypoints using the coming turn\'s full moves', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.military && u.max_moves >= 2)!;
  expect(unit).toBeTruthy();
  const order = (path: Hex[]) => [{ type: 'MoveUnitPath' as const, unit: unit.id, to: path[path.length - 1], path }];
  // A two-step route the unit covers this turn with full moves, even if it spent all moves last turn.
  unit.moves_left = 0;
  const route = neighbors(unit.pos).flatMap((a) => neighbors(a).filter((t) => distance(unit.pos, t) === 2).map((t) => [a, t]))
    .find((p) => reachesThisTurn(view, unit.id, p[1], order(p)));
  expect(route).toBeTruthy();
  const [, target] = route!;
  // With max_moves reduced to 1 (no road bonus), the second step waits for next turn.
  const origMax = unit.max_moves;
  unit.max_moves = 1;
  expect(reachesThisTurn(view, unit.id, target, order(route!))).toBe(false);
  unit.max_moves = origMax;
  // The same target two tiles away, but the stored waypoints go the long way round: it arrives later.
  const away = { q: unit.pos.q - (target.q - unit.pos.q), r: unit.pos.r - (target.r - unit.pos.r) };
  const detour: Hex[] = [...Array.from({ length: unit.max_moves + 1 }, () => away), target];
  expect(reachesThisTurn(view, unit.id, target, order(detour))).toBe(false);
});

it('adds a movement perk queued this turn to the moves the route preview plans with (#1551 review)', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const unit = { ...view.units.find((u) => u.owner === view.me && u.military)!, promotion_choices: ['Raider', 'Shock'] as ['Raider', 'Shock'] };
  expect(turnMaxMoves(unit, [])).toBe(unit.max_moves);
  expect(turnMaxMoves(unit, [{ type: 'PromoteUnit', unit: unit.id, perk: 'Raider' }])).toBe(unit.max_moves + 1);
  // A perk the unit cannot take this turn, or a perk queued for another unit, adds nothing.
  expect(turnMaxMoves(unit, [{ type: 'PromoteUnit', unit: unit.id, perk: 'Vanguard' }])).toBe(unit.max_moves);
  expect(turnMaxMoves(unit, [{ type: 'PromoteUnit', unit: unit.id + 1, perk: 'Raider' }])).toBe(unit.max_moves);
});

it('pools the air strikes and shots queued on a city with the attack (#2106)', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  const target: Hex = { q: unit.pos.q + 5, r: unit.pos.r };
  const elsewhere: Hex = { q: unit.pos.q - 5, r: unit.pos.r };
  expect(assaultAlongside(view, unit.id, target, [
    { type: 'AirStrike', plane: 900, target },
    { type: 'AirStrike', plane: 901, target: elsewhere },
    { type: 'RangedAttack', unit: 902, target },
    { type: 'RangedAttack', unit: unit.id, target },
  ])).toEqual([{ unit: 900, mode: 'Ranged' }, { unit: 902, mode: 'Ranged' }, { unit: unit.id, mode: 'Ranged' }]);
  // Only accepted orders are pooled: a refused strike or shot (`errors[seat]`) does not fight.
  expect(assaultAlongside(view, unit.id, target, [
    { type: 'AirStrike', plane: 900, target },
    { type: 'RangedAttack', unit: 902, target },
  ], [{ index: 0 }])).toEqual([{ unit: 902, mode: 'Ranged' }]);
});

it('preserves stop_on_block on queued MoveUnitPath attacks in combinedAttacksAt', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.military && u.max_moves >= 2)!;
  const route = neighbors(unit.pos)
    .flatMap((a) => neighbors(a).filter((t) => distance(unit.pos, t) === 2).map((t) => [a, t]))
    .find((p) => reachesThisTurn(view, unit.id, p[1], [{ type: 'MoveUnitPath', unit: unit.id, to: p[1], path: p }]))!;
  const target = route[1];
  expect(combinedAttacksAt(view, target, [
    { type: 'MoveUnitPath', unit: unit.id, to: target, path: route, stop_on_block: true },
  ])).toEqual([{ unit: unit.id, kind: 'Melee', path: route, stop_on_block: true }]);
  expect(combinedAttacksAt(view, target, [
    { type: 'MoveUnitPath', unit: unit.id, to: target, path: route, stop_on_block: false },
  ])).toEqual([{ unit: unit.id, kind: 'Melee', path: route }]);
  expect(combinedAttacksAt(view, target, [
    { type: 'MoveUnitPath', unit: unit.id, to: target, path: route, stop_on_block: true },
  ], { unit: unit.id, kind: 'Melee' })).toEqual([{ unit: unit.id, kind: 'Melee', path: route, stop_on_block: true }]);
});
