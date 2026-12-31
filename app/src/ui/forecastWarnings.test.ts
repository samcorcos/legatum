import { beforeEach, describe, expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import type { CityView, Order, PlayerView } from '../types';
import { withQueuedWars } from '../diplomacy';
import { verbFor } from '../plural';
import { lastCityWarning, compassFrom, cityOccupiedLine, occupationLead, occupationLockWarning, occupationNote, occupationRangedRefusal, occupationRefusal, occupationSelectionNotice, occupationTileLine, assaultShareLines, assaultSummary, celticSack, civilianCaptureRace, reinforcementNote, attackerRisk, bankruptcyWarning, cityFireOutcome, cityShotTarget, cityStrikeWarning, cityProductionWarning, disbandUnitLabel, forecastWinLabel, garrisonHeadline, guardLine, liberationLine, idleCitiesNeedingProduction, idleProductionWarning, productionStallText, wallsLine, woundedNearEnemies } from './forecastWarnings';
import type { BattleForecast, UnitView } from '../types';
import { neighbors } from '../hex';
import { ownerName } from '../barbarians';
import { withThe } from '../resources';
import { damage, exactOdds, siegeCover, wallDamagePercent } from '../combat';
import { attacksInMelee, BUILT_IN_SIEGE_NOTE, builtInSiege, itemName, UNIT_KINDS, unitStatsFor } from '../data';
import { forecastModel } from './ForecastCard';
import { healthSplit } from '../forecastModel';
import { Game } from '../wasm-pkg/legatum.js';
import { loadWasmModule } from '../wasmClient';

let view: PlayerView;
let city: CityView;
it('warns when a visible barbarian can reach a civilian before a distant capture order', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  const v = client.view(0);
  const mover = v.units.find((u) => u.owner === v.me && u.military)!;
  const target = { q: 5, r: 5 };
  const enemy = v.players.find((p) => p.team !== v.team)!;
  v.diplomacy.relations.find((r) => [r.a, r.b].includes(enemy.team) && [r.a, r.b].includes(v.team))!.state = 'War';
  v.units.push({ ...mover, id: 900, owner: enemy.id, kind: 'Settler', military: false, pos: target });
  v.units.push({ ...mover, id: 901, owner: 255, kind: 'Spearman', military: true, pos: { q: 4, r: 5 } });
  expect(civilianCaptureRace(v, mover, target, 2)).toBe('Reaches the Settler in 2 steps: barbarian Spearman is already next to it and may capture it first.');
  expect(civilianCaptureRace(v, mover, target, 1)).toBeNull();
  v.units[v.units.length - 1].owner = enemy.id;
  expect(civilianCaptureRace(v, mover, target, 2)).toBeNull();
});
it("the capture race calls a stranger's unit by its plain kind, and a met people's by its own name (#2805)", async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  const v = client.view(0);
  const mover = v.units.find((u) => u.owner === v.me && u.military)!;
  const target = { q: 5, r: 5 };
  const rival = v.players.find((p) => p.team !== v.team)!;
  rival.faction = 'Rome';
  v.units.push({ ...mover, id: 900, owner: 255, kind: 'Settler', military: false, pos: target });
  v.units.push({ ...mover, id: 901, owner: rival.id, kind: 'Phalangite', military: true, pos: { q: 4, r: 5 } });
  v.diplomacy.met = [rival.team];
  expect(civilianCaptureRace(v, mover, target, 2)).toContain(': Legionary is already next to it');
  v.diplomacy.met = [];
  v.diplomacy.relations = [];
  expect(civilianCaptureRace(v, mover, target, 2)).toContain(': Phalangite is already next to it');
});
beforeEach(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'India', 'Ada', 'Bo'));
  client.endTurn({});
  view = client.view(0);
  city = view.cities.find((c) => c.owner === view.me)!;
  city.detail!.idle_production_cap = 60;
  city.detail!.production_stored = 58;
  city.detail!.idle_production_waste = 3;
});

it('warns of an empire’s last city only when a Celtic sack takes it', () => {
  const foe = view.players.find((p) => p.team !== view.team)!;
  const target = { ...city, id: 900, owner: foe.id, founder: foe.id, original_capital: false, occupied_from: undefined, last_city: false } as CityView;
  view.cities.push(target);
  expect(lastCityWarning(view, { ...target, last_city: true })).toBeNull();
  view.players.find((p) => p.id === view.me)!.faction = 'Celts';
  // The core says whether it is the last one its owner has by law, seen or not.
  expect(lastCityWarning(view, target)).toBeNull();
  expect(lastCityWarning(view, { ...target, last_city: true })).toContain('eliminates');
  expect(lastCityWarning(view, { ...target, last_city: true, original_capital: true })).toBeNull();
  // Another army holds it: its owner by law is the one that falls.
  const holder = view.players.find((p) => p.team !== view.team && p.team !== foe.team)!;
  for (const p of [foe, holder]) view.diplomacy.met = [...(view.diplomacy.met ?? []), p.team];
  view.diplomacy.legacy = true;
  const held = lastCityWarning(view, { ...target, last_city: true, owner: holder.id, occupied_from: foe.id });
  expect(held).toContain(`eliminates ${withThe(ownerName(view, foe.id))}`);
});

it('says what taking Constantinople gives and costs, whatever is left', () => {
  const foe = view.players.find((p) => p.team !== view.team)!;
  const third = view.players.find((p) => p.team !== view.team && p.id !== foe.id)!;
  const target = { ...city, id: 900, name: 'Constantinople', owner: foe.id, founder: foe.id, original_capital: true, occupied_from: undefined } as CityView;
  view.cities.push(target);
  foe.cities = 4;
  view.diplomacy.met = [foe.team, third.team];
  expect(lastCityWarning(view, target)).toBeNull();
  const fall = (towns: number, more: object = { camps: true }) => { view.byzantine_capitals = [{ player: foe.id, capital: 900, towns, ...more }]; return lastCityWarning(view, target); };
  const them = withThe(ownerName(view, foe.id));
  const hold = `Hold Constantinople to the end of this turn and ${them} ${verbFor(them, 'fall')}.`;
  const rich = 'Bigger cities become richer camps that hire more raiders.';
  // Only Byzantium falls like this, so an empire not met yet gets no such line, even with War queued on it (#4553).
  const peace = view.diplomacy.relations;
  view.diplomacy.relations = [];
  view.diplomacy.met = [third.team];
  expect(fall(3)).toBeNull();
  expect(lastCityWarning(withQueuedWars(view, [foe.team]), target)).toBeNull();
  view.diplomacy.relations = peace;
  view.diplomacy.met = [foe.team, third.team];
  expect(fall(3)).toBe(`${hold} You keep it, but 3 other cities become barbarian camps and raid you. ${rich}`);
  expect(fall(1)).toBe(`${hold} You keep it, but 1 other city becomes a barbarian camp and raids you. ${rich}`);
  // Under a list of attacks the general rule is left to the Guide.
  expect(lastCityWarning(view, target, true)).toBe(`${hold.replace('to the end of this turn', 'this turn')} 1 other city raids you as a camp.`);
  expect(fall(4, { camps: true, unseen: 2 })).toContain('4 other cities become barbarian camps and raid you, and 2 you have not seen may too.');
  expect(lastCityWarning(view, target, true)).toContain('4 other cities raid you as camps, maybe 2 more.');
  // With nothing left to lose it is still the end of the empire.
  expect(fall(0)).toBe(`${hold} You keep it.`);
  expect(fall(1, {})).toBe(`${hold} You keep it, but 1 other city is destroyed.`);
  // Every occupier keeps what it holds.
  view.cities.push({ ...target, id: 901, owner: view.me, occupied_from: foe.id });
  expect(fall(0)).toBe(`${hold} You keep it and the city you occupy.`);
  expect(fall(1)).toBe(`${hold} You keep it and the city you occupy, but 1 other city becomes a barbarian camp and raids you. ${rich}`);
  view.cities.push({ ...target, id: 902, owner: third.id, occupied_from: foe.id });
  expect(fall(0)).toBe(`${hold} You keep it and the city you occupy. Other armies keep the cities they hold.`);
  fall(3);
  expect(lastCityWarning(view, target, true)).toBe(`${hold.replace('to the end of this turn', 'this turn')} Each army keeps its cities. 3 others raid you as camps.`);
  view.players.find((p) => p.id === view.me)!.faction = 'Celts';
  expect(fall(3)).toContain('3 other cities become barbarian camps.');
  expect(fall(3)).not.toContain(rich);
  expect(lastCityWarning(view, target, true)).toContain('3 others become barbarian camps.');
});

