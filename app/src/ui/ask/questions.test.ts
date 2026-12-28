// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';
import { citiesFixture } from '../../test/citiesFixture';
import { FixtureClient, viewFromFixture } from '../../test/fixtureEngine';
import { goalCitiesFixture } from '../../test/goalCitiesFixture';
import { improvementCity } from '../../test/improvementsFixture';
import { UNIT_STATS } from '../../data';
import { useGame } from '../../store';
import { pendingDecisions } from '../../turnFlow';
import type { PlayerView } from '../../types';
import { siegeFixture } from '../../test/siegeFixture';
import { isQuestion, matchQuestions, QUESTIONS, suggested, type AskContext } from './questions';

// The WASM core forecasts city fire (cityFireRoute.wasm.test.ts); a switch stands in for it here.
const fire = vi.hoisted(() => ({ unit: -1, saves: false }));
vi.mock('../../cityFire', async (original) => ({ ...await original<typeof import('../../cityFire')>(),
  cityFireIsLethal: (_: unknown, u: { id: number }) => u.id === fire.unit, upgradeSaves: (_: unknown, u: { id: number }) => u.id === fire.unit && fire.saves }));
beforeEach(() => { fire.unit = -1; fire.saves = false; });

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

it('says how much Iron is left after this turn’s orders', () => {
  const c = withIron();
  c.view.units = [soldier(c, { id: 901 }), soldier(c, { id: 902 })];
  const orders = [{ type: 'UpgradeSiege' as const, unit: 901 }];
  expect(answer('iron', c).text[0]).toContain('have 1 to spare');
  expect(answer('iron', { ...c, orders }).text[0]).toContain('have 0 to spare');
  expect(answer('iron', { ...c, orders, errors: [{ index: 0, message: 'no' } as never] }).text[0]).toContain('have 1 to spare');
});

it('never points at a unit whose card has no such button', () => {
  const c = withIron();
  const busy = soldier(c, { id: 901, hp: 20 }), free = soldier(c, { id: 902, hp: 60 });
  const shown = (id: string, ctx = c) => {
    const select = vi.fn();
    answer(id, ctx).show?.go({ ...useGame.getState(), select });
    return select.mock.calls[0]?.[0].id;
  };
  const foe = c.view.cities.find((x) => x.owner !== c.view.me)?.id ?? 999;
  const campaign = { ...c, orders: [{ type: 'SetCampaign' as const, unit: 901, city: foe }] };
  c.view.units = [busy, free];
  for (const id of ['siege', 'heal']) expect(shown(id, campaign)).toBe(902);
  fire.unit = 901;
  for (const id of ['siege', 'heal']) expect(shown(id)).toBe(902);
  c.view.units = [busy];
  for (const id of ['siege', 'heal']) {
    expect(shown(id)).toBeUndefined();
    expect(answer(id, c).text.join(' ')).toContain('City fire will destroy your Spearman');
  }
  fire.unit = -1;
  for (const id of ['siege', 'heal']) {
    expect(shown(id, campaign)).toBeUndefined();
    expect(answer(id, campaign).text.join(' ')).toContain('Choose Leave campaign');
  }
  c.view.units = [soldier(c, { id: 901, hp: 20, automation: 'Explore' })];
  expect(shown('heal')).toBeUndefined();
  expect(answer('heal', c).text.join(' ')).toContain('exploring by itself');
});

it('offers an upgrade to a unit under lethal city fire only when it saves the unit', () => {
  const c = cities();
  c.view.units = [{ ...soldier(c, { id: 901, hp: 20 }), pos: c.city!.pos, upgrade_to: UNIT_STATS.Spearman.upgradesTo, upgrade_cost: 10, upgrade_supply_blocker: null } as never];
  c.view.economy.gold = 500;
  c.view.research.known.push(UNIT_STATS[UNIT_STATS.Spearman.upgradesTo!].requires!);
  c.view.supply = c.view.supply?.map((s) => ({ ...s, revealed: true, spare: 5 }));
  expect(answer('upgrade', c).show).toBeDefined();
  fire.unit = 901;
  expect(answer('upgrade', c).show).toBeUndefined();
  expect(answer('upgrade', c).text.join(' ')).toContain('City fire will destroy');
  fire.saves = true;
  expect(answer('upgrade', c).show).toBeDefined();
});

it('says who chooses the builds of an outpost or a province’s city, and never sends you back to it', () => {
  const c = cities(), seat = c.city!;
  c.view.rule_experiments = { ...c.view.rule_experiments, provinces: true } as never;
  const outpost = { ...seat, id: 801, name: 'Nicaea', detail: { ...seat.detail!, disposition: 'Occupied' as const } };
  const member = { ...seat, id: 802, name: 'Agra', detail: { ...seat.detail!, disposition: 'Annexed' as const, province_seat: false, province_of: seat.id, province_manual_override: false } };
  c.view.cities = [...c.view.cities, outpost, member];
  expect(answer('production', { ...c, city: outpost })).toMatchObject({ text: ['Nicaea is an outpost. It builds nothing until you annex it.'] });
  expect(answer('production', { ...c, city: member })).toMatchObject({ text: [`${seat.name} chooses what Agra builds.`] });
  for (const city of [outpost, member]) expect(answer('production', { ...c, city }).show).toBeUndefined();
});

it('stops counting an attacked city once you have opened it', () => {
  const client = new FixtureClient(), { fixture, own } = siegeFixture();
  client.load(JSON.stringify(fixture));
  const view = client.view(0), c = context(view);
  const local = (seen: number[]) => ({ humans: [0], orders: [[]], errors: [[]], siegeSeen: { 0: { turn: view.turn, cities: seen } } });
  const before = pendingDecisions(view, [], [], local([])).length, after = pendingDecisions(view, [], [], local([own])).length;
  expect(after).toBe(before - 1);
  expect(answer('next', { ...c, local: local([own]) }).text[0]).toContain(after ? `${after} thing` : 'Nothing');
});
