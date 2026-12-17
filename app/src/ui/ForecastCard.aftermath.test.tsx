// The attack forecast covers the aftermath and its own assumption about fortification
// (p881 horseman, 2026-10-11).
// @vitest-environment happy-dom
import { act, type ReactElement } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ForecastCard, ForecastSummary, forecastModel } from './ForecastCard';
import { useGame } from '../store';
import { forecastStrip } from '../forecastModel';
import { classBonusStrength, exactOdds, unitAttackStrength, unitDefenseStrength, addFightClassBonus } from '../combat';
import { unitStatsFor } from '../data';
import { addCity, addUnit, arenaView } from '../test/arenaView';
import type { BattleForecast, UnitView } from '../types';

const at = (q: number, r: number) => ({ q, r });

/** The forecast the core would give: Horseman charging a fortified Archer on plains. */
function charge(horse: UnitView, archer: UnitView): BattleForecast {
  const atk = unitAttackStrength(horse.kind, horse.hp, 'Sparta', 0);
  addFightClassBonus(atk, horse.kind, archer.kind, true, false, 'Sparta');
  const def = unitDefenseStrength(archer.kind, archer.hp, 'Plains', archer.fortify, 'India', 0);
  addFightClassBonus(def, archer.kind, horse.kind, false, false, 'India');
  const odds = exactOdds(atk.total, def.total, horse.hp, archer.hp, false);
  return {
    attacker_strength: atk, defender_strength: def, win_chance: odds.win, loss_chance: odds.loss,
    expected_damage_to_attacker: odds.expToAtk, expected_damage_to_defender: odds.expToDef,
    attacker_hp: horse.hp, defender_hp: archer.hp, ranged: false,
  };
}

async function scene() {
  const v = await arenaView('Sparta');
  const horse = addUnit(v, 0, 'Horseman', at(8, 5));
  // Wounded (85 health): it survives the charge while fortified, and falls if it fires first.
  const archer = addUnit(v, 2, 'Archer', at(10, 5), { fortify: 6, hp: 85 });
  addCity(v, 2, 'Nara', at(12, 5));
  addUnit(v, 2, 'Spearman', at(10, 7));
  addUnit(v, 2, 'Spearman', at(11, 6));
  return { v, horse, archer, target: archer.pos };
}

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
const byTestId = (id: string) => container.querySelector(`[data-testid="${id}"]`) as HTMLElement;

describe('forecastModel', () => {
  it('carries the aftermath of a winning charge', async () => {
    const { v, horse, archer, target } = await scene();
    const m = forecastModel(charge(horse, archer), false, v, horse, target, []);
    expect(m.aftermath?.risk).toBe('Likely lost');
    expect(m.aftermath?.hp).toBe(100);
  });

  it('says it assumes fortification, with the kill chance if the Archer fires first', async () => {
    const { v, horse, archer, target } = await scene();
    const f = charge(horse, archer);
    const m = forecastModel(f, false, v, horse, target, []);
    expect(m.fortify).toEqual({ bonus: 6, win: expect.any(Number), shoots: true });
    expect(m.win).toBe(0);
    expect(m.fortify!.win).toBe(100);
    const loose = exactOdds(f.attacker_strength.total, f.defender_strength.total - 6, f.attacker_hp, f.defender_hp, false);
    expect(m.fortify!.win).toBe(loose.win);
  });

  it('a charge that kills and is killed says both die, with no advance and no aftermath (desktop and compact)', async () => {
    const { v, horse, archer, target } = await scene();
    const f = { ...charge(horse, archer), win_chance: 100, loss_chance: 100 };
    const m = forecastModel(f, false, v, horse, target, []);
    expect(m.headline).toMatchObject({ kind: 'loss', title: 'Both units will be destroyed' });
    expect(m.aftermath).toBeNull();
    render(<ForecastSummary forecast={f} ranged={false} view={v} unit={horse} target={target} />);
    expect(container.textContent).toContain('Both units will be destroyed');
    expect(container.textContent).toContain('lost');
    expect(container.querySelector('[data-testid="forecast-aftermath"]')).toBeNull();
  });

  it('an air strike met by a visible Air Defence promises no damage to the city', async () => {
    const { v, horse, target } = await scene();
    const city = addCity(v, 2, 'Nara', target);
    const f: BattleForecast = { ...charge(horse, addUnit(v, 2, 'Spearman', at(target.q + 1, target.r))), ranged: true, win_chance: 100, expected_damage_to_defender: 40,
      air_defence: { interceptor_strength: 40, striker_strength: 30, expected_damage_to_attacker: 18, loss_chance: 0 } };
    const m = forecastModel(f, true, v, horse, city.pos, []);
    expect(m.win).toBe(0);
    expect(m.dealt).toBe(0);
    expect(m.taken).toBe(18);
    expect(m.headline).toMatchObject({ title: 'Air Defence stops the strike', detail: 'Your Horseman loses 18 health; Nara takes no damage.' });
  });

  it('has neither for a ranged shot or an unfortified defender', async () => {
    const { v, horse, archer, target } = await scene();
    archer.fortify = 0;
    const m = forecastModel(charge(horse, archer), false, v, horse, target, []);
    expect(m.fortify).toBeNull();
    const shot = forecastModel({ ...charge(horse, archer), ranged: true }, true, v, horse, target, []);
    expect(shot.aftermath).toBeNull();
    expect(shot.fortify).toBeNull();
  });
});

