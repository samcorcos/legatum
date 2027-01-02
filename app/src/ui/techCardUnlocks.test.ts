import { describe, expect, it } from 'vitest';
import { FACTIONS, TECHS, UNIT_NAME, itemName, techHasBenefit, treeTechs, unitStatsFor } from '../data';
import { iconUrl, resourceArtUrl } from '../icons';
import { eraResource } from '../resources';
import type { Faction, ResearchView, TechId, TechUnlock, UnitKind } from '../types';
import { benefitLine, techCardLine, techCardUnlocks } from './techCardUnlocks';
import { parseUpgradeEffect, unlockHover } from './unlockCardModel';
import RULES from '../rules.generated.json';

const research = { unlocks: [] } as unknown as ResearchView;
const icons = (tech: Parameters<typeof techCardUnlocks>[1], faction: Faction = 'India') => techCardUnlocks(research, tech, faction).map((u) => u.icon);

describe('tech card effect icons', () => {
  it('draw the building, unit or yield an effect names', () => {
    expect(icons('Irrigation')).toEqual(['yield-food', 'yield-food']);
    expect(icons('CodeOfLaws')).toEqual(['effect-insight']);
    // The Phalangite is an item on the view's unlock list; the upgrade and Siege lines are effects.
    expect(icons('Mathematics')).toEqual(['ui-siege', 'unit-spearman']);
    expect(icons('Feudalism')).toEqual(['unit-phalangite']);
    expect(icons('MilitaryEngineering')).toEqual(['yield-gold']);
    expect(icons('PrintingPress')).toEqual(['building-library', 'building-market', 'effect-insight']);
    expect(icons('FusionPower')).toEqual(['yield-production', 'building-stockexchange']);
    expect(icons('StealthTechnology')).toContain('resource-silicon');
    expect(icons('IronWorking')).toContain('resource-iron');
  });

  it('Fusion Power drops the building Coal/Oil waiver in Industry mode, while Steam Power shows the Mine bonus', () => {
    const fusion = techCardUnlocks(research, 'FusionPower', 'India', true).map((e) => e.label);
    expect(fusion).toContain('+5 Production in every city');
    expect(fusion.join()).not.toMatch(/Coal|Oil|Stock Exchanges|Research Labs/);

    const steamIndia = techCardUnlocks(research, 'SteamPower', 'India', true).map((e) => e.label);
    expect(steamIndia).toContain('Iron and Coal Mines give 1 more a turn');
    const steamGermany = techCardUnlocks(research, 'SteamPower', 'Germany', true).map((e) => e.label);
    expect(steamGermany).toContain('Iron and Coal Mines give 2 more a turn');
  });

  it('Fusion Power card shows and explains the Coal and Oil waiver for Stock Exchanges', () => {
    const entries = techCardUnlocks(research, 'FusionPower', 'India');
    const waiver = entries.find((e) => e.label.includes('Stock Exchanges'));
    expect(waiver?.label).toBe('Factories, Stock Exchanges and Research Labs no longer need Coal or Oil');
    const hover = unlockHover(waiver!, 'India');
    expect(hover.type).toBe('effect');
    if (hover.type === 'effect') {
      expect(hover.why).toContain('Stock Exchanges');
      expect(hover.why).toContain('Oil');
    }
  });

  it('every effect icon exists in the icon set', () => {
    for (const faction of FACTIONS) for (const tech of TECHS) for (const icon of icons(tech, faction)) {
      const art = icon.startsWith('resource-') ? resourceArtUrl(icon.slice('resource-'.length)) : iconUrl(icon);
      expect(art, `${tech}: ${icon}`).not.toBeNull();
    }
  });

  it('names every strategic resource reveal with its medallion', () => {
    for (const [tech, resource] of [['IronWorking', 'Iron'], ['Gunpowder', 'Niter'], ['Industrialization', 'Coal'], ['Combustion', 'Oil'], ['AutonomousSystems', eraResource(8)!]] as const) {
      expect(techCardUnlocks(research, tech, 'India')).toContainEqual(expect.objectContaining({
        label: `Reveals ${resource} on the map`, icon: `resource-${resource.toLowerCase()}`,
      }));
    }
  });

  it('places each resource reveal before bonuses that depend on its deposit', () => {
    for (const [tech, resource] of [['Combustion', 'Oil'], ['IronWorking', 'Iron'], ['Gunpowder', 'Niter'], ['Industrialization', 'Coal'], ['AutonomousSystems', 'Silicon']] as const) {
      const labels = techCardUnlocks(research, tech, 'India').map((u) => u.label);
      const reveal = labels.findIndex((label) => label.startsWith(`Reveals ${resource} on the map`));
      expect(reveal, tech).toBeGreaterThanOrEqual(0);
      for (const [index, label] of labels.entries()) if (new RegExp(`\\b${resource} (?:Wells?|Mines?|deposits?)\\b`).test(label) && index !== reveal)
        expect(reveal, `${tech}: ${label}`).toBeLessThan(index);
    }
    const combustion = techCardUnlocks(research, 'Combustion', 'India').map((u) => u.label);
    expect(combustion.indexOf('Reveals Oil on the map')).toBeLessThan(combustion.findIndex((label) => label.includes('Oil Wells')));
  });

  it('say which unit line upgrades, with that unit as the icon', () => {
    expect(techCardUnlocks(research, 'Chivalry', 'India').map((u) => u.label)).toEqual(['Cataphracts can upgrade to Knights']);
    expect(icons('Chivalry')).toEqual(['unit-cataphract']);
    expect(techCardUnlocks(research, 'Rifling', 'India').map((u) => u.label)).toEqual(['Musketmen can upgrade to Riflemen: Siege built in']);
    // The Mongols buy Siege from the Medieval era, so their cards carry the Siege lines too.
    expect(techCardUnlocks(research, 'Metallurgy', 'Mongols').map((u) => u.label)).toEqual(['Siege: full damage to Walls up to level III', 'Keshigs can upgrade to Cuirassiers and lose the bow']);
    expect(icons('Metallurgy', 'Mongols')).toEqual(['ui-siege', 'unit-keshig']);
    expect(techCardUnlocks(research, 'Metallurgy', 'India').map((u) => u.label)).toEqual(['Siege: full damage to Walls up to level III', 'Knights can upgrade to Cuirassiers']);
    expect(techCardUnlocks(research, 'Machinery', 'India').map((u) => u.label)).toEqual(['Siege: full damage to Walls up to level II', 'Can build Lumber Mills on Forest (+1 Production)', 'Composite Archers can upgrade to Crossbowmen']);
    expect(icons('Machinery')).toEqual(['ui-siege', 'building-mill', 'unit-compositearcher']);
    expect(techCardUnlocks(research, 'Guilds', 'India').map((u) => u.label)).toEqual(['+1 Production for each Workshop, Forge and Factory']);
    expect(icons('Guilds')).toEqual(['building-workshop']);
  });
});

