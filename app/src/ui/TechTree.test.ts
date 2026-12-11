import { expect, it } from 'vitest';
import { RULES, TECHS } from '../data';
import type { PlayerView, TechId, TechOption } from '../types';
import { goalForecast } from './TechTree';
import { techTreeLayout } from './techTreeLayout';

const eraOf = (t: TechId): number => (RULES.techs as unknown as Record<TechId, { era: number }>)[t].era;
const catalog: TechOption[] = TECHS.map((tech) => ({ tech, era: eraOf(tech), cost: { total: 100, parts: [] } as never, turns: 1, researchable: false, known_by: 0 }));

it('lays out every technology once, five or six to an era, with the spear line on top', () => {
  const cols = techTreeLayout(catalog).bands.map((b) => b.techs);
  expect(cols[1][0]).toBe('Mathematics');
  expect(cols[2][0]).toBe('Feudalism');
  expect(cols.flat().sort()).toEqual([...TECHS].sort());
  expect(cols.every((c) => c.length === 5 || c.length === 6)).toBe(true);
});

it('keeps the sixth technology beside its parent for a people that skips one of the other five', () => {
  // The Aztecs skip Horsemanship: Engineering must still sit in the second column on Mathematics's row.
  const layout = techTreeLayout(catalog.filter((t) => t.tech !== 'Horsemanship').map((t) => t.tech === 'Engineering' ? { ...t, prerequisites: ['Mathematics'] } as TechOption : t));
  const at = (t: TechId) => layout.positions.get(t)!;
  expect(at('Engineering').column).toBe(at('Mathematics').column + 1);
  expect(at('Engineering').y).toBe(at('Mathematics').y);
  expect(at('Philosophy').y).toBeGreaterThan(at('CodeOfLaws').y);
});

it('forecasts a goal from its missing prerequisites and older foundations, at one a turn at least', () => {
  const cols = techTreeLayout(catalog).bands.map((b) => b.techs);
  // Feudalism (Medieval, era 2) requires CodeOfLaws + Mathematics (Classical), Iron Working (Mathematics
  // needs it) plus every Ancient tech (already known here).
  const goal = cols[2][0];
  const view = { me: 0, players: [], turn: 10, economy: { science_per_turn: { total: 1000 } }, research: { known: cols[0], catalog, progress: 0, era: 1 } } as unknown as PlayerView;
  const f = goalForecast(view, goal);
  expect(f.before).toBe(3);
  expect(f.turns).toBe(4);
  expect(f.arrival).toBe(14);
  const slow = { ...view, economy: { science_per_turn: { total: 50 } } } as unknown as PlayerView;
  expect(goalForecast(slow, goal).turns).toBe(8);
  const none = { ...view, economy: { science_per_turn: { total: 0 } } } as unknown as PlayerView;
  expect(goalForecast(none, goal).arrival).toBeNull();
});

it('places Ancient Sailing in a second Ancient column so Ancient never grows a sixth row', () => {
  const layout = techTreeLayout(catalog);
  const ancient = layout.bands[0];
  expect(ancient.techs).toContain('Sailing');
  expect(ancient.techs).toHaveLength(6);
  const at = (t: TechId) => layout.positions.get(t)!;
  expect(at('Sailing').column).toBe(1);
  // Every Ancient card must stay within the 5-row vertical band.
  const ys = new Set(ancient.techs.map((t) => at(t).y));
  expect(ys.size).toBeLessThanOrEqual(5);
});

it('queues a technology behind its missing prerequisites and E - 2 foundations', async () => {
  const { legalQueue, missingBefore, queueThrough, removeFromQueue } = await import('./eraResearch');
  const priced = catalog.map((t) => ({ ...t, cost: { total: t.tech === 'Writing' ? 10 : t.tech === 'Masonry' ? 90 : 50, parts: [] } as never }));
  const r = { catalog: priced, known: ['Irrigation', 'BronzeWorking', 'Sailing', 'Currency'] as TechId[] };
  // Feudalism (Medieval) needs Ancient foundation (Writing, Masonry) plus Classical prerequisites (Mathematics,
  // CodeOfLaws) and Iron Working, which Mathematics needs.
  const before = missingBefore(r, [], 'Feudalism');
  expect(before.slice(0, 2)).toEqual(['Writing', 'Masonry']);
  expect(before.slice(2).sort()).toEqual(['CodeOfLaws', 'IronWorking', 'Mathematics']);
  // Classical Mathematics only needs Writing and Iron Working (Irrigation is already known), not Masonry!
  const q = queueThrough(r, [], 'Mathematics');
  expect(q).toEqual(['Writing', 'IronWorking', 'Mathematics']);
  expect(legalQueue(r, q)).toEqual(q);
  expect(legalQueue(r, ['Mathematics', 'Writing'])).toEqual(['Writing']);
  // Taking out Writing drops Mathematics that depended on it; removing Mathematics keeps the rest.
  expect(removeFromQueue(r, q, 'Writing')).toEqual(['IronWorking']);
  expect(removeFromQueue(r, q, 'Mathematics')).toEqual(['Writing', 'IronWorking']);
  // legalQueue retains legal independent entries while dropping illegal dependents.
  expect(legalQueue(r, ['Writing', 'IronWorking', 'Engineering', 'Mathematics'])).toEqual(['Writing', 'IronWorking', 'Mathematics']);
});
