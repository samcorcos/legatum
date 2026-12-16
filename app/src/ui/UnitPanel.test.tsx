// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { improvementReason, upgradeGain } from './UnitImprovements';
import { UnitPanel, disbandTip, unitLead, upgradeStepBreakdown, upgradeCheck } from './UnitPanel';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { tileIndex } from '../hex';
import type { PlayerView, UnitView } from '../types';
import { unitsNeedingOrders } from '../orders';
import { foundCitySelected, healBlocker, healForecast, upgradeSelected } from '../commands';

const shell = vi.hoisted(() => ({ on: false }));
vi.mock('../mobile/flag', () => ({ mobileShellOn: () => shell.on }));

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
  vi.clearAllTimers();
  vi.useRealTimers();
});

const NO_IRON = 'No Iron to spare: all 6 of your Iron are in use. Bring another Iron deposit inside your borders, or build a Mine on one for +1 Iron.';

/** A Spearman whose upgrade to Phalangite (Classical, Mathematics) costs 60 Gold and uses 1 Iron, with the requirements set as asked. */
async function spearman({ tech, owned, gold, spare = 3 }: { tech: boolean; owned: boolean; gold: number; spare?: number }) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const unit: UnitView = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.kind = 'Spearman';
  unit.upgrade_need = 'Iron';
  view.research.known = tech ? [...view.research.known, 'Mathematics'] : view.research.known.filter((t) => t !== 'Mathematics');
  view.tiles[tileIndex(unit.pos, view.width, view.height)].owner = owned ? view.me : null;
  view.economy.gold = gold;
  // Phalangite also uses 1 Iron while it exists (the Spearman uses none), so it needs one to spare.
  view.supply = [{ resource: 'Iron', revealed: true, revealed_by: 'IronWorking', supplied: { total: 6, parts: [['Iron near Home', 6]] }, used: { total: 6 - spare, parts: [] }, idle: [], held: [], spare }, ...(view.supply ?? []).filter((x) => x.resource !== 'Iron')];
  unit.upgrade_breakdown = { total: 60, parts: [['Base upgrade Gold', 60]] };
  // The engine reports null for every failure (tech, territory and Gold alike).
  unit.upgrade_cost = tech && owned && gold >= 60 && spare >= 1 ? 60 : null;
  // The core words the supply refusal; the panel compacts only recognized supply messages.
  unit.upgrade_supply_blocker = spare < 1 ? NO_IRON : null;
  return { view, unit, client };
}

it.each([
  [{ tech: false, owned: true, gold: 500 }, 'Needs Mathematics', ['Mathematics ✗', 'in your territory ✓', '60 Gold ✓', 'Iron supply: needs 1 spare, you have 3 ✓']],
  [{ tech: true, owned: false, gold: 500 }, 'Units upgrade only in your territory', ['Mathematics ✓', 'in your territory ✗', '60 Gold ✓', 'Iron supply: needs 1 spare, you have 3 ✓']],
  // The playtest bug: owned territory, the tech, 59 Gold used to say "Only inside your territory".
  [{ tech: true, owned: true, gold: 59 }, 'Needs 60 Gold (you have 59)', ['Mathematics ✓', 'in your territory ✓', '60 Gold ✗', 'Iron supply: needs 1 spare, you have 3 ✓']],
  [{ tech: true, owned: true, gold: 60 }, null, ['Mathematics ✓', 'in your territory ✓', '60 Gold ✓', 'Iron supply: needs 1 spare, you have 3 ✓']],
  // The supply comes after the Gold, as in the engine.
  [{ tech: true, owned: true, gold: 60, spare: 0 }, NO_IRON, ['Mathematics ✓', 'in your territory ✓', '60 Gold ✓', 'Iron supply: needs 1 spare, you have none ✗']],
  // Idle users make the spare negative: never "you have -2" (8.9.16 review).
  [{ tech: true, owned: true, gold: 60, spare: -2 }, NO_IRON, ['Mathematics ✓', 'in your territory ✓', '60 Gold ✓', 'Iron supply: needs 1 spare, you have none ✗']],
])('names the exact upgrade blocker and every requirement (%o)', async (setup, blocker, needs) => {
  const { view, unit } = await spearman(setup);
  const check = upgradeCheck(unit, view, view.economy.gold)!;
  expect(check.blocker).toBe(blocker);
  expect(check.needs.map((n) => `${n.label} ${n.met ? '✓' : '✗'}`)).toEqual(needs);
});

it('says how much Gold a turn disbanding saves, from the engine', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view = client.view(0);
  // Turn 1: every own unit is in the free allowance or pays no upkeep, so the engine says 0.
  const own = view.units.filter((u) => u.owner === view.me);
  expect(own.length).toBeGreaterThan(0);
  expect(own.every((u) => u.disband_saves === 0)).toBe(true);
  expect(view.units.filter((u) => u.owner !== view.me).every((u) => u.disband_saves === undefined)).toBe(true);
  expect(disbandTip(0)).toBe('Remove this unit permanently. It costs no upkeep.');
  expect(disbandTip(3)).toBe('Remove this unit permanently. Saves 3 Gold a turn.');
  expect(disbandTip(undefined)).toBe('Remove this unit permanently.');
});

it('offers the newest researched upgrade for the summed step price', async () => {
  const { view, unit } = await spearman({ tech: true, owned: true, gold: 200 });
  view.research.known.push('Feudalism');
  unit.upgrade_to = 'Pikeman';
  unit.upgrade_steps = ['Phalangite', 'Pikeman'];
  unit.upgrade_breakdown = { total: 144, parts: [['Base upgrade Gold', 144]] };
  unit.upgrade_cost = 144;
  const check = upgradeCheck(unit, view, 200)!;
  expect(check.to).toBe('Pikeman');
  expect(check.cost).toBe(144);
});

const upgradeReason = (container: HTMLElement) => {
  const button = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Upgrade'))!;
  expect(button.disabled).toBe(true);
  return document.getElementById(button.getAttribute('aria-describedby')!.split(' ').find((id) => document.getElementById(id)?.classList.contains('act-reason'))!)!;
};

it.each([
  ['India', 5, 'Veteran, level 5'],
  ['Sparta', 6, 'Spartan Veteran, level 6'],
] as const)('uses one %s max-rank emblem in the unit panel', async (faction, level, label) => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
  view.players.find((p) => p.id === unit.owner)!.faction = faction;
  unit.level = level;
  unit.xp = level === 6 ? 318 : 226;
  unit.xp_next = null;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('.up-rank .rank-insignia')?.getAttribute('aria-label')).toBe(label);
  expect(container.querySelectorAll('.up-rank .rank-insignia g')).toHaveLength(level);
});

