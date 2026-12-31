// A city under attack (user, 2026-10-08, Switzerland T59): your Waypost has three enemy Spearmen
// beside it, lost HP last turn and has only Walls to hold them, so it is a short count from
// falling. The rival is an AI at War, so ending the turn resolves their attack in the core.
// Injected visual fixture only; not imported by the app.
import { distance, fromOffset, neighbors, ring, tileIndex, hexEq } from '../hex';
import { spawnUnit } from './fixtureEngine';
import { refreshVision } from './fixtureEngine';
import { wallsFixture } from './wallsFixture';

/**
 * `fresh`: the siege has only just arrived (full HP, no Walls, nothing lost yet), so ending the turn
 * has the AI's three Spearmen strike it for real (they never attack a walled city) and the city
 * survives to show the aftermath. Otherwise it is a turn into the siege, at 120 HP behind Walls.
 * `alarms`: how many of your cities are under attack at once (up to 4); the rivals' cities change hands to make them.
 * `approach`: the two Spearmen are still three tiles out (the early warning, not an attack): full HP, nothing lost.
 */
export function siegeFixture({ fresh = false, approach = false, alarms = 1 } = {}) {
  const setup = wallsFixture();
  const f = setup.fixture;
  // The rivals are AIs, so a turn resolves when we end it.
  for (const p of [1, 2]) { f.players[p].isHuman = false; f.setup.players[p].is_human = false; }
  const own = f.cities.find((c) => c.id === setup.own)!;
  own.name = 'Waypost Seven';
  own.population = 3;
  own.buildings = fresh ? [] : ['Walls'];
  own.wallsLevel = fresh ? 0 : 1;
  own.hp = fresh ? 200 : 120;
  if (!fresh) own.lastAttackedTurn = f.turn - 1;
  if (approach) { own.hp = 200; own.buildings = []; own.wallsLevel = 0; own.lastAttackedTurn = undefined; }
  const free = (approach ? ring(own.pos, 3) : neighbors(own.pos)).filter((h) => f.terrain[tileIndex(h, f.width, f.height)] === 'Plains'
    && !f.units.some((u) => hexEq(u.pos, h)) && !f.cities.some((c) => hexEq(c.pos, h)));
  const attackers = free.slice(0, approach ? 2 : 3).map((h) => spawnUnit(f, 1, 'Spearman', h, false));
  for (const [i, id] of [setup.walled, setup.open, setup.bastion].slice(0, alarms - 1).entries()) {
    const city = f.cities.find((c) => c.id === id)!;
    f.owner.forEach((o, tile) => { if (o === city.owner && f.tileCity[tile] === id) f.owner[tile] = 0; });
    city.owner = 0;
    city.name = ['Granary Bend', 'Copper Hill', 'Northwatch'][i];
    city.hp = 150;
    city.lastAttackedTurn = f.turn - 1;
    for (const u of f.units.filter((u) => distance(u.pos, city.pos) <= 1)) u.owner = 1;
  }
  // With your army beside the rival's capital, its Spearmen would go home to defend it.
  if (fresh) f.units = f.units.filter((u) => u.owner !== 0 || !f.cities.some((c) => c.owner === 1 && distance(c.pos, u.pos) <= 1));
  spawnUnit(f, 0, 'Scout', fromOffset(2, 8), false);
  refreshVision(f);
  return { ...setup, attackers: attackers.map((u) => u.id) };
}
