import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { distance, hexEq, neighbors } from '../hex';
import { forecastModel } from '../forecastModel';
import { plannedRoute } from '../movePreview';
import { clearUnitOrder } from '../orders';
import { previewPath } from '../path';
import { assaultFixture } from '../test/assaultFixture';
import { coreFixture } from '../test/coreFixture';
import { idxOf, refreshVision, spawnUnit } from '../test/fixtureEngine';
import type { Hex, Order } from '../types';
import { Game } from '../wasm-pkg/legatum.js';
import { WasmClient } from '../wasmClient';
import { advisorWhy } from '../ui/advisorModel';
import { assaultAlongside, battleRouteRisk, useBattlePreview, type BattlePreview } from './battlePreview';

function attack(position: 'city' | 'field' = 'city', column?: { march?: boolean; fallen?: boolean; third?: Hex; bent?: boolean; savedStrict?: boolean }) {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = position !== 'city' ? { q: open.pos.q - 1, r: open.pos.r - 1 } : open.pos;
  const guard = fixture.units.find((u) => u.id === garrison)!;
  guard.pos = target;
  if (position === 'city') {
    fixture.cities.find((c) => c.id === open.city)!.hp = column?.fallen ? 0 : 10;
    guard.hp = column?.fallen ? 45 : 35;
  }
  const route = fixture.units.find((u) => u.id === open.second)!;
  route.pos = { ...open.pos, r: open.pos.r - 1 };
  if (column) {
    const rear = fixture.units.find((u) => u.id === open.first)!;
    rear.pos = { q: route.pos.q + (column.bent ? 1 : 0), r: route.pos.r - 1 };
    if (column.savedStrict != null) {
      Object.assign(rear, { goto: target, path: [route.pos, target], path_stop_on_block: column.savedStrict });
    }
    if (column.march) route.goto = { q: route.pos.q + 1, r: route.pos.r - 1 };
  } else {
    route.goto = target;
  }
  if (route.goto) route.path = [route.goto];
  const third = column?.third && spawnUnit(fixture, 0, 'Spearman', column.third, false).id;
  return battle(game, target, third);
}

function battle({ fixture, open, garrison }: ReturnType<typeof assaultFixture>, target: Hex, third?: number) {
  const client = new WasmClient(Game);
  client.load(coreFixture(fixture));
  const view = client.view(0);
  const saved = view.units.find((u) => u.id === open.second)!;
  const move: Order = { type: 'MoveUnit', unit: open.first, to: target };
  function preview(id: number, orders: Order[], errors: { index: number }[] = []) {
    const unit = view.units.find((u) => u.id === id)!;
    let result!: BattlePreview;
    function Probe() {
      result = useBattlePreview(client, view, unit, target, 'normal', orders, 0, errors);
      return null;
    }
    renderToStaticMarkup(createElement(Probe));
    return result;
  }
  const follow: Order = { type: 'MoveUnitPath', unit: open.first, to: target, path: [saved.pos, target], stop_on_block: true };
  function card(id: number, orders: Order[]) {
    const { forecast, assault, partners, combined } = preview(id, orders);
    return forecastModel(forecast!, false, view, view.units.find((u) => u.id === id)!, target, orders, assault, partners, combined);
  }
  function play(orders: Order[]) {
    client.endTurn({ 0: orders, 1: [], 2: [] });
    const next = client.view(0);
    const hp = (id: number) => next.units.find((u) => u.id === id)?.hp ?? 0;
    return { hp, city: next.cities.find((c) => c.id === open.city)! };
  }
  return { client, view, open, garrison, saved, target, move, preview, follow, third, card, play };
}