it('uses the same three-chevron badge below max rank', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
  unit.level = 3;
  unit.xp = 90;
  unit.xp_next = 150;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelectorAll('.up-rank .rank-insignia g')).toHaveLength(3);
});

it('shows one unmet requirement as a single sentence next to the button, not repeated as a checklist', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 59 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const reason = upgradeReason(container);
  expect(reason.textContent).toContain('Needs 60 Gold (you have 59)');
  expect(reason.querySelector('.act-needs')).toBeNull();
});

it('says why outside the borders, under the button and when U is pressed, and queues nothing', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: false, gold: 500 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(upgradeReason(container).textContent).toBe('Units upgrade only in your territory');
  upgradeSelected();
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState().error).toBe('Units upgrade only in your territory.');
});

it('says the territory rule once when it blocks both Upgrade and Siege', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: false, gold: 500 });
  unit.siege_offer = { price: { total: 30, parts: [] }, blocker: 'Siege is equipped only in your own territory' } as unknown as UnitView['siege_offer'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const lines = [...container.querySelectorAll('.improve-reason')].map((p) => p.textContent);
  expect(lines).toEqual(['Upgrade and Siege: only in your territory']);
});

it('queues the upgrade from the U key when every requirement is met', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500 });
  vi.spyOn(client, 'validate').mockReturnValue([]);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  upgradeSelected();
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'UpgradeUnit', unit: unit.id });
  expect(useGame.getState().error).toBeFalsy();
});

it('shows marked requirements beside the row when more than one is unmet', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 500, spare: 0 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const reason = upgradeReason(container);
  expect(reason.textContent).toContain('Mathematics');
  expect(reason.textContent).toContain('in your territory');
  const marks = [...reason.querySelectorAll('.act-needs .ui-mark[aria-label], .act-needs .not-met-mark')].map((m) => m.getAttribute('aria-label'));
  expect(marks).toEqual(['missing', 'done', 'done', 'missing']);
  expect(reason.querySelector('.resource-reason-link')?.textContent).toBe('Iron');
  const info = container.querySelector<HTMLButtonElement>('.improve-row .tip-info')!;
  act(() => info.click());
  // The Needs line under the row is the one place that lists them: the ⓘ card has the stats and the price.
  const card = document.getElementById(info.getAttribute('aria-controls')!)!.textContent;
  expect(card).not.toContain('Iron supply: needs 1 spare');
  expect(card).toContain('Upgrade cost');
});

it('puts Gold and supply costs beside the benefit, keeping the treasury forecast in details', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const row = container.querySelector('.improve-row')!;
  expect(row.querySelector('.improve-cost')!.getAttribute('aria-label')).toBe('Costs 60 Gold; uses 1 Iron');
  expect(row.querySelector('.improve-copy small')!.textContent).toMatch(/\+\d+ Strength/);
  expect(row.querySelector('.improve-supply [data-amount="Iron"]')).not.toBeNull();
  expect(row.querySelector('.improve-supply .amt-iron .amt-n')?.textContent).toBe('1');
  expect(row.querySelector('.improve-supply .amt-iron .amt-icon')).not.toBeNull();
});

it('shares one Iron reason between Upgrade and Siege and links both disabled controls to it', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500, spare: 0 });
  unit.siege_offer = { price: { total: 160, parts: [] }, blocker: `Siege: ${NO_IRON[0].toLowerCase()}${NO_IRON.slice(1)}` };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const reasons = container.querySelectorAll('.improve-reason');
  expect(reasons).toHaveLength(1);
  expect(reasons[0].textContent).toBe('Upgrade and Siege need 1 Iron. Your 6 Iron are all in use: bring another Iron deposit inside your borders, or build a Mine on one (+1 Iron).');
  expect(reasons[0].querySelector('.resource-reason-link')?.getAttribute('aria-label')).toBe('Open Iron supply');
  const buttons = [...container.querySelectorAll<HTMLButtonElement>('.improve-row button.act')];
  expect(buttons.length).toBeGreaterThan(0);
  buttons.forEach((button) => {
    expect(button.disabled).toBe(true);
    expect(button.getAttribute('aria-describedby')).toContain(reasons[0].id);
  });
});

it('does not compact unrelated engine refusals or call reserved/idle supply in use', async () => {
  const { view } = await spearman({ tech: true, owned: true, gold: 500, spare: 0 });
  expect(improvementReason('Units upgrade only in your territory', 'Iron', view)).toBe('Units upgrade only in your territory');
  view.supply![0].held = ['Forge in Kyoto'];
  expect(improvementReason(NO_IRON, 'Iron', view)).toContain('reserved for construction');
  view.supply![0].idle = ['Pikeman'];
  expect(improvementReason(NO_IRON, 'Iron', view)).toContain('You are already 1 Iron short: bring another Iron deposit inside your borders, or build a Mine on one (+1 Iron).');
  expect(improvementReason(`Siege: ${NO_IRON[0].toLowerCase()}${NO_IRON.slice(1)}`, 'Iron', view)).toMatch(/^Siege needs 1 Iron\. You are already 1 Iron short: /);
  // No supply at all: a Mine helps only on a deposit, so the deposit is the only step named.
  view.supply![0] = { ...view.supply![0], supplied: { total: 0, parts: [] }, used: { total: 0, parts: [] }, idle: [], held: [], spare: 0 };
  const none = improvementReason('Needs 1 Iron: you have none yet. Bring an Iron deposit inside your borders, or build a Mine on one for +1 Iron.', 'Iron', view);
  expect(none).toBe('Upgrade needs 1 Iron. You have no Iron: bring an Iron deposit inside your borders.');
  expect(none).not.toContain('Mine');
});

it('computes promotion-aware upgrade gains and preserves a lost bow in the visible effect', async () => {
  const { unit } = await spearman({ tech: true, owned: true, gold: 500 });
  unit.strength = 20; unit.level = 2; unit.ranged = 0;
  expect(upgradeGain(unit, 'Sparta', 'Phalangite')).toBe('+4 Strength');
  unit.kind = 'Cataphract'; unit.ranged = 20;
  expect(upgradeGain(unit, 'Mongols', 'Knight')).toContain('Loses its bow');
});

