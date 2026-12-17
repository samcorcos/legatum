import { describe, expect, it } from 'vitest';
import { forecastModel } from './forecastModel';
import { forecastWhy, termIcon } from './forecastWhy';
import { addCity, addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, CityAssaultForecast } from './types';
import { occupationLockShort, occupationLockWarning } from './ui/forecastWarnings';

const fight = (over: Partial<BattleForecast> = {}): BattleForecast => ({
  attacker_strength: { total: 48, parts: [['Archer', 40], ['Hills terrain', 3], ['Wounded', -2], ['Fortified', 7]] },
  defender_strength: { total: 30, parts: [['Spearman', 25], ['Fortified', 5]] }, win_chance: 0, loss_chance: 0,
  expected_damage_to_attacker: 0, expected_damage_to_defender: 38, attacker_hp: 100, defender_hp: 100, ranged: true, ...over,
});

describe("Why? on the phone's forecast strip: every number with its breakdown (issue 2142)", () => {
  it('lists each strength term with an icon and its value, and both sides’ health before and after', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Spearman', { q: 8, r: 5 }, { hp: 60 });
    const f = fight({ defender_hp: 60 });
    const w = forecastWhy(f, forecastModel(f, true, v, archer, foe.pos, []), v, archer, foe.pos, { ranged: true });
    expect(w.strength?.you.total).toBe(48);
    expect(w.strength?.you.terms.map((t) => [t.label, t.value, t.icon])).toEqual([
      ['Archer', 40, 'unit-archer'], ['Hills terrain', 3, 'mark-move'], ['Wounded', -2, 'mark-heal'], ['Fortified', 7, 'fortify']]);
    expect(w.strength?.them.terms[0]).toMatchObject({ label: 'Spearman', base: true, icon: 'unit-spearman' });
    expect(w.health.map((h) => [h.label, h.hp, h.after])).toEqual([['Your Archer', 100, 100], ['Spearman', 60, 22]]);
    expect(w.title).toBe(forecastModel(f, true, v, archer, foe.pos, []).headline.title);
    // A shot is one attack at range: no pursuit or melee rules.
    expect(w.rules.some((r) => r.text.includes('pursues'))).toBe(false);
  });

  it('a city: its Walls before its health, its walls line, and the capture rule', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 });
    const f = fight({ defender_hp: 200, expected_damage_to_defender: 28, defender_strength: { total: 30, parts: [['City', 20], ['Walls', 10]] },
      walls: { tier: 1, covered: 0, percent: 100, hp: 200, max_hp: 200, expected_damage: 28, break_chance: 0 } });
    const w = forecastWhy(f, forecastModel(f, true, v, archer, city.pos, []), v, archer, city.pos, { ranged: true });
    expect(w.health.map((h) => h.label)).toEqual(['Your Archer', 'Geneva Alpine Redoubt', 'Geneva']); // Player 2 is Swiss here: its Walls go by their own name (#2183).
    expect(w.health[1]).toMatchObject({ hp: 200, after: 172 });
    expect(w.strength?.them.terms.map((t) => t.icon)).toEqual(['city', 'ui-siege']);
    expect(w.notes.some((n) => n.key === 'walls')).toBe(true);
    expect(w.rules.length).toBeGreaterThan(0);
  });

  it('a capture says what it scores and that the unit stays as its garrison; the strip says the lock in one line', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.occupation_lock = 2;
    v.players.find((p) => p.id === 2)!.cities = 2;
    const take = fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0 });
    const capture = { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast;
    const m = forecastModel(take, false, v, spear, city.pos, [], capture);
    const w = forecastWhy(take, m, v, spear, city.pos, { ranged: false });
    expect(w.notes.find((n) => n.key === 'lock')).toMatchObject({ tone: 'bad', icon: 'mark-lock', text: occupationLockWarning(v, spear, city) });
    // Only this attack on the city: no whole-fight block; its garrison joins Health and the result sits under it.
    const held = { ...capture, garrison: { unit: 77, owner: 2, kind: 'Archer' as const, hp: 40, hp_after: 0, destroyed_chance: 100 } };
    const g = forecastWhy(take, forecastModel(take, false, v, spear, city.pos, [], held), v, spear, city.pos, { ranged: false });
    expect(g.blocks).toEqual([]);
    expect(g.health.at(-1)).toMatchObject({ label: expect.stringMatching(/ garrison$/), hp: 40, after: null });
    expect(g.result).toEqual({ text: 'Geneva is captured this turn.', tone: 'good' });
    // With another attack on it, the whole fight is its own block.
    const both = forecastWhy(take, forecastModel(take, false, v, spear, city.pos, [], { ...held, attacks: 2 }), v, spear, city.pos, { ranged: false });
    expect(both.blocks.map((b) => b.key)).toEqual(['assault']);
    expect(both.result).toBeNull();
    // Melee: one attack, then orders; based on what you can see.
    expect(w.rules.some((r) => r.key === 'pursuit' && r.text.startsWith('One attack this turn'))).toBe(true);
    expect(occupationLockShort(v, spear, city)).toMatch(/^Your unit stays in Geneva as its garrison until Peace with .+\.$/);
    expect(occupationLockShort(v, spear, { ...city, occupation_lock: null as never })).toBeNull();
  });

  it('a later attack and a bombardment carry no fight numbers', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Spearman', { q: 9, r: 5 });
    const f = fight({ ranged: false });
    const later = forecastWhy(f, forecastModel(f, false, v, spear, foe.pos, []), v, spear, foe.pos, { ranged: false, reachTurns: 2, routeWarning: 'It halts on the way.' });
    expect(later).toMatchObject({ strength: null, health: [] });
    expect(later.detail).toContain('next turn');
    expect(later.notes.map((n) => n.key)).toEqual(['route']);
  });

  it('Sparta’s kill heal: the exact heal on the health rows, else the general rule (#2113)', async () => {
    const v = await arenaView('Sparta');
    const hoplite = addUnit(v, 0, 'Spearman', { q: 8, r: 5 }, { hp: 40 });
    const foe = addUnit(v, 2, 'Spearman', { q: 9, r: 5 }, { hp: 15 });
    const kill = fight({ ranged: false, attacker_hp: 40, defender_hp: 15, win_chance: 100, expected_damage_to_attacker: 20, expected_damage_to_defender: 15,
      attacker_strength: { total: 30, parts: [['Spearman', 30]] }, defender_strength: { total: 20, parts: [['Spearman', 20]] } });
    const w = forecastWhy(kill, forecastModel(kill, false, v, hoplite, foe.pos, []), v, hoplite, foe.pos, { ranged: false });
    expect(w.health[0]).toMatchObject({ label: 'Your Spartan Hoplite', hp: 40, after: 20, healTo: 100 });
    expect(w.notes.some((n) => n.key === 'sparta')).toBe(false);
    // Not a certain kill: no exact figure, the general rule instead (the desktop card's line, word for word).
    const maybe = { ...kill, win_chance: 60 };
    const w2 = forecastWhy(maybe, forecastModel(maybe, false, v, hoplite, foe.pos, []), v, hoplite, foe.pos, { ranged: false });
    expect(w2.health[0].healTo).toBeUndefined();
    expect(w2.notes.find((n) => n.key === 'sparta')?.text).toBe('A kill heals up to 100 health, shared by your melee units that hit the target.');
  });

  it('picks an icon for the core’s own term labels', () => {
    expect(termIcon('River crossing', -5, false, null)).toBe('mark-move');
    expect(termIcon('Experimental wall masonry', 8, false, null)).toBe('ui-siege');
    expect(termIcon('Something new', 2, false, null)).toBe('ui-trend-up');
    expect(termIcon('Something new', -2, false, null)).toBe('ui-trend-down');
    expect(termIcon('City', 20, true, null)).toBe('city');
    expect(termIcon('Level 1: +10%', 6, false, null)).toBe('effect-insight');
    expect(termIcon('Population', 6, false, null)).toBe('title-most-populous');
  });
});
