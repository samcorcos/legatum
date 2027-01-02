// The peace table's one-click answers: the smallest change that would make them sign, and the buttons beside the list of cities.
// The first is found by asking the same question the table asks of the terms on it.
import type { AskTerms, SettlementAnswer, SettlementDraft } from '../settlementDraft';
import { capOf, concessionOf, goldCap, type Payment } from '../settlementPayment';
import { DEAL_GOLD_STEP } from '../deals';
import type { CityId, ClaimView } from '../types';

export interface Fix { cities: CityId[]; payment: Payment; label: string; reason: string }
export type FixSearch =
  | { readonly status: 'found'; readonly fix: Fix }
  | { readonly status: 'none' }
  | { readonly status: 'asking' }
  | { readonly status: 'no_reply' }
  | { readonly status: 'unavailable' };

type Draft = Pick<SettlementDraft, 'held' | 'lost' | 'others' | 'cities' | 'payment' | 'pair' | 'limits' | 'side'>;

const names = (cs: readonly ClaimView[]) => cs.map((c) => c.name).join(' and ');

/** Signal used internally to halt the search on the very first unanswered/unavailable probe without treating it as a refusal. */
class SearchPaused {
  constructor(readonly status: 'asking' | 'no_reply' | 'unavailable') {}
}

function checkYes(ans: SettlementAnswer): boolean {
  if (ans === 'yes') return true;
  if (ans === 'no') return false;
  throw new SearchPaused(ans === 'asking' ? 'asking' : ans === 'no_reply' ? 'no_reply' : 'unavailable');
}

/** The first number of `from..=to`, counted in steps towards `to`, that `ok` accepts, if it accepts everything after it. */
function nearest(from: number, to: number, step: number, ok: (n: number) => boolean): number | null {
  const way = to < from ? -1 : 1, at = (i: number) => (way > 0 ? Math.min(to, from + i * step) : Math.max(to, from - i * step));
  let low = 0, high = Math.ceil(Math.abs(to - from) / step);
  if (high < 1 || !ok(to)) return null;
  while (high - low > 1) { const mid = (low + high) >> 1; if (ok(at(mid))) high = mid; else low = mid; }
  return at(high);
}

/** One amount changed: less asked for, or more offered. Taking a part off is the last resort. */
function paymentFix(d: Draft, ask: AskTerms): Fix | null {
  const { payment: p, cities, pair, limits, side } = d;
  if (!pair || !side) return null;
  const signed = (next: Payment) => checkYes(ask(cities, concessionOf(next, pair)));
  const fix = (payment: Payment, label: string): Fix => ({ cities: [...cities], payment, label, reason: side === 'get' ? 'You ask for too much.' : 'They want more.' });
  const word = (locked: boolean) => (locked ? 'locked ' : ''), form = p.atOnce ? 'at once' : 'a turn';
  // Amounts of Gold at once stay in tens, as the buttons set them.
  const step = p.goldEach ? 1 : DEAL_GOLD_STEP, up = Math.ceil(p.gold / step) * step;
  const gold = side === 'pay' ? nearest(p.gold, goldCap(limits, p.goldEach), step, (n) => signed({ ...p, gold: n }))
    : p.gold > 0 ? nearest(up, step, step, (n) => n < p.gold && signed({ ...p, gold: n })) : null;
  if (gold !== null) return fix({ ...p, gold }, `Change ${word(p.goldLock)}Gold to ${gold}${p.goldEach ? ' a turn' : ''}`);
  const amount = !p.resource ? null : nearest(p.amount, side === 'pay' ? capOf(limits, p.resource, p.atOnce) : 1, 1, (n) => signed({ ...p, amount: n }));
  if (amount !== null) return fix({ ...p, amount }, `Change ${word(p.resourceLock)}${p.resource} to ${amount} ${form}`);
  if (side === 'pay') return null;
  const less = { ...p, resource: null, amount: 0, resourceLock: false, resourceAdded: false }, none = { ...p, gold: 0, goldLock: false, goldAdded: false };
  if (p.gold > 0 && signed(none)) return fix(none, 'Ask for no Gold');
  if (p.resource && signed(less)) return fix(less, `Ask for no ${p.resource}`);
  return null;
}