it('says a unit short of its supply is idle, fights weaker, and shows the strength it fights with', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
  unit.unsupplied = 'Iron';
  unit.strength = 36;
  unit.level = 0;
  unit.unsupplied_loss = 9;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-unsupplied"]')!.textContent!.trim()).toBe('Idle: you are short of Iron. It fights 25% weaker until supply returns.');
  expect(container.querySelector('[data-testid="unit-strength-idle"]')!.textContent).toBe('27');
  expect(container.querySelector('[data-testid="unit-strength-was"]')!.textContent).toBe('was 36: no Iron');
});

it('an unsupplied unit with no loss from the core shows its strength unchanged', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
  unit.strength = 36; unit.level = 0;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-strength-idle"]')).toBeNull();
});

it('prices an upgrade one line per step, each with its own faction part', () => {
  const b = upgradeStepBreakdown({ total: 164, parts: [['Base upgrade Gold', 60], ['Faction', 20], ['Base upgrade Gold', 84]] }, 'Spearman', ['Phalangite', 'Pikeman'], 'Byzantium');
  expect(b.parts.map(([, v]) => v)).toEqual([80, 84]);
  expect(b.parts[0][0]).toMatch(/^Spearman → /);
  expect(b.total).toBe(164);
});

it('prices the whole path as one line when a free step leaves no part to split on', () => {
  const b = upgradeStepBreakdown({ total: 84, parts: [['Base upgrade Gold', 84]] }, 'Spearman', ['Phalangite', 'Pikeman'], 'India');
  expect(b.parts).toHaveLength(1);
  expect(b.parts[0][1]).toBe(84);
});

it.each(['Spearman', 'Pikeman', 'Musketman', 'Archer'] as const)(
  'describes Sparta %s health from the core wound-immunity data', async (kind) => {
    const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
    view.players.find((p) => p.id === unit.owner)!.faction = 'Sparta';
    unit.kind = kind;
    unit.hp = 50;
    useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
    act(() => root.render(<UnitPanel unit={unit} view={view} />));
    const health = container.querySelector<HTMLElement>('.up-stat')!;
    act(() => health.click());
    const tip = document.getElementById(health.getAttribute('aria-describedby')!)!;
    expect(tip.textContent).toContain(kind === 'Archer'
      ? 'Strength drops by 1 per 10 health lost'
      : 'Sparta infantry ignore wound strength penalties');
  },
);

it('Fortify persists visibly with its keyboard hint, and Skip is the only other idle order', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  unit.hp = 70; unit.fortify = 6; unit.standing_order = 'Sleep';
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const button = (label: string) => [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith(label));
  expect(button('Fortify')!.getAttribute('aria-pressed')).toBe('true');
  expect(button('Fortify')!.textContent).toContain('F');
  expect(button('Fortify')!.closest('.act-wrap')?.classList.contains('primary')).toBe(false);
  expect(button('Skip this turn')!.closest('.act-wrap')?.classList.contains('primary')).toBe(false);
  expect(container.textContent).toContain('Resting defence +6');
  expect(container.textContent).toContain('Fortified until woken');
  expect(button('Wake')).toBeUndefined();
  act(() => button('Skip this turn')!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SkipUnit', unit: unit.id }]);
});

it('a unit locked in a captured city says it is the garrison once, and offers no Move, Ranged Attack, Auto-fire, Disband, Fortify or Skip', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  const city = view.cities.find((c) => c.owner === view.me)!;
  unit.pos = city.pos;
  unit.ranged = 20;
  unit.range = 2;
  unit.occupation_lock = (view.me + 1) as typeof unit.occupation_lock;
  unit.standing_order = 'Sleep';
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const labels = [...container.querySelectorAll<HTMLButtonElement>('button.act')].map((b) => b.textContent ?? '');
  expect(container.querySelectorAll('[data-testid="occupation-lock"]')).toHaveLength(1);
  expect(container.querySelector('[data-testid="occupation-lock"]')!.textContent).toMatch(/^\s*Garrisoning .+: holding the city down until Peace with /);
  expect(container.querySelector('[data-testid="occupation-lock-note"]')!.textContent).toMatch(/people will not accept your rule while .+ still fights\. This unit cannot leave, shoot, or disband\.$/);
  expect(container.textContent).not.toContain('Needs orders');
  for (const label of ['Move', 'Ranged Attack', 'Auto-fire', 'Disband', 'Fortify', 'Skip', 'Auto-explore']) expect(labels.some((l) => l.startsWith(label)), label).toBe(false);
  expect(container.textContent!.match(/holding/g)).toHaveLength(1);
});

it('Heal rests a damaged unit like Fortify, shows its rate and turns to full, and returns it to the queue by itself', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  unit.hp = 55;
  // The core validates the order against its own copy of the unit, so wound that one too.
  client.debugState().units.find((u) => u.id === unit.id)!.hp = 55;
  unit.resting_heal = { total: 20, parts: [['Home territory', 20]] };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const button = (label: string) => [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith(label))!;
  const heal = button('Heal');
  expect(heal.disabled).toBe(false);
  expect(heal.textContent).toContain('H');
  expect(heal.getAttribute('aria-pressed')).toBe('false');
  expect(heal.querySelector('.action-icon')).not.toBeNull();
  // The tooltip gives the rate where it stands and the turns to full (45 HP at 20 a turn: 3).
  act(() => heal.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SleepUnit', unit: unit.id, until_healed: true }]);
  expect(button('Heal').getAttribute('aria-pressed')).toBe('true');
  expect(button('Heal').classList.contains('active')).toBe(true);
  expect(button('Heal').querySelector('.action-check')).not.toBeNull();
  expect(button('Fortify').getAttribute('aria-pressed')).toBe('false');
  expect(button('Fortify').querySelector('.action-check')).toBeNull();
  expect(container.querySelector('.up-status')?.textContent).toContain('Healing until full');
  expect(unitsNeedingOrders(view, useGame.getState().orders[0]).some((u) => u.id === unit.id)).toBe(false);
  // The order is on the unit once resolved: still pressed, still out of the queue.
  unit.standing_order = 'Heal';
  useGame.setState({ orders: [[]] });
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={view} />));
  expect(button('Heal').getAttribute('aria-pressed')).toBe('true');
  expect(container.querySelector('.up-status')?.textContent).toContain('Healing');
  expect(unitsNeedingOrders(view, []).some((u) => u.id === unit.id)).toBe(false);
  // Fortify replaces it, and Skip does too.
  act(() => button('Fortify').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SleepUnit', unit: unit.id }]);
});

