// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';
import { citiesFixture } from '../../test/citiesFixture';
import { viewFromFixture } from '../../test/fixtureEngine';
import { goalCitiesFixture } from '../../test/goalCitiesFixture';
import { improvementCity } from '../../test/improvementsFixture';
import { useGame } from '../../store';
import { pendingDecisions } from '../../turnFlow';
import type { PlayerView } from '../../types';
import { isQuestion, matchQuestions, QUESTIONS, suggested, type AskContext } from './questions';

const context = (view: PlayerView): AskContext => ({ view, orders: [], errors: [], city: view.cities.find((c) => c.owner === view.me && c.detail) });
const cities = () => context(viewFromFixture(citiesFixture(), 0));
const answer = (id: string, c = cities()) => QUESTIONS.find((q) => q.id === id)!.answer(c);

it.each([
  ['what units are good for attacking cities?', 'siege'], ['which units break walls', 'siege'], ['how do i capture a city', 'capture'],
  ['how can I improve production', 'production'], ['why is my city starving?', 'food'], ['how do I make more money', 'gold'],
  ['how do I heal', 'heal'], ['can I upgrade my warrior', 'upgrade'], ['how do I win this game', 'win'], ['where do I put my settlers', 'settle'],
  ['how do I declare war on rome', 'war'], ['how do I protect my cities', 'defend'], ['where do I find iron', 'iron'], ['what now?', 'next'],
])('understands “%s”', (typed, id) => {
  expect(matchQuestions(typed)[0]).toBe(id);
});

it('leaves names and settings to the search', () => {
  for (const q of ['sound', 'bern', '3d', 'turn off', '']) expect(matchQuestions(q)).toEqual([]);
  expect(isQuestion('sound')).toBe(false);
  expect(isQuestion('how do I heal')).toBe(true);
});

