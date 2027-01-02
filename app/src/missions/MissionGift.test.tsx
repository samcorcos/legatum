// @vitest-environment happy-dom
import { act } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { useEmpirePanel } from '../map/empirePanelShown';
import { useGame } from '../store';
import { FixtureClient, meetAll } from '../test/fixtureEngine';
import type { Faction, Order, PlayerView, Relation, TeamId } from '../types';
import { MissionGift } from './MissionGift';
import type { MissionNode } from './model';

let container: HTMLDivElement, root: Root, base: PlayerView;

function makeNode(subsidy: boolean): MissionNode {
  return {
    chapter: 2,
    route: 1,
    text: {
      chapter: 2,
      route: 1,
      age: 2,
      age_name: 'Classical',
      held: false,
      name: subsidy ? 'Set foe against foe' : 'Lend a hand',
      vp: 2,
      why: 'Subsidize a rival at war.',
      history: 'Byzantine diplomacy.',
      site: [],
      rival_site: [],
      deeds: ['Give 100 Gold'],
      rival_deeds: ['Give 100 Gold'],
      prize: { kind: 'Gold', amount: 50, name: 'Treasury', rule: '+50 Gold' },
      gift: 0,
      subsidy,
    },
    words: { mine: ['Give 100 Gold'], rival: ['Give 100 Gold'] },
    state: 'active',
    was: 'active',
    view: {
      player: 0,
      chapter: 2,
      route: 1,
      status: 'active',
      deeds: [{ have: 20, need: 100, done: false }],
    },
    percent: 20,
    done: 0,
  };
}

function makeView({
  factions = ['Byzantium', 'Rome', 'Egypt', 'Germany', 'Celts'] as Faction[],
  met = [1, 2, 3] as TeamId[],
  relations = [] as Partial<Relation>[],
  deals = true,
}: {
  factions?: Faction[];
  met?: TeamId[];
  relations?: Partial<Relation>[];
  deals?: boolean;
} = {}): PlayerView {
  const view = structuredClone(base);
  const template = view.players[0]!;
  view.players = factions.map((faction, i) => ({
    ...template,
    id: i,
    team: i,
    name: faction,
    faction,
    alive: true,
    is_human: i === 0,
  }));
  view.me = 0;
  view.team = 0;
  view.economy = { ...view.economy, gold: 200 };
  const explicit = relations.map((r, i) => ({
    a: 0,
    b: 1,
    state: 'Peace' as const,
    effective_turn: 1,
    guarantee_until: 0,
    declarers: [],
    version: 1,
    war_id: r.state === 'War' ? i + 1 : null,
    ...r,
  }));
  const hasPair = (a: TeamId, b: TeamId) => explicit.some((r) => (r.a === a && r.b === b) || (r.a === b && r.b === a));
  const defaults: Relation[] = [];
  for (let a = 0; a < factions.length; a++) {
    for (let b = a + 1; b < factions.length; b++) {
      if (!hasPair(a, b)) {
        defaults.push({ a, b, state: 'Peace', effective_turn: 1, guarantee_until: 0, declarers: [], version: 0, war_id: null });
      }
    }
  }
  view.diplomacy = {
    ...view.diplomacy,
    deals,
    legacy: false,
    met,
    relations: [...explicit, ...defaults],
  };
  return view;
}

const renderGift = (view: PlayerView, subsidy: boolean, orders: Order[] = []) => {
  act(() => {
    useGame.setState({ views: [view], orders: [orders], errors: [[]], seat: 0 });
    root.render(<MissionGift view={view} node={makeNode(subsidy)} orders={orders} />);
  });
};

const selectTarget = (value: number) => {
  const select = container.querySelector<HTMLSelectElement>('select[aria-label="Give Gold to"]')!;
  act(() => {
    select.value = String(value);
    select.dispatchEvent(new Event('change', { bubbles: true }));
  });
};

const optionTexts = () =>
  [...container.querySelectorAll<HTMLOptionElement>('select[aria-label="Give Gold to"] option')]
    .slice(1)
    .map((o) => o.textContent);

beforeEach(async () => {
  vi.stubGlobal('IS_REACT_ACT_ENVIRONMENT', true);
  container = document.body.appendChild(document.createElement('div'));
  root = createRoot(container);
  useGame.setState(useGame.getInitialState(), true);
  useEmpirePanel.setState({ shown: false, beside: false, section: 'Overview', wide: false, relations: undefined });
  const client = new FixtureClient();
  await client.newGame(await client.standardSetup('700040', 'Byzantium', 'Rome', 'Ada', 'Bo'));
  meetAll(client.debugState());
  base = client.view(0);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
  vi.unstubAllGlobals();
});

it('annotates a subsidy target with a single met war foe, including plural peoples', () => {
  const view = makeView({
    factions: ['Byzantium', 'Rome', 'Mongols'],
    met: [1, 2],
    relations: [{ a: 1, b: 2, state: 'War', effective_turn: 42 }],
  });
  renderGift(view, true);
  expect(optionTexts()).toEqual([
    'Rome (At War with the Mongols)',
    'Mongols (At War with Rome)',
  ]);
  selectTarget(1);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with the Mongols since turn 42.');
  selectTarget(2);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with Rome since turn 42.');
});

