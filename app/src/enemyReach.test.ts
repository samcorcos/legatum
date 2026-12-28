import { expect, it } from 'vitest';
import { enemyReach } from './enemyReach';
import { tileIndex } from './hex';
import type { PlayerView } from './types';

function makeView(enemyTerrain: 'Plains' | 'Coast'): PlayerView {
  const width = 10;
  const height = 6;
  const startIdx = tileIndex({ q: 2, r: 2 }, width, height);
  const tiles = Array.from({ length: width * height }, (_, i) => ({
    terrain: (i === startIdx ? enemyTerrain : 'Plains') as 'Plains' | 'Coast',
    explored: true,
    visible: true,
    owner: null,
    road: 0,
  }));
  return {
    me: 0,
    team: 0,
    width,
    height,
    tiles,
    players: [
      { id: 0, team: 0, faction: 'Switzerland', alive: true },
      { id: 1, team: 1, faction: 'Rome', alive: true },
    ],
    diplomacy: { relations: [{ a: 0, b: 1, state: 'War' }] },
    units: [
      {
        id: 1,
        owner: 1,
        kind: 'Spearman',
        pos: { q: 2, r: 2 },
        hp: 100,
        max_moves: 2,
        moves_left: 2,
        military: true,
        ranged: 0,
        range: 0,
      },
    ],
    cities: [],
    research: { known: [] },
  } as unknown as PlayerView;
}

it('counts the +1 Coast turn-start move in enemyReach for visibly embarked enemies', () => {
  // Enemy Spearman (max_moves 2) at (2, 2); target at (5, 2) is distance 3 away (2 steps + strike on round 3).
  const target = { q: 5, r: 2 };

  // On land: 2 moves -> cannot strike on round 3.
  const landReach = enemyReach(makeView('Plains'));
  expect(landReach.threatened(target, 2, true)).toBe(false);

  // Embarked on Coast: 2 + 1 = 3 moves -> takes 2 steps and strikes on round 3.
  const coastReach = enemyReach(makeView('Coast'));
  expect(coastReach.threatened(target, 2, true)).toBe(true);
});

it('projects an attack across a mountain road only for a Swiss enemy', () => {
  const view = makeView('Plains');
  const peak = view.tiles[tileIndex({ q: 3, r: 2 }, view.width, view.height)];
  peak.terrain = 'Mountains';
  peak.road = 1;
  const target = { q: 4, r: 2 };
  expect(enemyReach(view).threatened(target, 1, true)).toBe(false);
  expect(enemyReach(view).threatened({ q: 3, r: 2 }, 1, true, true)).toBe(true);
  expect(enemyReach(view).threatened({ q: 3, r: 2 }, 1, true, false)).toBe(false);
  view.players[1].faction = 'Switzerland';
  expect(enemyReach(view).threatened({ q: 3, r: 2 }, 1, true, false)).toBe(true);
  expect(enemyReach(view).threatened(target, 1, true)).toBe(true);
});
