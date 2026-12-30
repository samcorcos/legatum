import { describe, expect, it } from 'vitest';
import { contextFromViews, formatEvent, type ReportLine } from '../../format';
import { pendingOfferReason } from '../../offerStatus';
import type { PendingDecision } from '../../turnFlow';
import type { Event, PlayerView } from '../../types';
import { nextDecision, nextStep, queueOrder, topDecision } from '../../turnFlow';
import { decisionRows, newPlace, reportSections, short, where } from './turnRows';

const view = {
  me: 1, team: 1, turn: 12,
  players: [{ id: 1, faction: 'Switzerland', team: 1 }, { id: 2, faction: 'Sparta', team: 2 }],
  cities: [{ id: 10, name: 'Bern', owner: 1, pos: { q: 0, r: 0 }, detail: { idle_production_waste: 12 } }],
  units: [{ id: 5, kind: 'Scout', owner: 1, pos: { q: 2, r: 0 } }, { id: 6, kind: 'Spearman', owner: 1, pos: { q: 0, r: 0 } }],
  aircraft: [],
  economy: { bankruptcy: null },
  diplomacy: { proposals: [{ id: 3, kind: 'OpenBorders', from: 2, to: 1, respond_by: 14 }], calls: [] },
  standings: [{ team: 1, members: [1] }, { team: 2, members: [2] }],
} as unknown as PlayerView;