describe('bankruptcy warnings', () => {
  it('names the unit with its faction name and nearest owned city without leaking entity ids', () => {
    view.economy.gold_per_turn.total = -7;
    const nearby = { q: city.pos.q + 1, r: city.pos.r };
    view.economy.bankruptcy = { gold: { total: -3, parts: [['Treasury', 4], ['Unit upkeep', -7]] },
      disband: { unit: 12, kind: 'Pikeman', pos: nearby, city: null } };
    expect(bankruptcyWarning(view)).toBe(`Next turn −3 Gold: Reisläufer near ${city.name} will be disbanded. Switch a city to a Gold project.`);
    view.economy.bankruptcy.disband!.pos = city.pos;
    expect(disbandUnitLabel(view)).toBe(`Reisläufer in ${city.name}`);
    view.players.find((p) => p.id === view.me)!.faction = 'Byzantium';
    view.economy.bankruptcy.disband!.pos = nearby;
    expect(disbandUnitLabel(view)).toBe(`Tagmatic Soldier near ${city.name}`);
    view.economy.bankruptcy.disband!.pos = { q: city.pos.q + 5, r: city.pos.r };
    expect(disbandUnitLabel(view)).toBe(`Tagmatic Soldier (5 tiles from ${city.name})`);
    // Missing owned cities falls back to the faction-specific unit name alone, never #id.
    view.cities = view.cities.filter((c) => c.owner !== view.me);
    expect(disbandUnitLabel(view)).toBe('Tagmatic Soldier');
    expect(bankruptcyWarning(view)).not.toMatch(/#\d+/);
  });

  it('identifies a completing unit by its city and avoids entity ids when the city is missing', () => {
    view.economy.bankruptcy = { gold: { total: -2, parts: [] },
      disband: { unit: null, kind: 'Archer', pos: city.pos, city: city.id } };
    expect(bankruptcyWarning(view)).toBe(`Next turn −2 Gold: Archer (completing in ${city.name}) will be disbanded. Switch a city to a Gold project.`);
    view.economy.bankruptcy.disband!.city = 9999;
    expect(bankruptcyWarning(view)).toBe('Next turn −2 Gold: Archer (completing in a city) will be disbanded. Switch a city to a Gold project.');
    expect(disbandUnitLabel(view)).not.toMatch(/#\d+/);
  });

  it('does not warn for an affordable deficit or an exact-zero forecast', () => {
    view.economy.gold_per_turn.total = -5;
    view.economy.bankruptcy = null;
    expect(bankruptcyWarning(view)).toBeNull();
    view.economy.bankruptcy = { gold: { total: 0, parts: [] }, disband: null };
    expect(bankruptcyWarning(view)).toBeNull();
  });

  it('handles bankruptcy without any military unit to disband', () => {
    view.economy.bankruptcy = { gold: { total: -1, parts: [] }, disband: null };
    expect(bankruptcyWarning(view)).toBe('Next turn −1 Gold: your treasury resets to 0. Switch a city to a Gold project.');
  });
});

describe('city production warnings', () => {
  it('previews the exact no-choice warning for an empty or finishing delegated city', async () => {
    await loadWasmModule();
    city.detail!.build_automation = 'Science';
    city.detail!.production_queue = [];
    city.detail!.options = city.detail!.options.filter((o) => o.item.kind === 'Unit' && o.item.unit === 'Spearman');
    expect(city.detail!.options).toHaveLength(1);
    expect(cityProductionWarning(city, [], undefined, { ...view })).toBe("No economic build is available. Choose this turn's build.");
    expect(idleCitiesNeedingProduction({ ...view }, [])).toContain(city);
    city.detail!.producing = { kind: 'Unit', unit: 'Scout' };
    city.detail!.turns_to_complete = 1;
    expect(cityProductionWarning(city, [], undefined, { ...view })).toContain('No economic build is available');
    expect(idleCitiesNeedingProduction({ ...view }, [])).toContain(city);
    city.detail!.turns_to_complete = 2;
    expect(cityProductionWarning(city, [], undefined, { ...view })).toBeNull();
    expect(idleCitiesNeedingProduction({ ...view }, [])).not.toContain(city);
  });

  it('skips Choose production only on a city’s final raze turn (8.9.29 turn-102 loop)', async () => {
    await loadWasmModule();
    city.detail!.build_automation = null;
    city.detail!.producing = null;
    city.detail!.production_queue = [];
    city.population = 1;
    city.razing = false;
    expect(idleCitiesNeedingProduction({ ...view }, [])).toContain(city);
    // Final-turn start skips Choose production.
    expect(idleCitiesNeedingProduction({ ...view }, [{ type: 'Raze', city: city.id, razing: true }])).not.toContain(city);
    // Ongoing final tick without orders skips Choose production.
    city.razing = true;
    expect(idleCitiesNeedingProduction({ ...view }, [])).not.toContain(city);
    // Queued Stop restores Choose production.
    expect(idleCitiesNeedingProduction({ ...view }, [{ type: 'Raze', city: city.id, razing: false }])).toContain(city);
    // Multi-turn start (pop >= 2) still asks for production because the city survives this turn.
    city.razing = false;
    city.population = 2;
    expect(idleCitiesNeedingProduction({ ...view }, [{ type: 'Raze', city: city.id, razing: true }])).toContain(city);
  });

  it('shows the exact next-turn waste and storage limit', () => {
    expect(idleProductionWarning(city.detail)).toBe('3 Production will be wasted next turn (58/60 stored).');
    city.detail!.production_stored = 80;
    city.detail!.idle_production_waste = 5;
    expect(cityProductionWarning(city)).toBe('5 Production will be wasted next turn (80/60 stored).');
  });

  it('does not call stored or suspended production waste', () => {
    city.detail!.idle_production_waste = 0;
    expect(cityProductionWarning(city)).toBeNull();
    city.detail!.idle_production_waste = 5;
    city.detail!.resistance = 1;
    expect(cityProductionWarning(city)).toBeNull();
    city.detail!.resistance = 0;
    city.detail!.producing = { kind: 'Unit', unit: 'Spearman' };
    expect(idleProductionWarning(city.detail)).toBeNull();
    expect(idleProductionWarning(null)).toBeNull();
  });

  it('explains population and blocked spawn stalls', () => {
    expect(productionStallText({ kind: 'Population', required: 2, available: 1 })).toBe(
      'Build stalled: This build needs population 2 (1 after growth next turn). Its progress is kept; grow the city or choose another build.');
    expect(productionStallText({ kind: 'Population', required: 2, available: 1 }, { kind: 'Unit', unit: 'Settler' })).toBe(
      'Build stalled: Settler needs population 2 (1 after growth next turn). Its progress is kept; grow the city or choose another build.');
    expect(productionStallText({ kind: 'Population', required: 2, available: 1 }, { kind: 'Unit', unit: 'Spearman' }, 'Russia')).toBe(
      'Build stalled: Spearman needs population 2 (1 after growth next turn). Its progress is kept; grow the city or choose another build.');
    expect(productionStallText({ kind: 'SpawnBlocked' })).toBe(
      'Build stalled: no room for the new unit. Move a unit away from the city.');
    expect(productionStallText(null)).toBeNull();
  });

  it('clears an idle warning when production is queued and restores it on cancellation', () => {
    const orders = [{ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } } as const];
    expect(cityProductionWarning(city, orders)).toBeNull();
    expect(idleCitiesNeedingProduction(view, orders)).not.toContain(city);
    expect(cityProductionWarning(city, [])).toContain('3 Production');
  });

  it('does not apply the current build stall to a queued replacement', () => {
    city.detail!.producing = { kind: 'Unit', unit: 'Settler' };
    city.detail!.production_stall = { kind: 'Population', required: 2, available: 1 };
    expect(cityProductionWarning(city)).toContain('Settler needs population 2');
    expect(cityProductionWarning(city, [{ type: 'SetProduction', city: city.id, item: { kind: 'Unit', unit: 'Spearman' } }])).toBeNull();
    expect(cityProductionWarning({ ...city, detail: null })).toBeNull();
  });

  it('treats an explicitly cleared queue as idle and drops the old stall', () => {
    city.detail!.producing = { kind: 'Unit', unit: 'Settler' };
    city.detail!.production_stall = { kind: 'Population', required: 2, available: 1 };
    const orders: Order[] = [{ type: 'SetProductionQueue', city: city.id, queue: [] }];
    expect(cityProductionWarning(city, orders)).toBeNull();
    expect(idleCitiesNeedingProduction(view, orders)).toContain(city);
  });

  it('prioritizes the most wasteful owned idle city without mutating the view', () => {
    const second = { ...city, id: 20, detail: { ...city.detail!, idle_production_waste: 8 } };
    const ally = { ...second, id: 21, owner: 1 };
    view.cities = [city, second, ally];
    expect(idleCitiesNeedingProduction(view, []).map((c) => c.id)).toEqual([20, city.id]);
    expect(view.cities.map((c) => c.id)).toEqual([city.id, 20, 21]);
  });
});

it('explains city entry for ranged units even when using a move attack', async () => {
  const { cityEntryWarning } = await import('./forecastWarnings');
  expect(cityEntryWarning({ kind: 'Archer' })).toBe("Ranged units can't capture cities; move a melee unit in to take it.");
  expect(cityEntryWarning({ kind: 'Spearman' })).toContain('clear every enemy unit');
  // A Keshig charges and captures; only its shot cannot.
  expect(cityEntryWarning({ kind: 'Cataphract' })).toContain('clear every enemy unit');
  expect(cityEntryWarning({ kind: 'Cataphract' }, true)).toBe("A shot can't take a city. Charge it to capture it.");
});

it('no Celtic unit can both shoot and charge to sack a city', async () => {
  const { cityEntryWarning } = await import('./forecastWarnings');
  expect(UNIT_KINDS.filter((kind) => attacksInMelee(kind) && unitStatsFor('Celts', kind).ranged > 0)).toEqual([]);
  expect(cityEntryWarning({ kind: 'Archer' }, true, true)).toBe('Only a melee unit can sack this city.');
  expect(cityEntryWarning({ kind: 'Cataphract' }, false, true)).toBe('To sack this city, your unit must survive and clear every enemy unit in it.');
});

describe('G18 combat warnings', () => {
  const forecast = (over: Partial<BattleForecast>): BattleForecast => ({
    attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 20, parts: [] }, win_chance: 0, loss_chance: 0,
    expected_damage_to_attacker: 30, expected_damage_to_defender: 30, attacker_hp: 100, defender_hp: 100, ranged: false, ...over,
  });

  it('warns on the forecast card when the attacker will be destroyed (combat is exact)', () => {
    expect(attackerRisk(forecast({}), 'Spearman')).toBeNull();
    expect(attackerRisk(forecast({ loss_chance: 100, attacker_hp: 30 }), 'Spearman')).toBe('Your Spearman will be destroyed.');
    expect(attackerRisk(forecast({ attacker_hp: 31 }), 'Spearman')).toBeNull();
    expect(attackerRisk(forecast({ ranged: true, loss_chance: 0, attacker_hp: 1 }), 'Archer')).toBeNull();
  });

  it('flags own units under half HP standing next to enemy military, weakest first', () => {
    const own = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
    const unit = (id: number, owner: number, pos: UnitView['pos'], hp: number): UnitView => ({ ...own, id, owner, pos, hp });
    const near = neighbors(own.pos)[0];
    view.units = [unit(1, view.me, own.pos, 42), unit(2, view.me, neighbors(near)[0], 30), unit(3, 255, near, 100)];
    expect(woundedNearEnemies(view).map((w) => w.text)).toEqual(['Spearman is wounded next to enemies (30 health)', 'Spearman is wounded next to enemies (42 health)']);
    view.units = [unit(1, view.me, own.pos, 50), unit(3, 255, near, 100)];
    expect(woundedNearEnemies(view)).toEqual([]);
    view.units = [unit(1, view.me, own.pos, 20)];
    expect(woundedNearEnemies(view)).toEqual([]);
  });
});