describe('faction-accurate tech cards', () => {
  it('folds upgrade paths into unlocked units and keeps unmatched upgrades standalone', () => {
    const unit = (kind: UnitKind): TechUnlock => ({
      tech: 'Gunpowder', item: { kind: 'Unit', unit: kind }, name: UNIT_NAME[kind], cost: 210,
      buy_cost: 420, yields: { food: 0, production: 0, gold: 0, science: 0 }, city_strength: 0,
      unit_strength: 40, upgrade_cost: 100,
    });
    const unlocked = { unlocks: [unit('Musketman'), unit('Arquebusier')] } as ResearchView;
    const rows = techCardUnlocks(unlocked, 'Gunpowder', 'India');
    expect(rows.filter((u) => u.kind !== 'Effect').map((u) => [u.label, u.upgradeFrom])).toEqual([
      ['Musketman', 'Pikeman'], ['Arquebusier', 'Crossbowman'],
    ]);
    // Niter's reveal is the only effect: both upgrade lines folded into their units.
    expect(rows.filter((u) => u.kind === 'Effect').map((u) => u.label)).toEqual(['Reveals Niter on the map']);
    const withoutTarget = { unlocks: [unit('Musketman')] } as ResearchView;
    expect(techCardUnlocks(withoutTarget, 'Gunpowder', 'India').map((u) => u.label)).toEqual([
      'Musketman', 'Reveals Niter on the map', 'Crossbowmen can upgrade to Arquebusiers',
    ]);
  });
  it('show Byzantium every effect, city Science included, like every other faction', () => {
    for (const tech of ['StealthTechnology', 'PrintingPress'] as const) {
      expect(techCardUnlocks(research, tech, 'Byzantium').map((u) => u.label)).toEqual(techCardUnlocks(research, tech, 'India').map((u) => u.label));
      expect(techCardUnlocks(research, tech, 'Byzantium')).not.toEqual([]);
    }
    expect(techCardUnlocks(research, 'PrintingPress', 'Athens').map((u) => u.label)).toEqual([
      '+1 Science for each Library, University and Research Lab',
      '+1 Gold for each Market and Bank',
      'Reveals the map 5 tiles beyond your borders, then 1 more tile every 5 turns. Shows the population and improvements of empires you have met, even in fog.',
    ]);
  });

  it('every card a faction researches gives it something; a tech with nothing for it is skipped', () => {
    expect(techHasBenefit('Byzantium', 'PrintingPress')).toBe(true);
    // The Mongols never raise Walls (rules 57), but Masonry's Quarry bonus still helps them.
    expect(techHasBenefit('Mongols', 'Masonry')).toBe(true);
    // The Nile: Egypt has no Production, so Bronze Working's Workshop does nothing for it: Egypt skips it.
    // Chivalry lost the Castle to Walls levels (rules 58); the Aztecs cannot ride, so they skip it until it gets an Aztec benefit (asked Sam, 2026-11-25).
    const noBenefit = new Set<string>(['Egypt BronzeWorking', 'Aztecs Chivalry', 'Inca Currency', 'Inca Banking']);
    // Egypt's cards drop the lines that only add Production.
    expect(techCardUnlocks(research, 'Masonry', 'Egypt')).toEqual([]);
    // ...and its building and wonder tiles drop their Production yield (the Marib Dam' +1 Production).
    const pyramids = { unlocks: [{ tech: 'Masonry', item: { kind: 'Building', building: 'MaribDam' }, name: 'MaribDam', cost: 240, buy_cost: null,
      yields: { food: 0, production: 1, gold: 0, science: 0 }, city_strength: 0, unit_strength: 0, upgrade_cost: null }] } as unknown as ResearchView;
    expect(techCardUnlocks(pyramids, 'Masonry', 'Egypt')[0].yields).toEqual([]);
    expect(techCardUnlocks(pyramids, 'Masonry', 'India')[0].yields).toEqual([['production', 1]]);
    expect(techCardUnlocks(research, 'Guilds', 'Egypt').map((u) => u.label)).toContain('+1 Gold for each Market and Bank');
    expect(techCardUnlocks(research, 'AssemblyLine', 'Egypt').map((u) => u.label)).toContain('+1 Gold for each Bank and Stock Exchange');
    for (const faction of FACTIONS) for (const tech of TECHS) expect(techHasBenefit(faction, tech), `${faction} ${tech}`).toBe(!noBenefit.has(`${faction} ${tech}`));
    // Industry (Beta) has its own tree: Egypt needs Workshops for their goods, and Fusion Power is Production only.
    const noIndustryBenefit = new Set<string>(['Egypt FusionPower', 'Aztecs Chivalry', 'Inca Currency', 'Inca Banking']);
    for (const faction of FACTIONS) for (const tech of treeTechs(true)) expect(techHasBenefit(faction, tech, true), `Industry ${faction} ${tech}`).toBe(!noIndustryBenefit.has(`${faction} ${tech}`));
  });
});

