import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { expect, it } from 'vitest';
import { forecastModel } from '../forecastModel';
import { clearUnitOrder } from '../orders';
import { assaultFixture } from '../test/assaultFixture';
import { coreFixture } from '../test/coreFixture';
import type { Hex, Order } from '../types';
import { Game } from '../wasm-pkg/legatum.js';
import { WasmClient } from '../wasmClient';
import { assaultAlongside, useBattlePreview, type BattlePreview } from './battlePreview';

function attack(position: 'city' | 'field' | 'column' = 'city') {
  const { fixture, open, garrison } = assaultFixture();
  const target = position !== 'city' ? { q: open.pos.q - 1, r: open.pos.r - 1 } : open.pos;
  const guard = fixture.units.find((u) => u.id === garrison)!;
  guard.pos = target;
  if (position === 'city') {
    fixture.cities.find((c) => c.id === open.city)!.hp = 10;
    guard.hp = 35;
  }
  const route = fixture.units.find((u) => u.id === open.second)!;
  route.pos = { ...open.pos, r: open.pos.r - 1 };
  if (position === 'column') {
    const rear = fixture.units.find((u) => u.id === open.first)!;
    rear.pos = { ...route.pos, r: route.pos.r - 1 };
    route.goto = { q: route.pos.q + 1, r: route.pos.r - 1 };
  } else {
    route.goto = target;
  }
  route.path = [route.goto];
  const client = new WasmClient(Game);
  client.load(coreFixture(fixture));
  const view = client.view(0);
  const saved = view.units.find((u) => u.id === route.id)!;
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
  return { client, view, open, garrison, saved, target, move, preview };
}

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
  expect(refused.partners).toEqual([]);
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
  expect(partners.map((p) => p.unit)).toEqual([saved.id]);
  client.endTurn({ 0: [move], 1: [], 2: [] });
  const next = client.view(0);
  expect(next.units.find((u) => u.id === garrison)?.hp).toBe(combined!.hp_after);
  for (const a of combined!.attacks) {
    expect(next.units.find((u) => u.id === a.unit)?.hp).toBe(a.hp - a.damage_to_attacker);
  }
});

it('keeps the front tile occupied when a charge replaces a saved march away', () => {
  const { client, open, saved, target, preview, garrison } = attack('column');
  const follow: Order = { type: 'MoveUnitPath', unit: open.first, to: target, path: [saved.pos, target] };
  const { combined, forecast } = preview(saved.id, [follow]);
  expect(combined).toBeNull();
  client.endTurn({ 0: [follow, { type: 'MoveUnit', unit: saved.id, to: target }], 1: [], 2: [] });
  const next = client.view(0);
  expect(next.units.find((u) => u.id === garrison)?.hp).toBe(forecast!.defender_hp - forecast!.expected_damage_to_defender);
  expect(next.units.find((u) => u.id === open.first)?.hp).toBe(100);
});
