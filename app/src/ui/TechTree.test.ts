import { expect, it } from 'vitest';
import { RULES, TECHS } from '../data';
import type { PlayerView, TechId, TechOption } from '../types';
import { goalForecast, treeColumns, treeLinks } from './TechTree';

const eraOf = (t: TechId): number => (RULES.techs as unknown as Record<TechId, { era: number }>)[t].era;
const catalog: TechOption[] = TECHS.map((tech) => ({ tech, era: eraOf(tech), cost: { total: 100, parts: [] } as never, turns: 1, researchable: false, known_by: 0 }));

it('lays out every technology once, five to an era, with the spear line on top', () => {
  const cols = treeColumns(catalog);
  expect(cols[1][0]).toBe('Mathematics');
  expect(cols[2][0]).toBe('Feudalism');
  expect(cols.flat().sort()).toEqual([...TECHS].sort());
  expect(cols.every((c) => c.length === 5)).toBe(true);
});

it('links each unit and building line forward across eras, never inside one era', () => {
  const links = treeLinks(eraOf);
  expect(links.length).toBeGreaterThan(20);
  for (const l of links) expect(eraOf(l.to)).toBeGreaterThan(eraOf(l.from));
  expect(new Set(links.map((l) => l.line))).toEqual(new Set(['Melee', 'Ranged', 'Mounted', 'Air', 'Economy']));
});

it('forecasts a goal from its missing prerequisites and E - 2 foundations, at one a turn at least', () => {
  const cols = treeColumns(catalog);
  // Feudalism (Medieval, era 2) requires IronWorking + Mathematics (Classical) plus every Ancient tech (already known here).
  const goal = cols[2][0];
  const view = { turn: 10, economy: { science_per_turn: { total: 1000 } }, research: { known: cols[0], catalog, progress: 0, era: 1 } } as unknown as PlayerView;
  const f = goalForecast(view, goal, cols);
  expect(f.before).toBe(2);
  expect(f.turns).toBe(3);
  expect(f.arrival).toBe(13);
  const slow = { ...view, economy: { science_per_turn: { total: 50 } } } as unknown as PlayerView;
  expect(goalForecast(slow, goal, cols).turns).toBe(6);
  const none = { ...view, economy: { science_per_turn: { total: 0 } } } as unknown as PlayerView;
  expect(goalForecast(none, goal, cols).arrival).toBeNull();
});

it('queues a technology behind its missing prerequisites and E - 2 foundations, and names lock reasons', async () => {
  const { legalQueue, missingBefore, queueGap, queueThrough, removeFromQueue, techLockReason } = await import('./eraResearch');
  const priced = catalog.map((t) => ({ ...t, cost: { total: t.tech === 'Writing' ? 10 : t.tech === 'Masonry' ? 90 : 50, parts: [] } as never }));
  const r = { catalog: priced, known: ['Irrigation', 'BronzeWorking', 'Currency'] as TechId[] };
  // Feudalism (Medieval) needs Ancient foundation (Writing, Masonry) plus Classical prerequisites (Mathematics, CodeOfLaws).
  const before = missingBefore(r, [], 'Feudalism');
  expect(before.slice(0, 2)).toEqual(['Writing', 'Masonry']);
  expect(before.slice(2).sort()).toEqual(['CodeOfLaws', 'Mathematics']);
  // Classical Mathematics only needs Writing (Irrigation is already known), not Masonry!
  const q = queueThrough(r, [], 'Mathematics');
  expect(q).toEqual(['Writing', 'Mathematics']);
  expect(q.every((_, i) => queueGap(r, q, i) === null)).toBe(true);
  expect(queueGap(r, ['Mathematics', 'Writing'], 0)).toBe(0);
  // Taking out Writing drops Mathematics that depended on it; removing Mathematics keeps Writing.
  expect(removeFromQueue(r, q, 'Writing')).toEqual([]);
  expect(removeFromQueue(r, q, 'Mathematics')).toEqual(['Writing']);
  // legalQueue retains legal independent entries while dropping illegal dependents.
  expect(legalQueue(r, ['Writing', 'Engineering', 'Mathematics'])).toEqual(['Writing', 'Mathematics']);
  // Lock reasons name missing prerequisites and/or E - 2 foundation era.
  const eng = priced.find((t) => t.tech === 'Engineering')!;
  expect(techLockReason(r, eng)).toBe('Needs Masonry and Mathematics');
  const feud = priced.find((t) => t.tech === 'Feudalism')!;
  expect(techLockReason(r, feud)).toBe('Needs Code of Laws and Mathematics and every Ancient technology');
});
