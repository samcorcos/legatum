// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { tileIndex } from '../hex';
import { useGame } from '../store';
import { UnitImprovements, upgradeCheck } from './UnitImprovements';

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
      check={{ to: 'Phalangite', cost: 60, needs: [{ label: '60 Gold', met: false }], blocker: 'Needs 60 Gold (you have 40)', need: null }}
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
    expect(container.querySelector('.improve-cost')?.textContent).toBe('Frees 1 Iron');
    act(() => button.click());
    expect(useGame.getState().orders[0]).toContainEqual({ type: 'RemoveSiege', unit: unit.id });
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }
});

it('includes supply reserved by an earlier upgrade in the requirement list', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.upgrade_need = 'Iron';
  unit.upgrade_breakdown = { total: 60, parts: [['Upgrade', 60]] };
  view.research.known.push('Mathematics');
  view.tiles[tileIndex(unit.pos, view.width, view.height)].owner = view.me;
  view.supply = [{ resource: 'Iron', spare: 1 } as never];
  const check = upgradeCheck(unit, view, 100, new Map([['Iron', 1]]));
  expect(check?.blocker).toBe('No Iron to spare after your queued orders.');
  expect(check?.needs.find((need) => need.label.includes('Iron supply'))?.met).toBe(false);
});

it('requires an own city for Inca Mit’a upgrades and allows them inside the city', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Inca', 'Rome', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me && u.kind === 'Archer')!;
  view.research.known.push('Engineering');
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
  unit.upgrade_supply_blocker = 'Needs 1 Iron: you have none yet.';
  unit.upgrade_breakdown = { total: 60, parts: [['Upgrade', 60]] };
  view.research.known.push('Mathematics', 'IronWorking');
  view.tiles[tileIndex(unit.pos, view.width, view.height)].owner = view.me;
  view.supply = [{ resource: 'Iron', spare: 0 } as never];

  const check = upgradeCheck(unit, view, 200)!;
  expect(check.blocker).toBe('Units cannot upgrade in an occupied outpost.');
  expect(check.needs.some((n) => n.label === 'in your territory')).toBe(false);
  expect(check.needs.find((n) => n.label === 'outside an occupied outpost')?.met).toBe(false);
  expect(check.needs.find((n) => n.label.includes('Iron supply'))?.met).toBe(false);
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

it('honors engine upgrade_supply_blocker even when upgrade_need is null (Industry Machines shortage)', async () => {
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
  unit.upgrade_supply_blocker = 'Needs 1 Machines: build a working Factory for Steel.';

  const blocked = upgradeCheck(unit, view, 5000);
  expect(blocked?.blocker).toBe('Needs 1 Machines: build a working Factory for Steel.');
  expect(blocked?.needs.some((n) => !n.met && n.label.includes('Machines'))).toBe(true);

  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  try {
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={5000} siegeGold={5000}
      check={blocked} primary={null} />));
    const button = container.querySelector<HTMLButtonElement>('.improve-row button.act');
    expect(button?.disabled).toBe(true);
    expect(container.textContent).toContain('Upgrade needs 1 Machines: build a working Factory for Steel.');
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }

  // Once Coal/Factory supply returns, the same 160 Gold upgrade is unblocked.
  unit.upgrade_supply_blocker = null;
  unit.upgrade_cost = 160;
  const ready = upgradeCheck(unit, view, 5000);
  expect(ready?.blocker).toBeNull();
  expect(ready?.cost).toBe(160);
});

