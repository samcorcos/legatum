// @vitest-environment happy-dom
import { expect, it, vi } from 'vitest';
import { citiesFixture } from '../../test/citiesFixture';
import { viewFromFixture } from '../../test/fixtureEngine';
import { goalCitiesFixture } from '../../test/goalCitiesFixture';
import { improvementCity } from '../../test/improvementsFixture';
import { useGame } from '../../store';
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