describe('ForecastCard', () => {
  it('shows the added upkeep when attacking a capturable city', async () => {
    const { v, horse, target } = await scene();
    const city = addCity(v, 2, 'Nara', target);
    v.added_city_upkeep = 7;
    for (let i = 0; i < 6; i++) addCity(v, 0, `Own ${i}`, at(2 + i, 2));
    const forecast = charge(horse, addUnit(v, 2, 'Spearman', at(target.q + 1, target.r)));
    render(<ForecastCard forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(byTestId('capture-city-upkeep').textContent).toBe('If you take it: −7 Gold a turn city upkeep (7th city)');
    v.added_city_upkeep = 0;
    render(<ForecastCard forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(container.querySelector('[data-testid="capture-city-upkeep"]')).toBeNull();
  });
  it('shows the held point for capturing a rival original capital, even one taken before', async () => {
    const { v, horse, target } = await scene();
    const city = addCity(v, 2, 'Nara', target);
    city.original_capital = true;
    city.original_capital_of = 2;
    const forecast = charge(horse, addUnit(v, 2, 'Spearman', at(target.q + 1, target.r)));
    render(<ForecastCard forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(byTestId('forecast-capital-vp').querySelector(':scope > span:last-child')!.textContent).toBe('+1 VP while you hold Nara');
    expect(byTestId('forecast-capital-vp').querySelector('.vh-seal')).not.toBeNull();
    // A point scored on an earlier capture does not stop the next one: the point follows the city.
    v.players.find((p) => p.id === v.me)!.vp_sources.push([{ kind: 'CapitalTaken', capital: city.id }, 1]);
    render(<ForecastCard forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(byTestId('forecast-capital-vp')).not.toBeNull();
  });

  it('says a city you founded comes home with its full population, and only then (#2105)', async () => {
    const { v, horse, target } = await scene();
    const city = addCity(v, 2, 'Kazan', target);
    const forecast = charge(horse, addUnit(v, 2, 'Spearman', at(target.q + 1, target.r)));
    render(<ForecastCard forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(container.querySelector('[data-testid="forecast-homecoming"]')).toBeNull();
    city.founder = 0;
    render(<ForecastCard forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(byTestId('forecast-homecoming').textContent).toBe('If you take it, Kazan keeps its full population (you founded it).');
    // A good line, never the red risk bar (#2110 review).
    expect(byTestId('forecast-homecoming').className).toBe('forecast-vp');
    render(<ForecastSummary forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(byTestId('forecast-homecoming').textContent).toBe('If you take it, Kazan keeps its full population (you founded it).');
    // A shot never takes the city, so it says nothing about population.
    render(<ForecastCard forecast={{ ...forecast, ranged: true }} ranged view={v} unit={horse} target={city.pos} />);
    expect(container.querySelector('[data-testid="forecast-homecoming"]')).toBeNull();
  });

  it('shows the Gold a Celtic city attack would sack', async () => {
    const { v, horse, target } = await scene();
    v.players.find((p) => p.id === v.me)!.faction = 'Celts';
    const city = addCity(v, 2, 'Nara', target);
    const forecast = { ...charge(horse, addUnit(v, 2, 'Spearman', at(target.q + 1, target.r))), sack_gold: 180 };
    render(<ForecastCard forecast={forecast} ranged={false} view={v} unit={horse} target={city.pos} />);
    expect(byTestId('forecast-sack').textContent).toBe('Sack: +180 Gold (60 per population)');
  });
  it('puts a severe aftermath directly under the header and states the fortification assumption', async () => {
    const { v, horse, archer, target } = await scene();
    render(<ForecastCard forecast={charge(horse, archer)} ranged={false} view={v} unit={horse} target={target} />);
    const line = byTestId('forecast-aftermath');
    expect(line.getAttribute('data-risk')).toBe('Likely lost');
    expect(line.textContent).toMatch(/Nara's walls \(−\d+\) and 2 Spearmen \(−\d+ each, \+\d+ vs mounted\) can reach it\. Likely lost\.$/);
    expect(line.textContent).toContain(`+${classBonusStrength(unitStatsFor('India', 'Spearman').strength)} vs mounted`);
    const card = container.querySelector('.forecast')!;
    // Header, then the aftermath, before the sides.
    expect(card.children[0].className).toContain('forecast-head');
    expect(card.children[1]).toBe(line);
    expect(byTestId('forecast-fortify').textContent).toMatch(/^This assumes the Archer stays fortified \(\+6 strength\)\. If it fires first, it loses that bonus, and then you destroy it\.$/);
  });

  it('shows a Safe aftermath below the sides, quietly', async () => {
    const { v, horse, archer, target } = await scene();
    v.units = v.units.filter((u) => u.kind !== 'Spearman');
    v.cities = [];
    render(<ForecastCard forecast={charge(horse, archer)} ranged={false} view={v} unit={horse} target={target} />);
    const line = byTestId('forecast-aftermath');
    expect(line.getAttribute('data-risk')).toBe('Safe');
    expect(line.className).not.toContain('severe');
    expect(container.querySelector('.forecast')!.children[1]).not.toBe(line);
  });

  it('the touch summary carries both lines too', async () => {
    const { v, horse, archer, target } = await scene();
    render(<ForecastSummary forecast={charge(horse, archer)} ranged={false} view={v} unit={horse} target={target} />);
    expect(byTestId('forecast-aftermath').textContent).toContain('Likely lost');
    expect(byTestId('forecast-fortify').textContent).toContain('stays fortified');
  });

  it('a Spartan melee defender that destroys your attacker heals back: headline and bar, only on that outcome (#2098)', async () => {
    const v = await arenaView('Russia');
    v.players.find((p) => p.id === 2)!.faction = 'Sparta';
    const attacker = addUnit(v, 0, 'Pikeman', at(8, 5), { hp: 30 });
    const defender = addUnit(v, 2, 'Spearman', at(9, 5));
    // The exact outcome: your Pikeman is destroyed, the Spartan keeps 79 health.
    const kill = { ...charge(attacker, defender), win_chance: 0, loss_chance: 100, expected_damage_to_attacker: 30, expected_damage_to_defender: 21 };
    render(<ForecastCard forecast={kill} ranged={false} view={v} unit={attacker} target={defender.pos} />);
    expect(byTestId('forecast-outcome').textContent).toBe('▼ The Spartan Hoplite loses 21 health, then heals to full for the kill.');
    expect(byTestId('forecast-defender-hp').textContent).toBe('Health 100 → 79 → 100');
    render(<ForecastSummary forecast={kill} ranged={false} view={v} unit={attacker} target={defender.pos} />);
    expect(container.textContent).toContain('health 100 → 79 → 100');
    // The phone strip is its own model: it carries the heal too.
    expect(forecastStrip(kill, forecastModel(kill, false, v, attacker, defender.pos, []), { ranged: false })).toMatchObject({ them: { after: 79, healTo: 100 }, why: 'Spartan Hoplite heals to full.' });
    // Both survive: no heal anywhere.
    const both = { ...kill, loss_chance: 0, expected_damage_to_attacker: 20 };
    render(<ForecastCard forecast={both} ranged={false} view={v} unit={attacker} target={defender.pos} />);
    expect(byTestId('forecast-outcome').textContent).not.toContain('heals');
    expect(byTestId('forecast-defender-hp').textContent).toBe('Health 100 → 79');
    // A Spartan Archer does not heal, nor does a game with the rule off.
    const archer = addUnit(v, 2, 'Archer', at(9, 6));
    render(<ForecastCard forecast={kill} ranged={false} view={v} unit={attacker} target={archer.pos} />);
    expect(byTestId('forecast-defender-hp').textContent).toBe('Health 100 → 79');
    v.rule_experiments = { faction_rules_off: ['sparta_kill_heal'] };
    render(<ForecastCard forecast={kill} ranged={false} view={v} unit={attacker} target={defender.pos} />);
    expect(byTestId('forecast-defender-hp').textContent).toBe('Health 100 → 79');
    expect(byTestId('forecast-outcome').textContent).not.toContain('heals');
  });

  it('your Spartan that kills alone shows the heal like the victim side: arrow, healed figure and headline (#2113 review)', async () => {
    const v = await arenaView('Sparta');
    const attacker = addUnit(v, 0, 'Spearman', at(8, 5), { hp: 40 });
    const defender = addUnit(v, 2, 'Spearman', at(9, 5), { hp: 15 });
    // The playtest case: your Hoplite on 40 destroys a Spearman on 15 and takes 20, then heals to full.
    const kill = { ...charge(attacker, defender), win_chance: 100, loss_chance: 0, expected_damage_to_attacker: 20, expected_damage_to_defender: 15 };
    render(<ForecastCard forecast={kill} ranged={false} view={v} unit={attacker} target={defender.pos} />);
    expect(byTestId('forecast-attacker-hp').textContent).toBe('Health 40 → 20 → 100');
    expect(byTestId('forecast-outcome').textContent).toBe('▲ Your Spartan Hoplite loses 20 health, then heals to full for the kill.');
    expect(byTestId('forecast-outcome').textContent).not.toContain('take more damage');
    // The exact heal replaces the general rule line.
    expect(container.querySelector('[data-testid="forecast-sparta-kill-heal"]')).toBeNull();
    render(<ForecastSummary forecast={kill} ranged={false} view={v} unit={attacker} target={defender.pos} />);
    expect(container.textContent).toContain('health 40 → 20 → 100');
    // The strip says why health jumps to 100 (#2160).
    expect(forecastStrip(kill, forecastModel(kill, false, v, attacker, defender.pos, []), { ranged: false })).toMatchObject({ you: { after: 20, healTo: 100 }, why: 'Your Spartan Hoplite heals to full.' });
    // With another melee attacker on the tile the 100 is shared: no exact figure, the general line instead.
    const mate = addUnit(v, 0, 'Spearman', at(9, 4), { hp: 50 });
    render(<ForecastCard forecast={kill} ranged={false} view={v} unit={attacker} target={defender.pos} partners={[{ unit: mate.id, forecast: kill }]} />);
    expect(byTestId('forecast-attacker-hp').textContent).not.toContain('→ 100');
    expect(byTestId('forecast-sparta-kill-heal').className).not.toContain('forecast-note');
    // Rule off: no heal.
    v.rule_experiments = { faction_rules_off: ['sparta_kill_heal'] };
    render(<ForecastCard forecast={kill} ranged={false} view={v} unit={attacker} target={defender.pos} />);
    expect(byTestId('forecast-attacker-hp').textContent).toBe('Health 40 → 20');
    expect(byTestId('forecast-outcome').textContent).toContain('You take more damage');
  });

  it('shows Spartan kill-heal only for melee infantry and respects sparta_kill_heal ablation', async () => {
    for (const kind of ['Spearman', 'Phalangite', 'Infantry'] as const) {
      const v = await arenaView('Sparta');
      const attacker = addUnit(v, 0, kind, at(8, 5));
      const defender = addUnit(v, 2, 'Archer', at(9, 5));
      // Not a certain lone kill, so the card gives the general rule rather than an exact heal.
      const f = { ...charge(attacker, defender), win_chance: 0 };
      render(<ForecastCard forecast={f} ranged={false} view={v} unit={attacker} target={defender.pos} />);
      expect(byTestId('forecast-sparta-kill-heal').textContent).toBe('A kill heals up to 100 health, shared by your melee units that hit the target.');
      render(<ForecastSummary forecast={f} ranged={false} view={v} unit={attacker} target={defender.pos} />);
      expect(byTestId('forecast-sparta-kill-heal').textContent).toBe('A kill heals up to 100 health, shared by your melee units that hit the target.');

      // Ablation: sparta_kill_heal off hides the note even for melee infantry.
      v.rule_experiments = { faction_rules_off: ['sparta_kill_heal'] };
      render(<ForecastCard forecast={f} ranged={false} view={v} unit={attacker} target={defender.pos} />);
      expect(container.querySelector('[data-testid="forecast-sparta-kill-heal"]')).toBeNull();
      render(<ForecastSummary forecast={f} ranged={false} view={v} unit={attacker} target={defender.pos} />);
      expect(container.querySelector('[data-testid="forecast-sparta-kill-heal"]')).toBeNull();
    }

    for (const kind of ['Archer', 'Horseman', 'Tank'] as const) {
      const v = await arenaView('Sparta');
      const attacker = addUnit(v, 0, kind, at(8, 5));
      const defender = addUnit(v, 2, 'Spearman', at(9, 5));
      const ranged = kind === 'Archer';
      const f = { ...charge(attacker, defender), ranged };
      render(<ForecastCard forecast={f} ranged={ranged} view={v} unit={attacker} target={defender.pos} />);
      expect(container.querySelector('[data-testid="forecast-sparta-kill-heal"]')).toBeNull();
      render(<ForecastSummary forecast={f} ranged={ranged} view={v} unit={attacker} target={defender.pos} />);
      expect(container.querySelector('[data-testid="forecast-sparta-kill-heal"]')).toBeNull();
    }
  });
});
