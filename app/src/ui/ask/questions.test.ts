// @vitest-environment happy-dom
import { beforeEach, expect, it, vi } from 'vitest';
import { citiesFixture } from '../../test/citiesFixture';
import { FixtureClient, viewFromFixture } from '../../test/fixtureEngine';
import { goalCitiesFixture } from '../../test/goalCitiesFixture';
import { improvementCity } from '../../test/improvementsFixture';
import { builtInSiege, itemKey, UNIT_STATS } from '../../data';
import { useGame } from '../../store';
import { pendingDecisions } from '../../turnFlow';
import type { PlayerView, ProductionItem, UnitKind } from '../../types';
import { stockRow } from '../../test/stockFixture';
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
  ['how do I heal', 'heal'], ['can I upgrade my warrior', 'upgrade'], ['how do I win this game', 'win'], ['how do missions work', 'win'], ['where do I put my settlers', 'settle'],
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
  c.view.stockpiles = [stockRow('Iron', 10)];
  const ready = answer('siege', c);
  expect(ready.text.at(-1)).toMatch(/^Your Spearman .*can equip Siege now\. It costs 10 Iron/);
  const select = vi.fn();
  ready.show!.go({ ...useGame.getState(), select });
  expect(select).toHaveBeenCalledWith({ kind: 'unit', id: unit.id }, true);
  expect(ready.show!.ring).toEqual({ kind: 'control', name: 'siege' });
  // Already ordered this turn: it is not offered again.
  expect(answer('siege', { ...c, orders: [{ type: 'UpgradeSiege', unit: unit.id }] }).show).toBeUndefined();
  unit.siege_offer = { price: { total: 0, parts: [] }, blocker: 'Siege: needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.' };
  expect(answer('siege', c).text.at(-1)).toContain('can’t equip Siege yet. Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
});

const soldier = (c: AskContext, extra = {}) => ({ ...c.view.units.find((u) => u.owner === c.view.me && u.military)!, kind: 'Spearman' as const, siege: false, hp: 100,
  siege_offer: { price: { total: 0, parts: [] }, blocker: null as string | null }, ...extra });
const withIron = () => {
  const c = cities();
  c.view.research.known.push('Mathematics');
  c.view.stockpiles = [stockRow('Iron', 10)];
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
  mine.victory_hold = null as never;
  expect(answer('win', c).text.join(' ')).not.toContain('You have held');
});

it('tells the Celts and everyone else what capturing a city does', () => {
  const c = cities(), me = c.view.players.find((p) => p.id === c.view.me)!;
  me.faction = 'Rome';
  expect(answer('capture', c).text.join(' ')).toContain('One you founded keeps its people.');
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
  c.view.stockpiles = [stockRow('Iron', 14)];
  c.view.units = [soldier(c, { id: 901 }), soldier(c, { id: 902 })];
  const orders = [{ type: 'UpgradeSiege' as const, unit: 901 }];
  expect(answer('iron', c).text[0]).toContain('You have 14 Iron free');
  expect(answer('iron', { ...c, orders }).text[0]).toContain('You have 4 Iron free');
  expect(answer('iron', { ...c, orders, errors: [{ index: 0, message: 'no' } as never] }).text[0]).toContain('You have 14 Iron free');
  // As in the top bar, what an unanswered offer promises is not free.
  c.view.diplomacy = { ...c.view.diplomacy, proposals: [{ id: 1, from: c.view.team, to: 1, proposer: c.view.me, members: [c.view.team, 1], needs: [1], kind: 'Trade', respond_by: 9, resources: [{ resource: 'Iron', amount: 3 }] } as never] };
  expect(answer('iron', c).text[0]).toContain('You have 11 Iron free');
});

