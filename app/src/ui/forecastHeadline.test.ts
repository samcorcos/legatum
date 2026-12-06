import { describe, expect, it } from 'vitest';
import { forecastHeadline, killHeals } from './ForecastCard';
import type { PlayerView, UnitKind, UnitView } from '../types';

const base = { win: 0, loss: 0, winLabel: 'destroy it', unitLabel: 'Spearman', defName: 'Spearman', cityName: null, youLose: 37, theyLose: 23, ranged: false };

describe('forecastHeadline: the outcome in words (user, 2026-11-25)', () => {
  it('says both units survive and who takes more damage, never a bare verdict over 0% / 0%', () => {
    const h = forecastHeadline(base);
    expect(h).toMatchObject({ kind: 'survive', tone: 'even', tradeTone: 'bad', title: 'Both units survive' });
    expect(h.detail).toBe('You take more damage: you lose 37 health, the Spearman 23.');
    expect(forecastHeadline({ ...base, youLose: 10, theyLose: 30 })).toMatchObject({ tradeTone: 'good', detail: 'You deal more damage: the Spearman loses 30 health, you 10.' });
    expect(forecastHeadline({ ...base, youLose: 20, theyLose: 20 }).detail).toBe('An even trade: you each lose 20 health.');
  });

  it('combat is exact (rules 103): the headline says what will happen', () => {
    expect(forecastHeadline({ ...base, win: 100 }).title).toBe('You will destroy the Spearman');
    expect(forecastHeadline({ ...base, loss: 100, youLose: 99, theyLose: 6 })).toMatchObject({ kind: 'loss', tone: 'bad', title: 'Your Spearman will be destroyed', detail: 'The Spearman loses only 6 health.' });
    // Both destroyed: said plainly, and nothing advances.
    expect(forecastHeadline({ ...base, win: 100, loss: 100 })).toMatchObject({ kind: 'loss', tone: 'bad', title: 'Both units will be destroyed',
      detail: 'Your Spearman destroys the Spearman, and its counterattack destroys your Spearman.' });
    // A visible Air Defence stops an air strike: nothing lands.
    expect(forecastHeadline({ ...base, win: 100, youLose: 12, theyLose: 0, intercepted: true })).toMatchObject({ kind: 'survive', title: 'Air Defence stops the strike',
      detail: 'Your Spearman loses 12 health; the Spearman takes no damage.' });
  });

  it('names the city when the attack is on one, and a shot that takes no damage says so', () => {
    const city = { ...base, cityName: 'Lugano', defName: 'Lugano', winLabel: 'capture the city' };
    expect(forecastHeadline({ ...city, win: 100 }).title).toBe('You will capture Lugano');
    expect(forecastHeadline(city).title).toBe('Lugano holds this turn');
    expect(forecastHeadline({ ...city, youLose: 50, theyLose: 20 }).detail).toBe('You take more damage: you lose 50 health, Lugano 20.');
    expect(forecastHeadline({ ...base, ranged: true, youLose: 0, theyLose: 31 }).detail).toBe('You deal more damage: the Spearman loses 31 health, you none.');
  });
});

describe('killHeals: Spartan kill-heal forecast predicate (#495)', () => {
  const unitOf = (kind: UnitKind): UnitView => ({ id: 1, owner: 0, kind, pos: { q: 0, r: 0 }, hp: 100, moves_left: 2, max_moves: 2, military: true } as UnitView);
  const viewOf = (faction: 'Sparta' | 'India', disabled?: string[]): PlayerView => ({
    players: [{ id: 0, faction }],
    rule_experiments: disabled ? { faction_rules_off: disabled } : undefined,
  } as unknown as PlayerView);
  const militaryTarget = { defUnit: { military: true }, city: undefined } as Parameters<typeof killHeals>[2];
  const healthyCity = { defUnit: { military: true }, city: { hp: 50 } } as Parameters<typeof killHeals>[2];

  it('is true only for Spartan Melee infantry against military targets', () => {
    for (const kind of ['Spearman', 'Phalangite', 'Pikeman', 'Rifleman', 'Infantry'] as const) {
      expect(killHeals(viewOf('Sparta'), unitOf(kind), militaryTarget), kind).toBe(true);
      expect(killHeals(viewOf('Sparta'), unitOf(kind), healthyCity), `${kind} vs city`).toBe(false);
      expect(killHeals(viewOf('India'), unitOf(kind), militaryTarget), `India ${kind}`).toBe(false);
    }
  });

  it('is false for non-Melee units (Archer, Horseman, Tank) and when sparta_kill_heal is ablated', () => {
    for (const kind of ['Archer', 'Horseman', 'Knight', 'Tank', 'Artillery', 'Scout'] as const) {
      expect(killHeals(viewOf('Sparta'), unitOf(kind), militaryTarget), kind).toBe(false);
    }
    expect(killHeals(viewOf('Sparta', ['sparta_kill_heal']), unitOf('Spearman'), militaryTarget)).toBe(false);
  });
});