it('reserves the automatic exit before counting attacks through that tile', () => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = open.pos;
  const at = (q: number, r: number) => ({ q: target.q + q, r: target.r + r });
  const front = fixture.units.find((u) => u.id === open.first)!;
  front.pos = at(0, -1);
  fixture.units.find((u) => u.id === open.second)!.pos = at(-2, 0);
  fixture.units.find((u) => u.id === garrison)!.hp = 45;
  fixture.cities.find((c) => c.id === open.city)!.hp = 10;
  const third = spawnUnit(fixture, 0, 'Spearman', at(1, 0), false).id;
  // Switzerland is at Peace. The only free way out leads onto the second Spearman's approach.
  const via = at(-1, 0);
  for (const r of fixture.diplomacy!.relations) if (r.a === 2 || r.b === 2) r.state = 'Peace';
  for (const h of [front.pos, ...neighbors(front.pos)]) {
    if (!hexEq(h, target) && !hexEq(h, via)) fixture.owner[idxOf(fixture, h)] = 2;
  }
  refreshVision(fixture);
  const { view, card, play } = battle(game, target);
  expect(view.units.find((u) => u.id === front.id)!.exit_path).toEqual([via]);
  const orders: Order[] = [
    { type: 'MoveUnitPath', unit: open.second, to: target, path: [via, target], stop_on_block: true },
    { type: 'MoveUnit', unit: third, to: target },
  ];
  const forecast = card(third, orders);
  const { hp, city } = play(orders);
  expect(hp(open.second)).toBe(100);
  expect(hp(garrison)).toBeGreaterThan(0);
  expect(forecast.hpAfter).toBe(hp(third));
  expect(forecast.assault).toMatchObject({
    attacks: 1, garrison: { hp_after: hp(garrison) }, capture_chance: city.owner === 0 ? 100 : 0,
  });
});

it('matches capture, garrison and both losses with one new charge and one saved route (#5010)', () => {
  const { client, view, open, garrison, saved, target, move, preview } = attack();
  const losses = [open.first, saved.id].map((id) => {
    // Hover the new attack before ordering it, then check the other unit after ordering it.
    const orders = id === open.first ? [] : [move];
    const { forecast, assault, partners } = preview(id, orders);
    expect(assault).toMatchObject({ attacks: 2, capture_chance: 100, garrison: { hp_after: 0 } });
    const unit = view.units.find((u) => u.id === id)!;
    const card = forecastModel(forecast!, false, view, unit, target, orders, assault, partners);
    expect(card.counterText).toContain(`1 other unit also attacks, so you share the counterattack: ${assault!.reply} health`);
    return { id, hp: unit.hp - card.taken };
  });
  client.endTurn({ 0: [move], 1: [], 2: [] });
  const next = client.view(0);
  expect(next.cities.find((c) => c.id === open.city)?.owner).toBe(0);
  expect(next.units.some((u) => u.id === garrison)).toBe(false);
  for (const { id, hp } of losses) expect(next.units.find((u) => u.id === id)?.hp).toBe(hp);
});

it('replaces a saved route only when the unit gives it up, and restores it on cancellation', () => {
  const { view, open, saved, target, preview } = attack();
  const unit = saved.id;
  const alongside = (orders: Order[], refused = false) =>
    assaultAlongside(view, open.first, target, orders, refused ? [{ index: 0 }] : []);
  const partner = [{ unit, mode: 'Melee' }];
  const skip: Order[] = [{ type: 'SkipUnit', unit }];
  expect(alongside(skip)).toEqual([]);
  expect(alongside(clearUnitOrder(skip, unit))).toEqual(partner);
  expect(alongside([{ type: 'MoveUnit', unit, to: target }])).toEqual(partner);
  expect(alongside([{ type: 'RenameUnit', unit, name: 'Guard' }])).toEqual(partner);
  expect(alongside([{ type: 'PromoteUnit', unit, perk: 'Shock' }])).toEqual(partner);
  const actions: Order[] = [
    { type: 'MoveUnit', unit, to: saved.pos }, { type: 'UpgradeUnit', unit }, { type: 'Pillage', unit },
    { type: 'UpgradeSiege', unit }, { type: 'SleepUnit', unit }, { type: 'SleepUnit', unit, until_healed: true },
  ];
  for (const action of actions) {
    expect(alongside([action])).toEqual([]);
    expect(alongside([action], true)).toEqual(partner);
  }
  expect(alongside([{ type: 'RangedAttack', unit, target }], true)).toEqual([]);
  saved.goto = null;
  const refused = preview(open.first, [{ type: 'MoveUnit', unit, to: target }], [{ index: 0 }]);
  expect(refused.assault?.attacks).toBe(1);
  expect(refused.partners).toBe(0);
});

