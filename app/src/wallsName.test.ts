// One name for the Walls bar (#2176, #2183): a Swiss or Roman city's tips, cards and report lines say its own name
// ("Alpine Redoubt", "Castrum") and never mix in the generic "the Walls" or "Walls bonus".
import { describe, expect, it } from 'vitest';
import { FixtureClient } from './test/fixtureEngine';
import { siegeFixture } from './test/siegeFixture';
import { captureForecast } from './siege';
import { cityDefenceTip, cityFireStatus, cityStrengthRule, contextFromViews, formatEvents, wallsBarLine, wallsBarRule } from './format';
import { wallsLine } from './ui/forecastWarnings';
import { splitWallsName } from './mobile/trays/cityCards';
import { whoLine } from './ui/SiegeAlerts';
import { forecastModel, strikeOutcome } from './forecastModel';
import { forecastWhy } from './forecastWhy';
import { addCity, addUnit, arenaView } from './test/arenaView';
import type { BattleForecast, CityView, Event, Faction, PlayerView } from './types';

const OWN: [Faction, string][] = [['Switzerland', 'Alpine Redoubt'], ['Rome', 'Castrum']];
/** "the Walls", "Walls bonus", or "Walls" as a word on its own: the generic name beside the faction's. */
const generic = /\bthe Walls\b|\bWalls bonus\b|(^|[^A-Za-z])Walls([^A-Za-z]|$)/;

function setup(faction: Faction) {
  const client = new FixtureClient();
  const s = siegeFixture();
  client.load(JSON.stringify(s.fixture));
  const swap = (v: PlayerView): PlayerView => ({ ...v, players: v.players.map((p) => (p.id === v.me ? { ...p, faction } : p)) });
  return { client, swap, view: swap(client.view(0)), ...s };
}

describe.each(OWN)('%s names its Walls %s on every surface', (faction, name) => {
  it('the city tips and the strength rule', () => {
    const { view, own } = setup(faction);
    const city = view.cities.find((c) => c.id === own)! as CityView;
    const texts = [cityStrengthRule(city, faction), cityDefenceTip(city, faction), wallsBarLine(city, name), wallsBarRule(city, name), cityFireStatus(view, city).text];
    for (const t of texts) {
      expect(t, t).not.toMatch(generic);
    }
    expect(cityDefenceTip(city, faction)).toBe(`${name} ${city.walls_hp} of ${city.walls_max_hp}. Hits land on it first. Strength ${city.strength}. Heals 20 a turn when not attacked.`);
    expect(cityDefenceTip(city, 'Athens')).toBe(`Walls ${city.walls_hp} of ${city.walls_max_hp}. Hits land on them first. Strength ${city.strength}. Heals 20 a turn when not attacked.`);
  });

  it('the siege forecast, the siege card and the turn report', () => {
    const { client, view, own, attackers, swap } = setup(faction);
    const f = captureForecast(view, own, view.units.filter((u) => attackers.includes(u.id)));
    for (const t of [f.forecast.text, f.forecast.detail]) expect(t, t).not.toMatch(generic);
    expect(f.forecast.detail).toContain(`${name} loses about`);
    const alarm = { kind: 'attack', attackedLastTurn: true, attackers: [{}], approaching: [], walls: 100, wallsName: name, wallsPerTurn: 75, perTurn: 30, force: 'a Field Cannon', from: 'Sparta' } as unknown as Parameters<typeof whoLine>[0];
    expect(whoLine(alarm)).toBe(`A Field Cannon from Sparta is hitting the ${name} for about 75 a turn.`);
    const before = swap(client.view(0));
    const city = before.cities.find((c) => c.id === own)!;
    const hit: Event = {
      type: 'Battle', attacker: attackers[0], attacker_owner: 1, defender: { kind: 'City', city: own, owner: city.owner }, at: city.pos,
      attacker_strength: { total: 9, parts: [] }, defender_strength: { total: 16, parts: [] }, damage_to_attacker: 0, damage_to_defender: 10,
      attacker_roll: 100, defender_roll: 100, attacker_hp_after: 100, defender_hp_after: city.hp, ranged: true, meeting: false,
    } as Event;
    const after = { ...view, cities: view.cities.map((c) => (c.id === own ? { ...c, walls_hp: (c.walls_hp ?? 0) - 10 } : c)) };
    const line = formatEvents([hit], contextFromViews(before, after)).find((l) => l.category === 'attack')!;
    for (const t of [line.text, ...line.details, ...(line.hp ?? []).map((m) => m.text)]) expect(t, t).not.toMatch(generic);
    expect(line.text).toContain(`${name} `);
  });

  it('the phone forecast for an attack on its city', async () => {
    const v = await arenaView('Mongols');
    v.players.find((p) => p.id === 2)!.faction = faction;
    const archer = addUnit(v, 0, 'Archer', { q: 6, r: 5 });
    const city = addCity(v, 2, 'Bern', { q: 8, r: 5 });
    const f: BattleForecast = {
      attacker_strength: { total: 48, parts: [['Archer', 40]] }, defender_strength: { total: 30, parts: [['City', 20], ['Walls', 10]] }, win_chance: 0, loss_chance: 0,
      expected_damage_to_attacker: 0, expected_damage_to_defender: 28, attacker_hp: 100, defender_hp: 200, ranged: true,
      walls: { tier: 2, covered: 2, percent: 100, hp: 28, max_hp: 200, expected_damage: 28, break_chance: 100 },
    } as BattleForecast;
    const model = forecastModel(f, true, v, archer, city.pos, []);
    const w = forecastWhy(f, model, v, archer, city.pos, { ranged: true });
    const texts = [...w.notes.map((n) => n.text), ...w.health.map((h) => h.label), model.headline.detail, strikeOutcome(f, true, name)];
    for (const t of texts) expect(t, t).not.toMatch(generic);
    expect(w.notes.find((n) => n.key === 'walls')!.text).toBe(`${name} II: Siege does full damage to Bern's ${name}. This hit breaks it.`);
    expect(w.health.map((h) => h.label)).toContain(`Bern ${name}`);
  });

  it('the attack forecast line and the build notes', () => {
    const f = { walls: { tier: 2, covered: 1, percent: 75, built_in: false, max_hp: 100, break_chance: 100 } } as unknown as BattleForecast;
    const half = { walls: { tier: 1, covered: 0, percent: 50, built_in: false } } as unknown as BattleForecast;
    for (const t of [wallsLine(f, 'Bern', 'Archer', 1, 27, name)!.text, wallsLine(half, 'Bern', 'Archer', 1, 18, name)!.text, splitWallsName(`Upgrade ${name} (+20%)`).note!])
      expect(t, t).not.toMatch(generic);
    expect(wallsLine(half, 'Bern', 'Archer', 0, 18, name)!.text).toBe(`${name} I takes this hit at half damage.`);
    expect(wallsLine(f, 'Bern', 'Archer', 1, 27, name)!.text).toContain('This hit breaks it.');
  });
});