it('never points at a unit whose card has no such button', () => {
  const c = withIron();
  const busy = soldier(c, { id: 901, hp: 20 }), free = soldier(c, { id: 902, hp: 60 });
  const shown = (id: string) => {
    const select = vi.fn();
    answer(id, c).show?.go({ ...useGame.getState(), select });
    return select.mock.calls[0]?.[0].id;
  };
  c.view.units = [busy, free];
  fire.unit = 901;
  for (const id of ['siege', 'heal']) expect(shown(id)).toBe(902);
  c.view.units = [busy];
  for (const id of ['siege', 'heal']) {
    expect(shown(id)).toBeUndefined();
    expect(answer(id, c).text.join(' ')).toContain('City fire will destroy your Spearman');
  }
  fire.unit = -1;
  c.view.units = [soldier(c, { id: 901, hp: 20, automation: 'Explore' })];
  expect(shown('heal')).toBeUndefined();
  expect(answer('heal', c).text.join(' ')).toContain('exploring by itself');
});

it('offers an upgrade to a unit under lethal city fire only when it saves the unit', () => {
  const c = cities();
  c.view.units = [{ ...soldier(c, { id: 901, hp: 20 }), pos: c.city!.pos, upgrade_to: UNIT_STATS.Spearman.upgradesTo, upgrade_cost: 10, upgrade_supply_blocker: null } as never];
  c.view.economy.gold = 500;
  c.view.research.known.push(UNIT_STATS[UNIT_STATS.Spearman.upgradesTo!].requires!);
  c.view.stockpiles = c.view.stockpiles?.map((s) => stockRow(s.kind, 50));
  expect(answer('upgrade', c).show).toBeDefined();
  fire.unit = 901;
  expect(answer('upgrade', c).show).toBeUndefined();
  expect(answer('upgrade', c).text.join(' ')).toContain('City fire will destroy');
  fire.saves = true;
  expect(answer('upgrade', c).show).toBeDefined();
});

it('says why no unit can upgrade yet, the selected unit first', () => {
  const c = cities(), unit = (kind: 'Spearman' | 'Archer', id: number) => ({ ...soldier(c, { id, kind }), pos: c.city!.pos, upgrade_to: UNIT_STATS[kind].upgradesTo, upgrade_cost: 10, upgrade_supply_blocker: null } as never);
  c.view.units = [unit('Archer', 901), unit('Spearman', 902)];
  c.view.research.known = [];
  const says = () => answer('upgrade', c).text.at(-1);
  expect(says()).toMatch(/^Your Archer .* can’t become .* yet\. Research .* first\.$/);
  c.local = { ...useGame.getState(), selection: { kind: 'unit', id: 902 } } as never;
  expect(says()).toMatch(/^Your Spearman .* can’t become .* yet\. Research .* first\.$/);
  // Another that can upgrade is offered after it.
  c.view.economy.gold = 500;
  c.view.stockpiles = c.view.stockpiles?.map((s) => stockRow(s.kind, 50));
  c.view.research.known = [UNIT_STATS[UNIT_STATS.Archer.upgradesTo!].requires!];
  const both = answer('upgrade', c);
  expect(both.text[1]).toMatch(/^Your Spearman .* can’t become .* yet\./);
  expect(both.text[2]).toMatch(/^Your Archer .* can become .* now/);
  expect(both.show).toBeDefined();
});

