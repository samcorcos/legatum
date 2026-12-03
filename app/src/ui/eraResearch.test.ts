import { describe, expect, it } from 'vitest';
import type { Breakdown, ResearchView, TechId, TechOption } from '../types';
import { queueFirst, queueSchedule, requiresEra, researchFirst, tooFarBlockers, tooFarReason } from './eraResearch';

const breakdown = (parts: [string, number][]): Breakdown => ({ parts, total: parts.reduce((n, [, v]) => n + v, 0) });
const option = (tech: TechId, era: number, total: number, extra: Partial<TechOption> = {}): TechOption => ({
  tech, era, researchable: false, turns: null, known_by: 0, cost: breakdown([['Listed cost', total]]),
  ...extra,
});

/** Ancient fully known, Classical current with two known, Medieval locked. */
function research(overrides: Partial<ResearchView> = {}): ResearchView {
  const catalog: TechOption[] = [
    option('Irrigation', 0, 20), option('BronzeWorking', 0, 25),
    option('Mathematics', 1, 55, { researchable: false }),
    option('Engineering', 1, 60, { researchable: true }),
    option('IronWorking', 1, 65, { researchable: true }),
    option('CodeOfLaws', 1, 70, { researchable: true }),
    option('Philosophy', 1, 75, { researchable: true }),
    option('Feudalism', 2, 110), option('Machinery', 2, 115),
  ];
  return {
    era: 1, era_name: 'Classical', era_total: 5, era_known: 1, era_firsts: [[1, 3]], schedule: [], current: null, queue: [],
    progress: 0, cost: null, turns_left: null, known: ['Irrigation', 'BronzeWorking', 'Mathematics'], available: [], catalog, unlocks: [], ...overrides,
  };
}

describe('eras', () => {
  it('words a locked tech by the era it waits on', () => {
    const view = { research: research() };
    expect(requiresEra(view, 'Feudalism')).toBe(' (Medieval era)');
    expect(requiresEra(view, 'Engineering')).toBe('');
  });
});

describe('queue forecast', () => {
  it('sums costs against stored Science and income, in queue order', () => {
    const r = research({ progress: 10 });
    const slots = queueSchedule(r, ['Engineering', 'IronWorking', 'Philosophy'], 10, 20);
    expect(slots.map((s) => [s.tech, s.cost, s.turns, s.arrivalTurn])).toEqual([
      ['Engineering', 60, 5, 25],   // (60-10)/10
      ['IronWorking', 65, 12, 32],  // (125-10)/10 = 11.5 -> 12
      ['Philosophy', 75, 19, 39],   // (200-10)/10
    ]);
  });
  it('follows a reorder: the same techs in another order arrive at other turns', () => {
    const r = research();
    const ab = queueSchedule(r, ['Engineering', 'Philosophy'], 10, 1);
    const ba = queueSchedule(r, ['Philosophy', 'Engineering'], 10, 1);
    expect(ab.map((s) => s.arrivalTurn)).toEqual([7, 15]);
    expect(ba.map((s) => s.arrivalTurn)).toEqual([9, 15]);
  });
  it('keeps arrivals strictly increasing (one tech per turn)', () => {
    const r = research({ progress: 500 });
    expect(queueSchedule(r, ['Engineering', 'IronWorking', 'CodeOfLaws'], 10, 5).map((s) => s.arrivalTurn)).toEqual([6, 7, 8]);
  });
  it('has no arrival without Science income', () => {
    const slots = queueSchedule(research(), ['Engineering', 'IronWorking'], 0, 3);
    expect(slots.map((s) => s.arrivalTurn)).toEqual([null, null]);
  });
});

describe('queue edits', () => {
  it('research-now puts a tech first and keeps the rest', () => {
    expect(researchFirst(['Engineering', 'IronWorking'], 'IronWorking')).toEqual(['IronWorking', 'Engineering']);
    expect(researchFirst(['Engineering'], 'Philosophy')).toEqual(['Philosophy', 'Engineering']);
  });

  it('plans one era ahead, never two: a click past that is refused with the technologies left', () => {
    const r = research({ known: ['Irrigation'], era: 0 });
    expect(tooFarBlockers(r, [], 'Engineering')).toEqual([]);
    expect(tooFarBlockers(r, [], 'Machinery')).toEqual(['BronzeWorking']);
    expect(tooFarReason(r, [], 'Machinery')).toBe('Too far ahead. Medieval technologies need every Ancient technology first: Bronze Working is left.');
    // Queued counts: once the era is planned, the click goes through.
    expect(tooFarReason(r, ['BronzeWorking'], 'Machinery')).toBeNull();
  });

  it('Shift+click moves a technology and its missing prerequisites to the front', () => {
    const r = research({ known: [], catalog: [
      option('Writing', 0, 20, { prerequisites: [] }), option('Masonry', 0, 20, { prerequisites: [] }), option('Irrigation', 0, 20, { prerequisites: [] }),
      option('Mathematics', 1, 50, { prerequisites: ['Writing'] }), option('Engineering', 1, 60, { prerequisites: ['Mathematics', 'Masonry'] }),
    ] });
    expect(queueFirst(r, ['Masonry', 'Irrigation'], 'Irrigation')).toEqual(['Irrigation', 'Masonry']);
    expect(queueFirst(r, ['Irrigation', 'Masonry'], 'Engineering')).toEqual(['Masonry', 'Writing', 'Mathematics', 'Engineering', 'Irrigation']);
    // A path that already leads the queue in the player's order stays exactly as it is.
    const led = ['Masonry', 'Writing', 'Mathematics', 'Engineering', 'Irrigation'] as const;
    expect(queueFirst(r, [...led], 'Engineering')).toEqual([...led]);
  });
});
