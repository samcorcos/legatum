// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { upgradeGain } from './UnitImprovements';
import { itemName, UNIT_STATS, unitStatsFor } from '../data';
import { unitDefenseStrength, unitRangedStrength } from '../combat';
import { unitCardUrl } from '../unitArt';
import { UnitPanel, disbandTip, unitLead, upgradeStepBreakdown, upgradeCheck } from './UnitPanel';
import { FixtureClient } from '../test/fixtureEngine';
import { useGame } from '../store';
import { useAdvisor } from './advisorModel';
import { RemoteClient } from '../remote';
import { tileIndex } from '../hex';
import type { Order, Event, PlayerView, UnitView } from '../types';
import { buildCombatPlan, fightsOver } from '../map/combatFx';
import { useCombatFx } from '../feel';
import { stockRow } from '../test/stockFixture';
import { unitsNeedingOrders } from '../orders';
import { foundCitySelected, healBlocker, healForecast, upgradeSelected } from '../commands';

let container: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.useFakeTimers();
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  useAdvisor.setState({ showing: null, quiet: false });
});
afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
  vi.clearAllTimers();
  vi.useRealTimers();
});

const NO_IRON = 'Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.';

/** A Spearman whose upgrade to Phalangite (Classical, Mathematics) costs 60 Gold and 10 Iron, with the requirements set as asked. */
async function spearman({ tech, owned, gold, iron = 30 }: { tech: boolean; owned: boolean; gold: number; iron?: number }) {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'India', 'Byzantium', 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const unit: UnitView = view.units.find((u) => u.owner === view.me && u.kind === 'Spearman')!;
  unit.kind = 'Spearman';
  unit.upgrade_need = 'Iron';
  view.research.known = tech ? [...view.research.known, 'Mathematics'] : view.research.known.filter((t) => t !== 'Mathematics');
  view.tiles[tileIndex(unit.pos, view.width, view.height)].owner = owned ? view.me : null;
  view.economy.gold = gold;
  view.stockpiles = [stockRow('Iron', iron, { income: 2 }), ...(view.stockpiles ?? []).filter((x) => x.kind !== 'Iron')];
  unit.upgrade_breakdown = { total: 60, parts: [['Base upgrade Gold', 60]] };
  // The engine reports null for every failure (tech, territory and Gold alike).
  unit.upgrade_cost = tech && owned && gold >= 60 && iron >= 10 ? 60 : null;
  unit.upgrade_supply_blocker = iron < 10 ? NO_IRON : null;
  return { view, unit, client };
}

it.each([
  [{ tech: false, owned: true, gold: 500 }, 'Research Mathematics first', ['Mathematics ✗', 'in your territory ✓', '60 Gold ✓', '10 Iron ✓']],
  [{ tech: true, owned: false, gold: 500 }, 'Units upgrade only in your territory', ['Mathematics ✓', 'in your territory ✗', '60 Gold ✓', '10 Iron ✓']],
  // The playtest bug: owned territory, the tech, 59 Gold used to say "Only inside your territory".
  [{ tech: true, owned: true, gold: 59 }, 'Needs 60 Gold (you have 59)', ['Mathematics ✓', 'in your territory ✓', '60 Gold ✗', '10 Iron ✓']],
  [{ tech: true, owned: true, gold: 60 }, null, ['Mathematics ✓', 'in your territory ✓', '60 Gold ✓', '10 Iron ✓']],
  // The material comes after the Gold, as in the engine.
  [{ tech: true, owned: true, gold: 60, iron: 4 }, NO_IRON, ['Mathematics ✓', 'in your territory ✓', '60 Gold ✓', '10 Iron (you have 4 free) ✗']],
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
  expect(disbandTip(0)).toBe('Disband this unit after this turn’s fighting. It costs no upkeep.');
  expect(disbandTip(3)).toBe('Disband this unit after this turn’s fighting. Saves 3 Gold a turn.');
  expect(disbandTip(undefined)).toBe('Disband this unit after this turn’s fighting.');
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
  expect(reason.textContent).toContain('Upgrade needs 60 Gold (you have 59)');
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

it('names both when the same reason blocks Upgrade and Siege', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 59 });
  unit.siege_offer = { price: { total: 60, parts: [] }, blocker: 'Needs 60 Gold (you have 59)' } as unknown as UnitView['siege_offer'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const lines = [...container.querySelectorAll('.improve-reason')].map((p) => p.textContent);
  expect(lines).toEqual(['Upgrade and Siege each need 60 Gold (you have 59)']);
  expect(container.querySelector('.improve-reason b')?.textContent).toBe('Upgrade and Siege');
});