it('checks saved steps even beside the city, with movement promotions and owner visibility', () => {
  const { view, open, saved, target } = attack();
  const alongside = (orders: Order[] = []) => assaultAlongside(view, open.first, target, orders);
  saved.path = [];
  expect(alongside()).toHaveLength(1);
  const step = (q: number, r: number): Hex => ({ q: target.q + q, r: target.r + r });
  saved.path = [step(1, -2), step(1, -1), target];
  expect(alongside()).toEqual([]);
  saved.pos = step(0, -3);
  saved.path = [step(0, -2), step(0, -1), target];
  expect(alongside()).toEqual([]);
  saved.promotion_choices = ['Vanguard', 'Shock'];
  expect(alongside([{ type: 'PromoteUnit', unit: saved.id, perk: 'Vanguard' }])).toHaveLength(1);
  saved.path = [target];
  saved.pos = step(0, -1);
  saved.owner = 1;
  expect(alongside()).toEqual([]);
  saved.owner = view.me;
  saved.military = false;
  expect(alongside()).toEqual([]);
});

it('pools a charge when a field enemy stands on the saved destination', () => {
  const { client, open, saved, preview, move, garrison } = attack('field');
  const { combined, partners } = preview(open.first, []);
  expect(combined?.attacks.map((a) => a.unit).sort()).toEqual([open.first, saved.id].sort());
  expect(partners).toBe(0);
  client.endTurn({ 0: [move], 1: [], 2: [] });
  const next = client.view(0);
  expect(next.units.find((u) => u.id === garrison)?.hp).toBe(combined!.hp_after);
  for (const a of combined!.attacks) {
    expect(next.units.find((u) => u.id === a.unit)?.hp).toBe(a.hp - a.damage_to_attacker);
  }
});

for (const march of [false, true]) {
  it(`charges alone when the rear route is blocked in the field (prior march: ${march})`, () => {
    const { open, saved, target, preview, garrison, follow, card, play } = attack('field', { march });
    const orders = [follow];
    expect(preview(saved.id, orders).combined).toBeNull();
    const front = card(saved.id, orders);
    expect(front).toMatchObject({ counterText: null, taken: 34, hpAfter: 66, defAfter: 73 });
    const { hp } = play([...orders, { type: 'MoveUnit', unit: saved.id, to: target }]);
    expect(hp(garrison)).toBe(front.defAfter);
    expect(hp(saved.id)).toBe(front.hpAfter);
    expect(hp(open.first)).toBe(100);
  });

  it.each([false, true])(`the city holds behind a blocked column (prior march: ${march}, fallen: %s)`, (fallen) => {
    const { open, saved, target, garrison, follow, card, play } = attack('city', { march, fallen });
    const front = card(saved.id, [follow]);
    expect(front.counterText).toBeNull();
    expect(front.assault).toMatchObject({ attacks: 1, capture_chance: 0, garrison: { hp_after: fallen ? 13 : 8 } });
    expect(front.headline.title).not.toContain('capture');
    expect(front.taken).toBe(fallen ? 28 : 18);
    const { hp, city } = play([follow, { type: 'MoveUnit', unit: saved.id, to: target }]);
    expect(city.owner).toBe(1);
    expect(hp(garrison)).toBe(front.assault!.garrison!.hp_after);
    expect(hp(saved.id)).toBe(front.hpAfter);
    expect(hp(open.first)).toBe(100);
  });
}

it('drops the blocked partner even while the city reply is pending and the front has a move queued', () => {
  const { saved, target, follow, preview, view } = attack('city', {});
  const orders: Order[] = [follow, { type: 'MoveUnit', unit: saved.id, to: { q: 11, r: 5 } }];
  const { forecast, partners } = preview(saved.id, orders);
  const pending = forecastModel(forecast!, false, view, saved, target, orders, null, partners);
  expect(pending.counterText).toBeNull();
  expect(pending.taken).toBe(18);
});

