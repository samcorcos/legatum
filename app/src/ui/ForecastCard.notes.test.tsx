// Each line forecastWhy.ts::forecastLines gives is the text the forecast card shows, under its own testid (issue 2142).
// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ForecastCard, ForecastSummary } from './ForecastCard';
import { useGame } from '../store';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import { forecastModel } from '../forecastModel';
import { forecastLines } from '../forecastWhy';
import type { BattleForecast, CityAssaultForecast, CombinedUnitForecast, Faction, Hex, PlayerView, UnitView } from '../types';

/** Where the card puts each line (the shot alternative and the risk line have their own layout or no testid). */
const TESTID: Record<string, string> = {
  'capital-vp': 'forecast-capital-vp', hold: 'forecast-hold', homecoming: 'forecast-homecoming', sack: 'forecast-sack',
  outrider: 'forecast-outrider', era: 'forecast-era', aftermath: 'forecast-aftermath', lock: 'forecast-occupation-lock', 'last-city': 'forecast-last-city', conquests: 'forecast-conquests',
  garrison: 'forecast-garrison', spill: 'forecast-spill', walls: 'forecast-walls', 'city-heal': 'forecast-city-heal', counter: 'forecast-counter-split',
  'city-fire': 'forecast-city-fire', 'city-fire-elsewhere': 'forecast-city-fire-elsewhere', 'no-city-fire': 'forecast-no-city-fire', route: 'route-warning',
  bow: 'forecast-shot-why', fortify: 'forecast-fortify',
};

const fight = (over: Partial<BattleForecast> = {}): BattleForecast => ({
  attacker_strength: { total: 48, parts: [['Archer', 40], ['Hills terrain', 3], ['Wounded', -2], ['Fortified', 7]] },
  defender_strength: { total: 30, parts: [['Spearman', 25], ['Fortified', 5]] }, win_chance: 0, loss_chance: 0,
  expected_damage_to_attacker: 0, expected_damage_to_defender: 38, attacker_hp: 100, defender_hp: 100, ranged: true, ...over,
});

interface Scene { f: BattleForecast; v: PlayerView; unit: UnitView; target: Hex; ranged: boolean; assault?: CityAssaultForecast; routeWarning?: string; bowNote?: string }

