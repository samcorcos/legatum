import { expect, it } from 'vitest';
import { BUILDING_KINDS, FACTIONS, IMPROVEMENT_KINDS, UNIT_KINDS, itemDescription, itemSummary, rowSummary, wonderTileText } from './data';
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

it('a unit row leaves out what its class already says and keeps what is special', () => {
  const row = (unit: (typeof UNIT_KINDS)[number], summary = itemSummary({ kind: 'Unit', unit })) => rowSummary({ kind: 'Unit', unit }, summary);
  expect(row('Spearman')).toBe('');
  expect(row('Archer')).toBe('');
  expect(row('Settler')).toBe('Founds a city. Costs 1 population.');
  expect(row('Horseman', 'Moves and attacks; beats ranged units')).toBe('Moves and attacks');
  for (const unit of UNIT_KINDS) for (const faction of FACTIONS) {
    const item: ProductionItem = { kind: 'Unit', unit };
    expect(rowSummary(item, itemSummary(item, faction)), `${faction} ${unit}`).not.toMatch(/beats (ranged|mounted) units/);
  }
});

it('the Inca Tambos card gives Food, not Gold, and describes only the Tambos', () => {
  const tambos: ProductionItem = { kind: 'Building', building: 'Roadworks' };
  expect(itemSummary(tambos, 'Inca')).toMatch(/^\+1 Food; links cities within 10 tiles \(14 with Railways\)$/);
  expect(itemDescription(tambos, 'Inca')).not.toMatch(/Gold|Warak/);
  expect(itemDescription(tambos, 'Inca')).toBe('Units resting here heal 10 more health.');
});

it('the Inca Grand Canal card says Food, as core gives it, and other empires keep Gold', () => {
  const canal: ProductionItem = { kind: 'Wonder', building: 'GrandCanal', tile: { q: 0, r: 0 } };
  expect(itemSummary(canal, 'Inca')).toBe('World wonder: +2 Food');
  expect(itemDescription(canal, 'Inca')).toContain('+2 Food');
  expect(itemDescription(canal, 'Inca')).not.toContain('Gold');
  expect(itemSummary(canal, 'Rome')).toContain('+2 Gold');
});

it.each(['VenetianArsenal', 'Fab18'] as const)('shows the Nile cancelling %s Production', (building) => {
  const item: ProductionItem = { kind: 'Wonder', building, tile: { q: 0, r: 0 } };
  expect(itemSummary(item, 'Egypt')).toContain('0 Production in Egypt');
  expect(wonderSentence(building, 'Egypt')).toContain('0 Production in its city');
  expect(itemDescription(item, 'Egypt')).toContain('0 Production in Egypt');
  for (const line of [itemSummary(item, 'Egypt'), itemDescription(item, 'Egypt'), wonderSentence(building, 'Egypt'), wonderTileText(building, 'Egypt')]) {
    expect(line).not.toContain('VP');
    expect(line).not.toMatch(/\+\d+ Production/);
  }
  expect(itemSummary(item, 'Rome')).toContain(building === 'Fab18' ? '+4 Production' : '+2 Production');
});
