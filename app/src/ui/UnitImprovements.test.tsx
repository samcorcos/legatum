// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot } from 'react-dom/client';
import { expect, it, vi } from 'vitest';
import { FixtureClient } from '../test/fixtureEngine';
import { tileIndex } from '../hex';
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
