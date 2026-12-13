// @vitest-environment happy-dom
// A unit that walled-city fire is sure to destroy this turn (#1632): no order can save it, so it is
// not waiting for orders and its card leads with the red city-fire line alone. Lethal fire is computed
// by the WASM core (cityFireRoute.wasm.test.ts); a switch stands in for it here.
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
const fire = vi.hoisted(() => ({ unit: -1, saves: false }));
const LINE = 'Agra destroys this unit before anyone moves (−5 health).';
vi.mock('../cityFire', async (importOriginal) => {
  const m = await importOriginal<typeof import('../cityFire')>();
  return {
    ...m,
    cityFireIsLethal: (...a: Parameters<typeof m.cityFireIsLethal>) => a[1].id === fire.unit || m.cityFireIsLethal(...a),
    unitCityFireText: (...a: Parameters<typeof m.unitCityFireText>) => a[1].id === fire.unit ? LINE : m.unitCityFireText(...a),
    lethalCityName: (...a: Parameters<typeof m.lethalCityName>) => a[1].id === fire.unit ? 'Agra' : m.lethalCityName(...a),
    // Whether an upgrade saves it is forecast by the WASM core too (cityFireRoute.wasm.test.ts).
    upgradeSaves: (...a: Parameters<typeof m.upgradeSaves>) => a[1].id === fire.unit ? fire.saves : m.upgradeSaves(...a),
  };
});
import { UnitPanel } from './UnitPanel';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { nextUnitNeedingOrders, unitsNeedingOrders } from '../orders';
import { healSelected, skipSelected, sleepSelected, upgradeSelected } from '../commands';
import { hasRangedShot } from '../rangedTargets';
import { tileIndex } from '../hex';
import type { PlayerView, UnitView } from '../types';

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  fire.unit = -1;
  fire.saves = false;
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

async function game() {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  unit.hp = 5;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  return { view, unit };
}

/** Make the unit a Spearman whose upgrade to a Phalangite is legal now: Mathematics known, on its own land, Gold to pay. */
function legalUpgrade(view: PlayerView, unit: UnitView) {
  view.research.known = [...view.research.known, 'Mathematics'];
  view.tiles[tileIndex(unit.pos, view.width, view.height)]!.owner = view.me;
  view.economy.gold = 1000;
  Object.assign(unit, { kind: 'Spearman', upgrade_cost: 30, upgrade_to: 'Phalangite', upgrade_breakdown: { total: 30, parts: [['Base upgrade Gold', 30]] } });
}

it('a doomed unit is not waiting for orders and is never the next decision', async () => {
  const { view, unit } = await game();
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toContain(unit.id);
  fire.unit = unit.id;
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).not.toContain(unit.id);
  expect(nextUnitNeedingOrders(view, [], null)?.id).not.toBe(unit.id);
});

it('a doomed unit card leads with the city-fire line and offers no orders', async () => {
  const { view, unit } = await game();
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.textContent).toContain('Needs orders');
  expect(container.textContent).toContain('Skip this turn');
  fire.unit = unit.id;
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} />));
  const line = container.querySelector('[data-testid="unit-city-fire"]')!;
  expect(line.textContent).toContain(`${LINE} No order can save it.`);
  expect(line.getAttribute('role')).toBe('alert');
  expect(container.textContent).not.toContain('Needs orders');
  for (const label of ['Move', 'Heal', 'Fortify', 'Sleep', 'Skip this turn', 'Upgrade', 'Siege']) {
    expect([...container.querySelectorAll('button')].some((b) => b.textContent?.trim().startsWith(label))).toBe(false);
  }
  expect(container.querySelector('.primary')).toBeNull();
});

