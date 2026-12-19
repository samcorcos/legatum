import { describe, expect, it } from 'vitest';
import { forecastHeadline, forecastModel, forecastStrip, killHeals, targetTag } from './forecastModel';
import { addCity, addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, CityAssaultForecast, PlayerView, UnitKind, UnitView } from './types';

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
    expect(forecastHeadline({ ...city, win: 100, sacked: true }).title).toBe('You will sack Lugano');
    expect(forecastHeadline(city).title).toBe('Lugano holds this turn');
    expect(forecastHeadline({ ...city, youLose: 50, theyLose: 20 }).detail).toBe('You take more damage: you lose 50 health, Lugano 20.');
    expect(forecastHeadline({ ...base, ranged: true, youLose: 0, theyLose: 31 }).detail).toBe('You deal more damage: the Spearman loses 31 health, you none.');
  });

  it('at a city on 0 health the damage line names the garrison that takes the hit, never the city (#2167)', () => {
    const fallen = { ...base, cityName: 'Thessalonica', defName: 'Spearman', winLabel: 'capture the city', garrisonHit: true };
    expect(forecastHeadline({ ...fallen, youLose: 28, theyLose: 32 })).toMatchObject({ title: 'Thessalonica holds this turn', detail: "You deal more damage: Thessalonica's Spearman garrison loses 32 health, you 28." });
    expect(forecastHeadline({ ...fallen, youLose: 40, theyLose: 12 }).detail).toBe("You take more damage: you lose 40 health, Thessalonica's Spearman garrison 12.");
    expect(forecastHeadline({ ...fallen, loss: 100, youLose: 60, theyLose: 12 }).detail).toBe("Thessalonica's Spearman garrison loses only 12 health.");
    expect(forecastHeadline({ ...fallen, win: 100, youLose: 10, theyLose: 30 }).title).toBe('You will capture Thessalonica');
    // Occupied capture with little city HP left: no red "You take more damage" mixed signal (#2159).
    expect(forecastHeadline({ ...base, winLabel: 'capture the city', cityName: 'Vestige', defName: 'Vestige', win: 100, youLose: 16, theyLose: 1 }))
      .toMatchObject({ kind: 'win', tone: 'good', tradeTone: 'even', title: 'You will capture Vestige', detail: 'Your Spearman loses 16 health.' });
    expect(forecastHeadline({ ...base, winLabel: 'capture the city', cityName: 'Vestige', defName: 'Vestige', win: 100, youLose: 0, theyLose: 1 }))
      .toMatchObject({ kind: 'win', tone: 'good', tradeTone: 'good', title: 'You will capture Vestige', detail: 'Your Spearman takes no damage.' });
  });
});