it.each([
  {
    name: 'Cavalry -> MainBattleTank with spare Oil',
    from: 'Cavalry' as const,
    to: 'MainBattleTank' as const,
    tech: 'CompositeArmour' as const,
    resource: 'Oil' as const,
  },
  {
    name: 'EarlyTank -> AutonomousArmour with spare Silicon',
    from: 'EarlyTank' as const,
    to: 'AutonomousArmour' as const,
    tech: 'AutonomousSystems' as const,
    resource: 'Silicon' as const,
  },
])('keeps spare $resource met and shows the Factory/Machines requirement when Gold is also short ($name)', async ({ from, to, tech, resource }) => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  const city = view.cities.find((c) => c.owner === view.me)!;
  const unit = view.units.find((u) => u.owner === view.me)!;
  view.economy.gold = 0;
  view.research.known.push(tech);
  view.supply = [
    { resource, revealed: true, revealed_by: tech, supplied: { total: 3, parts: [] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 3 },
    ...(view.supply ?? []).filter((s) => s.resource !== resource),
  ];
  unit.kind = from;
  unit.pos = { ...city.pos };
  unit.upgrade_to = to;
  unit.upgrade_need = resource;
  unit.upgrade_cost = null;
  unit.upgrade_breakdown = { total: 160, parts: [['Base upgrade Gold', 160]] };
  unit.upgrade_supply_blocker = 'Needs 1 Machines: build a working Factory for Steel.';

  const check = upgradeCheck(unit, view, 0);
  expect(check?.blocker).toBe('Needs 160 Gold (you have 0)');
  expect(check?.needs.find((n) => n.label === `${resource} supply: needs 1 spare, you have 3`)?.met).toBe(true);
  expect(check?.needs.find((n) => n.label === '1 Machines: build a working Factory for Steel')?.met).toBe(false);

  const container = document.body.appendChild(document.createElement('div'));
  const root = createRoot(container);
  try {
    // 1. Gold + Machines both unmet while raw Oil/Silicon is spare: checklist marks raw supply met and names Machines unmet.
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={0} siegeGold={0} check={check} primary={null} />));
    expect(container.querySelector<HTMLButtonElement>('.improve-row button.act')?.disabled).toBe(true);
    const metText = [...container.querySelectorAll('.act-needs .met')].map((el) => el.textContent).join(' ');
    const unmetText = [...container.querySelectorAll('.act-needs .unmet')].map((el) => el.textContent).join(' ');
    expect(metText).toContain(`${resource} supply: needs 1 spare, you have 3`);
    expect(unmetText).toContain('160 Gold');
    expect(unmetText).toContain('1 Machines: build a working Factory for Steel');

    // 2. Real raw resource shortage with low Gold: marks raw supply unmet and does not duplicate the refusal row.
    view.supply = [
      { resource, revealed: true, revealed_by: tech, supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 0 },
      ...(view.supply ?? []).filter((s) => s.resource !== resource),
    ];
    unit.upgrade_supply_blocker = `Needs 1 ${resource}: you have none yet.`;
    const rawShort = upgradeCheck(unit, view, 0);
    expect(rawShort?.needs.filter((n) => !n.met)).toHaveLength(2);
    expect(rawShort?.needs.find((n) => n.label === `${resource} supply: needs 1 spare, you have none`)?.met).toBe(false);
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={0} siegeGold={0} check={rawShort} primary={null} />));
    expect(container.querySelectorAll('.act-needs .unmet')).toHaveLength(2);
    expect(container.querySelector('.act-needs')?.textContent).toContain(`${resource} supply: needs 1 spare, you have none`);

    // 3. Restored Factory + raw supply + enough Gold: upgrade becomes enabled cleanly.
    view.supply = [
      { resource, revealed: true, revealed_by: tech, supplied: { total: 3, parts: [] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 3 },
      ...(view.supply ?? []).filter((s) => s.resource !== resource),
    ];
    unit.upgrade_supply_blocker = null;
    unit.upgrade_cost = 160;
    const restored = upgradeCheck(unit, view, 5000);
    expect(restored?.blocker).toBeNull();
    expect(restored?.needs.every((n) => n.met)).toBe(true);
    act(() => root.render(<UnitImprovements unit={unit} view={view} gold={5000} siegeGold={5000} check={restored} primary={null} />));
    expect(container.querySelector<HTMLButtonElement>('.improve-row button.act')?.disabled).toBe(false);
    expect(container.querySelector('.act-needs')).toBeNull();
  } finally {
    act(() => root.unmount());
    container.remove();
    vi.unstubAllGlobals();
  }
});