it('counts two direct city attacks but leaves the blocked third unit out', () => {
  const { open, saved, target, follow, third, card, play } = attack('city', { march: true, third: { q: 9, r: 7 } });
  const orders: Order[] = [follow, { type: 'MoveUnit', unit: saved.id, to: target }];
  const other = card(third!, orders);
  expect(other.assault).toMatchObject({ attacks: 2, capture_chance: 100 });
  expect(other.counterText).toContain('1 other unit');
  const { hp, city } = play([...orders, { type: 'MoveUnit', unit: third!, to: target }]);
  expect(city.owner).toBe(0);
  expect(hp(third!)).toBe(other.hpAfter);
  expect(hp(open.first)).toBe(100);
});

it('counts the rear attack when the front leaves and a second unit walks up to the city', () => {
  const { saved, target, follow, third, card, play, open } = attack('city', { march: true, third: { q: 8, r: 7 } });
  const other = card(third!, [follow]);
  expect(other.assault).toMatchObject({ attacks: 2, capture_chance: 100 });
  const { hp, city } = play([follow, { type: 'MoveUnit', unit: third!, to: target }]);
  expect(city.owner).toBe(0);
  expect(hp(open.first)).toBeLessThan(100);
  expect(hp(third!)).toBe(other.hpAfter);
  expect(hp(saved.id)).toBe(100);
});

it('an ordinary move attacks directly instead of taking the blocked waypoint', () => {
  const { open, saved, target, move, card, play, garrison } = attack('field', {});
  const front = card(saved.id, [move]);
  expect(front.counterText).toContain('share the counterattack: 17 health');
  const { hp } = play([move, { type: 'MoveUnit', unit: saved.id, to: target }]);
  expect(hp(saved.id)).toBe(front.hpAfter);
  expect(hp(open.first)).toBe(83);
  expect(hp(garrison)).toBe(front.defAfter);
});

for (const strict of [false, true]) {
  it.each([false, true])(`replans an ordinary city route around the front, but stops a Shift route (strict: ${strict}, saved: %s)`, (standing) => {
    const { open, saved, target, follow, garrison, view, card, preview, play } = attack('city', { bent: true, savedStrict: standing ? strict : undefined });
    const rear = { ...follow, stop_on_block: strict };
    const march: Order = { type: 'MoveUnit', unit: saved.id, to: target };
    const orders = standing ? [] : [rear];
    const why = advisorWhy(rear, view, undefined, view.units.find((u) => u.id === rear.unit), undefined, [march]);
    expect(why).toContain(strict ? 'attacks when it arrives' : 'This attacks');
    expect(preview(saved.id, orders).partners).toBe(0);
    const front = card(saved.id, orders);
    expect(front.counterText).toBeNull();
    expect(front.assault).toMatchObject({ attacks: strict ? 1 : 2, capture_chance: strict ? 0 : 100 });
    expect(front.hpAfter).toBe(82);
    const later = card(open.first, [...orders, march]);
    const { hp, city } = play([...orders, march]);
    expect(city.owner).toBe(strict ? 1 : 0);
    expect(hp(garrison)).toBe(front.assault!.garrison!.hp_after);
    expect(hp(saved.id)).toBe(front.hpAfter);
    expect(hp(open.first)).toBe(later.hpAfter);
  });

  it(`follows the selected field detour, letting the rear attack through the vacated tile (strict: ${strict})`, () => {
    const { saved, open, target, follow, garrison, view, preview, card, play } = attack('field', {});
    const orders: Order[] = [
      { ...follow, stop_on_block: strict },
      { type: 'MoveUnitPath', unit: saved.id, to: target, path: [{ q: target.q + 1, r: target.r - 1 }, target], stop_on_block: true },
    ];
    const front = card(saved.id, orders);
    expect(front).toMatchObject({ hpAfter: 83, defAfter: 46 });
    const { risk } = plannedRoute(view, saved, target, orders, []);
    expect(risk?.unit.id).toBe(open.first);
    expect(battleRouteRisk(risk, saved.id, null, null)).toBe(risk);
    expect(battleRouteRisk(risk, saved.id, preview(saved.id, orders).combined, null)).toBeNull();
    const { hp } = play(orders);
    expect(hp(saved.id)).toBe(front.hpAfter);
    expect(hp(open.first)).toBe(83);
    expect(hp(garrison)).toBe(front.defAfter);
  });
}

