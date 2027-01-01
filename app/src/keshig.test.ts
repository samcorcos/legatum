// The Mongol Keshig (#4988): the Mongols' Medieval mounted unit (the Knight's slot), a mounted archer. Copy, art, upgrade wording and the
// order UX read the same rule everywhere; the numbers come from core's rules export, never from prose.
import { describe, expect, it } from 'vitest';
import { FACTIONS, FACTION_INFO, FACTION_PIECES, KESHIG_CHOICE, KESHIG_KIND, RULES, attacksInMelee, effectiveUnitCost, itemCardText, itemDescription, itemName, techCardEffectsFor, uniquePieceGain, unitStatsFor } from './data';
import { pieceComparison } from './pieceCompare';
import { FACTION_SHEETS } from './factionSheets';
import { iconUrl } from './icons';
import { unitArtSlug, unitCardUrl, unitMiniatureUrl, unitPanelUrl, unitThumbUrl } from './unitArt';
import { parseUpgradeEffect, unitMatchup } from './ui/unlockCardModel';
import { techCardUnlocks } from './ui/techCardUnlocks';
import type { ResearchView } from './types';

const keshig = { ...RULES.keshig, ranged: unitStatsFor('Mongols', KESHIG_KIND).ranged };
const keshigItem = { kind: 'Unit', unit: 'Knight' } as const;

describe('the Keshig piece', () => {
  it('gives the Mongol Knight a bow and the Mongol movement bonus', () => {
    expect(KESHIG_KIND).toBe('Knight');
    const s = unitStatsFor('Mongols', 'Knight');
    const h = unitStatsFor('Rome', 'Knight');
    expect(s.strength).toBe(h.strength);
    expect(s.moves).toBe(h.moves + 1);
    expect([s.cost, s.ranged, s.range]).toEqual([keshig.cost, keshig.ranged, keshig.range]);
    expect(attacksInMelee('Knight')).toBe(true);
    for (const unit of ['Horseman', 'Cataphract', 'Cuirassier'] as const) {
      expect(unitStatsFor('Mongols', unit).ranged).toBe(0);
      expect(itemName({ kind: 'Unit', unit }, 'Mongols')).toBe(unit);
    }
    expect(attacksInMelee('Archer')).toBe(false);
    expect(FACTION_PIECES.Mongols).toEqual({ item: keshigItem, name: 'Keshig' });
    expect(itemName(keshigItem, 'Mongols')).toBe('Keshig');
    expect(itemName(keshigItem, 'Rome')).toBe('Knight');
    expect(itemName(keshigItem, 'India')).toBe('War Elephant');
  });

  it('prints the rule once, with the numbers from the rules export', () => {
    // The comparison prints the choice; the build card and hovercard state the limit of a shot.
    expect(pieceComparison('Mongols', keshigItem)!.rules.map((r) => r.text)).toEqual([KESHIG_CHOICE]);
    const s = unitStatsFor('Mongols', 'Knight');
    const discountedCost = effectiveUnitCost('Mongols', 'Knight');
    expect(FACTION_INFO.Mongols.unique).toBe(`Keshig replaces Knight: ${discountedCost} Production, ${s.strength} strength, ${s.ranged} ranged · range ${s.range}, ${s.moves} moves.`);
    expect(uniquePieceGain('Mongols')).toContain(`${s.ranged} ranged · range ${s.range}`);
    // The build card leads with the difference and its price is in the tooltip prose.
    expect(itemCardText(keshigItem, 'Mongols')).toBe(`Shoots at range ${keshig.range} without return fire. A shot cannot take a city.`);
    expect(itemDescription(keshigItem, 'Mongols')).toContain(`${discountedCost} Production`);
  });

  it('is on the faction sheet as a strength with its real cost as the price', () => {
    const pair = FACTION_SHEETS.Mongols.pairs.find((p) => p.strengthIcon === 'unit-keshig')!;
    expect(pair.strength).toBe(`Chivalry unlocks the Keshig. It replaces the Knight and can shoot up to ${keshig.range} tiles with ${keshig.ranged} ranged strength.`);
    expect(pair.price).toBe(`A Keshig costs ${Math.floor((keshig.cost * RULES.mongolsHorseCostPercent) / 100)} Production.`);
    expect(iconUrl('unit-keshig')).toBeTruthy();
  });

  it('keeps the Mongol Scout ordinary: no Outrider or Wayfinder anywhere in the player copy', () => {
    const copy = [JSON.stringify(FACTION_INFO.Mongols), JSON.stringify(FACTION_SHEETS.Mongols), JSON.stringify(unitStatsFor('Mongols', 'Scout'))].join(' ');
    expect(copy).not.toMatch(/Outrider|Wayfinder|3 sight|sees 3/i);
    expect(unitStatsFor('Mongols', 'Scout').strength).toBe(unitStatsFor('India', 'Scout').strength);
    expect(itemName({ kind: 'Unit', unit: 'Scout' }, 'Mongols')).toBe('Scout');
    for (const f of FACTIONS) expect(JSON.stringify(FACTION_INFO[f])).not.toMatch(/Outrider/);
  });
});