it('names Siege once beside an upgrade that lists its needs', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: false, gold: 500, iron: 4 });
  unit.siege_offer = { price: { total: 30, parts: [] }, blocker: 'Siege is equipped only in your own territory' } as unknown as UnitView['siege_offer'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const lines = [...container.querySelectorAll('.improve-reason')].map((p) => p.textContent);
  expect(lines).toHaveLength(2);
  expect(lines[1]).toBe('Siege is equipped only in your own territory');
});

it('queues the upgrade from the U key when every requirement is met', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500 });
  vi.spyOn(client, 'validate').mockReturnValue([]);
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  upgradeSelected();
  expect(useGame.getState().orders[0]).toContainEqual({ type: 'UpgradeUnit', unit: unit.id });
  expect(useGame.getState().error).toBeFalsy();
});

it('says on the button and first in its tooltip which technology to research', async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: false, gold: 500, iron: 4 });
  view.research.known = view.research.known.filter((t) => t !== 'Mathematics');
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const button = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Upgrade'))!;
  expect(button.disabled).toBe(true);
  expect(button.textContent).toContain('Research Mathematics first');
  // The technology is the only thing to do first: no checklist beside it.
  expect(container.querySelector('.act-needs')).toBeNull();
  const info = container.querySelector<HTMLButtonElement>('.improve-row .tip-info')!;
  act(() => info.click());
  const card = document.getElementById(info.getAttribute('aria-controls')!)!.textContent!;
  expect(card.replace(/^.*?Research/, 'Research')).toMatch(/^Research Mathematics first\./);
  upgradeSelected();
  expect(useGame.getState().error).toBe('Research Mathematics first.');
});

it('shows marked requirements beside the row when more than one is unmet', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: false, gold: 500, iron: 4 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const reason = upgradeReason(container);
  expect(reason.textContent).toContain('Mathematics');
  expect(reason.textContent).toContain('in your territory');
  const marks = [...reason.querySelectorAll('.act-needs .ui-mark[aria-label], .act-needs .not-met-mark')].map((m) => m.getAttribute('aria-label'));
  expect(marks).toEqual(['done', 'missing', 'done', 'missing']);
  expect(reason.textContent).toContain('10 Iron (you have 4 free)');
  const info = container.querySelector<HTMLButtonElement>('.improve-row .tip-info')!;
  act(() => info.click());
  // The Needs line under the row is the one place that lists them: the ⓘ card has the stats and the price.
  const card = document.getElementById(info.getAttribute('aria-controls')!)!.textContent;
  expect(card).not.toContain('10 Iron (you have');
  expect(card).toContain('Upgrade cost');
});