it.each([true, false])('keeps only the first city attacker to claim a landing (same tile: %s)', (same) => {
  const { saved, target, follow, garrison, card, play } = attack('city', { bent: true });
  const via = same ? { q: target.q + 1, r: target.r - 1 } : { q: target.q - 1, r: target.r };
  const orders: Order[] = [
    { ...follow, stop_on_block: false },
    { type: 'MoveUnitPath', unit: saved.id, to: target, path: [via, target], stop_on_block: true },
  ];
  const front = card(saved.id, orders);
  const { hp, city } = play(orders);
  expect(hp(saved.id)).toBe(front.hpAfter);
  expect(hp(garrison)).toBe(front.assault!.garrison!.hp_after);
  expect(front.assault!.capture_chance).toBe(city.owner === 0 ? 100 : 0);
});

it.each([
  { three: false, shift: false },
  { three: false, shift: true },
  { three: true, shift: false },
  { three: true, shift: true },
])('matches a shared city approach ordered higher ID first (third attacker $three, Shift $shift)', ({ three, shift }) => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = open.pos;
  const at = (q: number, r: number) => ({ q: target.q + q, r: target.r + r });
  fixture.cities.find((c) => c.id === open.city)!.hp = three ? 80 : 40;
  fixture.units.find((u) => u.id === garrison)!.hp = 20;
  fixture.units.find((u) => u.id === open.first)!.pos = three ? at(-2, 0) : at(0, 2);
  fixture.units.find((u) => u.id === open.second)!.pos = three ? at(-1, -1) : at(1, 1);
  const ids = [open.second, open.first];
  if (three) ids.push(spawnUnit(fixture, 0, 'Spearman', at(2, -1), false).id);
  const { view, card, play, saved, preview } = battle(game, target);
  const orders: Order[] = [];
  for (const id of ids) {
    const unit = view.units.find((u) => u.id === id)!;
    const path = previewPath(view, unit.pos, target, orders, id, { avoidEnemyReach: true })!;
    if (orders.length < 2) expect(path).toEqual([three ? at(-1, 0) : at(0, 1), target]);
    orders.push({ type: 'MoveUnitPath', unit: id, to: target, path, stop_on_block: shift });
  }
  const { risk } = plannedRoute(view, saved, target, orders, []);
  expect(risk?.persistent).toBe(true);
  expect(battleRouteRisk(risk, saved.id, null, null)).toBe(risk);
  const { combined, assault } = preview(saved.id, orders);
  expect(battleRouteRisk(risk, saved.id, combined, assault)?.detour ?? false).toBe(!shift);
  const cards = ids.map((id) => card(id, orders));
  const { hp, city } = play(orders);
  expect(city.owner === 0).toBe(!shift);
  cards.forEach((model, i) => {
    expect(model.hpAfter).toBe(hp(ids[i]));
    expect(model.assault).toMatchObject({
      attacks: ids.length - Number(shift), garrison: { hp_after: hp(garrison) }, capture_chance: city.owner === 0 ? 100 : 0,
    });
  });
});

it('previews the route around a friend before the last field attack is ordered', () => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = { q: open.pos.q - 1, r: open.pos.r - 1 };
  const at = (q: number, r: number) => ({ q: target.q + q, r: target.r + r });
  Object.assign(fixture.units.find((u) => u.id === garrison)!, { pos: target, hp: 70 });
  fixture.units.find((u) => u.id === open.first)!.pos = at(1, -2);
  fixture.units.find((u) => u.id === open.second)!.pos = at(0, -1);
  const third = spawnUnit(fixture, 0, 'Spearman', at(-2, 0), false).id;
  const { view, card, play } = battle(game, target);
  const orders: Order[] = [
    { type: 'MoveUnit', unit: open.second, to: target },
    { type: 'MoveUnitPath', unit: third, to: target, path: [at(-1, 0), target] },
  ];
  const hover = card(open.first, orders);
  const path = previewPath(view, at(1, -2), target, orders, open.first, { avoidEnemyReach: true })!;
  expect(path).toEqual([at(1, -1), target]);
  const { hp } = play([...orders, { type: 'MoveUnitPath', unit: open.first, to: target, path }]);
  expect(hp(open.first)).toBe(100);
  expect(hover.hpAfter).toBe(hp(open.first));
  expect(hover.defAfter).toBe(hp(garrison));
});