describe('a tech card states a unit once', () => {
  const unitsOf = (tech: string) => Object.entries(RULES.unitStats as unknown as Record<string, { requires: string | null }>).filter(([, u]) => u.requires === tech).map(([kind]) => kind as UnitKind);
  const unlockOf = (tech: Parameters<typeof techCardUnlocks>[1], unit: UnitKind, faction: Faction): TechUnlock => {
    const stats = unitStatsFor(faction, unit);
    return {
      tech, item: { kind: 'Unit', unit }, name: itemName({ kind: 'Unit', unit }, faction), cost: stats.cost, buy_cost: null,
      yields: { food: 0, production: 0, gold: 0, science: 0 }, city_strength: 0, unit_strength: stats.strength, unit_ranged: stats.ranged, upgrade_cost: null,
    };
  };
  const cardOf = (tech: Parameters<typeof techCardUnlocks>[1], faction: Faction) =>
    techCardUnlocks({ unlocks: unitsOf(tech).map((unit) => unlockOf(tech, unit, faction)) } as ResearchView, tech, faction);

  it('gives the same cost on the Tank row and hover, under the active rules', () => {
    const tech = 'ArmouredWarfare';
    const view = { unlocks: [unlockOf(tech, 'Tank', 'India')] } as ResearchView;
    for (const industry of [false, true]) {
      const row = techCardUnlocks(view, tech, 'India', industry).find((u) => u.label === 'Tank')!;
      expect(row.supply).toBe(industry ? 'Costs 30 Machines · 10 Oil' : 'Costs 10 Oil');
      expect(unlockHover(row, 'India', industry)).toMatchObject({ supply: industry ? 'Costs 30 Machines · 10 Oil. Build in a city with a working Factory.' : row.supply });
    }
  });

  it('keeps the cost apart from the aircraft’s own rule', () => {
    const tech = 'StealthTechnology';
    const view = { unlocks: [unlockOf(tech, 'StealthFighter', 'India')] } as ResearchView;
    const row = techCardUnlocks(view, tech, 'India', true).find((u) => u.label === 'Stealth Fighter')!;
    expect(row.supply).toBe('Costs 30 Microchips · 10 Oil');
    expect(row.notes.join(' ')).not.toContain('Silicon');
    expect(unlockHover(row, 'India', true)).toMatchObject({
      supply: expect.stringContaining(row.supply!), rule: expect.any(String),
    });
  });

  it('puts the Stealth aircraft reach, guard, intercept, Silicon and upgrade path on their rows', () => {
    const card = cardOf('StealthTechnology', 'India');
    const ranged = (unit: UnitKind) => `${unitStatsFor('India', unit).ranged} ranged`;
    expect(card.map((u) => u.label)).toEqual(['Stealth Bomber', 'Stealth Fighter', 'Hangars hold 3 aircraft']);
    const row = (name: string) => card.find((u) => u.label === name)!;
    expect([row('Stealth Fighter').strength, ...row('Stealth Fighter').notes]).toEqual([ranged('StealthFighter'), 'strikes 7 tiles, guards 7']);
    expect([row('Stealth Bomber').strength, ...row('Stealth Bomber').notes]).toEqual([ranged('StealthBomber'), 'strikes and scouts anywhere on the map; only Stealth Fighters stop it']);
    expect([row('Stealth Fighter').supply, row('Stealth Bomber').supply]).toEqual(['Costs 10 Silicon', 'Costs 10 Silicon']);
    expect([row('Stealth Fighter').upgradeFrom, row('Stealth Bomber').upgradeFrom]).toEqual(['Jet Fighter', 'Jet Bomber']);
    expect(card.some((u) => /can upgrade/.test(u.label))).toBe(false);
  });

  it('keeps a rule with no unit on the card as a rule', () => {
    expect(techCardUnlocks(research, 'StealthTechnology', 'India').map((u) => u.label)).toEqual([
      'Stealth aircraft cost Silicon instead of Oil', 'Hangars hold 3 aircraft',
      'Jet Fighters can upgrade to Stealth Fighters: strike up to 7 tiles away; guard 7 tiles around their city',
      'Jet Bombers can upgrade to Stealth Bombers: strike and scout anywhere on the map; only Stealth Fighters intercept them',
    ]);
  });

  it('no rule row on any card names a unit that the same card unlocks, unless it is an upgrade', () => {
    for (const faction of FACTIONS) for (const tech of TECHS) {
      const card = cardOf(tech, faction);
      const names = card.filter((u) => u.kind === 'Unit').map((u) => u.label);
      for (const rule of card.filter((u) => u.kind === 'Effect' && !u.upgrades.length && !parseUpgradeEffect(u.label))) {
        for (const name of names) expect(rule.label, `${faction} ${tech}: "${rule.label}" repeats ${name}`).not.toMatch(new RegExp(`\\b${name}`));
      }
    }
  });
});