/** Fights that between them show most of the card's lines. */
const scenes: Record<string, (mine?: Faction) => Promise<Scene>> = {
  async shotAtUnit() {
    const v = await arenaView('Mongols');
    const unit = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Spearman', { q: 8, r: 5 }, { hp: 60, fortify: 1 });
    return { f: fight({ defender_hp: 60 }), v, unit, target: foe.pos, ranged: true, bowNote: 'Too close to shoot.' };
  },
  async meleeOnUnit() {
    const v = await arenaView('Sparta');
    const unit = addUnit(v, 0, 'Spearman', { q: 6, r: 5 });
    const foe = addUnit(v, 2, 'Archer', { q: 7, r: 5 }, { hp: 40 });
    return { f: fight({ ranged: false, win_chance: 100, defender_hp: 40, expected_damage_to_defender: 40, expected_damage_to_attacker: 12 }), v, unit, target: foe.pos, ranged: false,
      routeWarning: 'Your Hoplite may stop short: an enemy unit can block the way.' };
  },
  async horseOnArcher() {
    const v = await arenaView('Mongols');
    const unit = addUnit(v, 0, 'Horseman', { q: 5, r: 5 });
    const foe = addUnit(v, 2, 'Archer', { q: 7, r: 5 });
    return { f: fight({ ranged: false, expected_damage_to_attacker: 20 }), v, unit, target: foe.pos, ranged: false };
  },
  async shotAtWalledCity() {
    const v = await arenaView('Mongols');
    const unit = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Geneva', { q: 8, r: 5 });
    city.hp = 150;
    return { f: fight({ defender_hp: 150, expected_damage_to_defender: 28, defender_strength: { total: 30, parts: [['City', 20], ['Walls', 10]] },
      walls: { tier: 1, covered: 0, percent: 100, hp: 200, max_hp: 200, expected_damage: 28, break_chance: 0 } }), v, unit, target: city.pos, ranged: true };
  },
  async captureWithLock() {
    const v = await arenaView('Mongols');
    const unit = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 }, false);
    city.occupation_lock = 2;
    city.is_capital = true;
    v.players.find((p) => p.id === 2)!.cities = 2;
    return { f: fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0 }), v, unit, target: city.pos, ranged: false,
      assault: { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast };
  },
  async cityFiresFirst() {
    const v = await arenaView('Mongols');
    const unit = addUnit(v, 0, 'Spearman', { q: 6, r: 4 }, { hp: 60 });
    const city = addCity(v, 2, 'Redoubt', { q: 7, r: 4 });
    const strike = { city: city.id, damage: 21, city_strength: { total: 26, parts: [['City', 10], ['Population', 6], ['Walls', 10]] }, attacker_defense: { total: 16, parts: [['Spearman', 20], ['Wounded', -4]] } };
    return { f: fight({ ranged: false, attacker_hp: 60, defender_hp: 200, expected_damage_to_defender: 20, expected_damage_to_attacker: 15, city_strike: strike as never,
      defender_strength: { total: 26, parts: [['City', 10], ['Population', 6], ['Walls', 10]] },
      walls: { tier: 1, covered: 0, percent: 100, hp: 200, max_hp: 200, expected_damage: 20, break_chance: 0 } }), v, unit, target: city.pos, ranged: false };
  },
  async lastCityCapture() {
    const v = await arenaView('Sparta');
    const unit = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 }, false);
    v.players.find((p) => p.id === 2)!.cities = 1;
    return { f: fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0 }), v, unit, target: city.pos, ranged: false,
      assault: { attacks: 1, city_hp: 0, city_hp_after: 0, can_capture: true, capture_chance: 100 } as CityAssaultForecast };
  },
  async constantinople() {
    const s = await scenes.lastCityCapture!(), id = s.v.cities.find((c) => c.name === 'Geneva')!.id;
    s.v.diplomacy.limited = { target: 1200, first_target: null, conquests: [], wars: [] } as never;
    s.v.byzantine_capitals = [{ player: 2, capital: id, towns: 4, unseen: 1, camps: true, conquests: 1600, charge: { cities: 1600, payments: 0, points: 1600, position: { power: 100, army: 100, cities: 100, average: 100, weight: 100 } }, joiners: [1] }];
    return s;
  },
  async spearOnRider() {
    const v = await arenaView('Mongols');
    const unit = addUnit(v, 0, 'Spearman', { q: 5, r: 5 });
    const foe = addUnit(v, 2, 'Cataphract', { q: 7, r: 5 });
    return { f: fight({ ranged: false, expected_damage_to_attacker: 30, defender_strength: { total: 50, parts: [['Cataphract', 50]] } }), v, unit, target: foe.pos, ranged: false };
  },
  async celticSack() {
    const v = await arenaView('Celts');
    const unit = addUnit(v, 0, 'Spearman', { q: 6, r: 4 });
    const city = addCity(v, 2, 'Geneva', { q: 7, r: 4 }, false);
    city.hp = 0;
    return { f: fight({ ranged: false, win_chance: 100, defender_hp: 0, expected_damage_to_defender: 0, sack_gold: 60 }), v, unit, target: city.pos, ranged: false };
  },
};

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState({ orders: [[]], seat: 0 });
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

describe('the desktop forecast card shows the shared lines (issue 2142)', () => {
  for (const [name, make] of Object.entries(scenes)) {
    it(name, async () => {
      const s = await make();
      act(() => root.render(<ForecastCard forecast={s.f} ranged={s.ranged} view={s.v} unit={s.unit} target={s.target} assault={s.assault} routeWarning={s.routeWarning} bowNote={s.bowNote} />));
      const card = container.querySelector('.forecast')!;
      const m = forecastModel(s.f, s.ranged, s.v, s.unit, s.target, [], s.assault);
      const lines = forecastLines(s.f, m, s.v, s.unit, s.target, { ranged: s.ranged, routeWarning: s.routeWarning, bowNote: s.bowNote });
      expect(lines.notes.length).toBeGreaterThan(0);
      for (const n of lines.notes) {
        const id = n.key.startsWith('goal-') ? `forecast-${n.key}` : TESTID[n.key];
        if (!id) continue;
        const el = card.querySelector(`[data-testid="${id}"]`);
        expect(el, n.key).not.toBeNull();
        expect(el!.textContent, n.key).toContain(n.text);
      }
      // Every card line with a testid from TESTID is one forecastLines gave: the card adds none of its own.
      const keys = new Set(lines.notes.map((n) => n.key));
      for (const [key, id] of Object.entries(TESTID)) if (card.querySelector(`[data-testid="${id}"]`)) expect(keys.has(key), id).toBe(true);
      for (const r of lines.rules) expect(card.textContent).toContain(r.text);
    });
  }

  it("says a city's health once when the Walls take the whole hit, on the card and the touch summary (#2696)", async () => {
    const s = await scenes.shotAtWalledCity();
    const show = (f: BattleForecast) => act(() => root.render(<>
      <ForecastCard forecast={f} ranged view={s.v} unit={s.unit} target={s.target} />
      <ForecastSummary forecast={f} ranged view={s.v} unit={s.unit} target={s.target} />
    </>));
    const health = () => container.querySelector('[data-testid="forecast-defender-hp"]')!.textContent;
    const summary = () => container.querySelector('[data-testid="forecast-summary"]')!.textContent;
    show(s.f);
    expect(health()).toBe('Health 150');
    expect(summary()).toContain('Geneva: health 150');
    expect(summary()).not.toContain('150 → 150');
    // Walls that break let the rest through: the city's health falls, so both figures show.
    show({ ...s.f, expected_damage_to_defender: 40, walls: { ...s.f.walls!, hp: 10, expected_damage: 10 } as never });
    expect(health()).toMatch(/^Health 150 → \d+$/);
    expect(health()).not.toBe('Health 150 → 150');
    expect(summary()).toMatch(/health 150 → \d+/);
    // The Archer shoots from out of reach: its own health is one figure too, everywhere.
    show({ ...s.f, expected_damage_to_attacker: 0, city_fire: null } as never);
    const hp = s.f.attacker_hp;
    expect(container.querySelector('[data-testid="forecast-attacker-hp"]')!.textContent).toBe(`Health ${hp}`);
    expect(summary()).toMatch(new RegExp(`: health ${hp}(?! →)`));
    // Unchanged Walls (e.g. a strike Air Defence stops) show one figure, never "100 → 100" (#2696).
    show({ ...s.f, expected_damage_to_defender: 0, walls: { ...s.f.walls!, hp: 100, expected_damage: 0 } as never });
    const wallsText = container.querySelector('[data-testid="forecast-defender-walls"]')!.textContent;
    expect(wallsText).toContain('100');
    expect(wallsText).not.toContain('100 → 100');
  });
});

