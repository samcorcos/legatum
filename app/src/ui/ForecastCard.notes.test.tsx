// The desktop forecast card and the phone's Why? sheet build their lines from one module (forecastWhy.ts::forecastLines):
// each line the module gives is the text the card shows, under its own testid (issue 2142).
// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ForecastCard, ForecastSummary } from './ForecastCard';
import { useGame } from '../store';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import { forecastModel, forecastStrip } from '../forecastModel';
import { StripView } from '../mobile/trays/ForecastStrip';
import { forecastLines } from '../forecastWhy';
import type { BattleForecast, CityAssaultForecast, Faction, Hex, PlayerView, UnitView } from '../types';

/** Where the card puts each shared line (the shot alternative and the risk line have their own layout or no testid). */
const TESTID: Record<string, string> = {
  'capital-vp': 'forecast-capital-vp', hold: 'forecast-hold', homecoming: 'forecast-homecoming', upkeep: 'capture-city-upkeep', sack: 'forecast-sack',
  outrider: 'forecast-outrider', era: 'forecast-era', aftermath: 'forecast-aftermath', lock: 'forecast-occupation-lock', 'last-city': 'forecast-last-city',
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
        // The upkeep line draws its amounts as icons and numbers (Amounts), so only its place is checked.
        if (n.key !== 'upkeep') expect(el!.textContent, n.key).toContain(n.text);
      }
      // Every card line with a testid of a shared line is one forecastLines gave: the card adds none of its own.
      const keys = new Set(lines.notes.map((n) => n.key));
      for (const [key, id] of Object.entries(TESTID)) if (card.querySelector(`[data-testid="${id}"]`)) expect(keys.has(key), id).toBe(true);
      for (const r of lines.rules) expect(card.textContent).toContain(r.text);
    });
  }

  it("says a city's health once when the Walls take the whole hit, on the card, the touch summary and the phone's strip (#2696)", async () => {
    const s = await scenes.shotAtWalledCity();
    const show = (f: BattleForecast) => act(() => root.render(<>
      <ForecastCard forecast={f} ranged view={s.v} unit={s.unit} target={s.target} />
      <ForecastSummary forecast={f} ranged view={s.v} unit={s.unit} target={s.target} />
      <StripView s={forecastStrip(f, forecastModel(f, true, s.v, s.unit, s.target, []), { ranged: true })} warn={null} blocked={null} canOrder onOrder={() => {}} onClose={() => {}} onWhy={() => {}} testid="strip" />
    </>));
    const health = () => container.querySelector('[data-testid="forecast-defender-hp"]')!.textContent;
    const summary = () => container.querySelector('[data-testid="forecast-summary"]')!.textContent;
    const strip = () => container.querySelector('[data-testid="strip-them-hp"]')!.textContent;
    show(s.f);
    expect(strip()).toBe('Health150');
    expect(health()).toBe('Health 150');
    expect(summary()).toContain('Geneva: health 150');
    expect(summary()).not.toContain('150 → 150');
    // Walls that break let the rest through: the city's health falls, so both figures show.
    show({ ...s.f, expected_damage_to_defender: 40, walls: { ...s.f.walls!, hp: 10, expected_damage: 10 } as never });
    expect(health()).toMatch(/^Health 150 → \d+$/);
    expect(health()).not.toBe('Health 150 → 150');
    expect(summary()).toMatch(/health 150 → \d+/);
    expect(strip()).toMatch(/^Health150 → \d+−\d+$/);
    // The Archer shoots from out of reach: its own health is one figure too, everywhere.
    show({ ...s.f, expected_damage_to_attacker: 0, city_fire: null } as never);
    const hp = s.f.attacker_hp;
    expect(container.querySelector('[data-testid="forecast-attacker-hp"]')!.textContent).toBe(`Health ${hp}`);
    expect(summary()).toMatch(new RegExp(`: health ${hp}(?! →)`));
    expect(container.querySelector('[data-testid="strip-you-hp"]')!.textContent).toBe(`${hp}`);
    // Unchanged Walls (e.g. a strike Air Defence stops) show one figure, never "100 → 100" (#2696).
    show({ ...s.f, expected_damage_to_defender: 0, walls: { ...s.f.walls!, hp: 100, expected_damage: 0 } as never });
    const wallsText = container.querySelector('[data-testid="forecast-defender-walls"]')!.textContent;
    expect(wallsText).toContain('100');
    expect(wallsText).not.toContain('100 → 100');
  });
});
