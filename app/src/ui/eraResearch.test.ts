import { describe, expect, it } from 'vitest';
import type { Breakdown, ResearchView, TechId, TechOption } from '../types';
import { afterTreatise, queueSchedule, unpaidTreatise, queueThrough, researchFirst } from './eraResearch';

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

describe('queue forecast during a Treatise', () => {
  it('adds the unpaid price to the first tech (448 unpaid, 41 Science)', () => {
    const r = research();
    const [first, second] = queueSchedule(r, ['Engineering', 'IronWorking'], 41, 100, 448);
    expect(first.turns).toBe(Math.ceil((448 + 60) / 41)); // 13
    expect(first.turns!).toBeGreaterThan(Math.ceil(448 / 41)); // later than the pause's last turn (11)
    expect(first.arrivalTurn).toBe(113);
    expect(second.turns).toBe(Math.ceil((448 + 125) / 41));
  });
  it('never lands sooner than one turn after the Treatise fills', () => {
    const r = research({ progress: 500 });
    expect(queueSchedule(r, ['Engineering'], 10, 5, 30)[0].turns).toBe(4);
  });
  it('is unchanged with no Treatise', () => {
    const r = research({ progress: 10 });
    const q: TechId[] = ['Engineering', 'IronWorking', 'Philosophy'];
    expect(queueSchedule(r, q, 10, 20, 0)).toEqual(queueSchedule(r, q, 10, 20));
    expect(queueSchedule(r, q, 10, 20, 0).map((s) => s.turns)).toEqual([5, 12, 19]);
  });
  it('has no arrival without Science while paying', () => {
    expect(queueSchedule(research(), ['Engineering'], 0, 3, 100)[0].arrivalTurn).toBeNull();
  });
  it('reads the unpaid amount and pushes back core turns', () => {
    const view = { me: 1, players: [{ id: 0 }, { id: 1, treatise: { price: 748, paid: 300 } }] };
    expect(unpaidTreatise(view)).toBe(448);
    expect(unpaidTreatise({ me: 0, players: view.players })).toBe(0);
    expect(afterTreatise(5, 448, 41)).toBe(16);
    expect(afterTreatise(5, 0, 41)).toBe(5);
    expect(afterTreatise(null, 448, 41)).toBeNull();
  });
});

describe('queue edits', () => {
  it('research-now puts a tech first and keeps the rest', () => {
    expect(researchFirst(['Engineering', 'IronWorking'], 'IronWorking')).toEqual(['IronWorking', 'Engineering']);
    expect(researchFirst(['Engineering'], 'Philosophy')).toEqual(['Philosophy', 'Engineering']);
  });

  it('a click on a technology several eras ahead queues its whole path, foundations included, in a legal order', () => {
    const r = research({ known: ['Irrigation'], era: 0 });
    const path = queueThrough(r, [], 'Machinery');
    expect(path.at(-1)).toBe('Machinery');
    expect(path).toContain('BronzeWorking');
    expect(path.indexOf('BronzeWorking')).toBeLessThan(path.indexOf('Machinery'));
  });

});