it('the phone row shows the city-fire line instead of orders', async () => {
  const { view, unit } = await game();
  fire.unit = unit.id;
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} No order can save it.`);
  expect(container.querySelectorAll('button').length).toBe(0);
});

/** The same game with the unit made an Archer and a barbarian Spearman beside it in sight: a legal shot. */
async function archerGame() {
  const g = await game();
  const { view, unit } = g;
  Object.assign(unit, { kind: 'Archer', ranged: 25, range: 2, moves_left: 2, occupation_lock: null });
  const at = { q: unit.pos.q + 1, r: unit.pos.r };
  const tile = view.tiles[tileIndex(at, view.width, view.height)]!;
  Object.assign(tile, { visible: true, terrain: 'Plains' });
  const enemy: UnitView = { ...unit, id: 9999, owner: 255, kind: 'Spearman', pos: at, ranged: 0, range: 0 };
  view.units = [...view.units.filter((u) => !(u.pos.q === at.q && u.pos.r === at.r)), enemy];
  return { ...g, enemy };
}

it.each([
  ['Archer', 'Ranged Attack', 'Move'],
  ['Cataphract', 'Move or attack', 'Ranged Attack'], // Mongol Keshig
] as const)('%s offers both legal orders with the same lead on the peek and full card', async (kind, first, second) => {
  const { view, unit } = await archerGame();
  unit.kind = kind;
  for (const peek of [true, false]) {
    act(() => root.render(<UnitPanel unit={unit} view={view} peek={peek} />));
    const primary = container.querySelectorAll('button.primary');
    expect(primary).toHaveLength(1);
    expect(primary[0]!.textContent).toContain(first);
    if (peek) expect([...container.querySelectorAll('button')].slice(0, 2).map((b) => b.textContent)).toEqual([first, second]);
  }
});

// Ranged attacks land together with walled-city fire (core battle.rs `resolve_ranged`; its test
// city_shots_choose_lowest_hp_then_id_once_and_resolve_simultaneously checks that a killed Archer still shoots).
it('a doomed unit with a legal shot still asks, and its card leads with Ranged Attack alone', async () => {
  const { view, unit } = await archerGame();
  expect(hasRangedShot(view, unit)).toBe(true);
  fire.unit = unit.id;
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toContain(unit.id);
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-city-fire"]')?.textContent).toContain(`${LINE} This unit's shot still lands.`);
  expect(container.textContent).toContain('Needs orders');
  const primary = container.querySelectorAll('button.primary');
  expect(primary.length).toBe(1);
  expect(primary[0]!.textContent).toContain('Ranged Attack');
  for (const label of ['Move', 'Heal', 'Fortify', 'Sleep', 'Skip this turn']) {
    expect([...container.querySelectorAll('button')].some((b) => b.textContent?.trim().startsWith(label))).toBe(false);
  }
});

it('the phone row shows the city-fire line and the shot', async () => {
  const { view, unit } = await archerGame();
  fire.unit = unit.id;
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} This unit's shot still lands.`);
  const buttons = [...container.querySelectorAll('button')];
  expect(buttons.map((b) => b.textContent)).toEqual(['Ranged Attack']);
  expect(buttons[0]!.classList.contains('primary')).toBe(true);
});

it('with no legal shot a doomed Archer is skipped like any other unit', async () => {
  const cases: ((g: Awaited<ReturnType<typeof archerGame>>) => void)[] = [
    ({ view, enemy }) => { view.units = view.units.filter((u) => u.id !== enemy.id); },
    ({ enemy, unit }) => { enemy.pos = { q: unit.pos.q + 3, r: unit.pos.r }; },
    ({ view, enemy }) => { view.tiles[tileIndex(enemy.pos, view.width, view.height)]!.visible = false; },
    ({ unit }) => { unit.moves_left = 0; },
    ({ view, unit }) => { view.tiles[tileIndex(unit.pos, view.width, view.height)]!.terrain = 'Coast'; },
  ];
  for (const change of cases) {
    const g = await archerGame();
    change(g);
    expect(hasRangedShot(g.view, g.unit)).toBe(false);
    fire.unit = g.unit.id;
    expect(unitsNeedingOrders(g.view, []).map((u) => u.id)).not.toContain(g.unit.id);
    fire.unit = -1;
  }
});

it('the F, U, H and Space keys queue no order for a doomed unit; F names the city', async () => {
  const { view, unit } = await game();
  legalUpgrade(view, unit);
  fire.unit = unit.id;
  useGame.setState({ selection: { kind: 'unit', id: unit.id } });
  sleepSelected();
  expect(useGame.getState().error).toBe('Agra destroys this unit before anyone moves. No order can save it.');
  // U before Space: Space advances the selection.
  upgradeSelected();
  expect(useGame.getState().orders[0]).toEqual([]);
  healSelected();
  skipSelected();
  expect(useGame.getState().orders[0]).toEqual([]);
  fire.unit = -1;
  useGame.setState({ selection: { kind: 'unit', id: unit.id } });
  upgradeSelected();
  expect(useGame.getState().orders[0]).toEqual([{ type: 'UpgradeUnit', unit: unit.id }]);
});

// An upgrade resolves before the shot and can raise the unit's defense enough to survive it (core
// `unit_phases_before_cities`): then Upgrade is the one order left, and the unit still asks for orders.
it('a doomed unit an upgrade saves asks for orders, and its card leads with Upgrade alone', async () => {
  const { view, unit } = await game();
  legalUpgrade(view, unit);
  fire.unit = unit.id;
  fire.saves = true;
  expect(unitsNeedingOrders(view, []).map((u) => u.id)).toContain(unit.id);
  // Selected, so its card holds the turn's lead (unitCardLeads).
  useGame.setState({ selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-city-fire"]')?.textContent).toContain(`${LINE} Only an upgrade saves it.`);
  expect(container.textContent).toContain('Needs orders');
  const primary = container.querySelectorAll('button.primary');
  expect(primary.length).toBe(1);
  expect(primary[0]!.textContent).toContain('Upgrade');
  for (const label of ['Move', 'Heal', 'Fortify', 'Sleep', 'Skip this turn', 'Siege']) {
    expect([...container.querySelectorAll('button')].some((b) => b.textContent?.trim().startsWith(label))).toBe(false);
  }
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} Only an upgrade saves it.`);
  expect([...container.querySelectorAll('button')].map((b) => b.textContent)).toEqual(['Upgrade to Phalangite']);
  // Queued, the sheet keeps the line and the (pressed) Upgrade button, and no other order.
  useGame.setState({ orders: [[{ type: 'UpgradeUnit', unit: unit.id }]] });
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} The upgrade saves it.`);
  const queued = [...container.querySelectorAll('button')];
  expect(queued.map((b) => b.textContent)).toEqual(['Upgrade to Phalangite']);
  expect(queued[0]!.getAttribute('aria-pressed')).toBe('true');
});

