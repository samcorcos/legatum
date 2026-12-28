import { describe, expect, it } from 'vitest';
import { tileIndex } from './hex';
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
  it('explains a peak attack without predicting an advance after a kill', async () => {
    const v = await arenaView('Germany');
    const me = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const target = addUnit(v, 2, 'Archer', { q: 7, r: 5 }, { hp: 1 }).pos;
    v.tiles[tileIndex(target, v.width, v.height)].terrain = 'Mountains';
    const f = fight({ ranged: false, win_chance: 100, defender_hp: 1 });
    const m = forecastModel(f, false, v, me, target, []);
    expect(m.aftermath).toBeNull();
    expect(forecastWhy(f, m, v, me, target, { ranged: false }).notes.find((n) => n.key === 'peak')?.text).toContain('stays beside the Mountain');
  });

  it('warns a Swiss winner about melee retaliation from below the peak', async () => {
    const v = await arenaView('Switzerland');
    const me = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    v.players.find((p) => p.id === 2)!.faction = 'Switzerland';
    v.players.find((p) => p.id === 3)!.faction = 'Germany';
    const target = addUnit(v, 2, 'Archer', { q: 7, r: 5 }, { hp: 1 }).pos;
    v.tiles[tileIndex(target, v.width, v.height)].terrain = 'Mountains';
    addUnit(v, 3, 'Spearman', { q: 8, r: 5 });
    const f = fight({ ranged: false, win_chance: 100, defender_hp: 1 });
    const m = forecastModel(f, false, v, me, target, []);
    expect(m.aftermath?.tile).toEqual(target);
    expect(m.aftermath?.sources).toMatchObject([{ phase: 'melee' }]);
  });

  it('checks exposure on the last approach tile when a charge cannot advance onto the peak', async () => {
    const v = await arenaView('Germany');
    const me = addUnit(v, 0, 'Horseman', { q: 5, r: 5 });
    const target = addUnit(v, 2, 'Archer', { q: 7, r: 5 }, { hp: 1 }).pos;
    v.tiles[tileIndex(target, v.width, v.height)].terrain = 'Mountains';
    v.tiles[tileIndex(target, v.width, v.height)].road = 64;
    const landing = { q: 6, r: 6 };
    const path = [{ q: 5, r: 6 }, landing, target];
    addCity(v, 2, 'Nara', { q: 6, r: 8 });
    const f = fight({ ranged: false, win_chance: 100, defender_hp: 1 });
    const m = forecastModel(f, false, v, me, target, [{ type: 'MoveUnitPath', unit: me.id, to: target, path }]);
    expect(m.aftermath?.tile).toEqual(landing);
    expect(m.aftermath?.line).toContain("Nara's walls");
    expect(m.aftermath?.line).toContain('stays beside the Mountain');
  });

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

  it('a city: its Walls take the hit, so its own health has no row; its walls line, and the capture rule', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 });
    const f = fight({ defender_hp: 200, expected_damage_to_defender: 28, defender_strength: { total: 30, parts: [['City', 20], ['Walls', 10]] },
      walls: { tier: 1, covered: 0, percent: 100, hp: 200, max_hp: 200, expected_damage: 28, break_chance: 0 } });
    const w = forecastWhy(f, forecastModel(f, true, v, archer, city.pos, []), v, archer, city.pos, { ranged: true });
    expect(w.health.map((h) => h.label)).toEqual(['Your Archer', "Geneva's Alpine Redoubt"]); // Player 2 is Swiss here: its Walls go by their own name (#2183).
    // Marked as Walls, so the sheet draws the Walls icon whatever the people call them (#2696).
    expect(w.health.map((h) => !!h.walls)).toEqual([false, true]);
    expect(w.health[1]).toMatchObject({ hp: 200, after: 172 });
    expect(w.strength?.them.terms.map((t) => t.icon)).toEqual(['city', 'ui-siege']);
    expect(w.notes.some((n) => n.key === 'walls')).toBe(true);
    expect(w.rules.length).toBeGreaterThan(0);
  });

  it('explains a Celtic sack and omits healing only when the city certainly falls', async () => {
    const v = await arenaView('Celts');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 }, false);
    city.hp = 10;
    const shot = fight({ defender_hp: 10, expected_damage_to_defender: 10 });
    const why = (chance: number) => {
      const assault = { attacks: 2, city_hp: 10, city_hp_after: 0, can_capture: true, capture_chance: chance } as CityAssaultForecast;
      return forecastWhy(shot, forecastModel(shot, true, v, archer, city.pos, [], assault), v, archer, city.pos, { ranged: true });
    };
    expect(why(100).notes.some((n) => n.key === 'city-heal')).toBe(false);
    expect(why(99).notes.some((n) => n.key === 'city-heal')).toBe(true);
    expect(why(100).rules.find((r) => r.key === 'capture')?.text).toContain('sack this city');
    city.original_capital = true;
    expect(why(100).rules.find((r) => r.key === 'capture')?.text).toContain("can't capture");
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
    expect(w.rules.some((r) => r.key === 'pursuit' && r.text.startsWith('Your Spearman attacks once'))).toBe(true);
    expect(occupationLockShort(v, spear, city)).toMatch(/^Your unit stays in Geneva as its garrison until Peace with .+\.$/);
    expect(occupationLockShort(v, spear, { ...city, occupation_lock: null as never })).toBeNull();
    // The people take "the", and an empire you haven't met isn't named (#2805).
    const lockedBy = v.players.find((p) => p.id === 2)!;
    lockedBy.faction = 'Mongols';
    v.diplomacy.met = [lockedBy.team];
    expect(occupationLockShort(v, spear, city)).toMatch(/ until Peace with the Mongols( · .+)?\.$/);
    v.diplomacy.met = [];
    v.diplomacy.relations = [];
    expect(occupationLockShort(v, spear, city)).toMatch(/ until Peace with an unknown empire\.$/);
  });

  it("a fallen city's garrison: one row with every queued attack in it, and none in the whole-fight block (#2682)", async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.hp = 0;
    const foe = addUnit(v, 2, 'Archer', city.pos);
    const f = fight({ ranged: false, expected_damage_to_defender: 27, defender_hp: 100 });
    const pooled = { attacks: 2, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 0, reply: 10,
      garrison: { unit: foe.id, owner: 2, kind: 'Archer' as const, hp: 100, hp_after: 46, destroyed_chance: 0 } } as CityAssaultForecast;
    const why = (a: CityAssaultForecast) => { const m = forecastModel(f, false, v, spear, city.pos, [], a); return forecastWhy(f, m, v, spear, city.pos, { ranged: false }); };
    const both = why(pooled);
    expect(both.health.map((h) => [h.label, h.hp, h.after])).toEqual([['Your Spearman', 100, 100], ['Archer garrison', 100, 46]]);
    expect(both.detail).toContain("Your attacks take 54 health from Geneva's Archer garrison.");
    expect(both.blocks.map((b) => [b.key, b.rows])).toEqual([['assault', []]]);
    expect(both.blocks[0].result).toContain('Archer garrison survives with 46 health');
    // Alone on it, the garrison is still one row.
    const alone = why({ ...pooled, attacks: 1, garrison: { ...pooled.garrison!, hp_after: 73 } });
    expect(alone.health.map((h) => [h.label, h.after])).toEqual([['Your Spearman', 100], ['Archer garrison', 73]]);
    // Destroyed: lost, like any unit.
    expect(why({ ...pooled, capture_chance: 100, garrison: { ...pooled.garrison!, hp_after: 0, destroyed_chance: 100 } }).health[1].after).toBeNull();
  });

  it("your unit's parts sum to its loss, and Walls the attacks break together are not said to halve the hit (#2682)", async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.walls = true;
    const f = fight({ ranged: false, defender_hp: 200, expected_damage_to_attacker: 29, expected_damage_to_defender: 13,
      walls: { tier: 1, covered: 0, percent: 50, hp: 100, max_hp: 100, expected_damage: 13, break_chance: 0 },
      city_strike: { city: city.id, damage: 27, city_strength: { total: 26, parts: [] }, attacker_defense: { total: 25, parts: [] } } as BattleForecast['city_strike'] });
    const why = (reply: number, walls_hp_after: number) => {
      const a = { attacks: 7, city_hp: 200, city_hp_after: 150, walls_hp: 100, walls_hp_after, can_capture: true, capture_chance: 0, reply } as CityAssaultForecast;
      const m = forecastModel(f, false, v, spear, city.pos, [], a, [{ unit: 999, forecast: f }]);
      return forecastWhy(f, m, v, spear, city.pos, { ranged: false });
    };
    // None of the counterattack reaches it: the fire is the whole loss, with no "Counterattack" beside it.
    expect(why(0, 0).health[0].split.map((s) => s.label)).toEqual(['City fire']);
    for (const reply of [0, 9]) {
      const you = why(reply, 0).health[0];
      expect(you.split.reduce((n, s) => n + s.value, 0)).toBe(you.hp - you.after!);
    }
    expect(why(9, 0).notes.some((n) => n.key === 'walls')).toBe(false);
    expect(why(9, 40).notes.find((n) => n.key === 'walls')?.text).toMatch(/halves? this hit/);
  });

  it('rows that do not change are left out, and city fire does not repeat the strength tables (#2696)', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.walls = true;
    const strike = (attack: number) => ({ city: city.id, damage: 27, city_strength: { total: 30, parts: [] }, attacker_defense: { total: attack, parts: [] } }) as BattleForecast['city_strike'];
    const f = fight({ ranged: false, defender_hp: 200, expected_damage_to_attacker: 29, expected_damage_to_defender: 13,
      walls: { tier: 1, covered: 0, percent: 50, hp: 100, max_hp: 100, expected_damage: 13, break_chance: 0 }, city_strike: strike(48) });
    const a = { attacks: 1, city_hp: 200, city_hp_after: 200, walls_hp: 100, walls_hp_after: 87, can_capture: true, capture_chance: 0, reply: 29,
      garrison: { unit: 77, owner: 2, kind: 'Archer' as const, hp: 10, hp_after: 10, destroyed_chance: 0 } } as CityAssaultForecast;
    const why = (x: BattleForecast, attacks = 1) => { const m = forecastModel(x, false, v, spear, city.pos, [], { ...a, attacks }); return forecastWhy(x, m, v, spear, city.pos, { ranged: false }); };
    const w = why(f);
    expect(w.health.map((h) => h.label)).toEqual(['Your Spearman', "Geneva's Alpine Redoubt"]);
    expect(why(f, 2).blocks[0].rows.filter((r) => { const [x, y] = r.value.split(' → '); return x === y && !r.note; })).toEqual([]);
    // Walls that lose nothing have no row either; the city's own health then stays.
    const none = fight({ defender_hp: 200, expected_damage_to_defender: 0, walls: { ...f.walls!, expected_damage: 0 } });
    expect(forecastWhy(none, forecastModel(none, true, v, spear, city.pos, []), v, spear, city.pos, { ranged: true }).health.map((h) => h.label)).toEqual(['Your Spearman', 'Geneva']);
    const how = (x: BattleForecast) => why(x).rules.find((r) => r.key === 'city-fire-how')!.text;
    expect(how(f)).toBe('A city fires at the unit with the least health in range, before anyone moves. Your unit then attacks with the health it has left.');
    // Fought at another strength (this unit defends at 25, not 48): stated in plain English, not a formula (#2696).
    expect(how({ ...f, city_strike: strike(25) })).toBe("Geneva fires at the unit with the least health in range, before anyone moves. Its strength is 30 against your Spearman's 25. Your unit then attacks with the health it has left.");
    // Ranged attack on a city: says once that a shot cannot capture (#2696).
    const archer = addUnit(v, 0, 'Archer', { q: 5, r: 4 });
    const rangedAssault = { ...a, can_capture: false } as CityAssaultForecast;
    const rw = forecastWhy(f, forecastModel(f, true, v, archer, city.pos, [], rangedAssault), v, archer, city.pos, { ranged: true });
    expect(rw.result?.text ?? '').not.toContain('A shot cannot capture a city');
    expect(rw.rules.find((r) => r.key === 'capture')?.text).toBe("Ranged units can't capture cities; move a melee unit in to take it.");
    // When a weaker unit of yours is in range, the city's shot goes there: keep only the rule, with no strengths for this unit.
    archer.hp = 40;
    for (const r of v.diplomacy.relations) r.state = 'War';
    const elsewhere = why({ ...f, city_strike: strike(25) });
    expect(elsewhere.notes.find((n) => n.key === 'city-fire-elsewhere')?.text).toContain('likely your Archer (40 health), not this Spearman');
    expect(elsewhere.rules.find((r) => r.key === 'city-fire-how')?.text).toBe('A city fires at the unit with the least health in range, before anyone moves.');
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