it('the Heal tooltip names the rate and the turns to full', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  unit.hp = 55;
  unit.resting_heal = { total: 20, parts: [['Home territory', 20]] };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const heal = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Heal'))!;
  expect(healForecast(unit)).toBe('Heals 20 health a turn in your territory: full in 3 turns.');
  act(() => heal.focus());
  const tip = document.getElementById(heal.getAttribute('aria-describedby')!.split(' ')[0])!;
  expect(tip.textContent).toContain('Heals 20 health a turn in your territory: full in 3 turns.');
  unit.resting_heal = { total: 0, parts: [['Closed foreign territory', 0]] };
  expect(healForecast(unit)).toBeNull();
  expect(healBlocker(unit)).toContain('nothing heals here');
  unit.hp = 100;
  expect(healBlocker(unit)).toContain('full health');
});

it('Heal is offered only to a damaged unit, and where nothing heals it is off with the reason under the row', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  const heal = () => [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Heal'));
  unit.hp = 100;
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={view} />));
  expect(heal()).toBeUndefined();
  // Closed foreign land heals nothing: the button is off and the reason sits right under the row.
  unit.hp = 60;
  unit.resting_heal = { total: 0, parts: [['Closed foreign territory', 0]] };
  act(() => root.render(<UnitPanel unit={{ ...unit }} view={view} />));
  expect(heal()!.disabled).toBe(true);
  const reason = container.querySelector('[data-testid="heal-blocked"]')!;
  expect(reason.textContent).toContain('nothing heals here');
  expect(heal()!.getAttribute('aria-describedby')).toBe(reason.id);
  act(() => heal()!.click());
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('offers the auto-fire toggle to a ranged city garrison and queues its setting', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  unit.kind = 'Archer'; unit.ranged = 12; unit.range = 2;
  view.cities.push({ id: 99, owner: view.me, pos: unit.pos, name: 'Home', detail: null } as PlayerView['cities'][number]);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const button = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Auto-fire from city'))!;
  expect(button).toBeDefined();
  act(() => button.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetAutoFire', unit: unit.id, enabled: true }]);
});

it('civilians say Wait while a Scout leads with Auto-explore and a Settler with Found City', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
  for (const kind of ['Scout', 'Settler'] as const) {
    const u = { ...unit, kind, military: kind === 'Scout' };
    act(() => root.render(<UnitPanel unit={u} view={view} />));
    const primaries = [...container.querySelectorAll('.actions .act-wrap.primary')].map((el) => el.textContent);
    expect(primaries).toHaveLength(1);
    expect(primaries[0]).toMatch(kind === 'Scout' ? /^Auto-explore/ : /^Found City/);
    expect([...container.querySelectorAll<HTMLButtonElement>('button.act')].some((b) => b.textContent?.startsWith('Sleep'))).toBe(true);
  }
});

it('a military unit has Auto-explore (E) as a secondary action, a Settler has none', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  const explore = () => [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Auto-explore'));
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(unit.military).toBe(true);
  expect(explore()).toBeDefined();
  expect(explore()!.closest('.act-wrap')?.classList.contains('primary')).toBe(false);
  expect(container.querySelector('.actions .act-wrap.primary')?.textContent).not.toMatch(/^Auto-explore/);
  expect([...container.querySelectorAll<HTMLButtonElement>('button.act')].some((b) => b.textContent?.startsWith('Fortify'))).toBe(true);
  act(() => explore()!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SetAutomation', unit: unit.id, automation: 'Explore' }]);
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect([...container.querySelectorAll<HTMLButtonElement>('button.act')].some((b) => b.textContent?.startsWith('Stop auto-explore'))).toBe(true);
  const settler = { ...unit, kind: 'Settler' as const, military: false };
  act(() => root.render(<UnitPanel unit={settler} view={view} />));
  expect(explore()).toBeUndefined();
});

// A hurt unit on auto-explore rests before it explores again: the card says so instead of a bare Auto-exploring.
it('an auto-exploring unit says when it is healing first and offers no Heal', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  for (const [hp, text] of [[100, 'Auto-exploring'], [60, 'Auto-exploring: healing first']] as const) {
    act(() => root.render(<UnitPanel unit={{ ...unit, hp, automation: 'Explore' }} view={view} />));
    expect(container.textContent).toContain(text);
    if (hp === 100) expect(container.textContent).not.toContain('healing first');
    // Auto-explore heals by itself: no Heal button or its hint while it does.
    expect([...container.querySelectorAll('button')].some((b) => b.textContent?.startsWith('Heal'))).toBe(false);
    expect(container.querySelector('[data-testid="heal-blocked"]')).toBeNull();
    expect(container.textContent).not.toContain('Rest here');
  }
  act(() => root.render(<UnitPanel unit={{ ...unit, hp: 60, automation: null }} view={view} />));
  expect([...container.querySelectorAll('button')].some((b) => b.textContent?.startsWith('Heal'))).toBe(true);
});

it('shows Sparta Fortify enabled at the ordinary rest-heal rate', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 60 });
  view.players.find((p) => p.id === unit.owner)!.faction = 'Sparta';
  unit.hp = 40;
  unit.resting_heal = { total: 20, parts: [['Home territory', 20]] };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const fortify = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Fortify'))!;
  expect(fortify.disabled).toBe(false);
  expect(fortify.closest('.act-wrap')?.classList.contains('blocked') ?? false).toBe(false);
  expect(container.querySelector('.up-hints')?.textContent ?? '').toContain('heal up to 20 health');
});

it('shows resting defence only with a current bonus, inside the panel instead of floating notes', async () => {
  const { view, unit } = await spearman({ tech: false, owned: true, gold: 60 });
  useGame.setState({ orders: [[]], errors: [[]], seat: 0 });
  unit.fortify = 0;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('.up-resting')).toBeNull();
  unit.fortify = 3;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('.up-head .up-resting')?.textContent).toBe('Resting defence +3');
  expect(container.querySelector('.up-hints')?.textContent).not.toContain('Resting defence');
});

it('Fortify takes a unit out of the order cycle and Skip, an order of its own, wakes it before resolving', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 60 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const button = (label: string) => [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith(label))!;
  act(() => button('Fortify').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SleepUnit', unit: unit.id }]);
  expect(button('Fortify').getAttribute('aria-pressed')).toBe('true');
  expect(unitsNeedingOrders(view, useGame.getState().orders[0]).some((u) => u.id === unit.id)).toBe(false);
  act(() => button('Skip this turn').click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'SkipUnit', unit: unit.id }]);
  expect(button('Fortify').getAttribute('aria-pressed')).toBe('false');
});

