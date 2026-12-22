// What the phone's Race page lists (docs/design/phone-native/02-spec.md, section 11): one row per team in rank order with
// unmet 0-VP rivals folded into one "?" row, the Score ledger's four ways to score for one empire, and Quick deals as one
// section per agreement. Pure: the page draws these.
import { ledgerLines, type LedgerLine } from '../../../raceView';
import type { TradeRow } from '../../../quickTrade';
import type { TreatyKind } from '../../../types';
import { unmetFolds, type VpEmpire, type VpModel, type VpRow } from '../../../vpModel';

const ORDINAL = ['1st', '2nd', '3rd', '4th', '5th', '6th', '7th', '8th'];
/** "3rd", or nothing while the VP it ranks are tied at 0 (a rank means nothing then). */
export function rankWord(model: VpModel, row: VpRow): string | null {
  if (row.vp === 0 && model.rows.filter((r) => r.vp === 0).length > 1) return null;
  return ORDINAL[row.rank - 1] ?? `#${row.rank}`;
}

export type RaceItem =
  | { kind: 'team'; row: VpRow; lead: VpEmpire; rank: string | null;
    /** What a tap opens: a met rival's empire page, your own score, or nothing (an unknown empire). */
    opens: 'empire' | 'ledger' | null }
  | { kind: 'fold'; count: number; target: number; teams: number[] };

/** The race, best first: one item per team, with unmet rivals at 0 VP that share a target folded into one (unless foldUnmet is false, e.g. in score games). */
export function raceItems(model: VpModel, opts: { foldUnmet?: boolean } = {}): RaceItem[] {
  const foldOf = opts.foldUnmet === false ? () => undefined : unmetFolds(model.rows);
  const out: RaceItem[] = [];
  for (const row of model.rows) {
    const lead = row.members[0];
    if (!lead) continue;
    const folded = foldOf(row);
    if (folded) {
      if (folded[0] === row) out.push({ kind: 'fold', count: folded.reduce((n, r) => n + r.members.length, 0), target: row.target, teams: folded.map((r) => r.team) });
      continue;
    }
    out.push({ kind: 'team', row, lead, rank: rankWord(model, row), opens: row.isMine ? 'ledger' : row.unmet ? null : 'empire' });
  }
  return out;
}

/** A score game's race: the same items, best score first (a fold ranks where its best unmet team does). */
export function inScoreRaceOrder(items: RaceItem[], scores: { team: number }[]): RaceItem[] {
  const at = (team: number) => { const i = scores.findIndex((s) => s.team === team); return i < 0 ? scores.length : i; };
  const key = (it: RaceItem) => it.kind === 'fold' ? Math.min(...it.teams.map(at)) : at(it.row.team);
  return items.map((it, i) => ({ it, i })).sort((a, b) => key(a.it) - key(b.it) || a.i - b.i).map((x) => x.it);
}

/** The Score ledger's pages: yours first, then the race in rank order; unknown empires are left out (only their VP is public). */
export function ledgerEmpires(model: VpModel): { row: VpRow; e: VpEmpire }[] {
  const all = model.rows.flatMap((row) => row.members.map((e) => ({ row, e })));
  return [...all.filter((x) => x.e.isMe), ...all.filter((x) => !x.e.isMe && !x.e.unmet)];
}

const ORDER: Record<LedgerLine['kind'], number> = { age: 0, work: 1, capital: 2, goal: 3 };
/** An empire's ways to score in the spec's order: Ages, world wonders, rival capitals, then its faction goal. */
export function ledgerRows(model: VpModel, e: VpEmpire): LedgerLine[] {
  return ledgerLines(model, e).map((l, i) => ({ l, i })).sort((a, b) => ORDER[a.l.kind] - ORDER[b.l.kind] || a.i - b.i).map((x) => x.l);
}

/** Rows a Quick deals section lists (an empire that would agree, or a human one you can ask) and the ones it folds. */
const LISTED = new Set<TradeRow['status']>(['willing', 'queued', 'human']);
const FOLDED = new Set<TradeRow['status']>(['refused', 'no_answer', 'wont_pay', 'unaffordable', 'no_quotes']);

export interface DealSection { kind: TreatyKind; rows: TradeRow[]; folded: TradeRow[] }

/**
 * One section per agreement: the empires that would agree now, and those that would not folded into one line. An
 * agreement that does not fit an empire (already at Peace, at War for Open Borders) is no row at all.
 */
export function quickDealSections(rows: ReadonlyMap<TreatyKind, readonly TradeRow[]>, kinds: readonly TreatyKind[]): DealSection[] {
  return kinds.flatMap((kind) => {
    const all = rows.get(kind) ?? [];
    const section = { kind, rows: all.filter((r) => LISTED.has(r.status)), folded: all.filter((r) => FOLDED.has(r.status)) };
    return section.rows.length || section.folded.length ? [section] : [];
  });
}

/**
 * A price from your side in a few characters, and its tone: "+40" they pay you, "−80" you pay, "Free". `gold` is the
 * signed change to your Gold when there is one; an Alliance that only costs its upkeep is priced per turn, never "Free".
 */
export function priceTag(row: TradeRow): { text: string; tone: 'gain' | 'cost' | 'free' | 'muted'; gold?: number; perTurn?: boolean } {
  if ((row.status === 'willing' || row.status === 'unaffordable') && row.gold !== null) {
    if (row.gold < 0) return { text: `+${-row.gold}`, tone: 'gain', gold: -row.gold };
    if (row.gold === 0 && row.upkeep) return { text: `−${row.upkeep} a turn`, tone: 'cost', gold: -row.upkeep, perTurn: true };
    if (row.gold === 0) return { text: 'Free', tone: 'free' };
    return row.status === 'willing' ? { text: `−${row.gold}`, tone: 'cost', gold: -row.gold } : { text: `−${row.gold}`, tone: 'muted' };
  }
  if (row.status === 'queued') return { text: 'Offered', tone: 'muted' };
  if (row.status === 'human') return { text: 'Ask', tone: 'muted' };
  return { text: 'No', tone: 'muted' };
}

/** The small line under a row: the war it brings you into, and the upkeep that comes after a Gold price. */
export function dealNote(row: TradeRow): string | null {
  const upkeep = row.status === 'willing' && row.gold && row.upkeep ? `Upkeep ${row.upkeep} Gold a turn` : null;
  return [row.joinWar, upkeep].filter(Boolean).join('. ') || (row.status === 'human' ? 'Make a deal to ask' : null);
}