it('U upgrades a doomed unit the upgrade saves; other keys say only an upgrade can save it', async () => {
  const { view, unit } = await game();
  legalUpgrade(view, unit);
  fire.unit = unit.id;
  fire.saves = true;
  useGame.setState({ selection: { kind: 'unit', id: unit.id } });
  sleepSelected();
  expect(useGame.getState().error).toBe('Agra destroys this unit before anyone moves. Only an upgrade saves it.');
  upgradeSelected();
  expect(useGame.getState().orders[0]).toEqual([{ type: 'UpgradeUnit', unit: unit.id }]);
});

// A ranged unit can have both a last shot and an upgrade that saves it: one order a turn, so it chooses.
// Upgrade leads (it keeps the unit); the shot stays offered; a queued choice sets the line.
it('a doomed ranged unit with a shot and a saving upgrade is offered both, Upgrade leading', async () => {
  const { view, unit } = await archerGame();
  view.research.known = [...view.research.known, 'Engineering'];
  view.tiles[tileIndex(unit.pos, view.width, view.height)]!.owner = view.me;
  view.economy.gold = 1000;
  Object.assign(unit, { upgrade_cost: 30, upgrade_to: 'CompositeArcher', upgrade_breakdown: { total: 30, parts: [['Base upgrade Gold', 30]] } });
  expect(hasRangedShot(view, unit)).toBe(true);
  fire.unit = unit.id;
  fire.saves = true;
  useGame.setState({ selection: { kind: 'unit', id: unit.id } });
  const label = (b: Element) => b.textContent?.trim() ?? '';
  // Full card.
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-city-fire"]')?.textContent).toContain(`${LINE} Upgrade to save it, or take a last shot.`);
  expect(container.textContent).toContain('Needs orders');
  const primary = [...container.querySelectorAll('button.primary')];
  expect(primary.length).toBe(1);
  expect(label(primary[0]!)).toContain('Upgrade');
  expect([...container.querySelectorAll('button')].some((b) => label(b).startsWith('Ranged Attack'))).toBe(true);
  // Phone short sheet.
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} Upgrade to save it, or take a last shot.`);
  let buttons = [...container.querySelectorAll('button')];
  expect(buttons.map(label)).toEqual(['Upgrade to Composite Archer', 'Ranged Attack']);
  expect(buttons.map((b) => b.classList.contains('primary'))).toEqual([true, false]);
  // Upgrade queued: its line, the pressed button, and no primary left on the sheet (the turn bar's Next leads).
  useGame.setState({ orders: [[{ type: 'UpgradeUnit', unit: unit.id }]] });
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} The upgrade saves it.`);
  buttons = [...container.querySelectorAll('button')];
  expect(buttons[0]!.getAttribute('aria-pressed')).toBe('true');
  expect(container.querySelector('button.primary')).toBeNull();
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} />));
  expect(container.querySelector('[data-testid="unit-city-fire"]')?.textContent).toContain(`${LINE} The upgrade saves it.`);
  // Shot queued instead: the line says the shot lands.
  useGame.setState({ orders: [[{ type: 'RangedAttack', unit: unit.id, target: { q: unit.pos.q + 1, r: unit.pos.r } }]] });
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} />));
  expect(container.querySelector('[data-testid="unit-city-fire"]')?.textContent).toContain(`${LINE} This unit's shot still lands.`);
  // ...and the phone keeps the doomed sheet: the line, both choices, the shot pressed, no primary.
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} peek />));
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} This unit's shot still lands.`);
  buttons = [...container.querySelectorAll('button')];
  expect(buttons.map(label)).toEqual(['Upgrade to Composite Archer', 'Ranged Attack']);
  expect(buttons[1]!.getAttribute('aria-pressed')).toBe('true');
  expect(container.querySelector('button.primary')).toBeNull();
  // No Gold: the upgrade can't be paid, so the shot leads again.
  useGame.setState({ orders: [[]] });
  view.economy.gold = 0;
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={{ ...view }} peek />));
  buttons = [...container.querySelectorAll('button')];
  expect(buttons.filter((b) => b.classList.contains('primary')).map(label)).toEqual(['Ranged Attack']);
  expect(container.querySelector('[data-testid="phone-city-fire"]')?.textContent).toBe(`${LINE} This unit's shot still lands.`);
});