/** After founding the capital, stand a Settler (the Spearman, relabelled in the view) at `offset` from it. */
async function settlerNearCapital(offset: { q: number; r: number }) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  await client.endTurn({});
  const view: PlayerView = structuredClone(client.view(0));
  const capital = view.cities.find((c) => c.owner === view.me)!;
  const unit: UnitView = { ...view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!, kind: 'Settler', military: false,
    pos: { q: capital.pos.q + offset.q, r: capital.pos.r + offset.r } };
  view.units = view.units.map((u) => (u.id === unit.id ? unit : u));
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  return { view, unit, capital };
}

it('keeps only the city reason in the phone peek and the full advice in the expanded sheet', async () => {
  const { view, unit, capital } = await settlerNearCapital({ q: 0, r: 0 });
  capital.name = 'St. Louis';
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  const found = container.querySelector<HTMLButtonElement>('button[aria-describedby="phone-found-blocked"]')!;
  expect(found.disabled).toBe(true);
  expect(document.getElementById('phone-found-blocked')?.textContent).toBe('St. Louis already stands here');
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.textContent).toContain('St. Louis already stands here. Move it to a tile at least 3 tiles away. The Best spot is a good choice.');
});

it('keeps the Roman melee promotion blocker short in the phone peek and full in the expanded sheet', async () => {
  const { view, unit } = await settlerNearCapital({ q: 3, r: 0 });
  const me = view.players.find((p) => p.id === view.me)!;
  me.faction = 'Rome';
  unit.kind = 'Spearman';
  unit.level = 0;
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  const found = container.querySelector<HTMLButtonElement>('button[aria-describedby="phone-found-blocked"]')!;
  expect(found.disabled).toBe(true);
  expect(document.getElementById('phone-found-blocked')?.textContent).toBe('Needs promotion');
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.textContent).toContain('Fight until this melee unit earns its first promotion.');
});

it('disables Found City where a known city is too close, says why beside the button, and issues no order', async () => {
  const { view, unit, capital } = await settlerNearCapital({ q: 2, r: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const found = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Found City'))!;
  expect(found.disabled).toBe(true);
  const reason = document.getElementById(found.getAttribute('aria-describedby')!)!;
  expect(reason.textContent).toBe(`Too close to ${capital.name}: cities must be at least 3 tiles apart.`);
  // The B key goes through the same command: still no order, and the same reason as a notice.
  foundCitySelected();
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(useGame.getState().error).toBe(`Too close to ${capital.name}: cities must be at least 3 tiles apart.`);
  // The phone's pinned action row carries the same reason.
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  const phone = [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.startsWith('Found City'))!;
  expect(phone.disabled).toBe(true);
  expect(document.getElementById(phone.getAttribute('aria-describedby')!)!.textContent).toBe(`Too close to ${capital.name}`);
});

it('disables Found City at an explored site blocked only by an unseen city, without naming it', async () => {
  const { view, unit } = await settlerNearCapital({ q: 4, r: 0 });
  const tile = view.tiles[tileIndex(unit.pos, view.width, view.height)];
  Object.assign(tile, { explored: true, terrain: 'Plains', owner: null });
  view.city_gap_blocked = [unit.pos];
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const found = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Found City'))!;
  expect(found.disabled).toBe(true);
  expect(document.getElementById(found.getAttribute('aria-describedby')!)?.textContent)
    .toBe('Too close to another city to found one here');
  foundCitySelected();
  expect(useGame.getState().orders[0]).toEqual([]);
});

it('keeps Found City available where the site looks legal from what the player knows', async () => {
  const { view, unit } = await settlerNearCapital({ q: 4, r: 0 });
  const i = tileIndex(unit.pos, view.width, view.height);
  view.tiles[i] = { ...view.tiles[i], owner: null, terrain: 'Plains', explored: true };
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const found = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Found City'))!;
  expect(found.disabled).toBe(false);
  expect(container.querySelector('.act-reason')).toBeNull();
  act(() => found.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'FoundCity', unit: unit.id }]);
});

it('shows the city upkeep when founding would add a paid city', async () => {
  const { view, unit, capital } = await settlerNearCapital({ q: 4, r: 0 });
  view.tiles[tileIndex(unit.pos, view.width, view.height)] = {
    ...view.tiles[tileIndex(unit.pos, view.width, view.height)], owner: null, terrain: 'Plains', explored: true,
  };
  view.cities.push(...Array.from({ length: 5 }, (_, i) => ({ ...capital, id: 100 + i })));
  view.added_city_upkeep = 7;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="found-city-upkeep"]')?.textContent)
    .toBe('City upkeep: −7 Gold a turn (7th city)');
  view.added_city_upkeep = 0;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="found-city-upkeep"]')).toBeNull();
});

it('hides the city upkeep on Roman melee units that cannot settle yet (#1873)', async () => {
  const { view, unit, capital } = await settlerNearCapital({ q: 4, r: 0 });
  view.players.find((p) => p.id === view.me)!.faction = 'Rome';
  view.tiles[tileIndex(unit.pos, view.width, view.height)] = {
    ...view.tiles[tileIndex(unit.pos, view.width, view.height)], owner: null, terrain: 'Plains', explored: true,
  };
  view.cities.push(...Array.from({ length: 5 }, (_, i) => ({ ...capital, id: 100 + i })));
  view.added_city_upkeep = 7;

  // Unpromoted Roman melee: cannot settle, so city upkeep is hidden on desktop and phone peek.
  unit.kind = 'Spearman'; unit.military = true; unit.level = 0; unit.hp = 100;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="found-city-upkeep"]')).toBeNull();
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  expect(container.querySelector('.prod-upkeep')).toBeNull();

  // Promoted but wounded: still cannot settle, so city upkeep stays hidden.
  unit.level = 1; unit.hp = 80;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="found-city-upkeep"]')).toBeNull();
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  expect(container.querySelector('.prod-upkeep')).toBeNull();

  // Promoted and at full health: ready to settle, so city upkeep appears.
  unit.hp = 100;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="found-city-upkeep"]')?.textContent)
    .toBe('City upkeep: −7 Gold a turn (7th city)');
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  expect(container.querySelector('.prod-upkeep')?.textContent)
    .toBe('City upkeep: −7 Gold a turn (7th city)');
});