describe('city strike forecast', () => {
  const f = { ranged: false, attacker_hp: 60, city_strike: { city: 1, damage: 21,
    city_strength: { total: 16, parts: [['City', 10], ['Population', 6]] },
    attacker_defense: { total: 16, parts: [['Spearman', 20], ['Wounded', -4]] } } } as unknown as BattleForecast;
  it('says the city fires back, how hard, and at whom, with both breakdowns', () => {
    const w = cityStrikeWarning(f, 'Redoubt', 'Spearman')!;
    expect(w.text).toBe('Redoubt will fire back: −21 health to your Spearman. It fires at the unit with the least health in range.');
    expect(w.details).toContain('The city fires with 16 (City 10, Population +6) against your 16 (Spearman 20, Wounded −4).');
    expect(w.deadly).toBe(false);
  });
  it('warns when the shot could destroy the attacker, and is silent without a shot', () => {
    expect(cityStrikeWarning({ ...f, attacker_hp: 20 }, 'Redoubt', 'Spearman')).toMatchObject({ deadly: true, text: expect.stringContaining('−20 health to your Spearman, which destroys it') });
    expect(cityStrikeWarning({ ...f, city_strike: undefined }, 'Redoubt', 'Spearman')).toBeNull();
  });
});

describe('walled city fire folded into the forecast (playtest-6 H1)', () => {
  // The walls fixture's numbers: a Spearman (20) attacks a population-3 walled city (26, 200 HP).
  const strike = { city: 1, damage: damage(26, 20, 100), city_strength: { total: 26, parts: [] }, attacker_defense: { total: 20, parts: [] } };
  const odds = exactOdds(20, 26, 100, 200, false);
  const f = {
    ranged: false, attacker_strength: { total: 20, parts: [['Spearman', 20]] }, defender_strength: { total: 26, parts: [] },
    win_chance: odds.win, loss_chance: odds.loss, expected_damage_to_attacker: odds.expToAtk, expected_damage_to_defender: odds.expToDef,
    attacker_hp: 100, defender_hp: 200, city_strike: strike,
  } as unknown as BattleForecast;

  it('takes the shot first, then fights at the wounded strength', () => {
    const out = cityFireOutcome(f, 'India', 'Spearman')!;
    expect(out).toEqual(JSON.parse(Game.combat_projection(JSON.stringify({ op: 'cityFireOutcome', forecast: f, faction: 'India', kind: 'Spearman' }))));
    // The shot's exact damage (combat has no roll).
    expect(out.fire).toBe(damage(26, 20, 100));
    // Wounded by the shot, the Spearman attacks weaker: it takes more and deals less than without it.
    expect(out.attack).toBeGreaterThan(f.expected_damage_to_attacker);
    expect(out.dealt).toBeLessThan(f.expected_damage_to_defender);
    expect(out.hpAfter).toBe(100 - out.fire - out.attack);
    expect(out.hpAfter).toBeLessThan(100 - f.expected_damage_to_attacker - 30);
    expect(out).toMatchObject({ win: 0, loss: 0, canDie: false });
  });

  it('counts a shot that destroys the attacker before it attacks', () => {
    const out = cityFireOutcome({ ...f, attacker_hp: 30 }, 'India', 'Spearman')!;
    expect(out.canDie).toBe(true);
    expect(out.loss).toBeGreaterThan(0);
    expect(out.hpAfter).toBeGreaterThanOrEqual(0);
  });

  it('leaves a ranged strike’s damage alone: it fires from the same snapshot as the city', () => {
    const ranged = { ...f, ranged: true, expected_damage_to_attacker: 0, expected_damage_to_defender: exactOdds(20, 26, 100, 200, true).expToDef };
    const out = cityFireOutcome(ranged, 'India', 'Archer')!;
    expect(out.dealt).toBe(ranged.expected_damage_to_defender);
    expect(out.attack).toBe(0);
    expect(out.hpAfter).toBe(100 - out.fire);
  });

  it('shows Wall-reduced fire damage in the card and derives the Siege hint from it', () => {
    const walled = { ...f, ranged: true, walls: { tier: 1, covered: 0, percent: 50, built_in: false, hp: 100, max_hp: 100 } } as BattleForecast;
    const out = cityFireOutcome(walled, 'India', 'Archer')!;
    // The standing Walls bar takes the whole half-damage hit; the city's health takes none.
    expect(out.walls).toBe(exactOdds(20, 26, 100, 200, false, 50).expToDef);
    expect(out.dealt).toBe(0);
    expect(wallsLine(walled, 'Athens', 'Archer', 1, out.walls)?.text)
      .toBe(`Level I Walls halve this hit: ${out.walls} damage, or ${out.walls * 2} with Siege.`);
    const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
    const target = neighbors(attacker.pos)[0];
    view.units = [attacker];
    view.cities.push({ ...city, id: city.id + 100, owner: 1, name: 'Athens', pos: target, walls: true });
    expect(forecastModel(walled, true, view, attacker, target, []).dealt).toBe(out.dealt + out.walls);
  });

  it('ignores wounds for Sparta line infantry, and is null without a shot', () => {
    const wounded = cityFireOutcome(f, 'India', 'Spearman')!, oath = cityFireOutcome(f, 'Sparta', 'Spearman')!;
    expect(oath.dealt).toBeGreaterThan(wounded.dealt);
    expect(cityFireOutcome({ ...f, city_strike: undefined }, 'India', 'Spearman')).toBeNull();
  });

  it('names the city’s target: the weakest of your units in range, by HP then id', () => {
    const rival = { ...city, id: 77, owner: view.players.find((p) => p.team !== view.team)!.id };
    view.diplomacy = { ...view.diplomacy, legacy: true } as PlayerView['diplomacy'];
    const near = neighbors(city.pos);
    const u = (id: number, hp: number, pos = near[0]) => ({ id, owner: view.me, kind: 'Spearman', pos, hp, military: true }) as unknown as UnitView;
    view.units = [u(5, 80), u(3, 80, near[1]), u(9, 100, near[2])];
    expect(cityShotTarget(view, rival)?.id).toBe(3);
    view.units = [u(5, 40), u(3, 80, near[1])];
    expect(cityShotTarget(view, rival)?.id).toBe(5);
    view.units = [u(5, 40, city.pos)];
    expect(cityShotTarget(view, rival)).toBeNull();
  });
});

