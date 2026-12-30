import { describe, expect, it } from 'vitest';
import { assaultText, forecastHeadline, forecastModel } from './forecastModel';
import { addCity, addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, CityAssaultForecast } from './types';

const base = { win: 0, loss: 0, winLabel: 'destroy it', unitLabel: 'Spearman', defName: 'Spearman', cityName: null, youLose: 37, theyLose: 23, ranged: false };

describe('forecastHeadline: the outcome in words (user, 2026-11-25)', () => {
  it('says both units survive and who takes more damage, never a bare verdict over 0% / 0%', () => {
    const h = forecastHeadline(base);
    expect(h).toMatchObject({ kind: 'survive', tone: 'even', tradeTone: 'bad', title: 'Both units survive' });
    expect(h.detail).toBe('You take more damage: you lose 37 health; the Spearman loses 23 health.');
    expect(forecastHeadline({ ...base, youLose: 10, theyLose: 30 })).toMatchObject({ tradeTone: 'good', detail: 'You deal more damage: the Spearman loses 30 health; you lose 10 health.' });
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
    expect(forecastHeadline({ ...city, win: 100, sacked: true }).title).toBe('You will sack Lugano');
    expect(forecastHeadline(city).title).toBe('Lugano holds this turn');
    expect(forecastHeadline({ ...city, youLose: 50, theyLose: 20 }).detail).toBe('You take more damage: you lose 50 health; Lugano loses 20 health.');
    expect(forecastHeadline({ ...base, ranged: true, youLose: 0, theyLose: 31 }).detail).toBe('You deal more damage: the Spearman loses 31 health; you lose no health.');
  });

  it('at a city on 0 health the damage line names the garrison that takes the hit, never the city (#2167)', () => {
    const fallen = { ...base, cityName: 'Thessalonica', defName: 'Spearman', winLabel: 'capture the city', garrisonHit: true };
    expect(forecastHeadline({ ...fallen, youLose: 28, theyLose: 32 })).toMatchObject({ title: 'Thessalonica holds this turn', detail: "You deal more damage: Thessalonica's Spearman garrison loses 32 health; you lose 28 health." });
    expect(forecastHeadline({ ...fallen, youLose: 40, theyLose: 12 }).detail).toBe("You take more damage: you lose 40 health; Thessalonica's Spearman garrison loses 12 health.");
    expect(forecastHeadline({ ...fallen, loss: 100, youLose: 60, theyLose: 12 }).detail).toBe("Thessalonica's Spearman garrison loses only 12 health.");
    expect(forecastHeadline({ ...fallen, win: 100, youLose: 10, theyLose: 30 }).title).toBe('You will capture Thessalonica');
    // Occupied capture with little city HP left: no red "You take more damage" mixed signal (#2159).
    expect(forecastHeadline({ ...base, winLabel: 'capture the city', cityName: 'Vestige', defName: 'Vestige', win: 100, youLose: 16, theyLose: 1 }))
      .toMatchObject({ kind: 'win', tone: 'good', tradeTone: 'even', title: 'You will capture Vestige', detail: 'Your Spearman loses 16 health.' });
    expect(forecastHeadline({ ...base, winLabel: 'capture the city', cityName: 'Vestige', defName: 'Vestige', win: 100, youLose: 0, theyLose: 1 }))
      .toMatchObject({ kind: 'win', tone: 'good', tradeTone: 'good', title: 'You will capture Vestige', detail: 'Your Spearman takes no damage.' });
  });
});

describe('the forecast of a capture', () => {
  const fight = (over: Partial<BattleForecast> = {}): BattleForecast => ({
    attacker_strength: { total: 48, parts: [] }, defender_strength: { total: 30, parts: [] }, win_chance: 0, loss_chance: 0,
    expected_damage_to_attacker: 0, expected_damage_to_defender: 38, attacker_hp: 100, defender_hp: 100, ranged: true, ...over,
  });

  it('a Celtic ranged aim says the city is sacked when a queued melee attack takes it (#2131)', async () => {
    const v = await arenaView('Celts');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 });
    city.occupation_lock = 2;
    v.players.find((p) => p.id === 2)!.cities = 2;
    // The shot alone has no reward.
    const shot = fight({ defender_hp: 10, expected_damage_to_defender: 10 });
    const assault = { attacks: 2, city_hp: 10, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast;
    const m = forecastModel(shot, true, v, archer, city.pos, [], assault);
    expect(m.headline.title).toBe('You will sack Geneva');
    expect(assaultText(m, v)!.capture).toBe('Geneva is sacked this turn.');
    expect(m.lockWarning).toBeNull();
    const melee = addUnit(v, 0, 'Spearman', { q: 7, r: 5 });
    const take = fight({ ranged: false, win_chance: 100, sack_gold: 240 });
    const orders = [{ type: 'RangedAttack' as const, unit: archer.id, target: city.pos }];
    expect(forecastModel(take, false, v, melee, city.pos, orders).sackGold).toBeUndefined();
    expect(forecastModel(take, false, v, melee, city.pos, orders, assault).sackGold).toBeUndefined();
    expect(forecastModel(take, false, v, melee, city.pos, []).sackGold).toBe(240);
    const pool = { ...assault, sack_gold: 180 };
    expect(forecastModel(take, false, v, melee, city.pos, orders, pool).sackGold).toBe(180);
    expect(forecastModel(shot, true, v, archer, city.pos, [], pool)).toMatchObject({ sackGold: 180, takenNow: true });
    // An original capital cannot burn.
    city.original_capital = true;
    expect(assaultText(forecastModel(shot, true, v, archer, city.pos, [], assault), v)!.capture).toBe('Geneva is captured this turn.');
  });

  it('a capture that sacks the city warns of no occupation lock; one that keeps it does', async () => {
    const v = await arenaView('Mongols');
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    // A Celtic capture sacks the city (the core sends no sack_gold for an original capital, rules 160).
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const take = fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0, sack_gold: 120 });
    city.occupation_lock = 2;
    v.players.find((p) => p.id === 2)!.cities = 2;
    const capture = { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast;
    const sacked = forecastModel(take, false, v, spear, city.pos, [], { ...capture, sack_gold: 120 });
    expect(sacked).toMatchObject({ sackGold: 120, headline: { title: 'You will sack Geneva' } });
    // A sacked city is gone: no garrison stays, so there is no occupation lock to warn about.
    expect(sacked.lockWarning).toBeNull();
    const held = forecastModel({ ...take, sack_gold: undefined }, false, v, spear, city.pos, [], capture);
    expect(held.headline.title).toBe('You will capture Geneva');
    expect(held.lockWarning).toMatch(/^Your .+ stays as .+'s garrison until Peace\.$/);
  });
});