it('lets a full-health Roman veteran found with no Gold and explains the unit cost', async () => {
  const { view, unit } = await settlerNearCapital({ q: 4, r: 0 });
  view.players.find((p) => p.id === view.me)!.faction = 'Rome';
  view.economy.gold = 0;
  unit.kind = 'Spearman'; unit.military = true; unit.level = 1; unit.hp = 100;
  const i = tileIndex(unit.pos, view.width, view.height);
  view.tiles[i] = { ...view.tiles[i], owner: null, terrain: 'Plains', explored: true };
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const found = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Found City'))!;
  expect(found.disabled).toBe(false);
  expect(found.getAttribute('title') ?? '').not.toMatch(/Gold|price/);
  act(() => found.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'FoundCity', unit: unit.id }]);
});

it('after the game ends the panel shows the unit but awaits no orders and offers no actions (8.9.4 review)', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.textContent).toContain('Needs orders');
  expect(container.querySelector('.actions')).not.toBeNull();
  const done: PlayerView = { ...view, finished: true, winner: view.team };
  act(() => root.render(<UnitPanel unit={unit} view={done} />));
  expect(container.textContent).not.toContain('Needs orders');
  expect(container.querySelector('.actions')).toBeNull();
  expect(container.textContent).toContain('Strength');
});


it.each(['upgrade', 'siege', 'move'] as const)('emphasizes exactly one useful action: %s', async (choice) => {
  const { view, unit, client } = await spearman({ tech: choice === 'upgrade', owned: true, gold: 500 });
  if (choice === 'siege') unit.siege_offer = { price: { total: 160, parts: [] }, blocker: null };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const primary = container.querySelectorAll<HTMLButtonElement>('button.primary');
  expect(primary).toHaveLength(1);
  expect(primary[0].textContent).toContain(choice === 'upgrade' ? 'Upgrade to' : choice === 'siege' ? 'Siege' : 'Move or attack');
  act(() => primary[0].click());
  if (choice === 'move') expect(useGame.getState().mode).toBe('move');
  else expect(useGame.getState().orders[0]).toContainEqual({ type: choice === 'upgrade' ? 'UpgradeUnit' : 'UpgradeSiege', unit: unit.id });
});

it('a unit standing in a city offers Open city, which selects the city in one click', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const unit = view.units.find((u) => u.owner === view.me && u.military)!;
  const city = view.cities.find((c) => c.owner === view.me) ?? view.cities[0];
  expect(city).toBeTruthy();
  unit.pos = { ...city.pos };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const line = container.querySelector('[data-testid="unit-open-city"]');
  expect(line?.textContent).toContain(`In ${city.name}`);
  act(() => (line!.querySelector('button') as HTMLButtonElement).click());
  expect(useGame.getState().selection).toEqual({ kind: 'city', id: city.id });
});

it('a unit outside any city has no Open city line', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const unit = view.units.find((u) => u.owner === view.me && !view.cities.some((c) => c.pos.q === u.pos.q && c.pos.r === u.pos.r))!;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-open-city"]')).toBeNull();
});

it('says why the upgrade stops short of the newest researched unit', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 200 });
  unit.upgrade_held_back = { to: 'Pikeman', need: 'Niter', reason: 'Needs 1 Niter: you have none yet.' };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const button = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Upgrade to Phalangite'))!;
  expect(button.disabled).toBe(false);
  // One quiet line under the upgrade row names the newer unit and the resource it needs.
  expect(container.querySelector('.upgrade-held-back')?.textContent).toBe('Pikeman needs Niter');
});

it('shows Harrying on pre-Modern mounted unit cards and descriptions, never on foot infantry or tanks', async () => {
  const { HARRYING_HEADLINE, HORSE_MOUNTED, UNIT_STATS } = await import('../data');
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });

  for (const kind of HORSE_MOUNTED) {
    const mounted: UnitView = { ...unit, kind };
    act(() => root.render(<UnitPanel unit={mounted} view={view} />));
    expect(container.querySelector('[data-testid="harrying-note"]')?.textContent).toBe(HARRYING_HEADLINE);
    expect(UNIT_STATS[kind].blurb).toMatch(/Harrying/i);
  }

  for (const kind of ['Spearman', 'Pikeman', 'Archer', 'EarlyTank', 'Tank', 'MainBattleTank'] as const) {
    const other: UnitView = { ...unit, kind };
    act(() => root.render(<UnitPanel unit={other} view={view} />));
    expect(container.querySelector('[data-testid="harrying-note"]')).toBeNull();
    expect(UNIT_STATS[kind].blurb).not.toMatch(/Harrying/i);
  }
});

it('shows inline A/B veteran promotion picker and queues PromoteUnit', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  unit.hp = 72;
  unit.level = 2;
  unit.xp = 50;
  unit.promotions = ['Bulwark'];
  unit.promotion_choices = ['HoldTheLine', 'Breacher'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));

  // Chosen perk pill renders under rank.
  expect(container.querySelector('[data-testid="unit-veteran-perks"]')?.textContent).toContain('Bulwark');

  // Inline A/B picker shows Tier 2 and both binary choices (promotion heal already happened on level-up).
  const picker = container.querySelector('[data-testid="veteran-promotion-picker"]');
  expect(picker?.textContent).toContain('Promotion · Tier 2');
  expect(picker?.textContent).not.toContain('+20 health');
  const choiceB = container.querySelector<HTMLButtonElement>('[data-testid="promote-choice-Breacher"]')!;
  expect(choiceB.textContent).toContain('Breacher');
  expect(choiceB.textContent).toContain('+20% attack vs cities');

  act(() => choiceB.click());
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'PromoteUnit', unit: unit.id, perk: 'Breacher' });
});

