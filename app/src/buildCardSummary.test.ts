import { expect, it } from 'vitest';
import { BUILDING_KINDS, FACTIONS, IMPROVEMENT_KINDS, UNIT_KINDS, itemDescription, itemSummary, moreText, wonderTileText } from './data';
import { wonderSentence } from './celebrate/unlockCard';
import type { ProductionItem } from './types';

/** Keep the complete list explicit: additions to any production kind need a short data line. */
const items: ProductionItem[] = [
  ...UNIT_KINDS.map((unit): ProductionItem => ({ kind: 'Unit', unit })),
  ...BUILDING_KINDS.map((building): ProductionItem => ({ kind: 'Building', building })),
  ...(['GreatLibrary', 'HighlandParkFordPlant', 'SuezCanal', 'YamRelayStation'] as const).map((building): ProductionItem => ({ kind: 'Wonder', building, tile: { q: 0, r: 0 } })),
  ...IMPROVEMENT_KINDS.map((improvement): ProductionItem => ({ kind: 'Improvement', improvement, tile: { q: 0, r: 0 } })),
  ...(['Gold', 'Science'] as const).map((project): ProductionItem => ({ kind: 'Project', project })),
];

it('every production item and faction variant has one nonempty summary of at most 80 characters', () => {
  for (const item of items) for (const faction of FACTIONS) {
    const summary = itemSummary(item, faction);
    expect(summary?.trim(), `${faction} ${JSON.stringify(item)} has no summary`).toBeTruthy();
    expect(summary.length, `${faction} ${JSON.stringify(item)}: ${summary}`).toBeLessThanOrEqual(80);
    expect(summary, `${faction} ${JSON.stringify(item)} contains a line break`).not.toMatch(/[\r\n]/);
  }
});

it('More never repeats the summary: the expanded text adds something', () => {
  const norm = (s: string) => s.toLowerCase().replace(/[.\s]+$/, '').trim();
  const repeats = new Set<string>();
  for (const item of items) for (const faction of FACTIONS) {
    const summary = itemSummary(item, faction);
    const more = moreText(itemDescription(item, faction), summary);
    const lead = more.match(/^(.*?\.)(\s|$)/)?.[1] ?? more;
    if (norm(more) === norm(summary) || norm(lead) === norm(summary)) repeats.add(`${faction} ${JSON.stringify(item)}: ${summary}`);
  }
  expect([...repeats]).toEqual([]);
});

it('moreText drops only a first sentence that restates the card line', () => {
  expect(moreText('+2 Food. Upgrades to the Mill with Feudalism.', '+2 Food')).toBe('Upgrades to the Mill with Feudalism.');
  expect(moreText('+2 Food. Upgrades to the Mill.', '+3 Food')).toBe('+2 Food. Upgrades to the Mill.');
  expect(moreText('+1.5 Gold', '+1.5 Gold')).toBe('+1.5 Gold');
});

it('the Inca Tambos card gives Food, not Gold, and describes only the Tambos', () => {
  const tambos: ProductionItem = { kind: 'Building', building: 'Roadworks' };
  expect(itemSummary(tambos, 'Inca')).toMatch(/^\+1 Food; links cities within 10 tiles \(14 with Railways\)$/);
  expect(itemDescription(tambos, 'Inca')).not.toMatch(/Gold|Warak/);
  expect(itemDescription(tambos, 'Inca')).toBe('Friendly units resting here heal +10 health faster.');
});

it('the Inca Grand Canal card says Food, as core gives it, and other empires keep Gold', () => {
  const canal: ProductionItem = { kind: 'Wonder', building: 'GrandCanal', tile: { q: 0, r: 0 } };
  expect(itemSummary(canal, 'Inca')).toBe('World wonder: +2 Food and +1 VP (builder only)');
  expect(itemDescription(canal, 'Inca')).toContain('+2 Food');
  expect(itemDescription(canal, 'Inca')).not.toContain('Gold');
  expect(itemSummary(canal, 'Rome')).toContain('+2 Gold');
});

it.each(['VenetianArsenal', 'Fab18'] as const)('shows the Nile cancelling %s Production while preserving the builder point', (building) => {
  const item: ProductionItem = { kind: 'Wonder', building, tile: { q: 0, r: 0 } };
  expect(itemSummary(item, 'Egypt')).toContain('0 Production in Egypt');
  expect(wonderSentence(building, 'Egypt')).toContain('0 Production in its city');
  expect(itemDescription(item, 'Egypt')).toContain('The Nile gives Egypt no Production');
  for (const line of [itemSummary(item, 'Egypt'), itemDescription(item, 'Egypt'), wonderSentence(building, 'Egypt'), wonderTileText(building, 'Egypt')]) {
    expect(line).toContain('+1 VP');
    expect(line).not.toMatch(/\+\d+ Production/);
  }
  expect(itemSummary(item, 'Rome')).toContain(building === 'Fab18' ? '+4 Production' : '+2 Production');
});
