// Fallen, empty cities for the bombardment UI (rules 138): a rival city at 0 health with nobody inside
// and an Archer in range, a one-population rival city, your own exposed city, and an empty barbarian camp.
// Injected visual fixture only; not imported by the app. Built on the walls fixture's map.
import { fromOffset } from '../hex';
import { newBarbarians, refreshVision, spawnUnit } from './fixtureEngine';
import { wallsFixture } from './wallsFixture';

export function bombardFixture() {
  const w = wallsFixture();
  const f = w.fixture;
  const open = f.cities.find((c) => c.id === w.open)!;
  open.hp = 0; open.population = 3;
  const last = f.cities.find((c) => c.id === w.bastion)!;
  last.hp = 0; last.population = 1; last.buildings = [];
  const own = f.cities.find((c) => c.id === w.own)!;
  own.hp = 0; own.buildings = []; own.wallsLevel = 0;
  const archer = spawnUnit(f, 0, 'Archer', fromOffset(11, 7), false);
  const lastArcher = spawnUnit(f, 0, 'Archer', fromOffset(16, 4), false);
  const campAt = fromOffset(6, 8);
  f.setup.barbarians = true;
  f.barbarians = newBarbarians();
  f.barbarians.camps.push({ id: 0, pos: campAt, founded_turn: 1, guard: null, scout: null, raiders: [], scout_report: null, raid: null, next_raid_turn: 0, next_spawn_turn: 99, rite: 0 });
  f.barbarians.next_camp_id = 1;
  f.barbarians.known = { 0: [campAt] } as never;
  const campArcher = spawnUnit(f, 0, 'Archer', fromOffset(5, 7), false);
  // Rivals are AI seats so End turn resolves at once.
  for (const p of f.setup.players.slice(1)) p.is_human = false;
  for (const p of f.players.slice(1)) { p.isHuman = false; p.gold = 0; } // no Gold: they can't buy a garrison in
  refreshVision(f);
  return { ...w, archer: archer.id, lastArcher: lastArcher.id, campArcher: campArcher.id, campAt, openPos: open.pos, lastPos: last.pos, ownPos: own.pos };
}
