import { expect, it } from 'vitest';
import type { Faction, PlayerView, UnitKind, UnitView } from '../types';
import { mapFactionColor } from './style';
import { isRigid, RAIDER_COLOR, unitPiece } from './unitModel';

const seat = (id: number, faction: Faction) => ({ id, faction, team: id });
const seats = (...players: ReturnType<typeof seat>[]) =>
  ({ me: 0, team: 0, players, diplomacy: { met: players.map((p) => p.id), relations: [], proposals: [] } }) as unknown as PlayerView;
const unit = (kind: UnitKind, owner: number) => ({ id: 7, kind, owner, military: kind !== 'Settler' }) as UnitView;

it('sends each unit with its people and their map colour, from this view alone', () => {
  const view = seats(seat(0, 'India'), seat(1, 'Rome'));
  const sent = (owner: number) => {
    const { color, ...rest } = unitPiece(view, unit('Artillery', owner));
    return { ...rest, color: '#' + color.slice(0, 3).map((n) => n.toString(16).padStart(2, '0')).join('') };
  };
  expect([0, 1].map(sent)).toEqual((['India', 'Rome'] as const).map((faction) => ({ id: 7, kind: 'Artillery', faction, color: mapFactionColor(faction).toLowerCase() })));
});

it('names the siege gear the 2D map draws, and none for a unit without Siege', () => {
  const view = { ...seats(seat(0, 'India'), seat(1, 'Rome')), research: { known: ['Mathematics'] } } as unknown as PlayerView;
  expect(unitPiece(view, { ...unit('Archer', 0), siege: true }).gear).toBe('catapult');
  expect(unitPiece(view, { ...unit('Spearman', 1), siege: true }).gear).toBe('ladders');
  expect(unitPiece(view, unit('Archer', 0))).not.toHaveProperty('gear');
});

it('gives raiders their own colour and no people', () => {
  expect(unitPiece(seats(seat(0, 'India')), unit('Spearman', 255))).toEqual({ id: 7, kind: 'Spearman', faction: null, color: RAIDER_COLOR, raider: true });
});

it('knows what rolls or is carried from what walks', () => {
  expect((['Artillery', 'Spearman', 'Knight', 'Settler'] as const).map((k) => isRigid(k, 'Rome'))).toEqual([true, false, false, false]);
});

it('sends wounded unit health clamped to 0..100 and omits it at full health', () => {
  const view = seats(seat(0, 'Rome'));
  expect(unitPiece(view, { ...unit('Spearman', 0), hp: 100 })).not.toHaveProperty('hp');
  expect(unitPiece(view, { ...unit('Spearman', 0), hp: 60 }).hp).toBe(60);
  expect(unitPiece(view, { ...unit('Spearman', 0), hp: 0 }).hp).toBe(0);
  expect(unitPiece(view, { ...unit('Spearman', 0), hp: -10 }).hp).toBe(0);
  expect(unitPiece(view, { ...unit('Spearman', 0), hp: 140 })).not.toHaveProperty('hp');
});