it.each(['field', 'city'])('excludes a late %s attack when lower IDs claim both approaches', (position) => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = position === 'city' ? open.pos : { q: open.pos.q - 1, r: open.pos.r - 1 };
  const at = (q: number, r: number) => ({ q: target.q + q, r: target.r + r });
  fixture.units.find((u) => u.id === garrison)!.pos = target;
  fixture.units.find((u) => u.id === open.first)!.pos = at(-2, 0);
  fixture.units.find((u) => u.id === open.second)!.pos = at(-2, 2);
  const third = spawnUnit(fixture, 0, 'Spearman', at(-2, 1), false).id;
  const { card, play } = battle(game, target);
  const orders: Order[] = [open.first, third, open.second].map((unit) => ({
    type: 'MoveUnitPath', unit, to: target, path: [unit === open.first ? at(-1, 0) : at(-1, 1), target],
  }));
  const ids = position === 'city' ? [open.first, open.second, third] : [open.first, open.second];
  const cards = ids.map((id) => card(id, orders));
  const { hp } = play(orders);
  expect(hp(third)).toBe(100);
  cards.forEach((model, i) => {
    expect(model.hpAfter).toBe(hp(ids[i]));
    if (position === 'city') expect(model.assault).toMatchObject({ attacks: 2, garrison: { hp_after: hp(garrison) } });
    else expect(model.defAfter).toBe(hp(garrison));
  });
});

it('counts the second wave from two tiles away in the adjacent attacker’s forecast (#5138)', () => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = { q: 9, r: 6 };
  fixture.units = fixture.units.filter((u) => u.id !== open.first);
  Object.assign(fixture.units.find((u) => u.id === garrison)!, { pos: target, hp: 90 });
  fixture.units.find((u) => u.id === open.second)!.pos = { q: 8, r: 6 };
  const rear = spawnUnit(fixture, 0, 'Spearman', { q: 8, r: 5 }, false);
  const orders: Order[] = [rear.id, open.second].map((unit) => ({ type: 'MoveUnit', unit, to: target }));
  const { card, play } = battle(game, target);
  const forecast = card(open.second, orders);
  const { hp } = play(orders);
  expect(hp(garrison)).toBe(32);
  expect(forecast.defAfter).toBe(hp(garrison));
});

it.each((['MoveUnit', 'MoveUnitPath', 'saved'] as const).flatMap((mode) =>
  ['field', 'city'].map((position) => ({ mode, position })),
))('checks $position arrivals with $mode (#5138, #5157)', ({ mode, position }) => {
  const base = assaultFixture();
  const target = position === 'city' ? base.open.pos : { q: 9, r: 6 };
  const ring = neighbors(target);
  // Replay three draws from seed 5138. They cover separate approaches, two routes
  // through the front attacker, and a detour that claims the other unit's first step.
  for (const start of [3627096990, 2274068714, 3614311422]) {
    let seed = start;
    const pick = <T>(items: T[]) => {
      seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0;
      return items[Math.floor(seed / 2 ** 32 * items.length)];
    };
    const game = structuredClone(base);
    const { fixture, open, garrison } = game;
    const free = (h: Hex) => !fixture.cities.some((c) => hexEq(h, c.pos))
      && !fixture.units.some((u) => hexEq(h, u.pos));
    const guard = fixture.units.find((u) => u.id === garrison)!;
    guard.pos = target;
    guard.hp = 90;
    const front = fixture.units.find((u) => u.id === open.second)!;
    const rear = fixture.units.find((u) => u.id === open.first)!;
    front.pos = pick(ring.filter(free));
    const orders: Order[] = [];
    const others = [rear];
    if (pick([false, true])) others.push(spawnUnit(fixture, 0, 'Spearman', { q: 1, r: 5 }, false));
    for (const u of others) {
      const via = pick(ring.filter((h) => !fixture.cities.some((c) => hexEq(h, c.pos))
        && neighbors(h).some((n) => distance(n, target) === 2 && free(n))));
      u.pos = pick(neighbors(via).filter((h) => distance(h, target) === 2 && free(h)));
      const path = [via, target];
      if (mode === 'saved') Object.assign(u, { goto: target, path });
      else if (mode === 'MoveUnitPath') orders.push({ type: mode, unit: u.id, to: target, path });
      else orders.push({ type: mode, unit: u.id, to: target });
    }
    orders.push({ type: 'MoveUnit', unit: front.id, to: target });
    const { client, card, play } = battle(game, target);
    expect(client.validate(0, orders)).toEqual([]);
    const model = card(front.id, orders);
    const hover = card(front.id, orders.slice(0, -1));
    const rearCard = card(pick(others).id, orders);
    const { hp } = play(orders);
    if (position === 'city') {
      for (const forecast of [model, hover, rearCard]) {
        expect(forecast.assault?.garrison?.hp_after, `seed ${start}`).toBe(hp(garrison));
      }
      continue;
    }
    expect(hover.defAfter).toBe(hp(garrison));
    expect(rearCard.defAfter).toBe(hp(garrison));
    expect([model.defAfter, model.hpAfter], `seed ${start}`).toEqual([hp(garrison), hp(front.id)]);
  }
});