describe('garrisoned city forecasts (core combat::city_tile_defender)', () => {
  const base: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 16, parts: [] },
    win_chance: 0, loss_chance: 0, expected_damage_to_attacker: 25, expected_damage_to_defender: 34,
    attacker_hp: 100, defender_hp: 200, ranged: false };

  it('says city damage can overflow into the garrison', () => {
    const f = { ...base, garrison: { unit: 9, owner: 1, kind: 'Archer' as const, hp: 100, shielded: true } };
    expect(garrisonHeadline(f, view, 'Epoch', false)).toBe(
      'Epoch takes damage first, then its Archer garrison. A melee attacker captures if the garrison falls.');
    expect(garrisonHeadline({ ...f, ranged: true }, view, 'Epoch', true)).toBe('Epoch takes damage first, then its Archer garrison.');
    expect(forecastWinLabel(f, true, false, false)).toBe('drop it to 0 health');
  });

  it('names the exposed garrison of a fallen city and what destroying it does', () => {
    const f = { ...base, defender_hp: 60, garrison: { unit: 9, owner: 1, kind: 'Spearman' as const, hp: 60, shielded: false } };
    expect(garrisonHeadline(f, view, 'Epoch', false)).toBe('Epoch has fallen: you fight its Spearman garrison (60 health), and destroying it captures the city.');
    expect(garrisonHeadline(f, view, 'Epoch', true)).toBe('Epoch has fallen: this shot hits its Spearman garrison (60 health).');
    expect(garrisonHeadline(f, view, 'Epoch', true, true)).toBe('Epoch has fallen: this strike hits its Spearman garrison (60 health).');
    expect(forecastWinLabel(f, true, false, false)).toBe('kill the garrison, capture');
    expect(forecastWinLabel(f, true, true, true)).toBe('destroy the garrison');
  });

  it('keeps ungarrisoned and field targets unchanged', () => {
    expect(garrisonHeadline(base, view, 'Epoch', false)).toBeNull();
    expect(forecastWinLabel(base, true, false, false)).toBe('capture it');
    expect(forecastWinLabel(base, true, true, true)).toBe('drop it to 0 health');
    expect(forecastWinLabel(base, false, false, false)).toBe('destroy it');
  });
});

it('shows a queued three-unit counterattack split and full cost when alone', () => {
  const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(attacker.pos)[0];
  const second = { ...attacker, id: attacker.id + 100 };
  const third = { ...attacker, id: attacker.id + 101 };
  // Cases share the view: clear any city an earlier case put on this tile, so this is a field fight.
  view.cities = view.cities.filter((c) => !(c.pos.q === target.q && c.pos.r === target.r));
  view.units.push(second, third, { ...attacker, id: 999, owner: 1, pos: target });
  // Equal strength: the reply is the base 30 damage (combat::damage, no roll since rules 103).
  const f: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 20, parts: [] },
    win_chance: 0, loss_chance: 0, expected_damage_to_attacker: 30, expected_damage_to_defender: 30,
    attacker_hp: 100, defender_hp: 100, ranged: false };
  const orders: Order[] = [{ type: 'MoveUnit', unit: second.id, to: target }, { type: 'MoveUnit', unit: third.id, to: target }];
  const partners = [{ unit: second.id, forecast: f }, { unit: third.id, forecast: f }];
  // With every partner's forecast the share is exact: 30 split 3 ways, and this unit (lowest id of three equals) is the strongest.
  const shared = forecastModel(f, false, view, attacker, target, orders, null, partners);
  expect(shared.counterText).toBe('2 other units also attack, so you share the counterattack: 10 health, not 30.');
  expect(shared.taken).toBe(10);
  expect(shared.hpAfter).toBe(90);
  const alone = forecastModel(f, false, view, attacker, target, []);
  expect(alone.counterText).toBeNull();
  expect(alone.taken).toBe(30);
  // No partner forecasts (none reach the target this turn, or none were worked out): the lone fight, with no guessed split.
  const none = forecastModel(f, false, view, attacker, target, orders, null, []);
  expect(none.counterText).toBeNull();
  expect(none.taken).toBe(30);
});

it('a wounded attacker beside a stronger one takes its share of the reply the stronger one draws, never a guessed death', () => {
  const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(attacker.pos)[0];
  const strong = { ...attacker, id: attacker.id + 300 };
  view.cities = view.cities.filter((c) => !(c.pos.q === target.q && c.pos.r === target.r));
  view.units.push(strong, { ...attacker, id: 998, owner: 1, pos: target });
  const order: Order[] = [{ type: 'MoveUnit', unit: strong.id, to: target }];
  // This unit is weak and on 20 health; the reply against it alone would kill it.
  const weak: BattleForecast = { attacker_strength: { total: 10, parts: [] }, defender_strength: { total: 20, parts: [] },
    win_chance: 0, loss_chance: 100, expected_damage_to_attacker: 20, expected_damage_to_defender: 20,
    attacker_hp: 20, defender_hp: 100, ranged: false };
  const strongF: BattleForecast = { ...weak, attacker_strength: { total: 22, parts: [] }, attacker_hp: 100, loss_chance: 0 };
  const replyWeak = damage(20, 10, 100);
  const replyStrong = damage(20, 22, 100);
  expect(replyWeak).toBeGreaterThan(2 * 20);
  expect(Math.trunc(replyStrong / 2)).toBeLessThan(20);
  // Core aims the one reply at the stronger attacker and splits it: this unit takes half of that, not half of its own.
  const m = forecastModel(weak, false, view, attacker, target, order, null, [{ unit: strong.id, forecast: strongF }]);
  expect(m.taken).toBe(Math.trunc(replyStrong / 2));
  expect(m.loss).toBe(0);
  expect(m.headline.kind).not.toBe('loss');
  expect(m.hpAfter).toBe(20 - Math.trunc(replyStrong / 2));
  expect(m.risk).toBeNull();
  // The odd remainder goes to the strongest only.
  const odd = forecastModel({ ...weak, defender_strength: { total: 21, parts: [] } }, false, view, attacker, target, order, null,
    [{ unit: strong.id, forecast: { ...strongF, defender_strength: { total: 21, parts: [] } } }]);
  expect(odd.taken).toBe(Math.trunc(damage(21, 22, 100) / 2));
});

it('a hit the Walls absorb leaves the city health whole, and an intercepted strike touches neither', () => {
  const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(attacker.pos)[0];
  view.units = view.units.filter((u) => !(u.pos.q === target.q && u.pos.r === target.r));
  view.cities.push({ ...city, id: city.id + 400, owner: 1, name: 'Larissa', pos: target, hp: 150, max_hp: 200 });
  // Core: expected_damage_to_defender is the Walls share plus the health loss; here the Walls take all 24.
  const f: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 20, parts: [] },
    win_chance: 0, loss_chance: 0, expected_damage_to_attacker: 0, expected_damage_to_defender: 24,
    attacker_hp: 100, defender_hp: 150, ranged: true, city_strike: undefined,
    walls: { tier: 1, covered: 0, percent: 80, hp: 60, max_hp: 100, expected_damage: 24, break_chance: 0 } };
  const m = forecastModel(f, true, view, attacker, target, []);
  expect(m.wallsLoss).toBe(24);
  expect(m.defAfter).toBe(150);
  expect(m.headline.detail).toMatch(/'s Alpine Redoubt loses 24 health/);
  expect(m.headline.detail).not.toMatch(/city health/);
  // Part through: 30 dealt, 24 to the Walls, 6 to the health.
  const through = forecastModel({ ...f, expected_damage_to_defender: 30 }, true, view, attacker, target, []);
  expect(through.defAfter).toBe(144);
  expect(through.headline.detail).toMatch(/'s Alpine Redoubt loses 24 health and the city loses 6 health/);
  // Air Defence meets the strike: nothing lands, on the Walls or the health.
  const met = forecastModel({ ...f, air_defence: { interceptor_strength: 40, striker_strength: 30, expected_damage_to_attacker: 18, loss_chance: 0 } },
    true, view, attacker, target, []);
  expect(met.wallsLoss).toBe(0);
  expect(met.defAfter).toBe(150);
  // Cases share the view, so an earlier case's city may stand on this tile: name whichever the card found.
  expect(met.headline.detail).toBe(`Your ${met.unitLabel} loses 18 health; ${met.city!.name} takes no damage.`);
});

