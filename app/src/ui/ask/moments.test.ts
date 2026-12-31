import { expect, it } from 'vitest';
import { viewFromFixture } from '../../test/fixtureEngine';
import { siegeFixture } from '../../test/siegeFixture';
import { citiesUnderAttack } from '../../siege';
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
const score = (v: PlayerView, team: number, vp: number) => { v.standings = v.standings.map((s) => s.team === team ? { ...s, vp, target: 10, fought: true } : s); return v; };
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
  // The army already closing in, with its own alarm up, changes nothing: War is still news.
  const near = viewFromFixture(siegeFixture({ approach: true }).fixture, 0), enemy = near.players.find((p) => p.team !== near.team)!;
  const same = { ...relation, a: near.team, b: enemy.team, declarers: [enemy.team] };
  near.diplomacy.relations = [same];
  expect(citiesUnderAttack(near, null).length).toBeGreaterThan(0);
  expect(bigMoment(near, {}, [{ type: 'WarDeclared', relation: same }])?.id).toBe(`moment:war:${enemy.team}`);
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
it('states the target of whoever is winning, not yours', () => {
  const v = calm(), r = rivalOf(v);
  v.diplomacy.met = v.players.map((p) => p.team);
  // Your team of two needs 20 VP; the empire on its own needs 10.
  v.standings = v.standings.map((s) => s.team === r.team ? { ...s, vp: 8, target: 10, fought: true } : { ...s, vp: 0, target: 20, fought: true });
  expect(bigMoment(v, {}, [])).toMatchObject({ id: `moment:rival:${r.team}`, why: 'An empire wins by holding 10 VP for 10 turns.' });
  v.standings = v.standings.map((s) => ({ ...s, vp: s.team === v.team ? 19 : 0 }));
  expect(bigMoment(v, {}, [])).toMatchObject({ id: 'moment:win', why: 'Hold 20 VP for 10 turns to win.' });
});
it('tells nobody they are about to win before they have fought a rival', () => {
  const v = calm(), r = rivalOf(v), unfought = (team: number) => { v.standings = v.standings.map((s) => ({ ...s, target: 10, fought: false, vp: s.team === team ? 9 : 0 })); return v; };
  v.diplomacy.met = v.players.map((p) => p.team);
  expect(bigMoment(unfought(r.team), {}, [])).toMatchObject({ id: `moment:rival:${r.team}`, title: expect.stringMatching(/^(The )?\S+.* have 9 VP$/), why: 'They can’t win until they fight a rival.' });
  expect(bigMoment(unfought(v.team), {}, [])).toMatchObject({ id: 'moment:win', title: expect.stringMatching(/ha(ve|s) 9 VP$/), why: 'Fight a rival to be able to win.' });
});
it('comes forward once in a turn', () => {
  const v = siege(10);
  expect(bigMoment(v, { 'moment:war:9': v.turn }, [])).toBeNull();
  expect(bigMoment(v, { 'moment:war:9': v.turn - 1 }, [])?.id).toMatch(/^moment:falls:/);
});
it('says a thing once, not every turn', () => {
  const v = siege(10), first = bigMoment(v, {}, [])!;
  expect(bigMoment({ ...v, turn: v.turn + 5 }, { [first.id]: v.turn }, [])).toBeNull();
  expect(bigMoment({ ...v, turn: v.turn + 40 }, { [first.id]: v.turn }, [])?.id).toBe(first.id);
});
it('offers only questions there are', () => {
  for (const m of [bigMoment(siege(10), {}, []), bigMoment(score(calm(), 0, 9), {}, [])]) for (const id of m!.next!) expect(QUESTIONS.some((q) => q.id === id)).toBe(true);
});
it('stays back while every city you own is occupied, however close a rival is (#4448)', () => {
  const v = calm(), r = rivalOf(v);
  score(v, r.team, 9);
  expect(bigMoment(v, {}, [])).toMatchObject({ id: `moment:rival:${r.team}` });
  for (const c of v.cities.filter((c) => c.owner === v.me)) Object.assign(c, { owner: r.id, occupied_from: v.me });
  expect(bigMoment(v, {}, [])).toBeNull();
});