it('shows Flower Wars once per card only for a surviving participant in a kill', async () => {
  const view = await arenaView('Aztecs');
  const home = addCity(view, 0, 'Tenochtitlan', { q: 4, r: 5 });
  const unit = addUnit(view, 0, 'Spearman', { q: 6, r: 5 });
  const target = { q: 7, r: 5 };
  const foe = addUnit(view, 2, 'Spearman', target, { hp: 40 });
  const f = fight({ ranged: false, flower_wars_city: home.id, defender_hp: 40, expected_damage_to_defender: 20 });
  const check = (shown: boolean, forecast = f, combined?: CombinedUnitForecast, assault?: CityAssaultForecast) => {
    const props = { view, unit, target, forecast, ranged: false, combined, assault };
    for (const Card of [ForecastCard, ForecastSummary]) {
      act(() => root.render(<Card {...props} />));
      expect(container.textContent?.match(/Flower Wars: Tenochtitlan gains 1 population/g) ?? []).toHaveLength(shown ? 1 : 0);
    }
  };
  check(false);
  const kill = { ...f, win_chance: 100, expected_damage_to_defender: 40 };
  check(true, kill);
  check(false, { ...kill, flower_wars_city: undefined });
  check(false, { ...kill, loss_chance: 100, expected_damage_to_attacker: 100 });
  const ally = addUnit(view, 0, 'Spearman', { q: 7, r: 4 });
  const attacks = [unit, ally].map(u => ({ unit: u.id, kind: u.kind, attack_kind: 'Melee' as const,
    hp: 100, damage_to_attacker: 10, damage_to_defender: 20 }));
  const wave: CombinedUnitForecast = { defender: foe.id, defender_owner: foe.owner, defender_kind: foe.kind,
    defender_hp: 40, hp_after_ranged: 40, hp_after: 0, ranged_damage: 0, city_fire_damage: 0,
    melee_damage: 40, killed_in_ranged: false, killed: true, total_reply: 20, attacks };
  check(true, f, wave);
  check(false, f, { ...wave, killed_in_ranged: true, attacks: [{ ...attacks[0], skipped_after_lethal_volley: true, damage_to_defender: 0 }] });
  addCity(view, 2, 'Alesia', target);
  const share = { unit: unit.id, kind: unit.kind, ranged: false, walls: 0, city_hp: 10, defenders: 10, garrison_kill: true };
  const assault = { shares: [share], attacks: 2, city_hp: 10, city_hp_after: 0, can_capture: true, capture_chance: 100,
    garrison: { unit: foe.id, owner: foe.owner, kind: foe.kind, hp: 40, hp_after: 0, destroyed_chance: 100, carried: 0 } };
  check(true, f, undefined, assault);
  check(false, f, undefined, { ...assault, shares: [{ ...share, garrison_kill: false }] });
  check(false, f, undefined, { ...assault, garrison: { ...assault.garrison, hp_after: 10, destroyed_chance: 0 } });
});