it('the headline follows the whole fight at a city, never the walls alone (T187 Lugano)', () => {
  const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(attacker.pos)[0];
  view.units.push({ ...attacker, id: 999, owner: 1, pos: target });
  view.cities.push({ ...city, id: city.id + 100, owner: 1, name: 'Tessitura', pos: target, hp: 5 });
  const f: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 12, parts: [] },
    win_chance: 100, loss_chance: 0, expected_damage_to_attacker: 21, expected_damage_to_defender: 5,
    attacker_hp: 100, defender_hp: 5, ranged: false,
    garrison: { unit: 999, owner: 1, kind: 'Spearman', hp: 100, shielded: true } };
  const held = { attacks: 1, city_hp: 5, city_hp_after: 0, capture_chance: 0, can_capture: true,
    garrison: { unit: 999, owner: 1, kind: 'Spearman' as const, hp: 100, hp_after: 61, destroyed_chance: 0 } };
  // The city drops (the old headline said Decisive) but the garrison under it holds: nothing is captured.
  const m = forecastModel(f, false, view, attacker, target, [], held);
  expect(m.win).toBe(0);
  expect(m.verdict).not.toBe('Decisive');
  expect(m.winLabel).toBe('capture the city');
  const taken = forecastModel(f, false, view, attacker, target, [], { ...held, capture_chance: 100, garrison: { ...held.garrison, hp_after: 0, destroyed_chance: 100 } });
  expect(taken.win).toBe(100);
  expect(taken.verdict).toBe('Decisive');
  // A shot alone cannot capture; with a garrison under the city the label is about the garrison.
  const shot = forecastModel({ ...f, ranged: true }, true, view, attacker, target, [], { ...held, can_capture: false });
  expect(shot.winLabel).toBe('destroy the garrison');
  // No pooled assault (the mock): the model still works and says nothing about it.
  expect(forecastModel(f, false, view, attacker, target, []).assault).toBeNull();
});

it('the Walls pool with the other attacks queued on the city, as its health does', () => {
  const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(attacker.pos)[0];
  view.cities.push({ ...city, id: city.id + 200, owner: 1, name: 'Berea', pos: target, hp: 12 });
  // Cases share the view, so another city may already stand on this tile: the check is on the Walls number, not the name.
  const f: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 17, parts: [] },
    win_chance: 0, loss_chance: 0, expected_damage_to_attacker: 28, expected_damage_to_defender: 16,
    attacker_hp: 100, defender_hp: 12, ranged: false,
    walls: { tier: 1, covered: 0, percent: 50, hp: 100, max_hp: 100, expected_damage: 16, break_chance: 0 } };
  const pooled = { attacks: 2, city_hp: 12, city_hp_after: 12, walls_hp: 100, walls_hp_after: 68, capture_chance: 0, can_capture: true };
  const alone = forecastModel(f, false, view, attacker, target, [], { ...pooled, attacks: 1, walls_hp_after: 84 });
  expect(alone.wallsLoss).toBe(16);
  const both = forecastModel(f, false, view, attacker, target, [], pooled);
  expect(both.wallsLoss).toBe(32);
  // The headline is the whole assault, not this attack alone (#2114 review).
  expect(both.headline.detail).toBe('Your attacks take 32 health from the Alpine Redoubt.');
  expect(alone.headline.detail).toMatch(/'s Alpine Redoubt loses 16 health/);
});

it('words the whole fight at a city from core numbers: city, garrison, capture, you', () => {
  const a = { attacks: 2, city_hp: 40, city_hp_after: 0, capture_chance: 0, can_capture: true,
    garrison: { unit: 7, owner: 1, kind: 'Spearman' as const, hp: 100, hp_after: 61, destroyed_chance: 0 } };
  const s = assaultSummary(a, 'Lugano', 'Spearman');
  expect(s.title).toBe('The whole fight at Lugano: 2 attacks this turn');
  expect(s.rows.map((r) => [r.key, r.hp, r.after])).toEqual([['city', 40, 0], ['garrison', 100, 61]]);
  expect(s.capture).toBe('Lugano is not captured this turn: its Spearman garrison survives with 61 health.');
  expect(s.captureTone).toBe('bad');
  const falls = assaultSummary({ ...a, capture_chance: 100, garrison: { ...a.garrison, hp_after: 0, destroyed_chance: 100 } }, 'Lugano', 'Spearman');
  expect(falls.capture).toBe('Lugano is captured this turn.');
  // A city you founded: the homecoming rides in the capture line (#2105 review).
  expect(assaultSummary({ ...a, capture_chance: 100, garrison: null }, 'Lugano', null, true).capture).toBe('Lugano is captured this turn, with its full population.');
  expect(assaultSummary(a, 'Lugano', 'Spearman', true).capture).toBe('Lugano is not captured this turn: its Spearman garrison survives with 61 health.');
  expect(falls.rows[1].note).toBe('destroyed');
  // One name for the garrison: the row says what the sentence says (#2180).
  expect(s.rows[1].label).toBe('Spearman garrison');
  // A Celtic capture burns the city: "sacked", as the headline says (#2180).
  expect(assaultSummary({ ...a, capture_chance: 100, garrison: null }, 'Lugano', null, false, true).capture).toBe('Lugano is sacked this turn.');
  expect(assaultSummary(a, 'Lugano', 'Spearman', false, true).capture).toBe('Lugano is not sacked this turn: its Spearman garrison survives with 61 health.');
  // A city already at 0 health has no "0 → 0" row: only its garrison is listed (#2180).
  expect(assaultSummary({ ...a, city_hp: 0 }, 'Lugano', 'Spearman').rows.map((r) => r.key)).toEqual(['garrison']);
  const shot = assaultSummary({ ...a, can_capture: false, attacks: 1, garrison: null, city_hp_after: 12 }, 'Lugano', null);
  expect(shot.capture).toBe('A shot cannot capture a city. After this turn Lugano keeps 12 health.');
  expect(shot.rows.map((r) => r.key)).toEqual(['city']);
  // A garrison nothing reaches is not said to "survive" (#2696).
  const safe = { ...a, garrison: { ...a.garrison, hp_after: 100 } };
  expect(assaultSummary(safe, 'Lugano', 'Spearman').capture).toBe('Lugano is not captured this turn: its Spearman garrison takes no damage.');
  expect(assaultSummary({ ...safe, can_capture: false }, 'Lugano', 'Spearman').capture).toBe("A shot cannot capture a city. Lugano's Spearman garrison takes no damage.");
});

it('knows which captures are Celtic sacks: not a city the Celts founded, not an original capital (#2180)', () => {
  const me = view.me;
  const celts = { ...view, players: view.players.map((p) => (p.id === me ? { ...p, faction: 'Celts' as const } : p)) };
  expect(celticSack(celts, { founder: 1 }, me)).toBe(true);
  expect(celticSack(celts, { founder: me }, me)).toBe(false);
  expect(celticSack(celts, { founder: 1, original_capital: true }, me)).toBe(false);
  // Limited wars: a city freed for an owner you are not at War with goes home whole.
  expect(celticSack(celts, { founder: 1, occupied_from: me }, me)).toBe(false);
  const rival = view.players.find((p) => p.team !== view.team)!;
  const relation = (state: 'War' | 'Peace') => ({ ...celts, diplomacy: { ...celts.diplomacy, legacy: false, relations: [{ a: view.team, b: rival.team, state }] } }) as unknown as PlayerView;
  expect(celticSack(relation('War'), { founder: 1, occupied_from: rival.id }, me)).toBe(true);
  expect(celticSack(relation('Peace'), { founder: 1, occupied_from: rival.id }, me)).toBe(false);
  const others = { ...view, players: view.players.map((p) => (p.id === me ? { ...p, faction: 'Rome' as const } : p)) };
  expect(celticSack(others, { founder: 1 }, me)).toBe(false);
});

