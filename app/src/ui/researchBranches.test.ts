import { expect, it } from 'vitest';
import type { TechId, TechOption } from '../types';
import { queueThrough, legalQueue, removeFromQueue } from './eraResearch';
const t = (tech: TechId, era: number, prerequisites: TechId[] = [], missing_foundations: TechId[] = []): TechOption => ({ tech, era, prerequisites, missing_foundations, known_by: 0, cost: { total: 10, parts: [] }, turns: 1, researchable: prerequisites.length === 0 });
const roots: TechId[] = ['Irrigation', 'BronzeWorking', 'Masonry', 'Currency', 'Writing'];
const ancient: TechId[] = [...roots, 'Sailing'];
const catalog = [
  ...roots.map(id => t(id, 0)), t('Sailing', 0, ['Irrigation']),
  t('IronWorking', 1, ['BronzeWorking']), t('Mathematics', 1, ['Writing', 'IronWorking']),
  t('Philosophy', 1, ['Writing']), t('Engineering', 1, ['Masonry', 'Mathematics']),
  t('Education', 2, ['Philosophy', 'Mathematics'], ancient),
];
const r = { catalog, known: [] as TechId[] };
it('can rush a Classical path without queueing every Ancient technology', () => {
  expect(queueThrough(r, [], 'Philosophy')).toEqual(['Writing', 'Philosophy']);
});
it('uses core-exported foundations before Medieval, without filling all Classical technologies', () => {
  const q = queueThrough(r, [], 'Education');
  expect(q).toEqual([...ancient, 'IronWorking', 'Mathematics', 'Philosophy', 'Education']);
  expect(q).not.toContain('Engineering');
  expect(legalQueue(r, q)).toEqual(q);
  expect(legalQueue(r, ['Writing', 'Philosophy', 'BronzeWorking', 'IronWorking', 'Mathematics', 'Education'])).not.toContain('Education');
});
it('preserves unsent queue edits and never reintroduces an unrelated removed saved-prefix item', () => {
  const initial = queueThrough(r, ['Currency'], 'Philosophy');
  const edited = removeFromQueue(r, initial, 'Currency');
  expect(queueThrough(r, edited, 'Mathematics')).toEqual(['Writing', 'Philosophy', 'BronzeWorking', 'IronWorking', 'Mathematics']);
});
it('removes dependent nodes while retaining later independent choices', () => {
  expect(removeFromQueue(r, ['Writing', 'Philosophy', 'Currency'], 'Writing')).toEqual(['Currency']);
  expect(legalQueue(r, ['Philosophy', 'Currency', 'Writing'])).toEqual(['Currency', 'Writing']);
});
it('faction-skipped technologies are fulfilled and never queued again', () => {
  const q = queueThrough({ ...r, known: ['BronzeWorking'] }, [], 'Education');
  expect(q).not.toContain('BronzeWorking');
  expect(q.at(-1)).toBe('Education');
  expect(new Set(q).size).toBe(q.length);
});
it('keeps a legal pending reorder and makes repeated appends idempotent', () => {
  const reordered: TechId[] = ['Currency', 'Writing'];
  const q = queueThrough(r, reordered, 'Philosophy');
  expect(q).toEqual(['Currency', 'Writing', 'Philosophy']);
  expect(queueThrough(r, q, 'Philosophy')).toEqual(q);
});
it('explicitly re-adds a removed prerequisite only when the new requested target needs it', async () => {
  const { missingBefore } = await import('./eraResearch');
  const pending = removeFromQueue(r, ['Writing', 'Philosophy', 'Currency'], 'Writing');
  expect(pending).toEqual(['Currency']);
  expect(missingBefore(r, pending, 'Philosophy')).toEqual(['Writing']);
  expect(queueThrough(r, pending, 'Philosophy')).toEqual(['Currency', 'Writing', 'Philosophy']);
});
