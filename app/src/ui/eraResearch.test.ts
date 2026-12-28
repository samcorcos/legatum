import { describe, expect, it } from 'vitest';
import type { Breakdown, Order, OrderError, ResearchView, TechId, TechOption } from '../types';
import { arrivalText, queueSchedule, researchProgress, techTurns, treatiseNotice, treatisePause, treatiseTurns, unpaidTreatise, queueThrough, researchFirst, withOrderedTreatise } from './eraResearch';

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
  it('never lands sooner than the turn after the Treatise fills', () => {
    // 30 unpaid, 100 Science: the Treatise fills on turn 1, research resumes on turn 2.
    expect(queueSchedule(research(), ['Engineering'], 100, 5, 30)[0].turns).toBe(2);
    // 50 unpaid, 20 banked, 10 Science: the bank pays first, the Treatise fills on turn 3.
    expect(treatiseTurns(20, 50, 10)).toBe(3);
    expect(queueSchedule(research({ progress: 20 }), ['Engineering'], 10, 5, 50)[0].turns).toBe(9);
  });
  it('pays a large bank into the Treatise and returns the overpayment (30 unpaid, 500 banked, 10 Science)', () => {
    const r = research({ progress: 500 });
    expect(treatiseTurns(500, 30, 10)).toBe(1);
    const [first, second] = queueSchedule(r, ['Engineering', 'IronWorking'], 10, 5, 30);
    expect(first.turns).toBe(2);
    expect(first.arrivalTurn).toBe(7);
    expect(second.turns).toBe(3);
  });
  it('is unchanged with no Treatise', () => {
    const r = research({ progress: 10 });
    const q: TechId[] = ['Engineering', 'IronWorking', 'Philosophy'];
    expect(queueSchedule(r, q, 10, 20, null)).toEqual(queueSchedule(r, q, 10, 20));
    expect(queueSchedule(r, q, 10, 20, null).map((s) => s.turns)).toEqual([5, 12, 19]);
  });
  it('still pauses research for an active Treatise already paid in full, and banks its overpayment', () => {
    // Filled on a turn another Age scored: core keeps it open one more turn (objectives::finish_treatise).
    expect(treatiseTurns(0, -15, 10)).toBe(1);
    // Turn 1 still goes to the Treatise; 15 + 10 overpaid return to the bank, Engineering (60) lands on turn 5.
    expect(queueSchedule(research(), ['Engineering'], 10, 5, -15)[0].turns).toBe(5);
    const view = { me: 1, players: [{ id: 1, treatise: { price: 300, paid: 315 } }], turn: 40, research: research(), economy: { science_per_turn: { total: 10 } } };
    expect(unpaidTreatise(view)).toBe(-15);
    expect(techTurns(view, 'Engineering')).toBe(5);
    expect(treatiseNotice(view)).toBe('Your Treatise takes all Science this turn; research resumes on turn 41.');
  });
  it('leaves an unfunded queue slot without a date rather than a standalone estimate', () => {
    // 30 owed, 100 banked, no income: the bank fills the Treatise and funds the first 60-cost tech only.
    const [first, second] = queueSchedule(research({ progress: 100 }), ['Engineering', 'IronWorking'], 0, 5, 30);
    expect(first.turns).toBe(2);
    expect(second.turns).toBeNull();
    expect(second.arrivalTurn).toBeNull();
  });
  it('has no arrival without Science while paying', () => {
    expect(queueSchedule(research(), ['Engineering'], 0, 3, 100)[0].arrivalTurn).toBeNull();
  });
  it('reads the unpaid amount; one unqueued tech matches its queue forecast', () => {
    const players = [{ id: 0 }, { id: 1, treatise: { price: 748, paid: 300 } }];
    const view = { me: 1, players, turn: 100, research: research({ progress: 30 }), economy: { science_per_turn: { total: 41 } } };
    expect(unpaidTreatise(view)).toBe(448);
    expect(unpaidTreatise({ me: 0, players })).toBeNull();
    expect(techTurns(view, 'Engineering')).toBe(queueSchedule(view.research, ['Engineering'], 41, 100, 448)[0].turns);
    expect(techTurns(view, 'Engineering')).toBe(12);
    expect(techTurns({ ...view, me: 0 }, 'Engineering')).toBe(1);
    expect(researchProgress(view)).toBe(0);
    expect(researchProgress({ ...view, me: 0 })).toBe(30);
  });
  it('names the Treatise and the turn research resumes', () => {
    const players = [{ id: 1, treatise: { price: 748, paid: 300 } }];
    const view = { me: 1, players, turn: 100, research: research({ progress: 30 }), economy: { science_per_turn: { total: 41 } } };
    expect(treatiseNotice(view)).toBe('Your Treatise takes all Science for 11 more turns; research resumes on turn 111.');
    expect(treatiseNotice(view, true)).toBe('The Treatise takes all Science for 11 more turns; research resumes on turn 111.');
    expect(treatiseNotice({ ...view, research: research({ progress: 500 }) })).toBe('Your Treatise takes all Science this turn; research resumes on turn 101.');
    expect(treatiseNotice({ ...view, economy: { science_per_turn: { total: 0 } } })).toBe('Your Treatise takes all Science; research waits until it is paid.');
    expect(treatiseNotice({ ...view, players: [{ id: 1 }] })).toBeNull();
  });
  it('gives the research chip the same pause the notice names', () => {
    const players = [{ id: 1, treatise: { price: 748, paid: 300 } }];
    const view = { me: 1, players, turn: 100, research: research({ progress: 30 }), economy: { science_per_turn: { total: 41 } } };
    expect(treatisePause(view)).toEqual({ turns: 11, resumes: 111 });
    expect(treatisePause({ ...view, economy: { science_per_turn: { total: 0 } } })).toEqual({ turns: null, resumes: null });
    expect(treatisePause({ ...view, players: [{ id: 1 }] })).toBeNull();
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

describe('a Treatise ordered this turn', () => {
  // Turn 29: 2 Science stored, +11 a turn, the 130-Science Classical Treatise ordered but not yet resolved.
  const pay: Order = { type: 'Action', action: { action: 'PayAgeCard', era: 1 } };
  const eras = [{ era: 1, objectives: [{ price: { price: 'Science' as const, amount: 130 } }] }];
  const base = { me: 1, players: [{ id: 0 }, { id: 1 }], eras, turn: 29, research: research({ progress: 2 }), economy: { science_per_turn: { total: 11 } } };

  it('takes the bank and pauses research until the price is paid', () => {
    const v = withOrderedTreatise(base, [pay]);
    expect(unpaidTreatise(v)).toBe(128);
    expect(researchProgress(v)).toBe(0);
    // The bank (2) and this turn's 11 pay it first: 13 / 130 at turn 30, as the engine resolves it.
    expect(treatiseNotice(v)).toBe('Your Treatise takes all Science for 12 more turns; research resumes on turn 41.');
    expect(techTurns(v, 'CodeOfLaws')).toBe(Math.ceil((128 + 70) / 11)); // 18, not the 7 the bare view shows
    expect(techTurns(base, 'CodeOfLaws')).toBe(7);
  });
  it('the tree, the top bar and the queue read the same date', () => {
    const v = withOrderedTreatise(base, [pay]);
    const queue = queueSchedule(v.research, ['CodeOfLaws', 'Engineering'], 11, 29, unpaidTreatise(v));
    expect(queue[0].turns).toBe(techTurns(v, 'CodeOfLaws'));
    expect(queue[0].arrivalTurn).toBe(29 + 18);
  });
  it('does not pause research when the bank already covers the price', () => {
    const v = withOrderedTreatise({ ...base, research: research({ progress: 150 }) }, [pay]);
    expect(unpaidTreatise(v)).toBeNull();
    expect(treatiseNotice(v)).toBeNull();
    expect(researchProgress(v)).toBe(20);
    expect(techTurns(v, 'CodeOfLaws')).toBe(5); // (70 - 20) / 11
  });
  it('ignores a refused order, and cancelling the order restores the old date', () => {
    const refused: OrderError[] = [{ index: 0, message: 'You are already paying a Treatise' }];
    expect(withOrderedTreatise(base, [pay], refused)).toBe(base);
    expect(withOrderedTreatise(base, [])).toBe(base);
    expect(techTurns(withOrderedTreatise(base, []), 'CodeOfLaws')).toBe(7);
  });
  it('ignores a payment for a card with another price, and one already being paid', () => {
    const gold = [{ era: 1, objectives: [{ price: { price: 'Gold' as const, amount: 130 } }] }];
    expect(withOrderedTreatise({ ...base, eras: gold }, [pay])).toEqual({ ...base, eras: gold });
    const paying = { ...base, players: [{ id: 1, treatise: { price: 130, paid: 50 } }] };
    expect(withOrderedTreatise(paying, [pay])).toBe(paying);
  });
});

describe('arrivalText (#2133)', () => {
  it('names the turn, and never a turn after the last one', () => {
    expect(arrivalText(12, 500)).toBe('done turn 12');
    expect(arrivalText(500, 500, { capital: true })).toBe('Done turn 500');
    expect(arrivalText(607, 500)).toBe('after the game ends');
    expect(arrivalText(607, 500, { capital: true })).toBe('After the game ends');
  });
  it('keeps the date on one line where the column is narrow', () => {
    expect(arrivalText(230, 500, { tight: true })).toBe('done\u00a0turn\u00a0230');
  });
});