it('says whom a freed city goes back to, and that its guard cannot return (#4135)', () => {
  const rival = view.players.find((p) => p.team !== view.team)!;
  const base = view.cities[0]!;
  const city = { ...base, owner: rival.id, name: 'Bern', freed_for: null as number | null };
  expect(liberationLine(view, 'Bern', view.me, true)).toBe('You free Bern. It returns to you.');
  expect(liberationLine(view, 'Bern', view.me)).toBe('Bern returns to you unless a replacement arrives.');
  const unit = { ...view.units.find((u) => u.owner === view.me)!, pos: base.pos };
  const related = (state: 'Peace' | 'Alliance') => ({ ...view, cities: [city], diplomacy: { ...view.diplomacy, relations: [{ a: view.team, b: rival.team, state }], limited: { target: 3, memory: 20, gold_percent: 0 } } }) as unknown as PlayerView;
  const held = related('Alliance');
  expect(guardLine({ ...held, diplomacy: view.diplomacy } as unknown as PlayerView, { ...unit, military: true })).toBeNull();
  expect(guardLine(held, { ...unit, military: true })).toMatch(/^Guards Bern until it leaves or .+ replaces? it\. Once out, it can't come back\.$/);
  // Only an ally's city has a guard, and only a soldier guards.
  expect(guardLine(related('Peace'), { ...unit, military: true })).toBeNull();
  expect(guardLine(held, { ...unit, military: false })).toBeNull();
  expect(guardLine({ ...held, cities: [{ ...city, owner: view.me }] } as unknown as PlayerView, { ...unit, military: true })).toBeNull();
  expect(guardLine(held, { ...unit, military: true, owner: rival.id })).toBeNull();
});

it('says who does what in a pooled city assault, air strikes included (#2106)', () => {
  const a = { attacks: 3, city_hp: 200, city_hp_after: 175, walls_hp: 80, walls_hp_after: 0, capture_chance: 0, can_capture: true,
    shares: [
      { unit: 1, kind: 'Tank' as const, ranged: false, walls: 0, city_hp: 25, defenders: 0 },
      { unit: 2, kind: 'Bomber' as const, air: true, ranged: true, walls: 40, city_hp: 0 },
      { unit: 3, kind: 'Bomber' as const, air: true, ranged: true, walls: 40, city_hp: 0 },
      { unit: 4, kind: 'Bomber' as const, air: true, ranged: true, walls: 0, city_hp: 0, intercepted: true },
    ] };
  const L = (x: { kind: string }) => x.kind;
  const N = (k: string) => k;
  // Resolution order: air and ranged before melee.
  expect(assaultShareLines(a, 'Berea', L, N)).toEqual(['Bomber: −40 Walls', 'Bomber: −40 Walls', 'Bomber: stopped by Air Defence', 'Tank: −25 city health']);
  // A teammate's strike could meet it first (#2539).
  expect(assaultShareLines(a, 'Berea', L, N, undefined, 'Walls', (x) => x.unit === 4)[2]).toBe('Bomber: Air Defence may stop it');
  // One attack alone needs no breakdown: the card above is its share.
  expect(assaultShareLines({ ...a, shares: a.shares.slice(0, 1) }, 'Berea', L, N)).toEqual([]);
  expect(assaultShareLines({ ...a, shares: [{ ...a.shares[0], walls: 5, defenders: 12 }, a.shares[1]] }, 'Berea', L, N)[1]).toBe('Tank: −5 Walls, −25 city health, −12 health to the defenders');
  // The unit that walks into a fallen city takes it; attacks that do nothing share one line (#2114 review).
  const sp = (unit: number) => ({ unit, kind: 'Spearman' as const, ranged: false, walls: 0, city_hp: 0, defenders: 0 });
  const falls = { ...a, capture_chance: 100, shares: [sp(1), a.shares[1], sp(5), sp(6), { unit: 7, kind: 'Archer' as const, ranged: true, walls: 0, city_hp: 0 }] };
  expect(assaultShareLines(falls, 'Berea', L, N, 1)).toEqual(['Bomber: −40 Walls', 'Spearman: takes the city', 'Not needed, Berea falls first: Archer, 2 Spearmen']);
  expect(assaultShareLines(falls, 'Berea', L, N, 5)).toEqual(['Bomber: −40 Walls', 'Spearman: takes the city', 'Not needed, Berea falls first: this Spearman, Archer, Spearman']);
  expect(assaultShareLines({ ...falls, capture_chance: 0 }, 'Berea', L, N).at(-1)).toBe('Not needed: Archer, 3 Spearmen');
  const archer = { unit: 7, kind: 'Archer' as const, ranged: true, walls: 0, city_hp: 0 };
  const volley = { ...a, city_hp: 0, city_hp_after: 0, shares: [sp(1), archer, a.shares[3]] };
  const shotDown = { ...volley, city_hp: 5, shares: [{ ...archer, unit: 8, city_hp: 5 }, { ...archer, population: 1 }, sp(1), a.shares[3]] };
  expect(assaultShareLines(shotDown, 'Berea', L, N, 7)).toEqual([
    'Archer: −5 city health', 'Archer: −1 population', 'Bomber: stopped by Air Defence', 'Not needed: Spearman',
  ]);
  expect(assaultShareLines({ ...volley, capture_chance: 100 }, 'Berea', L, N, 7)).toEqual([
    'Bomber: stopped by Air Defence', 'Spearman: takes the city', 'Not needed, Berea falls first: this Archer',
  ]);
});

it('names the direction an attack comes from', () => {
  expect(compassFrom({ q: 5, r: 5 }, { q: 6, r: 5 })).toBe('east');
  expect(compassFrom({ q: 5, r: 5 }, { q: 4, r: 5 })).toBe('west');
  expect(compassFrom({ q: 5, r: 5 }, { q: 6, r: 4 })).toBe('north-east');
  expect(compassFrom({ q: 5, r: 5 }, { q: 5, r: 4 })).toBe('north-west');
  expect(compassFrom({ q: 5, r: 5 }, { q: 4, r: 6 })).toBe('south-west');
});

it('ranged attacks never show a counterattack split', () => {
  const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(attacker.pos)[0];
  const ally = { ...attacker, id: attacker.id + 100 };
  view.units.push(ally, { ...attacker, id: 999, owner: 1, pos: target });
  const f: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 20, parts: [] },
    win_chance: 0, loss_chance: 0, expected_damage_to_attacker: 0, expected_damage_to_defender: 30,
    attacker_hp: 100, defender_hp: 100, ranged: true };
  expect(forecastModel(f, true, view, attacker, target, [{ type: 'MoveUnit', unit: ally.id, to: target }]).counterText).toBeNull();
});

describe('reinforcement note', () => {
  const own = (): UnitView => ({ ...view.units.find((u) => u.owner === view.me && u.military)!, kind: 'Spearman', ranged: 0, military: true });
  const enemyNear = (pos: UnitView['pos']): UnitView => ({ ...own(), id: 900, owner: 255, pos });

  it('says your unit gets there first when an enemy could attack your ungarrisoned city', () => {
    const unit = { ...own(), pos: neighbors(city.pos)[3] };
    view.units = [unit, enemyNear(neighbors(city.pos)[0])];
    const note = reinforcementNote(view, { ...unit, pos: neighbors(city.pos)[3] }, city.pos);
    expect(note).toContain(`If an enemy attacks ${city.name} this turn, your Spearman gets there first and becomes its garrison`);
    expect(note).toBe(`If an enemy attacks ${city.name} this turn, your Spearman gets there first and becomes its garrison.`);
    const far = neighbors(neighbors(city.pos)[3])[3];
    expect(reinforcementNote(view, { ...unit, pos: far }, city.pos)).toBe(`Your Spearman reaches ${city.name} this turn and becomes its garrison, unless an enemy takes the city first.`);
    expect(reinforcementNote(view, { ...unit, pos: far }, city.pos, 1)).toContain('becomes its garrison');
  });

  it('promises no garrison when the route arrives on a later turn (#1647)', () => {
    const unit = { ...own(), pos: neighbors(neighbors(city.pos)[3])[3] };
    view.units = [unit, enemyNear(neighbors(city.pos)[0])];
    const note = reinforcementNote(view, unit, city.pos, 3);
    expect(note).toBe(`Your Spearman reaches ${city.name} in 3 turns. Until then the city has no garrison.`);
    expect(note).not.toContain('becomes its garrison');
    // The touch card's path line already gives the count (#1651).
    expect(reinforcementNote(view, unit, city.pos, 3, true)).toBe(`Your Spearman doesn't reach ${city.name} this turn. Until it does, the city has no garrison.`);
  });

  it('covers ranged units, and is silent for other tiles, a quiet front, and support from more than a step away', () => {
    const from = { ...own(), pos: neighbors(city.pos)[3] };
    const unit = from;
    view.units = [unit, enemyNear(neighbors(city.pos)[0])];
    expect(reinforcementNote(view, { ...from, kind: 'Archer', ranged: 18 }, city.pos)).toContain('becomes its garrison');
    expect(reinforcementNote(view, from, neighbors(city.pos)[1])).toBeNull();
    // Your garrisoned city: a step in from beside it supports it (supported defence).
    view.units = [unit, { ...own(), id: 901, pos: city.pos }, enemyNear(neighbors(city.pos)[0])];
    expect(reinforcementNote(view, from, city.pos)).toMatch(/^Support .*: your .* stays beside it, shares its damage and fights back\. Support lasts one turn\.$/);
    const far = { ...from, pos: { q: from.pos.q * 2 - city.pos.q, r: from.pos.r * 2 - city.pos.r } };
    expect(reinforcementNote(view, far, city.pos)).toBeNull();
    view.units = [unit];
    expect(reinforcementNote(view, from, city.pos)).toBeNull();
  });
});