it('lists multiple met war foes in deterministic order and drops foes the player declares War on', () => {
  const view = makeView({
    factions: ['Byzantium', 'Rome', 'Egypt', 'Germany'],
    met: [1, 2, 3],
    relations: [
      { a: 1, b: 3, state: 'War', effective_turn: 51 },
      { a: 1, b: 2, state: 'War', effective_turn: 30 },
    ],
  });
  renderGift(view, true);
  expect(optionTexts()).toEqual([
    'Rome (At War with Egypt, Germany)',
    'Egypt (At War with Rome)',
    'Germany (At War with Rome)',
  ]);
  selectTarget(1);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with Egypt (since turn 30), Germany (since turn 51).');

  // Queuing a War declaration on Germany removes Germany as a qualifying foe without leaking it.
  renderGift(view, true, [{ type: 'DeclareWar', against: 3 }]);
  expect(optionTexts()).toEqual([
    'Rome (At War with Egypt)',
    'Egypt (At War with Rome)',
  ]);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with Egypt since turn 30.');
});

it('masks unmet war foes safely without revealing unmet empire names or turns', () => {
  // 1. All qualifying foes are unmet (Celts is not in met).
  const onlyUnmet = makeView({
    factions: ['Byzantium', 'Rome', 'Celts'],
    met: [1],
    relations: [{ a: 1, b: 2, state: 'War', effective_turn: 44 }],
  });
  renderGift(onlyUnmet, true);
  expect(optionTexts()).toEqual(['Rome (At War with an unknown empire)']);
  selectTarget(1);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with an unknown empire.');
  expect(container.textContent).not.toContain('Celts');
  expect(container.textContent).not.toContain('44');

  // 2. Mix of a met qualifying foe (Egypt) and an unmet foe (Celts): shows only met Egypt, leaks nothing about Celts.
  const mixed = makeView({
    factions: ['Byzantium', 'Rome', 'Egypt', 'Celts'],
    met: [1, 2],
    relations: [
      { a: 1, b: 2, state: 'War', effective_turn: 30 },
      { a: 1, b: 3, state: 'War', effective_turn: 44 },
    ],
  });
  renderGift(mixed, true);
  expect(optionTexts()).toEqual([
    'Rome (At War with Egypt)',
    'Egypt (At War with Rome)',
  ]);
  selectTarget(1);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with Egypt since turn 30.');
  expect(container.textContent).not.toContain('Celts');
  expect(container.textContent).not.toContain('unknown empire');

  // 3. Rome fights met Germany (whom we are also at War with) AND unmet Celts (Peace with us):
  // Rome qualifies only because of Celts, so it must show "an unknown empire" rather than Germany.
  const warWithMetFoe = makeView({
    factions: ['Byzantium', 'Rome', 'Germany', 'Celts'],
    met: [1, 2],
    relations: [
      { a: 0, b: 2, state: 'War', effective_turn: 20 },
      { a: 1, b: 2, state: 'War', effective_turn: 25 },
      { a: 1, b: 3, state: 'War', effective_turn: 44 },
    ],
  });
  renderGift(warWithMetFoe, true);
  expect(optionTexts()).toEqual(['Rome (At War with an unknown empire)']);
  selectTarget(1);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with an unknown empire.');
  expect(container.textContent).not.toContain('Germany');
  expect(container.textContent).not.toContain('Celts');
});

it('keeps queued gift amounts alongside war annotations on subsidy targets', () => {
  const view = makeView({
    factions: ['Byzantium', 'Rome', 'Egypt'],
    met: [1, 2],
    relations: [{ a: 1, b: 2, state: 'War', effective_turn: 42 }],
  });
  renderGift(view, true, [{ type: 'GiveGold', to: 1, amount: 40 }]);
  expect(optionTexts()).toEqual([
    'Rome (At War with Egypt) · 40 Gold queued',
    'Egypt (At War with Rome)',
  ]);
  expect(container.querySelector('[data-testid="mission-gift-war"]')?.textContent).toBe('At War with Egypt since turn 42.');
});

it('offers a link to Relations when no subsidy target is currently at War', () => {
  const view = makeView({
    factions: ['Byzantium', 'Rome', 'Egypt'],
    met: [1, 2],
    relations: [],
  });
  renderGift(view, true);
  const link = container.querySelector<HTMLButtonElement>('[data-testid="mission-gift-relations"]')!;
  expect(link).not.toBeNull();
  expect(link.textContent).toBe('See Wars and Alliances');
  act(() => link.click());
  expect(useEmpirePanel.getState()).toMatchObject({ section: 'Diplomacy', relations: true, beside: true });

  // No Relations link when deals are off.
  renderGift(makeView({ deals: false }), true);
  expect(container.querySelector('[data-testid="mission-gift-relations"]')).toBeNull();
});

it('leaves non-subsidy gift missions unaffected with no war annotations or Relations link', () => {
  const view = makeView({
    factions: ['Byzantium', 'Rome', 'Egypt'],
    met: [1, 2],
    relations: [{ a: 1, b: 2, state: 'War', effective_turn: 42 }],
  });
  renderGift(view, false);
  expect(optionTexts()).toEqual(['Rome', 'Egypt']);
  selectTarget(1);
  expect(container.querySelector('[data-testid="mission-gift-war"]')).toBeNull();
  expect(container.textContent).not.toContain('At War with');

  // Even when no recipients are eligible, non-subsidy gift missions do not show the subsidy Relations link.
  const allAtWarWithUs = makeView({
    factions: ['Byzantium', 'Rome'],
    met: [1],
    relations: [{ a: 0, b: 1, state: 'War', effective_turn: 10 }],
  });
  renderGift(allAtWarWithUs, false);
  expect(container.querySelector('[data-testid="mission-gift-relations"]')).toBeNull();
});
