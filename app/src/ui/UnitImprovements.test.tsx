// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { tileIndex } from '../hex';
import { useGame } from '../store';
import { UnitImprovements, upgradeCheck } from './UnitImprovements';
import { stockRow } from '../test/stockFixture';

const MACHINES_SHORT = 'Needs 10 Machines: you have 4. +1 a turn, ready in 6 turns.';

it('shows the queued-spend balance for both land and Siege upgrades', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.siege_offer = { price: { total: 50, parts: [['Siege', 50]] }, blocker: null };
  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  try {
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={40} siegeGold={30}
      check={{ to: 'Phalangite', cost: 60, needs: [{ label: '60 Gold', met: false }], blocker: 'Needs 60 Gold (you have 40)', supplies: [] }}
      siegeBlocker="Needs 50 Gold (you have 30)" primary={null} />));
    const buttons = [...container.querySelectorAll<HTMLButtonElement>('.improve-row button.act')];
    expect(buttons).toHaveLength(2);
    expect(buttons.every((button) => button.disabled)).toBe(true);
    expect(container.textContent).toContain('Upgrade needs 60 Gold (you have 40)');
    expect(container.textContent).toContain('Siege needs 50 Gold (you have 30)');
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }
});

it('offers Remove Siege for equipped Siege at home only, and queues the order', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = structuredClone(client.view(0));
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  const tile = view.tiles[tileIndex(unit.pos, view.width, view.height)]!;
  unit.siege = true;
  unit.siege_offer = null;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  const row = (doomed = false) => {
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={0} siegeGold={0} check={null} primary={null} noSiege={doomed} />));
    return container.querySelector<HTMLButtonElement>('.improve-row button.act');
  };
  try {
    tile.owner = null;
    expect(row()).toBeNull();
    tile.owner = view.me;
    expect(row(true)).toBeNull();
    const button = row()!;
    expect(button.textContent).toContain('Remove Siege');
    expect(container.querySelector('.improve-cost')?.textContent).toBe('');
    act(() => button.click());
    expect(useGame.getState().orders[0]).toContainEqual({ type: 'RemoveSiege', unit: unit.id });
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }
});

it('counts what an earlier upgrade spends in the requirement list', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.upgrade_need = 'Iron';
  unit.upgrade_breakdown = { total: 60, parts: [['Upgrade', 60]] };
  view.research.known.push('Mathematics');
  view.tiles[tileIndex(unit.pos, view.width, view.height)].owner = view.me;
  view.stockpiles = [stockRow('Iron', 14)];
  expect(upgradeCheck(unit, view, 100)?.blocker).toBeNull();
  const check = upgradeCheck(unit, view, 100, [stockRow('Iron', 4, { income: 2 })]);
  expect(check?.blocker).toBe('Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
  expect(check?.needs.at(-1)).toEqual({ label: '10 Iron (you have 4 free)', met: false });
});

it('requires an own city for Inca Mit’a upgrades and allows them inside the city', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Inca', 'Rome', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Archer')!;
  view.research.known.push('Engineering');
  view.stockpiles = [stockRow('Iron', 10)];
  unit.upgrade_need = null;
  unit.upgrade_supply_blocker = null;
  unit.upgrade_breakdown = { total: 0, parts: [["Mit'a: free upgrade", 0]] };

  // Owned non-city tile: blocked with own-city message.
  const outsidePos = { q: city.pos.q + 1, r: city.pos.r };
  view.tiles[tileIndex(outsidePos, view.width, view.height)].owner = view.me;
  unit.pos = outsidePos;
  unit.upgrade_cost = null;
  const outside = upgradeCheck(unit, view, 0);
  expect(outside?.blocker).toBe('Units upgrade only in your own cities');
  expect(outside?.needs.find((n) => n.label === 'in your own city')?.met).toBe(false);

  // Standing inside an own city: free upgrade is unblocked.
  unit.pos = { ...city.pos };
  unit.upgrade_cost = 0;
  const inside = upgradeCheck(unit, view, 0);
  expect(inside?.blocker).toBeNull();
  expect(inside?.cost).toBe(0);
  expect(inside?.needs.find((n) => n.label === 'in your own city')?.met).toBe(true);

  // When inca_mita is ablated, ordinary territory check applies on the owned non-city tile.
  view.rule_experiments = { faction_rules_off: ['inca_mita'] };
  unit.pos = outsidePos;
  unit.upgrade_cost = 60;
  unit.upgrade_breakdown = { total: 60, parts: [['Base upgrade Gold', 60]] };
  const ablated = upgradeCheck(unit, view, 100);
  expect(ablated?.blocker).toBeNull();
  expect(ablated?.needs.find((n) => n.label === 'in your territory')?.met).toBe(true);
});