it('puts Gold and material costs beside the benefit, keeping the treasury forecast in details', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 100 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const row = container.querySelector('.improve-row')!;
  expect(row.querySelector('.improve-cost')!.getAttribute('aria-label')).toBe('Costs 60 Gold and 10 Iron');
  expect(row.querySelector('.improve-copy small')!.textContent).toMatch(/\+\d+ Strength/);
  expect(row.querySelector('.improve-supply [data-amount="Iron"]')).not.toBeNull();
  expect(row.querySelector('.improve-supply .amt-iron .amt-n')?.textContent).toBe('−10');
  expect(row.querySelector('.improve-supply .amt-iron .amt-icon')).not.toBeNull();
  const info = row.querySelector<HTMLButtonElement>('.tip-info')!;
  act(() => info.click());
  expect(document.getElementById(info.getAttribute('aria-controls')!)!.textContent).toContain('Iron: 30 → 20.');
  // What is free is the top bar's number: an offer keeps some, and this order may still use it.
  for (const [amount, says] of [[15, 'Iron: 15 → 5.'], [25, 'Uses Iron you promised in an offer.']] as const) {
    const proposals = [{ id: 1, from: 0, to: 1, proposer: 0, members: [0, 1], needs: [1], kind: 'Trade', respond_by: 99, resources: [{ resource: 'Iron', amount }] }] as never;
    act(() => root.render(<UnitPanel unit={unit} view={{ ...view, diplomacy: { ...view.diplomacy, proposals } }} />));
    expect(document.getElementById(info.getAttribute('aria-controls')!)!.textContent).toContain(says);
  }
});

it('names Siege once when only Siege is short of Iron', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500, iron: 4 });
  unit.siege_offer = { price: { total: 160, parts: [] }, blocker: 'Siege: needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.' };
  // A Phalangite has paid its Iron already: the Pikeman upgrade costs none.
  Object.assign(unit, { kind: 'Phalangite', upgrade_to: 'Pikeman', upgrade_steps: ['Pikeman'], upgrade_need: null, upgrade_supply_needs: [], upgrade_supply_blocker: null, upgrade_cost: 60 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const lines = [...container.querySelectorAll('.improve-reason')].map((p) => p.textContent);
  expect(lines).toContain('Siege needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
});

it('names Siege once when the reason from the engine already starts with it', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500, iron: 20 });
  unit.siege_offer = { price: { total: 160, parts: [] }, blocker: 'Siege: needs 160 Gold' };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const lines = [...container.querySelectorAll('.improve-reason')].map((p) => p.textContent);
  expect(lines).toContain('Siege needs 160 Gold');
  expect(lines.join(' ')).not.toContain('Siege: Siege');
});

it('says what this turn’s other orders keep from an upgrade and from Siege (#4798)', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500 });
  unit.siege_offer = { price: { total: 50, parts: [['Siege', 50]] }, blocker: null };
  const tips = (orders: Order[]) => {
    useGame.setState({ client, views: [view], humans: [0], orders: [orders], errors: [[]], seat: 0 });
    act(() => root.render(<UnitPanel unit={unit} view={view} />));
    return [...container.querySelectorAll<HTMLButtonElement>('.improve-row button.act')].map((button) => {
      const info = button.closest('.improve-row')!.querySelector<HTMLButtonElement>('button[aria-expanded]')!;
      act(() => info.click());
      const text = [...document.querySelectorAll<HTMLElement>('.tip-bubble')].filter((b) => !b.hidden).map((b) => b.textContent).join(' ').replace(/\u00a0/g, ' ');
      act(() => info.click());
      return text;
    });
  };
  const kept = tips([{ type: 'GiveGold', to: 1, amount: 400 }, { type: 'MarketSell', kind: 'Iron', amount: 12 }]);
  expect(kept).toHaveLength(2);
  expect(kept[0]).toContain('Treasury: 100 Gold → 40 Gold.Your other orders this turn keep 400 Gold.');
  expect(kept[1]).toContain('Treasury: 100 Gold → 50 Gold.Your other orders this turn keep 400 Gold.');
  for (const text of kept) expect(text).toContain('Iron: 18 → 8.Your other orders this turn keep 12 Iron.');
  for (const text of tips([])) expect(text).not.toContain('Your other orders');
});

