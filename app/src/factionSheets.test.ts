import { describe, expect, it } from 'vitest';
import { FACTIONS, FACTION_INFO } from './data';
import { FACTION_SHEETS, sheetCards } from './factionSheets';
import { iconUrl } from './icons';
import { leaderPortraitUrl } from './brand/ornaments';
import type { Faction } from './types';

describe('faction sheets', () => {
  it('draws an icon for every strength and price, and does not repeat one within a sheet', () => {
    for (const f of FACTIONS) {
      const names = FACTION_SHEETS[f].pairs.flatMap((p) => [p.strengthIcon, p.priceIcon].filter((n): n is string => !!n));
      for (const n of names) expect(iconUrl(n), `${f}: ${n}`).not.toBeNull();
      const strengths = FACTION_SHEETS[f].pairs.flatMap((p) => p.strengthIcon ? [p.strengthIcon] : []);
      const prices = FACTION_SHEETS[f].pairs.flatMap((p) => p.priceIcon ? [p.priceIcon] : []);
      expect(new Set(strengths).size, `${f} strengths`).toBe(strengths.length);
      expect(new Set(prices).size, `${f} prices`).toBe(prices.length);
    }
  });

  it('uses each historical people portrait', () => {
    for (const f of FACTIONS) {
      const portrait = f.toLowerCase();
      expect(leaderPortraitUrl(f), f).toContain(`people-${portrait}-360.jpg`);
    }
  });

  it('states faction benefits and prices as concrete game effects', () => {
    const copy = FACTIONS.flatMap((f) => FACTION_SHEETS[f].pairs.flatMap((p) => [p.strength ?? '', p.price ?? ""]));
    for (const line of copy) {
      expect(line).not.toMatch(/free lunch|forever|bleed yields|nothing is cheap/i);
    }
    const swiss = FACTION_SHEETS.Switzerland.pairs.slice(0, 2).map((p) => p.strength).join(' ');
    expect(swiss).toBe('Each city earns +1 Gold for every 2 population. Every 100 Gold in your treasury earns +1 Gold a turn in interest.');
    expect(swiss).toBe(FACTION_INFO.Switzerland.ability.split(' You buy buildings and units')[0]);
    // One rule, one wording: the sheet's third row keeps, for the Guide, the faction info's buying and capture sentences.
    expect(FACTION_INFO.Switzerland.ability).toContain(FACTION_SHEETS.Switzerland.pairs[2].strengthDetail);
    expect(FACTION_INFO.Switzerland.weakness).toContain(FACTION_SHEETS.Switzerland.pairs[2].priceDetail);
    expect(swiss).not.toMatch(/pair|up to|max/i);
    expect(FACTION_SHEETS.Germany.pairs[0].strength).toContain('Ruhr Foundry: +6 Production');
    expect(FACTION_SHEETS.Germany.pairs[0].price).toBeUndefined();
    expect(FACTION_SHEETS.Germany.pairs[1].price).toBe('Each of your Production buildings eats 1 Food a turn.');
    expect(FACTION_SHEETS.Germany.pairs[1].strength).toBeUndefined();
    expect(FACTION_SHEETS.Germany.pairs[2].strength).toContain('strategic deposits give twice as much');
    expect(FACTION_SHEETS.Germany.pairs).toHaveLength(5);
    expect(FACTION_SHEETS.Germany.pairs[3].strength).toContain('Your Gold and Science projects turn 50% and 25% of a city’s Production into Gold and Science');
    // A drawback that only restates its ability is not one: the project row has no price.
    expect(FACTION_SHEETS.Germany.pairs[3].price).toBeUndefined();
    expect(FACTION_SHEETS.India.pairs[0].priceDetail).toContain('Production never falls below 3');
    expect(FACTION_SHEETS.India.pairs[1].price).toBeUndefined();
    expect(FACTION_SHEETS.India.pairs[3].strength).toContain('Imperial Diwan');
    expect(FACTION_SHEETS.Mongols.pairs.filter((p) => !p.onCard && p.price).map((p) => [p.price, p.priceIcon])).toEqual([
      ['Your units get no terrain defence.', 'fortify'],
      ['You never build or upgrade Walls.', 'building-walls'],
    ]);
    expect(FACTION_SHEETS.Mongols.pairs[2].strength).toContain('Horse-mounted units cost 33% less Production and Gold.');
    expect(FACTION_SHEETS.Athens.lore).toBe('Classical Athens was known for civic debate and learning. In play, Athenian scholarship brings quick discoveries at a cost to its treasury.');
    expect(FACTION_SHEETS.Athens.lore).not.toContain('excluded many residents');
  });

  it('shows Rome’s three faction-wide strengths and its unit and building as cards', () => {
    expect(sheetCards('Rome').map((card) => card.name)).toEqual(['Legionary', 'Castrum']);
    expect(FACTION_SHEETS.Rome.pairs[0].strengthDetail).toBe('A full-health melee veteran (level 1 or higher) can found a city; the unit is consumed.');
    expect(FACTION_SHEETS.Rome.pairs[0].price).toBe('Rome cannot train or buy Settlers.');
    expect(FACTION_SHEETS.Rome.pairs[1].strength).toBe('Clearing a barbarian camp can found a city there.');
    expect(FACTION_SHEETS.Rome.pairs[1].strengthDetail).toBe('Clearing a camp on a valid site founds a city instead of paying Gold. A Scout takes Gold instead.');
    expect(FACTION_SHEETS.Rome.pairs[2].strength).toBe('Your units get +50% strength against barbarians.');
    expect(FACTION_SHEETS.Rome.pairs.slice(0, 3).some((pair) => pair.onCard)).toBe(false);
    expect(FACTION_SHEETS.Rome.pairs.slice(3).every((pair) => pair.onCard)).toBe(true);
    expect(FACTION_SHEETS.Rome).not.toHaveProperty('piece');
    expect(FACTION_SHEETS.Rome).not.toHaveProperty('win');
    expect(FACTION_SHEETS.Rome).not.toHaveProperty('lose');
  });

  it('no longer mentions the retired Mercenary Companies and thin levies', () => {
    const sheet = FACTION_SHEETS.Byzantium;
    const text = [sheet.identity, sheet.lore, sheet.lose, sheet.counteredBy, ...sheet.pairs.flatMap((p) => [p.strength, p.price ?? ''])].join(' ');
    expect(text).not.toMatch(/Company|Companies|levies|tribute|bought peace/i);
  });

  it('gives each separate rule its own line', () => {
    const lines = (f: Faction, side: 'strength' | 'price') => FACTION_SHEETS[f].pairs.flatMap((p) => (!p.onCard && p[side] ? [p[side]] : []));
    expect(lines('Egypt', 'price')).toEqual(['You have no Production.', 'A city that builds stops growing.']);
    expect(lines('Inca', 'price')).toEqual(['You have no Gold.', 'Each military unit past two costs 3 Food a turn.']);
    expect(lines('Inca', 'strength').slice(1)).toEqual(["You start with a Warak'aq instead of a Spearman.", 'Your units cross Hills and Forest for 1 move.']);
    expect(lines('India', 'strength').slice(1)).toEqual(['Your cities can be just 3 tiles apart.', 'Each of your cities gets +1 Food.']);
  });

  it('lists Russia’s population cost and combat strength penalty as two separate drawbacks', () => {
    const prices = FACTION_SHEETS.Russia.pairs.filter((p) => !p.onCard && p.price);
    expect(prices.map((p) => p.price)).toEqual([
      'Each land military unit costs 1 population.',
      'Your land military units fight at −20% combat strength.',
    ]);
    expect(prices.map((p) => p.priceIcon)).toEqual([
      'milestone-twenty-population',
      'title-strongest-army',
    ]);
  });

  it('calibrates complexity by rule-break depth and gives Rome max aggression', () => {
    expect(FACTION_SHEETS.Rome.ratings.aggression).toBe(5);
    expect([FACTION_SHEETS.Rome, FACTION_SHEETS.Egypt, FACTION_SHEETS.Celts].map((s) => s.ratings.complexity)).toEqual([5, 5, 5]);
    expect([FACTION_SHEETS.Athens, FACTION_SHEETS.Switzerland, FACTION_SHEETS.Germany].map((s) => s.ratings.complexity)).toEqual([1, 1, 1]);
    expect([FACTION_SHEETS.India, FACTION_SHEETS.Byzantium].map((s) => s.ratings.complexity)).toEqual([4, 4]);
    expect([FACTION_SHEETS.Mongols, FACTION_SHEETS.Sparta].map((s) => s.ratings.complexity)).toEqual([3, 3]);
    expect(FACTION_SHEETS.Aztecs.ratings.complexity).toBe(2);
  });
});
