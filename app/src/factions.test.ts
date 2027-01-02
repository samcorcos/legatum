import { describe, expect, it } from 'vitest';
import { FACTIONS, FACTION_INFO, FACTION_PIECES, itemDescription, itemName, techCardEffectsFor, uniquePieceBare, unitStatsFor, RULES } from './data';
import { iconUrl } from './icons';
import { buildSetup, newLobby, setSlot } from './lobby';

describe('faction content and setup', () => {
  it('states unique-piece prices in city tooltips beside the yields and combat numbers', () => {
    const foundry = itemDescription(FACTION_PIECES.Germany.item, 'Germany');
    expect(foundry).toContain('180 Production');
    expect(foundry).toContain('+6 Production');
    expect(foundry).not.toContain('Food');
    expect(foundry).toContain('Upgrades a Workshop in a city of 3 or more');
    expect(foundry).toContain('Costs 40 Iron and 20 Coal');
    expect(uniquePieceBare('Germany', true)).toContain('Costs 40 Iron and 20 Coal.');
    const lyceum = itemDescription(FACTION_PIECES.Athens.item, 'Athens');
    expect(lyceum).toContain('70 Production');
    expect(lyceum).toContain('+5 Science');
    const revenueOffice = itemDescription(FACTION_PIECES.India.item, 'India');
    expect(revenueOffice).toContain('60 Production');
    expect(revenueOffice).toContain('+3 Gold');
    expect(revenueOffice).toContain('60 Production, +3 Gold');
    const legionary = itemDescription(FACTION_PIECES.Byzantium.item, 'Byzantium');
    expect(legionary).toContain('162 Production');
    expect(legionary).toContain('84 Gold');
    expect(legionary).toContain('33 strength');
  });
  it('has complete unique-piece, rule, weakness and heraldry data for every stable ID', () => {
    expect(FACTIONS).toEqual(['Switzerland', 'India', 'Byzantium', 'Germany', 'Celts', 'Mongols', 'Sparta', 'Athens', 'Aztecs', 'Egypt', 'Rome', 'Russia', 'Inca', 'Mali']);
    for (const f of FACTIONS) {
      const info = FACTION_INFO[f];
      for (const field of ['name', 'motto', 'ability', 'weakness'] as const) expect(info[field].length).toBeGreaterThan(0);
      expect(info.rule).toContain(info.unique);
      expect(info.rule).toContain(info.weakness);
      const piece = FACTION_PIECES[f];
      if (piece) expect(itemName(piece.item, f)).toBe(piece.name);
      expect(iconUrl(`faction-${f.toLowerCase()}`)).toBeTruthy();
      expect(info.crest).toContain(`crest-${f.toLowerCase()}-512`);
      expect(info.glyph).toContain(`glyph-${f.toLowerCase()}`);
    }
    // Every faction has its own glyph and its own rendered crest: no faction borrows another's mark.
    expect(new Set(FACTIONS.map((f) => iconUrl(`faction-${f.toLowerCase()}`))).size).toBe(FACTIONS.length);
    expect(new Set(FACTIONS.map((f) => FACTION_INFO[f].crest)).size).toBe(FACTIONS.length);
    expect(FACTION_INFO.Germany.name).toBe('Germany');
    expect(FACTION_INFO.Mongols.name).toBe('Mongols');
    expect(FACTION_INFO.Rome.crest).toContain('crest-rome-512.png');
    expect(FACTION_INFO.Rome.glyph).toContain('glyph-rome.svg');
    expect(FACTION_INFO.Rome.weakness).toContain('cannot train or buy Settlers');
    expect(itemName({ kind: 'Unit', unit: 'Phalangite' }, 'Rome')).toBe('Legionary');
    expect(itemName({ kind: 'Building', building: 'Walls' }, 'Rome')).toBe('Castrum');
    expect(itemDescription({ kind: 'Building', building: 'Walls' }, 'Rome')).toContain('50 health');
  });
  it('resolves random seats without repeats, respects explicit picks, and is seed deterministic', () => {
    const seed = '18446744073709551615';
    const lobby = newLobby('solo', seed);
    const factions = buildSetup(lobby).players.map((p) => p.faction);
    expect(new Set(factions).size).toBe(factions.length);
    expect(buildSetup(lobby).players.map((p) => p.faction)).toEqual(factions);
    const picked = setSlot(lobby, 0, { faction: 'Sparta' });
    const assigned = buildSetup(picked).players.map((p) => p.faction);
    expect(assigned[0]).toBe('Sparta');
    expect(new Set(assigned).size).toBe(assigned.length);
    for (const faction of FACTIONS) {
      const lobby = setSlot(newLobby('solo', seed), 0, {faction});
      expect(buildSetup(lobby).players[0].faction).toBe(faction);
    }
  });
  it('shows the simulation-adjusted strengths and the requested cost and movement limits', () => {
    expect(FACTION_INFO.Germany.unique).toContain('180 Production, +6 Production');
    expect(FACTION_INFO.Germany.ability).toContain('Your Gold and Science projects pay more');
    expect(FACTION_INFO.Sparta.unique).toContain('20 strength');
    expect(FACTION_INFO.Sparta.ability).toContain('Spartan Veteran');
    expect(FACTION_INFO.Sparta.weakness).toContain('50% more Production');
    expect(FACTION_INFO.Switzerland.ability).toContain('Each city earns +1 Gold for every 2 population. Every 100 Gold in your treasury earns +1 Gold a turn in interest.');
    expect(FACTION_INFO.Switzerland.rule).not.toMatch(/pair|max 5|up to \+5|per 100 Gold held/i);
    expect(FACTION_INFO.India.weakness).not.toContain('send no Gold');
    expect(FACTION_INFO.India.weakness).toContain('10% per tile beyond 4');
    expect(FACTION_INFO.India.ability).toContain('Cities can be founded 3 tiles apart.');
    expect(FACTION_INFO.Germany.weakness).toBe('Each Production building in a German city costs 1 Food.');
    expect(unitStatsFor('Germany', 'Horseman').moves).toBe(unitStatsFor('India', 'Horseman').moves);
    expect(itemDescription({ kind: 'Unit', unit: 'Horseman' }, 'Germany')).toContain('4 moves.');
    expect(techCardEffectsFor('Germany', 'Industrialization')).not.toContain('Every unit has normal movement from Industrialization.');
    expect(unitStatsFor('Germany', 'Settler').cost).toBe(unitStatsFor('India', 'Settler').cost);
    expect(FACTION_INFO.Switzerland.weakness).toContain('Military unit upkeep is triple: 3 Gold a turn instead of 1.');
    expect(FACTION_INFO.Celts.weakness).toContain('Celts burn the cities they capture, except original capitals.');
    expect(FACTION_INFO.Celts.weakness).not.toContain('less strength');
    expect(FACTION_INFO.Celts.weakness).toContain(`Each barbarian camp within ${RULES.celtsWarbandFeedRadius} tiles of your cities costs ${RULES.celtsWarbandFeedGold} Gold a turn.`);
    expect(FACTION_INFO.Celts.ability).toContain("Barbarians don't attack the Celts");
    const silkRoad = 'Each city joined by road to another of your cities earns +1 Gold.';
    expect(FACTION_INFO.Mongols.ability).toContain(silkRoad);
    expect(itemDescription({ kind: 'Building', building: 'Roadworks' }, 'Mongols')).toBe(`+1 Gold and roads to cities within 8 tiles (12 with Railways). ${silkRoad}`);
    expect(itemDescription({ kind: 'Building', building: 'Roadworks' }, 'Athens')).not.toContain(silkRoad);
    expect(itemDescription({ kind: 'Building', building: 'Market' }, 'Mongols')).toBe(itemDescription({ kind: 'Building', building: 'Market' }, 'Rome'));
    // Starting promoted is every Spartan unit's rule, not the Hoplite's; its own difference is the phalanx (pieceCompare).
    expect(itemDescription(FACTION_PIECES.Sparta.item, 'Sparta')).toContain('Spartan Hoplite replaces Spearman');
    expect(itemDescription(FACTION_PIECES.Sparta.item, 'Sparta')).not.toContain('starts promoted');
    expect(FACTION_INFO.Mongols.ability).toContain('Settlers keep 2 moves');
    expect(FACTION_INFO.Mongols.ability).toContain('Horse-mounted units cost 33% less Production and Gold.');
    expect(FACTION_INFO.Mongols.weakness).not.toContain('buy no Siege');
    expect(FACTION_INFO.Mongols.weakness).toContain('The Mongols never build or upgrade Walls');
    expect(FACTION_INFO.Sparta.ability).not.toContain('restores up to 100 health');
    expect(FACTION_INFO.Sparta.ability).toContain('heals Spartan melee units within 2 tiles');
    expect(FACTION_INFO.Switzerland.ability).toContain('You buy buildings and units at 175% of their Production cost in Gold (others pay 200%).');
    expect(FACTION_INFO.Switzerland.weakness).toContain('Lose a city and its captor takes that city’s share of your treasury, by population (twice that for your capital).');
  });
});

