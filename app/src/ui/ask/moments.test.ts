import { expect, it } from 'vitest';
import { viewFromFixture } from '../../test/fixtureEngine';
import { siegeFixture } from '../../test/siegeFixture';
import type { Event, PlayerView } from '../../types';
import { EARLY_WAR_TURNS } from '../advisorTips';
import { bigMoment } from './moments';
import { QUESTIONS } from './questions';

// Three Spearmen beside your city, its Walls down.
const siege = (hp: number, turn = 60): PlayerView => {
  const s = siegeFixture(), v = viewFromFixture(s.fixture, 0);
  v.turn = turn;
  Object.assign(v.cities.find((c) => c.id === s.own)!, { hp, walls_hp: 0 });
  return v;
};
const calm = (turn = 60): PlayerView => {
  const v = siege(200, turn);
  v.units = v.units.filter((u) => u.owner === v.me);
  for (const c of v.cities) if (c.detail) c.detail.attacked_last_turn = false;
  return v;
};
const score = (v: PlayerView, team: number, vp: number) => { v.standings = v.standings.map((s) => s.team === team ? { ...s, vp, target: 10 } : s); return v; };
const rivalOf = (v: PlayerView) => v.players.find((p) => p.team !== v.team)!;

it('stays back in a quiet turn', () => {
  expect(bigMoment(calm(), {}, [])).toBeNull();
});
it('steps forward when a city is about to fall, but not for one that is holding', () => {
  expect(bigMoment(siege(10), {}, [])).toMatchObject({ id: expect.stringMatching(/^moment:falls:/), title: 'Waypost Seven is about to fall' });
  expect(bigMoment(siege(200), {}, [])).toBeNull();
});
it('steps forward when War is declared on you, at any turn', () => {
  const v = calm(EARLY_WAR_TURNS + 40), r = rivalOf(v);
  const relation = { ...v.diplomacy.relations[0], a: v.team, b: r.team, state: 'War' as const, declarers: [r.team] };
  v.diplomacy.relations = [relation];
  const events: Event[] = [{ type: 'WarDeclared', relation }];
  expect(bigMoment(v, {}, events)).toMatchObject({ id: `moment:war:${r.team}`, title: expect.stringContaining('declared War') });
  // A War you declared yourself is no news to you.
  relation.declarers = [v.team];
  expect(bigMoment(v, {}, events)?.id ?? '').not.toContain('war');
});
it('steps forward when a rival, or you, are close to winning', () => {
  const v = calm(), r = rivalOf(v);
  v.diplomacy.met = v.players.map((p) => p.team);
  expect(bigMoment(score(v, r.team, 8), {}, [])).toMatchObject({ id: `moment:rival:${r.team}`, title: expect.stringMatching(/2 VP from winning$/) });
  expect(bigMoment(score(score(calm(), r.team, 0), 0, 9), {}, [])).toMatchObject({ id: 'moment:win', title: expect.stringMatching(/ 1 VP from winning$/) });
});
it('says a thing once, not every turn', () => {
  const v = siege(10), first = bigMoment(v, {}, [])!;
  expect(bigMoment({ ...v, turn: v.turn + 5 }, { [first.id]: v.turn }, [])).toBeNull();
  expect(bigMoment({ ...v, turn: v.turn + 40 }, { [first.id]: v.turn }, [])?.id).toBe(first.id);
});
it('offers only questions there are', () => {
  for (const m of [bigMoment(siege(10), {}, []), bigMoment(score(calm(), 0, 9), {}, [])]) for (const id of m!.next!) expect(QUESTIONS.some((q) => q.id === id)).toBe(true);
});