it('shows veteran name and inline rename only at level 3+, queues RenameUnit, and cancels cleanly on Escape', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  // Level 2: zero rename clutter.
  unit.level = 2;
  unit.name = null;
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-rename-btn"]')).toBeNull();
  expect(container.querySelector('[data-testid="unit-veteran-name"]')).toBeNull();

  // Level 3 with default veteran name: displays name and inline rename control.
  unit.level = 3;
  unit.name = '1st Legio';
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-veteran-name"]')?.textContent).toBe('1st Legio');
  const editBtn = container.querySelector<HTMLButtonElement>('[data-testid="unit-rename-btn"]')!;
  expect(editBtn).not.toBeNull();

  // Open inline editor and cancel with Escape (does not queue order).
  act(() => editBtn.click());
  const input = container.querySelector<HTMLInputElement>('[data-testid="unit-rename-input"]')!;
  expect(input.value).toBe('1st Legio');
  act(() => {
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  expect(container.querySelector('[data-testid="unit-rename-input"]')).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);

  // Open inline editor, type a new name, and submit -> queues RenameUnit.
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="unit-rename-btn"]')!.click());
  const input2 = container.querySelector<HTMLInputElement>('[data-testid="unit-rename-input"]')!;
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
  act(() => {
    setter.call(input2, '  Iron Cohort  ');
    input2.dispatchEvent(new Event('input', { bubbles: true }));
  });
  act(() => {
    container.querySelector<HTMLFormElement>('[data-testid="unit-rename-form"]')!
      .dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RenameUnit', unit: unit.id, name: 'Iron Cohort' });
  expect(container.querySelector('[data-testid="unit-veteran-name"]')?.textContent).toBe('Iron Cohort');
});

it('counts normalized Unicode scalar values in the rename editor so supplementary characters up to 32 are accepted', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  unit.level = 3;
  unit.name = '1st Legio';
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  act(() => container.querySelector<HTMLButtonElement>('[data-testid="unit-rename-btn"]')!.click());

  const input = container.querySelector<HTMLInputElement>('[data-testid="unit-rename-input"]')!;
  expect(input.hasAttribute('maxlength')).toBe(false);

  // 20 supplementary characters = 40 UTF-16 code units, but only 20 Unicode scalar values (<= 32).
  const astralName = '🛡'.repeat(20);
  const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value')!.set!;
  act(() => {
    setter.call(input, astralName);
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(input.value).toBe(astralName);

  // 33 scalar values exceeds the engine limit and is rejected by the editor.
  act(() => {
    setter.call(input, '🛡'.repeat(33));
    input.dispatchEvent(new Event('input', { bubbles: true }));
  });
  expect(input.value).toBe(astralName);

  act(() => {
    container.querySelector<HTMLFormElement>('[data-testid="unit-rename-form"]')!
      .dispatchEvent(new Event('submit', { bubbles: true, cancelable: true }));
  });
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'RenameUnit', unit: unit.id, name: astralName });
});

it('names one primary order for both the phone peek and the full card', () => {
  const base = { leads: true, scout: false, roleAction: false, canFound: false, coloniaHere: false, improvePrimary: null, movePrimary: true, canExplore: true, locked: false } as const;
  expect(unitLead(base)).toBe('move');
  expect(unitLead({ ...base, leads: false })).toBeNull();
  expect(unitLead({ ...base, improvePrimary: 'upgrade', movePrimary: false })).toBe('upgrade');
  expect(unitLead({ ...base, scout: true, roleAction: true, movePrimary: false })).toBe('explore');
  expect(unitLead({ ...base, scout: true, roleAction: true, movePrimary: false, moveLessonTile: true })).toBeNull();
  expect(unitLead({ ...base, roleAction: true, canFound: true, movePrimary: false })).toBe('found');
  expect(unitLead({ ...base, locked: true })).toBeNull();
  // A Colonia site leads even while another decision holds the turn's call to action.
  expect(unitLead({ ...base, leads: false, canFound: true, coloniaHere: true })).toBe('found');
  // A promotion waiting to be chosen leads both (it is free), ahead of an upgrade or a move.
  expect(unitLead({ ...base, promote: true, improvePrimary: 'upgrade' })).toBe('promote');
  expect(unitLead({ ...base, promote: true, leads: false })).toBe('promote');
});

it('phone peek surfaces Disband and Cancel order for the bankruptcy-targeted unit without changing ordinary turns', async () => {
  vi.useFakeTimers();
  try {
    const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 0 });
    const other = { ...unit, id: unit.id + 50 };
    view.units = [...view.units, other];
    useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
    const btn = (label: string) => [...container.querySelectorAll<HTMLButtonElement>('button')].find((b) => b.textContent?.trim() === label);
    // Ordinary turn: no Disband in the short peek sheet.
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(btn('Disband')).toBeUndefined();
    expect(container.querySelector('[data-testid="phone-bankruptcy"]')).toBeNull();
    // Bankruptcy targeting a different unit still leaves this unit's peek unchanged.
    view.economy.bankruptcy = { gold: { total: -3, parts: [['Unit upkeep', -3]] }, disband: { unit: other.id, kind: other.kind, pos: other.pos, city: null } };
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(btn('Disband')).toBeUndefined();
    // Bankruptcy targeting this unit surfaces the warning and Disband without scrolling.
    view.economy.bankruptcy = { gold: { total: -3, parts: [['Unit upkeep', -3]] }, disband: { unit: unit.id, kind: unit.kind, pos: unit.pos, city: null } };
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(container.querySelector('[data-testid="phone-bankruptcy"]')?.textContent).toBe('Next turn −3 Gold: this unit will be disbanded.');
    expect(btn('Disband')?.getAttribute('aria-pressed')).toBe('false');
    expect(btn('Cancel order')).toBeUndefined();
    // Queuing a valid disband on another paid unit clears the forced-disband promise here; undoing restores it.
    act(() => useGame.getState().editOrders(() => [{ type: 'DisbandUnit', unit: other.id }]));
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(container.querySelector('[data-testid="phone-bankruptcy"]')).toBeNull();
    expect(btn('Disband')).toBeUndefined();
    act(() => useGame.getState().editOrders(() => []));
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(btn('Disband')).toBeDefined();
    // Tapping Disband queues DisbandUnit and keeps selection on this unit past the 120ms auto-advance window.
    act(() => btn('Disband')!.click());
    act(() => vi.advanceTimersByTime(250));
    expect(useGame.getState().selection).toEqual({ kind: 'unit', id: unit.id });
    expect(useGame.getState().orders[0]).toEqual([{ type: 'DisbandUnit', unit: unit.id }]);
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(btn('Disband')?.getAttribute('aria-pressed')).toBe('true');
    expect(btn('Cancel order')).toBeDefined();
    expect(container.querySelector('.btn.primary')).toBeNull();
    // Cancelling removes DisbandUnit and restores the treasury warning.
    act(() => btn('Cancel order')!.click());
    expect(useGame.getState().orders[0]).toEqual([]);
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(container.querySelector('[data-testid="phone-bankruptcy"]')?.textContent).toBe('Next turn −3 Gold: this unit will be disbanded.');
  } finally {
    vi.useRealTimers();
  }
});