describe('This turn rows', () => {
  it('names a place by its nearest city, "In" when on it', () => {
    expect(where(view, { q: 0, r: 0 })).toBe('In Bern');
    expect(where(view, { q: 2, r: 0 })).toMatch(/^2 tiles \w+ of Bern$/);
    expect(where(view, null)).toBeNull();
  });

  it('turns each decision into a few words, a picture and where', () => {
    const decisions = [
      { kind: 'siege', id: 10, label: '' },
      { kind: 'unit', id: 5, label: 'Scout #5' },
      { kind: 'unit', id: 6, label: 'Spearman #6', issue: 'Blocked', fix: 'Pick another tile' },
      { kind: 'city', id: 10, label: 'Choose what Bern builds' },
      { kind: 'research', label: 'Choose research' },
      { kind: 'city', id: 10, label: "Bern can't start its Castle: choose another build" },
      { kind: 'diplomacy', id: 3, team: 2, label: '' },
    ] as PendingDecision[];
    const alarms = [{ cityId: 10, forecast: { short: 'falls in about 4 turns' } }] as never;
    const rows = decisionRows(view, decisions, alarms);
    expect(rows[0]).toMatchObject({ alarm: true, subject: 'Bern', rest: 'is under attack', sub: 'Falls in about 4 turns' });
    expect(rows[1]).toMatchObject({ subject: 'Scout', rest: 'needs orders', unit: { kind: 'Scout' } });
    expect(rows[1].sub).toMatch(/of Bern$/);
    expect(rows[2]).toMatchObject({ alarm: true, rest: 'order failed', sub: 'Pick another tile' });
    expect(rows[3]).toMatchObject({ subject: 'Bern', rest: 'has nothing to build', sub: '12 Production wasted next turn' });
    expect(rows[4]).toMatchObject({ subject: 'Research', rest: 'needs a choice' });
    expect(rows[5]).toMatchObject({ subject: 'Bern', rest: "can't start its Castle", sub: 'Choose another build' });
    expect(rows[6]).toMatchObject({ rest: 'offers Open Borders', sub: 'Answer by turn 14' });
    // A city whose loss ends an empire says so before End turn anyway.
    const stake = [{ cityId: 10, forecast: { short: 'could fall next turn' }, stake: 'Lose this city and your empire falls.' }] as never;
    expect(decisionRows(view, decisions, stake)[0].sub).toBe('Could fall next turn. Lose this city and your empire falls.');
    // Every row is short: the subject and the rest make at most six words.
    for (const r of rows) expect(`${r.subject} ${r.rest ?? ''}`.trim().split(/\s+/).length).toBeLessThanOrEqual(6);
  });

  it('says "the" before a people, in an offer and a call to arms (#2883)', () => {
    const peoples = {
      ...view,
      players: [...view.players.slice(0, 1), { id: 2, faction: 'Celts', team: 2 }, { id: 3, faction: 'Mongols', team: 3 }],
      standings: [...view.standings, { team: 3, members: [3] }],
      diplomacy: { ...view.diplomacy, met: [2, 3], relations: [], calls: [{ id: 4, ally: 2, target: 3, team: 1, respond_by: 14 }] },
    } as unknown as PlayerView;
    const rows = decisionRows(peoples, [
      { kind: 'diplomacy', id: 3, team: 2, label: '' }, { kind: 'diplomacy', id: 4, team: 2, label: '' },
    ] as PendingDecision[], []);
    expect(rows[0]).toMatchObject({ subject: 'The Celts', rest: 'offer Open Borders' });
    expect(rows[1]).toMatchObject({ subject: 'The Celts', rest: 'call you to war', sub: 'Against the Mongols · answer by turn 14' });
    // Their open offer is no bar to one of yours: it would replace theirs.
    expect(pendingOfferReason(peoples, 2)).toBeNull();
  });

  it('gives a unit that can be promoted and needs orders one row, which opens the promotion', () => {
    const decisions = [
      { kind: 'unit', id: 5, label: 'Scout #5' },
      { kind: 'research', label: 'Choose research' },
      { kind: 'promotion', id: 5, label: 'Promote Scout' },
    ] as PendingDecision[];
    const rows = decisionRows(view, decisions, []);
    expect(rows).toHaveLength(2);
    expect(rows[1]).toMatchObject({ subject: 'Scout', rest: 'can be promoted', decision: 2 });
    expect(rows[1].sub).toMatch(/^Needs orders · \d tiles? \w+ of Bern$/);
    expect(rows[0].decision).toBe(1);
  });

  it('names as Next the decision the tap opens, and lists it first, even when the lowest id is not the first in the sweep', () => {
    // Unit 5 stands east of unit 6: the sweep starts in the west, so Next is unit 6, not the first in id order.
    const decisions = [
      { kind: 'unit', id: 5, label: 'Scout #5' },
      { kind: 'unit', id: 6, label: 'Spearman #6' },
    ] as PendingDecision[];
    const { next, wrap } = nextStep(decisions, null, view);
    // What the store opens for the same press (store.ts nextDecision: first ? topDecision : nextDecision).
    const opens = wrap ? topDecision(decisions, null, view) : nextDecision(decisions, null, view);
    expect(next).toBe(opens);
    expect(next).toMatchObject({ id: 6 });
    expect(queueOrder(decisions, view)[0]).toBe(next);
  });

  it('drops a tail that only says "Needs orders.", and keeps any other', () => {
    const line = (tail: string): ReportLine => ({ category: 'orders', tone: 'neutral', weight: 2, details: [], at: { q: 0, r: 0 }, players: [1],
      text: `Your Scout stopped auto-explore: an enemy unit is close enough to attack it. ${tail}` });
    expect(short(line('Needs orders.')).details).toEqual([]);
    expect(short(line('Move it away first.')).details).toEqual(['Move it away first.']);
  });

  it('leaves out a place the sentence already names', () => {
    expect(newPlace('Lucerne completed Granary', 'In Lucerne')).toBeNull();
    expect(newPlace('Solothurn gave up a tile 2 tiles SE of Solothurn', '2 tiles SE of Solothurn')).toBeNull();
    expect(newPlace('Your Scout found a camp', '3 tiles W of Bern')).toBe('3 tiles W of Bern');
    expect(newPlace('anything', null)).toBeNull();
  });

  it('groups the report into War, Empire and World, worst news first, movement left out', () => {
    const line = (category: ReportLine['category'], tone: ReportLine['tone'], weight: 0 | 1 | 2, text: string = category): ReportLine =>
      ({ category, tone, weight, text, details: [], at: { q: 0, r: 0 }, players: [1] });
    const sections = reportSections(view, [line('discoveries', 'good', 1), line('combat', 'good', 1, 'won'), line('combat', 'bad', 1, 'lost'),
      line('cities', 'good', 0), line('movement', 'neutral', 0)]);
    expect(sections.map((s) => s.section)).toEqual(['War', 'Empire', 'World']);
    expect(sections[0].rows.map((r) => r.line.text)).toEqual(['lost', 'won']);
    expect(sections[0].rows[0].where).toBe('In Bern');
    expect(sections.flatMap((s) => s.rows).some((r) => r.line.category === 'movement')).toBe(false);
  });

  it("files a unit's chosen specialization under Empire, never War", () => {
    const line = formatEvent({ type: 'UnitSpecialized', unit: 7, owner: 1, unit_kind: 'Spearman', perk: 'Shock', at: { q: 0, r: 0 } } as Event, contextFromViews(view, view));
    expect(line.text).toContain('specialized in Shock');
    expect(reportSections(view, [line]).map((s) => s.section)).toEqual(['Empire']);
  });

  it('keeps a long line to its first sentence, the rest under it', () => {
    const l = { category: 'economy', tone: 'bad', weight: 1, details: ['x'], at: null, players: [1],
      text: 'Short of Niter: 2 buildings or units are idle. Idle: Bank in Biel, Bank in Thun. You have no Niter and need 2.' } as ReportLine;
    expect(short(l).text).toBe('Short of Niter: 2 buildings or units are idle.');
    expect(short(l).details).toEqual(['Idle: Bank in Biel, Bank in Thun. You have no Niter and need 2.', 'x']);
    expect(short({ ...l, hp: [{ text: '-35', tone: 'good' }] } as never).text).toBe(l.text);
  });
});