it('shares one Iron reason between Upgrade and Siege and links both disabled controls to it', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500, iron: 4 });
  unit.siege_offer = { price: { total: 160, parts: [] }, blocker: `Siege: ${NO_IRON[0].toLowerCase()}${NO_IRON.slice(1)}` };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const reasons = container.querySelectorAll('.improve-reason');
  expect(reasons).toHaveLength(1);
  expect(reasons[0].textContent).toBe('Upgrade and Siege each need 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
  expect(reasons[0].querySelector('.resource-reason-link')?.getAttribute('aria-label')).toBe('Open Iron stockpile');
  const buttons = [...container.querySelectorAll<HTMLButtonElement>('.improve-row button.act')];
  expect(buttons.length).toBeGreaterThan(0);
  buttons.forEach((button) => {
    expect(button.disabled).toBe(true);
    expect(button.getAttribute('aria-describedby')).toContain(reasons[0].id);
  });
  // The hover leads with the same reason.
  vi.useFakeTimers();
  try {
    for (const button of buttons) {
      const pointer = (type: string, relatedTarget: Element) => act(() => {
        button.dispatchEvent(new PointerEvent(type, { bubbles: true, pointerType: 'mouse', relatedTarget }));
        vi.advanceTimersByTime(1000);
      });
      pointer('pointerover', document.body);
      const text = [...document.querySelectorAll<HTMLElement>('.tip-bubble')].filter((b) => !b.hidden).map((b) => b.textContent).join(' ');
      expect(text).toContain('Needs 10 Iron: you have 4. +2 a turn, ready in 3 turns.');
      pointer('pointerout', document.body);
    }
  } finally { vi.useRealTimers(); }
});

it('computes promotion-aware upgrade gains and preserves a lost bow in the visible effect', async () => {
  const { unit } = await spearman({ tech: true, owned: true, gold: 500 });
  unit.strength = 20; unit.level = 2; unit.ranged = 0;
  expect(upgradeGain(unit, 'Sparta', 'Phalangite')).toBe('+4 Strength');
  unit.kind = 'Knight'; unit.ranged = 20;
  expect(upgradeGain(unit, 'Mongols', 'Cuirassier')).toContain('Loses its bow');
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
      : 'Sparta’s melee units fight at full strength when wounded');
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
  expect(container.querySelector('[data-testid="occupation-lock"]')!.textContent).toMatch(/^\s*Garrisoning .+ until Peace with /);
  expect(container.querySelector('[data-testid="occupation-lock-note"]')!.textContent).toMatch(/people will not accept your rule while .+ still fights\. This unit cannot leave, shoot, or disband\. If it falls, replace it by the end of movement or lose the city\.$/);
  expect(container.textContent).not.toContain('Needs orders');
  for (const label of ['Move', 'Ranged Attack', 'Auto-fire', 'Disband', 'Fortify', 'Skip', 'Auto-explore']) expect(labels.some((l) => l.startsWith(label)), label).toBe(false);
  expect(container.textContent!.match(/garrisoning/gi)).toHaveLength(1);
});