it('says a colony chooses its own builds, and never sends you to it', () => {
  const c = cities(), colony = { ...c.city!, detail: { ...c.city!.detail!, colony: true } };
  expect(answer('production', { ...c, city: colony })).toMatchObject({ text: [`${colony.name} is a colony. It chooses its own builds.`] });
  expect(answer('production', { ...c, city: colony }).show).toBeUndefined();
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

it('says a city being razed shrinks, not that its build stops', () => {
  const c = cities(), text = answer('production', { ...c, orders: [{ type: 'Raze', city: c.city!.id }] }).text[0];
  expect(text).toContain('loses 1 population each turn');
  expect(text).toContain('current build can continue');
});

it('explains Egyptian colony builds without suggesting a manual switch to Grow', () => {
  const c = cities(), city = c.city!, d = city.detail!;
  c.view.players.find(p => p.id === c.view.me)!.faction = 'Egypt';
  d.producing = { kind: 'Building', building: 'Granary' };
  d.turns_to_grow = null;
  d.yields.total.food = city.population * 2;
  d.yields.sources.push({ label: 'The Nile: surplus Food builds instead of growing', yields: { food: -3, production: 3, gold: 0, science: 0 } });
  expect(answer('food', c).text.at(-1)).toContain('Choose Grow');
  d.colony = true;
  expect(answer('food', c).text.at(-1)).toContain('The colony chooses when to Grow.');
  expect(answer('food', c).text.join(' ')).not.toContain('Choose Grow');
});

it('explains growth by what takes the Food now', () => {
  const { fixture, b } = goalCitiesFixture('egyptWork');
  const c = context(viewFromFixture(fixture, 0)), at = { ...c, city: c.view.cities.find((x) => x.id === b)! };
  const tomb = (build: boolean) => [{ type: 'Action' as const, action: { action: 'Tomb' as const, build } }] as never;
  expect(answer('food', at).text.at(-1)).toContain('Pause work on it');
  expect(answer('food', at).text.join(' ')).not.toContain('Choose Grow');
  expect(answer('food', { ...at, orders: tomb(false) }).text.join(' ')).not.toContain('Royal Tomb');
  const plain = cities(), raze = [{ type: 'Raze' as const, city: plain.city!.id }];
  expect(answer('food', { ...plain, orders: raze }).text.at(-1)).toContain('while you raze it');
  plain.city!.detail!.resistance = 2;
  expect(answer('food', plain).text.at(-1)).toContain('until its resistance ends');
});

it('reads the research chosen this turn', () => {
  const c = cities();
  c.view.research.known = c.view.research.known.filter((t) => t !== 'Mathematics' && t !== 'Machinery' && t !== 'Metallurgy');
  const text = (orders: AskContext['orders'], errors: AskContext['errors'] = []) => answer('siege', { ...c, orders, errors }).text.join(' ');
  c.view.research = { ...c.view.research, current: 'Mathematics', queue: ['Mathematics'] };
  expect(text([])).toContain('You are researching Mathematics');
  expect(text([{ type: 'SetResearch', tech: 'Currency' }])).toContain('Research Mathematics first');
  c.view.research = { ...c.view.research, current: 'Currency', queue: ['Currency'] };
  expect(text([{ type: 'SetResearchQueue', techs: ['Mathematics'] }])).toContain('You are researching Mathematics');
});

it('still offers an upgrade after a free action, and not after a turn action', () => {
  const c = cities(), to = UNIT_STATS.Spearman.upgradesTo!;
  c.view.units = [{ ...soldier(c, { id: 901 }), pos: c.city!.pos, upgrade_to: to, upgrade_cost: 10, upgrade_supply_blocker: null } as never];
  c.view.economy.gold = 500;
  c.view.research.known.push(UNIT_STATS[to].requires!);
  c.view.stockpiles = c.view.stockpiles?.map((s) => stockRow(s.kind, 50));
  const ask = (...orders: AskContext['orders']) => answer('upgrade', { ...c, orders });
  expect(ask({ type: 'RenameUnit', unit: 901, name: 'First' }).show).toBeDefined();
  expect(ask({ type: 'PromoteUnit', unit: 901, perk: 'Shock' } as never).show).toBeDefined();
  expect(ask({ type: 'UpgradeUnit', unit: 901 }).show).toBeUndefined();
});

it('puts a waiting promotion off, without choosing one, so the unit’s orders show', () => {
  const c = withIron(), set = vi.fn(), select = vi.fn();
  const go = (extra: object) => {
    c.view.units = [soldier(c, { id: 901, hp: 60, ...extra })];
    answer('heal', c).show!.go({ ...useGame.getState(), views: [c.view], seat: 0, set, select } as never);
  };
  go({ promotion_choices: null });
  expect(set).not.toHaveBeenCalled();
  go({ promotion_choices: ['Bulwark', 'Shock'] });
  expect(set).toHaveBeenCalledWith({ promotionModalOpen: false, promotionModalDismissed: { [c.view.me]: c.view.turn } });
  expect(select).toHaveBeenCalledTimes(2);
});

it('closes an open city before showing sites on the map', () => {
  const select = vi.fn(), lens = vi.fn();
  window.addEventListener('legatum:choose-lens', lens, { once: true });
  answer('settle').show!.go({ ...useGame.getState(), select });
  expect(select).toHaveBeenCalledWith(null);
  expect(lens).toHaveBeenCalledOnce();
});

it('tells Egypt to settle for Food, and everyone else for Production too', () => {
  const egypt = context(viewFromFixture(goalCitiesFixture('egyptWork').fixture, 0));
  expect(answer('settle', egypt).text[0]).toContain('Egypt builds with surplus Food');
  expect(answer('settle', egypt).text[0]).not.toContain('Production');
  expect(answer('settle').text[0]).toContain('Food and Production');
});

/** One city with only these builds to choose from. */
const oneCity = (...items: ProductionItem[]) => {
  const c = cities(), city = c.city!;
  const like = city.detail!.options[0];
  city.detail!.options = items.map((item) => ({ ...like, item, resource_blocker: null, supply_need: null, no_room: false }) as never);
  Object.assign(city, { walls: false, walls_building: false });
  Object.assign(city.detail!, { producing: null, production_queue: [], walls_blocked: false });
  c.view.cities = c.view.cities.filter((x) => x.owner !== c.view.me || x.id === city.id);
  c.view.research.known.push('Currency', 'Masonry', 'Mathematics');
  return { c, city };
};

it.each([['gold', 'Market'], ['defend', 'Walls']] as const)('%s points at %s only while the city can start it', (id, building) => {
  const item: ProductionItem = { kind: 'Building', building };
  const { c, city } = oneCity(item);
  expect(answer(id, c).show?.ring).toEqual({ kind: 'control', name: 'build', value: itemKey(item) });
  for (const order of [{ type: 'SetProduction', city: city.id, item }, { type: 'BuyItem', city: city.id, item }] as AskContext['orders']) {
    const planned = answer(id, { ...c, orders: [order] });
    expect(planned.show).toBeUndefined();
    expect(planned.text.join(' ')).toContain('on the way');
  }
  // Under way since last turn, then stopped this turn.
  city.detail!.producing = item;
  if (building === 'Walls') city.walls_building = true;
  expect(answer(id, c).show).toBeUndefined();
  const stopped = answer(id, { ...c, orders: [{ type: 'SetProductionQueue', city: city.id, queue: [] }] });
  expect(stopped.show?.ring).toMatchObject({ name: 'build' });
  expect(stopped.text.join(' ')).not.toContain('on the way');
});

it('with no soldier to equip, says to train one, where, and what Siege then takes', () => {
  const spearman: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
  const { c, city } = oneCity(spearman);
  c.view.units = [soldier(c, { id: 901, kind: 'Scout', siege_offer: null })];
  expect(answer('siege', c).text.join(' ')).toContain(`Train a Spearman in ${city.name}. Then select it in your territory and choose Siege. That costs 10 Iron.`);
  expect(answer('siege', c).show?.ring).toEqual({ kind: 'control', name: 'build', value: itemKey(spearman) });
  expect(answer('siege', c).next[0]).toBe('iron');
  // Already in training: no card to ring.
  const busy = answer('siege', { ...c, orders: [{ type: 'SetProduction', city: city.id, item: spearman }] });
  expect(busy.text.join(' ')).toContain(`${city.name} is training a Spearman.`);
  expect(busy.show?.ring).toBeUndefined();
  city.detail!.options = [];
  expect(answer('siege', c).text.join(' ')).toContain('None of your cities can train a soldier now.');
  // A later unit needs no Iron, and one being equipped is not asked for again.
  const gun: ProductionItem = { kind: 'Unit', unit: (Object.keys(UNIT_STATS) as UnitKind[]).find((k) => builtInSiege(k))! };
  const later = oneCity(gun).c;
  later.view.units = [];
  expect(answer('siege', later).text.join(' ')).toContain('It has Siege built in.');
  const one = withIron();
  one.view.units = [soldier(one, { id: 901 })];
  expect(answer('siege', { ...one, orders: [{ type: 'UpgradeSiege', unit: 901 }] }).text.at(-1)).toContain('equips Siege when the turn ends');
});

it.each(['Iron', 'room'])('a soldier waiting in the queue for %s is not one in training', (need) => {
  const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' }, spearman: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
  const { c, city } = oneCity(pikeman, spearman);
  c.view.units = [];
  const [waits, other] = city.detail!.options;
  Object.assign(waits, need === 'Iron' ? { resource_blocker: 'Needs 10 Iron: you have 0. How to earn Iron.', supply_need: 'Iron' } : { no_room: true });
  city.detail!.production_queue = [pikeman];
  if (need === 'Iron') {
    const free = answer('siege', c);
    expect(free.text.join(' ')).toContain('You can train these now: Spearman.');
    expect(free.text.join(' ')).toContain(`Train a Spearman in ${city.name}.`);
    expect(free.text.join(' ')).not.toContain('Reisläufer');
    expect(free.show?.ring).toEqual({ kind: 'control', name: 'build', value: itemKey(spearman) });
    // One free behind the one that waits can be put first.
    city.detail!.production_queue = [pikeman, spearman];
    expect(answer('siege', c).show?.ring).toEqual({ kind: 'control', name: 'build', value: itemKey(spearman) });
  }
  // Nothing can start: say what the soldier waits for.
  city.detail!.production_queue = [pikeman];
  city.detail!.options = [waits];
  const stuck = answer('siege', c);
  expect(stuck.text.join(' ')).toContain(need === 'Iron' ? `The Reisläufer in ${city.name} is waiting for Iron.` : 'is waiting for room to appear.');
  expect(stuck.show).toBeUndefined();
  // An active one is in training, whatever a refused order asked for.
  city.detail!.options = [waits, other];
  Object.assign(city.detail!, { producing: spearman, production_queue: [] });
  const refused = answer('siege', { ...c, orders: [{ type: 'SetProduction', city: city.id, item: pikeman }], errors: [{ index: 0, message: 'No' }] as never });
  expect(refused.text.join(' ')).toContain(`${city.name} is training a Spearman.`);
});

it('promises no Iron and no start: it says what Siege and the soldier take', () => {
  const pikeman: ProductionItem = { kind: 'Unit', unit: 'Pikeman' };
  const { c, city } = oneCity(pikeman);
  c.view.units = [];
  Object.assign(city.detail!.options[0], { supply_need: 'Iron' });
  c.view.stockpiles = [stockRow('Iron', 10)];
  const says = (extra: Partial<AskContext> = {}) => answer('siege', { ...c, ...extra });
  const price = 'That costs 10 Iron. A Reisläufer costs 10 as well.';
  // The same price before and after the build is chosen, whatever it replaces.
  expect(says().text.join(' ')).toContain(`Train a Reisläufer in ${city.name}. Then select it in your territory and choose Siege. ${price}`);
  const chosen = says({ orders: [{ type: 'SetProduction', city: city.id, item: pikeman }] });
  expect(chosen.text.join(' ')).toContain(`${city.name} is training a Reisläufer.`);
  expect(chosen.text.join(' ')).toContain(price);
  expect(chosen.next[0]).toBe('iron');
  // Waiting in the queue: another city may take the Iron first, so it is only in the queue.
  city.detail!.production_queue = [pikeman];
  const queued = says();
  expect(queued.text.join(' ')).toContain(`The Reisläufer in ${city.name} is first in its queue.`);
  expect(queued.text.join(' ')).not.toMatch(/training|You can train/);
  expect(queued.show).toBeUndefined();
});

it('names a soldier whose card shows, not one folded under the newer one in the queue', () => {
  const [spearman, phalangite, archer] = (['Spearman', 'Phalangite', 'Archer'] as const).map((unit): ProductionItem => ({ kind: 'Unit', unit }));
  const { c, city } = oneCity(spearman, phalangite, archer);
  c.view.units = [];
  city.detail!.production_queue = [phalangite];
  const ring = (item: ProductionItem) => ({ kind: 'control', name: 'build', value: itemKey(item) });
  expect(answer('siege', c).show?.ring).toEqual(ring(archer));
  // Blocked, the newer one no longer leads its line: the Spearman does.
  city.detail!.options[1] = { ...city.detail!.options[1], resource_blocker: 'Needs 10 Iron: you have 0. How to earn Iron.', supply_need: 'Iron' };
  expect(answer('siege', c).show?.ring).toEqual(ring(spearman));
  // Only a folded one could start: say what is next instead of pointing at a card that is not there.
  city.detail!.options = [city.detail!.options[0], { ...city.detail!.options[1], resource_blocker: null, supply_need: null }];
  expect(answer('siege', c).show).toBeUndefined();
  expect(answer('siege', c).text.at(-1)).toContain('is first in its queue.');
});

it('says where else Iron comes from: the market, a deal, or a trade for the Inca', () => {
  const c = cities();
  c.view.stockpiles = [stockRow('Iron', 10)];
  c.view.market = [{ kind: 'Iron', q: 0, buy_price: 480, sell_price: 320, can_sell: 10 }];
  c.view.diplomacy.deals = true;
  expect(answer('iron', c).text.at(-1)).toBe('You can also buy it at the world market in Trade, or from another empire in a deal.');
  delete c.view.market;
  expect(answer('iron', c).text.at(-1)).toBe('You can also buy it in a deal with another empire.');
  c.view.players.find((p) => p.id === c.view.me)!.faction = 'Inca';
  expect(answer('iron', c).text.at(-1)).toBe('You can also trade for it in a deal with another empire.');
});

it('tells the Celts to hire a soldier for Siege, and where (#5295)', () => {
  const c = cities(), v = c.view, city = v.cities.find((x) => x.owner === v.me)!;
  v.units = []; v.research.known = ['Mathematics', 'BronzeWorking'];
  v.economy.gold = 200;
  for (const x of v.cities) if (x.detail) { x.detail.options = []; x.detail.producing = null; x.detail.production_queue = []; }
  v.hire = { sites: [{ at: city.pos, soldier_at: city.pos, capital: true }], soldiers: [{ unit: 'Spearman', gold: 80 }] };
  const home = answer('siege', c);
  expect(home.text.join(' ')).toContain('You can hire these now: Spearman.');
  expect(home.text.join(' ')).toContain(`Hire a Spearman at ${city.name}.`);
  expect(home.show!.ring).toEqual({ kind: 'control', name: 'hire', value: 'Spearman' });
  v.hire.sites = [{ at: { q: city.pos.q + 2, r: city.pos.r }, soldier_at: city.pos }];
  expect(answer('siege', c).show!.label).toBe('Show me the camp');
  v.hire.sites = [];
  const none = answer('siege', c).text.join(' ');
  expect(none).toContain('No camp is near your cities.');
  expect(none).not.toContain('train');
});

it('never recommends training or hiring horse-mounted units for Siege (#5384)', () => {
  const horse: ProductionItem = { kind: 'Unit', unit: 'Horseman' };
  const cav: ProductionItem = { kind: 'Unit', unit: 'Cavalry' };
  const spear: ProductionItem = { kind: 'Unit', unit: 'Spearman' };
  const c = withIron(), city = c.view.cities.find((x) => x.owner === c.view.me && x.detail)!;
  c.view.cities = [city];
  c.view.units = [];
  city.detail!.producing = null;
  city.detail!.production_queue = [];
  city.detail!.options = [horse, cav, spear].map((item) => ({ item, cost: 80, turns: 4, blocker: null, resource_blocker: null, no_room: false }) as never);
  const res = answer('siege', c);
  const joined = res.text.join(' ');
  expect(joined).toContain('You can train these now: Spearman.');
  expect(joined).not.toContain('Horseman');
  expect(joined).not.toContain('Cavalry');
  expect(res.show?.ring).toEqual({ kind: 'control', name: 'build', value: itemKey(spear) });
});