it('shows queued order status + Cancel order and drops primary Move on phone peek for Move, RangedAttack, and Fortify', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 0 });
  const targetHex = { q: unit.pos.q + 1, r: unit.pos.r };
  const cases: Array<{ label: string; order: import('../types').Order }> = [
    { label: 'Move', order: { type: 'MoveUnit', unit: unit.id, to: targetHex } },
    { label: 'RangedAttack', order: { type: 'RangedAttack', unit: unit.id, target: targetHex } },
    { label: 'Fortify', order: { type: 'SleepUnit', unit: unit.id, until_healed: false } },
  ];

  for (const { order } of cases) {
    useGame.setState({ client, views: [view], humans: [0], orders: [[order]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
    // Read full card status for parity check.
    act(() => root.render(<UnitPanel unit={unit} view={view} />));
    const fullStatus = container.querySelector('.up-status')?.textContent?.trim();
    expect(fullStatus).toBeTruthy();

    // Phone peek: zero primary buttons, status line matches full card, quiet Cancel order button present.
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(container.querySelector('.phone-primary-actions .btn.primary')).toBeNull();
    expect(container.querySelector('.phone-primary-actions [data-primary-action]')).toBeNull();
    const statusRow = container.querySelector('[data-testid="phone-order-status"]');
    expect(statusRow).not.toBeNull();
    expect(statusRow!.textContent).toContain(fullStatus!);
    const cancelBtn = statusRow!.querySelector<HTMLButtonElement>('button.link');
    expect(cancelBtn?.textContent?.trim()).toBe('Cancel order');

    // Tapping Cancel order removes the order and restores the Move primary button.
    act(() => cancelBtn!.click());
    expect(useGame.getState().orders[0]).toEqual([]);
    act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
    expect(container.querySelector('[data-testid="phone-order-status"]')).toBeNull();
    expect(container.querySelector('.phone-primary-actions .btn.primary')?.textContent?.trim()).toBe('Move or attack');
  }

  // DisbandUnit keeps its own disband row without duplicating phone-order-status or adding a Move button.
  useGame.setState({ client, views: [view], humans: [0], orders: [[{ type: 'DisbandUnit', unit: unit.id }]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} peek />));
  expect(container.querySelector('[data-testid="phone-order-status"]')).toBeNull();
  expect(container.querySelector('.phone-disband-row')).not.toBeNull();
  expect([...container.querySelectorAll('button')].some((b) => b.textContent?.trim() === 'Move or attack')).toBe(false);

  // An affordable Upgrade stays available as a quiet replacement after Fortify and replaces the order on tap.
  const up = await spearman({ tech: true, owned: true, gold: 500 });
  useGame.setState({ client: up.client, views: [up.view], humans: [0], orders: [[{ type: 'SleepUnit', unit: up.unit.id, until_healed: false }]], errors: [[]], seat: 0, selection: { kind: 'unit', id: up.unit.id } });
  act(() => root.render(<UnitPanel unit={up.unit} view={up.view} peek />));
  expect(container.querySelector('.phone-primary-actions .btn.primary')).toBeNull();
  const upgradeBtn = [...container.querySelectorAll<HTMLButtonElement>('.phone-primary-actions button')].find((b) => b.textContent?.startsWith('Upgrade to '));
  expect(upgradeBtn).toBeDefined();
  expect(upgradeBtn!.className).not.toContain('primary');
  act(() => upgradeBtn!.click());
  expect(useGame.getState().orders[0]).toEqual([{ type: 'UpgradeUnit', unit: up.unit.id }]);

  // A pending promotion choice still leads even when an order is queued.
  const promoUnit = { ...unit, promotion_choices: [{ id: 'ShieldWall', name: 'Shield Wall', description: '+15% defense' }] } as unknown as typeof unit;
  useGame.setState({ client, views: [view], humans: [0], orders: [[{ type: 'MoveUnit', unit: unit.id, to: targetHex }]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={promoUnit} view={view} peek />));
  expect(container.querySelector('.phone-primary-actions .btn.primary')?.textContent?.trim()).toBe('Promote');
  expect(container.querySelector('[data-testid="phone-order-status"]')).not.toBeNull();
});

it('shows Inca Hills/Forest 1-move tooltip with river caveat for Scout and Settler, and reverts when ablated', async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Inca', 'Rome', 'Ada', 'Bo'));
  const view = client.view(0);
  const scout = view.units.find((u) => u.owner === view.me && u.kind === 'Scout')!;
  const settler = { ...scout, id: scout.id + 100, kind: 'Settler' as const, max_moves: 2, moves_left: 2 };
  const movesTip = () => {
    const stat = [...container.querySelectorAll<HTMLElement>('.up-stat')].find((el) => el.textContent?.includes('Moves'))!;
    act(() => stat.focus());
    const id = stat.getAttribute('aria-describedby')?.split(' ')[0];
    return id ? (document.getElementById(id)?.textContent ?? '') : '';
  };

  for (const unit of [scout, settler]) {
    useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
    act(() => root.render(<UnitPanel unit={unit} view={view} />));
    const tip = movesTip();
    expect(tip).toContain('Hills and Forest cost 1 move (river crossings still add 1)');

    const ablated = { ...view, rule_experiments: { faction_rules_off: ['inca_terrain_mobility'] } };
    useGame.setState({ client, views: [ablated], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
    act(() => root.render(<UnitPanel unit={unit} view={ablated} />));
    expect(movesTip()).toContain('Forest and hills cost 2');
  }
});

it("offers Move on the phone shell's full card even when an upgrade leads (the tray has no Move orb)", async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 60 });
  const moveButton = () => [...container.querySelectorAll('.unit-panel button')].find((b) => /^Move/.test(b.textContent ?? ''));
  const show = () => act(() => {
    useGame.setState({ client, views: [view], seat: 0, humans: [view.me], orders: [[]], errors: [[]], ready: [false], selection: { kind: 'unit', id: unit.id } });
    root.render(<UnitPanel unit={unit} view={view} />);
  });
  vi.stubGlobal('matchMedia', () => ({ matches: true, addEventListener: () => {}, removeEventListener: () => {} }));
  show();
  expect(moveButton()).toBeUndefined();
  shell.on = true;
  act(() => root.render(<></>));
  show();
  expect(moveButton()?.textContent).toMatch(/^Move or attack/);
  shell.on = false;
});
