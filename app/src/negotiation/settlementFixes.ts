// The peace table's one-click answers: what would make them sign, and the treaties worth starting from. Both are found by
// asking the same question the table asks of the terms on it.
import { backlash, ours } from '../limitedWars';
import type { SettlementAnswer, SettlementDraft } from '../settlementDraft';
import type { CityId, ClaimView, PlayerView } from '../types';

type Ask = (cities: CityId[]) => SettlementAnswer;
export interface Fix { cities: CityId[]; label: string; reason: string }

const names = (cs: readonly ClaimView[]) => cs.map((c) => c.name).join(' and ');
const key = (cities: readonly CityId[]) => [...cities].sort((a, b) => a - b).join(',');

/** The smallest changes in their favour that they would sign: up to two single cities, else the shortest list found. */
export function settlementFixes(d: Pick<SettlementDraft, 'held' | 'lost' | 'others' | 'cities'>, ask: Ask): Fix[] {
  const on = (c: ClaimView) => d.cities.includes(c.city);
  const flips = [
    ...d.others.filter(on).map((c) => ({ c, verb: 'Drop' })),
    ...d.held.filter(on).sort((a, b) => a.points - b.points).map((c) => ({ c, verb: 'Give back' })),
    ...d.lost.filter((c) => !on(c)).map((c) => ({ c, verb: 'Let them keep' })),
  ];
  type Flip = (typeof flips)[number];
  const after = (fs: readonly Flip[]) => fs.reduce<CityId[]>((now, { c, verb }) => (verb === 'Let them keep' ? [...now, c.city] : now.filter((id) => id !== c.city)), d.cities);
  const signed = (fs: readonly Flip[]) => ask(after(fs)) === 'yes';
  const singles: Flip[] = [];
  for (const f of flips) if (singles.length < 2 && signed([f])) singles.push(f);
  if (singles.length) return singles.map((f) => ({ cities: after([f]), label: `${f.verb} ${f.c.name}`,
    reason: singles.length > 1 ? 'You ask for one city too many.' : f.verb === 'Let them keep' ? `They won’t give ${f.c.name} back.` : `They won’t give up ${f.c.name}.` }));
  const most: Flip[] = [];
  while (most.length < flips.length && !(most.length > 1 && signed(most))) most.push(flips[most.length]!);
  if (most.length < 2 || !signed(most)) return [];
  // Leave out any change the answer doesn't need.
  const need = most.reduce((kept, f) => { const less = kept.filter((x) => x !== f); return signed(less) ? less : kept; }, most);
  const verbs = [...new Set(need.map((f) => f.verb))];
  return [{ cities: after(need), reason: 'You ask for too much.',
    label: verbs.length > 1 ? `Change ${need.length} cities` : need.length > 2 ? `${verbs[0]} ${need.length} cities` : `${verbs[0]} ${names(need.map((f) => f.c))}` }];
}

export interface QuickTreaty { label: string; cities: CityId[]; answer: SettlementAnswer; conquests: number; on: boolean }
/** Up to three whole treaties for a War with occupied cities, never the same one twice. */
export function quickTreaties(view: PlayerView, d: Pick<SettlementDraft, 'held' | 'lost' | 'front' | 'cities' | 'impose'>, ask: Ask): QuickTreaty[] {
  // An imposed Peace brings every city of yours home, and needs no answer.
  const lost = d.impose ? [] : d.lost;
  if (d.held.length + lost.length < 2) return [];
  const ids = (cs: readonly ClaimView[]) => cs.map((c) => c.city);
  const all = [
    { label: !lost.length ? 'Keep what you hold' : d.held.length ? 'Both keep what they hold' : 'They keep what they hold', cities: ids([...d.held, ...lost]) },
    ...d.held.length && lost.length ? [{ label: 'Keep theirs, get yours back', cities: ids(d.held) }] : [],
    { label: d.held.length ? 'Return every city' : 'Get every city back', cities: [] as CityId[] },
  ];
  return all.filter((t, i) => all.findIndex((o) => key(o.cities) === key(t.cities)) === i).map((t) => ({
    ...t, answer: d.impose ? 'unknown' : ask(t.cities), on: key(t.cities) === key(d.cities),
    conquests: backlash(view, d.front, t.cities, d.impose ? 'at_signing' : 'at_answer').find((b) => b.team === view.team)?.after ?? 0,
  }));
}

/** Who a city belongs to under these terms. */
export function cityOwner(view: PlayerView, c: ClaimView, cities: readonly CityId[]): number {
  if (!cities.includes(c.city)) return c.legal;
  return c.holder !== c.legal ? c.holder : ours(view, c.legal) ? c.legal : view.me;
}