describe('forecastHeadline: Sparta kill heal in the same words for both sides (#2113 review)', () => {
  it('a healed side never reads as taking more damage, and a partial heal names its figure', () => {
    const own = forecastHeadline({ ...base, win: 100, youLose: 20, theyLose: 15, attackerHealsTo: 100 });
    expect(own).toMatchObject({ kind: 'win', tradeTone: 'good', title: 'You will destroy the Spearman' });
    expect(own.detail).toBe('Your Spearman loses 20 health, then heals to full for the kill.');
    expect(forecastHeadline({ ...base, win: 100, youLose: 20, theyLose: 15, attackerHealsTo: 80 }).detail)
      .toBe('Your Spearman loses 20 health, then heals back to 80.');
    const victim = forecastHeadline({ ...base, loss: 100, youLose: 30, theyLose: 21, defenderHealsTo: 100 });
    expect(victim.detail).toBe('The Spearman loses 21 health, then heals to full for the kill.');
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

describe('the phone: target tags and the forecast strip read the same model as the desktop card (issue 2112)', () => {
  const fight = (over: Partial<BattleForecast> = {}): BattleForecast => ({
    attacker_strength: { total: 48, parts: [] }, defender_strength: { total: 30, parts: [] }, win_chance: 0, loss_chance: 0,
    expected_damage_to_attacker: 0, expected_damage_to_defender: 38, attacker_hp: 100, defender_hp: 100, ranged: true, ...over,
  });

  it('tags a hit with its damage, a kill in ink with ✕, a lost fight in red, and a stopped strike', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Spearman', { q: 8, r: 5 });
    const m = (f: BattleForecast) => forecastModel(f, true, v, archer, foe.pos, []);
    expect(targetTag(fight(), m(fight()))).toEqual({ text: '−38', tone: 'hit' });
    const kill = fight({ win_chance: 100, expected_damage_to_defender: 44 });
    expect(targetTag(kill, m(kill))).toEqual({ text: '−44 ✕', tone: 'kill' });
    const lost = fight({ ranged: false, loss_chance: 100, expected_damage_to_attacker: 100, expected_damage_to_defender: 12 });
    expect(targetTag(lost, forecastModel(lost, false, v, archer, foe.pos, []))).toEqual({ text: '−12', tone: 'loss' });
    // A Spartan melee defender that kills your unit heals after the fight: the tag shows the heal too (#2184).
    const spartaView = await arenaView('Mongols');
    spartaView.players.find((p) => p.id === 2)!.faction = 'Sparta';
    const spear = addUnit(spartaView, 0, 'Spearman', { q: 6, r: 5 }, { hp: 30 });
    const hoplite = addUnit(spartaView, 2, 'Spearman', { q: 7, r: 5 }, { hp: 85 });
    const spartaLoss = fight({ ranged: false, attacker_hp: 30, defender_hp: 85, loss_chance: 100, expected_damage_to_attacker: 35, expected_damage_to_defender: 35 });
    expect(targetTag(spartaLoss, forecastModel(spartaLoss, false, spartaView, spear, hoplite.pos, []))).toEqual({ text: '−35 → 100', tone: 'loss' });
    const met = fight({ air_defence: { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance: 0 } });
    // A strike the plane survives is stopped, not lost: no ▼.
    expect(targetTag(met, m(met))).toEqual({ text: 'Stopped', tone: 'stopped' });
    const downed = fight({ loss_chance: 100, air_defence: { interceptor_strength: 90, striker_strength: 40, expected_damage_to_attacker: 100, loss_chance: 100 } });
    expect(targetTag(downed, m(downed))).toEqual({ text: 'Stopped', tone: 'loss' });
    // Both destroyed: the kill and the loss, drawn as ▼ −44 ✕.
    const both = fight({ ranged: false, win_chance: 100, loss_chance: 100, expected_damage_to_attacker: 100, expected_damage_to_defender: 44 });
    expect(targetTag(both, forecastModel(both, false, v, archer, foe.pos, []))).toEqual({ text: '−44 ✕', tone: 'loss' });
    // Rules 141: an empty camp, or a city's last population, is destroyed.
    expect(targetTag(fight({ bombard: { population: 0, population_lost: 0, destroys: false, camp: true } }), null)).toEqual({ text: '✕', tone: 'kill' });
  });

  it('tags a walled city by its Walls while the hit does not reach its health', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 });
    const f = fight({ defender_hp: 200, expected_damage_to_defender: 28, walls: { tier: 1, covered: 0, percent: 100, hp: 200, max_hp: 200, expected_damage: 28, break_chance: 0 } });
    expect(targetTag(f, forecastModel(f, true, v, archer, city.pos, []))).toEqual({ text: 'Walls −28', tone: 'hit' });
    // Through the Walls, the tag is the health lost, the number on the strip's health bar.
    const through = fight({ defender_hp: 200, expected_damage_to_defender: 222, walls: { tier: 1, covered: 0, percent: 100, hp: 100, max_hp: 200, expected_damage: 100, break_chance: 100 } });
    expect(targetTag(through, forecastModel(through, true, v, archer, city.pos, []))).toEqual({ text: '−122', tone: 'hit' });
    // Pooled assault on a walled city: the map tag matches the strip's pooled Walls / health scope (#2159).
    const lone = fight({ defender_hp: 200, expected_damage_to_defender: 15, walls: { tier: 1, covered: 0, percent: 100, hp: 100, max_hp: 100, expected_damage: 15, break_chance: 0 } });
    const pooledWallsBreak = { attacks: 3, city_hp: 200, city_hp_after: 200, walls_hp: 100, walls_hp_after: 0, can_capture: false, capture_chance: 0 } as CityAssaultForecast;
    expect(targetTag(lone, forecastModel(lone, true, v, archer, city.pos, [], pooledWallsBreak))).toEqual({ text: 'Walls −100', tone: 'hit' });
    const pooledPastWalls = { attacks: 3, city_hp: 200, city_hp_after: 165, walls_hp: 100, walls_hp_after: 0, can_capture: false, capture_chance: 0 } as CityAssaultForecast;
    expect(targetTag(lone, forecastModel(lone, true, v, archer, city.pos, [], pooledPastWalls))).toEqual({ text: '−35', tone: 'hit' });
  });

  it('the strip gives both health lines, the Walls first at a city, the strengths and one order', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Spearman', { q: 8, r: 5 }, { hp: 41 });
    const kill = fight({ win_chance: 100, expected_damage_to_defender: 44, defender_hp: 41 });
    const s = forecastStrip(kill, forecastModel(kill, true, v, archer, foe.pos, []), { ranged: true });
    expect(s).toMatchObject({ mark: 'win', tone: 'good', verb: 'Ranged Attack', strength: [48, 30] });
    expect(s.you).toMatchObject({ hp: 100, after: 100, lost: false });
    expect(s.them).toMatchObject({ hp: 41, lost: true, walls: null });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    const siege = fight({ defender_hp: 200, expected_damage_to_defender: 38, walls: { tier: 1, covered: 0, percent: 100, hp: 200, max_hp: 200, expected_damage: 38, break_chance: 0 } });
    const c = forecastStrip(siege, forecastModel(siege, true, v, archer, city.pos, []), { ranged: true });
    expect(c.them).toMatchObject({ name: 'Geneva', walls: { hp: 200, after: 162, max: 200 }, lost: false });
    expect(forecastStrip(siege, forecastModel(siege, true, v, archer, city.pos, []), { ranged: true, air: true }).verb).toBe('Strike');
    // A Celtic capture sacks the city (the core sends no sack_gold for an original capital, rules 160).
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const take = fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0, sack_gold: 120 });
    city.occupation_lock = 2;
    v.players.find((p) => p.id === 2)!.cities = 2;
    const capture = { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast;
    const sackModel = forecastModel(take, false, v, spear, city.pos, [], capture);
    const sacked = forecastStrip(take, sackModel, { ranged: false });
    expect(sacked.line).toBe('The city burns: +120 Gold.');
    expect(sacked.title).toBe('You will sack Geneva');
    // A sacked city is gone: no garrison stays, so there is no occupation lock to warn about.
    expect(sackModel.lockWarning).toBeNull();
    // The sack's Gold switched off (rule experiment): the city still burns, for nothing.
    const bare = { ...take, sack_gold: 0 };
    expect(forecastStrip(bare, forecastModel(bare, false, v, spear, city.pos, [], capture), { ranged: false }).line).toBe('The city burns.');
    const held = { ...take, sack_gold: undefined };
    const heldModel = forecastModel(held, false, v, spear, city.pos, [], capture);
    expect(forecastStrip(held, heldModel, { ranged: false })).toMatchObject({ line: null, title: 'You will capture Geneva' });
    expect(heldModel.lockWarning).toMatch(/^Your .+ stays as .+'s garrison until Peace\.$/);
    // A city you founded comes home whole (#2105): with the capture, or "If you take it" while it holds.
    city.founder = 0;
    city.occupation_lock = null as never;
    expect(forecastStrip(held, forecastModel(held, false, v, spear, city.pos, [], capture), { ranged: false }).line).toBe('It keeps its full population (you founded it).');
    const holds = { ...held, win_chance: 0, defender_hp: 100, expected_damage_to_defender: 30 };
    const holding = { ...capture, city_hp: 100, city_hp_after: 70, capture_chance: 0 };
    expect(forecastStrip(holds, forecastModel(holds, false, v, spear, city.pos, [], holding), { ranged: false }).line).toBe('If you take it, Geneva keeps its full population (you founded it).');
    // A shot never takes a city: no homecoming line.
    expect(forecastStrip(siege, forecastModel(siege, true, v, archer, city.pos, []), { ranged: true }).line).toBeNull();
  });

  it('a melee route that lands on a later turn promises no fight, and its order only confirms the move', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Spearman', { q: 9, r: 5 });
    const f = fight({ ranged: false });
    const s = forecastStrip(f, forecastModel(f, false, v, spear, foe.pos, []), { ranged: false, reachTurns: 2 });
    expect(s).toMatchObject({ mark: 'later', verb: 'Confirm', you: null, them: null, strength: null });
    expect(s.line).toContain('next turn');
  });
});