describe('wallsLine', () => {
  const f = (walls: { tier: number; covered: number; percent: number }) => ({ walls }) as unknown as BattleForecast;
  it('shows both numbers when Siege would help, and names the missing tech when it only half helps', () => {
    expect(wallsLine(f({ tier: 1, covered: 0, percent: 50 }), 'Athens', 'Spearman', 1, 18)).toEqual({ text: 'Level I Walls halve this hit: 18 damage, or 36 with Siege.', tone: 'plain' });
    expect(wallsLine(f({ tier: 1, covered: 0, percent: 50 }), 'Athens', 'Spearman', 0, 18)!.text).toBe('Level I Walls halve this hit.');
    // An air strike has no Siege, and Walls don't halve it (#2539).
    expect(wallsLine(f({ tier: 1, covered: 0, percent: 100 }), 'Athens', 'Bomber', 1, 18)).toEqual({ text: "Athens's Walls don't halve air strikes.", tone: 'plain' });
    expect(wallsLine(f({ tier: 2, covered: 1, percent: 75 }), 'Athens', 'Spearman', 1, 27)).toEqual({ text: "Level II Walls: Siege does full damage only up to level I, so 75% damage to them. Machinery reaches level II.", tone: 'plain' });
    // Once the hit breaks them the tech hint goes: two sentences, not three (#2539).
    expect(wallsLine({ walls: { tier: 2, covered: 1, percent: 75, max_hp: 150, break_chance: 100 } } as unknown as BattleForecast, 'Athens', 'Spearman', 1, 27)!.text)
      .toBe("Level II Walls: Siege does full damage only up to level I, so 75% damage to them. This hit breaks them.");
    expect(wallsLine(f({ tier: 1, covered: 1, percent: 100 }), 'Athens', 'Spearman', 1, 36)!.tone).toBe('good');
    // Covered, the line says what is ignored; the red City fire row says the city still fires. Never "no Walls penalty" beside a red "Walls: ... fires first".
    expect(wallsLine(f({ tier: 1, covered: 1, percent: 100 }), 'Athens', 'Spearman', 1, 36)!.text).toBe("Level I Walls: Siege does full damage to them.");
    expect(wallsLine(f({ tier: 3, covered: 3, percent: 100 }), 'Athens', 'Spearman', 3, 36)!.text).toBe("Level III Walls: Siege does full damage to them.");
  });
  it('an Industrial unit says its Siege is built in, in core\'s words (designer, 2026-10-28)', () => {
    const builtIn = { walls: { tier: 1, covered: 4, percent: 100, built_in: true } } as unknown as BattleForecast;
    expect(wallsLine(builtIn, 'Athens', 'Rifleman', 0, 36)).toEqual({ text: "Level I Walls: built-in Siege does full damage to them.", tone: 'good' });
    expect(BUILT_IN_SIEGE_NOTE).toBe('does full damage to Walls up to level IV in the Industrial era, one more level in each later era');
  });
});

describe('built-in Siege mirrors core data::siege_cover (designer, 2026-10-28)', () => {
  it('Industrial and later land units cover their own era tier; earlier ones need to buy it', () => {
    for (const kind of ['Rifleman', 'Cavalry', 'FieldCannon', 'Infantry', 'Tank', 'Artillery'] as const) {
      expect(builtInSiege(kind), kind).toBe(true);
      expect(siegeCover(kind, false, []), kind).toBe(kind === 'Infantry' || kind === 'Tank' || kind === 'Artillery' ? 6 : 4);
      expect(wallDamagePercent(3, siegeCover(kind, false, [])), kind).toBe(100);
    }
    for (const kind of ['Spearman', 'Musketman', 'Arquebusier', 'Cuirassier'] as const) {
      expect(builtInSiege(kind), kind).toBe(false);
      expect(siegeCover(kind, false, ['Mathematics', 'Machinery', 'Metallurgy']), kind).toBe(0);
      expect(siegeCover(kind, true, ['Mathematics', 'Machinery']), kind).toBe(2);
    }
    expect(builtInSiege('Bomber')).toBe(false);
    expect(siegeCover('Bomber', true, ['Metallurgy'])).toBe(0);
    expect(builtInSiege('Scout')).toBe(false);
  });
});

describe('occupation lock experiment', () => {
  it('warns before a unit enters a captured city and says what holds a locked unit', () => {
    const rival = view.players.find((p) => p.faction === 'Mongols')!;
    const mover = view.units.find((u) => u.owner === view.me && u.military)!;
    const away = { ...mover, pos: { q: city.pos.q + 3, r: city.pos.r } };
    expect(occupationLockWarning(view, away, city)).toBeNull();
    city.occupation_lock = rival.id;
    expect(occupationLockWarning(view, away, city)).toBe(`Your ${itemName({ kind: 'Unit', unit: away.kind }, view.players.find((p) => p.id === away.owner)?.faction)} stays as ${city.name}'s garrison until Peace.`);
    expect(occupationLockWarning(view, away, city, true)).toMatch(new RegExp(`^Ending here: your .+ stays as ${city.name}'s garrison until Peace\\.$`));
    expect(occupationLockWarning(view, { ...away, military: false }, city)).toBeNull();
    expect(occupationLockWarning(view, { ...away, pos: city.pos }, city)).toBeNull();
    const held = { ...mover, pos: city.pos, occupation_lock: rival.id };
    const heldName = itemName({ kind: 'Unit', unit: held.kind }, view.players.find((p) => p.id === held.owner)?.faction);
    expect(occupationRefusal(view, held)).toBe(`${heldName} is garrisoning ${city.name} and cannot leave until Peace with the Mongols`);
    expect(occupationRangedRefusal(view, held)).toBe(`${heldName} is garrisoning ${city.name}: no shooting until Peace with the Mongols`);
    expect(occupationSelectionNotice(view, held)).toBe(`${heldName} is garrisoning ${city.name}: it cannot leave or shoot until Peace with the Mongols.`);
    expect(occupationLead(view, held)).toBe(`Garrisoning ${city.name} until Peace with the Mongols.`);
    expect(occupationNote(view, held)).toContain(`${city.name}'s people will not accept your rule while the Mongols still fight. This unit cannot leave, shoot, or disband.`);
    const known = { ...view, diplomacy: { ...view.diplomacy, met: [rival.team] } };
    expect(occupationTileLine(known, held)).toBe(`Garrison of ${city.name} · held here until Peace with the Mongols`);
    // A rival's unit held against you (#2104): the tile card names you in lower case.
    const theirs = { ...held, owner: rival.id, occupation_lock: view.me };
    expect(occupationTileLine(view, theirs)).toBe(`Garrison of ${city.name} · held here until Peace with you`);
    // Razing the city frees the unit too.
    const burning = { ...view, cities: view.cities.map((c) => (c.id === city.id ? { ...c, razing: true } : c)) };
    expect(occupationRefusal(burning, held)).toBe(`${heldName} is garrisoning ${city.name} and cannot leave until Peace with the Mongols, or until ${city.name} is destroyed`);
    expect(occupationLead(burning, held)).toBe(`Garrisoning ${city.name} until Peace with the Mongols, or until ${city.name} is destroyed.`);
    // Taken from an empire you haven't met (#2805): the tile card doesn't name it.
    const strangers = { ...view, diplomacy: { ...view.diplomacy, met: [], relations: [] } };
    expect(occupationTileLine(strangers, held)).toBe(`Garrison of ${city.name} · held here until Peace with an unknown empire`);
    expect(occupationRefusal(view, { ...held, occupation_lock: null })).toBeNull();
    expect(occupationRangedRefusal(view, { ...held, occupation_lock: null })).toBeNull();
    expect(occupationSelectionNotice(view, { ...held, occupation_lock: null })).toBeNull();
  });

  it('a frozen city is never offered as a decision and says it is occupied', () => {
    const rival = view.players.find((p) => p.faction === 'Mongols')!;
    city.detail!.producing = null;
    city.detail!.production_queue = [];
    expect(idleCitiesNeedingProduction(view, []).map((c) => c.id)).toContain(city.id);
    expect(cityProductionWarning(city, [], undefined, view)).not.toBeNull();
    city.occupation_lock = rival.id;
    expect(idleCitiesNeedingProduction(view, []).map((c) => c.id)).not.toContain(city.id);
    expect(cityProductionWarning(city, [], undefined, view)).toBeNull();
    expect(cityOccupiedLine(view, city)).toBe('builds and buys nothing until Peace with the Mongols');
    expect(cityOccupiedLine(view, { ...city, owner: rival.id })).toBeNull();
  });

  it('a capture forecast also warns that the capturer is locked and the city frozen', () => {
    const rival = view.players.find((p) => p.team !== view.team)!;
    rival.cities = 2; // not its last city: elimination would lift the lock
    const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
    const target = { q: city.pos.q + 4, r: city.pos.r };
    const enemy = { ...city, id: city.id + 100, owner: rival.id, name: 'Tessitura', pos: target, hp: 0, occupation_lock: rival.id };
    view.cities.push(enemy);
    const f: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 12, parts: [] },
      win_chance: 100, loss_chance: 0, expected_damage_to_attacker: 0, expected_damage_to_defender: 0, attacker_hp: 100, defender_hp: 0, ranged: false };
    const taken = { attacks: 1, city_hp: 0, city_hp_after: 0, capture_chance: 100, can_capture: true };
    expect(forecastModel(f, false, view, attacker, target, [], taken).lockWarning).toBe(occupationLockWarning(view, attacker, enemy));
    expect(forecastModel(f, false, view, attacker, target, [], taken).lockWarning).toMatch(/^Your .+ stays as Tessitura's garrison until Peace\.$/);
    expect(forecastModel(f, false, view, attacker, target, [], { ...taken, capture_chance: 0 }).lockWarning).toBeNull();
    expect(forecastModel(f, false, view, attacker, target, [], { ...taken, can_capture: false }).lockWarning).toBeNull();
    expect(forecastModel(f, false, view, attacker, target, []).lockWarning).toBeNull();
    enemy.occupation_lock = null as never;
    expect(forecastModel(f, false, view, attacker, target, [], taken).lockWarning).toBeNull();
  });

  it('a sack of an empire\'s last city warns that its army turns rebel', () => {
    const rival = view.players.find((p) => p.team !== view.team)!;
    view.players.find((p) => p.id === view.me)!.faction = 'Celts';
    const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
    const target = { q: city.pos.q + 5, r: city.pos.r };
    const enemy = { ...city, id: city.id + 200, owner: rival.id, founder: rival.id, name: 'Lastholt', pos: target, hp: 0, original_capital: false, last_city: true, occupation_lock: null as never };
    view.cities.push(enemy);
    const f: BattleForecast = { attacker_strength: { total: 20, parts: [] }, defender_strength: { total: 12, parts: [] },
      win_chance: 100, loss_chance: 0, expected_damage_to_attacker: 0, expected_damage_to_defender: 0, attacker_hp: 100, defender_hp: 0, ranged: false };
    const taken = { attacks: 1, city_hp: 0, city_hp_after: 0, capture_chance: 100, can_capture: true };
    const known = { ...view, diplomacy: { ...view.diplomacy, met: [rival.team] } };
    expect(forecastModel(f, false, known, attacker, target, [], taken).rebelWarning).toBe(`Taking Lastholt eliminates ${ownerName(view, rival.id)}. Their army turns barbarian, but leaves the Celts alone.`);
    // An empire not met yet stays unnamed (#2805).
    const strangers = { ...view, diplomacy: { ...view.diplomacy, met: [], relations: [] } };
    expect(forecastModel(f, false, strangers, attacker, target, [], taken).rebelWarning).toMatch(/^Taking Lastholt eliminates an unknown empire\. /);
    // Mid-sentence, a people takes "the" (#2883).
    const people = rival.faction;
    rival.faction = 'Inca';
    expect(forecastModel(f, false, known, attacker, target, [], taken).rebelWarning).toMatch(/^Taking Lastholt eliminates the Inca\. /);
    rival.faction = people;
    // Elimination lifts the occupation lock, so its warning would be false here.
    enemy.occupation_lock = rival.id as never;
    expect(forecastModel(f, false, view, attacker, target, [], taken).lockWarning).toBeNull();
    expect(forecastModel(f, false, view, attacker, target, [], { ...taken, can_capture: false }).rebelWarning).toBeNull();
    enemy.last_city = false;
    expect(forecastModel(f, false, view, attacker, target, [], taken).rebelWarning).toBeNull();
  });
});

