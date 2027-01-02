// @vitest-environment happy-dom
// The faction sheet: every faction's special unit and special buildings are painted cards, each rule stated once, the missions in one block.
import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import { FACTIONS, FACTION_INFO } from '../data';
import { FACTION_SHEETS, sheetCards } from '../factionSheets';
import { missionTree } from '../missions/catalog';
import { itemArtUrl } from '../unlockArt';
import { FactionSheetView } from './FactionPicker';

const BUILDING_CARDS: Record<string, string[]> = {
  Switzerland: ['Alpine Redoubt'],
  India: ['Revenue Office'],
  Germany: ['Ruhr Foundry'],
  Sparta: ['Agoge'],
  Athens: ['Lyceum'],
  Egypt: ['Royal Granary'],
  Rome: ['Castrum'],
  Russia: ['Zemstvo'],
  Inca: ['Tambos'],
  Mali: ['Sankore Madrasa'],
};

const GOAL_BUILDINGS = new Set(['ImperialDiwan', 'YamRelayStation', 'RoyalTomb']);

const sheetOf = (f: (typeof FACTIONS)[number]) => {
  const host = document.createElement('div');
  host.innerHTML = renderToStaticMarkup(<FactionSheetView faction={f} sheetId={`sheet-${f}`} />);
  return host;
};

describe('faction sheet cards', () => {
  it('shows the special unit first and each live special building after it (never 2 VP goal buildings), all painted', () => {
    for (const f of FACTIONS) {
      const cards = sheetCards(f);
      expect(cards[0].item.kind, `${f} unit`).toBe('Unit');
      expect(cards.slice(1).map((c) => c.name), `${f} buildings`).toEqual(BUILDING_CARDS[f] ?? []);
      for (const c of cards) {
        if (c.item.kind === 'Building') expect(GOAL_BUILDINGS.has(c.item.building), `${f} ${c.name} is not a goal building`).toBe(false);
        expect(itemArtUrl(c.item, f, 256), `${f} ${c.name} art`).not.toBeNull();
      }
      expect(sheetOf(f).querySelectorAll('.pc'), `${f} cards`).toHaveLength(cards.length);
    }
  });

  it('names the people’s mission tree once, in one block, and keeps no "How you win" block', () => {
    for (const f of FACTIONS) {
      const host = sheetOf(f), tree = missionTree(f)!;
      expect(host.textContent, f).not.toContain('How you win');
      expect(host.querySelectorAll('.fs-goal'), f).toHaveLength(1);
      expect(host.querySelector('.fs-goal-head b')!.textContent, f).toBe(tree.title);
      expect(host.textContent!.split(tree.ambition).length - 1, `${f} ambition once`).toBe(1);
    }
  });

  it('has no opening tip and drops "How you lose" where a price already says it', () => {
    for (const f of FACTIONS) {
      const host = sheetOf(f);
      expect(host.querySelector('.fs-tip'), f).toBeNull();
      expect(host.textContent!.includes('need no strategic resource'), f).toBe(false);
      expect(host.textContent!.includes('How you lose'), f).toBe(!!FACTION_SHEETS[f].lose);
    }
    expect(FACTION_SHEETS.Aztecs.lose).toBeTruthy();
    expect(FACTION_SHEETS.Sparta.lose).toBeUndefined();
  });

  it('holds together for a faction with no counter yet', () => {
    const host = document.createElement('div');
    const sheet = FACTION_SHEETS.Athens, counter = sheet.counteredBy;
    sheet.counteredBy = undefined;
    try {
      host.innerHTML = renderToStaticMarkup(<FactionSheetView faction="Athens" sheetId="x" />);
    } finally {
      sheet.counteredBy = counter;
    }
    expect(host.textContent).not.toContain('Countered by');
    expect(host.querySelectorAll('.pc')).toHaveLength(2);
    expect(host.querySelector('.fs-sheet-name')!.textContent).toBe(FACTION_INFO.Athens.name);
  });

  it('shows the Beta tag only on a beta faction', () => {
    const badge = (f: (typeof FACTIONS)[number]) => sheetOf(f).querySelector('[data-testid="fs-beta"]');
    for (const f of FACTIONS) {
      if (FACTION_SHEETS[f].beta) expect(badge(f)?.textContent, f).toBe('Beta');
      else expect(badge(f), f).toBeNull();
    }
    expect(badge('Mali')?.textContent).toBe('Beta');
    FACTION_SHEETS.Athens.beta = true;
    try {
      expect(badge('Athens')?.textContent).toBe('Beta');
    } finally {
      delete FACTION_SHEETS.Athens.beta;
    }
  });
});
