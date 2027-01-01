// What the card says when an aircraft's strike picker hovers a garrisoned city (#5029), from the engine to the two health bars.
// @vitest-environment happy-dom
import { cleanup, render, renderHook } from '@testing-library/react';
import { afterEach, beforeAll, expect, it } from 'vitest';
import { hexEq } from '../hex';
import { useGame } from '../store';
import { assaultFixture } from '../test/assaultFixture';
import { coreFixture } from '../test/coreFixture';
import { FixtureClient } from '../test/fixtureEngine';
import type { Order } from '../types';
import { ForecastCard } from '../ui/ForecastCard';
import { loadWasmModule } from '../wasmClient';
import { useAirPicker } from './tilePickers';

beforeAll(async () => { await loadWasmModule(); });
afterEach(() => { cleanup(); useGame.setState(useGame.getInitialState(), true); });

function hover(hp: number, { walls = false, airDefence = false, second = false, plane = 901, empty = false } = {}) {
  const w = assaultFixture(), city = w.fixture.cities.find((c) => c.id === w.walled.city)!;
  Object.assign(city, { hp, wallsLevel: walls ? 3 : 0, buildings: walls ? ['Walls'] : airDefence ? ['AirDefence'] : [] });
  w.fixture.units.find((u) => u.owner === city.owner && hexEq(u.pos, city.pos))!.hp = 100;
  if (empty) w.fixture.units = w.fixture.units.filter((u) => !hexEq(u.pos, city.pos));
  const client = new FixtureClient();
  // Aircraft live in a hangar. The save holds numbers JSON.parse would round, so they go in as text.
  client.load(coreFixture(w.fixture).replace(/^\{/, `{"aircraft":${JSON.stringify([900, 901].map((id) => ({ id, kind: 'Bomber', city: w.own, hp: 100 })))},`)
    .replace(/"next_unit_id":\d+/, '"next_unit_id":902'));
  const view = client.view(0), target = w.walled.pos;
  const orders: Order[] = second ? [{ type: 'AirStrike', plane: 1801 - plane, target }] : [];
  useGame.setState({ client, humans: [0], seat: 0, views: [view], orders: [orders], errors: [[]], air: { plane, what: 'strike', hover: null } });
  const { airForecast, airShot } = renderHook(() => useAirPicker(client, view, { kind: 'air', id: plane }, orders, undefined, target, 0, false)).result.current;
  const card = render(<ForecastCard forecast={airForecast!} assault={airForecast!.air_assault} ranged view={view} unit={airShot!.unit} target={target} />).container;
  return { garrison: card.querySelector('[data-testid="forecast-assault-garrison"]')?.textContent, text: card.textContent, assault: airForecast!.air_assault };
}

it('one strike that leaves the city standing shows an unhurt garrison', () => {
  const { garrison, assault } = hover(200, { walls: true });
  expect(assault).toMatchObject({ attacks: 1, garrison: { hp: 100, hp_after: 100 } });
  expect(garrison).toMatch(/no damage/);
});

it('one strike that takes the city to 0 shows what carries over to the garrison', () => {
  const { garrison, assault } = hover(5);
  expect(assault!.city_hp_after).toBe(0);
  expect(assault!.garrison!.hp_after).toBeLessThan(100);
  expect(garrison).toContain(String(assault!.garrison!.hp_after));
});

it('a strike the Air Defence stops hurts neither, and the next one gets through', () => {
  const alone = hover(5, { airDefence: true });
  expect(alone.text).toContain('Air Defence stops the strike');
  expect(alone.garrison).toMatch(/no damage/);
  cleanup();
  const { assault, garrison } = hover(5, { airDefence: true, second: true });
  expect(assault!.garrison!.hp_after).toBeLessThan(100);
  expect(garrison).toContain(String(assault!.garrison!.hp_after));
});

it('aiming the strike the Air Defence stops, the card shows what the one already queued does', () => {
  const { assault, garrison, text } = hover(5, { airDefence: true, second: true, plane: 900 });
  expect(assault!.shares!.find((x) => x.unit === 900)!.intercepted).toBe(true);
  expect(text).toContain('Air Defence stops this strike');
  expect(text).toContain('Your other attacks take 5 health from Berea.');
  expect(text).toContain('City 5 → 0');
  expect(garrison).toContain(String(assault!.garrison!.hp_after));
  expect(text).not.toMatch(/no damage/);
});

it('says the same of a city with nobody inside', () => {
  const { assault, garrison, text } = hover(200, { airDefence: true, second: true, plane: 900, empty: true });
  expect(text).toContain('Air Defence stops this strike');
  expect(text).toMatch(new RegExp(`Your other attacks take ${200 - assault!.city_hp_after} health from Berea`));
  expect(text).toContain(`Health 200 → ${assault!.city_hp_after}`);
  expect(garrison).toBeUndefined();
});