/** Search for the smallest change they would sign, stopping at the first unanswered online probe instead of misreading it as a refusal. */
export function searchSettlementFix(d: Draft, ask: AskTerms): FixSearch {
  try {
    const on = (c: ClaimView) => d.cities.includes(c.city);
    const paid = paymentFix(d, ask);
    if (paid) return { status: 'found', fix: paid };
    const flips = [
      ...d.others.filter(on).map((c) => ({ c, verb: 'Drop' })),
      ...d.held.filter(on).sort((a, b) => a.points - b.points).map((c) => ({ c, verb: 'Give back' })),
      ...d.lost.filter((c) => !on(c)).map((c) => ({ c, verb: 'Let them keep' })),
    ];
    type Flip = (typeof flips)[number];
    const after = (fs: readonly Flip[]) => fs.reduce<CityId[]>((now, { c, verb }) => (verb === 'Let them keep' ? [...now, c.city] : now.filter((id) => id !== c.city)), [...d.cities]);
    // A city that stays with them is no longer handed back, so it can't be paid for: `ask` answers for the terms as they would be sent.
    const signed = (fs: readonly Flip[]) => checkYes(ask(after(fs), concessionOf(d.payment, d.pair)));
    const fix = (fs: readonly Flip[], label: string, reason: string): Fix => ({ cities: after(fs), payment: d.payment, label, reason });
    const one = flips.find((f) => signed([f]));
    if (one) return { status: 'found', fix: fix([one], `${one.verb} ${one.c.name}`, one.verb === 'Let them keep' ? `They won’t give ${one.c.name} back.` : `They won’t give up ${one.c.name}.`) };
    const most: Flip[] = [];
    while (most.length < flips.length && !(most.length > 1 && signed(most))) most.push(flips[most.length]!);
    if (most.length < 2 || !signed(most)) return { status: 'none' };
    // Leave out any change the answer doesn't need.
    const need = most.reduce((kept, f) => { const less = kept.filter((x) => x !== f); return signed(less) ? less : kept; }, most);
    const verbs = [...new Set(need.map((f) => f.verb))];
    return { status: 'found', fix: fix(need, verbs.length > 1 ? `Change ${need.length} cities` : need.length > 2 ? `${verbs[0]} ${need.length} cities` : `${verbs[0]} ${names(need.map((f) => f.c))}`, 'You ask for too much.') };
  } catch (e) {
    if (e instanceof SearchPaused) return { status: e.status };
    throw e;
  }
}

export interface QuickTreaty { label: string; cities: CityId[]; /** The cities are so already. */ on: boolean }
/** The buttons beside the list, for two or more cities you hold: they change nothing else, except that "Get yours back" also takes yours. */
export function quickTreaties(d: Pick<SettlementDraft, 'held' | 'lost' | 'others' | 'cities' | 'undecided' | 'impose'>): QuickTreaty[] {
  if (d.held.length < 2) return [];
  const held = d.held.map((c) => c.city), rest = d.cities.filter((id) => !held.includes(id)), lost = d.impose ? [] : d.lost;
  const mixed = lost.length > 0 || (!d.impose && d.others.length > 0), n = held.length;
  const treaty = (label: string, cities: CityId[]) => ({ label, cities, on: !d.undecided.length && cities.length === d.cities.length && cities.every((id) => d.cities.includes(id)) });
  return [
    ...(lost.length ? [treaty('Get yours back', held)] : []),
    // Three buttons share the line with the count.
    treaty(lost.length ? `Keep all ${n}` : mixed ? `Keep all ${n} you hold` : 'Keep all', [...held, ...rest]),
    treaty(mixed ? `Give all ${n} back` : 'Give all back', rest),
  ];
}