it("the first rescue teaches the one-stay rule on the guard's own card (#4135)", async () => {
  const { view, unit, client } = await spearman({ tech: false, owned: true, gold: 100 });
  const rival = view.players.find((p) => p.team !== view.team)!;
  const city = view.cities.find((c) => c.owner === view.me)!;
  Object.assign(city, { owner: rival.id, name: 'Bern' });
  unit.pos = city.pos;
  view.diplomacy = { ...view.diplomacy, relations: [{ a: view.team, b: rival.team, state: 'Alliance' }], limited: { target: 3, memory: 20, gold_percent: 0 } } as unknown as PlayerView['diplomacy'];
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelector('[data-testid="unit-guard"]')!.textContent).toMatch(/^Guards Bern until it leaves or .+ replaces? it\. Once out, it can't come back\.$/);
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

it('has no filled button while an advisor card is open, and fills the same one again when it closes (#4164)', async () => {
  const { view, unit, client } = await spearman({ tech: true, owned: true, gold: 500 });
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], ready: [false], seat: 0 });
  const labels = (scope: string) => [...container.querySelectorAll(scope)].map((el) => el.textContent);
  for (const u of [{ ...unit, kind: 'Scout', military: false }, { ...unit, kind: 'Settler', military: false }, unit] as UnitView[]) {
    act(() => { useAdvisor.setState({ showing: null, quiet: false }); root.render(<UnitPanel unit={u} view={view} />); });
    const filled = labels('button.primary');
    const all = labels('button');
    expect(filled, u.kind).toHaveLength(1);
    act(() => useAdvisor.setState({ showing: 'scout' }));
    expect(labels('button.primary'), u.kind).toEqual([]);
    expect(labels('button'), u.kind).toEqual(all);
    // A step that waits behind another panel is not on the screen, so the unit's order leads.
    act(() => useAdvisor.setState({ quiet: true }));
    expect(labels('button.primary'), u.kind).toEqual(filled);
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

it('gives the full city advice on the card', async () => {
  const { view, unit, capital } = await settlerNearCapital({ q: 0, r: 0 });
  capital.name = 'St. Louis';
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.textContent).toContain('St. Louis already stands here. Move it to a tile at least 3 tiles away. The Best spot is a good choice.');
});

it('gives the Roman melee promotion blocker in full on the card', async () => {
  const { view, unit } = await settlerNearCapital({ q: 3, r: 0 });
  const me = view.players.find((p) => p.id === view.me)!;
  me.faction = 'Rome';
  unit.kind = 'Spearman';
  unit.level = 0;
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.textContent).toContain('To found a city, this unit must first earn a promotion.');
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

it("a wounded Colonia veteran's card says once that it needs full health", async () => {
  const { view, unit } = await settlerNearCapital({ q: 4, r: 0 });
  view.players.find((p) => p.id === view.me)!.faction = 'Rome';
  unit.kind = 'Spearman'; unit.military = true; unit.level = 3; unit.hp = 60;
  view.actions = { ...view.actions, colonia: { level: 3, best: 3, founders: [unit.id] } } as typeof view.actions;
  const line = () => container.querySelector('[data-testid="unit-colonia"]')?.textContent?.trim();
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  // The disabled button under it gives the reason.
  expect(line()).toMatch(/^Can found your Colonia Victrix$/);
  expect(container.querySelector('.act-reason')?.textContent).toBe('Needs full health: 60/100. Heal before founding.');
  // No button once the game is over: the line keeps its condition.
  act(() => root.render(<UnitPanel unit={unit} view={{ ...view, finished: true }} />));
  expect(line()).toMatch(/Colonia Victrix once at full health$/);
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

it('once an online connection is over no order is emphasized, because the banner holds the primary; while it retries, one still is', async () => {
  const { view, unit } = await spearman({ tech: false, owned: true, gold: 0 });
  const net = { status: { mode: 'server' as const, has_game: true, turn: view.turn, seats: [], is_local: false }, seats: [], mySeat: 0, conn: 'reconnecting' as const };
  useGame.setState({ client: new RemoteClient(0, 'Ana'), net, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0, selection: { kind: 'unit', id: unit.id } });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  expect(container.querySelectorAll('button.primary')).toHaveLength(1);
  act(() => useGame.setState({ net: { ...net, conn: 'taken' } }));
  expect(container.querySelectorAll('button.primary')).toHaveLength(0);
  expect([...container.querySelectorAll('button.act')].some((b) => b.textContent?.startsWith('Move or attack'))).toBe(true);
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
  unit.upgrade_held_back = { to: 'Pikeman', need: 'Iron', reason: 'Needs 10 Iron: you have 0. Bring an Iron deposit inside your borders.' };
  useGame.setState({ client, views: [view], humans: [0], orders: [[]], errors: [[]], seat: 0 });
  act(() => root.render(<UnitPanel unit={unit} view={view} />));
  const button = [...container.querySelectorAll<HTMLButtonElement>('button.act')].find((b) => b.textContent?.startsWith('Upgrade to Phalangite'))!;
  expect(button.disabled).toBe(false);
  // One quiet line under the upgrade row names the newer unit and the resource it needs.
  expect(container.querySelector('.upgrade-held-back')?.textContent).toBe('Pikeman needs 10 Iron');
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
  expect(choiceB.textContent).toContain('+20% attack against cities');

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

  // Open inline editor and cancel with Escape (does not queue order; focus goes to the map, #2428).
  const map = document.body.appendChild(document.createElement('div'));
  map.setAttribute('data-game-map', '');
  map.tabIndex = 0;
  act(() => editBtn.click());
  const input = container.querySelector<HTMLInputElement>('[data-testid="unit-rename-input"]')!;
  expect(input.value).toBe('1st Legio');
  act(() => {
    input.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
  });
  expect(container.querySelector('[data-testid="unit-rename-input"]')).toBeNull();
  expect(useGame.getState().orders[0]).toEqual([]);
  expect(document.activeElement).toBe(map);
  map.remove();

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

it('names one primary order for the card', () => {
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


it('keeps the health and battles from before until the unit\'s own fights are over, and every order on the new state (#4453)', async () => {
  const { view, unit } = await spearman({ tech: true, owned: true, gold: 100 });
  useCombatFx.getState().update({ enabled: true });
  const foe = { ...unit, id: 902, owner: 1, pos: { q: unit.pos.q + 1, r: unit.pos.r } };
  const before = { ...view, units: [{ ...unit, hp: 100, record: undefined }, foe] } as PlayerView;
  const hurt = { ...unit, hp: 40, record: { battles: 1, kills: 0, cities: 0 } } as unknown as UnitView;
  const after = { ...view, units: [hurt, foe] } as PlayerView;
  const events = [{ type: 'Battle', attacker: unit.id, attacker_owner: view.me, defender: { kind: 'Unit', unit: 902, owner: 1, unit_kind: 'Spearman' }, at: foe.pos, attacker_at: unit.pos,
    damage_to_attacker: 60, damage_to_defender: 10, attacker_hp_after: 40, defender_hp_after: 90, ranged: false, meeting: false }] as unknown as Event[];
  const plan = buildCombatPlan(events, before, after, { queue: true })!, over = fightsOver(plan, unit.id)!;
  expect(over).toBeGreaterThan(0);
  expect(fightsOver(plan, 12345)).toBeNull();
  const show = (anim: object | null) => act(() => { useGame.setState({ views: [after], seat: 0, orders: [[]], anim: anim as never }); root.render(<UnitPanel unit={hurt} view={after} />); });
  const seen = () => ({ health: container.querySelector('.hp-bar + b')!.textContent, battles: !!container.querySelector('[data-testid="unit-battle-record"]') });
  const buttons = () => [...container.querySelectorAll<HTMLButtonElement>('.actions button')].map((b) => `${b.textContent} ${b.disabled}`);
  const anim = { start: performance.now(), duration: 0, rate: 1, paths: new Map(), plan, moments: null, before };
  show(null);
  expect(seen()).toEqual({ health: '40', battles: true });
  const offered = buttons();
  expect(offered.some((b) => b.startsWith('Heal'))).toBe(true);
  show({ ...anim, start: performance.now() });
  act(() => vi.advanceTimersByTime(over - 50));
  expect(seen()).toEqual({ health: '100', battles: false });
  expect(buttons()).toEqual(offered);
  act(() => vi.advanceTimersByTime(100));
  expect(seen()).toEqual({ health: '40', battles: true });
  // With map animations off there is nothing to wait for.
  act(() => useCombatFx.getState().update({ enabled: false }));
  show({ ...anim, start: performance.now() });
  expect(seen()).toEqual({ health: '40', battles: true });
  act(() => useCombatFx.getState().update({ enabled: true }));
});

it.each([
  ['India', 'Knight', 'War Elephant'],
  ['Mongols', 'Knight', 'Keshig'],
  ['Sparta', 'Spearman', 'Spartan Hoplite'],
  ['Egypt', 'Archer', 'Chariot Archer'],
] as const)("a unit of an empire you haven't met never shows it is %s's (#4677)", async (faction, kind, special) => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Rome', faction, 'Ada', 'Bo'));
  const view: PlayerView = structuredClone(client.view(0));
  const rival = view.players.find((p) => p.team !== view.team)!;
  rival.faction = faction;
  const stats = unitStatsFor(faction, kind);
  // A teammate or an ally sees it: the view holds the unit, though this seat has met nobody.
  const unit: UnitView = { ...view.units.find((u) => u.kind === 'Spearman')!, id: 9001, owner: rival.id, kind, hp: 70, level: 5, name: 'Falcons of Memphis',
    strength: stats.strength, ranged: stats.ranged, range: stats.range, max_moves: stats.moves + 1 };
  view.units = [unit];
  const shown = (met: boolean) => {
    view.diplomacy = { ...view.diplomacy, met: met ? [rival.team] : [], relations: [] };
    act(() => root.render(<UnitPanel unit={unit} view={{ ...view }} />));
    return container.querySelector('.unit-panel')!;
  };
  expect(shown(true).textContent).toContain(special);
  const panel = shown(false);
  const plain = UNIT_STATS[kind];
  expect(panel.querySelector('.up-kind')!.textContent).toBe(itemName({ kind: 'Unit', unit: kind }));
  expect(panel.querySelector('.up-owner')!.textContent).toContain('Unknown empire');
  expect(panel.querySelector('.player-badge')).toBeNull();
  expect(panel.querySelector('.unit-badge img')?.getAttribute('src') ?? null).toBe(unitCardUrl(kind));
  const stat = (label: string) => [...panel.querySelectorAll('.up-stat')].find((e) => e.querySelector('.lbl')?.textContent === label)?.querySelector('b')?.textContent ?? null;
  // Five levels add half its strength; 70 health takes 3 off.
  expect(stat('Strength')).toBe(String(unitDefenseStrength(kind, 70, 'Grassland', 0, 'Switzerland', 5).total));
  expect(stat('Ranged')).toBe(plain.ranged > 0 ? `${unitRangedStrength(kind, 70, 'Switzerland', 5).total} r${plain.range}` : null);
  // Moves and the veteran name differ by people, and the rank wears no people's top emblem.
  expect(panel.textContent).not.toContain('Moves');
  expect(panel.textContent).not.toContain('Falcons of Memphis');
  expect(panel.querySelector('.up-rank.elite')).toBeNull();
  expect(panel.innerHTML).not.toContain(special);
});

it("a level 6 Spartan reads as level 5 until you have met Sparta, and the end of the game names it (#4677)", async () => {
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('42', 'Rome', 'Sparta', 'Ada', 'Bo'));
  const base: PlayerView = client.view(0);
  const rival = base.players.find((p) => p.team !== base.team)!;
  const shown = (level: number, met: boolean, finished = false) => {
    const unit: UnitView = { ...base.units.find((u) => u.kind === 'Spearman')!, id: 9001, owner: rival.id, level, xp: null, xp_next: null };
    const players = base.players.map((p) => p.id === rival.id ? { ...p, faction: 'Sparta' as const } : p);
    const view: PlayerView = { ...base, players, units: [unit], finished, diplomacy: { ...base.diplomacy, met: met ? [rival.team] : [], relations: [] } };
    act(() => root.render(<UnitPanel unit={unit} view={view} />));
    return container.querySelector('.unit-panel')!.innerHTML;
  };
  expect(shown(6, true)).toContain('Spartan Veteran');
  const stranger = shown(6, false);
  expect(stranger).toContain('Level 5');
  expect(stranger).not.toContain('evel 6');
  expect(stranger).toBe(shown(5, false));
  const over = shown(6, false, true);
  expect(over).toContain('Spartan Veteran');
  expect(over).not.toContain('Unknown empire');
});
