import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { KESHIG_KIND, unitStatsFor } from './data';
import { relationWith } from './diplomacy';
import { foreignCityChoice } from './foreignCity';
import { assaultText, forecastModel } from './forecastModel';
import { forecastLines } from './forecastWhy';
import { assaultAlongside } from './map/battlePreview';
import { assaultFixture, lastPopulationFixture } from './test/assaultFixture';
import { coreFixture } from './test/coreFixture';
import { spawnUnit } from './test/fixtureEngine';
import type { Order } from './types';
import { assaultShareLines, cityFireOutcome, homecoming } from './ui/forecastWarnings';
import { WasmClient } from './wasmClient';
import { Game } from './wasm-pkg/legatum.js';

describe('combat forecasts against the engine', () => {
  const client = new WasmClient(Game);

  it('offers a Keshig a charge or shot only within reach and when war is possible', () => {
    const { fixture, open, city } = lastPopulationFixture();
    client.load(coreFixture(fixture));
    const view = client.view(0);
    const target = view.cities.find((c) => c.id === city.id)!;
    const unit = view.units.find((u) => u.id === open.first)!;
    const stats = unitStatsFor('Mongols', KESHIG_KIND);
    Object.assign(unit, { kind: KESHIG_KIND, ranged: stats.ranged, range: stats.range, max_moves: stats.moves });
    const choice = (orders: Order[] = []) => foreignCityChoice(view, target, unit.id, orders)!;
    expect(choice()).toMatchObject({ atWar: true, canAttack: true, canShoot: true, ranged: false });
    const team = choice().team;
    relationWith(view, team)!.state = 'Peace';
    view.diplomacy!.actions = [];
    expect(choice()).toMatchObject({ declared: false, canAttack: false, canShoot: false });
    const war = { type: 'DeclareWar', against: team } as const;
    view.diplomacy!.actions.push({ order: war, effective_turn: view.turn, cost: 0, blocked_reason: null });
    expect(choice()).toMatchObject({ declared: false, canAttack: true, canShoot: true });
    expect(choice([war])).toMatchObject({ declared: true, canAttack: true, canShoot: true });
    unit.pos = { ...target.pos, q: target.pos.q + Math.max(stats.range, stats.moves) + 1 };
    expect(choice([war])).toMatchObject({ inRange: false, canAttack: false, canShoot: false });
  });

  it.each([11, 60])('keeps the capture with the group in either attack order at %i health (#4954)', (hp) => {
    const { fixture, open, garrison } = assaultFixture();
    const city = fixture.cities.find((c) => c.id === open.city)!;
    city.hp = 0;
    fixture.units.find((u) => u.id === garrison)!.hp = 35;
    fixture.units.find((u) => u.id === open.first)!.hp = hp;
    for (const [queued, selected] of [[open.first, open.second], [open.second, open.first]]) {
      client.load(coreFixture(fixture));
      const view = client.view(0);
      const unit = view.units.find((u) => u.id === selected)!;
      const orders = [queued, selected].map((unit) => ({ type: 'MoveUnit' as const, unit, to: city.pos }));
      const f = client.forecast(0, selected, city.pos, 'Melee')!;
      const a = client.assault(0, selected, city.pos, 'Melee', assaultAlongside(view, selected, city.pos, orders))!;
      const model = forecastModel(f, false, view, unit, city.pos, orders, a);
      const lines = assaultShareLines(a, city.name, (x) => x.kind, (kind) => kind, selected);
      expect(lines).toHaveLength(2);
      for (const line of lines) expect(line).toMatch(/^Spearman: −\d+ health to the garrison$/);
      expect(assaultText(model, view)?.capture).toBe(`${city.name} is captured this turn.`);
      expect(model.lockWarning).toBe(`One unit stays as ${city.name}'s garrison until Peace.`);

      client.endTurn({ 0: orders, 1: [], 2: [] });
      const next = client.view(0);
      expect(next.cities.find((c) => c.id === city.id)?.owner).toBe(0);
      expect(next.units.find((u) => u.id === open.second)?.pos).toEqual(city.pos);
      expect(next.units.some((u) => u.id === open.first)).toBe(hp === 60);
      const survivor = next.units.find((u) => u.id === selected);
      expect(model.loss === 100).toBe(!survivor);
      if (!survivor) expect(model.headline.title).toBe('Your Spearman will be destroyed');
    }
  });

  it('distinguishes shots alone, capture and a surviving garrison', () => {
    for (const outcome of ['last population', 'shots only', 'captured', 'held']) {
      const { fixture, open, city, shots } = lastPopulationFixture();
      const melee = outcome !== 'shots only';
      if (outcome === 'captured') city.population = 2;
      if (outcome === 'held') {
        city.hp = 0;
        spawnUnit(fixture, 1, 'Tank', city.pos, false);
        shots.length = 0;
      }
      client.load(coreFixture(fixture));
      const view = client.view(0);
      const orders = melee ? [...shots, { type: 'MoveUnit' as const, unit: open.first, to: city.pos }] : shots;
      for (const { unit: id } of orders) {
        const unit = view.units.find((u) => u.id === id)!;
        const ranged = id !== open.first;
        const target = view.cities.find((c) => c.id === city.id)!;
        expect(foreignCityChoice(view, target, id, [])).toMatchObject({ atWar: true, ranged, inRange: true });
        const mode = ranged ? 'Ranged' : 'Melee';
        const f = client.forecast(0, id, city.pos, mode)!;
        const a = client.assault(0, id, city.pos, mode, assaultAlongside(view, id, city.pos, orders))!;
        const model = forecastModel(f, ranged, view, unit, city.pos, [], a);
        // Ranged fire kills one of two people, but never the last one (#4380).
        expect((a.shares ?? []).filter((x) => x.population).map((x) => x.unit)).toEqual(outcome === 'captured' ? [shots[1].unit] : []);
        if (outcome === 'held') {
          expect(assaultText(model, view, homecoming(target, unit, ranged))?.capture).toContain('is not captured this turn');
        } else if (melee) {
          expect(model.lockWarning).toBe(`${ranged ? 'One unit' : 'Your Spearman'} stays as ${city.name}'s garrison until Peace.`);
          expect(assaultShareLines(a, city.name, (x) => x.kind, (kind) => kind, id)).toContain('Spearman: takes the city');
          expect(assaultText(model, view, homecoming(target, unit, ranged))?.capture).toBe(`${city.name} is captured this turn.`);
        } else {
          expect(a.can_capture).toBe(false);
          expect(model.headline.title).not.toMatch(/^Destroys/);
        }
      }
    }
  });

  it.each([
    // Starting HP, population, health after the turn. Shots never take the last one.
    [35, 1, 6], [5, 1, 0],
    [29, 2, 0], [33, 2, 2], [57, 2, 28], [61, 2, 33],
  ])('counts only city fire against a %i HP Spearman after shots empty a population %i city', async (hp, population, remaining) => {
    const { fixture, open, city, shots } = lastPopulationFixture();
    city.population = population;
    city.buildings = ['Walls'];
    city.wallsLevel = 1;
    fixture.units.find((u) => u.id === open.first)!.hp = hp;
    // Leave one health on the Walls so the city fires and the first Archer breaks through.
    client.load(coreFixture(fixture).replace('"walls_level":1,"hp":5', '"walls_level":1,"walls_damage":99,"hp":5'));
    const view = client.view(0);
    const unit = view.units.find((u) => u.id === open.first)!;
    const f = client.forecast(0, unit.id, city.pos, 'Melee')!;
    const fire = cityFireOutcome(f, 'India', unit.kind)!;
    if (hp < 61) expect(fire.canDie).toBe(true);
    const lost = remaining === 0;
    expect(fire.fire >= hp).toBe(lost);
    const a = client.assault(0, unit.id, city.pos, 'Melee', assaultAlongside(view, unit.id, city.pos, shots))!;
    expect(a.reply).toBe(0);
    const capture = !lost;
    expect(a.capture_chance).toBe(capture ? 100 : 0);
    client.endTurn({ 0: [...shots, { type: 'MoveUnit', unit: unit.id, to: city.pos }], 1: [], 2: [] });
    const next = client.view(0);
    expect(next.units.find((u) => u.id === unit.id)?.hp ?? 0).toBe(remaining);
    expect(next.cities.find((c) => c.id === city.id)?.owner === 0).toBe(capture);
    const model = forecastModel(f, false, view, unit, city.pos, [], a);
    const { notes } = forecastLines(f, model, view, unit, city.pos, { ranged: false });
    expect(model.loss >= 100).toBe(lost);
    expect([model.headline.title, ...notes.map((n) => n.text)].join(' ').includes('will be destroyed')).toBe(lost);
    if (!lost) expect(model.hpAfter).toBe(remaining);
    const { ForecastCard, ForecastSummary } = await import('./ui/ForecastCard');
    const props = { forecast: f, ranged: false, view, unit, target: city.pos, assault: a };
    for (const component of [ForecastCard, ForecastSummary]) {
      const text = renderToStaticMarkup(createElement(component, props)).replace(/<[^>]*>/g, '');
      expect(text).toContain(`${hp} → ${lost ? 'lost' : remaining}`);
      expect(text.includes('will be destroyed')).toBe(lost);
    }
  });

  it('uses the wounded city’s reply even with a single melee attacker', () => {
    const { fixture, open, city, shots } = lastPopulationFixture();
    Object.assign(city, { hp: 45, population: 3 });
    fixture.units.find((u) => u.id === open.first)!.hp = 25;
    client.load(coreFixture(fixture));
    const view = client.view(0);
    const unit = view.units.find((u) => u.id === open.first)!;
    const f = client.forecast(0, unit.id, city.pos, 'Melee')!;
    const orders = [shots[0], { type: 'MoveUnit' as const, unit: unit.id, to: city.pos }];
    const a = client.assault(0, unit.id, city.pos, 'Melee', assaultAlongside(view, unit.id, city.pos, orders))!;
    expect(a).toMatchObject({ reply: 24, capture_chance: 100 });
    client.endTurn({ 0: orders, 1: [], 2: [] });
    expect(client.view(0).units.find((u) => u.id === unit.id)?.hp).toBe(1);
    const model = forecastModel(f, false, view, unit, city.pos, [], a);
    const { notes } = forecastLines(f, model, view, unit, city.pos, { ranged: false });
    expect(model.hpAfter).toBe(1);
    expect(model.loss).toBeLessThan(100);
    expect(model.headline.title).not.toContain('destroyed');
    expect(notes.some((n) => n.key === 'risk')).toBe(false);
  });

  it('uses the post-volley Celtic reward for either land selection, including held shots', () => {
    for (const [hp, off, gold] of [[5, [], 120], [200, [], 180], [0, [], 180],
      [5, ['celts_no_keep'], undefined], [5, ['celts_sack'], 0]] as const) {
      const { fixture, open, garrison } = assaultFixture();
      fixture.players[0].faction = fixture.setup.players[0].faction = 'Celts';
      fixture.setup.rule_experiments = { faction_rules_off: [...off] };
      fixture.units = fixture.units.filter((u) => u.id !== garrison);
      const city = fixture.cities.find((c) => c.id === open.city)!;
      Object.assign(city, { hp, originalCapital: false });
      const target = city.pos;
      const archers = [1, 2].map((q) => spawnUnit(fixture, 0, 'Archer', { q: target.q + q, r: target.r }, false).id);
      client.load(coreFixture(fixture));
      const view = client.view(0);
      const orders = [...archers.map((unit) => ({ type: 'RangedAttack' as const, unit, target })),
        { type: 'MoveUnit' as const, unit: open.first, to: target }];
      for (const id of [open.first, ...archers]) {
        const unit = view.units.find((u) => u.id === id)!;
        const ranged = id !== open.first;
        const mode = ranged ? 'Ranged' : 'Melee';
        const f = client.forecast(0, id, target, mode)!;
        const a = client.assault(0, id, target, mode, assaultAlongside(view, id, target, orders))!;
        expect(a.sack_gold).toBe(gold);
        const model = forecastModel(f, ranged, view, unit, target, [], a);
        const note = forecastLines(f, model, view, unit, target, { ranged }).notes.find((n) => n.key === 'sack');
        if (gold) {
          expect(note?.tone).toBe(hp === 200 ? 'plain' : 'good');
          expect(note?.text).toContain(`+${gold} Gold`);
        } else {
          expect(note).toBeUndefined();
        }
        if (ranged) {
          const lone = client.assault(0, id, target, mode, [])!;
          const shot = forecastModel(f, true, view, unit, target, [], lone);
          expect(forecastLines(f, shot, view, unit, target, { ranged }).notes.some((n) => n.key === 'sack')).toBe(false);
        }
      }
    }
  });
});