it('answers every question in every game, and only offers questions it has', () => {
  const ids = new Set(QUESTIONS.map((q) => q.id));
  const views = [cities().view, viewFromFixture(improvementCity(), 0), viewFromFixture(goalCitiesFixture('egyptWork').fixture, 0)];
  for (const view of views) for (const c of [context(view), { ...context(view), city: undefined }]) {
    for (const id of suggested(c)) expect(ids.has(id)).toBe(true);
    for (const q of QUESTIONS) {
      const r = q.answer(c);
      if (process.env.ASK_PRINT) require('fs').appendFileSync(process.env.ASK_PRINT, [q.ask(c), ...r.text, '-> ' + r.show?.label + JSON.stringify(r.show?.ring)].join('\n   ') + '\n');
      expect(r.text.join(' ')).not.toMatch(/undefined|NaN|null|\[object/);
      for (const id of r.next) { expect(ids.has(id)).toBe(true); expect(id).not.toBe(q.id); }
    }
  }
});

it('sends you to Mathematics first, then to a unit that can equip Siege', () => {
  const c = cities();
  c.view.research.known = c.view.research.known.filter((t) => t !== 'Mathematics' && t !== 'Machinery' && t !== 'Metallurgy');
  expect(answer('siege', c).show?.ring).toEqual({ kind: 'control', name: 'tech', value: 'Mathematics' });
  c.view.research.known.push('Mathematics');
  const unit = { ...c.view.units.find((u) => u.owner === c.view.me && u.military)!, kind: 'Spearman' as const, siege: false,
    siege_offer: { price: { total: 0, parts: [] }, blocker: null as string | null } };
  c.view.units = [unit];
  c.view.supply = c.view.supply?.map((s) => s.resource === 'Iron' ? { ...s, revealed: true, spare: 1 } : s);
  const ready = answer('siege', c);
  expect(ready.text.at(-1)).toMatch(/^Your Spearman .*can equip Siege now\. It uses 1 Iron/);
  const select = vi.fn();
  ready.show!.go({ ...useGame.getState(), select });
  expect(select).toHaveBeenCalledWith({ kind: 'unit', id: unit.id }, true);
  expect(ready.show!.ring).toEqual({ kind: 'control', name: 'siege' });
  // Already ordered this turn: it is not offered again.
  expect(answer('siege', { ...c, orders: [{ type: 'UpgradeSiege', unit: unit.id }] }).show).toBeUndefined();
  unit.siege_offer = { price: { total: 0, parts: [] }, blocker: 'Siege: Needs 1 Iron.' };
  expect(answer('siege', c).text.at(-1)).toContain('can’t equip Siege yet. Needs 1 Iron.');
});

const soldier = (c: AskContext, extra = {}) => ({ ...c.view.units.find((u) => u.owner === c.view.me && u.military)!, kind: 'Spearman' as const, siege: false, hp: 100,
  siege_offer: { price: { total: 0, parts: [] }, blocker: null as string | null }, ...extra });
const withIron = () => {
  const c = cities();
  c.view.research.known.push('Mathematics');
  c.view.supply = c.view.supply?.map((s) => s.resource === 'Iron' ? { ...s, revealed: true, spare: 1 } : s);
  return c;
};

it('never points at a garrison that takes no orders', () => {
  const c = withIron();
  const locked = soldier(c, { id: 901, occupation_lock: 1, hp: 20 }), open = soldier(c, { id: 902, hp: 60 });
  c.view.units = [locked, open];
  const select = vi.fn();
  for (const id of ['siege', 'heal']) answer(id, c).show!.go({ ...useGame.getState(), select });
  expect(select.mock.calls.map(([s]) => s.id)).toEqual([902, 902]);
  c.view.units = [locked];
  expect(answer('siege', c).show).toBeUndefined();
  expect(answer('heal', c).show).toBeUndefined();
  expect(answer('heal', c).text.join(' ')).toContain('cannot leave until Peace');
});

it('does not count Iron, or a unit, for an order that was refused', () => {
  const c = withIron();
  c.view.units = [soldier(c, { id: 901 }), soldier(c, { id: 902 })];
  const order = { type: 'UpgradeSiege' as const, unit: 901 };
  expect(answer('siege', { ...c, orders: [order] }).show).toBeUndefined();
  expect(answer('siege', { ...c, orders: [order], errors: [{ index: 0, message: 'no' } as never] }).show).toBeDefined();
});

it('says a target must be held, and how far a hold has come', () => {
  const c = cities(), mine = c.view.standings.find((s) => s.team === c.view.team)!;
  expect(answer('win', c).text.join(' ')).toContain(`Reach ${mine.target} VP and hold it for 10 turns to win.`);
  expect(answer('win', c).text.join(' ')).not.toContain('You have held');
  mine.victory_hold = { turns_held: 1, turns_needed: 10 } as never;
  expect(answer('win', c).text.join(' ')).toContain('You have held your target for 1 turn of 10.');
});

it('tells the Celts and everyone else what capturing a city does', () => {
  const c = cities(), me = c.view.players.find((p) => p.id === c.view.me)!;
  me.faction = 'Rome';
  expect(answer('capture', c).text.join(' ')).toContain('One you founded keeps them all.');
  me.faction = 'Celts';
  expect(answer('capture', c).text.join(' ')).toContain('except original capitals and cities you founded');
});

it('counts what the turn button counts', () => {
  const c = cities(), local = { ...useGame.getState(), humans: [c.view.me], orders: [[]], errors: [[]], seat: 0 };
  const n = pendingDecisions(c.view, [], [], local).length;
  expect(answer('next', { ...c, local }).text[0]).toContain(n ? String(n) : 'Nothing');
  expect(answer('next', { ...c, local, ready: true }).show).toBeUndefined();
});

it('says why an occupied city or one being razed has no builds to suggest', () => {
  const c = cities();
  expect(answer('production', { ...c, orders: [{ type: 'Raze', city: c.city!.id }] }).text[0]).toContain('razing');
  expect(answer('production', { ...c, city: { ...c.city!, occupation_lock: 1 } }).text[0]).toContain('until Peace');
});
