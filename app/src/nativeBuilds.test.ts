// The one line the native Production page says about each build (`crates/native/src/build_lines.json`, read by
// `production_page.rs`) is the web phone's (`detailFacts` in `mobile/trays/cityCards.ts`). BUILDS_WRITE=1 refreshes it.
import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { expect, it } from 'vitest';
import { BUILDING_KINDS, FACTIONS, IMPROVEMENT_KINDS, UNIT_KINDS, itemSummary, siegeBonusOf, unitClass } from './data';
import type { Faction, ProductionItem } from './types';

const FILE = path.resolve(__dirname, '../../crates/native/src/build_lines.json');

const items: [string, ProductionItem][] = [
  ...UNIT_KINDS.map((unit): [string, ProductionItem] => [`Unit:${unit}`, { kind: 'Unit', unit }]),
  ...BUILDING_KINDS.map((building): [string, ProductionItem] => [`Building:${building}`, { kind: 'Building', building }]),
  ...IMPROVEMENT_KINDS.map((improvement): [string, ProductionItem] => [`Improvement:${improvement}`, { kind: 'Improvement', improvement, tile: { q: 0, r: 0 } }]),
  ...(['Grow', 'Gold', 'Science', 'Food'] as const).map((project): [string, ProductionItem] => [`Project:${project}`, { kind: 'Project', project }]),
];

const line = (item: ProductionItem, faction?: Faction) => itemSummary(item, faction)
  + (item.kind === 'Unit' && unitClass(item.unit) === 'Air' && siegeBonusOf(item.unit) > 0 ? `. +${siegeBonusOf(item.unit)} against city health` : '');

it('the native build lines are the web’s (BUILDS_WRITE=1 refreshes them)', () => {
  const every = Object.fromEntries(items.map(([key, item]) => [key, line(item)]));
  const own = Object.fromEntries(FACTIONS.map((f) => [f, Object.fromEntries(items.filter(([key, item]) => line(item, f) !== every[key]).map(([key, item]) => [key, line(item, f)]))]));
  const text = `${JSON.stringify({ every, own }, null, 1)}\n`;
  if (process.env.BUILDS_WRITE) writeFileSync(FILE, text);
  expect(readFileSync(FILE, 'utf8'), 'build_lines.json is out of date: run BUILDS_WRITE=1 npx vitest run src/nativeBuilds.test.ts').toBe(text);
});
