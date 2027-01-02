import { describe, expect, it } from 'vitest';
import { tileIndex } from './hex';
import { assaultText, forecastModel, garrisonHealth, healthSplit } from './forecastModel';
import { withQueuedWars } from './diplomacy';
import { forecastLines } from './forecastWhy';
import { addCity, addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, CityAssaultForecast } from './types';
import { occupationLockWarning } from './ui/forecastWarnings';

const fight = (over: Partial<BattleForecast> = {}): BattleForecast => ({
  attacker_strength: { total: 48, parts: [['Archer', 40], ['Hills terrain', 3], ['Wounded', -2], ['Fortified', 7]] },
  defender_strength: { total: 30, parts: [['Spearman', 25], ['Fortified', 5]] }, win_chance: 0, loss_chance: 0,
  expected_damage_to_attacker: 0, expected_damage_to_defender: 38, attacker_hp: 100, defender_hp: 100, ranged: true, ...over,
});

describe("the forecast's lines (issue 2142)", () => {
  it('explains a peak attack without predicting an advance after a kill', async () => {
    const v = await arenaView('Germany');
    const me = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const target = addUnit(v, 2, 'Archer', { q: 7, r: 5 }, { hp: 1 }).pos;
    v.tiles[tileIndex(target, v.width, v.height)].terrain = 'Mountains';
    const f = fight({ ranged: false, win_chance: 100, defender_hp: 1 });
    const m = forecastModel(f, false, v, me, target, []);
    expect(m.aftermath).toBeNull();
    expect(forecastLines(f, m, v, me, target, { ranged: false }).notes.find((n) => n.key === 'peak')?.text).toContain('stays beside the Mountain');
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

  it('a shot at a city: its Walls line and the capture rule, and no pursuit rule', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 });
    const f = fight({ defender_hp: 200, expected_damage_to_defender: 28, defender_strength: { total: 30, parts: [['City', 20], ['Walls', 10]] },
      walls: { tier: 1, covered: 0, percent: 100, hp: 200, max_hp: 200, expected_damage: 28, break_chance: 0 } });
    const w = forecastLines(f, forecastModel(f, true, v, archer, city.pos, []), v, archer, city.pos, { ranged: true });
    // Player 2 is Swiss here: its Walls go by their own name (#2183).
    expect(w.notes.find((n) => n.key === 'walls')?.text).toContain('Alpine Redoubt');
    // Says once that a shot cannot capture (#2696).
    expect(w.rules.map((r) => [r.key, r.text])).toEqual([['capture', "Ranged units can't capture cities; move a melee unit in to take it."]]);
  });

  it('explains a Celtic sack and omits healing only when the city certainly falls', async () => {
    const v = await arenaView('Celts');
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 }, false);
    city.hp = 10;
    const shot = fight({ defender_hp: 10, expected_damage_to_defender: 10 });
    const lines = (chance: number) => {
      const assault = { attacks: 2, city_hp: 10, city_hp_after: 0, can_capture: true, capture_chance: chance } as CityAssaultForecast;
      return forecastLines(shot, forecastModel(shot, true, v, archer, city.pos, [], assault), v, archer, city.pos, { ranged: true });
    };
    expect(lines(100).notes.some((n) => n.key === 'city-heal')).toBe(false);
    expect(lines(99).notes.some((n) => n.key === 'city-heal')).toBe(true);
    expect(lines(100).rules.find((r) => r.key === 'capture')?.text).toContain('sack this city');
    city.original_capital = true;
    expect(lines(100).rules.find((r) => r.key === 'capture')?.text).toContain("can't capture");
  });

  it('says one true line for every original capital of an empire you have not met, Byzantium’s or not (#4553)', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Nara', { q: 7, r: 4 });
    Object.assign(city, { original_capital: true, original_capital_of: 2, is_capital: true });
    const foe = v.players.find((p) => p.id === 2)!.team;
    const take = fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0 });
    const capture = { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast;
    const said = (met: boolean, queued: boolean, byzantine: boolean) => {
      const relations = v.diplomacy.relations.map((r) => (r.a === foe || r.b === foe ? { ...r, state: 'Peace' as const, guarantee_until: 0 } : r));
      const base = { ...v, diplomacy: { ...v.diplomacy, met: met ? [foe] : [], relations },
        byzantine_capitals: byzantine ? [{ player: 2, capital: city.id, towns: 2, camps: true, conquests: 3 }] : [] } as typeof v;
      const seen = queued ? withQueuedWars(base, [foe]) : base;
      const m = forecastModel(take, false, seen, spear, city.pos, [], capture);
      return [forecastLines(take, m, seen, spear, city.pos, { ranged: false }).notes.find((n) => n.key === 'capital-vp')?.text, m.rebelWarning, m.conquestWarning];
    };
    for (const queued of [false, true]) {
      for (const byzantine of [false, true]) expect(said(false, queued, byzantine)).toEqual(['+1 VP once Nara is yours', null, null]);
      expect(said(true, queued, true)[0]).toBe('+1 VP while you hold Nara');
      expect(said(true, queued, true)[1]).toContain('Hold Nara to the end of this turn');
      expect(said(true, queued, false)[0]).toBe('+1 VP if you keep Nara at Peace');
    }
  });

  it('a city you free for another empire brings no point', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    Object.assign(city, { occupied_from: 3, founder: 3, original_capital: true, original_capital_of: 3 });
    const teamOf = (id: number) => v.players.find((p) => p.id === id)!.team;
    const take = fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0 });
    const capture = { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast;
    const notes = (friend: boolean) => {
      const relation = (enemy: number, state: string) => ({ a: teamOf(0), b: teamOf(enemy), state, effective_turn: 1, guarantee_until: 0, version: 0, war_id: null, declarers: [] });
      v.diplomacy = { ...v.diplomacy, legacy: false, relations: [relation(2, 'War'), relation(3, friend ? 'Peace' : 'War')] } as typeof v.diplomacy;
      const w = forecastLines(take, forecastModel(take, false, v, spear, city.pos, [], capture), v, spear, city.pos, { ranged: false });
      return w.notes.filter((n) => n.key === 'capital-vp');
    };
    const keys = (friend: boolean) => notes(friend).map((n) => n.key);
    expect(keys(false)).toEqual(['capital-vp']);
    expect(keys(true)).toEqual([]);
    // Still yours by an earlier Peace: the point comes back this turn.
    city.occupied_from = 0;
    expect(notes(false).map((n) => n.text)).toEqual(['+1 VP if you retake Geneva']);
  });

  it('a capture says that the unit stays as its garrison, and a melee attack that it attacks once', async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.occupation_lock = 2;
    v.players.find((p) => p.id === 2)!.cities = 2;
    const take = fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0 });
    const capture = { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast;
    const w = forecastLines(take, forecastModel(take, false, v, spear, city.pos, [], capture), v, spear, city.pos, { ranged: false });
    expect(w.notes.find((n) => n.key === 'lock')).toMatchObject({ tone: 'bad', icon: 'mark-lock', text: occupationLockWarning(v, spear, city) });
    // Melee: one attack, then orders; based on what you can see.
    expect(w.rules.some((r) => r.key === 'pursuit' && r.text.startsWith('Your Spearman attacks once'))).toBe(true);
  });

  it("a fallen city's garrison: its column holds every queued attack, and the whole-fight block has no second row (#2682)", async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.hp = 0;
    const foe = addUnit(v, 2, 'Archer', city.pos);
    const f = fight({ ranged: false, expected_damage_to_defender: 27, defender_hp: 100 });
    const pooled = { attacks: 2, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 0, reply: 10,
      garrison: { unit: foe.id, owner: 2, kind: 'Archer' as const, hp: 100, hp_after: 46, destroyed_chance: 0 } } as CityAssaultForecast;
    const m = forecastModel(f, false, v, spear, city.pos, [], pooled);
    expect(m).toMatchObject({ hpAfter: 90, defAfter: 46 });
    expect(m.headline.detail).toContain("Your attacks take 54 health from Geneva's Archer garrison.");
    expect(garrisonHealth(m)).toBeNull();
    expect(assaultText(m, v)!.capture).toContain('Archer garrison survives with 46 health');
  });

  it("your unit's parts sum to its loss, and Walls the attacks break together are not said to halve the hit (#2682)", async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.walls = true;
    const f = fight({ ranged: false, defender_hp: 200, expected_damage_to_attacker: 29, expected_damage_to_defender: 13,
      walls: { tier: 1, covered: 0, percent: 50, hp: 100, max_hp: 100, expected_damage: 13, break_chance: 0 },
      city_strike: { city: city.id, damage: 27, city_strength: { total: 26, parts: [] }, attacker_defense: { total: 25, parts: [] } } as BattleForecast['city_strike'] });
    const model = (reply: number, walls_hp_after: number) => {
      const a = { attacks: 7, city_hp: 200, city_hp_after: 150, walls_hp: 100, walls_hp_after, can_capture: true, capture_chance: 0, reply } as CityAssaultForecast;
      return forecastModel(f, false, v, spear, city.pos, [], a, 1);
    };
    // None of the counterattack reaches it: the fire is the whole loss.
    expect(healthSplit(f, model(0, 0))!.attack).toBe(0);
    for (const reply of [0, 9]) {
      const m = model(reply, 0), split = healthSplit(f, m)!;
      expect(split.fire + split.attack).toBe(f.attacker_hp - m.hpAfter);
    }
    const walls = (after: number) => forecastLines(f, model(9, after), v, spear, city.pos, { ranged: false }).notes.find((n) => n.key === 'walls');
    expect(walls(0)).toBeUndefined();
    expect(walls(40)?.text).toMatch(/halves? this hit/);
  });

  it("the city's shot goes to a weaker unit of yours in range, and the line says which", async () => {
    const v = await arenaView('Mongols');
    const spear = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.walls = true;
    const f = fight({ ranged: false, defender_hp: 200, expected_damage_to_attacker: 29, expected_damage_to_defender: 13,
      walls: { tier: 1, covered: 0, percent: 50, hp: 100, max_hp: 100, expected_damage: 13, break_chance: 0 },
      city_strike: { city: city.id, damage: 27, city_strength: { total: 30, parts: [] }, attacker_defense: { total: 25, parts: [] } } as BattleForecast['city_strike'] });
    const lines = () => forecastLines(f, forecastModel(f, false, v, spear, city.pos, []), v, spear, city.pos, { ranged: false });
    expect(lines().rules.find((r) => r.key === 'city-fire-how')?.text).toMatch(/^A city fires at the unit with the least health in range\. .+ Your unit then attacks with the health it has left\.$/);
    addUnit(v, 0, 'Archer', { q: 5, r: 4 }, { hp: 40 });
    for (const r of v.diplomacy.relations) r.state = 'War';
    expect(lines().notes.find((n) => n.key === 'city-fire-elsewhere')?.text).toContain('likely your Archer (40 health), not this Spearman');
  });

  it('never suggests Siege to horse-mounted units in the Walls forecast (#5384)', async () => {
    const v = await arenaView('Athens');
    v.research.known = [...new Set([...v.research.known, 'Mathematics' as const])];
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 });
    city.walls = true;
    for (const r of v.diplomacy.relations) r.state = 'War';
    const f = fight({
      ranged: false,
      defender_hp: 200,
      expected_damage_to_attacker: 20,
      expected_damage_to_defender: 18,
      walls: { tier: 1, covered: 0, percent: 50, hp: 100, max_hp: 100, expected_damage: 18, break_chance: 0 },
    });
    const wallsText = (kind: 'Horseman' | 'Cavalry' | 'Spearman') => {
      const u = addUnit(v, 0, kind, { q: 6, r: 4 });
      const m = forecastModel(f, false, v, u, city.pos, []);
      return forecastLines(f, m, v, u, city.pos, { ranged: false }).notes.find((n) => n.key === 'walls')?.text;
    };
    expect(wallsText('Horseman')).toBe('Level I Alpine Redoubt halves this hit.');
    expect(wallsText('Cavalry')).toBe('Level I Alpine Redoubt halves this hit.');
    expect(wallsText('Spearman')).toContain('with Siege');
  });
});
