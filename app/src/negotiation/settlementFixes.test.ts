// The one-click answers on the peace table: each fix really is a Peace they sign, and no whole treaty shows twice.
import { expect, it, vi } from 'vitest';
import type { SettlementAnswer } from '../settlementDraft';
import type { CityId, ClaimView, PlayerView, WarFront } from '../types';
import { quickTreaties, settlementFixes } from './settlementFixes';

const city = (id: CityId, legal: number, holder: number, points = 1): ClaimView => ({ city: id, name: `City ${id}`, legal, holder, points, kept: true });
const held = [city(1, 2, 1, 2), city(2, 2, 1)], lost = [city(3, 1, 2)], others = [city(4, 2, 2)];
const draft = (cities: CityId[]) => ({ held, lost, others, cities });
/** They sign whatever `yes` accepts. */
const they = (yes: (c: CityId[]) => boolean) => (c: CityId[]): SettlementAnswer => (yes(c) ? 'yes' : 'no');

it('drops the one demand they refuse, and says which', () => {
  const ask = they((c) => !c.includes(4));
  const fixes = settlementFixes(draft([1, 2, 3, 4]), ask);
  expect(fixes).toEqual([{ cities: [1, 2, 3], label: 'Drop City 4', reason: 'They won’t give up City 4.' }]);
  expect(ask(fixes[0]!.cities)).toBe('yes');
});

it('offers two single ways out at most, the cheapest first', () => {
  const fixes = settlementFixes(draft([1, 2, 3, 4]), they((c) => c.length <= 3));
  expect(fixes.map((f) => f.label)).toEqual(['Drop City 4', 'Give back City 2']);
  expect(new Set(fixes.map((f) => f.reason))).toEqual(new Set(['You ask for one city too many.']));
});

it('lets them keep a city they refuse to return', () => {
  expect(settlementFixes(draft([1, 2]), they((c) => c.includes(3)))).toEqual([{ cities: [1, 2, 3], label: 'Let them keep City 3', reason: 'They won’t give City 3 back.' }]);
});

it('changes no more cities than they need when one is not enough', () => {
  const ask = they((c) => !c.includes(4) && !c.includes(1));
  const [fix, ...rest] = settlementFixes(draft([1, 2, 3, 4]), ask);
  expect(rest).toEqual([]);
  expect(fix!.cities).toEqual([2, 3]);
  expect(fix!.label).toBe('Change 2 cities');
});

it('offers nothing when no change would do, or when a player decides', () => {
  expect(settlementFixes(draft([1, 2, 3, 4]), they(() => false))).toEqual([]);
  expect(settlementFixes(draft([1, 2, 3, 4]), () => 'human')).toEqual([]);
});

const front = { enemy: 2, cities: [], joiners: [], enemy_joiners: [] } as unknown as WarFront;
const view = { team: 1, players: [], diplomacy: { limited: { target: 3, memory: 20, gold_percent: 0, conquests: [], wars: [front] } } } as unknown as PlayerView;
const starts = (over: Partial<Parameters<typeof quickTreaties>[1]>, ask = vi.fn(they((c) => c.length > 1))) => quickTreaties(view, { held, lost, front, cities: [1, 2, 3], impose: false, ...over }, ask);

it('starts from at most three whole treaties, each with their answer', () => {
  expect(starts({}).map((t) => [t.label, t.cities, t.answer, t.on])).toEqual([
    ['Each keeps its gains', [1, 2, 3], 'yes', true], ['Get yours back', [1, 2], 'yes', false], ['Return every city', [], 'no', false]]);
  expect(starts({ lost: [] }).map((t) => t.label)).toEqual(['Keep what you hold', 'Return every city']);
  expect(starts({ held: [], lost: [...lost, city(5, 1, 2)] }).map((t) => t.label)).toEqual(['They keep what they hold', 'Get every city back']);
});

it('has no whole treaties to start from with one city at stake, and asks nobody about an imposed Peace', () => {
  expect(starts({ held: [held[0]!], lost: [] })).toEqual([]);
  const ask = vi.fn(they(() => true));
  expect(starts({ impose: true }, ask).map((t) => t.label)).toEqual(['Keep what you hold', 'Return every city']);
  expect(ask).not.toHaveBeenCalled();
});