describe('a world wonder', () => {
  it('leads the card', () => {
    const research = { unlocks: [{ tech: 'Masonry', item: { kind: 'Building', building: 'MaribDam' }, name: 'Marib Dam', yields: {} }] } as unknown as ResearchView;
    expect(techCardUnlocks(research, 'Masonry', 'India').find((u) => u.label === 'Marib Dam')?.wonder).toBe(true);
  });
});

describe('research card wording', () => {
  const entry = (label: string, kind: 'Effect' | 'Building' = 'Effect') => ({ label, kind } as unknown as Parameters<typeof techCardLine>[0]);
  it('keeps a long rule to its point on a card, and shortens a build or upgrade line further', () => {
    expect(benefitLine(entry('Reveals Iron on the map · Mines on it give +1 Production'))).toBe('Reveals Iron');
    expect(techCardLine(entry('Mines upgrade: Deep Mine (+1 Production)'))).toBe('Mines +1 Production');
    expect(techCardLine(entry('Can build Fishing Boats (+1 Food)'))).toBe('Fishing Boats +1 Food');
    expect(benefitLine(entry('Library', 'Building'))).toBe('Library');
  });
});

describe('a percentage in today’s amounts', () => {
  const y = (production: number, science: number) => ({ food: 0, production, gold: 0, science });
  const research = (tech: TechId, changes: ReturnType<typeof y>[], known: TechId[] = []) =>
    ({ known, unlocks: [], catalog: [{ tech, income_change: changes.map((yields, i) => ({ label: `City ${i}`, yields })) }] }) as unknown as ResearchView;
  const today = (tech: TechId, faction: Faction, r: ResearchView) => techCardUnlocks(r, tech, faction, true).map((u) => u.today).filter((t) => t !== undefined);

  it('adds up what every city would gain, on the row that names the percentage only', () => {
    expect(today('ScientificMethod', 'Athens', research('ScientificMethod', [y(0, 2), y(0, 4)]))).toEqual(['+6 Science a turn with today’s cities']);
    expect(today('RecursiveAi', 'Athens', research('RecursiveAi', [y(3, 0), y(5, 0)]))).toEqual(['+8 Production a turn with today’s cities']);
    // Egypt's is a share of what a city is building, which no amount counts.
    expect(today('RecursiveAi', 'Egypt', research('RecursiveAi', []))).toEqual([]);
  });
  it('says a known zero, and says nothing once it is known', () => {
    expect(today('ScientificMethod', 'Athens', research('ScientificMethod', []))).toEqual(['No extra Science with today’s cities']);
    expect(today('RecursiveAi', 'Athens', research('RecursiveAi', []))).toEqual(['No extra Production with today’s cities']);
    expect(today('ScientificMethod', 'Athens', research('ScientificMethod', [], ['ScientificMethod']))).toEqual([null]);
  });
});
