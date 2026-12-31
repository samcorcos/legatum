// A wounded, garrisoned rival city beside two of your Spearmen, for the combined city-attack forecast (user, 2026-10-19, T187 Lugano).
// Injected visual fixture only; not imported by the app. Built on the walls fixture's map.
import { fromOffset, hexEq, neighbors } from '../hex';
import { spawnUnit } from './fixtureEngine';
import { refreshVision } from './fixtureEngine';
import { wallsFixture } from './wallsFixture';

/** `big`: two more Spearmen and an Archer beside Berea, for the largest pooled case (with two Bombers added to the save). */
export function assaultFixture(big = false) {
  const w = wallsFixture();
  const f = w.fixture;
  const city = f.cities.find((c) => c.id === w.open)!;
  city.hp = 40;
  const garrison = spawnUnit(f, city.owner, 'Spearman', city.pos, false);
  garrison.fortify = 3;
  const second = spawnUnit(f, 0, 'Spearman', fromOffset(12, 6), false);
  // The same fight at a walled city, which also fires first: the card must still fit the window.
  const walled = f.cities.find((c) => c.id === w.walled)!;
  walled.hp = 12; // Walls halve each hit: only a small city HP lets the second attack's excess reach the garrison.
  const walledGarrison = spawnUnit(f, walled.owner, 'Spearman', walled.pos, false);
  walledGarrison.fortify = 3;
  walledGarrison.hp = 10; // The pooled second strike clears the garrison, keeping the complete card visible.
  const secondWalled = spawnUnit(f, 0, 'Spearman', fromOffset(8, 4), false);
  const free = neighbors(walled.pos).filter((h) => f.terrain[h.r * f.width + h.q + Math.floor(h.r / 2)] === 'Plains'
    && !f.units.some((u) => hexEq(u.pos, h)) && !f.cities.some((c) => hexEq(c.pos, h)));
  const more = big ? [spawnUnit(f, 0, 'Spearman', free[0]!, false).id, spawnUnit(f, 0, 'Spearman', free[1]!, false).id] : [];
  const archer = big ? spawnUnit(f, 0, 'Archer', free[2]!, false).id : -1;
  refreshVision(f);
  return {
    ...w, garrison: garrison.id,
    open: { city: w.open, pos: city.pos, first: w.nearOpen, second: second.id, hp: 40 },
    walled: { city: w.walled, pos: walled.pos, first: w.nearWalled, second: secondWalled.id, hp: 12, more, archer },
  };
}

/** One shot empties the city, the second can't kill its only remaining population. */
export function lastPopulationFixture() {
  const { fixture, open, garrison } = assaultFixture();
  fixture.units = fixture.units.filter((u) => u.id !== garrison);
  const city = fixture.cities.find((c) => c.id === open.city)!;
  Object.assign(city, { hp: 5, population: 1 });
  const archers = [1, 2].map((q) => spawnUnit(fixture, 0, 'Archer', { q: city.pos.q + q, r: city.pos.r }, false).id);
  const shots = archers.map((unit) => ({ type: 'RangedAttack' as const, unit, target: city.pos }));
  return { fixture, open, city, shots };
}
