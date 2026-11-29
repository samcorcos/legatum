import { beforeAll, expect, it } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import type { Event, PlayerView, UnitKind } from '../types';
import { baselineUnitIntros, unitIntroCopy, unitIntroMoments } from './unitIntroModel';
import { heldMoment, planMoments } from './moments';
import { unitStatsFor } from '../data';
let base: PlayerView;
beforeAll(async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Mongols', 'Rome', 'A', 'B'));
  base = client.view(0);
});
function acquired(kind: UnitKind = 'Cataphract') {
  const after = structuredClone(base);
  after.units.push({ ...base.units.find(u => u.owner === base.me)!, id: 9000, kind });
  const event: Event = { type: 'ProductionCompleted', owner: base.me, city: 0, item: { kind: 'Unit', unit: kind } };
  return { after, event };
}
it('introduces a resolved own build exactly once, never a queued/failed build or research unlock', () => {
  const { after, event } = acquired();
  const seen: string[] = [];
  expect(unitIntroMoments([event], base, base, seen)).toEqual([]);
  expect(unitIntroMoments([], base, after, seen)).toEqual([]);
  const cards = unitIntroMoments([event, event], base, after, seen);
  expect(cards).toHaveLength(1);
  expect(cards[0].unitIntro?.id).toBe('keshig');
  expect(unitIntroMoments([event], base, after, seen)).toEqual([]);
  expect(heldMoment(cards[0])).toBe(true);
});
it('accepts bought Musketmen and real upgrades, not other owners or unchanged units', () => {
  const { after } = acquired('Musketman');
  const bought: Event = { type: 'ItemBought', owner: base.me, city: 0, item: { kind: 'Unit', unit: 'Musketman' }, gold: 10 };
  expect(unitIntroMoments([bought], base, after, [])).toHaveLength(1);
  expect(unitIntroMoments([{ ...bought, owner: 1 }], base, after, [])).toEqual([]);
  const before = structuredClone(after); before.units.find(u => u.id === 9000)!.kind = 'Pikeman';
  const upgrade: Event = { type: 'UnitUpgraded', owner: base.me, unit: 9000, to: 'Musketman', gold: 10 };
  expect(unitIntroMoments([upgrade], before, after, [])).toHaveLength(1);
  expect(unitIntroMoments([upgrade], after, after, [])).toEqual([]);
});
it('never calls a non-Mongol Cataphract a Keshig', () => {
  const { after, event } = acquired();
  after.players.find(p => p.id === base.me)!.faction = 'Rome';
  expect(unitIntroMoments([event], base, after, [])).toEqual([]);
});
it('baselines starting/loaded units, preserves exported history of lost units and isolates a new campaign', () => {
  const { after, event } = acquired();
  const saved = baselineUnitIntros([after], ['0:musketman', 'bad', null]);
  const restored = baselineUnitIntros([base], JSON.parse(JSON.stringify(saved)));
  expect(unitIntroMoments([event], base, after, restored)).toEqual([]);
  expect(unitIntroMoments([event], base, after, baselineUnitIntros([base]))).toHaveLength(1);
  expect(unitIntroMoments([event], null, after, [])).toEqual([]);
});
it('keeps both introductions in a crowded queue and derives every stat from faction rules', () => {
  const { after, event } = acquired();
  const first = unitIntroMoments([event], base, after, [])[0];
  const other = { ...first, id: 'second', unitIntro: { id: 'musketman' as const, kind: 'Musketman' as const, faction: 'Mongols' as const } };
  const ordinary = Array.from({ length: 6 }, (_, i) => ({ ...first, id: `ordinary${i}`, unitIntro: undefined }));
  expect(planMoments([...ordinary, first, other]).shown).toEqual(expect.arrayContaining([first, other]));
  for (const card of [first.unitIntro!, other.unitIntro]) {
    expect(unitIntroCopy(card).stats).toEqual(unitStatsFor(card.faction, card.kind));
  }
  expect(unitIntroCopy(first.unitIntro!).description).toMatch(/shoot|shot/i);
});