it.each([false, true])('reserves the approach of a hovered attacker that arrives too late (saved routes %s)', (saved) => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = { q: 9, r: 6 };
  const at = (q: number, r: number) => ({ q, r });
  fixture.units.find((u) => u.id === garrison)!.pos = target;
  const a = fixture.units.find((u) => u.id === open.first)!;
  const b = fixture.units.find((u) => u.id === open.second)!;
  const selected = spawnUnit(fixture, 0, 'Spearman', saved ? at(9, 4) : at(7, 6), false);
  const orders: Order[] = [];
  if (saved) {
    Object.assign(a, { pos: at(9, 5), goto: target, path: [target] });
    Object.assign(b, { pos: at(8, 6), goto: target, path: [target] });
    const last = spawnUnit(fixture, 0, 'Spearman', at(10, 4), false);
    Object.assign(last, { goto: target, path: [a.pos, target] });
  } else {
    a.pos = at(7, 7);
    b.pos = at(9, 5);
    for (const u of [b, a]) orders.push({ type: 'MoveUnit', unit: u.id, to: target });
  }
  const { card, play, view } = battle(game, target);
  const model = card(selected.id, orders);
  const path = previewPath(view, selected.pos, target, orders, selected.id, { avoidEnemyReach: true })!;
  const { hp } = play([...orders, { type: 'MoveUnitPath', unit: selected.id, to: target, path }]);
  expect(model.defAfter).toBe(hp(garrison));
});

it.each([false, true])('excludes the selected late city charge behind a friend (queued %s, #5157)', (queued) => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = open.pos;
  const rear = fixture.units.find((u) => u.id === open.first)!;
  rear.pos = { q: 8, r: 9 };
  fixture.units.find((u) => u.id === open.second)!.pos = { q: 9, r: 8 };
  const { view, preview, play } = battle(game, target);
  const orders: Order[] = [{ type: 'MoveUnitPath', unit: open.second, to: target, path: [target], stop_on_block: true }];
  const path = previewPath(view, rear.pos, target, orders, rear.id, { avoidEnemyReach: true })!;
  expect(path).toHaveLength(3);
  const played: Order[] = [...orders, queued ? { type: 'MoveUnit', unit: rear.id, to: target }
    : { type: 'MoveUnitPath', unit: rear.id, to: target, path }];
  const { assault } = preview(rear.id, queued ? played : orders);
  const { hp, city } = play(played);
  expect(hp(garrison)).toBe(96);
  expect(assault).toMatchObject({ attacks: 1, city_hp_after: city.hp, garrison: { hp_after: hp(garrison) } });
});