describe('the Keshig upgrade wording', () => {
  it.each([false, true])('gains the bow at Chivalry and loses it at Metallurgy (Industry %s)', (industry) => {
    expect(techCardEffectsFor('Mongols', 'Horsemanship', industry)).toContain('Horsemen can upgrade to Cataphracts');
    expect(techCardEffectsFor('Mongols', 'Chivalry', industry)).toContain('Cataphracts can upgrade to Keshigs');
    expect(techCardEffectsFor('Mongols', 'Metallurgy', industry)).toContain('Keshigs can upgrade to Cuirassiers and lose the bow');
    expect(techCardEffectsFor('Rome', 'Chivalry', industry)).toContain('Cataphracts can upgrade to Knights');
    expect(techCardEffectsFor('Rome', 'Metallurgy', industry)).toContain('Knights can upgrade to Cuirassiers');
  });

  it('draws both units of the upgrade line and names the Keshig on the card', () => {
    expect(parseUpgradeEffect('Keshigs can upgrade to Cuirassiers and lose the bow')).toEqual({ from: 'Knight', to: 'Cuirassier' });
    expect(parseUpgradeEffect('Cataphracts can upgrade to Keshigs')).toEqual({ from: 'Cataphract', to: 'Knight' });
    expect(parseUpgradeEffect('Horsemen can upgrade to Cataphracts')).toEqual({ from: 'Horseman', to: 'Cataphract' });
    const labels = techCardUnlocks({ unlocks: [] } as unknown as ResearchView, 'Chivalry', 'Mongols').map((u) => u.label);
    expect(labels).toContain('Cataphracts can upgrade to Keshigs');
  });

  it('explains on its hovercard that a shot fights as ranged', () => {
    const line = unitMatchup('Mounted', true)!.line;
    expect(line).toContain('gets no bonus against its arrows');
    expect(unitMatchup('Mounted')!.line).not.toContain('arrows');
  });
});

describe('the Keshig art', () => {
  it('uses the horse-archer painting for the Keshig and the ordinary art for the Scout', () => {
    expect(unitArtSlug('Knight', 'Mongols')).toBe('keshig');
    expect(unitArtSlug('Cataphract', 'Mongols')).toBe('cataphract');
    expect(unitArtSlug('Knight', 'India')).toBe('war-elephant');
    expect(unitArtSlug('Knight', 'Rome')).toBe('knight');
    expect(unitArtSlug('Horseman', 'Mongols')).toBe('horseman');
    expect(unitArtSlug('Scout', 'Mongols')).toBe('scout');
    for (const url of [unitThumbUrl('Knight', 'Mongols'), unitMiniatureUrl('Knight', 'Mongols'), unitCardUrl('Knight', 'Mongols'), unitPanelUrl('Knight', 'Mongols')]) expect(url, 'keshig art').toBeTruthy();
    expect(unitMiniatureUrl('Knight', 'Mongols')).not.toBe(unitMiniatureUrl('Knight', 'Rome'));
    expect(unitMiniatureUrl('Scout', 'Mongols')).toBe(unitMiniatureUrl('Scout', 'India'));
  });
});
