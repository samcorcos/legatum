import { describe, expect, it } from 'vitest';
import type { Breakdown, ResearchView, TechId, TechOption } from '../../../types';
import { queueSchedule, queueThrough } from '../../../ui/eraResearch';
import { arrivalIfStarted, dockLines, eraSections, queueLast, queuedWords, repairQueue, researchNow } from './researchCards';

const breakdown = (total: number): Breakdown => ({ parts: [['Listed cost', total]], total });
const option = (tech: TechId, era: number, total: number, extra: Partial<TechOption> = {}): TechOption => ({
  tech, era, researchable: false, turns: null, known_by: 0, cost: breakdown(total), prerequisites: [], ...extra,
});

/** Ancient known, Classical current (Mathematics known), Medieval waiting on Classical. */
function research(overrides: Partial<ResearchView> = {}): ResearchView {
  const catalog: TechOption[] = [
    option('Irrigation', 0, 20), option('BronzeWorking', 0, 25),
    option('Mathematics', 1, 55),
    option('Engineering', 1, 60, { researchable: true }),
    option('IronWorking', 1, 65, { researchable: true }),
    option('Feudalism', 2, 110, { prerequisites: ['Engineering'], missing_prerequisites: ['Engineering'], missing_foundations: [] }),
    option('Machinery', 3, 115, { prerequisites: ['Feudalism'], missing_prerequisites: ['Feudalism'], missing_foundations: ['Engineering', 'IronWorking'] }),
  ];
  return {
    era: 1, era_name: 'Classical', era_total: 3, era_known: 1, era_firsts: [], schedule: [], current: null, queue: [],
    progress: 0, cost: null, turns_left: null, known: ['Irrigation', 'BronzeWorking', 'Mathematics'], available: [], catalog, unlocks: [], ...overrides,
  };
}

describe('Research page cards', () => {
  it('groups the catalog by era with each card’s state, queue place and arrival', () => {
    const r = research();
    const queue: TechId[] = ['IronWorking', 'Engineering'];
    const sections = eraSections(r, queue, queueSchedule(r, queue, 10, 50));
    expect(sections.map((s) => [s.title, s.known, s.total])).toEqual([['I · Ancient', 2, 2], ['II · Classical', 1, 3], ['III · Medieval', 0, 1], ['IV · Renaissance', 0, 1]]);
    const classical = sections[1]!.cards;
    expect(classical.map((c) => [c.tech, c.state, c.order, c.arrival])).toEqual([
      ['Mathematics', 'known', null, null], ['Engineering', 'queued', 2, 63], ['IronWorking', 'researching', 1, 57],
    ]);
    expect(sections[2]!.cards[0]).toMatchObject({ state: 'locked', needs: ['Engineering'] });
    expect(sections[3]!.cards[0]).toMatchObject({ state: 'locked', needs: ['Feudalism'], older: ['Engineering', 'IronWorking'] });
  });

  it('leaves out the technologies this people skips', () => {
    const sections = eraSections(research({ skipped: ['Machinery'] }), [], []);
    expect(sections.flatMap((s) => s.cards.map((c) => c.tech))).not.toContain('Machinery');
  });

  it('Research puts the technology and its route first and keeps the rest of the queue behind it', () => {
    const r = research();
    expect(researchNow(r, ['IronWorking'], 'Engineering')).toEqual(['Engineering', 'IronWorking']);
    expect(researchNow(r, ['IronWorking'], 'Feudalism')).toEqual(['Engineering', 'Feudalism', 'IronWorking']);
    // Already queued on the way: it moves up with the route rather than being queued twice.
    expect(researchNow(r, ['IronWorking', 'Engineering'], 'Feudalism')).toEqual(['Engineering', 'Feudalism', 'IronWorking']);
  });

  it('+ Queue adds the technology at the end with what it still needs', () => {
    const r = research();
    expect(queueLast(r, ['IronWorking'], 'Machinery')).toEqual(['IronWorking', 'Engineering', 'Feudalism', 'Machinery']);
  });

  it('the far forecast counts the same route its date covers, queued technologies on it included', () => {
    // The UI review of PR 2091 caught "turn 452, counting the 12 it needs" over a date that covered 16.
    const r = research({ queue: ['IronWorking'] });
    const far = arrivalIfStarted(r, 'Machinery', 10, 50, null);
    expect(far.needs).toBe(queueThrough(r, [], 'Machinery').length - 1);
    expect(queueThrough(r, [], 'Machinery')).toContain('IronWorking');
    expect(arrivalIfStarted(r, 'Engineering', 10, 50, null).needs).toBe(0);
  });

  it('the dock names the queue in order with its last arrival, and one line when it is empty', () => {
    const r = research();
    const queue: TechId[] = ['IronWorking', 'Engineering'];
    expect(dockLines(queue, queueSchedule(r, queue, 10, 50))).toEqual({ head: '2 queued · until turn 63', names: 'Iron Working, Engineering' });
    expect(dockLines([], [])).toEqual({ head: 'Nothing queued', names: '' });
    expect(dockLines([], [], true)).toEqual({ head: 'Every technology is known', names: '' });
    expect([1, 2, 3].map(queuedWords)).toEqual(['Researching now', 'Queued second', 'Queued third']);
  });

  it('sends a queue the engine takes: a legal one unchanged, an outgrown one with what it needs moved in front', () => {
    const r = research();
    expect(repairQueue(r, ['IronWorking', 'Engineering', 'Feudalism'])).toEqual(['IronWorking', 'Engineering', 'Feudalism']);
    expect(repairQueue(r, ['Feudalism', 'IronWorking', 'Engineering'])).toEqual(['Engineering', 'Feudalism', 'IronWorking']);
  });
});
