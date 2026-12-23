import { describe, expect, it } from 'vitest';
import { upkeepNote, type TradeRow } from '../../../quickTrade';
import type { TreatyKind } from '../../../types';
import type { VpEmpire, VpModel, VpRow } from '../../../vpModel';
import { ledgerEmpires, priceTag, quickDealSections, raceItems, rankWord } from './raceRows';

const empire = (id: number, over: Partial<VpEmpire> = {}): VpEmpire => ({ id, team: id, name: `E${id}`, faction: 'Rome', unmet: false, isMe: false, isMine: false, ...over } as VpEmpire);
const row = (team: number, vp: number, rank: number, over: Partial<VpRow> = {}, e: Partial<VpEmpire> = {}): VpRow =>
  ({ team, label: `E${team}`, members: [empire(team, { unmet: !!over.unmet, isMe: !!over.isMine, isMine: !!over.isMine, ...e })], vp, target: 10, rank, isMine: false, unmet: false, hold: null, tokens: [], pendingGoals: [], capitalStands: true, ...over });
const model = (rows: VpRow[]): VpModel => ({ rows } as VpModel);

describe('race rows', () => {
  it('folds two or more unmet rivals at 0 VP into one row where the first of them ranks, and keeps an unmet rival with VP', () => {
    const m = model([row(0, 6, 1, { isMine: true }), row(1, 3, 2, { unmet: true }), row(2, 0, 3, { unmet: true }), row(3, 0, 3, { unmet: true }), row(4, 0, 3)]);
    const items = raceItems(m);
    expect(items.map((i) => (i.kind === 'fold' ? `fold:${i.count}` : `${i.row.team}:${i.opens}`))).toEqual(['0:ledger', '1:null', 'fold:2', '4:empire']);
  });

  it('a lone unmet rival at 0 VP keeps its own row, and opens nothing', () => {
    const items = raceItems(model([row(0, 2, 1, { isMine: true }), row(1, 0, 2, { unmet: true })]));
    expect(items[1]).toMatchObject({ kind: 'team', opens: null });
  });

  it('ranks say nothing while the VP they rank are tied at 0', () => {
    const m = model([row(0, 0, 1, { isMine: true }), row(1, 0, 1)]);
    expect(rankWord(m, m.rows[0]!)).toBeNull();
    const n = model([row(0, 3, 1, { isMine: true }), row(1, 0, 2)]);
    expect(rankWord(n, n.rows[0]!)).toBe('1st');
    expect(rankWord(n, n.rows[1]!)).toBe('2nd');
  });

  it('the ledger pages are yours first, then met empires in rank order; unknown ones are left out', () => {
    const m = model([row(1, 5, 1), row(0, 3, 2, { isMine: true }), row(2, 1, 3, { unmet: true }), row(3, 0, 4)]);
    expect(ledgerEmpires(m).map((x) => x.e.id)).toEqual([0, 1, 3]);
  });
});

const trade = (team: number, status: TradeRow['status'], gold: number | null = null): TradeRow =>
  ({ team, status, gold, relation: undefined, reason: null, action: undefined, queuedOrder: undefined, canQuickOffer: false, canOpenDeal: true, replaces: null, joinWar: null });

describe('quick deals', () => {
  it('lists empires that would agree, folds the ones that would not, and drops agreements that do not fit', () => {
    const rows = new Map<TreatyKind, TradeRow[]>([
      ['OpenBorders', [trade(1, 'willing', -40), trade(2, 'refused'), trade(3, 'unavailable')]],
      ['Peace', [trade(1, 'unavailable'), trade(2, 'unavailable')]],
      ['Alliance', [trade(2, 'queued', 0), trade(3, 'no_answer')]],
    ]);
    const s = quickDealSections(rows, ['OpenBorders', 'Peace', 'Alliance']);
    expect(s.map((x) => [x.kind, x.rows.map((r) => r.team), x.folded.map((r) => r.team)])).toEqual([
      ['OpenBorders', [1], [2]],
      ['Alliance', [2], [3]],
    ]);
  });

  it('prices read from your side: + they pay you, − you pay, Free', () => {
    expect(priceTag(trade(1, 'willing', -40))).toEqual({ text: '+40', tone: 'gain', gold: 40 });
    expect(priceTag(trade(1, 'willing', 80))).toEqual({ text: '−80', tone: 'cost', gold: -80 });
    expect(priceTag(trade(1, 'willing', 0))).toEqual({ text: 'Free', tone: 'free' });
    expect(priceTag(trade(1, 'refused'))).toEqual({ text: 'No', tone: 'muted' });
  });

  it('an Alliance with upkeep is never Free: its upkeep is the price, or the note beside a Gold price', () => {
    const ally = (gold: number, status: TradeRow['status'] = 'willing'): TradeRow => ({ ...trade(1, status, gold), upkeep: 3 });
    expect(priceTag(ally(0))).toEqual({ text: '−3 a turn', tone: 'cost', gold: -3, perTurn: true });
    expect(upkeepNote(ally(0))).toBeNull();
    expect(priceTag(ally(-40)).text).toBe('+40');
    expect(upkeepNote(ally(-40))).toBe('You pay 3 Gold a turn');
    expect(upkeepNote(ally(80, 'unaffordable'))).toBe('You pay 3 Gold a turn');
    expect(upkeepNote(ally(80, 'queued'))).toBeNull();
    expect(upkeepNote(trade(1, 'willing', 80))).toBeNull();
    // Waived this turn: said beside a Gold price, and on its own when the upkeep is the price.
    const waiver = 'none while either of you is at War with the Romans';
    expect(upkeepNote({ ...ally(-40), waiver })).toBe('You pay 3 Gold a turn (none while either of you is at War with the Romans)');
    expect(upkeepNote({ ...ally(0), waiver })).toBe('Upkeep: none while either of you is at War with the Romans');
  });
});
