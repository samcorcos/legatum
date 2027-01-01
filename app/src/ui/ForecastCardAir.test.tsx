// An air strike on a walled city: a strike Air Defence stops never reaches the Walls, so the card never says the hit breaks them;
// the target picker names the Walls apart from the city's health.
// @vitest-environment happy-dom
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ForecastCard, ForecastSummary } from './ForecastCard';
import { strikeOutcome } from './AirWing';
import { forecastModel } from '../forecastModel';
import { forecastLines } from '../forecastWhy';
import { useGame } from '../store';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast, CityAssaultForecast } from '../types';

const at = (q: number, r: number) => ({ q, r });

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
const render = (ui: ReactElement) => act(() => root.render(ui));

// A strike that would break the city's Walls (40 of the 60 dealt hit the Walls, which have 40 left).
const strike: BattleForecast = {
  attacker_strength: { total: 40, parts: [] }, defender_strength: { total: 30, parts: [] },
  win_chance: 0, loss_chance: 0, expected_damage_to_attacker: 0, expected_damage_to_defender: 60,
  attacker_hp: 100, defender_hp: 200, ranged: true,
  walls: { tier: 1, covered: 1, percent: 100, hp: 40, max_hp: 100, expected_damage: 40, break_chance: 100 },
};

describe('an air strike on a walled city', () => {
  it('says the hit breaks the Walls only when the strike lands', async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Archer', at(6, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    render(<ForecastCard forecast={strike} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).toContain('This hit breaks it');
    const met = { ...strike, air_defence: { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance: 0 } };
    render(<ForecastCard forecast={met} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).not.toContain('This hit breaks it');
    expect(container.querySelector('[data-testid="forecast-walls"]')).toBeNull();
  });

  it('a stopped strike leaves out how to capture the city; a strike that may get through keeps it (#2539)', async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Bomber', at(6, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    const capture = "Ranged units can't capture cities";
    const met = { ...strike, air_defence: { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance: 0 } };
    render(<ForecastCard forecast={strike} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).toContain(capture);
    expect(container.querySelector('[data-testid="forecast-air-superiority"]')?.textContent).toContain('Fighters duel first');
    render(<ForecastCard forecast={met} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).not.toContain(capture);
    expect(container.querySelector('[data-testid="forecast-air-superiority"]')).toBeNull();
    render(<ForecastCard forecast={{ ...met, air_defence_teammate: true }} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).toContain(capture);
    expect(container.querySelector('[data-testid="forecast-air-superiority"]')?.textContent).toContain('Fighters duel first');
  });

  it('names a known enemy Fighter in place of the general line, unless the Air Defence stops the strike first (#5238)', async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Bomber', at(6, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    city.visible = false;
    v.air_contacts = [{ owner: 2, kind: 'Fighter', turn: 1, city: city.id }];
    const line = () => container.querySelector('[data-testid="forecast-known-fighter"]')?.textContent;
    const show = (f: BattleForecast) => render(<ForecastCard forecast={f} ranged view={v} unit={bomber} target={city.pos} />);
    show(strike);
    expect(line()).toMatch(/^\S+ Fighter seen at Nicaea on turn 1 could intercept if still on guard\.$/);
    expect(container.querySelector('[data-testid="forecast-air-superiority"]')).toBeNull();
    show({ ...strike, defender_hp: 0, bombard: { population: 3, population_lost: 1, camp: false } });
    expect(line()).toContain('could intercept if still on guard.');
    show({ ...strike, air_defence: { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance: 0 } });
    expect(line()).toBeUndefined();
  });

  it('a stopped strike shows the strengths of its duel with the Air Defence, on the card (#2519)', async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Bomber', at(6, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    const met: BattleForecast = { ...strike, air_defence: {
      interceptor_strength: 84, striker_strength: 43, expected_damage_to_attacker: 100, loss_chance: 100,
      interceptor_parts: [['Jet Fighter', 84]], striker_parts: [['Bomber', 40], ['Level 1', 3]],
    } };
    render(<ForecastCard forecast={met} ranged view={v} unit={bomber} target={city.pos} />);
    expect([...container.querySelectorAll('.fside-str')].map((e) => e.textContent)).toEqual(['43Strength', 'Air Defence84']);
    expect(container.querySelector('.forecast-bd')?.textContent).toContain('Air Defence strength');
    expect(container.querySelector('.forecast-bd')?.textContent).toContain('Level 1');
    const m = forecastModel(met, true, v, bomber, city.pos, []);
    expect(m.headline.detail).toBe('Air Defence stops the strike: Nicaea takes no damage.');
  });

  it('a strike that passes because the Air Defence meets another says so, with its own strengths', async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Bomber', at(6, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    const passes: BattleForecast = { ...strike, air_defence_spent: true };
    render(<ForecastCard forecast={passes} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.querySelector('[data-testid="forecast-air-defence"]')?.textContent).toBe('Air Defence stops your other strike, not this one.');
    const m = forecastModel(passes, true, v, bomber, city.pos, []);
    // A fallen city's people are hit, and the card still says why the strike lands.
    const kills: BattleForecast = { ...passes, defender_hp: 0, bombard: { population: 3, population_lost: 1, camp: false } };
    expect(forecastLines(kills, m, v, bomber, city.pos, { ranged: true }).notes.map((n) => n.key)).toContain('air-defence');
  });

  it("says \"may\" when a teammate's older aircraft could meet the Air Defence first (#2539)", async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Bomber', at(6, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    const says = (f: BattleForecast) => {
      const m = forecastModel(f, true, v, bomber, city.pos, []);
      return [m.headline.title, m.headline.detail];
    };
    const met = (loss_chance: number): BattleForecast => ({ ...strike, air_defence_teammate: true,
      air_defence: { interceptor_strength: 50, striker_strength: 40, expected_damage_to_attacker: 18, loss_chance } });
    // Both outcomes, the good one from the same strike without the Air Defence.
    const lands = " If not, Nicaea's Alpine Redoubt loses 40 health and the city loses 20 health.";
    const survives = `If Air Defence stops it, you lose 18 health.${lands}`;
    expect(says(met(0))).toEqual(['Air Defence may stop the strike', survives]);
    expect(forecastLines(met(0), forecastModel(met(0), true, v, bomber, city.pos, []), v, bomber, city.pos, { ranged: true }).notes)
      .toContainEqual(expect.objectContaining({ key: 'air-defence', text: "A teammate's strike may meet the Air Defence first." }));
    const dies = `If Air Defence stops the strike, Nicaea takes no damage.${lands}`;
    expect(says(met(100))).toEqual(['Your Bomber may be destroyed', dies]);
    const spent: BattleForecast = { ...strike, air_defence_spent: true, air_defence_teammate: true };
    expect(forecastLines(spent, forecastModel(spent, true, v, bomber, city.pos, []), v, bomber, city.pos, { ranged: true }).notes)
      .toContainEqual(expect.objectContaining({ key: 'air-defence', text: 'Air Defence stops another strike, not this one.' }));
  });

  it('a shot at a garrisoned city names the city, and the hover card has no line to open (#2539)', async () => {
    const v = await arenaView('Mongols');
    const archer = addUnit(v, 0, 'Archer', at(6, 5));
    const city = addCity(v, 2, 'Berea', at(8, 5));
    const f: BattleForecast = { ...strike, expected_damage_to_defender: 14, walls: { ...strike.walls!, expected_damage: 14, break_chance: 0 } };
    const assault: CityAssaultForecast = { attacks: 1, can_capture: false, city_hp: 200, city_hp_after: 200, walls_hp: 40, walls_hp_after: 26, city_falls_chance: 0,
      capture_chance: 0, reply: 0, garrison: { hp: 100, hp_after: 100, destroyed_chance: 0 } } as unknown as CityAssaultForecast;
    expect(forecastModel(f, true, v, archer, city.pos, [], assault).headline).toMatchObject({
      title: 'Berea holds this turn', detail: "You deal more damage: Berea's Alpine Redoubt loses 14 health; you lose no health." });
    render(<ForecastCard forecast={f} ranged view={v} unit={archer} target={city.pos} assault={assault} />);
    expect(container.querySelector('[data-testid="forecast-capture-rules"]')).not.toBeNull();
    // A bar each for the city and the unit inside it, and which of them the shot doesn't touch (#5029).
    const text = (id: string) => container.querySelector(`[data-testid="${id}"]`)!.textContent;
    expect([text('forecast-defender-walls'), text('forecast-defender-hp'), text('forecast-assault-garrison')]).toEqual(['Alpine Redoubt 40 → 26', 'City 200, no damage', 'Garrison no damage']);
    const spills = { ...assault, walls_hp_after: 0, city_hp_after: 0, garrison: { hp: 100, hp_after: 61, destroyed_chance: 0 } } as unknown as CityAssaultForecast;
    render(<ForecastCard forecast={f} ranged view={v} unit={archer} target={city.pos} assault={spills} />);
    expect([text('forecast-defender-hp'), text('forecast-assault-garrison')]).toEqual(['City 200 → 0', 'Garrison 100 → 61−39 health']);
    render(<ForecastCard forecast={f} ranged view={v} unit={archer} target={city.pos} assault={assault} anchor={{ x: 100, y: 100 } as never} />);
    expect(container.querySelectorAll('details')).toHaveLength(0);
  });

  it('lists the Walls apart from the city health in the target picker, and names a certain result as the card does', () => {
    expect(strikeOutcome(strike, true)).toBe('−40 Walls · −20 city health');
    expect(strikeOutcome({ ...strike, expected_damage_to_defender: 30, walls: { ...strike.walls!, expected_damage: 30 } }, true)).toBe('−30 Walls');
    expect(strikeOutcome({ ...strike, walls: undefined }, false)).toBe('−60 health');
    expect(strikeOutcome({ ...strike, win_chance: 100 }, true)).toBe('Drops it to 0 health');
    expect(strikeOutcome({ ...strike, win_chance: 100, walls: undefined }, false)).toBe('Destroys it');
    expect(strikeOutcome({ ...strike, expected_damage_to_defender: 0, walls: undefined }, false)).toBe('No damage');
    // Rules 147: damage to spare after a fallen city's garrison reaches its people.
    expect(strikeOutcome({ ...strike, win_chance: 100, spill: { population: 3, population_lost: 1 } }, true)).toBe('Destroys the garrison · −1 population');
    // Its last population is out of reach.
    expect(strikeOutcome({ ...strike, bombard: { population: 1, population_lost: 0 } }, true)).toBe("No effect: a strike can't kill the last population");
  });

  it('uses "strike" for aircraft, keeps one capture hint, and names population loss in full and compact forecasts', async () => {
    const v = await arenaView('Mongols');
    const bomber = addUnit(v, 0, 'Bomber', at(6, 5));
    const archer = addUnit(v, 0, 'Archer', at(7, 5));
    const city = addCity(v, 2, 'Nicaea', at(8, 5));
    city.hp = 0;
    const tank = addUnit(v, 2, 'Tank', at(8, 5));
    tank.hp = 32;
    const spillForecast: BattleForecast = {
      ...strike,
      walls: undefined,
      win_chance: 100,
      defender_hp: 32,
      expected_damage_to_defender: 150,
      garrison: { unit: tank.id, owner: 2, kind: 'Tank', hp: 32, shielded: false },
      spill: { population: 3, population_lost: 1 },
    };

    // Full card for air strike: "strike" verb, headline names population loss, single capture hint in footer only.
    render(<ForecastCard forecast={spillForecast} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).toContain('You will destroy the garrison and kill 1 population');
    expect(container.querySelector('[data-testid="forecast-garrison"]')?.textContent)
      .toBe('Nicaea has fallen: this strike hits its Tank garrison (32 health).');
    expect(container.textContent).not.toContain('Only a melee attack can capture the city.');
    expect(container.textContent).toContain("Ranged units can't capture cities; move a melee unit in to take it.");

    // Compact summary for air strike: same headline and "strike" verb.
    render(<ForecastSummary forecast={spillForecast} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).toContain('You will destroy the garrison and kill 1 population');
    expect(container.textContent).toContain('Nicaea has fallen: this strike hits its Tank garrison (32 health).');
    expect(container.textContent).not.toContain('this shot hits');

    // Your other attacks already free the city: the card says who gets it back, and that this strike adds nothing.
    render(<ForecastCard forecast={{ ...spillForecast, spill: undefined, liberated_to: v.me, bombard: { population: 2, population_lost: 0, earlier: 1 } }} ranged view={v} unit={bomber} target={city.pos} />);
    expect(container.textContent).toContain('Adds nothing at Nicaea');
    expect(container.textContent).toContain('Nicaea returns to you unless a replacement arrives.');
    expect(container.textContent).not.toMatch(/kills? the garrison|destroy the garrison|Move a melee unit in/);

    // Ground ranged unit still uses "shot".
    const groundForecast: BattleForecast = { ...spillForecast, spill: undefined };
    render(<ForecastCard forecast={groundForecast} ranged view={v} unit={archer} target={city.pos} />);
    expect(container.querySelector('[data-testid="forecast-garrison"]')?.textContent)
      .toBe('Nicaea has fallen: this shot hits its Tank garrison (32 health).');
    expect(container.textContent).not.toContain('Only a melee attack can capture the city.');
  });
});

