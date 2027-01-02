// #2099: the battle preview appears on the turn War is declared.
// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { useBattlePreview, type BattlePreview } from './battlePreview';
import type { BattleForecast, Order, PlayerView, UnitView } from '../types';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const unit = (id: number, owner: number, q: number): UnitView =>
  ({ id, owner, kind: 'Spearman', pos: { q, r: 3 }, hp: 100, military: true, ranged: 0, range: 0, moves_left: 2, max_moves: 2 }) as unknown as UnitView;

function view(): PlayerView {
  return {
    me: 0, team: 0, turn: 4, width: 7, height: 7,
    players: [{ id: 0, team: 0 }, { id: 1, team: 1 }],
    units: [unit(1, 0, 2), unit(2, 1, 3)], cities: [],
    tiles: Array.from({ length: 49 }, () => ({ explored: true, visible: true, terrain: 'Grassland', owner: null })),
    diplomacy: { legacy: false, queued: [], proposals: [], superseded: [], peace_cooldowns: [],
      actions: [{ order: { type: 'DeclareWar', against: 1, breach: false }, effective_turn: 4, cost: 0, blocked_reason: null }],
      relations: [{ a: 0, b: 1, state: 'Peace', effective_turn: 1, guarantee_until: 0, version: 0, war_id: null, declarers: [] }] },
  } as unknown as PlayerView;
}

const fake = { attacker_hp: 100, defender_hp: 100, expected_damage_to_defender: 30 } as BattleForecast;

function preview(v: PlayerView, orders: Order[], f = fake, errors?: { index: number }[]) {
  const forecast = vi.fn(() => f);
  let out: BattlePreview | null = null;
  function Probe() {
    out = useBattlePreview({ forecast, assault: () => null, combinedForecast: () => null }, v, v.units[0], v.units[1].pos, 'normal', orders, 0, errors);
    return null;
  }
  const root = createRoot(document.createElement('div'));
  act(() => root.render(<Probe />));
  act(() => root.unmount());
  return { forecast, out: out! as BattlePreview };
}

it('shows no battle preview at Peace', () => {
  const { forecast, out } = preview(view(), []);
  expect(out.forecast).toBeNull();
  expect(forecast).not.toHaveBeenCalled();
});

it('shows the battle preview once War is declared this turn, and the card reads the projected War', () => {
  const v = view();
  const { forecast, out } = preview(v, [{ type: 'DeclareWar', against: 1, breach: false }]);
  expect(out.forecast).toBe(fake);
  expect(forecast).toHaveBeenCalledWith(0, 1, v.units[1].pos, 'Melee', undefined, [1]);
  expect(out.attackView?.diplomacy.relations[0].state).toBe('War');
  expect(v.diplomacy.relations[0].state).toBe('Peace');
});

it('the map card counts your other shots at an empty fallen city, but not a refused one (#4380)', () => {
  const v = view();
  const orders: Order[] = [{ type: 'DeclareWar', against: 1, breach: false }, { type: 'RangedAttack', unit: 9, target: v.units[1].pos }];
  const kills = { ...fake, ranged: true, bombard: { population: 2, population_lost: 1 } } as BattleForecast;
  expect(preview(v, orders, kills).out.forecast?.bombard?.population_lost).toBe(0);
  expect(preview(v, orders, kills, [{ index: 1 }]).out.forecast?.bombard?.population_lost).toBe(1);
});