describe('the carried hit at a city', () => {
  it('splits the hit between the city and the garrison from core numbers', () => {
    const a = { attacks: 1, city_hp: 12, city_hp_after: 0, capture_chance: 0, can_capture: true,
      garrison: { unit: 7, owner: 1, kind: 'Spearman' as const, hp: 100, hp_after: 69, destroyed_chance: 0, carried: 31 } };
    const rows = assaultSummary(a, 'Lugano', 'Spearman').rows;
    expect(rows[0]).toEqual({ key: 'city', label: 'Lugano', hp: 12, after: 0 });
    expect(rows[1].note).toBe('−31 health, from the hit that emptied the city');
    // Later hits took the rest: the whole loss comes first, never the part alone.
    expect(assaultSummary({ ...a, garrison: { ...a.garrison, carried: 4 } }, 'Lugano', 'Spearman').rows[1].note).toBe('−31 health, 4 of it from the hit that emptied the city');
    expect(assaultSummary({ ...a, garrison: { ...a.garrison, hp: 31, hp_after: 0, destroyed_chance: 100 } }, 'Lugano', 'Spearman').rows[1].note).toBe('−31 health, from the hit that emptied the city; destroyed');
    expect(assaultSummary({ ...a, garrison: { ...a.garrison, carried: 0 } }, 'Lugano', 'Spearman').rows[1].note).toBeUndefined();
  });
  it('leaves out the city when the column above already has its health (#2539)', () => {
    const a = { attacks: 1, city_hp: 12, city_hp_after: 0, capture_chance: 0, can_capture: true,
      garrison: { unit: 7, owner: 1, kind: 'Spearman' as const, hp: 100, hp_after: 69, destroyed_chance: 0, carried: 31 } };
    expect(assaultSummary(a, 'Lugano', 'Spearman', false, false, true).rows.map((r) => r.key)).toEqual(['garrison']);
  });
});

it('at a city, the shared counterattack comes from the pooled assault, after the city fire', () => {
  const attacker = view.units.find((u) => u.owner === view.me && u.military)!;
  const target = neighbors(attacker.pos)[0];
  view.units = view.units.filter((u) => !(u.pos.q === target.q && u.pos.r === target.r));
  view.cities = view.cities.filter((c) => !(c.pos.q === target.q && c.pos.r === target.r));
  view.cities.push({ ...city, id: city.id + 700, owner: 1, name: 'Ambracia', pos: target, hp: 200, max_hp: 200, walls: true });
  const partner = { ...attacker, id: attacker.id + 700 };
  view.units.push(partner);
  const strike = { city: city.id + 700, damage: damage(26, 20, 100), city_strength: { total: 26, parts: [] }, attacker_defense: { total: 20, parts: [] } };
  const f = { ranged: false, attacker_strength: { total: 20, parts: [['Spearman', 20]] }, defender_strength: { total: 26, parts: [] },
    win_chance: 0, loss_chance: 0, expected_damage_to_attacker: damage(26, 20, 100), expected_damage_to_defender: damage(20, 26, 100),
    attacker_hp: 100, defender_hp: 200, city_strike: strike } as unknown as BattleForecast;
  const orders: Order[] = [{ type: 'MoveUnit', unit: partner.id, to: target }];
  const partners = [{ unit: partner.id, forecast: f }];
  const assault = { attacks: 2, city_hp: 200, city_hp_after: 150, capture_chance: 0, can_capture: true, garrison: null, reply: 17 };
  const m = forecastModel(f, false, view, attacker, target, orders, assault, partners);
  // The city shoots this unit first, then it takes core's exact share of the pooled reply.
  expect(m.fire).not.toBeNull();
  expect(m.taken).toBe(m.fire!.fire + 17);
  expect(m.hpAfter).toBe(100 - m.fire!.fire - 17);
  expect(m.counterText).toBe(`1 other unit also attacks, so you share the counterattack: 17 health, not ${m.fire!.attack}.`);
  expect(m.loss).toBe(0);
  expect(m.risk).toBeNull();
  // A share that, with the shot, uses up its health: a certain loss, said once.
  const dead = forecastModel(f, false, view, attacker, target, orders, { ...assault, reply: 100 - m.fire!.fire }, partners);
  expect(dead.loss).toBe(100);
  expect(dead.hpAfter).toBe(0);
  expect(dead.headline.kind).toBe('loss');
  // The pooled assault not worked out yet: the card shows the lone fight and says so, never a guessed split.
  const pending = forecastModel(f, false, view, attacker, target, orders, null, partners);
  expect(pending.counterText).toBe('1 other unit also attacks, so you share the counterattack. Until your share is known, this card shows this attack alone.');
  expect(pending.taken).toBe(m.fire!.fire + m.fire!.attack);
  // A pooled share no smaller than the lone one (the garrison and supporters reply too): no "not N" comparison.
  const more = forecastModel(f, false, view, attacker, target, orders, { ...assault, reply: m.fire!.attack + 5 }, partners);
  expect(more.counterText).toBe(`1 other unit also attacks, so you share the counterattack: ${m.fire!.attack + 5} health.`);
  // None of the counterattack reaches this unit: no line, never "you lose 0 health" against a city-fire loss (#2114 review).
  const none = forecastModel(f, false, view, attacker, target, orders, { ...assault, reply: 0 }, partners);
  expect(none.counterText).toBeNull();
  // The column's "−N city fire, −M attack" always sums to the health change above it: the shared figure, never the
  // unshared counter (UI review of #2114: "−27 city fire, −29 attack" under "−27 health" when the share was 0).
  for (const [x, attack] of [[m, 17], [none, 0], [more, m.fire!.attack + 5], [pending, m.fire!.attack], [forecastModel(f, false, view, attacker, target, orders, { ...assault, attacks: 7, reply: 0 }, partners), 0]] as const) {
    const split = healthSplit(f, x)!;
    expect(split).toEqual({ fire: m.fire!.fire, attack });
    expect(split.fire + split.attack).toBe(f.attacker_hp - x.hpAfter);
  }
  const lost = healthSplit(f, dead)!;
  expect(lost.fire + lost.attack).toBe(100);
  expect(healthSplit({ ...f, city_strike: undefined }, forecastModel({ ...f, city_strike: undefined }, false, view, attacker, target, []))).toBeNull();
});