it('reserves the detour of an earlier saved charge when planning the next city approach (#5157)', () => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = open.pos;
  const front = fixture.units.find((u) => u.id === open.second)!;
  front.pos = { q: 9, r: 7 };
  const shared = { q: 9, r: 8 };
  Object.assign(fixture.units.find((u) => u.id === open.first)!, {
    pos: { q: 8, r: 8 }, goto: target, path: [front.pos, target],
  });
  const last = spawnUnit(fixture, 0, 'Spearman', { q: 9, r: 9 }, false);
  Object.assign(last, { goto: target, path: [shared, target] });
  const { preview, play } = battle(game, target);
  const { assault } = preview(front.id, []);
  const { hp } = play([{ type: 'MoveUnit', unit: front.id, to: target }]);
  expect(assault).toMatchObject({ attacks: 3, garrison: { hp_after: hp(garrison) } });
});

it.each([
  { route: 'drawn past an idle friend', saved: false, closed: -1, strict: false },
  { route: 'saved past an idle friend', saved: true, closed: -1, strict: false },
  { route: 'saved with a closed first step', saved: true, closed: 0, strict: false },
  { route: 'saved with a closed second step', saved: true, closed: 1, strict: false },
  { route: 'saved to stop at a closed border', saved: true, closed: 0, strict: true },
])('matches a field attack $route (#5194)', ({ saved, closed, strict }) => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = { q: 9, r: 6 }, via = { q: 10, r: 6 };
  fixture.units.find((u) => u.id === garrison)!.pos = target;
  fixture.units.find((u) => u.id === open.second)!.pos = { q: 8, r: 6 };
  const rear = fixture.units.find((u) => u.id === open.first)!;
  rear.pos = { q: 10, r: 5 };
  const path = [via, target];
  // A Horseman can still reach the defender after an open first step.
  if (closed === 1 || strict) {
    rear.kind = 'Horseman';
    rear.pos = { q: 12, r: strict ? 6 : 5 };
    path.unshift({ q: 11, r: rear.pos.r });
  }
  if (closed >= 0) {
    fixture.diplomacy!.relations.find((r) => r.a === 0 && r.b === 2)!.state = 'Peace';
    fixture.owner[idxOf(fixture, path[closed])] = 2;
  } else spawnUnit(fixture, 0, 'Spearman', via, false);
  const orders: Order[] = [{ type: 'MoveUnit', unit: open.second, to: target }];
  if (saved) Object.assign(rear, { goto: target, path, path_stop_on_block: strict });
  else orders.push({ type: 'MoveUnitPath', unit: rear.id, to: target, path });
  const { card, play, client, view } = battle(game, target);
  expect(client.validate(0, orders)).toEqual([]);
  if (closed >= 0) expect(view.tiles[idxOf(fixture, path[closed])].owner).toBe(2);
  const forecast = card(open.second, orders);
  const { hp } = play(orders);
  expect(hp(garrison)).toBe(strict ? 73 : 46);
  expect(forecast.defAfter).toBe(hp(garrison));
});

it.each([false, true])('keeps the Horseman behind a blocked approach (charging friend: %s, #5194)', (charging) => {
  const game = assaultFixture();
  const { fixture, open, garrison } = game;
  const target = { q: 9, r: 6 }, first = { q: 7, r: 8 }, second = { q: 8, r: 7 };
  fixture.units.find((u) => u.id === garrison)!.pos = target;
  fixture.units.find((u) => u.id === open.second)!.pos = { q: 8, r: 6 };
  Object.assign(fixture.units.find((u) => u.id === open.first)!, { kind: 'Horseman', pos: { q: 7, r: 9 } });
  const friend = spawnUnit(fixture, 0, 'Spearman', charging ? first : second, false);
  const orders: Order[] = [
    { type: 'MoveUnit', unit: open.second, to: target },
    { type: 'MoveUnitPath', unit: open.first, to: target, path: charging ? [first, second, target] : [{ q: 6, r: 9 }, first, second, target] },
  ];
  if (charging) {
    const other = spawnUnit(fixture, 1, 'Spearman', { q: 6, r: 8 }, false);
    orders.push({ type: 'MoveUnit', unit: friend.id, to: other.pos });
  }
  const { card, play, client } = battle(game, target);
  expect(client.validate(0, orders)).toEqual([]);
  const forecast = card(open.second, orders);
  const { hp } = play(orders);
  expect(hp(garrison)).toBe(73);
  expect(forecast.defAfter).toBe(hp(garrison));
});