it('names the occupied outpost restriction instead of unmet territory in the multi-requirement checklist', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Switzerland', 'Germany', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  city.detail!.disposition = 'Occupied';
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.pos = { ...city.pos };
  unit.upgrade_need = 'Iron';
  unit.upgrade_supply_blocker = 'Needs 10 Iron: you have 0. How to earn Iron.';
  unit.upgrade_breakdown = { total: 60, parts: [['Upgrade', 60]] };
  view.research.known.push('Mathematics', 'IronWorking');
  view.tiles[tileIndex(unit.pos, view.width, view.height)].owner = view.me;
  view.stockpiles = [stockRow('Iron', 0)];

  const check = upgradeCheck(unit, view, 200)!;
  expect(check.blocker).toBe('Units cannot upgrade in an occupied outpost.');
  expect(check.needs.some((n) => n.label === 'in your territory')).toBe(false);
  expect(check.needs.find((n) => n.label === 'outside an occupied outpost')?.met).toBe(false);
  expect(check.needs.find((n) => n.label.startsWith('10 Iron'))?.met).toBe(false);
  // Limited wars: a city held until Peace is no outpost.
  city.occupied_from = 1;
  expect(upgradeCheck(unit, view, 200)!.blocker).toBe('Units cannot upgrade in an occupied city.');
  delete city.occupied_from;

  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  try {
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={200} siegeGold={200} check={check} primary={null} />));
    expect(container.textContent).toContain('outside an occupied outpost');
    expect(container.textContent).not.toContain('in your territory');
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }
});

it('honors engine upgrade_supply_blocker even when upgrade_need is null (Industry Machines)', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me)!;
  view.research.known.push('CompositeArmour');
  unit.kind = 'EarlyTank';
  unit.pos = { ...city.pos };
  unit.upgrade_to = 'MainBattleTank';
  unit.upgrade_need = null;
  unit.upgrade_cost = null;
  unit.upgrade_breakdown = { total: 160, parts: [['Base upgrade Gold', 160]] };
  unit.upgrade_supply_blocker = MACHINES_SHORT;

  const blocked = upgradeCheck(unit, view, 5000);
  expect(blocked?.blocker).toBe(MACHINES_SHORT);

  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  try {
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={5000} siegeGold={5000}
      check={blocked} primary={null} />));
    const button = container.querySelector<HTMLButtonElement>('.improve-row button.act');
    expect(button?.disabled).toBe(true);
    expect(container.textContent).toContain('Upgrade needs 10 Machines: you have 4. +1 a turn, ready in 6 turns.');
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }

  // Once the 10 Machines are there, the same 160 Gold upgrade is unblocked.
  unit.upgrade_supply_blocker = null;
  unit.upgrade_cost = 160;
  const ready = upgradeCheck(unit, view, 5000);
  expect(ready?.blocker).toBeNull();
  expect(ready?.cost).toBe(160);
});

it('lists Gold and each material when both are short, and enables the upgrade once both are there', async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me)!;
  view.research.known.push('CompositeArmour');
  view.stockpiles = [stockRow('Machines', 4, { income: 1 })];
  view.economy.gold = 0;
  Object.assign(unit, { kind: 'Cavalry', pos: { ...city.pos }, upgrade_to: 'MainBattleTank', upgrade_need: null, upgrade_supply_needs: ['Machines'],
    upgrade_cost: null, upgrade_breakdown: { total: 160, parts: [['Base upgrade Gold', 160]] }, upgrade_supply_blocker: MACHINES_SHORT });
  const short = upgradeCheck(unit, view, 0);
  expect(short?.blocker).toBe('Needs 160 Gold (you have 0)');

  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  const show = (gold: number, check: typeof short) => act(() => root.render(<UnitImprovements unit={unit} view={view} gold={gold} siegeGold={gold} check={check} primary={null} />));
  try {
    show(0, short);
    expect(container.querySelector<HTMLButtonElement>('.improve-row button.act')?.disabled).toBe(true);
    expect([...container.querySelectorAll('.act-needs .unmet')].map((el) => el.textContent?.trim())).toEqual([
      expect.stringContaining('160 Gold'), expect.stringContaining('10 Machines (you have 4 free)')]);

    view.stockpiles = [stockRow('Machines', 10)];
    Object.assign(unit, { upgrade_supply_blocker: null, upgrade_cost: 160 });
    show(5000, upgradeCheck(unit, view, 5000));
    expect(container.querySelector<HTMLButtonElement>('.improve-row button.act')?.disabled).toBe(false);
    expect(container.querySelector('.improve-cost')?.getAttribute('aria-label')).toBe('Costs 160 Gold and 10 Machines');
    expect(container.querySelector('.act-needs')).toBeNull();
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }
});