describe('faction-accurate items', () => {
  it('never gives the Mongols Walls', async () => {
    const { availableToPlayer, factionExcludedBuilding } = await import('./data');
    const walls = { kind: 'Building', building: 'Walls' } as const;
    expect(availableToPlayer('Mongols', walls)).toBe(false);
    expect(availableToPlayer('Mongols', { kind: 'Building', building: 'UpgradeWalls' })).toBe(false);
    expect(factionExcludedBuilding('Mongols', 'Walls')).toBe('The Mongols never build Walls');
  });

  it('counts Upgrade Walls and Air Defence as buildable for everyone else, like core', async () => {
    const { availableToPlayer } = await import('./data');
    for (const faction of ['Byzantium', 'Rome', 'Switzerland'] as const) {
      expect(availableToPlayer(faction, { kind: 'Building', building: 'UpgradeWalls' })).toBe(true);
      expect(availableToPlayer(faction, { kind: 'Building', building: 'AirDefence' })).toBe(true);
    }
    expect(availableToPlayer('Mongols', { kind: 'Building', building: 'AirDefence' })).toBe(true);
  });

  it('names and describes the Byzantium buildings as ordinary ones, with city Science', async () => {
    const { availableToFaction, buildingStatsFor } = await import('./data');
    const lab = { kind: 'Building', building: 'Library' } as const;
    expect(itemName(lab, 'Byzantium')).toBe('Library');
    expect(itemName(lab, 'Athens')).toBe('Lyceum');
    expect(itemName(lab, 'India')).toBe('Library');
    expect(itemName({ kind: 'Building', building: 'Walls' }, 'Switzerland')).toBe('Alpine Redoubt');
    expect(itemName({ kind: 'Unit', unit: 'Archer' }, 'Celts')).toBe('Archer');
    expect(itemDescription(lab, 'Byzantium')).toBe(itemDescription(lab, 'India'));
    expect(itemDescription({ kind: 'Building', building: 'University' }, 'Byzantium')).toBe('+4 Science. Upgrades your Library. Needs 5 population.');
  expect(buildingStatsFor('Byzantium', 'Library').yields.science).toBeGreaterThan(0);
    expect(availableToFaction('India', { kind: 'Project', project: 'Gold' })).toBe(true);
    expect(availableToFaction('India', { kind: 'Project', project: 'Grow' })).toBe(false);
    expect(availableToFaction('Germany', { kind: 'Project', project: 'Science' })).toBe(true);
    expect(availableToFaction('Rome', { kind: 'Unit', unit: 'Settler' })).toBe(false);
    expect(itemDescription(FACTION_PIECES.Byzantium.item, 'Byzantium')).toContain('Tagmatic Soldier replaces Pikeman');
  });

  it('gives the Byzantium a Library like everyone, and its Library of Alexandria needs one', async () => {
    const { availableToFaction, greatWorkRequirement } = await import('./data');
    const library = { kind: 'Building', building: 'Library' } as const;
    expect(availableToFaction('Byzantium', library)).toBe(true);
    expect(greatWorkRequirement('GreatLibrary')).toEqual(['Library', 1]);
    expect(greatWorkRequirement('HighlandParkFordPlant')).toEqual(['Factory', 1]);
  });
});
